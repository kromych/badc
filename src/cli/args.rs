use std::collections::VecDeque;
use std::iter::Peekable;
use std::path::PathBuf;

use badc::Target;

use super::compile::tu_defines;
use super::deps::{DepKind, DepOptions};
use super::diag::{colorize_diagnostic, resolve_color};
use super::options::{AssemblerOption, Mode, SourceKind, accept_assembler_option, parse_c_integer};
use super::usage::USAGE;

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
    /// `--c3-no-checks`: disable C3 runtime bounds/unwrap checks.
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
    pub(crate) jump_tables: bool,
    pub(crate) conserve_stack: bool,
    pub(crate) zero_init_in_bss: bool,
    pub(crate) sibling_calls: bool,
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
            jump_tables: true,
            conserve_stack: false,
            zero_init_in_bss: true,
            sibling_calls: true,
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
    /// `-l<name>`.
    Lib(String),
    /// `--start-group` / `-(` when true, `--end-group` / `-)` when false.
    Group(bool),
    /// `--whole-archive` when true, `--no-whole-archive` when false.
    WholeArchive(bool),
    /// `-framework <name>`: a Mach-O framework's library.
    Framework(String),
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
    /// The `-l` names, in command-line order.
    pub(crate) fn lib_names(&self) -> impl Iterator<Item = &str> {
        self.markers.iter().filter_map(|(_, m)| match m {
            LinkMarker::Lib(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// Whether the command names a library to link: `-l` or `-framework`.
    pub(crate) fn names_libraries(&self) -> bool {
        (self.markers.iter())
            .any(|(_, m)| matches!(m, LinkMarker::Lib(_) | LinkMarker::Framework(_)))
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

    /// The first link option the link does not implement, by name, with
    /// what stands in its way: a `-T` link's engine or the image writer
    /// of the link without one. The `-z` keywords take the answers of the
    /// table the `--ld` persona shares ([`badc::ZKeyword::in_script_link`],
    /// [`badc::ZKeyword::in_hosted_link`]). The image without -T keeps
    /// every local symbol of its inputs (`--discard-none`).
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
                kw.in_script_link()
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
            } else if link.fix_cortex_a53_843419 && !matches!(self.target, Target::LinuxAarch64) {
                (
                    String::from("--fix-cortex-a53-843419"),
                    "it applies to AArch64 code",
                )
            } else {
                return None;
            }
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
                    || a == "-framework";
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
            return Err(ParseError::diag(format!(
                "badc: error: unknown option `{arg}`"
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
    Ok(Some(match name {
        "none" => return Ok(None),
        "c" => SourceKind::C {
            preprocessed: false,
        },
        "cpp-output" => SourceKind::C { preprocessed: true },
        "assembler" => SourceKind::Asm { preprocess: false },
        "assembler-with-cpp" => SourceKind::Asm { preprocess: true },
        #[cfg(feature = "modula2")]
        "modula2" | "m2" | "modula2-iso" => SourceKind::Modula2 {
            dialect: Some(badc::m2::Dialect::Iso),
        },
        #[cfg(feature = "modula2")]
        "modula2-pim" | "m2-pim" => SourceKind::Modula2 {
            dialect: Some(badc::m2::Dialect::Pim),
        },
        #[cfg(feature = "hare")]
        "hare" => SourceKind::Hare,
        #[cfg(feature = "c3")]
        "c3" => SourceKind::C3 { interface: false },
        #[cfg(feature = "c3")]
        "c3i" => SourceKind::C3 { interface: true },
        #[cfg(feature = "zig")]
        "zig" => SourceKind::Zig,
        #[cfg(feature = "fortran")]
        "fortran" | "f90" | "f95" | "f03" | "f08" | "fortran-free" => SourceKind::Fortran {
            form: badc::fortran::SourceForm::Free,
            cpp: false,
        },
        #[cfg(feature = "fortran")]
        "f90-cpp-input" | "f95-cpp-input" | "f03-cpp-input" | "f08-cpp-input"
        | "fortran-cpp-input" => SourceKind::Fortran {
            form: badc::fortran::SourceForm::Free,
            cpp: true,
        },
        #[cfg(feature = "fortran")]
        "f77" | "fortran-fixed" => SourceKind::Fortran {
            form: badc::fortran::SourceForm::Fixed { line_length: 72 },
            cpp: false,
        },
        #[cfg(feature = "fortran")]
        "f77-cpp-input" | "fortran-fixed-cpp-input" => SourceKind::Fortran {
            form: badc::fortran::SourceForm::Fixed { line_length: 72 },
            cpp: true,
        },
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
            || self.preprocess_option(arg, iter)?
            || self.assembler_option(arg, iter)?
            || self.codegen_option(arg)?
            || self.hardening_option(arg, iter)?
            || self.link_option(arg, iter)?
            || self.debug_option(arg)?
            || self.diagnostic_option(arg)?)
    }

    /// The `-g` family: whether debug information is emitted, and which
    /// DWARF it is asked to be. One rule covers every spelling. A
    /// request the emitter satisfies is honored and silent; one it does
    /// not is accepted and reported through `dwarf-output`, because a
    /// build system passes `-gdwarf-<n>` unconditionally and rejecting
    /// it fails the compile rather than writing another version. A
    /// spelling that names no request is rejected. `-gdwarf<32|64>` and
    /// `-g<no->strict-dwarf` do not turn debug information on by
    /// themselves.
    fn debug_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        match arg {
            "--debug" => {
                self.codegen.emit_debug_info = true;
                return Ok(true);
            }
            "--no-debug" => {
                self.codegen.emit_debug_info = false;
                return Ok(true);
            }
            _ => {}
        }
        let Some(rest) = arg.strip_prefix("-g") else {
            return Ok(false);
        };
        // `-g`, `-g<level>`, `-ggdb`, `-ggdb<level>`. Level 0 is off and
        // any other level is on: badc emits one amount of detail, and no
        // field of the output states which.
        let digits = rest.strip_prefix("gdb").unwrap_or(rest);
        if digits.bytes().all(|b| b.is_ascii_digit()) {
            self.codegen.emit_debug_info = match digits.parse::<u32>() {
                // `-g` and `-ggdb` name no level.
                Err(_) => true,
                Ok(0) => false,
                Ok(n) if n <= DEBUG_LEVEL_MAX => true,
                Ok(n) => {
                    return Err(ParseError::diag(format!(
                        "badc: error: debug output level `{n}` is too high \
                         (0 .. {DEBUG_LEVEL_MAX})"
                    )));
                }
            };
            return Ok(true);
        }
        let Some(dwarf) = rest.strip_prefix("dwarf") else {
            // The emitter uses only constructs of the version it
            // declares, so both settings are already satisfied.
            return Ok(matches!(rest, "strict-dwarf" | "no-strict-dwarf"));
        };
        match dwarf {
            // `-gdwarf` selects DWARF debug information, not a version: a
            // version named earlier on the line stands.
            "" => self.codegen.emit_debug_info = true,
            "32" | "64" => {
                let bits = if dwarf == "64" { 64 } else { 32 };
                self.dwarf.format_bits = Some((bits, arg.to_string()));
            }
            _ => {
                // `-gdwarf<junk>` names nothing in the family and stays
                // an unknown option.
                let Some(digits) = dwarf.strip_prefix('-') else {
                    return Ok(false);
                };
                if digits.is_empty() {
                    return Err(ParseError::diag(
                        "badc: error: missing argument to `-gdwarf-`",
                    ));
                }
                if !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(ParseError::diag(
                        "badc: error: argument to `-gdwarf-` should be a \
                         non-negative integer",
                    ));
                }
                let Some(version) = digits
                    .parse::<u16>()
                    .ok()
                    .filter(|v| DWARF_VERSIONS.contains(v))
                else {
                    // Leading zeros are digits; the message names the
                    // number they spell.
                    let named = digits.trim_start_matches('0');
                    return Err(ParseError::diag(format!(
                        "badc: error: dwarf version {} is not supported \
                         (supported: {} .. {})",
                        if named.is_empty() { "0" } else { named },
                        DWARF_VERSIONS.start(),
                        DWARF_VERSIONS.end()
                    )));
                };
                self.dwarf.version = Some((version, arg.to_string()));
                self.codegen.emit_debug_info = true;
            }
        }
        Ok(true)
    }

    /// The `-W` family, as [`badc::diag::Config::apply_option`] reads it,
    /// and the C driver's own spellings: `-pedantic`, `-pedantic-errors`,
    /// `-fpermissive` and the `-W` options that take an operand. An
    /// unknown selector is refused by name, as every other option the
    /// driver does not implement is. Consulted last, so a family that
    /// takes an exact `-W` spelling (`-Wa,`, `-Wp,`) keeps it.
    fn diagnostic_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        use badc::diag::{Level, WarningOption};
        let effect = match arg {
            // The original spellings of `-Wpedantic` and `-Werror=pedantic`.
            "-pedantic" => self.front.diag.apply_level("pedantic", arg, Level::Warning),
            "-pedantic-errors" => self.front.diag.apply_error("pedantic", arg, true),
            // The diagnostics that are errors by default for C99 constraint
            // violations become warnings.
            "-fpermissive" | "-fno-permissive" => {
                self.front.diag.permissive(arg == "-fpermissive");
                Ok(WarningOption::Applied)
            }
            // The bound is the option's operand; the row's level follows
            // the `-W` grammar from there, so a later `-Wno-` still
            // silences it and `-Werror=` raises it.
            s if s.starts_with("-Wframe-larger-than=") => {
                let Some(bound) = byte_size(&s["-Wframe-larger-than=".len()..]) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{s}` takes a byte size: \
                         -Wframe-larger-than=<n>[kB|KiB|MB|MiB|GB|GiB]"
                    )));
                };
                self.codegen.frame_larger_than = Some(bound);
                self.front
                    .diag
                    .set_level(badc::diag::Code::FRAME_LARGER_THAN, Level::Warning);
                Ok(WarningOption::Applied)
            }
            s if s.starts_with("-Wvla-larger-than=") => {
                let Some(bound) = byte_size(&s["-Wvla-larger-than=".len()..]) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{s}` takes a byte size: \
                         -Wvla-larger-than=<n>[kB|KiB|MB|MiB|GB|GiB]"
                    )));
                };
                self.front.vla_larger_than = Some(bound);
                self.front
                    .diag
                    .set_level(badc::diag::Code::VLA_LARGER_THAN, Level::Warning);
                Ok(WarningOption::Applied)
            }
            s if s == "-Wimplicit-fallthrough"
                || s == "-Wno-implicit-fallthrough"
                || s.starts_with("-Wimplicit-fallthrough=") =>
            {
                self.fallthrough_level(s)?;
                Ok(WarningOption::Applied)
            }
            "-Wframe-larger-than" => {
                return Err(ParseError::diag(
                    "badc: error: `-Wframe-larger-than` takes a byte size: \
                     -Wframe-larger-than=<n>",
                ));
            }
            _ => self.front.diag.apply_option(arg),
        };
        match effect.map_err(|e| ParseError::diag(format!("badc: error: {e}")))? {
            WarningOption::Other => return Ok(false),
            WarningOption::Unimplemented => self.unimplemented_warnings.push(arg.to_string()),
            WarningOption::Applied => {}
        }
        Ok(true)
    }

    /// gcc's `-Wimplicit-fallthrough[=N]` is one setting, the last level
    /// winning. badc implements level 5, where only the `fallthrough`
    /// attribute annotates; levels 1 to 4 also read comments, which the
    /// preprocessor drops.
    fn fallthrough_level(&mut self, arg: &str) -> Result<(), ParseError> {
        let level = match arg {
            "-Wno-implicit-fallthrough" => 0,
            "-Wimplicit-fallthrough" => 3,
            s => match s["-Wimplicit-fallthrough=".len()..].parse::<u8>() {
                Ok(n) if n <= 5 => n,
                _ => {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{s}`: the level is not between 0 and 5"
                    )));
                }
            },
        };
        let on = if level == 5 {
            badc::diag::Level::Warning
        } else {
            badc::diag::Level::Ignore
        };
        self.front
            .diag
            .set_level(badc::diag::Code::IMPLICIT_FALLTHROUGH, on);
        if (1..=4).contains(&level) {
            self.unimplemented_warnings.push(arg.to_string());
        }
        Ok(())
    }

    /// Claim the output mode. At most one mode-picking flag may appear;
    /// the diagnostic names both.
    fn claim(&mut self, picked: Mode) -> Result<(), ParseError> {
        let flag = picked.flag_name();
        if let Some((existing, existing_flag)) = self.mode {
            return Err(ParseError::plain(format!(
                "badc: {flag} can't be combined with {existing_flag} -- both pick an \
                 output mode (Mode::{picked:?} vs Mode::{existing:?}). See --help."
            )));
        }
        self.mode = Some((picked, flag));
        Ok(())
    }

    /// Output mode, driver behavior, and the flags that shape the whole
    /// run rather than one phase.
    /// gcc options badc takes without a setting of its own. A request
    /// badc's output already satisfies is silent; an optimization request it
    /// does not follow is reported as `ignored-optimization-argument`, and
    /// instrumentation it does not emit as `unsupported-option`, an error
    /// `-Wno-error=unsupported-option` lowers so the unit builds without it.
    fn gcc_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        use badc::diag::Code;
        let (name, value) = arg.split_once('=').unwrap_or((arg, ""));
        let not_applied = |code, why: &str| Some((code, format!("`{arg}` is not applied: {why}")));
        let report = match name {
            // badc emits no common symbol and no `-fstack-check` probe,
            // invents no store, keeps every null check, and writes one text
            // and one data section per object.
            "-fno-common"
            | "-fno-stack-check"
            | "-fno-allow-store-data-races"
            | "-fno-delete-null-pointer-checks"
            | "-fno-function-sections"
            | "-fno-data-sections" => None,
            // Passes badc does not run: global CSE, loop-invariant motion,
            // code hoisting, IPA cloning, partial inlining and instruction
            // scheduling; its inliner weighs no call count.
            "-fno-gcse"
            | "-fno-tree-loop-im"
            | "-fno-code-hoisting"
            | "-fno-ipa-cp-clone"
            | "-fno-partial-inlining"
            | "-fno-schedule-insns"
            | "-fno-schedule-insns2"
            | "-fsched-pressure"
            | "-fno-inline-functions-called-once" => None,
            // badc writes one DWARF form per construct.
            "-fno-var-tracking"
            | "-femit-struct-debug-baseonly"
            | "-femit-struct-debug-detailed" => None,
            // Padding badc does not emit; an alignment of 1 asks for none.
            "-falign-jumps" | "-falign-loops" | "-falign-labels" => {
                match value.split(':').next().map(str::parse::<u32>) {
                    Some(Ok(0 | 1)) => None,
                    Some(Err(_)) if arg.contains('=') => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `{arg}` takes an alignment in bytes"
                        )));
                    }
                    _ => not_applied(
                        Code::IGNORED_OPTIMIZATION_ARGUMENT,
                        "badc pads no branch target",
                    ),
                }
            }
            "-fno-reorder-blocks" => not_applied(
                Code::IGNORED_OPTIMIZATION_ARGUMENT,
                "badc's block layout reorders blocks",
            ),
            "-fprofile-arcs"
            | "-ftest-coverage"
            | "-fprofile-update"
            | "-fsanitize-coverage"
            | "-fasan-shadow-offset" => not_applied(
                Code::UNSUPPORTED_OPTION,
                "badc does not emit this instrumentation",
            ),
            // TODO(#2365): the register-clearing epilogue.
            "-fzero-call-used-regs" => not_applied(
                Code::UNSUPPORTED_OPTION,
                "badc clears no register before a return",
            ),
            // How a diagnostic is presented: its color, which follows the
            // option, and its layout and annotations, of which badc has
            // one form, in text.
            "-fdiagnostics-color" | "-fno-diagnostics-color" => {
                self.color = match (name, value) {
                    ("-fno-diagnostics-color", "") | (_, "never") => Some(false),
                    ("-fdiagnostics-color", "" | "always") => Some(true),
                    (_, "auto") => None,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `{arg}` takes `always`, `never` or `auto`"
                        )));
                    }
                };
                None
            }
            "-fdiagnostics-format" if value != "text" => not_applied(
                Code::UNSUPPORTED_OPTION,
                "badc writes its diagnostics as text",
            ),
            _ if name == "-fmessage-length"
                || name.starts_with("-fdiagnostics-")
                || name.starts_with("-fno-diagnostics-") =>
            {
                None
            }
            _ => return Ok(false),
        };
        self.unapplied.extend(report);
        Ok(true)
    }

    fn mode_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        match arg {
            "--interp" => self.claim(Mode::Interp)?,
            "--track-pointers" => self.track_pointers = true,
            "--trace" => self.trace = true,
            "--list-symbols" => self.claim(Mode::ListSymbols)?,
            "--dump-headers" => self.claim(Mode::DumpHeaders)?,
            "--dump-bindings" => self.claim(Mode::DumpBindings)?,
            "--dump-c-library" => self.claim(Mode::DumpCLibrary)?,
            // `--install [<dir>]`: the optional destination is the first
            // positional token; a bare `--install` defaults to $BADC_HOME,
            // else ~/.badc.
            "--install" => self.claim(Mode::Install)?,
            // `--badc-home=<dir>` names the installed tree a build reads;
            // an empty operand withdraws `$BADC_HOME`.
            "--badc-home" => {
                self.badc_home = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: --badc-home requires a directory",
                )?));
            }
            s if s.starts_with("--badc-home=") => {
                self.badc_home = Some(PathBuf::from(&s["--badc-home=".len()..]));
            }
            // `--sysroot=<dir>` and clang's `-isysroot <dir>` name the
            // target's root; an empty operand withdraws `$SDKROOT`.
            "--sysroot" | "-isysroot" => {
                self.sysroot = Some(PathBuf::from(operand(
                    iter,
                    &format!("badc: error: {arg} requires a directory"),
                )?));
            }
            s if s.starts_with("--sysroot=") => {
                self.sysroot = Some(PathBuf::from(&s["--sysroot=".len()..]));
            }
            "--target" | "-target" => {
                self.target_spec = Some(operand(
                    iter,
                    &format!("badc: error: {arg} requires a target"),
                )?);
            }
            "--dump-pp" | "-E" => self.claim(Mode::DumpPp)?,
            s if s.starts_with("-print-file-name=") => {
                self.print_file_name = Some(s["-print-file-name=".len()..].to_string());
            }
            "--emit-runtime-sets" => {
                self.emit_runtime_sets = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: --emit-runtime-sets requires a directory",
                )?));
            }
            "--verify-runtime-sets" => self.verify_runtime_sets = true,
            s if s.starts_with("--emit-runtime-sets=") => {
                self.emit_runtime_sets = Some(PathBuf::from(&s["--emit-runtime-sets=".len()..]));
            }
            "--jit" => self.claim(Mode::Jit)?,
            "--shared" | "-shared" => self.claim(Mode::SharedLibrary)?,
            "--ar" | "--archive" => self.claim(Mode::BuildArchive)?,
            "--dump-native-link" => self.claim(Mode::DumpNativeLink)?,
            "--list-diagnostics" => self.claim(Mode::ListDiagnostics)?,
            "--explain" => {
                self.claim(Mode::Explain)?;
                self.explain = Some(operand(
                    iter,
                    "badc: error: --explain requires a diagnostic name, alias or `B` code",
                )?);
            }
            s if s.starts_with("--explain=") => {
                self.claim(Mode::Explain)?;
                self.explain = Some(s["--explain=".len()..].to_string());
            }
            // `-c` emits one relocatable object per source instead of
            // linking through to a native binary.
            "-c" | "--compile-only" => self.compile_only = true,
            // `-S` compiles as `-c` does and writes the object's assembly
            // listing; ld's `-S` is `-Wl,-S` or `--strip-debug` here.
            "-S" => {
                self.compile_only = true;
                self.assembly = true;
            }
            "-fsyntax-only" => self.syntax_only = true,
            "--dump-records" => self.dump_records = true,
            "--dump-prototypes" => {
                self.dump_prototypes = true;
                self.front.prototypes = true;
            }
            "--dump-enumerators" => self.dump_enumerators = true,
            "--freestanding" => self.freestanding = true,
            "--dump-ssa" => self.codegen.dump_ssa = true,
            "--verify-ssa" => self.codegen.verify_ssa = true,
            // Silence informational output; errors and warnings stay.
            "-q" | "--quiet" => self.quiet = true,
            "-h" | "--help" => self.print = Some(USAGE),
            // gcc's `-v` reports the version and goes on with the build;
            // with no input it is all the run does. `--version` is.
            "-v" => self.verbose = true,
            "--version" => self.print = Some(badc::BUILD_INFO),
            "-o" => {
                self.output_path = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: -o requires a path argument",
                )?));
            }
            s if s.starts_with("--inline-cap=") => {
                let body = &s["--inline-cap=".len()..];
                self.codegen.inline_cap = body.parse::<u32>().map_err(|_| {
                    ParseError::diag("badc: error: --inline-cap=N requires a non-negative integer")
                })?;
            }
            // Build parallelism. `--jobs N` / `--jobs=N` / `-j N` / `-jN`
            // set N; the driver runs up to N compile workers. The
            // attached `-jN` form only matches an all-digit suffix so an
            // unknown `-jXXX` flag still reports as unknown.
            "--jobs" | "-j" => {
                let n = operand(
                    iter,
                    "badc: error: --jobs (-j) requires a positive integer N",
                )?;
                self.jobs = Some(parse_jobs(&n)?);
            }
            s if s.starts_with("--jobs=") => {
                self.jobs = Some(parse_jobs(&s["--jobs=".len()..])?);
            }
            "--backend-threads" => {
                let n = operand(
                    iter,
                    "badc: error: --backend-threads requires a positive integer N",
                )?;
                self.backend_threads = Some(positive("--backend-threads", &n)?);
            }
            s if s.starts_with("--backend-threads=") => {
                let n = &s["--backend-threads=".len()..];
                self.backend_threads = Some(positive("--backend-threads", n)?);
            }
            s if s.starts_with("-j")
                && s.len() > 2
                && s[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                self.jobs = Some(parse_jobs(&s[2..])?);
            }
            // Register-allocator pressure caps, gated behind the
            // `codegen_test` feature. Each truncates one allocator bank
            // to N entries. The value reaches the allocator through the
            // environment variable it reads.
            #[cfg(feature = "codegen_test")]
            s if s.starts_with("--max-gpr=") || s.starts_with("--max-fpr=") => {
                let (flag, var) = if s.starts_with("--max-gpr=") {
                    ("--max-gpr=", "BADC_MAX_GPR")
                } else {
                    ("--max-fpr=", "BADC_MAX_FPR")
                };
                match s[flag.len()..].parse::<usize>() {
                    Ok(n) if n >= 1 => self.pressure_caps.push((var, n.to_string())),
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: {flag}N requires an integer >= 1"
                        )));
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Preprocessor and language-dialect options.
    fn preprocess_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        if arg == "-arch" {
            self.arch = Some(operand(iter, "badc: error: -arch requires a name")?);
            return Ok(true);
        }
        if let Some(joined) = arg.strip_prefix("-x") {
            let name = match joined {
                "" => operand(iter, "badc: error: -x requires a language")?,
                _ => joined.to_string(),
            };
            self.language = source_language(&name)?;
            return Ok(true);
        }
        let front = &mut self.front;
        match arg {
            // `-pthread`; the threads live in the target's C library as badc
            // describes it, so the link adds no library.
            "-pthread" => front.defines.push(("_REENTRANT".into(), "1".into())),
            "-dM" => front.dump_macros = true,
            "-D" => {
                let s = operand(iter, "badc: error: -D requires NAME[=VALUE]")?;
                match s.split_once('=') {
                    Some((name, body)) => front.defines.push((name.to_string(), body.to_string())),
                    None => front.defines.push((s, String::from("1"))),
                }
            }
            s if s.starts_with("-D") && s.len() > 2 => {
                let body = &s[2..];
                match body.split_once('=') {
                    Some((name, body)) => front.defines.push((name.to_string(), body.to_string())),
                    None => front.defines.push((body.to_string(), String::from("1"))),
                }
            }
            "-U" => front
                .undefines
                .push(operand(iter, "badc: error: -U requires a NAME")?),
            s if s.starts_with("-U") && s.len() > 2 => front.undefines.push(s[2..].to_string()),
            "-I" => front
                .include_paths
                .push(operand(iter, "badc: error: -I requires a path argument")?),
            s if s.starts_with("-I") && s.len() > 2 => {
                front.include_paths.push(s[2..].to_string());
            }
            // -iquote DIR: a search path for `#include "..."` only,
            // probed after the including file's directory and
            // before the -I paths.
            "-iquote" => front.quote_include_paths.push(operand(
                iter,
                "badc: error: -iquote requires a path argument",
            )?),
            s if s.starts_with("-iquote") && s.len() > 7 => {
                front.quote_include_paths.push(s[7..].to_string());
            }
            // --embed-dir DIR: a search path for `#embed`.
            "--embed-dir" => front.embed_paths.push(operand(
                iter,
                "badc: error: --embed-dir requires a path argument",
            )?),
            s if s.starts_with("--embed-dir=") => {
                front
                    .embed_paths
                    .push(s["--embed-dir=".len()..].to_string());
            }
            // -isystem DIR: a directory of system headers, probed after
            // the -I paths and before the bundled headers.
            "-isystem" => front.isystem_paths.push(operand(
                iter,
                "badc: error: -isystem requires a path argument",
            )?),
            s if s.starts_with("-isystem") && s.len() > 8 => {
                front.isystem_paths.push(s[8..].to_string());
            }
            // -include FILE: splice the named header in front of the
            // source. Repeatable; later flags expand top-to-bottom.
            "-include" => front.force_includes.push(operand(
                iter,
                "badc: error: -include requires a header name",
            )?),
            "-H" | "--show-includes" => front.show_includes = true,
            // The `-M` family -- make-syntax dependency output. `-M` /
            // `-MM` write the rule and compile nothing; `-MD` / `-MMD`
            // write it beside the normal output. The `MM` spellings drop
            // system headers. Later flags win.
            "-M" | "-MM" | "-MD" | "-MMD" => {
                self.dep.kind = Some(if arg == "-M" || arg == "-MM" {
                    DepKind::Only
                } else {
                    DepKind::WithOutput
                });
                self.dep.system = arg == "-M" || arg == "-MD";
                // The compile-too spellings name the rule after `-o`, as
                // an injected `-MQ <object>` would.
                self.dep.target_from_output = matches!(arg, "-MD" | "-MMD");
            }
            "-MP" => self.dep.phony = true,
            "-MF" | "-MT" | "-MQ" => {
                let v = operand(iter, &format!("badc: error: {arg} requires an argument"))?;
                match arg {
                    "-MF" => self.dep.file = Some(v),
                    // `-MT` takes the target verbatim; `-MQ` quotes it
                    // for make.
                    "-MT" => self.dep.targets.push(v),
                    _ => self.dep.targets.push(badc::dep_escape(&v)),
                }
            }
            // A `-Wp,` payload's comma-separated pieces go to the
            // preprocessor. There `-MD` / `-MMD` take the output path as
            // an operand. Reaching the preprocessor directly means no
            // `-o`-derived rule name applies, so the rule keeps the
            // source-derived default.
            s if s.starts_with("-Wp,") => {
                let mut parts = s["-Wp,".len()..].split(',');
                while let Some(part) = parts.next() {
                    match part {
                        "-MD" | "-MMD" => match parts.next() {
                            Some(path) => {
                                self.dep.kind = Some(DepKind::WithOutput);
                                self.dep.system = part == "-MD";
                                self.dep.file = Some(path.to_string());
                                self.dep.target_from_output = false;
                            }
                            None => {
                                return Err(ParseError::diag(format!(
                                    "badc: error: `-Wp,{part}` requires a file operand"
                                )));
                            }
                        },
                        "-MP" => self.dep.phony = true,
                        _ => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported preprocessor option `{part}` in `{s}`"
                            )));
                        }
                    }
                }
            }
            // Define the GCC identity macros (`__GNUC__`, `__VERSION__`,
            // `__extension__`, ...). Off by default: badc implements most
            // but not all of the GNU C surface, so code that gates a
            // feature badc lacks on `__GNUC__` keeps compiling unless
            // this is requested.
            "--gnu" => front.gnu = true,
            // clang's `-fgnuc-version=`: the GNU C version the identity
            // macros claim, which turns the identity on; `0` turns it off.
            s if s.starts_with("-fgnuc-version=") => {
                let spec = &s["-fgnuc-version=".len()..];
                let version = gnuc_version(spec).ok_or_else(|| {
                    ParseError::diag(format!(
                        "badc: error: `{spec}` is not a version (-fgnuc-version=major[.minor[.patch]])"
                    ))
                })?;
                front.gnu = version != [0, 0, 0];
                front.gnuc_version = front.gnu.then_some(version);
            }
            // Trigraph replacement (C17 5.2.1.1); otherwise an ISO dialect
            // before C23, which removed them, turns it on.
            "-trigraphs" | "-ftrigraphs" => front.trigraphs = Some(true),
            "-fno-trigraphs" => front.trigraphs = Some(false),
            // The MSVC identity: `_MSC_VER` and the rest, `__STDC__` left
            // undefined as cl leaves it.
            "--msvc" => front.msvc = true,
            #[cfg(feature = "c3")]
            "--c3-no-stdlib" => front.c3_no_stdlib = true,
            #[cfg(feature = "c3")]
            "--c3-stdlib" => {
                front.c3_stdlib = Some(operand(
                    iter,
                    "badc: error: --c3-stdlib requires a directory path",
                )?);
            }
            #[cfg(feature = "c3")]
            s if s.starts_with("--c3-stdlib=") => {
                front.c3_stdlib = Some(s["--c3-stdlib=".len()..].to_string());
            }
            #[cfg(feature = "c3")]
            "--c3-lib" => {
                front.c3_libs.push(operand(
                    iter,
                    "badc: error: --c3-lib requires a library path",
                )?);
            }
            #[cfg(feature = "c3")]
            s if s.starts_with("--c3-lib=") => {
                front.c3_libs.push(s["--c3-lib=".len()..].to_string());
            }
            #[cfg(feature = "c3")]
            "--c3-project" => {
                front.c3_project = Some(operand(
                    iter,
                    "badc: error: --c3-project requires a directory or project.json path",
                )?);
            }
            #[cfg(feature = "c3")]
            s if s.starts_with("--c3-project=") => {
                front.c3_project = Some(s["--c3-project=".len()..].to_string());
            }
            #[cfg(feature = "c3")]
            "--c3-target" => {
                front.c3_target = Some(operand(
                    iter,
                    "badc: error: --c3-target requires a target name",
                )?);
            }
            #[cfg(feature = "c3")]
            s if s.starts_with("--c3-target=") => {
                front.c3_target = Some(s["--c3-target=".len()..].to_string());
            }
            #[cfg(feature = "c3")]
            "--c3-checks" => front.c3_no_checks = false,
            #[cfg(feature = "c3")]
            "--c3-no-checks" => front.c3_no_checks = true,
            #[cfg(feature = "c3")]
            "--c3-test" => front.c3_test = true,
            #[cfg(feature = "c3")]
            "--compiler-rt-module" => {
                front.c3_compiler_rt_module = Some(operand(
                    iter,
                    "badc: error: --compiler-rt-module requires a module name",
                )?);
            }
            #[cfg(feature = "c3")]
            s if s.starts_with("--compiler-rt-module=") => {
                front.c3_compiler_rt_module = Some(s["--compiler-rt-module=".len()..].to_string());
            }
            #[cfg(feature = "zig")]
            "--zig-no-stdlib" => front.zig_no_stdlib = true,
            #[cfg(feature = "zig")]
            "--zig-std" => {
                front.zig_std = Some(operand(
                    iter,
                    "badc: error: --zig-std requires a directory path",
                )?);
            }
            #[cfg(feature = "zig")]
            s if s.starts_with("--zig-std=") => {
                front.zig_std = Some(s["--zig-std=".len()..].to_string());
            }
            #[cfg(feature = "zig")]
            "--zig-dep" | "--zig-module" => {
                let missing = format!("badc: error: {arg} requires <name>=<path>");
                let spec = operand(iter, &missing)?;
                front.zig_modules.push(ZigModuleArg::parse(arg, &spec)?);
            }
            #[cfg(feature = "zig")]
            s if s.starts_with("--zig-dep=") || s.starts_with("--zig-module=") => {
                let (flag, spec) = s.split_once('=').unwrap_or((s, ""));
                front.zig_modules.push(ZigModuleArg::parse(flag, spec)?);
            }
            #[cfg(feature = "zig")]
            "--zig-test" => front.zig_test = true,
            #[cfg(feature = "zig")]
            "--zig-translate-c" => front.zig_translate_c = true,
            #[cfg(feature = "zig")]
            "--zig-test-filter" => {
                front.zig_test_filter = Some(operand(
                    iter,
                    "badc: error: --zig-test-filter requires a pattern",
                )?);
            }
            #[cfg(feature = "zig")]
            s if s.starts_with("--zig-test-filter=") => {
                front.zig_test_filter = Some(s["--zig-test-filter=".len()..].to_string());
            }
            #[cfg(feature = "zig")]
            s if s.starts_with("--zig-test-runner=") => {
                front.zig_test_runner = Some(s["--zig-test-runner=".len()..].to_string());
            }
            #[cfg(feature = "zig")]
            "--zig-mode" => {
                front.zig_mode = Some(operand(
                    iter,
                    "badc: error: --zig-mode requires debug|release-safe|release-fast|release-small",
                )?);
            }
            #[cfg(feature = "zig")]
            s if s.starts_with("--zig-mode=") => {
                front.zig_mode = Some(s["--zig-mode=".len()..].to_string());
            }
            // `-fgnu89-inline`: make the GNU89 inline linkage model the
            // unit default in place of C99's.
            "-fgnu89-inline" => front.gnu89_inline = Some(true),
            // In C, the option enables the unnamed members of a tagged or
            // typedef'd structure or union type, which badc takes with or
            // without it.
            "-fms-extensions" => {}
            "-fno-gnu89-inline" => front.gnu89_inline = Some(false),
            // gcc `-fstrict-flex-arrays[=N]`: which trailing array members
            // `__builtin_object_size` treats as unbounded. The bare form
            // is level 3.
            "-fstrict-flex-arrays" => front.strict_flex_arrays = 3,
            s if s.starts_with("-fstrict-flex-arrays=") => {
                let spec = &s["-fstrict-flex-arrays=".len()..];
                front.strict_flex_arrays = match spec.parse::<u8>() {
                    Ok(n) if n <= 3 => n,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-fstrict-flex-arrays=` takes a level \
                             0..=3, got `{spec}`"
                        )));
                    }
                };
            }
            // `-fshort-wchar`: `wchar_t` becomes an unsigned 16-bit type
            // on every target. It changes the layout of every object
            // holding a `wchar_t` or a wide literal, so it reaches the
            // front end rather than being dropped as a no-op.
            // The deployment target: the predefined version macros and the
            // minimum `LC_BUILD_VERSION` records follow it.
            s if s.starts_with("-mmacosx-version-min=")
                || s.starts_with("-mmacos-version-min=") =>
            {
                let version = &s[s.find('=').unwrap_or(0) + 1..];
                let Some(v) = super::paths::nibble_version(version) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: invalid version number in '{s}'"
                    )));
                };
                front.macos_min = Some(v);
                self.macos_min_flag = Some(s.to_string());
            }
            "-fshort-wchar" => front.short_wchar = true,
            "-fno-short-wchar" => front.short_wchar = false,
            // `-ftrivial-auto-var-init=`: the front end supplies the
            // initializer, so every output mode carries it.
            s if s.starts_with("-ftrivial-auto-var-init=") => {
                let spec = &s["-ftrivial-auto-var-init=".len()..];
                front.auto_var_init = match spec {
                    "uninitialized" => badc::AutoVarInit::Uninitialized,
                    "zero" => badc::AutoVarInit::Zero,
                    "pattern" => badc::AutoVarInit::Pattern,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{spec}` to \
                             `-ftrivial-auto-var-init=` (supported: uninitialized, \
                             zero, pattern)"
                        )));
                    }
                };
            }
            // gcc `-fzero-init-padding-bits=`: measured on all three
            // targets at both optimization levels, a partially initialized
            // automatic struct or union has zero padding whichever value
            // is named, since the whole object is zero-filled before its
            // members are stored. The argument is checked and nothing
            // changes.
            s if s.starts_with("-fzero-init-padding-bits=") => {
                let spec = &s["-fzero-init-padding-bits=".len()..];
                if !matches!(spec, "standard" | "unions" | "all") {
                    return Err(ParseError::diag(format!(
                        "badc: error: unsupported argument `{spec}` to \
                         `-fzero-init-padding-bits=` (supported: standard, unions, all)"
                    )));
                }
            }
            // `-fsigned-char` / `-funsigned-char`: C99 6.2.5p15 leaves
            // plain `char`'s signedness to the implementation, and each
            // selects one over the target default. It changes every
            // `char`-to-`int` conversion, so it reaches the front end
            // rather than being dropped.
            "-fsigned-char" | "-fno-unsigned-char" => front.char_signed = Some(true),
            "-funsigned-char" | "-fno-signed-char" => front.char_signed = Some(false),
            // The signed-overflow pair, the last one given winning:
            // `-fno-strict-overflow` means `-fwrapv -fwrapv-pointer`, and
            // badc derives nothing from pointer overflow (C99 6.5p5).
            "-fwrapv" | "-fno-strict-overflow" => front.wrapv = true,
            "-fno-wrapv" | "-fstrict-overflow" => front.wrapv = false,
            s if s.starts_with("-fsanitize")
                || s.starts_with("-fno-sanitize")
                || s == "-fsanitize-undefined-trap-on-error" =>
            {
                let absent = sanitize_option(&mut front.sanitize, s)?;
                self.unapplied.extend(absent.into_iter().map(|name| {
                    let text = format!("`{s}`: badc does not emit `{name}` instrumentation");
                    (badc::diag::Code::UNSUPPORTED_OPTION, text)
                }));
            }
            s if s.starts_with("-fvisibility=") => {
                let spec = &s["-fvisibility=".len()..];
                front.default_visibility =
                    badc::SymVisibility::from_gcc_name(spec).ok_or_else(|| {
                        ParseError::diag(format!(
                            "badc: error: unrecognized visibility value `{spec}` (default, hidden, \
                         protected or internal)"
                        ))
                    })?;
            }
            // `-ffp-contract=`: where `-O` contracts a product with the add
            // or subtract using it (C99 6.5p8).
            s if s.starts_with("-ffp-contract=") => {
                front.fp_contract = match &s["-ffp-contract=".len()..] {
                    "off" => badc::FpContract::Off,
                    "on" => badc::FpContract::On,
                    "fast" => badc::FpContract::Fast,
                    spec => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{spec}` to `-ffp-contract=` \
                             (supported: off, on, fast)"
                        )));
                    }
                };
            }
            // badc makes no type-based aliasing assumption (C17 6.5p7) and
            // has no `-ffast-math`; `-fno-fast-math` withdraws an earlier
            // `-ffp-contract=fast`.
            "-fno-strict-aliasing" => {}
            "-fno-fast-math" => {
                if front.fp_contract == badc::FpContract::Fast {
                    front.fp_contract = badc::FpContract::On;
                }
            }
            // `-fno-builtin`: a call spelled with a library function's own
            // name is an ordinary call the compiler may not fold; the
            // `__builtin_` spellings are unaffected. `-ffreestanding`
            // (`-fno-hosted`) implies it and makes the implementation
            // freestanding; `-fhosted` (`-fno-freestanding`) undoes both.
            "-fno-builtin" => front.no_builtin = true,
            "-fbuiltin" => front.no_builtin = false,
            "-ffreestanding" | "-fno-hosted" => {
                front.freestanding = true;
                front.no_builtin = true;
            }
            "-fhosted" | "-fno-freestanding" => {
                front.freestanding = false;
                front.no_builtin = false;
            }
            s if s.starts_with("-fno-builtin-") => {
                front
                    .no_builtin_fns
                    .push(s["-fno-builtin-".len()..].to_string());
            }
            s if s.starts_with("-finline-stringops") || s.starts_with("-fno-inline-stringops") => {
                let (flag, list) = s.split_once('=').unwrap_or((s, ""));
                let mut named = badc::InlineStringOps::default();
                for name in list.split(',').filter(|n| !n.is_empty()) {
                    named = named.with(badc::InlineStringOps::named(name).ok_or_else(|| {
                        ParseError::diag(format!(
                            "badc: error: `{s}`: `{name}` is none of {}",
                            badc::InlineStringOps::NAMES.join(", ")
                        ))
                    })?);
                }
                if list.is_empty() {
                    named = badc::InlineStringOps::ALL;
                }
                front.inline_stringops = match flag {
                    "-finline-stringops" => front.inline_stringops.with(named),
                    "-fno-inline-stringops" => front.inline_stringops.without(named),
                    _ => return Err(ParseError::plain(format!("badc: unknown option `{s}`"))),
                };
            }
            // gcc's `-flax-vector-conversions` lets any two vector types of
            // one size convert; clang's `=integer` only two integer ones.
            "-flax-vector-conversions" | "-flax-vector-conversions=all" => {
                front.lax_vectors = Some(badc::LaxVectors::All);
            }
            "-flax-vector-conversions=integer" => {
                front.lax_vectors = Some(badc::LaxVectors::Integer);
            }
            "-fno-lax-vector-conversions" | "-flax-vector-conversions=none" => {
                front.lax_vectors = Some(badc::LaxVectors::None);
            }
            // `-nostdinc`: the bundled headers leave the `#include`
            // search, so a name no `-I` / `-iquote` path carries is an
            // error rather than a bind to badc's bundled libc. clang's
            // `-nostdlibinc` keeps the compiler's own.
            "-nostdinc" => front.nostdinc = true,
            "-nostdlibinc" => front.nostdlibinc = true,
            // `-P`: `-E` prints no line markers, for inputs that are not C
            // (linker scripts, generated headers). Without `-E` it has no
            // effect.
            "-P" => front.no_line_markers = true,
            // `-std=<dialect>`: the edition, which sets `__STDC_VERSION__`
            // and the C23 keywords, and the GNU dialect, which suppresses
            // `__STRICT_ANSI__`; the GNU extensions stay available either
            // way. Any other name is rejected, since a caller
            // that misspells the dialect gets another one.
            s if s.starts_with("-std=") => {
                let dialect = &s["-std=".len()..];
                let Some(std) = badc::CStd::from_dialect(dialect) else {
                    return Err(ParseError::plain(format!(
                        "badc: error: unknown C dialect `{dialect}` (-std=)"
                    )));
                };
                front.std = std;
                front.gnu_dialect = dialect.starts_with("gnu");
                front.iso_dialect = !front.gnu_dialect;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The Fortran frontend's options: source form and fixed-form line
    /// length, default kinds, implicit typing, preprocessing, and the
    /// `.mod` directory.
    #[cfg(feature = "fortran")]
    fn fortran_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        let front = &mut self.front;
        match arg {
            "-ffree-form" | "--fortran-form=free" => {
                front.fortran_form = Some(badc::fortran::SourceForm::Free);
            }
            "-ffixed-form" | "--fortran-form=fixed" => {
                let ll = front.fortran_fixed_line_length.unwrap_or(72);
                front.fortran_form = Some(badc::fortran::SourceForm::Fixed { line_length: ll });
            }
            "-ffixed-line-length-none" | "-ffixed-line-length-0" => {
                front.fortran_fixed_line_length = Some(0);
            }
            s if s.starts_with("-ffixed-line-length-") => {
                let nstr = &s["-ffixed-line-length-".len()..];
                let n: usize = nstr.parse().map_err(|_| {
                    ParseError::diag(format!("badc: error: invalid line length in `{s}`"))
                })?;
                front.fortran_fixed_line_length = Some(n);
            }
            "-fdefault-real-8" => {
                front.fortran_default_real_kind = Some(8);
            }
            // DOUBLE PRECISION stays 8 bytes; badc does not widen it with -fdefault-real-8.
            "-fdefault-double-8" => {}
            "-fdefault-integer-8" => {
                front.fortran_default_int_kind = Some(8);
            }
            "-fimplicit-none" => front.fortran_implicit_none = true,
            "-cpp" => front.fortran_cpp = Some(true),
            "-nocpp" => front.fortran_cpp = Some(false),
            "-J" => {
                let dir = operand(iter, "badc: error: -J requires a directory path")?;
                if dir.is_empty() {
                    return Err(ParseError::diag(
                        "badc: error: -J requires a non-empty directory path",
                    ));
                }
                front.fortran_mod_dir = Some(dir);
            }
            s if s.starts_with("-J") && s.len() > 2 => {
                front.fortran_mod_dir = Some(s[2..].to_string());
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    #[cfg(not(feature = "fortran"))]
    fn fortran_option(&mut self, _: &str, _: &mut Args<'_>) -> Result<bool, ParseError> {
        Ok(false)
    }

    /// `-Wa,<opt>[,<opt>...]` and `-Xassembler <opt>`: the two
    /// spellings for handing an option to the assembler. badc's
    /// assembler is built in, so each option is checked against what it
    /// implements rather than passed on.
    fn assembler_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        let opts: Vec<String> = match arg {
            s if s.starts_with("-Wa,") => s["-Wa,".len()..].split(',').map(String::from).collect(),
            "-Xassembler" => vec![operand(
                iter,
                "badc: error: -Xassembler requires an option",
            )?],
            _ => return Ok(false),
        };
        for opt in &opts {
            let accepted = accept_assembler_option(opt).map_err(ParseError::diag)?;
            self.codegen.keep_local_labels |= accepted == AssemblerOption::KeepLocals;
        }
        Ok(true)
    }

    /// Optimization, machine and hardening options.
    fn codegen_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        let code = &mut self.codegen;
        match arg {
            // The optimizer has a single level; every `-O<n>` form maps
            // onto it, since a build system may pass any of them. `-O0`
            // explicitly disables it (and overrides an earlier `-O` on
            // the same command line).
            "--optimize" | "-O" | "-O1" | "-O2" | "-O3" | "-Os" | "-Oz" | "-Ofast" | "-Og" => {
                (self.front.optimize, self.optimize_given) = (true, true);
            }
            "-O0" => (self.front.optimize, self.optimize_given) = (false, true),
            s if s.starts_with("--target=") => {
                self.target_spec = Some(s["--target=".len()..].to_string());
            }
            #[cfg(feature = "modula2")]
            "--m2-dialect=iso" => self.front.m2_dialect = badc::m2::Dialect::Iso,
            #[cfg(feature = "modula2")]
            "--m2-dialect=pim" => self.front.m2_dialect = badc::m2::Dialect::Pim,
            #[cfg(feature = "modula2")]
            "--m2-dialect=gm2-iso" => self.front.m2_dialect = badc::m2::Dialect::Gm2Iso,
            #[cfg(feature = "modula2")]
            "--m2-dialect=gm2-pim" => self.front.m2_dialect = badc::m2::Dialect::Gm2Pim,
            #[cfg(feature = "modula2")]
            s if s.starts_with("--m2-dialect=") => {
                return Err(ParseError::diag(format!(
                    "badc: error: unknown Modula-2 dialect `{}` (expected `iso`, `pim`, \
                     `gm2-iso` or `gm2-pim`)",
                    &s["--m2-dialect=".len()..]
                )));
            }
            #[cfg(feature = "modula2")]
            "--m2-no-stdlib" => self.front.m2_no_stdlib = true,
            #[cfg(feature = "modula2")]
            "--m2-checks" => self.front.m2_no_checks = false,
            #[cfg(feature = "modula2")]
            "--m2-no-checks" => self.front.m2_no_checks = true,
            // The x86 code-mode selectors. `-m16` and `-m32` both put
            // the object out as ELFCLASS32 / EM_386; the encoding mode
            // itself comes from `.code16` / `.code32` in the source.
            // `-m31` (s390) and `-mx32` name ABIs badc has no encoder or
            // container for.
            "-m64" => {}
            "-m16" | "-m32" => code.code_mode_flag = Some(arg.to_string()),
            "-m31" | "-mx32" => {
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` selects an ABI badc does not emit"
                )));
            }
            // Keep compiler-generated code off the floating-point / SIMD
            // register file: `-mno-sse` on x86_64 and `-mgeneral-regs-only`
            // on aarch64. Freestanding environments run with that register
            // file trapped, so any access faults.
            "-mno-sse" | "-mgeneral-regs-only" => {
                code.no_fp_regs = true;
                self.isa_args.push(arg.to_string());
            }
            // Keep a register out of the allocator.
            s if s.starts_with("-ffixed-") => {
                let name = &s["-ffixed-".len()..];
                if name.is_empty() {
                    return Err(ParseError::diag(
                        "badc: error: `-ffixed-` requires a register name",
                    ));
                }
                self.fixed_reg_names.push(name.to_string());
            }
            // AArch64 CPU selection. The base name picks a scheduling
            // model badc does not differentiate; the extensions decide
            // the feature macros, resolved once the target is known.
            s if s.starts_with("-mcpu=") => self.mcpu = Some(s["-mcpu=".len()..].to_string()),
            // Keep every compiler-generated memory access naturally
            // aligned for its width. Code that runs with the MMU off
            // sees Device-typed memory, where an unaligned access raises
            // an alignment fault instead of being fixed up.
            "-mstrict-align" => code.strict_align = true,
            "-mno-strict-align" => code.strict_align = false,
            // No jump or fused compare-and-jump crosses or ends on a
            // 32-byte boundary.
            "-mbranches-within-32B-boundaries" => code.branches_within_32b = Some(true),
            "-mno-branches-within-32B-boundaries" => code.branches_within_32b = Some(false),
            // The x86 baseline, which every x86-64 unit already targets,
            // the x87 and MMX register files, and the stack and register
            // conventions of a function.
            "-mmmx" | "-msse" | "-msse2" | "-mno-mmx" | "-mno-sse2" | "-mno-80387"
            | "-mno-fp-ret-in-387" | "-mhard-float" | "-mskip-rax-setup" => {
                self.isa_args.push(arg.to_string())
            }
            s if [
                "-mregparm=",
                "-mpreferred-stack-boundary=",
                "-mincoming-stack-boundary=",
            ]
            .iter()
            .any(|p| s.starts_with(p)) =>
            {
                self.isa_args.push(arg.to_string())
            }
            // The AArch64 data model badc emits, little-endian LP64.
            "-mlittle-endian" | "-mabi=lp64" => self.aarch64_args.push(arg.to_string()),
            // WebAssembly proposal feature toggles.
            "-msimd128"
            | "-mno-simd128"
            | "-mtail-call"
            | "-mno-tail-call"
            | "-matomics"
            | "-mno-atomics"
            | "-fwasm-exceptions"
            | "-fno-wasm-exceptions" => self.wasm_args.push(arg.to_string()),
            s if s.starts_with("-march=") || s.starts_with("-mtune=") => {
                self.isa_args.push(arg.to_string())
            }
            s if s
                .strip_prefix("-mno-")
                .or(s.strip_prefix("-m"))
                .is_some_and(|e| {
                    !matches!(badc::X86Features::classify(e), badc::X86ExtOption::Unknown)
                }) =>
            {
                self.isa_args.push(arg.to_string())
            }
            // Position-independent relocatable output: no absolute
            // relocation reaches the object, so a consumer that relocates
            // it wholesale at load can take it. The flags choose
            // relocation shapes; an executable's form is `-pie` /
            // `-no-pie`. The last one given wins.
            "-fPIC" | "-fpic" | "-fPIE" | "-fpie" => {
                code.fpic = true;
                code.fpie = matches!(arg, "-fPIE" | "-fpie");
                code.pic_level = if matches!(arg, "-fpic" | "-fpie") {
                    1
                } else {
                    2
                };
                code.fno_pic = false;
            }
            "-fno-pic" | "-fno-PIC" | "-fno-pie" | "-fno-PIE" => {
                code.fpic = false;
                code.fpie = false;
                code.fno_pic = true;
            }
            // `-fno-jump-tables`: a switch never dispatches through a
            // table, only through the compare tree. A build under
            // retpolines or indirect-branch tracking passes it, because a
            // table dispatch is an indirect branch such a build must not
            // take.
            "-fjump-tables" => code.jump_tables = true,
            "-fno-jump-tables" => code.jump_tables = false,
            // `-fconserve-stack`: the inliner's stack-growth bounds
            // tighten to gcc's values under the option.
            "-fconserve-stack" => code.conserve_stack = true,
            "-fno-conserve-stack" => code.conserve_stack = false,
            // gcc `-fno-zero-initialized-in-bss`: an object initialized to
            // zero stays in `.data`.
            "-fzero-initialized-in-bss" => code.zero_init_in_bss = true,
            "-fno-zero-initialized-in-bss" => code.zero_init_in_bss = false,
            // `-fno-optimize-sibling-calls`: every call returns into its
            // caller's frame, so a frame-pointer unwinder sees each caller
            // on the chain.
            "-foptimize-sibling-calls" => code.sibling_calls = true,
            "-fno-optimize-sibling-calls" => code.sibling_calls = false,
            "-fomit-frame-pointer" => code.omit_frame_pointer = Some(true),
            "-fno-omit-frame-pointer" => code.omit_frame_pointer = Some(false),
            "-mred-zone" => code.red_zone = true,
            "-mno-red-zone" => code.red_zone = false,
            "-fplt" => code.no_plt = false,
            "-fno-plt" => code.no_plt = true,
            "-fasynchronous-unwind-tables" => code.async_unwind_tables = true,
            "-fno-asynchronous-unwind-tables" => code.async_unwind_tables = false,
            "-funwind-tables" => code.unwind_tables = true,
            "-fno-unwind-tables" => code.unwind_tables = false,
            "-funroll-loops" => code.unroll_loops = true,
            "-fno-unroll-loops" => code.unroll_loops = false,
            "-ftree-vectorize" => {
                code.vectorize_loops = true;
                code.vectorize_slp = true;
            }
            "-fno-tree-vectorize" => {
                code.vectorize_loops = false;
                code.vectorize_slp = false;
            }
            "-ftree-loop-vectorize" => code.vectorize_loops = true,
            "-fno-tree-loop-vectorize" => code.vectorize_loops = false,
            "-ftree-slp-vectorize" => code.vectorize_slp = true,
            "-fno-tree-slp-vectorize" => code.vectorize_slp = false,
            // badc emits every atomic operation inline and never calls the
            // `__aarch64_*` helpers `-moutline-atomics` selects.
            "-mno-outline-atomics" => self.aarch64_args.push(arg.to_string()),
            // gcc `-fmin-function-alignment=N`: every function entry
            // lands on a multiple of N, never skipping a large gap as
            // `-falign-functions` may.
            s if s.starts_with("-fmin-function-alignment=") => {
                let spec = &s["-fmin-function-alignment=".len()..];
                code.min_function_alignment = match spec.parse::<u32>() {
                    Ok(n) if n.is_power_of_two() => n,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-fmin-function-alignment=` takes a \
                             power of two, got `{spec}`"
                        )));
                    }
                };
            }
            // `-falign-functions=N[:M[:N2[:M2]]]`: function entries on the
            // power of two at or above N. The option lets an entry stay
            // unaligned when that pads past M - 1 bytes; badc always aligns,
            // which a reader of the entry addresses (patch sites aligned for
            // `-fpatchable-function-entry`) relies on.
            s if s.starts_with("-falign-functions=") => {
                let spec = &s["-falign-functions=".len()..];
                code.align_functions = match spec.split(':').next().map(str::parse::<u32>) {
                    Some(Ok(n)) => n.max(1).next_power_of_two(),
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-falign-functions=` takes a byte count, got `{spec}`"
                        )));
                    }
                };
            }
            "-falign-functions" | "-fno-align-functions" => code.align_functions = 1,
            // `-fpatchable-function-entry=N[,M]`: N NOPs at every
            // function entry, M of them ahead of the symbol, recorded per
            // function in `__patchable_function_entries`.
            s if s.starts_with("-fpatchable-function-entry=") => {
                let spec = &s["-fpatchable-function-entry=".len()..];
                let (n, m) = spec.split_once(',').unwrap_or((spec, "0"));
                code.patchable_function_entry = match (n.parse::<u32>(), m.parse::<u32>()) {
                    (Ok(nops), Ok(before)) if before <= nops => {
                        badc::PatchableEntry { nops, before }
                    }
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-fpatchable-function-entry=` takes `N[,M]` \
                             with M <= N, got `{spec}`"
                        )));
                    }
                };
            }
            "-pg" => code.profiling.enabled = true,
            "-mfentry" | "-mno-fentry" => {
                code.profiling.fentry = arg == "-mfentry";
                self.mcount_modifiers.push(arg.to_string());
            }
            "-mrecord-mcount" | "-mno-record-mcount" => {
                code.profiling.record_mcount = arg == "-mrecord-mcount";
                self.mcount_modifiers.push(arg.to_string());
            }
            "-mnop-mcount" | "-mno-nop-mcount" => {
                code.profiling.nop_mcount = arg == "-mnop-mcount";
                self.mcount_modifiers.push(arg.to_string());
            }
            // Code model for `-c` objects. `small` is the default;
            // `kernel` switches external-address materialization to the
            // sign-extended 32-bit absolute form and is validated against
            // the target below. The remaining psABI models are not
            // implemented.
            s if s.starts_with("-mcmodel=") => {
                code.code_model = match &s["-mcmodel=".len()..] {
                    "small" => badc::CodeModel::Small,
                    "kernel" => badc::CodeModel::Kernel,
                    // aarch64 `tiny` narrows the layout contract to
                    // +/-1MiB; the small-model form stays valid under it,
                    // so it lowers as small. Validated against the target
                    // below.
                    "tiny" => {
                        self.code_model_tiny = true;
                        badc::CodeModel::Small
                    }
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported code model `{other}` in \
                             `-mcmodel=` (supported: small, kernel; \
                             aarch64 also: tiny)"
                        )));
                    }
                };
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Speculative-execution mitigations and the stack protector, in
    /// gcc's spellings. An argument that is not implemented is rejected
    /// rather than ignored: a hardening flag that compiles but does
    /// nothing leaves the caller believing the output is mitigated.
    fn hardening_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        const X86: [&str; 4] = [
            "-mindirect-branch=",
            "-mfunction-return=",
            "-mharden-sls=",
            "-fcf-protection=",
        ];
        if X86.iter().any(|p| arg.starts_with(p)) {
            self.x86_mitigation_flags.push(arg.to_string());
        }
        let code = &mut self.codegen;
        match arg {
            // clang's MinGW `-mguard=`: `cf` checks the image's indirect calls
            // and links the guard tables, `cf-nochecks` only links them.
            "-mguard=cf" | "-mguard=cf-nochecks" | "-mguard=none" => {
                code.hardening.guard_cf = arg == "-mguard=cf";
                self.link.pe.guard_cf = arg != "-mguard=none";
            }
            s if s.starts_with("-mguard=") => {
                return Err(ParseError::diag(format!(
                    "badc: error: unsupported argument `{}` to `-mguard=` \
                     (supported: cf, cf-nochecks, none)",
                    &s["-mguard=".len()..]
                )));
            }
            // Speculative-execution mitigations. An argument that is not
            // implemented is rejected rather than ignored: a hardening
            // flag that compiles but does nothing leaves the caller
            // believing the output is mitigated. The `thunk` kind wants a
            // comdat thunk body in the object, which badc does not
            // produce.
            s if s.starts_with("-mindirect-branch=") => {
                code.hardening.indirect_branch = match &s["-mindirect-branch=".len()..] {
                    "keep" => badc::IndirectBranch::Keep,
                    "thunk-extern" => badc::IndirectBranch::ThunkExtern,
                    "thunk-inline" => badc::IndirectBranch::ThunkInline,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to `-mindirect-branch=` \
                             (supported: keep, thunk-extern, thunk-inline)"
                        )));
                    }
                };
            }
            s if s.starts_with("-mfunction-return=") => {
                code.hardening.function_return_thunk = match &s["-mfunction-return=".len()..] {
                    "keep" => false,
                    "thunk-extern" => true,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to `-mfunction-return=` \
                             (supported: keep, thunk-extern)"
                        )));
                    }
                };
            }
            // Already unconditional: every compiler-generated indirect
            // branch takes its target from a register. The CS prefix
            // applies to the generated-thunk kinds only, none to
            // `thunk-extern`.
            "-mindirect-branch-register" | "-mindirect-branch-cs-prefix" => {}
            s if s.starts_with("-mharden-sls=") => {
                for kind in s["-mharden-sls=".len()..].split(',') {
                    match kind {
                        "none" => {
                            code.hardening.sls_return = false;
                            code.hardening.sls_indirect_jmp = false;
                        }
                        "return" => code.hardening.sls_return = true,
                        "indirect-jmp" => code.hardening.sls_indirect_jmp = true,
                        "all" => {
                            code.hardening.sls_return = true;
                            code.hardening.sls_indirect_jmp = true;
                        }
                        other => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported argument `{other}` to `-mharden-sls=` \
                                 (supported: none, return, indirect-jmp, all)"
                            )));
                        }
                    }
                }
            }
            // `-fcf-protection=<kind>`: x86 control-flow enforcement.
            // `branch` is indirect-branch tracking, the `endbr64` landing
            // pads. `return` and `full` add the shadow stack, which needs
            // a return path badc does not emit.
            s if s.starts_with("-fcf-protection=") => {
                code.hardening.cf_protection_branch = match &s["-fcf-protection=".len()..] {
                    "none" => false,
                    "branch" => true,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to `-fcf-protection=` \
                             (supported: none, branch)"
                        )));
                    }
                };
            }
            // A `+`-joined AArch64 feature list. `standard` stands for
            // `bti+pac-ret`; `leaf` modifies the `pac-ret` before
            // it. The `b-key` modifier and `gcs` are rejected: an
            // accepted-but-ignored spelling would build an object that
            // claims a protection it does not carry.
            s if s.starts_with("-mbranch-protection=") => {
                self.branch_protection_flag = Some(s.to_string());
                let mut prev = "";
                for feature in s["-mbranch-protection=".len()..].split('+') {
                    match feature {
                        "none" => {
                            code.hardening.bti = false;
                            code.hardening.pac_ret = false;
                            code.hardening.pac_ret_leaf = false;
                        }
                        "bti" => code.hardening.bti = true,
                        "pac-ret" => code.hardening.pac_ret = true,
                        "leaf" if prev == "pac-ret" => code.hardening.pac_ret_leaf = true,
                        "standard" => {
                            code.hardening.bti = true;
                            code.hardening.pac_ret = true;
                        }
                        other => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported feature `{other}` in \
                                 `-mbranch-protection=` (supported: none, bti, \
                                 pac-ret, pac-ret+leaf, standard)"
                            )));
                        }
                    }
                    prev = feature;
                }
            }
            // `-fstack-protector*`: which functions carry a stack
            // canary, judged by their declared automatic objects.
            "-fno-stack-protector" => code.stack_protect.mode = badc::StackProtector::Off,
            "-fstack-protector" => code.stack_protect.mode = badc::StackProtector::Basic,
            "-fstack-protector-strong" => code.stack_protect.mode = badc::StackProtector::Strong,
            "-fstack-protector-all" => code.stack_protect.mode = badc::StackProtector::All,
            // Every stack allocation past a page probes each page it enters,
            // so the protection is in place whatever the option says.
            "-fstack-clash-protection" | "-fno-stack-clash-protection" => {}
            // gcc `--param <name>=<value>`, in both the separate-argument
            // and joined spellings. `ssp-buffer-size` is the only name
            // with an effect here; an unrecognized one is rejected rather
            // than dropped, so a tuning request cannot pass silently.
            s if s == "--param" || s.starts_with("--param=") => {
                let spec = if s == "--param" {
                    operand(iter, "badc: error: `--param` takes an argument")?
                } else {
                    s["--param=".len()..].to_string()
                };
                let Some((name, value)) = spec.split_once('=') else {
                    return Err(ParseError::diag(format!(
                        "badc: error: `--param` takes `<name>=<value>`, got `{spec}`"
                    )));
                };
                // A sanitizer's tuning applies to instrumentation badc does
                // not emit, which the sanitizer's own option reports.
                if ["asan-", "hwasan-", "tsan-"]
                    .iter()
                    .any(|p| name.starts_with(p))
                {
                    return Ok(true);
                }
                if name != "ssp-buffer-size" {
                    return Err(ParseError::diag(format!(
                        "badc: error: unsupported `--param` name `{name}` \
                         (supported: ssp-buffer-size)"
                    )));
                }
                code.stack_protect.buffer_size = match value.parse::<u32>() {
                    Ok(n) if n > 0 => n,
                    _ => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `ssp-buffer-size` takes a positive \
                             integer, got `{value}`"
                        )));
                    }
                };
            }
            // `-mstack-protector-guard=`: where the guard value lives.
            // `tls` is the x86-64 segment-relative form, `sysreg` the
            // aarch64 system-register form, `global` the
            // `__stack_chk_guard` object. Validated against the target
            // once the loop ends.
            s if s.starts_with("-mstack-protector-guard=") => {
                self.ssp_guard_kind = Some(match &s["-mstack-protector-guard=".len()..] {
                    "global" => "global",
                    "tls" => "tls",
                    "sysreg" => "sysreg",
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unsupported argument `{other}` to \
                             `-mstack-protector-guard=` (supported: global, tls, sysreg)"
                        )));
                    }
                });
            }
            s if s.starts_with("-mstack-protector-guard-reg=") => {
                self.ssp_guard_reg = Some(s["-mstack-protector-guard-reg=".len()..].to_string());
            }
            s if s.starts_with("-mstack-protector-guard-offset=") => {
                let spec = &s["-mstack-protector-guard-offset=".len()..];
                self.ssp_guard_offset = Some(parse_c_integer(spec).ok_or_else(|| {
                    ParseError::diag(format!(
                        "badc: error: `-mstack-protector-guard-offset=` takes \
                         an integer, got `{spec}`"
                    ))
                })?);
            }
            s if s.starts_with("-mstack-protector-guard-symbol=") => {
                let spec = &s["-mstack-protector-guard-symbol=".len()..];
                code.stack_protect.guard_symbol =
                    badc::GuardSymbol::new(spec).ok_or_else(|| {
                        ParseError::diag(format!(
                            "badc: error: `-mstack-protector-guard-symbol=` takes \
                             a symbol name of 1 to {} bytes, got `{spec}`",
                            badc::GuardSymbol::CAP
                        ))
                    })?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The linker's arguments from `-Wl,` and `-Xlinker`: each option is
    /// one the link implements, or is refused by name; any other
    /// argument is an input, in its place among the others.
    fn linker_args<I: Iterator<Item = String>>(
        &mut self,
        first: &str,
        rest: &mut Peekable<I>,
    ) -> Result<(), ParseError> {
        let mut args = LinkerArgs {
            pieces: VecDeque::new(),
            rest,
            dangling: false,
        };
        args.queue(first);
        while let Some(arg) = args.next() {
            if arg.is_empty() {
                return Err(ParseError::diag(
                    "badc: error: `-Wl,` passes the linker an empty argument",
                ));
            }
            if !arg.starts_with('-') {
                self.positional.push(arg);
            } else if !self.linker_only_option(&arg) && !self.link_option(&arg, &mut args)? {
                return Err(ParseError::diag(format!(
                    "badc: error: unsupported linker option `{arg}`"
                )));
            }
        }
        if args.dangling {
            return Err(ParseError::diag(
                "badc: error: -Xlinker requires an argument",
            ));
        }
        Ok(())
    }

    /// Linker options that exist only in the linker's argument list,
    /// where the compiler's spelling of the same letters means another
    /// thing.
    fn linker_only_option(&mut self, arg: &str) -> bool {
        match arg {
            // `-O<n>` sizes a shared object's hash tables; it changes no
            // symbol binding.
            s if s.len() > 2
                && s.starts_with("-O")
                && s[2..].bytes().all(|b| b.is_ascii_digit()) => {}
            // The link records a `-l` shared library only when it
            // satisfies a reference, which is what `--as-needed` asks for.
            "--as-needed" => {}
            "-v" => self.verbose_ld = true,
            "-(" | "-)" => self
                .link
                .markers
                .push((self.positional.len(), LinkMarker::Group(arg == "-("))),
            _ => return false,
        }
        true
    }

    /// Options that shape a link, including the GNU ld surface a build
    /// system passes through the compiler driver.
    fn link_option(&mut self, arg: &str, iter: &mut Args<'_>) -> Result<bool, ParseError> {
        if arg == "-bundle" {
            self.claim(Mode::SharedLibrary)?;
            self.link.mach_o.bundle = true;
            return Ok(true);
        }
        let link = &mut self.link;
        match arg {
            "-flat_namespace" => link.mach_o.flat_namespace = true,
            "-headerpad_max_install_names" => link.mach_o.header_pad_max_install_names = true,
            // ld64 reads the size as hexadecimal, with or without `0x`.
            "-headerpad" => {
                let size = operand(iter, "badc: error: -headerpad requires a size")?;
                let digits = size.strip_prefix("0x").unwrap_or(&size);
                link.mach_o.header_pad = u64::from_str_radix(digits, 16).map_err(|_| {
                    ParseError::diag(format!(
                        "badc: error: -headerpad size `{size}` is not hexadecimal"
                    ))
                })?;
            }
            "-stack_size" => {
                let size = operand(iter, "badc: error: -stack_size requires a size")?;
                link.mach_o.stack_size = badc::MachOImageOptions::parse_stack_size(&size)
                    .map_err(|e| ParseError::diag(format!("badc: error: {e}")))?;
            }
            // ld64 searches each directory for the dylib, then the archive,
            // before the next one; `find_library` keeps that order.
            "-search_paths_first" => {}
            "-bundle_loader" => {
                let exe = operand(iter, "badc: error: -bundle_loader requires an executable")?;
                link.bundle_loader = Some(PathBuf::from(exe));
            }
            "-Map" => {
                link.map_path = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: -Map requires a file argument",
                )?));
            }
            s if s.starts_with("-Map=") => {
                link.map_path = Some(PathBuf::from(&s["-Map=".len()..]));
            }
            // `-M` is the compiler's dependency-output flag, handled by the
            // preprocessor family. The link map keeps the long spelling;
            // GNU ld's `-M` belongs to the linker persona, which parses
            // separately.
            "--print-map" => link.print_map = true,
            "-pie" => link.pie = Some(true),
            "-no-pie" => link.pie = Some(false),
            "-l" => {
                let name = operand(iter, "badc: error: -l requires a library name")?;
                link.markers
                    .push((self.positional.len(), LinkMarker::Lib(name)));
            }
            s if s.starts_with("-l") && s.len() > 2 => link
                .markers
                .push((self.positional.len(), LinkMarker::Lib(s[2..].to_string()))),
            "-L" => link
                .library_paths
                .push(operand(iter, "badc: error: -L requires a directory")?),
            s if s.starts_with("-L") && s.len() > 2 => link.library_paths.push(s[2..].to_string()),
            "-F" => link
                .framework_paths
                .push(operand(iter, "badc: error: -F requires a directory")?),
            s if s.starts_with("-F") && s.len() > 2 => {
                link.framework_paths.push(s[2..].to_string())
            }
            "-framework" => {
                let name = operand(iter, "badc: error: -framework requires a framework name")?;
                link.markers
                    .push((self.positional.len(), LinkMarker::Framework(name)));
            }
            // `--entry=<sym>` fixes the image entry symbol at the link
            // step, so precompiled `.o` inputs need no `#pragma
            // entrypoint` stub. Mirrors the pragma but wins over it.
            s if s.starts_with("--entry=") => {
                link.entry = Some(s["--entry=".len()..].to_string());
            }
            // `--subsystem=<kind>` selects the PE subsystem; kinds match
            // `#pragma subsystem(<kind>)`. Needed to stamp EFI
            // application / boot-service-driver / runtime-driver images
            // built from precompiled objects.
            s if s.starts_with("--subsystem=") => {
                let kind = &s["--subsystem=".len()..];
                let Some(parsed) = badc::Subsystem::parse(kind) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: --subsystem=<kind>: unknown kind `{kind}`; expected one \
                         of {}",
                        badc::Subsystem::KINDS
                    )));
                };
                link.subsystem = Some(parsed);
            }
            "-mwindows" => link.subsystem = Some(badc::Subsystem::Windows),
            "-mconsole" => link.subsystem = Some(badc::Subsystem::Console),
            // GNU ld surface for script-driven links. `-T FILE` /
            // `--script=FILE` select the script; the rest mirror GNU ld's
            // options of the same names.
            "-T" | "--script" => {
                link.script_path = Some(PathBuf::from(operand(
                    iter,
                    "badc: error: -T/--script requires a file argument",
                )?));
            }
            s if s.starts_with("--script=") => {
                link.script_path = Some(PathBuf::from(&s["--script=".len()..]));
            }
            s if s.starts_with("-T") && s.len() > 2 => {
                link.script_path = Some(PathBuf::from(&s[2..]));
            }
            s if s.starts_with("--orphan-handling=") => {
                link.orphan_handling = match &s["--orphan-handling=".len()..] {
                    "place" => badc::OrphanHandling::Place,
                    "warn" => badc::OrphanHandling::Warn,
                    "error" => badc::OrphanHandling::Error,
                    "discard" => badc::OrphanHandling::Discard,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: --orphan-handling=`{other}`: expected \
                             place, warn, error, or discard"
                        )));
                    }
                };
            }
            "--build-id" => link.build_id = badc::BuildId::Sha1,
            s if s.starts_with("--build-id=") => {
                let style = &s["--build-id=".len()..];
                link.build_id = badc::BuildId::parse(style).ok_or_else(|| {
                    ParseError::diag(format!(
                        "badc: error: --build-id=`{style}` is not supported \
                         (sha1, tree, fast, none)"
                    ))
                })?;
            }
            "-z" => {
                let kw = operand(iter, "badc: error: -z requires a keyword")?;
                link.z.push(
                    badc::parse_z_keyword(&kw)
                        .map_err(|e| ParseError::diag(format!("badc: error: {e}")))?,
                );
            }
            "--emit-relocs" => link.emit_relocs = true,
            "--gc-sections" | "-dead_strip" => link.gc_sections = Some(true),
            "--no-gc-sections" => link.gc_sections = Some(false),
            // GNU ld's `--out-implib`: a PE DLL's import library, as link.exe
            // writes beside the DLL.
            "--out-implib" => {
                let path = operand(iter, "badc: error: --out-implib requires a file argument")?;
                link.out_implib = Some(PathBuf::from(path));
            }
            s if s.starts_with("--out-implib=") => {
                link.out_implib = Some(PathBuf::from(&s["--out-implib=".len()..]));
            }
            // GNU ld's PE `--stack reserve[,commit]`, link.exe's `/STACK`.
            "--stack" => {
                let value = operand(iter, "badc: error: --stack requires a size")?;
                link.pe.stack = Some(parse_stack(&value)?);
            }
            s if s.starts_with("--stack=") => {
                link.pe.stack = Some(parse_stack(&s["--stack=".len()..])?)
            }
            // GNU ld's PE `--force-integrity`, link.exe's `/INTEGRITYCHECK`.
            "--force-integrity" => link.pe.force_integrity = true,
            // lld's MinGW `--guard-cf`, link.exe's `/guard:cf`: the image lists
            // its valid indirect-call targets for Control Flow Guard.
            "--guard-cf" => link.pe.guard_cf = true,
            "--no-guard-cf" => link.pe.guard_cf = false,
            // lld's MinGW `--delayload`, link.exe's `/DELAYLOAD`.
            "--delayload" | "-delayload" => link.delay_load.push(operand(
                iter,
                "badc: error: --delayload requires a DLL name",
            )?),
            s if s.starts_with("--delayload=") || s.starts_with("-delayload=") => link
                .delay_load
                .push(s.split_once('=').map_or("", |(_, d)| d).to_string()),
            "--export-all" => link.export_all = true,
            "--export-data" => link.export_data = true,
            "--export" => {
                let name = operand(iter, "badc: error: --export requires a symbol name")?;
                link.wasm_exports.push(name);
            }
            s if s.starts_with("--export=") => {
                link.wasm_exports.push(s["--export=".len()..].to_string());
            }
            "--no-entry" => link.no_entry = true,
            "--import-memory" => link.import_memory = true,
            "--initial-memory" => {
                let val = operand(iter, "badc: error: --initial-memory requires a byte size")?;
                link.initial_memory = Some(parse_wasm_u32("--initial-memory", &val)?);
            }
            s if s.starts_with("--initial-memory=") => {
                link.initial_memory = Some(parse_wasm_u32(
                    "--initial-memory",
                    &s["--initial-memory=".len()..],
                )?);
            }
            "--max-memory" => {
                let val = operand(iter, "badc: error: --max-memory requires a byte size")?;
                link.max_memory = Some(parse_wasm_u32("--max-memory", &val)?);
            }
            s if s.starts_with("--max-memory=") => {
                link.max_memory =
                    Some(parse_wasm_u32("--max-memory", &s["--max-memory=".len()..])?);
            }
            "--stack-size" => {
                let val = operand(iter, "badc: error: --stack-size requires a byte size")?;
                link.stack_size = Some(parse_wasm_u32("--stack-size", &val)?);
            }
            s if s.starts_with("--stack-size=") => {
                link.stack_size =
                    Some(parse_wasm_u32("--stack-size", &s["--stack-size=".len()..])?);
            }
            "--allow-undefined" => link.allow_undefined = true,
            "--strip-debug" | "-S" => link.strip_debug = true,
            // The last of `-X` and `--discard-none` holds.
            "-X" | "--discard-locals" => (link.discard_locals, link.discard_none) = (true, false),
            "--discard-none" => (link.discard_locals, link.discard_none) = (false, true),
            "--warn-execstack" => link.warn_execstack = Some(true),
            "--no-warn-execstack" => link.warn_execstack = Some(false),
            "--no-apply-dynamic-relocs" => link.apply_dynamic_relocs = false,
            "--no-undefined" => link.z.push(badc::ZKeyword::Defs(true)),
            "-undefined" => {
                let treatment = operand(iter, "badc: error: -undefined requires a treatment")?;
                link.undefined = Some(match treatment.as_str() {
                    "error" => Undefined::Error,
                    "warning" => Undefined::Warning,
                    "suppress" => Undefined::Suppress,
                    "dynamic_lookup" => Undefined::DynamicLookup,
                    other => {
                        return Err(ParseError::diag(format!(
                            "badc: error: -undefined `{other}`: expected error, warning, \
                             suppress or dynamic_lookup"
                        )));
                    }
                });
            }
            "--fatal-warnings" => link.fatal_warnings = true,
            "-Bsymbolic" => (link.symbolic, link.symbolic_functions) = (true, false),
            "-Bsymbolic-functions" => (link.symbolic, link.symbolic_functions) = (false, true),
            // A -T link warns of a read-write-execute segment, which the
            // image without -T never has.
            "--warn-rwx-segments" => link.warn_rwx_segments = true,
            "--no-warn-rwx-segments" => link.warn_rwx_segments = false,
            // Properties every badc image has: little-endian, no
            // generated unwind tables, and no veneer that is not
            // position-independent.
            "-EL" | "--pic-veneer" | "--no-ld-generated-unwind-info" => {}
            "--fix-cortex-a53-843419" => link.fix_cortex_a53_843419 = true,
            // ld accepts the emulation joined (`-maarch64linux`) or
            // separate (`-m aarch64linux`).
            "-melf_x86_64" | "-maarch64linux" | "-maarch64elf" => {
                let spec = if arg == "-melf_x86_64" {
                    "linux-x64"
                } else {
                    "linux-aarch64"
                };
                if self.target_spec.is_none() {
                    self.target_spec = Some(spec.to_string());
                }
            }
            "-fcrash-report" => link.crash_report = Some(true),
            "-fno-crash-report" => link.crash_report = Some(false),
            "-u" | "--undefined" => {
                link.required
                    .push(operand(iter, "badc: error: -u requires a symbol")?);
            }
            s if s.starts_with("--undefined=") => {
                link.required.push(s["--undefined=".len()..].to_string());
            }
            // gcc's preprocessor `-undef` is not `-u ndef`.
            s if s.starts_with("-u") && s.len() > 2 && s != "-undef" => {
                link.required.push(s[2..].to_string())
            }
            "-m" => {
                let emu = operand(iter, "badc: error: -m requires an emulation name")?;
                let spec = match emu.as_str() {
                    "elf_x86_64" => Some("linux-x64"),
                    "aarch64linux" | "aarch64elf" => Some("linux-aarch64"),
                    _ => None,
                };
                match spec {
                    Some(t) if self.target_spec.is_none() => {
                        self.target_spec = Some(t.to_string());
                    }
                    Some(_) => {}
                    None => {
                        return Err(ParseError::diag(format!(
                            "badc: error: unknown emulation `{emu}`"
                        )));
                    }
                }
            }
            "--whole-archive" | "--no-whole-archive" => link.markers.push((
                self.positional.len(),
                LinkMarker::WholeArchive(arg == "--whole-archive"),
            )),
            "--start-group" | "--end-group" => link.markers.push((
                self.positional.len(),
                LinkMarker::Group(arg == "--start-group"),
            )),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Render the catalog text `--list-diagnostics` / `--explain`
    /// asked for. An unknown selector is refused, matching the
    /// driver's policy of rejecting what it does not implement.
    fn catalog_query(&self, mode: Mode) -> Result<Option<String>, ParseError> {
        let mut out = String::new();
        match mode {
            Mode::ListDiagnostics => {
                let _ = badc::diag::list_catalog(&mut out);
            }
            Mode::Explain => {
                let selector = self.explain.as_deref().unwrap_or_default();
                let Some(code) = badc::diag::Code::from_selector(selector) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: unknown diagnostic `{selector}`"
                    )));
                };
                let _ = badc::diag::explain(&mut out, code);
            }
            _ => return Ok(None),
        }
        Ok(Some(out))
    }

    /// Report the options the line asked for and badc does not honor: a
    /// warning it does not implement, and what the `-gdwarf` family asked
    /// of the emitter. Resolved after the whole line is read, so a `-Wno-`
    /// or `-Werror=` of the row written later on it applies; a row that
    /// resolves to an error rejects the line, as `-Werror` does at any
    /// other phase boundary.
    fn report_option_requests(&self, mode: Mode) -> Result<Vec<String>, ParseError> {
        let mut sink = badc::diag::Sink::new(self.front.diag.clone(), Default::default());
        super::diag::report_unimplemented_warnings(&mut sink, &self.unimplemented_warnings);
        for (code, text) in &self.unapplied {
            sink.emit(*code, None, text.clone());
        }
        // Nothing is written without debug information, so nothing can
        // differ from a DWARF request.
        let dwarf = self.codegen.emit_debug_info && mode.writes_debug_info();
        if let Some((version, spelling)) = self.dwarf.version.as_ref().filter(|_| dwarf)
            && *version != badc::DWARF_VERSION
        {
            sink.emit(
                badc::diag::Code::DWARF_OUTPUT,
                None,
                format!(
                    "`{spelling}` asks for DWARF version {version}; badc emits version {}",
                    badc::DWARF_VERSION
                ),
            );
        }
        if let Some((bits, spelling)) = self.dwarf.format_bits.as_ref().filter(|_| dwarf)
            && *bits != badc::DWARF_FORMAT_BITS
        {
            sink.emit(
                badc::diag::Code::DWARF_OUTPUT,
                None,
                format!(
                    "`{spelling}` asks for the {bits}-bit DWARF format; badc emits \
                     the {}-bit format",
                    badc::DWARF_FORMAT_BITS
                ),
            );
        }
        let tty = resolve_color(self.color);
        let mut lines: Vec<String> = sink
            .diagnostics()
            .iter()
            .map(|d| super::diag::rendered(d, tty))
            .collect();
        if sink.has_errors() {
            lines.push(String::from("badc: error: warnings treated as errors"));
            return Err(ParseError::plain(lines.join("\n")));
        }
        Ok(lines)
    }

    /// Resolve the target, check every flag combination the argument
    /// vector alone decides, and hand back the parsed command line.
    fn finish(mut self) -> Result<Parsed, ParseError> {
        // A Zig release mode selects the optimizer unless an `-O` option names a level.
        #[cfg(feature = "zig")]
        let release = self.front.zig_translate_mode() != badc::c5::aro::Mode::Debug;
        #[cfg(not(feature = "zig"))]
        let release = false;
        self.front.optimize |= release && !self.optimize_given;
        if let Some(name) = self.print_file_name.take() {
            return Ok(Parsed::PrintFileName(name));
        }
        if let Some(dir) = self.emit_runtime_sets.take() {
            return Ok(Parsed::EmitRuntimeSets(dir));
        }
        if self.verify_runtime_sets {
            return Ok(Parsed::VerifyRuntimeSets);
        }
        let mode = self.mode.map(|(m, _)| m).unwrap_or(Mode::NativeExecutable);
        if mode == Mode::Install {
            return Ok(Parsed::Install {
                dir: self.positional.get(1).map(PathBuf::from),
                quiet: self.quiet,
            });
        }
        if let Some(text) = self.catalog_query(mode)? {
            return Ok(Parsed::Diagnostics(text));
        }
        // `-v` with nothing to build reports the version.
        if (self.verbose || self.verbose_ld) && self.positional.len() <= 1 {
            return Ok(Parsed::Print(badc::BUILD_INFO));
        }
        // A hosted executable badc links reports a fatal signal it takes
        // under -fcrash-report, on by default while a -fsanitize check runs:
        // the runtime's handler joins the link.
        let crash_report = (self.link.crash_report).unwrap_or(self.front.sanitize.enabled != 0);
        if crash_report
            && mode == Mode::NativeExecutable
            && !self.compile_only
            && !self.freestanding
        {
            self.link.required.push(String::from("__badc_crash_report"));
        }
        let target = Target::parse(self.target_spec.as_deref()).ok_or_else(|| {
            let names = Target::ALL
                .iter()
                .map(|t| format!("`{}`", t.id_str()))
                .collect::<Vec<_>>()
                .join(", ");
            ParseError::diag(format!(
                "badc: error: unknown target `{}` (--target=); badc targets {names}",
                self.target_spec.as_deref().unwrap_or_default()
            ))
        })?;
        for name in &self.fixed_reg_names {
            match badc::fixed_register(target, name) {
                Ok(reg) => self.codegen.fixed_regs.insert(reg),
                Err(e) => return Err(ParseError::diag(format!("badc: error: {e}"))),
            }
        }
        self.check_arch(target)?;
        if self.front.msvc && !target.is_windows() {
            return Err(ParseError::diag(format!(
                "badc: error: `--msvc` applies to the Windows targets, not `{}`",
                target.id_str()
            )));
        }
        self.front.diag.msvc_levels(self.front.msvc);
        #[cfg(feature = "zig")]
        {
            self.front.zig_link_libc = self.link.lib_names().any(|name| name == "c");
        }
        self.check_jit_target(mode, target)?;
        if self.program_args_from.is_some() && !matches!(mode, Mode::Jit | Mode::Interp) {
            return Err(ParseError::diag(
                "badc: error: `--` passes arguments to a --jit or --interp program, \
                 and no such mode was selected before it",
            ));
        }
        self.check_profiling_and_protection(mode, target)?;
        // Control Flow Guard's bitmap covers code in 16-byte blocks, and a
        // listed target off a block's start opens the whole block.
        if self.link.pe.guard_cf && target.is_windows() {
            self.codegen.min_function_alignment = self.codegen.min_function_alignment.max(16);
        }
        self.resolve_stack_guard(target)?;
        self.apply_aarch64_isa(target)?;
        self.apply_x86_isa(target)?;
        self.apply_wasm_isa(target)?;
        self.define_pic_macros(target);
        self.check_code_model(mode, target)?;
        self.check_exec_form(mode, target)?;
        self.link.check_groups()?;
        // After the target's resolution, which reports what it does not apply.
        let mut diagnostics = self.report_option_requests(mode)?;
        if self.verbose {
            diagnostics.insert(0, String::from(badc::BUILD_INFO));
        }
        if self.verbose_ld {
            diagnostics.push(badc::ld_identity());
        }
        // VM-only flags.
        if (self.track_pointers || self.trace) && mode != Mode::Interp {
            return Err(ParseError::plain(format!(
                "badc: --track-pointers / --trace require --interp \
                 (current mode is {})",
                mode.flag_name()
            )));
        }
        // -o makes no sense for modes that don't write to disk.
        if self.output_path.is_some()
            && matches!(
                mode,
                Mode::Interp
                    | Mode::ListSymbols
                    | Mode::DumpHeaders
                    | Mode::DumpBindings
                    | Mode::DumpCLibrary
                    | Mode::Jit
                    | Mode::DumpNativeLink
            )
        {
            return Err(ParseError::plain(format!(
                "badc: -o is only meaningful for native compilation \
                 (current mode is {})",
                mode.flag_name()
            )));
        }
        // The link map describes a completed link.
        if (self.link.map_path.is_some() || self.link.print_map)
            && (self.compile_only || !matches!(mode, Mode::NativeExecutable | Mode::SharedLibrary))
        {
            return Err(ParseError::plain(format!(
                "badc: -Map / --print-map require a link (current mode is {})",
                if self.compile_only {
                    "-c"
                } else {
                    mode.flag_name()
                }
            )));
        }
        // A `-c` object under `-m16` / `-m32` is ELFCLASS32; the flag's
        // remaining restrictions need the classified inputs and are
        // checked once those are known.
        self.codegen.elf_class = match self.codegen.code_mode_flag {
            Some(_) => badc::ElfClass::Elf32,
            None => badc::ElfClass::Elf64,
        };
        let deps = self.dep.kind.map(|kind| DepOptions {
            kind,
            system: self.dep.system,
            file: self.dep.file,
            targets: self.dep.targets,
            phony: self.dep.phony,
            // Under `-E` the `-o` operand names the preprocessed text,
            // not an object, so the rule keeps the default target --
            // the source stem with `.o` -- rather than naming a file no
            // rule builds.
            target_from_output: self.dep.target_from_output && mode != Mode::DumpPp,
        });
        Ok(Parsed::Run(Box::new(Cli {
            mode,
            target,
            color: self.color,
            output_path: self.output_path,
            compile_only: self.compile_only,
            assembly: self.assembly,
            syntax_only: self.syntax_only,
            dump_records: self.dump_records,
            dump_prototypes: self.dump_prototypes,
            dump_enumerators: self.dump_enumerators,
            freestanding: self.freestanding,
            quiet: self.quiet,
            badc_home: self.badc_home,
            sysroot: self.sysroot,
            jobs: self.jobs,
            backend_threads: self.backend_threads,
            track_pointers: self.track_pointers,
            trace: self.trace,
            deps,
            front: self.front,
            codegen: self.codegen,
            link: self.link,
            positional: self.positional,
            program_args_from: self.program_args_from,
            diagnostics,
            #[cfg(feature = "codegen_test")]
            pressure_caps: self.pressure_caps,
        })))
    }

    /// Apple clang's `-arch <name>`: a Darwin target's own architecture; any
    /// other, or any other target, is refused.
    fn check_arch(&self, target: Target) -> Result<(), ParseError> {
        const DARWIN: [&str; 15] = [
            "i386", "x86_64", "x86_64h", "arm64", "arm64e", "arm64_32", "armv6", "armv6m", "armv7",
            "armv7s", "armv7k", "armv7m", "armv7em", "ppc", "ppc64",
        ];
        let Some(arch) = self.arch.as_deref() else {
            return Ok(());
        };
        let message = match target {
            Target::MacOSAarch64 if arch == "arm64" => return Ok(()),
            Target::MacOSAarch64 if DARWIN.contains(&arch) => {
                format!(
                    "`-arch {arch}` names an architecture badc does not build for macOS; its macOS target is arm64"
                )
            }
            Target::MacOSAarch64 => format!("invalid arch name `-arch {arch}`"),
            other => format!("unsupported option `-arch` for target `{}`", other.id_str()),
        };
        Err(ParseError::diag(format!("badc: error: {message}")))
    }

    /// `--jit` runs the code it lowers in this process, so it lowers for
    /// the target this host runs. Another OS on the same architecture has
    /// another calling convention, data model and C library, so it is
    /// refused as another architecture is.
    fn check_jit_target(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        if mode != Mode::Jit || Target::native_host() == Some(target) {
            return Ok(());
        }
        let message = match Target::native_host() {
            Some(host) => format!(
                "`--jit` runs the program in this process, which runs {} code; \
                 `--target={}` cannot run here: build an image for it, or \
                 interpret it with `--interp`",
                host.id_str(),
                target.id_str()
            ),
            None => "`--jit` runs the program in this process, and badc has no \
                     target for this host"
                .to_string(),
        };
        Err(ParseError::diag(format!("badc: error: {message}")))
    }

    /// `-pg`, `-fpatchable-function-entry=` and `-fstack-protector*`
    /// name object-level contracts, so each is checked against the
    /// output mode and the target.
    fn check_profiling_and_protection(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        // `--jit` and `--interp` execute in this process: the JIT
        // resolves no undefined symbol and the interpreter has no
        // machine frame at all, so neither can carry a canary.
        if self.codegen.stack_protect.mode != badc::StackProtector::Off
            && matches!(mode, Mode::Jit | Mode::Interp)
        {
            return Err(ParseError::diag(
                "badc: error: `-fstack-protector*` needs a compiled output: \
                 `--jit` and `--interp` execute in this process and reach no \
                 `__stack_chk_fail`",
            ));
        }
        // The profiling call and the patchable-entry records are ELF
        // object contracts: the call names `__fentry__` / `mcount` for
        // the link and the records are sections of the object.
        // TODO: the aarch64 `-pg` form and the PE / Mach-O records.
        let is_elf_target = matches!(target, Target::LinuxX64 | Target::LinuxAarch64);
        if self.codegen.profiling.enabled && matches!(mode, Mode::Jit | Mode::Interp) {
            return Err(ParseError::diag(
                "badc: error: `-pg` needs a compiled output: `--jit` and `--interp` \
                 execute in this process and reach no `__fentry__`",
            ));
        }
        if self.codegen.profiling.enabled && (!is_elf_target || target.is_aarch64()) {
            return Err(ParseError::diag(format!(
                "badc: error: `-pg` is not implemented for {}",
                target.id_str()
            )));
        }
        // A build asking for return-address signing or landing pads must
        // not get an image without them, so an x86-64 target refuses the
        // request.
        if let Some(flag) = &self.macos_min_flag
            && target != Target::MacOSAarch64
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is a macOS option; {} has no deployment target",
                target.id_str()
            )));
        }
        if let Some(flag) = &self.branch_protection_flag
            && !target.is_aarch64()
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is an AArch64 option; {} has no branch protection",
                target.id_str()
            )));
        }
        let h = &self.codegen.hardening;
        let x86_on = h.indirect_branch != badc::IndirectBranch::Keep
            || h.function_return_thunk
            || h.sls_return
            || h.sls_indirect_jmp
            || h.cf_protection_branch;
        if x86_on
            && target.is_aarch64()
            && let Some(flag) = (self.x86_mitigation_flags.iter())
                .find(|f| !f.ends_with("=keep") && !f.ends_with("=none"))
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is an x86-64 mitigation; {} does not implement it",
                target.id_str()
            )));
        }
        if h.guard_cf && !target.is_windows() {
            return Err(ParseError::diag(format!(
                "badc: error: `-mguard=cf` checks indirect calls through the Windows \
                 loader's Control Flow Guard; {} has none",
                target.id_str()
            )));
        }
        if h.guard_cf && h.indirect_branch != badc::IndirectBranch::Keep {
            return Err(ParseError::diag(
                "badc: error: `-mguard=cf` and `-mindirect-branch=` both decide how an \
                 indirect call transfers"
                    .to_string(),
            ));
        }
        if h.guard_cf && matches!(mode, Mode::Jit | Mode::Interp) {
            return Err(ParseError::diag(
                "badc: error: `-mguard=cf` checks calls against the table of an image \
                 badc links; `--jit` and `--interp` link none"
                    .to_string(),
            ));
        }
        if let Some(flag) = self.mcount_modifiers.first()
            && target.is_aarch64()
        {
            return Err(ParseError::diag(format!(
                "badc: error: `{flag}` is an x86-64 option; the AArch64 targets take none"
            )));
        }
        if self.codegen.patchable_function_entry != badc::PatchableEntry::NONE && !is_elf_target {
            return Err(ParseError::diag(format!(
                "badc: error: `-fpatchable-function-entry=` is not implemented for {}",
                target.id_str()
            )));
        }
        // The canary sequences name the System V handler and guard
        // object. Windows targets link against msvcrt, which exports
        // neither (the Microsoft scheme is `__security_cookie` /
        // `__security_check_cookie`, which badc does not emit), so an
        // object built here would reference symbols nothing defines.
        // TODO: emit the Microsoft cookie sequence for Windows targets.
        if self.codegen.stack_protect.mode != badc::StackProtector::Off && target.is_windows() {
            return Err(ParseError::diag(
                "badc: error: `-fstack-protector*` is not implemented for the Windows \
                 targets: their C library exports neither `__stack_chk_guard` nor \
                 `__stack_chk_fail`",
            ));
        }
        Ok(())
    }

    /// `-mstack-protector-guard*`: the operands only make sense together
    /// and only on the architecture whose form they name, so the
    /// combination is checked once the target is known. An unusable one
    /// is an error rather than a default, since a guard read from the
    /// wrong place would leave the image claiming a protection it does
    /// not have.
    fn resolve_stack_guard(&mut self, target: Target) -> Result<(), ParseError> {
        // The x86 default for `-mstack-protector-guard=` is `tls`, so a
        // register, an offset or a symbol named alone selects it, as when
        // a build names only the register and the symbol.
        let kind = self.ssp_guard_kind.or_else(|| {
            let named = self.ssp_guard_reg.is_some()
                || self.ssp_guard_offset.is_some()
                || !self.codegen.stack_protect.guard_symbol.is_empty();
            (named && target.is_x86_64()).then_some("tls")
        });
        if let Some(kind) = kind {
            self.codegen.stack_protect.guard = match kind {
                "global" => badc::StackGuard::Global,
                "tls" => {
                    if !target.is_x86_64() {
                        return Err(ParseError::diag(
                            "badc: error: `-mstack-protector-guard=tls` is an x86-64 form; \
                             use `global` or `sysreg`",
                        ));
                    }
                    let seg = match self.ssp_guard_reg.as_deref() {
                        None => badc::GuardSeg::for_code_model(self.codegen.code_model),
                        Some("fs") => badc::GuardSeg::Fs,
                        Some("gs") => badc::GuardSeg::Gs,
                        Some(other) => {
                            return Err(ParseError::diag(format!(
                                "badc: error: unsupported argument `{other}` to \
                                 `-mstack-protector-guard-reg=` under `=tls` (supported: fs, gs)"
                            )));
                        }
                    };
                    badc::StackGuard::Tls {
                        seg,
                        offset: self.ssp_guard_offset.unwrap_or(badc::SYSV_TLS_GUARD_OFFSET),
                    }
                }
                _ => {
                    if !target.is_aarch64() {
                        return Err(ParseError::diag(
                            "badc: error: `-mstack-protector-guard=sysreg` is an aarch64 form; \
                             use `global` or `tls`",
                        ));
                    }
                    let (Some(reg), Some(offset)) =
                        (self.ssp_guard_reg.as_deref(), self.ssp_guard_offset)
                    else {
                        return Err(ParseError::diag(
                            "badc: error: `-mstack-protector-guard=sysreg` needs both \
                             `-mstack-protector-guard-reg=` and `-mstack-protector-guard-offset=`",
                        ));
                    };
                    let Some(sysreg) = badc::stack_guard_sysreg(reg) else {
                        return Err(ParseError::diag(format!(
                            "badc: error: `-mstack-protector-guard-reg={reg}` names no \
                             AArch64 system register"
                        )));
                    };
                    badc::StackGuard::Sysreg { sysreg, offset }
                }
            };
        } else if self.ssp_guard_reg.is_some() || self.ssp_guard_offset.is_some() {
            return Err(ParseError::diag(
                "badc: error: `-mstack-protector-guard-reg=` / \
                 `-mstack-protector-guard-offset=` need `-mstack-protector-guard=`",
            ));
        }
        if !self.codegen.stack_protect.guard_symbol.is_empty() && self.ssp_guard_offset.is_some() {
            return Err(ParseError::diag(
                "badc: error: `-mstack-protector-guard-symbol=` and \
                 `-mstack-protector-guard-offset=` are mutually exclusive",
            ));
        }
        if !self.codegen.stack_protect.guard_symbol.is_empty()
            && !matches!(
                self.codegen.stack_protect.guard,
                badc::StackGuard::Global | badc::StackGuard::Tls { .. }
            )
        {
            return Err(ParseError::diag(
                "badc: error: `-mstack-protector-guard-symbol=` applies to the \
                 `global` and `tls` guard forms only",
            ));
        }
        Ok(())
    }

    /// The AArch64 architecture options: `-march=<arch>[+<mod>...]` or,
    /// without one, `-mcpu=<cpu>[+<mod>...]` gives the extensions, the last
    /// of each counting; a modifier `<ext>` enables and `no<ext>` disables,
    /// in order, with the dependencies between extensions. `native` names
    /// the host's.
    /// `-mtune=` takes a CPU and changes nothing. An extension whose
    /// intrinsics badc does not implement in full is refused when a modifier
    /// enables it.
    fn apply_aarch64_isa(&mut self, target: Target) -> Result<(), ParseError> {
        if !target.is_aarch64() {
            if self.mcpu.is_some() {
                return Err(ParseError::diag(
                    "badc: error: `-mcpu=` names an AArch64 CPU; the x86-64 targets take none",
                ));
            }
            if let Some(arg) = self.aarch64_args.first() {
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` is an AArch64 option; the x86-64 targets take none"
                )));
            }
            return Ok(());
        }
        let mut march = None;
        for arg in &self.isa_args {
            if let Some(spec) = arg.strip_prefix("-march=") {
                march = Some(spec.to_string());
            } else if matches!(&arg[..], "-mno-sse" | "-mgeneral-regs-only") {
                // Each keeps the code off the FP / SIMD registers, set as it
                // was read; neither names an extension here.
            } else if let Some(cpu) = arg.strip_prefix("-mtune=") {
                if !(badc::Aarch64Features::is_cpu(cpu) || cpu == "native") {
                    return Err(ParseError::diag(format!(
                        "badc: error: unknown CPU `{cpu}` (-mtune=)"
                    )));
                }
            } else {
                let ext = arg.strip_prefix("-mno-").or(arg.strip_prefix("-m"));
                let what = match ext.map(badc::X86Features::classify) {
                    Some(badc::X86ExtOption::Unknown) | None => "is an x86 option",
                    Some(_) => "names an x86 extension",
                };
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` {what}; the AArch64 targets take `-march=` and `-mcpu=`"
                )));
            }
        }
        let (option, spec) = match (march, &self.mcpu) {
            (Some(spec), _) => ("-march", spec),
            (None, Some(spec)) => ("-mcpu", spec.clone()),
            (None, None) => return Ok(()),
        };
        // The CPU `-march=` overrides is still checked.
        if let Some(cpu) = self
            .mcpu
            .as_deref()
            .map(|s| s.split('+').next().unwrap_or(""))
            && !(badc::Aarch64Features::is_cpu(cpu) || cpu == "native")
        {
            return Err(ParseError::diag(format!(
                "badc: error: unknown CPU `{cpu}` (-mcpu=)"
            )));
        }
        let mut parts = spec.split('+');
        let base = parts.next().unwrap_or("");
        let mut features = match base {
            "native" => native_aarch64_features().ok_or_else(|| {
                ParseError::diag(format!(
                    "badc: error: `{option}=native` names the host's CPU, and the host is \
                     not AArch64"
                ))
            })?,
            _ if option == "-march" => badc::Aarch64Features::for_arch(base).ok_or_else(|| {
                ParseError::diag(format!(
                    "badc: error: unknown architecture `{base}` (-march=)"
                ))
            })?,
            _ => badc::Aarch64Features::for_cpu(base).ok_or_else(|| {
                ParseError::diag(format!("badc: error: unknown CPU `{base}` (-mcpu=)"))
            })?,
        };
        for modifier in parts {
            features.apply(modifier).map_err(|e| {
                ParseError::diag(match e {
                    badc::Aarch64ExtError::Unknown => {
                        format!("badc: error: unknown extension `{modifier}` ({option}={spec})")
                    }
                    badc::Aarch64ExtError::Unimplemented(f) => format!(
                        "badc: error: `+{modifier}` ({option}={spec}) enables `{f}`, whose \
                         intrinsics badc does not implement in full"
                    ),
                })
            })?;
        }
        self.front.aarch64_features = Some(features);
        if option == "-mcpu" && base != "native" {
            self.front.cpu_name = Some(base.to_string());
        }
        Ok(())
    }

    /// The x86 extension options: the last `-march=` gives the base set,
    /// and each `-m<ext>` / `-mno-<ext>` adds or removes on top in order.
    /// `-mtune=` changes nothing. An extension outside
    /// [`badc::X86Features`] is refused when enabled. x86-64 code assumes
    /// x86-64-v3: a CPU without it is not applied, an unsupported option
    /// `-Wno-error=` lowers, and `-mno-<ext>` of an extension of it the code
    /// generator emits is refused, unless `-mno-sse` keeps the code off the
    /// vector registers it uses. `-mno-sse` and
    /// `-mgeneral-regs-only` withdraw the extensions that need SSE; `-msse`,
    /// `-msse2` and an extension that needs SSE bring the registers back, in
    /// command-line order.
    fn apply_x86_isa(&mut self, target: Target) -> Result<(), ParseError> {
        if self.isa_args.is_empty() || !target.is_x86_64() {
            return Ok(());
        }
        // `-m16` / `-m32` units are assembly, which these options name the
        // CPU and conventions of; the assembler encodes each instruction as
        // written, so they change nothing.
        if self.codegen.code_mode_flag.is_some() {
            return Ok(());
        }
        let mut features = badc::X86Features::NONE;
        let mut no_fp = false;
        for arg in self.isa_args.iter().rev() {
            if let Some(cpu) = arg.strip_prefix("-march=") {
                let named = march(cpu)?;
                if named.covers_baseline() {
                    features = named;
                    self.front.cpu_name = (cpu != "native").then(|| cpu.to_string());
                } else {
                    let text = format!(
                        "`{arg}` is not applied: x86-64 code assumes x86-64-v3, which the CPU lacks"
                    );
                    self.unapplied
                        .push((badc::diag::Code::UNSUPPORTED_OPTION, text));
                }
                break;
            }
        }
        let cpu = features;
        for arg in &self.isa_args.clone() {
            if matches!(&arg[..], "-mno-sse" | "-mgeneral-regs-only") {
                no_fp = true;
                features = features.without_sse(cpu);
                if arg == "-mgeneral-regs-only" {
                    features = features.with_mmx(false);
                }
            } else if matches!(&arg[..], "-msse" | "-msse2") {
                no_fp = false;
            } else if arg == "-mno-mmx" {
                features = features.with_mmx(false);
            } else if matches!(&arg[..], "-mno-sse2" | "-mno-80387" | "-mno-fp-ret-in-387") {
                // Floating point uses SSE2, and `long double` the x87; under
                // `-mno-sse` no code uses either.
                if !no_fp {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{arg}` needs `-mno-sse` before it: badc's floating-point \
                         code uses SSE2 and the x87"
                    )));
                }
            } else if arg == "-mhard-float" {
            } else if arg == "-mskip-rax-setup" {
                let text = format!("`{arg}` is not applied: badc sets `al` before a variadic call");
                self.unapplied
                    .push((badc::diag::Code::IGNORED_OPTIMIZATION_ARGUMENT, text));
            } else if let Some((option, n)) = arg.split_once('=')
                && matches!(
                    option,
                    "-mregparm" | "-mpreferred-stack-boundary" | "-mincoming-stack-boundary"
                )
            {
                self.x86_convention(option, n, arg)?;
            } else if let Some(cpu) = arg.strip_prefix("-mtune=") {
                if !(badc::X86Features::is_cpu(cpu)
                    || matches!(cpu, "generic" | "intel" | "native"))
                {
                    return Err(ParseError::diag(format!(
                        "badc: error: unknown CPU `{cpu}` (-mtune=)"
                    )));
                }
            } else if let Some(ext) = arg.strip_prefix("-mno-") {
                match badc::X86Features::baseline_ext(ext) {
                    Some(true) if no_fp => {}
                    Some(_) => {
                        return Err(ParseError::diag(format!(
                            "badc: error: `{arg}`: x86-64 code assumes x86-64-v3, which \
                             includes the extension"
                        )));
                    }
                    None => {}
                }
                features.disable(ext);
            } else if arg == "-mmmx" {
                features = features.with_mmx(true);
            } else if arg.starts_with("-march=") {
            } else if let Some(ext) = arg.strip_prefix("-m") {
                if matches!(badc::X86Features::classify(ext), badc::X86ExtOption::Absent) {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{arg}`: badc does not implement the extension's \
                         intrinsics"
                    )));
                }
                features.enable(ext);
                no_fp &= !badc::X86Features::needs_sse(ext);
            }
        }
        self.codegen.x86_features = features;
        self.codegen.no_fp_regs = no_fp;
        self.front.x86_isa_chosen = true;
        Ok(())
    }

    /// WebAssembly proposal flags (`-msimd128`, `-mtail-call`, `-matomics`,
    /// `-fwasm-exceptions` and their negated forms), resolved in command-line
    /// order and refused on non-WebAssembly targets.
    fn apply_wasm_isa(&mut self, target: Target) -> Result<(), ParseError> {
        if !target.is_wasm() {
            if let Some(arg) = self.wasm_args.first() {
                return Err(ParseError::diag(format!(
                    "badc: error: `{arg}` is a WebAssembly option; only WebAssembly targets take it"
                )));
            }
            return Ok(());
        }
        let mut simd128 = false;
        let mut tail_call = false;
        let mut exceptions = false;
        let mut atomics = false;
        for arg in &self.wasm_args {
            match arg.as_str() {
                "-msimd128" => simd128 = true,
                "-mno-simd128" => simd128 = false,
                "-mtail-call" => tail_call = true,
                "-mno-tail-call" => tail_call = false,
                "-fwasm-exceptions" => exceptions = true,
                "-fno-wasm-exceptions" => exceptions = false,
                "-matomics" => atomics = true,
                "-mno-atomics" => atomics = false,
                _ => {}
            }
        }
        self.codegen.wasm_simd128 = simd128;
        self.codegen.wasm_tail_call = tail_call;
        self.codegen.wasm_exceptions = exceptions;
        self.codegen.wasm_atomics = atomics;
        Ok(())
    }

    /// `-mregparm=` and the stack-boundary options on x86-64: `-mregparm=`
    /// is an i386 convention; badc keeps the psABI's 16-byte stack
    /// alignment, which satisfies a boundary up to 2^4 at a call and assumes
    /// it on entry.
    fn x86_convention(&mut self, option: &str, n: &str, arg: &str) -> Result<(), ParseError> {
        let range = if option == "-mregparm" { 0..=3 } else { 3..=12 };
        let n = n
            .parse::<u32>()
            .ok()
            .filter(|n| range.contains(n))
            .ok_or_else(|| {
                ParseError::diag(format!(
                    "badc: error: `{arg}` takes {} to {}",
                    range.start(),
                    range.end()
                ))
            })?;
        let why = match option {
            "-mregparm" => "it is an i386 convention",
            _ if n == 4 => return Ok(()),
            "-mpreferred-stack-boundary" if n > 4 => return Ok(()),
            _ => "badc assumes the psABI's 16-byte stack alignment on entry",
        };
        let text = format!("`{arg}` is not applied: {why}");
        self.unapplied
            .push((badc::diag::Code::UNSUPPORTED_OPTION, text));
        Ok(())
    }

    /// gcc's `__pic__` / `__PIC__` and, for the PIE flags, `__pie__` /
    /// `__PIE__` on an ELF target, valued by the last PIC flag; the
    /// Mach-O and PE targets predefine `__PIC__` whatever the flags.
    /// `-D` and `-U` still win.
    fn define_pic_macros(&mut self, target: Target) {
        if target.binary_format() != badc::BinaryFormat::Elf || !self.codegen.fpic {
            return;
        }
        let pic = self.codegen.pic_level;
        let pie = if self.codegen.fpie { pic } else { 0 };
        for (name, value) in [
            ("__pic__", pic),
            ("__PIC__", pic),
            ("__pie__", pie),
            ("__PIE__", pie),
        ] {
            if value != 0 && !self.front.defines.iter().any(|(n, _)| n == name) {
                self.front
                    .defines
                    .push((name.to_string(), value.to_string()));
            }
        }
    }

    /// `-pie` / `-no-pie` pick the form of an executable the link
    /// writes, which `--freestanding` fixes and only ELF leaves open.
    fn check_exec_form(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        if mode != Mode::NativeExecutable || self.compile_only {
            return Ok(());
        }
        if self.freestanding && self.link.pie == Some(true) {
            return Err(ParseError::diag(
                "badc: error: `-pie` contradicts `--freestanding`, whose image is \
                 placed at its link address",
            ));
        }
        let format = target.binary_format();
        if self.link.pie == Some(false) && format != badc::BinaryFormat::Elf {
            return Err(ParseError::diag(format!(
                "badc: error: `-no-pie` places an ELF executable at its link address; \
                 a {} executable is always position-independent",
                format.name()
            )));
        }
        Ok(())
    }

    /// The kernel model rewrites external addresses into sign-extended
    /// 32-bit absolutes, defined by the x86-64 psABI for images linked
    /// in the top 2GB. It shapes relocatable output only, since badc
    /// links no image there, and `-fPIC` contradicts it. `tiny` is an
    /// aarch64 model.
    fn check_code_model(&self, mode: Mode, target: Target) -> Result<(), ParseError> {
        if self.code_model_tiny && target != Target::LinuxAarch64 {
            return Err(ParseError::diag(
                "badc: error: `-mcmodel=tiny` requires an aarch64 ELF target \
                 (--target=linux-aarch64)",
            ));
        }
        if self.codegen.code_model != badc::CodeModel::Kernel {
            return Ok(());
        }
        if target != Target::LinuxX64 {
            return Err(ParseError::diag(
                "badc: error: `-mcmodel=kernel` requires an x86-64 ELF target \
                 (--target=linux-x64)",
            ));
        }
        if self.codegen.fpic {
            return Err(ParseError::diag(
                "badc: error: code model `kernel` does not support \
                 position-independent output (-fPIC/-fPIE)",
            ));
        }
        // Modes that emit no native code (`-E`, --list-symbols, ...)
        // leave the flag inert.
        let emits_native = matches!(
            mode,
            Mode::NativeExecutable | Mode::SharedLibrary | Mode::Jit | Mode::Interp
        );
        if emits_native && !self.compile_only {
            return Err(ParseError::diag(
                "badc: error: `-mcmodel=kernel` shapes relocatable objects; \
                 it requires `-c` or `--ar`",
            ));
        }
        Ok(())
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

/// The checks and groups a `-fsanitize=` list names, and where `all` may
/// stand, for a refusal to show.
fn sanitize_choices() -> String {
    let checks: Vec<&str> = (badc::SanitizerCheck::ALL.iter())
        .map(|c| c.name())
        .collect();
    format!(
        "\n  checks: {}\n  groups: {}\n  `all` (every check): -fno-sanitize=, -fsanitize-trap=, \
         -fno-sanitize-trap=, -fsanitize-recover=, -fno-sanitize-recover=",
        checks.join(", "),
        badc::SanitizerCheck::GROUPS.join(", ")
    )
}

/// gcc's `-fsanitize=` names (GCC manual, "Instrumentation Options").
const GCC_SANITIZERS: &[&str] = &[
    "address",
    "kernel-address",
    "hwaddress",
    "kernel-hwaddress",
    "pointer-compare",
    "pointer-subtract",
    "shadow-call-stack",
    "thread",
    "leak",
    "undefined",
    "shift",
    "shift-exponent",
    "shift-base",
    "integer-divide-by-zero",
    "unreachable",
    "vla-bound",
    "null",
    "return",
    "signed-integer-overflow",
    "bounds",
    "bounds-strict",
    "alignment",
    "object-size",
    "float-divide-by-zero",
    "float-cast-overflow",
    "nonnull-attribute",
    "returns-nonnull-attribute",
    "bool",
    "enum",
    "vptr",
    "pointer-overflow",
    "builtin",
];

/// Apply a `-fsanitize` family option to `s`, a list of checks and groups.
/// Enabling a gcc sanitizer badc does not implement returns its name, for
/// the caller to report; enabling any other name that is neither a check
/// nor a group is refused; disabling, trapping or recovering one is
/// accepted, as it is never on. `all`, as an empty list, names every check
/// where checks are turned off, trapped or recovered; it enables nothing,
/// so `-fsanitize=all` is refused.
fn sanitize_option(s: &mut badc::Sanitize, arg: &str) -> Result<Vec<String>, ParseError> {
    let (flag, list) = arg.split_once('=').unwrap_or((arg, ""));
    let every = (badc::SanitizerCheck::ALL.iter()).fold(0, |m, c| m | c.bit());
    let mut bits = 0;
    let mut absent = Vec::new();
    for name in list.split(',').filter(|n| !n.is_empty()) {
        match badc::SanitizerCheck::named(name) {
            Some(b) => bits |= b,
            None if GCC_SANITIZERS.contains(&name) => {
                if flag == "-fsanitize" {
                    absent.push(name.to_string());
                }
            }
            None if name == "all" && flag == "-fsanitize" => {
                return Err(ParseError::plain(format!(
                    "badc: error: -fsanitize=all: `all` enables no check; name the checks or \
                     a group{}",
                    sanitize_choices()
                )));
            }
            None if name == "all" => bits |= every,
            None if flag.starts_with("-fno-") => {}
            None => {
                return Err(ParseError::plain(format!(
                    "badc: error: {flag}={name}: `{name}` is neither a check nor a group{}",
                    sanitize_choices()
                )));
            }
        }
    }
    let some = if list.is_empty() { every } else { bits };
    match flag {
        "-fsanitize" if !list.is_empty() => s.enabled |= bits,
        "-fno-sanitize" => s.enabled &= !some,
        "-fsanitize-trap" | "-fsanitize-undefined-trap-on-error" => s.trap |= some,
        "-fno-sanitize-trap" => s.trap &= !some,
        "-fsanitize-recover" => s.recover |= some,
        "-fno-sanitize-recover" => s.recover &= !some,
        _ => return Err(ParseError::plain(format!("badc: unknown option `{arg}`"))),
    }
    Ok(absent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(args: &[&str]) -> Vec<String> {
        core::iter::once("badc")
            .chain(args.iter().copied())
            .map(String::from)
            .collect()
    }

    /// The options `args` parses to. Panics on any other outcome.
    fn parse(args: &[&str]) -> Cli {
        match parse_args(argv(args)) {
            Ok(Parsed::Run(cli)) => *cli,
            other => panic!("{args:?}: expected a run, got {}", outcome(&other)),
        }
    }

    /// The diagnostic and the status the driver exits with for a
    /// rejected command line.
    fn reject(args: &[&str]) -> (String, i32) {
        match parse_args(argv(args)) {
            Err(e) => (e.message, ParseError::STATUS),
            other => panic!("{args:?}: expected a rejection, got {}", outcome(&other)),
        }
    }

    fn outcome(o: &Result<Parsed, ParseError>) -> String {
        match o {
            Ok(Parsed::Run(_)) => "a run".to_string(),
            Ok(Parsed::Print(_)) => "printed text".to_string(),
            Ok(Parsed::Install { .. }) => "an install".to_string(),
            Ok(Parsed::Diagnostics(_)) => "catalog text".to_string(),
            Ok(Parsed::PrintFileName(_)) => "a file name".to_string(),
            Ok(Parsed::EmitRuntimeSets(_)) => "runtime sets".to_string(),
            Ok(Parsed::VerifyRuntimeSets) => "a runtime set check".to_string(),
            Err(e) => format!("a rejection: {}", e.message),
        }
    }

    /// Targets every lane resolves the same way, so the checks that
    /// depend on one do not follow the build host.
    const X64: &str = "--target=linux-x64";
    const A64: &str = "--target=linux-aarch64";

    #[test]
    fn output_path_takes_a_separate_operand() {
        assert_eq!(
            parse(&["-o", "out.bin", "a.c"]).output_path.unwrap(),
            PathBuf::from("out.bin")
        );
        assert_eq!(
            reject(&["-o"]),
            ("badc: error: -o requires a path argument".to_string(), 1)
        );
    }

    #[test]
    fn compile_only_has_two_spellings() {
        assert!(parse(&["-c", "a.c"]).compile_only);
        assert!(parse(&["--compile-only", "a.c"]).compile_only);
        assert!(!parse(&["a.c"]).compile_only);
    }

    #[test]
    fn defines_and_undefines_take_both_spellings() {
        let cli = parse(&["-DA", "-DB=2", "-D", "C=3", "-UD", "-U", "E", "a.c"]);
        assert_eq!(
            cli.front.defines,
            vec![
                ("A".to_string(), "1".to_string()),
                ("B".to_string(), "2".to_string()),
                ("C".to_string(), "3".to_string()),
            ]
        );
        assert_eq!(cli.front.undefines, vec!["D".to_string(), "E".to_string()]);
        assert_eq!(
            reject(&["-D"]),
            ("badc: error: -D requires NAME[=VALUE]".to_string(), 1)
        );
        assert_eq!(
            reject(&["-U"]),
            ("badc: error: -U requires a NAME".to_string(), 1)
        );
    }

    /// The driver's `-S` compiles as `-c` does and writes the listing; ld's
    /// `-S` is reached through `-Wl,` or `--strip-debug`.
    #[test]
    fn driver_dash_s_lists_and_ld_dash_s_strips_debug() {
        let cli = parse(&["-S", "a.c"]);
        assert!(cli.assembly && cli.compile_only && !cli.link.strip_debug);
        assert!(parse(&["-Wl,-S", "a.o"]).link.strip_debug);
        assert!(parse(&["--strip-debug", "a.o"]).link.strip_debug);
    }

    /// The inline model follows the edition: GNU89's before C99, 6.7.4's from
    /// C99 on, unless `-fgnu89-inline` or `-fno-gnu89-inline` names one.
    #[test]
    fn the_edition_picks_the_inline_model() {
        let gnu89 = |args: &[&str]| parse(args).front.compile_options("a.c").gnu89_inline;
        for std in ["-std=gnu89", "-std=c90", "-std=iso9899:199409"] {
            assert!(gnu89(&[std, "a.c"]), "{std}");
            assert!(!gnu89(&[std, "-fno-gnu89-inline", "a.c"]), "{std}");
        }
        for std in ["-std=gnu99", "-std=c17", "-std=c23"] {
            assert!(!gnu89(&[std, "a.c"]), "{std}");
            assert!(gnu89(&[std, "-fgnu89-inline", "a.c"]), "{std}");
        }
        assert!(!gnu89(&["a.c"]));
    }

    /// A `--jit` / `--interp` program takes everything after its input, as
    /// `tcc -run` does, and `--` ends badc's arguments; with no input
    /// before it, the first argument after `--` is the input.
    #[test]
    fn a_run_takes_the_arguments_after_its_input() {
        let cli = parse(&["--interp", "-O", "p.c", "-v", "q.c", "--", "-x"]);
        assert_eq!(cli.positional[1..], ["p.c", "-v", "q.c", "--", "-x"]);
        assert_eq!(cli.program_args_from, Some(2));
        let cli = parse(&["--interp", "p.c", "--", "-v"]);
        assert_eq!(cli.positional[1..], ["p.c", "-v"]);
        assert_eq!(cli.program_args_from, Some(2));
        let cli = parse(&["--interp", "--", "p.c", "-o", "x"]);
        assert_eq!(cli.positional[1..], ["p.c", "-o", "x"]);
        assert_eq!(cli.program_args_from, Some(2));
        assert_eq!(parse(&["--interp", "p.c"]).program_args_from, None);
        let cli = parse(&["--jit", "p.c", "h.o", "libl.a", "x.o.txt", "h.o"]);
        assert_eq!(
            cli.positional[1..],
            ["p.c", "h.o", "libl.a", "x.o.txt", "h.o"]
        );
        assert_eq!(cli.program_args_from, Some(4));
        let cli = parse(&["--interp", "p.c", "h.o"]);
        assert_eq!(cli.program_args_from, Some(2));
        let (message, _) = reject(&["a.c", "--", "-x"]);
        assert!(message.contains("`--` passes arguments"), "{message}");
    }

    #[test]
    fn include_paths_keep_the_two_scopes_apart() {
        let cli = parse(&[
            "-Iinc",
            "-I",
            "inc2",
            "-iquoteq",
            "-iquote",
            "q2",
            "-isystems",
            "-isystem",
            "s2",
            "a.c",
        ]);
        assert_eq!(
            cli.front.isystem_paths,
            vec!["s".to_string(), "s2".to_string()]
        );
        assert_eq!(
            cli.front.include_paths,
            vec!["inc".to_string(), "inc2".to_string()]
        );
        assert_eq!(
            cli.front.quote_include_paths,
            vec!["q".to_string(), "q2".to_string()]
        );
        assert_eq!(
            reject(&["-I"]),
            ("badc: error: -I requires a path argument".to_string(), 1)
        );
        assert_eq!(
            reject(&["-iquote"]),
            (
                "badc: error: -iquote requires a path argument".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["-isystem"]),
            (
                "badc: error: -isystem requires a path argument".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["-include"]),
            (
                "badc: error: -include requires a header name".to_string(),
                1
            )
        );
    }

    #[test]
    fn libraries_take_both_spellings() {
        let cli = parse(&["-Ldir", "-L", "dir2", "-lm", "-l", "c", "a.c"]);
        assert_eq!(
            cli.link.library_paths,
            vec!["dir".to_string(), "dir2".to_string()]
        );
        assert_eq!(
            cli.link.markers,
            [
                (1, LinkMarker::Lib("m".to_string())),
                (1, LinkMarker::Lib("c".to_string()))
            ]
        );
        assert_eq!(
            reject(&["-L"]),
            ("badc: error: -L requires a directory".to_string(), 1)
        );
        assert_eq!(
            reject(&["-l"]),
            ("badc: error: -l requires a library name".to_string(), 1)
        );
    }

    #[test]
    fn every_optimization_level_selects_the_one_optimizer() {
        for flag in [
            "-O",
            "-O1",
            "-O2",
            "-O3",
            "-Os",
            "-Oz",
            "-Ofast",
            "-Og",
            "--optimize",
        ] {
            assert!(parse(&[flag, "a.c"]).front.optimize, "{flag}");
        }
        assert!(!parse(&["-O2", "-O0", "a.c"]).front.optimize);
        assert!(parse(&["-O0", "-O2", "a.c"]).front.optimize);
    }

    /// Whether `--zig-mode=<mode>`, with the `-O` options `extra`, selects the optimizer.
    #[cfg(feature = "zig")]
    fn zig_mode_optimizes(mode: &str, extra: &[&str]) -> bool {
        let flag = format!("--zig-mode={mode}");
        parse(&[&[flag.as_str()][..], extra, &["a.zig"]].concat())
            .front
            .optimize
    }

    #[cfg(feature = "zig")]
    #[test]
    fn the_zig_debug_mode_leaves_the_optimizer_off() {
        assert!(!zig_mode_optimizes("debug", &[]));
        assert!(zig_mode_optimizes("debug", &["-O"]));
    }

    #[cfg(feature = "zig")]
    #[test]
    fn the_zig_release_safe_mode_selects_the_optimizer() {
        assert!(zig_mode_optimizes("release-safe", &[]));
    }

    #[cfg(feature = "zig")]
    #[test]
    fn the_zig_release_fast_mode_selects_the_optimizer() {
        assert!(zig_mode_optimizes("release-fast", &[]));
    }

    #[cfg(feature = "zig")]
    #[test]
    fn the_zig_release_small_mode_selects_the_optimizer() {
        assert!(zig_mode_optimizes("release-small", &[]));
    }

    /// An `-O0` on the command line, before or after the mode, keeps the
    /// optimizer off under a release mode.
    #[cfg(feature = "zig")]
    #[test]
    fn an_explicit_o0_overrides_a_zig_release_mode() {
        assert!(!zig_mode_optimizes("release-fast", &["-O0"]));
        assert!(
            !parse(&["-O0", "--zig-mode=release-small", "a.zig"])
                .front
                .optimize
        );
    }

    #[test]
    fn debug_info_is_last_flag_wins() {
        assert!(parse(&["-g", "a.c"]).codegen.emit_debug_info);
        assert!(parse(&["--debug", "a.c"]).codegen.emit_debug_info);
        assert!(!parse(&["-g", "-g0", "a.c"]).codegen.emit_debug_info);
        assert!(parse(&["-g0", "-g", "a.c"]).codegen.emit_debug_info);
    }

    /// Every level above 0 selects the one amount of detail badc emits,
    /// and every `-gdwarf` spelling that names a version badc writes is
    /// silent. `-gdwarf` names no version, so a version named earlier on
    /// the line stands.
    #[test]
    fn the_debug_family_selects_debug_info_without_a_report() {
        for flag in ["-g1", "-g2", "-g3", "-ggdb", "-ggdb1", "-ggdb3", "-gdwarf"] {
            let cli = parse(&[flag, "a.c"]);
            assert!(cli.codegen.emit_debug_info, "{flag}");
            assert!(cli.diagnostics.is_empty(), "{flag}: {:?}", cli.diagnostics);
        }
        for flag in ["-g0", "-ggdb0"] {
            assert!(!parse(&[flag, "a.c"]).codegen.emit_debug_info, "{flag}");
        }
        // The format and the construct set badc already produces, and
        // neither turns debug information on by itself.
        for flag in ["-gdwarf32", "-gstrict-dwarf", "-gno-strict-dwarf"] {
            let cli = parse(&["-g", flag, "a.c"]);
            assert!(cli.codegen.emit_debug_info, "{flag}");
            assert!(cli.diagnostics.is_empty(), "{flag}: {:?}", cli.diagnostics);
            assert!(!parse(&[flag, "a.c"]).codegen.emit_debug_info, "{flag}");
        }
    }

    /// A version badc does not write is accepted; the report names what
    /// is emitted instead so the object is not taken for what was asked.
    #[test]
    fn a_dwarf_version_badc_does_not_emit_is_accepted_and_reported() {
        for flag in ["-gdwarf-2", "-gdwarf-3", "-gdwarf-5"] {
            let cli = parse(&[flag, "a.c"]);
            assert!(cli.codegen.emit_debug_info, "{flag}");
            assert_eq!(cli.diagnostics.len(), 1, "{flag}: {:?}", cli.diagnostics);
            assert!(
                cli.diagnostics[0].contains(&format!("`{flag}` asks for DWARF version"))
                    && cli.diagnostics[0].ends_with("[B7011] [-Wdwarf-output]"),
                "{flag}: {:?}",
                cli.diagnostics
            );
        }
        // Last spelling wins, and a line that writes no DWARF reports
        // nothing.
        assert!(
            parse(&["-gdwarf-5", "-gdwarf-4", "a.c"])
                .diagnostics
                .is_empty()
        );
        assert_eq!(
            parse(&["-gdwarf-4", "-gdwarf-5", "a.c"]).diagnostics.len(),
            1
        );
        assert!(parse(&["-gdwarf-5", "-g0", "a.c"]).diagnostics.is_empty());
        // A mode that writes no object or image writes no DWARF either.
        for mode in ["-E", "--jit", "--interp", "--dump-native-link"] {
            assert!(
                parse(&[mode, "-gdwarf-5", "a.c"]).diagnostics.is_empty(),
                "{mode}"
            );
        }
        assert_eq!(parse(&["-g", "-gdwarf64", "a.c"]).diagnostics.len(), 1);
        assert!(parse(&["-gdwarf64", "a.c"]).diagnostics.is_empty());
    }

    /// The report is a catalog row, so the `-W` family reaches it
    /// wherever on the line it is written.
    #[test]
    fn the_dwarf_report_follows_the_w_family() {
        for args in [
            &["-gdwarf-5", "-Wno-dwarf-output", "a.c"][..],
            &["-Wno-dwarf-output", "-gdwarf-5", "a.c"],
            &["-w", "-gdwarf-5", "a.c"],
        ] {
            assert!(parse(args).diagnostics.is_empty(), "{args:?}");
        }
        for args in [
            &["-gdwarf-5", "-Werror", "a.c"][..],
            &["-Werror", "-gdwarf-5", "a.c"],
            &["-Werror=dwarf-output", "-gdwarf-5", "a.c"],
        ] {
            let (message, status) = reject(args);
            assert_eq!(status, 1, "{args:?}");
            assert!(
                message.contains("error: `-gdwarf-5` asks for DWARF version 5")
                    && message.ends_with("badc: error: warnings treated as errors"),
                "{args:?}: {message}"
            );
        }
    }

    /// gcc options badc takes without a setting of its own: a request its
    /// output satisfies is silent, an optimization it does not follow is
    /// `ignored-optimization-argument`, and instrumentation it does not emit
    /// is `unsupported-option`, an error `-Wno-error=` lowers.
    /// gcc's diagnostic-presentation options are taken: the layout ones
    /// change nothing, a format other than text is refused, and the color
    /// one decides whether diagnostics are colored.
    #[test]
    fn diagnostic_presentation_options_are_taken() {
        for flag in [
            "-fdiagnostics-show-context=2",
            "-fmessage-length=0",
            "-fdiagnostics-show-option",
            "-fno-diagnostics-show-caret",
            "-fdiagnostics-format=text",
            "-fdiagnostics-urls=never",
        ] {
            assert!(
                parse(&["-Wall", flag, "-c", "a.c"]).diagnostics.is_empty(),
                "{flag}"
            );
        }
        let (message, status) = reject(&["-fdiagnostics-format=json", "-c", "a.c"]);
        assert!(
            status == 1 && message.contains("[-Wunsupported-option]"),
            "{message}"
        );
        let (message, _) = reject(&["-fdiagnostics-color=maybe", "-c", "a.c"]);
        assert!(
            message.contains("takes `always`, `never` or `auto`"),
            "{message}"
        );
        assert_eq!(
            parse(&["-fdiagnostics-color", "-c", "a.c"]).color,
            Some(true)
        );
        assert_eq!(
            parse(&["-fno-diagnostics-color", "-c", "a.c"]).color,
            Some(false)
        );
        assert_eq!(
            parse(&["-fdiagnostics-color=auto", "-c", "a.c"]).color,
            None
        );
        // The line's own warnings follow its choice, wherever it stands.
        let warning = |choice| parse(&["-fno-reorder-blocks", choice, "-c", "a.c"]).diagnostics;
        assert!(warning("-fdiagnostics-color=always")[0].contains("\u{1b}["));
        assert!(!warning("-fdiagnostics-color=never")[0].contains("\u{1b}["));
    }

    #[test]
    fn gcc_options_badc_does_not_follow_are_reported_by_kind() {
        for flag in [
            "-fno-common",
            "-fno-delete-null-pointer-checks",
            "-fno-gcse",
            "-fno-tree-loop-im",
            "-falign-jumps=1",
            "-falign-loops=0",
            "-fno-var-tracking",
            "--param=asan-stack=1",
            "-fno-sanitize=kernel-address",
            "-fsanitize-trap=thread",
        ] {
            assert!(parse(&[flag, "-c", "a.c"]).diagnostics.is_empty(), "{flag}");
        }
        let warned = parse(&["-fno-reorder-blocks", "-falign-loops=32", "-c", "a.c"]).diagnostics;
        assert!(
            warned.len() == 2
                && (warned.iter()).all(|d| d.contains("[-Wignored-optimization-argument]")),
            "{warned:?}"
        );
        for flag in [
            "-fprofile-arcs",
            "-fsanitize-coverage=trace-pc",
            "-fsanitize=kernel-address",
            "-fzero-call-used-regs=used-gpr",
        ] {
            let (message, status) = reject(&[flag, "-c", "a.c"]);
            assert!(
                status == 1 && message.contains("[-Wunsupported-option]"),
                "{flag}: {message}"
            );
            let lowered = parse(&[
                "-Werror",
                flag,
                "-Wno-error=unsupported-option",
                "-c",
                "a.c",
            ]);
            assert!(
                lowered.diagnostics[0].contains("warning: `"),
                "{flag}: {:?}",
                lowered.diagnostics
            );
        }
        let (message, _) = reject(&["-fsanitize=kernel-adress", "-c", "a.c"]);
        assert!(
            message.contains("`kernel-adress` is neither a check nor a group"),
            "{message}"
        );
        assert!(
            reject(&["-falign-jumps=x", "-c", "a.c"])
                .0
                .contains("takes an alignment")
        );
    }

    /// The register-file options the kernel orders after `-mno-sse` ask for
    /// what it already withholds; before it they are refused. Under `-m16` /
    /// `-m32`, which only assemble, the C options select nothing; on x86-64
    /// a stack boundary below the psABI's is not applied.
    #[test]
    fn x86_register_file_and_convention_options() {
        let line = [
            X64,
            "-mno-sse",
            "-mno-mmx",
            "-mno-sse2",
            "-mno-3dnow",
            "-mno-avx",
            "-mno-80387",
            "-mno-fp-ret-in-387",
            "-mhard-float",
            "-c",
            "a.c",
        ];
        assert!(parse(&line).diagnostics.is_empty());
        let (message, _) = reject(&[X64, "-mno-80387", "-mno-sse", "-c", "a.c"]);
        assert!(
            message.contains("`-mno-80387` needs `-mno-sse` before it"),
            "{message}"
        );
        let asm = [
            X64,
            "-m32",
            "-march=i386",
            "-mregparm=3",
            "-mpreferred-stack-boundary=2",
            "-c",
            "a.S",
        ];
        assert!(parse(&asm).diagnostics.is_empty());
        let (message, _) = reject(&[X64, "-mpreferred-stack-boundary=3", "-c", "a.c"]);
        assert!(
            message.contains("16-byte stack alignment on entry"),
            "{message}"
        );
        assert!(
            parse(&[X64, "-mpreferred-stack-boundary=4", "-c", "a.c"])
                .diagnostics
                .is_empty()
        );
        let (message, _) = reject(&[X64, "-mregparm=3", "-c", "a.c"]);
        assert!(message.contains("an i386 convention"), "{message}");
        let warned = parse(&[X64, "-mskip-rax-setup", "-c", "a.c"]).diagnostics;
        assert!(
            warned[0].contains("[-Wignored-optimization-argument]"),
            "{warned:?}"
        );
        for flag in ["-mskip-rax-setup", "-mregparm=3", "-mno-80387"] {
            let (message, _) = reject(&[A64, flag, "-c", "a.c"]);
            assert!(
                message.contains(&format!("`{flag}` is an x86 option")),
                "{message}"
            );
        }
        for flag in ["-mlittle-endian", "-mabi=lp64"] {
            assert!(
                parse(&[A64, flag, "-c", "a.c"]).diagnostics.is_empty(),
                "{flag}"
            );
            assert!(
                reject(&[X64, flag, "-c", "a.c"])
                    .0
                    .contains("is an AArch64 option"),
                "{flag}"
            );
        }
    }

    /// A spelling that names no request is refused.
    /// The `-g` spellings badc does not implement stay unknown options:
    /// each changes the file set or the section contents, so accepting
    /// one would produce output the caller did not ask for.
    #[test]
    fn a_debug_spelling_that_names_no_request_is_rejected() {
        for (flag, message) in [
            (
                "-gdwarf-1",
                "badc: error: dwarf version 1 is not supported (supported: 2 .. 5)",
            ),
            (
                "-gdwarf-6",
                "badc: error: dwarf version 6 is not supported (supported: 2 .. 5)",
            ),
            // Leading zeros are digits; the message names the number they
            // spell.
            (
                "-gdwarf-006",
                "badc: error: dwarf version 6 is not supported (supported: 2 .. 5)",
            ),
            ("-gdwarf-", "badc: error: missing argument to `-gdwarf-`"),
            (
                "-gdwarf-4x",
                "badc: error: argument to `-gdwarf-` should be a non-negative integer",
            ),
            (
                "-gdwarf-aranges",
                "badc: error: argument to `-gdwarf-` should be a non-negative integer",
            ),
            (
                "-g4",
                "badc: error: debug output level `4` is too high (0 .. 3)",
            ),
            (
                "-ggdb9",
                "badc: error: debug output level `9` is too high (0 .. 3)",
            ),
            (
                "-gsplit-dwarf",
                "badc: error: unknown option `-gsplit-dwarf`",
            ),
            ("-gz", "badc: error: unknown option `-gz`"),
            ("-gdwarfx", "badc: error: unknown option `-gdwarfx`"),
        ] {
            assert_eq!(reject(&[flag, "a.c"]), (message.to_string(), 1), "{flag}");
        }
    }

    #[test]
    fn target_selects_the_image_format() {
        assert_eq!(parse(&[X64, "a.c"]).target, Target::LinuxX64);
        assert_eq!(parse(&[A64, "a.c"]).target, Target::LinuxAarch64);
        assert_eq!(
            parse(&["--target=windows-x64", "a.c"]).target,
            Target::WindowsX64
        );
        assert!(reject(&["--target=nope", "a.c"]).0.contains("nope"));
    }

    /// `--jit` runs what it lowers in this process, so it takes only the
    /// target this host runs; another OS on the same architecture is
    /// another calling convention, data model and C library. `--interp`
    /// takes every target.
    #[test]
    fn jit_takes_only_the_target_this_host_runs() {
        for target in Target::ALL {
            let spec = format!("--target={}", target.id_str());
            if Target::native_host() == Some(target) {
                assert_eq!(parse(&["--jit", &spec, "a.c"]).target, target);
            } else {
                let (message, _) = reject(&["--jit", &spec, "a.c"]);
                assert!(
                    message.contains("`--jit` runs the program in this process")
                        && message.contains(&spec),
                    "{spec}: {message}"
                );
            }
            assert_eq!(parse(&["--interp", &spec, "a.c"]).target, target);
        }
        if Target::native_host().is_some() {
            assert_eq!(parse(&["--jit", "a.c"]).mode, Mode::Jit);
        }
    }

    /// The catalog text `args` prints. Panics on any other outcome.
    fn catalog(args: &[&str]) -> String {
        match parse_args(argv(args)) {
            Ok(Parsed::Diagnostics(text)) => text,
            other => panic!("{args:?}: expected catalog text, got {}", outcome(&other)),
        }
    }

    #[test]
    fn list_diagnostics_prints_every_row() {
        let text = catalog(&["--list-diagnostics"]);
        assert_eq!(text.lines().count(), badc::diag::rows().count() + 1);
        assert!(text.contains("B7001  unknown-argument"));
    }

    #[test]
    fn explain_takes_a_name_an_alias_or_a_code() {
        for selector in ["unknown-argument", "D9002", "B7001"] {
            let text = catalog(&["--explain", selector]);
            assert!(text.starts_with("B7001 unknown-argument\n"), "{selector}");
        }
        assert!(catalog(&["--explain=B7001"]).starts_with("B7001 unknown-argument\n"));
    }

    #[test]
    fn an_unknown_diagnostic_selector_is_refused() {
        assert_eq!(
            reject(&["--explain", "no-such-thing"]),
            (
                "badc: error: unknown diagnostic `no-such-thing`".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["--explain"]),
            (
                "badc: error: --explain requires a diagnostic name, alias or `B` code".to_string(),
                1
            )
        );
    }

    /// The level `sel` reports at after `args`.
    fn level(args: &[&str], sel: &str) -> badc::diag::Level {
        let code = badc::diag::Code::from_selector(sel).expect("a catalog row");
        parse(args).front.diag.level(code)
    }

    #[test]
    fn vla_larger_than_takes_a_byte_size_and_keeps_the_w_grammar() {
        use badc::diag::Level;
        let bound = |args: &[&str]| parse(args).front.vla_larger_than;
        assert_eq!(bound(&["a.c"]), None);
        assert_eq!(bound(&["-Wvla-larger-than=1", "a.c"]), Some(1));
        assert_eq!(bound(&["-Wvla-larger-than=4KiB", "a.c"]), Some(4096));
        let sel = "vla-larger-than";
        assert_eq!(level(&["a.c"], sel), Level::Ignore);
        assert_eq!(level(&["-Wvla-larger-than=1", "a.c"], sel), Level::Warning);
        assert_eq!(
            level(&["-Wvla-larger-than=1", "-Wno-vla-larger-than", "a.c"], sel),
            Level::Ignore
        );
        assert_eq!(
            level(
                &["-Wvla-larger-than=1", "-Werror=vla-larger-than=", "a.c"],
                sel
            ),
            Level::Error
        );
    }

    #[test]
    fn frame_larger_than_takes_a_byte_size_and_keeps_the_w_grammar() {
        use badc::diag::Level;
        let bound = |args: &[&str]| parse(args).codegen.frame_larger_than;
        assert_eq!(bound(&["a.c"]), None);
        assert_eq!(bound(&["-Wframe-larger-than=2048", "a.c"]), Some(2048));
        assert_eq!(bound(&["-Wframe-larger-than=0", "a.c"]), Some(0));
        assert_eq!(bound(&["-Wframe-larger-than=4KiB", "a.c"]), Some(4096));
        assert_eq!(bound(&["-Wframe-larger-than=1kB", "a.c"]), Some(1000));
        assert_eq!(bound(&["-Wframe-larger-than=2MiB", "a.c"]), Some(2 << 20));
        let sel = "frame-larger-than";
        assert_eq!(
            level(&["-Wframe-larger-than=2048", "a.c"], sel),
            Level::Warning
        );
        assert_eq!(
            level(
                &["-Wframe-larger-than=2048", "-Wno-frame-larger-than", "a.c"],
                sel
            ),
            Level::Ignore
        );
        assert_eq!(
            level(
                &["-Wno-frame-larger-than", "-Wframe-larger-than=2048", "a.c"],
                sel
            ),
            Level::Warning
        );
        assert_eq!(
            level(
                &[
                    "-Werror=frame-larger-than",
                    "-Wframe-larger-than=2048",
                    "a.c"
                ],
                sel
            ),
            Level::Error
        );
        assert_eq!(
            level(&["-Werror", "-Wframe-larger-than=2048", "a.c"], sel),
            Level::Error
        );
        // The selector spelled with the `=` the option carries names the row too.
        assert_eq!(
            level(&["-Wno-frame-larger-than=", "a.c"], sel),
            Level::Ignore
        );
        for arg in [
            "-Wframe-larger-than",
            "-Wframe-larger-than=",
            "-Wframe-larger-than=big",
            "-Wframe-larger-than=2048x",
            "-Wframe-larger-than=99999999999999999999",
        ] {
            let (message, status) = reject(&[arg, "a.c"]);
            assert!(message.contains("takes a byte size"), "{arg}: {message}");
            assert_eq!(status, ParseError::STATUS, "{arg}");
        }
    }

    #[test]
    fn a_selector_names_one_row_by_name_alias_or_code() {
        use badc::diag::Level;
        // `attributes` carries the gcc alias `ignored-attributes` and the
        // code B2008; all three spellings reach the same row.
        for sel in ["attributes", "ignored-attributes", "B2008"] {
            assert_eq!(
                level(&[&format!("-Wno-{sel}"), "a.c"], "attributes"),
                Level::Ignore,
                "-Wno-{sel}"
            );
        }
    }

    #[test]
    fn the_warning_options_set_the_level_they_name() {
        use badc::diag::Level;
        // A row a group turns on is off until the group is asked for.
        assert_eq!(level(&["a.c"], "unused-variable"), Level::Ignore);
        assert_eq!(level(&["-Wall", "a.c"], "unused-variable"), Level::Warning);
        assert_eq!(level(&["-Wextra", "a.c"], "unused-variable"), Level::Ignore);
        assert_eq!(
            level(&["-Wextra", "a.c"], "unused-parameter"),
            Level::Warning
        );
        assert_eq!(
            level(&["-Wunused-variable", "a.c"], "unused-variable"),
            Level::Warning
        );
        // Options apply in the order written, so a later one wins.
        assert_eq!(
            level(&["-Wall", "-Wno-unused-variable", "a.c"], "unused-variable"),
            Level::Ignore
        );
        assert_eq!(
            level(&["-Wno-all", "-Wall", "a.c"], "return-type"),
            Level::Warning
        );
        // `-w` silences what is on; `-Werror` raises it.
        assert_eq!(level(&["a.c"], "pointer-sign"), Level::Warning);
        assert_eq!(level(&["-w", "a.c"], "pointer-sign"), Level::Ignore);
        assert_eq!(level(&["-Werror", "a.c"], "pointer-sign"), Level::Error);
        assert_eq!(
            level(&["-Werror", "-Wno-error", "a.c"], "pointer-sign"),
            Level::Warning
        );
        // `-Werror=<sel>` enables the row as well as raising it; the
        // `-Wno-error=` form puts one row back while `-Werror` stands.
        assert_eq!(
            level(&["-Werror=unused-variable", "a.c"], "unused-variable"),
            Level::Error
        );
        let one_back = ["-Werror", "-Wno-error=pointer-sign", "a.c"];
        assert_eq!(level(&one_back, "pointer-sign"), Level::Warning);
    }

    /// A row that is an error by default, as `-Wint-conversion` is, under
    /// each option combination, with the level gcc 16 gives it.
    #[test]
    fn a_default_error_follows_gccs_options() {
        use badc::diag::Level::{Error, Ignore, Warning};
        #[rustfmt::skip]
        let cases = [
            (&[][..], Error),
            (&["-Wno-error=int-conversion"], Warning),
            (&["-Wno-int-conversion"], Ignore),
            (&["-Wno-error"], Error),
            (&["-w"], Error),
            (&["-fpermissive"], Warning),
            (&["-fpermissive", "-fno-permissive"], Error),
            (&["-fpermissive", "-Wint-conversion"], Warning),
            (&["-fpermissive", "-Werror"], Error),
            (&["-fpermissive", "-Werror=int-conversion"], Error),
            (&["-fpermissive", "-w"], Ignore),
            (&["-Werror", "-Wno-error=int-conversion"], Warning),
            (&["-Wno-error=int-conversion", "-Werror"], Warning),
            (&["-Wno-error=int-conversion", "-Werror=int-conversion"], Error),
            (&["-Werror=int-conversion", "-Wno-error=int-conversion"], Warning),
            (&["-Wno-error=int-conversion", "-Wint-conversion"], Warning),
            (&["-Wno-int-conversion", "-Wint-conversion"], Error),
            (&["-Wno-int-conversion", "-Werror"], Ignore),
            (&["-Wno-error=int-conversion", "-w"], Ignore),
            (&["-Wall", "-Wextra", "-Wpedantic"], Error),
            (&["-pedantic-errors"], Error),
            (&["-Wno-error=int-conversion", "-pedantic-errors"], Warning),
        ];
        for (args, want) in cases {
            let args = [args, &["a.c"]].concat();
            assert_eq!(level(&args, "int-conversion"), want, "{args:?}");
        }
        for row in [
            "implicit-int",
            "return-mismatch",
            "incompatible-pointer-types",
        ] {
            assert_eq!(level(&["-fpermissive", "a.c"], row), Warning, "{row}");
            let (off, on) = (format!("-Wno-{row}"), format!("-W{row}"));
            assert_eq!(level(&[off.as_str(), on.as_str(), "a.c"], row), Error);
        }
    }

    /// cl compiles each row gcc 14's `-fpermissive` lowers with a warning, or
    /// none, so `--msvc` reports them as warnings; `-fno-permissive` and
    /// `-Werror=<sel>` make them errors again, before or after it.
    #[test]
    fn msvc_takes_cls_levels_for_the_permissive_rows() {
        use badc::diag::Level::{Error, Warning};
        const WIN: &str = "--target=windows-x64";
        for row in [
            "int-conversion",
            "implicit-int",
            "return-mismatch",
            "incompatible-pointer-types",
        ] {
            let error = format!("-Werror={row}");
            assert_eq!(level(&[WIN, "a.c"], row), Error, "{row}");
            assert_eq!(level(&[WIN, "--msvc", "a.c"], row), Warning, "{row}");
            for args in [
                [WIN, "--msvc", "-fno-permissive", "a.c"],
                [WIN, "-fno-permissive", "--msvc", "a.c"],
                [WIN, "--msvc", error.as_str(), "a.c"],
            ] {
                assert_eq!(level(&args, row), Error, "{args:?}");
            }
        }
    }

    #[test]
    fn an_unknown_warning_selector_is_refused() {
        // A name no compiler defines is refused, except in `-Wno-`, which
        // asks for nothing badc reports.
        for arg in [
            "-Wsuch-warning",
            "-Werror=such-warning",
            "-Wno-error=such-warning",
        ] {
            assert_eq!(
                reject(&[arg, "a.c"]),
                (format!("badc: error: unknown warning option `{arg}`"), 1),
            );
        }
        let cli = parse(&["-Wno-such-warning", "a.c"]);
        assert!(cli.diagnostics.is_empty(), "{:?}", cli.diagnostics);
    }

    /// A warning another compiler defines and badc does not implement is taken:
    /// turned on, it reports that it has no effect, under the `-W` grammar
    /// of its row; turned off, it already holds.
    #[test]
    fn a_warning_badc_does_not_implement_is_taken_and_reported() {
        let reported = |args: &[&str]| parse(args).diagnostics;
        for arg in ["-Wshadow", "-Werror=cast-align", "-Wimplicit-fallthrough=3"] {
            let lines = reported(&[arg, "a.c"]);
            assert_eq!(lines.len(), 1, "{arg}: {lines:?}");
            assert!(
                lines[0].contains(&format!("`{arg}` names a gcc or clang warning"))
                    && lines[0].ends_with("[B7012] [-Wunimplemented-warning-option]"),
                "{arg}: {lines:?}"
            );
        }
        for args in [
            &["-Wno-shadow", "a.c"][..],
            &["-Wno-error=shadow", "a.c"],
            &["-Wshadow", "-Wno-unimplemented-warning-option", "a.c"],
        ] {
            assert!(reported(args).is_empty(), "{args:?}");
        }
        let (text, status) = reject(&["-Werror", "-Wshadow", "a.c"]);
        assert!(
            text.contains("[B7012]") && text.contains("warnings treated as errors"),
            "{text}"
        );
        assert_eq!(status, 1);
    }

    /// `-Wimplicit-fallthrough[=N]` is one setting, the last level
    /// winning; badc implements level 5 and reports levels 1 to 4, which
    /// also read comments, as not implemented. A level past 5 is refused.
    #[test]
    fn implicit_fallthrough_takes_its_level() {
        use badc::diag::Level;
        let row = "implicit-fallthrough=5";
        assert_eq!(
            level(&["-Wimplicit-fallthrough=5", "a.c"], row),
            Level::Warning
        );
        for args in [
            &[
                "-Wimplicit-fallthrough=5",
                "-Wno-implicit-fallthrough",
                "a.c",
            ][..],
            &[
                "-Wimplicit-fallthrough=5",
                "-Wimplicit-fallthrough=0",
                "a.c",
            ],
            &["-Wimplicit-fallthrough=5", "-Wimplicit-fallthrough", "a.c"],
        ] {
            assert_eq!(level(args, row), Level::Ignore, "{args:?}");
        }
        assert!(
            parse(&["-Wimplicit-fallthrough=5", "a.c"])
                .diagnostics
                .is_empty()
        );
        let lines = parse(&["-Wimplicit-fallthrough=3", "a.c"]).diagnostics;
        assert!(
            lines.len() == 1 && lines[0].contains("[B7012]"),
            "{lines:?}"
        );
        let (text, _) = reject(&["-Wimplicit-fallthrough=6", "a.c"]);
        assert!(text.contains("not between 0 and 5"), "{text}");
    }

    /// gcc's `-Wunused` names the `-Wunused-*` rows other than
    /// `-Wunused-parameter`, which it turns on only beside `-Wextra`.
    #[test]
    fn wunused_selects_the_unused_rows() {
        use badc::diag::Level;
        for row in [
            "unused-variable",
            "unused-but-set-variable",
            "unused-function",
        ] {
            assert_eq!(level(&["-Wunused", "a.c"], row), Level::Warning, "{row}");
            assert_eq!(
                level(&["-Wall", "-Wno-unused", "a.c"], row),
                Level::Ignore,
                "{row}"
            );
        }
        assert_eq!(
            level(&["-Wunused", "a.c"], "unused-parameter"),
            Level::Ignore
        );
    }

    /// gcc's `-Wenum-conversion` names a row badc implements: taken with no
    /// B7012, and turned on by `-Wextra`, not by `-Wall`.
    #[test]
    fn enum_conversion_names_its_row() {
        use badc::diag::Level;
        let row = "enum-conversion";
        assert!(parse(&["-Wenum-conversion", "a.c"]).diagnostics.is_empty());
        assert_eq!(level(&["-Wenum-conversion", "a.c"], row), Level::Warning);
        assert_eq!(level(&["-Wextra", "a.c"], row), Level::Warning);
        assert_eq!(level(&["-Wall", "a.c"], row), Level::Ignore);
    }

    #[test]
    fn dead_store_warning_is_opt_in() {
        use badc::diag::Level;
        assert_eq!(level(&["a.c"], "dead-store"), Level::Ignore);
        assert_eq!(
            level(&["-Wdead-store", "a.c"], "dead-store"),
            Level::Warning
        );
        assert_eq!(
            level(&["-Wdead-store", "-Wno-dead-store", "a.c"], "dead-store"),
            Level::Ignore
        );
        // No group turns it on: it stays what the command line says.
        assert_eq!(
            level(&["-Wall", "-Wextra", "a.c"], "dead-store"),
            Level::Ignore
        );
    }

    #[test]
    fn preprocessor_payload_carries_the_dependency_request() {
        let cli = parse(&["-Wp,-MMD,dep.d", "-Wp,-MP", "-c", "a.c"]);
        let deps = cli.deps.unwrap();
        assert_eq!(deps.kind, DepKind::WithOutput);
        assert!(!deps.system);
        assert_eq!(deps.file.as_deref(), Some("dep.d"));
        assert!(deps.phony);
        assert!(!deps.target_from_output);
        assert_eq!(
            reject(&["-Wp,-MD", "a.c"]),
            (
                "badc: error: `-Wp,-MD` requires a file operand".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["-Wp,-nope", "a.c"]),
            (
                "badc: error: unsupported preprocessor option `-nope` in `-Wp,-nope`".to_string(),
                1
            )
        );
    }

    #[test]
    fn assembler_options_are_checked_against_what_the_assembler_does() {
        assert!(parse(&["-Wa,-L", "a.c"]).codegen.keep_local_labels);
        assert!(
            parse(&["-Xassembler", "--keep-locals", "a.c"])
                .codegen
                .keep_local_labels
        );
        assert!(
            !parse(&["-Wa,--fatal-warnings,-march=x86-64", "a.c"])
                .codegen
                .keep_local_labels
        );
        assert_eq!(
            reject(&["-Wa,--nope", "a.c"]),
            (
                "badc: error: unsupported assembler option `--nope`".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["-Xassembler"]),
            ("badc: error: -Xassembler requires an option".to_string(), 1)
        );
    }

    #[test]
    fn dependency_family_picks_kind_and_system_headers() {
        for (flag, kind, system, from_output) in [
            ("-M", DepKind::Only, true, false),
            ("-MM", DepKind::Only, false, false),
            ("-MD", DepKind::WithOutput, true, true),
            ("-MMD", DepKind::WithOutput, false, true),
        ] {
            let cli = parse(&[flag, "-c", "a.c"]);
            let deps = cli.deps.unwrap();
            assert_eq!(deps.kind, kind, "{flag}");
            assert_eq!(deps.system, system, "{flag}");
            assert_eq!(deps.target_from_output, from_output, "{flag}");
        }
        let cli = parse(&["-M", "-MF", "d.mk", "-MT", "t", "-MQ", "q$x", "-MP", "a.c"]);
        let deps = cli.deps.unwrap();
        assert_eq!(deps.file.as_deref(), Some("d.mk"));
        assert_eq!(deps.targets, vec!["t".to_string(), badc::dep_escape("q$x")]);
        assert!(deps.phony);
        assert_eq!(
            reject(&["-MF"]),
            ("badc: error: -MF requires an argument".to_string(), 1)
        );
        // Under `-E` the `-o` operand names the preprocessed text, so
        // the rule keeps the source-derived default.
        assert!(
            !parse(&["-MD", "-E", "a.c"])
                .deps
                .unwrap()
                .target_from_output
        );
    }

    #[test]
    fn backend_threads_takes_both_spellings_and_rejects_zero() {
        for args in [
            &["--backend-threads", "3"][..],
            &["--backend-threads=3"][..],
        ] {
            let mut v = args.to_vec();
            v.push("a.c");
            assert_eq!(parse(&v).backend_threads, Some(3), "{args:?}");
        }
        assert_eq!(parse(&["a.c"]).backend_threads, None);
        assert_eq!(
            reject(&["--backend-threads=0", "a.c"]),
            (
                "badc: error: --backend-threads requires a positive integer, got `0`".to_string(),
                1
            )
        );
    }

    #[test]
    fn jobs_takes_every_spelling_and_rejects_zero() {
        for args in [
            &["--jobs", "4"][..],
            &["--jobs=4"][..],
            &["-j", "4"][..],
            &["-j4"][..],
        ] {
            let mut v = args.to_vec();
            v.push("a.c");
            assert_eq!(parse(&v).jobs, Some(4), "{args:?}");
        }
        assert_eq!(parse(&["a.c"]).jobs, None);
        assert_eq!(
            reject(&["--jobs", "0", "a.c"]),
            (
                "badc: error: --jobs (-j) requires a positive integer, got `0`".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["-j"]),
            (
                "badc: error: --jobs (-j) requires a positive integer N".to_string(),
                1
            )
        );
        // A non-digit suffix is an unknown option, not a job count.
        assert_eq!(
            reject(&["-jx", "a.c"]),
            ("badc: error: unknown option `-jx`".to_string(), 1)
        );
    }

    #[test]
    fn the_last_pic_flag_chooses_the_form_and_the_gcc_macros() {
        let macros = |args: &[&str]| -> Vec<(String, String)> {
            let cli = parse(args);
            (cli.front.defines.iter())
                .filter(|(n, _)| {
                    matches!(n.as_str(), "__pic__" | "__PIC__" | "__pie__" | "__PIE__")
                })
                .cloned()
                .collect()
        };
        let both = |pic: &str, pie: Option<&str>| {
            let mut v = vec![
                ("__pic__".to_string(), pic.to_string()),
                ("__PIC__".to_string(), pic.to_string()),
            ];
            if let Some(pie) = pie {
                v.push(("__pie__".to_string(), pie.to_string()));
                v.push(("__PIE__".to_string(), pie.to_string()));
            }
            v
        };
        let linux = "--target=linux-x64";
        assert_eq!(macros(&[linux, "a.c"]), vec![]);
        assert_eq!(macros(&[linux, "-fpic", "a.c"]), both("1", None));
        assert_eq!(macros(&[linux, "-fPIE", "a.c"]), both("2", Some("2")));
        assert_eq!(macros(&[linux, "-fPIE", "-fPIC", "a.c"]), both("2", None));
        assert_eq!(
            macros(&[linux, "-fPIC", "-fpie", "a.c"]),
            both("1", Some("1"))
        );
        assert_eq!(macros(&[linux, "-fPIE", "-fno-pic", "a.c"]), vec![]);
        assert_eq!(macros(&["--target=macos-aarch64", "-fPIE", "a.c"]), vec![]);
        let pie = parse(&[linux, "-fPIC", "-fPIE", "a.c"]).codegen;
        assert!(pie.fpic && pie.fpie);
        let pic = parse(&[linux, "-fPIE", "-fpic", "a.c"]).codegen;
        assert!(pic.fpic && !pic.fpie);
    }

    /// The last of `-fomit-frame-pointer` and `-fno-omit-frame-pointer`
    /// wins, as does the last of `-mred-zone` and `-mno-red-zone`.
    #[test]
    fn the_frame_pointer_and_red_zone_options_reach_the_emitter() {
        let x64 = "--target=linux-x64";
        let c = parse(&[x64, "-fomit-frame-pointer", "-mno-red-zone", "a.c"]).codegen;
        assert_eq!((c.omit_frame_pointer, c.red_zone), (Some(true), false));
        let args = [
            x64,
            "-fomit-frame-pointer",
            "-fno-omit-frame-pointer",
            "-mno-red-zone",
        ];
        let c = parse(&[&args[..], &["-mred-zone", "a.c"]].concat()).codegen;
        assert_eq!((c.omit_frame_pointer, c.red_zone), (Some(false), true));
    }

    #[test]
    fn f_family_reaches_the_front_end_and_the_emitter() {
        let cli = parse(&[
            "-fPIC",
            "-fno-jump-tables",
            "-fconserve-stack",
            "-fno-zero-initialized-in-bss",
            "-fno-optimize-sibling-calls",
            "-fsigned-char",
            "-fshort-wchar",
            "-fstrict-flex-arrays=2",
            "-ftrivial-auto-var-init=zero",
            "-fgnu89-inline",
            "-fno-builtin-memcpy",
            "-ffreestanding",
            "-fmin-function-alignment=16",
            "a.c",
        ]);
        assert!(cli.codegen.fpic && !cli.codegen.fno_pic);
        assert!(!cli.codegen.jump_tables);
        assert!(cli.codegen.conserve_stack);
        assert!(!cli.codegen.zero_init_in_bss);
        assert!(!cli.codegen.sibling_calls);
        assert_eq!(cli.codegen.omit_frame_pointer, None);
        assert!(cli.codegen.red_zone);
        assert_eq!(cli.front.char_signed, Some(true));
        assert!(cli.front.short_wchar);
        assert_eq!(cli.front.strict_flex_arrays, 2);
        assert_eq!(cli.front.auto_var_init, badc::AutoVarInit::Zero);
        assert_eq!(cli.front.gnu89_inline, Some(true));
        assert_eq!(cli.front.no_builtin_fns, vec!["memcpy".to_string()]);
        assert!(cli.front.no_builtin);
        assert_eq!(cli.codegen.min_function_alignment, 16);
        // `-falign-functions=` rounds up to a power of two, and the larger
        // of it and `-fmin-function-alignment=` is the entry alignment.
        let entry = |args: &[&str]| {
            let c = parse(args).codegen;
            c.min_function_alignment.max(c.align_functions)
        };
        assert_eq!(entry(&["-falign-functions=8", "a.c"]), 8);
        assert_eq!(entry(&["-falign-functions=5:3", "a.c"]), 8);
        assert_eq!(
            entry(&["-falign-functions=8", "-fmin-function-alignment=16", "a.c"]),
            16
        );
        assert_eq!(
            entry(&["-falign-functions=32", "-fno-align-functions", "a.c"]),
            1
        );
        assert_eq!(entry(&["-falign-functions", "a.c"]), 1);
        assert!(parse(&["-fno-pic", "a.c"]).codegen.fno_pic);
        // The overflow pair: the last spelling given wins.
        assert!(!parse(&["a.c"]).front.wrapv);
        for (args, wrapv) in [
            (&["-fwrapv", "a.c"][..], true),
            (&["-fno-strict-overflow", "a.c"][..], true),
            (&["-fwrapv", "-fno-wrapv", "a.c"][..], false),
            (
                &["-fno-strict-overflow", "-fstrict-overflow", "a.c"][..],
                false,
            ),
            (&["-fstrict-overflow", "-fwrapv", "a.c"][..], true),
            (&["-fno-wrapv", "-fno-strict-overflow", "a.c"][..], true),
        ] {
            assert_eq!(parse(args).front.wrapv, wrapv, "{args:?}");
        }
        assert_eq!(
            reject(&["-fstrict-flex-arrays=9", "a.c"]).0,
            "badc: error: `-fstrict-flex-arrays=` takes a level 0..=3, got `9`"
        );
        assert_eq!(
            reject(&["-fmin-function-alignment=3", "a.c"]).0,
            "badc: error: `-fmin-function-alignment=` takes a power of two, got `3`"
        );
        assert_eq!(
            reject(&["-ffixed-", "a.c"]),
            (
                "badc: error: `-ffixed-` requires a register name".to_string(),
                1
            )
        );
    }

    /// The x86 extension options combine in order: the last `-march=` is
    /// the base, each `-m<ext>` / `-mno-<ext>` applies on top in order,
    /// and `-mno-` drops the extensions implying the one named.
    /// `-mno-sse`, `-msse`, `-msse2` and `-mgeneral-regs-only` apply in order:
    /// the last decides whether the code may use the SSE
    /// registers, `-mno-sse` withdraws the extensions that need them but the
    /// CPU's own POPCNT, an extension that needs them brings them back, and
    /// `-mgeneral-regs-only` withdraws MMX until `-mmmx`.
    #[test]
    fn sse_options_apply_in_order_as_gccs() {
        let parsed = |args: &[&str]| {
            let mut all = vec![X64];
            all.extend_from_slice(args);
            all.extend_from_slice(&["-c", "a.c"]);
            let cli = parse(&all);
            (cli.codegen.no_fp_regs, cli.codegen.x86_features)
        };
        let macros = |f: badc::X86Features| f.macros().collect::<Vec<_>>();
        assert!(!parsed(&["-mno-sse", "-msse2"]).0);
        assert!(!parsed(&["-mgeneral-regs-only", "-msse"]).0);
        assert!(parsed(&["-msse2", "-mno-sse"]).0);
        // XSAVE, which `-mavx2` brought, needs no SSE register and stays.
        let (off, f) = parsed(&["-mavx2", "-mno-sse"]);
        assert!(off && macros(f) == ["__XSAVE__"], "{f:?}");
        let (off, f) = parsed(&["-march=haswell", "-mno-sse"]);
        assert!(
            off && !f.avx() && macros(f).contains(&"__POPCNT__"),
            "{f:?}"
        );
        let (off, f) = parsed(&["-mno-sse", "-mavx2"]);
        assert!(!off && f.avx2());
        assert!(!parsed(&["-mgeneral-regs-only"]).1.mmx());
        assert!(parsed(&["-mgeneral-regs-only", "-mmmx"]).1.mmx());
        assert!(parsed(&["-mno-sse"]).1.mmx());
    }

    #[test]
    fn x86_extension_options_combine_as_gccs() {
        let features = |args: &[&str]| {
            let mut all = vec![X64];
            all.extend_from_slice(args);
            all.extend_from_slice(&["-c", "a.c"]);
            parse(&all).codegen.x86_features
        };
        let haswell = badc::X86Features::for_cpu("haswell").unwrap();
        assert!(haswell.avx2());
        assert!(features(&["-march=x86-64-v4", "-march=haswell"]).avx2());
        assert!(features(&["-mno-aes", "-march=haswell", "-maes"]).avx2());
        assert!(!features(&["-mno-sse", "-march=haswell", "-mno-avx"]).avx());
        assert!(!features(&["-mavx2", "-mgeneral-regs-only", "-mno-sse4.2"]).avx());
        assert_eq!(
            features(&["-msse", "-msse2", "-mmmx", "-mtune=nehalem"]),
            badc::X86Features::NONE
        );
        assert_eq!(
            features(&["-mno-avx512f", "-mno-sse4a"]),
            badc::X86Features::NONE
        );
        assert!(features(&["-march=znver4"]).avx512bw());
        assert!(!features(&["-march=znver4", "-mno-avx512f"]).avx512bw());
        assert!(!features(&["-march=alderlake"]).avx512f());
        // x86-64 code assumes x86-64-v3: a CPU below it is not applied, an
        // unsupported option, which `-Wno-error=` lowers to a warning with the
        // extensions left as if no `-march=` were given, as the kernel's
        // `-march=x86-64` is; the removal of an extension of it the code
        // generator emits is refused.
        let (message, status) = reject(&[X64, "-march=haswell", "-march=nehalem", "-c", "a.c"]);
        assert!(
            status == 1
                && message.contains(
                    "`-march=nehalem` is not applied: x86-64 code assumes x86-64-v3, which the \
                     CPU lacks [B7007] [-Wunsupported-option]"
                ),
            "{message}"
        );
        // A `-m16` / `-m32` unit is assembly, which these options name the
        // CPU of; they change nothing, and `-Wall -Werror` finds nothing.
        let real_mode = &[X64, "-Wall", "-Werror", "-m16", "-march=i386", "-c", "a.S"];
        assert!(parse(real_mode).diagnostics.is_empty());
        let lowered = &[
            X64,
            "-march=x86-64",
            "-Wno-error=unsupported-option",
            "-c",
            "a.c",
        ];
        assert_eq!(features(lowered), badc::X86Features::NONE);
        assert!(parse(lowered).diagnostics[0].contains("warning: `-march=x86-64` is not applied"));
        for arg in ["-mno-avx", "-mno-bmi2"] {
            assert_eq!(
                reject(&[X64, arg, "-c", "a.c"]).0,
                format!(
                    "badc: error: `{arg}`: x86-64 code assumes x86-64-v3, which includes the \
                     extension"
                )
            );
        }
        assert_eq!(
            reject(&[X64, "-mavx512vbmi", "-c", "a.c"]).0,
            "badc: error: `-mavx512vbmi`: badc does not implement the extension's intrinsics"
        );
        assert_eq!(
            reject(&[X64, "-march=pentium9", "-c", "a.c"]).0,
            "badc: error: unknown CPU `pentium9` (-march=)"
        );
        assert_eq!(
            reject(&[X64, "-mtune=pentium9", "-c", "a.c"]).0,
            "badc: error: unknown CPU `pentium9` (-mtune=)"
        );
        assert_eq!(
            reject(&[A64, "-mavx2", "-c", "a.c"]).0,
            "badc: error: `-mavx2` names an x86 extension; the AArch64 targets take \
             `-march=` and `-mcpu=`"
        );
        // WebAssembly `-msimd128` / `-mno-simd128` toggle in order and reject
        // non-WebAssembly targets.
        assert!(
            !parse(&["--target=wasm32", "-c", "a.c"])
                .codegen
                .wasm_simd128
        );
        assert!(
            parse(&["--target=wasm32", "-msimd128", "-c", "a.c"])
                .codegen
                .wasm_simd128
        );
        assert!(
            !parse(&[
                "--target=wasm32-wasi",
                "-msimd128",
                "-mno-simd128",
                "-c",
                "a.c"
            ])
            .codegen
            .wasm_simd128
        );
        assert!(
            parse(&[
                "--target=wasm32-wasi",
                "-mno-simd128",
                "-msimd128",
                "-c",
                "a.c"
            ])
            .codegen
            .wasm_simd128
        );
        assert_eq!(
            reject(&[X64, "-msimd128", "-c", "a.c"]).0,
            "badc: error: `-msimd128` is a WebAssembly option; only WebAssembly targets take it"
        );
        assert_eq!(
            reject(&[A64, "-mno-simd128", "-c", "a.c"]).0,
            "badc: error: `-mno-simd128` is a WebAssembly option; only WebAssembly targets take it"
        );
        // Extended WebAssembly proposal flags toggle in order and reject non-Wasm targets.
        let wasm_ext = parse(&[
            "--target=wasm64-wasi",
            "-mtail-call",
            "-fwasm-exceptions",
            "-matomics",
            "-c",
            "a.c",
        ]);
        assert_eq!(wasm_ext.target, Target::Wasm64Wasi);
        assert!(wasm_ext.codegen.wasm_tail_call);
        assert!(wasm_ext.codegen.wasm_exceptions);
        assert!(wasm_ext.codegen.wasm_atomics);
        let wasm_ext_off = parse(&[
            "--target=wasm64",
            "-mtail-call",
            "-mno-tail-call",
            "-fwasm-exceptions",
            "-fno-wasm-exceptions",
            "-matomics",
            "-mno-atomics",
            "-c",
            "a.c",
        ]);
        assert_eq!(wasm_ext_off.target, Target::Wasm64);
        assert!(!wasm_ext_off.codegen.wasm_tail_call);
        assert!(!wasm_ext_off.codegen.wasm_exceptions);
        assert!(!wasm_ext_off.codegen.wasm_atomics);
        for flag in ["-mtail-call", "-fwasm-exceptions", "-matomics"] {
            assert_eq!(
                reject(&[X64, flag, "-c", "a.c"]).0,
                format!(
                    "badc: error: `{flag}` is a WebAssembly option; only WebAssembly targets take it"
                )
            );
        }
    }

    /// The runtime sources a link compiles itself see the target the
    /// user's units see: under `-mgeneral-regs-only` no FP macro is
    /// defined, so a runtime source leaves out what needs those registers.
    #[test]
    fn the_runtime_sources_are_compiled_for_the_target_of_the_units() {
        for target in [X64, A64] {
            let cli = parse(&[target, "-mgeneral-regs-only", "-c", "a.c"]);
            let opts = super::super::native_link::embedded_compile_options(&cli, "rt.c")
                .with_no_entry_point(true);
            let src = "#if defined __SSE2__ || defined __ARM_FP\n#error FP\n#endif\nint x;\n";
            badc::Compiler::with_options(src.to_string(), cli.target, opts)
                .compile()
                .unwrap_or_else(|e| panic!("{target}: {e:?}"));
        }
    }

    #[test]
    fn m_family_is_checked_against_the_target() {
        let cli = parse(&[X64, "-m32", "-mno-sse", "-mcmodel=kernel", "-c", "a.c"]);
        assert_eq!(cli.codegen.code_mode_flag.as_deref(), Some("-m32"));
        assert!(cli.codegen.no_fp_regs);
        assert_eq!(cli.codegen.code_model, badc::CodeModel::Kernel);
        assert_eq!(cli.codegen.elf_class, badc::ElfClass::Elf32);
        assert_eq!(
            parse(&[X64, "a.c"]).codegen.elf_class,
            badc::ElfClass::Elf64
        );
        assert_eq!(
            reject(&["-m31", "a.c"]),
            (
                "badc: error: `-m31` selects an ABI badc does not emit".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&[X64, "-mcpu=generic", "a.c"]),
            (
                "badc: error: `-mcpu=` names an AArch64 CPU; the x86-64 targets take none"
                    .to_string(),
                1
            )
        );
        // `+crypto` defines what `+aes+sha2` does.
        let macros = |args: &[&str]| {
            parse(args)
                .front
                .aarch64_features
                .unwrap()
                .macros(false, false)
        };
        assert_eq!(
            macros(&[A64, "-mcpu=generic+crypto", "-c", "a.c"]),
            macros(&[A64, "-march=armv8-a+aes+sha2", "-c", "a.c"])
        );
        assert_eq!(
            reject(&[A64, "-mcpu=generic+nope", "-c", "a.c"]).0,
            "badc: error: unknown extension `nope` (-mcpu=generic+nope)"
        );
        assert_eq!(
            reject(&[A64, "-march=armv8.2-a+sve", "-c", "a.c"]).0,
            "badc: error: `+sve` (-march=armv8.2-a+sve) enables `sve`, whose intrinsics badc \
             does not implement in full"
        );
        // The name half is checked as the extension half is.
        assert_eq!(
            reject(&[A64, "-mcpu=frobnicate", "-c", "a.c"]).0,
            "badc: error: unknown CPU `frobnicate` (-mcpu=)"
        );
        assert_eq!(
            reject(&[A64, "-march=armv7-a", "-c", "a.c"]).0,
            "badc: error: unknown architecture `armv7-a` (-march=)"
        );
        for spec in [
            "-mcpu=cortex-a53+crypto",
            "-mcpu=apple-m1",
            "-mtune=neoverse-n1",
        ] {
            parse(&[A64, spec, "-c", "a.c"]);
        }
        // `-march=` gives the set whatever the order; `-mcpu=` is checked.
        let n1 = parse(&[A64, "-mcpu=neoverse-n1", "-march=armv8-a", "-c", "a.c"]);
        assert_eq!(
            n1.front.aarch64_features,
            badc::Aarch64Features::for_arch("armv8-a")
        );
        assert_eq!(
            reject(&[X64, "-mcmodel=tiny", "-c", "a.c"]).0,
            "badc: error: `-mcmodel=tiny` requires an aarch64 ELF target (--target=linux-aarch64)"
        );
        // The kernel model shapes relocatable objects only.
        assert_eq!(
            reject(&[X64, "-mcmodel=kernel", "a.c"]).0,
            "badc: error: `-mcmodel=kernel` shapes relocatable objects; it requires `-c` or `--ar`"
        );
    }

    #[test]
    fn hardening_flags_reject_what_is_not_emitted() {
        let cli = parse(&[
            X64,
            "-mharden-sls=all",
            "-fcf-protection=branch",
            "-c",
            "a.c",
        ]);
        assert!(cli.codegen.hardening.sls_return && cli.codegen.hardening.sls_indirect_jmp);
        assert!(cli.codegen.hardening.cf_protection_branch);
        assert_eq!(
            reject(&["-fcf-protection=full", "a.c"]).0,
            "badc: error: unsupported argument `full` to `-fcf-protection=` \
             (supported: none, branch)"
        );
        assert_eq!(
            reject(&["-mbranch-protection=gcs", "a.c"]).0,
            "badc: error: unsupported feature `gcs` in `-mbranch-protection=` \
             (supported: none, bti, pac-ret, pac-ret+leaf, standard)"
        );
        // An AArch64 target refuses an x86-64 mitigation it would not emit;
        // `keep` and `none` request nothing.
        for flag in [
            "-mindirect-branch=thunk-extern",
            "-mindirect-branch=thunk-inline",
            "-mfunction-return=thunk-extern",
            "-mharden-sls=all",
            "-fcf-protection=branch",
        ] {
            for target in ["linux-aarch64", "macos-aarch64", "windows-arm64"] {
                let spec = format!("--target={target}");
                assert_eq!(
                    reject(&[spec.as_str(), flag, "-c", "a.c"]).0,
                    format!(
                        "badc: error: `{flag}` is an x86-64 mitigation; \
                         {target} does not implement it"
                    )
                );
            }
        }
        parse(&[A64, "-mharden-sls=all", "-mharden-sls=none", "-c", "a.c"]);
        parse(&[
            A64,
            "-fcf-protection=none",
            "-mindirect-branch=keep",
            "-c",
            "a.c",
        ]);
    }

    /// `leaf` modifies the `pac-ret` before it
    /// (`-mbranch-protection=pac-ret+leaf+bti`); alone or after another
    /// feature it is refused, as `b-key` is.
    #[test]
    fn branch_protection_leaf_modifies_pac_ret() {
        let h = |flag: &str| parse(&[A64, flag, "-c", "a.c"]).codegen.hardening;
        let k = h("-mbranch-protection=pac-ret+leaf+bti");
        assert!(k.pac_ret && k.pac_ret_leaf && k.bti);
        let p = h("-mbranch-protection=pac-ret");
        assert!(p.pac_ret && !p.pac_ret_leaf);
        let n = h("-mbranch-protection=pac-ret+leaf+none");
        assert!(!n.pac_ret && !n.pac_ret_leaf);
        for bad in ["leaf", "bti+leaf", "standard+leaf", "pac-ret+b-key"] {
            let flag = format!("-mbranch-protection={bad}");
            let (msg, _) = reject(&[flag.as_str(), "a.c"]);
            assert!(msg.contains("unsupported feature"), "{bad}: {msg}");
        }
    }

    /// An x86-64 target refuses every `-mbranch-protection=`, `none` too.
    #[test]
    fn branch_protection_is_an_aarch64_option() {
        for flag in ["-mbranch-protection=pac-ret", "-mbranch-protection=none"] {
            for target in [X64, "--target=windows-x64"] {
                let (msg, _) = reject(&[flag, target, "-c", "a.c"]);
                assert!(
                    msg.contains(&format!("`{flag}` is an AArch64 option")),
                    "{msg}"
                );
            }
            parse(&["--target=windows-arm64", flag, "-c", "a.c"]);
            parse(&["--target=macos-aarch64", flag, "-c", "a.c"]);
        }
    }

    #[test]
    fn the_macos_deployment_target_is_a_version_on_macos() {
        let mac = "--target=macos-aarch64";
        for flag in ["-mmacosx-version-min=12.3.1", "-mmacos-version-min=12.3.1"] {
            assert_eq!(
                parse(&[mac, flag, "-c", "a.c"]).front.macos_min,
                Some(0x000c_0301)
            );
            assert_eq!(
                reject(&[X64, flag, "-c", "a.c"]).0,
                format!(
                    "badc: error: `{flag}` is a macOS option; linux-x64 has no deployment target"
                )
            );
        }
        assert_eq!(
            reject(&[mac, "-mmacosx-version-min=12.x", "-c", "a.c"]).0,
            "badc: error: invalid version number in '-mmacosx-version-min=12.x'"
        );
    }

    #[test]
    fn stack_clash_protection_is_accepted_in_both_senses() {
        for flag in ["-fstack-clash-protection", "-fno-stack-clash-protection"] {
            parse(&[X64, flag, "-c", "a.c"]);
            parse(&["--target=linux-aarch64", flag, "-c", "a.c"]);
        }
    }

    #[test]
    fn stack_protector_needs_a_compiled_output_and_a_reachable_guard() {
        let cli = parse(&[
            X64,
            "-fstack-protector-strong",
            "--param",
            "ssp-buffer-size=4",
            "-c",
            "a.c",
        ]);
        assert_eq!(cli.codegen.stack_protect.mode, badc::StackProtector::Strong);
        assert_eq!(cli.codegen.stack_protect.buffer_size, 4);
        assert_eq!(
            reject(&["-fstack-protector", "--jit", "a.c"]).0,
            "badc: error: `-fstack-protector*` needs a compiled output: \
             `--jit` and `--interp` execute in this process and reach no \
             `__stack_chk_fail`"
        );
        // On x86-64 a named register implies the `tls` default.
        assert_eq!(
            reject(&[X64, "-mstack-protector-guard-reg=r15", "a.c"]).0,
            "badc: error: unsupported argument `r15` to \
             `-mstack-protector-guard-reg=` under `=tls` (supported: fs, gs)"
        );
        // Elsewhere the operands only make sense with the form flag.
        assert_eq!(
            reject(&[A64, "-mstack-protector-guard-reg=sp_el0", "a.c"]).0,
            "badc: error: `-mstack-protector-guard-reg=` / \
             `-mstack-protector-guard-offset=` need `-mstack-protector-guard=`"
        );
        assert_eq!(
            reject(&["--param", "nope=1", "a.c"]).0,
            "badc: error: unsupported `--param` name `nope` (supported: ssp-buffer-size)"
        );
    }

    /// A `tls` guard that names no segment takes the code model's, wherever
    /// `-mcmodel=` stands on the line; a named one is kept.
    #[test]
    fn an_unnamed_guard_segment_follows_the_code_model() {
        let guard = |flags: &[&str]| {
            let mut args = vec![X64, "-fstack-protector-all", "-c", "a.c"];
            args.extend_from_slice(flags);
            parse(&args).codegen.stack_protect.guard
        };
        let tls = |seg| badc::StackGuard::Tls {
            seg,
            offset: badc::SYSV_TLS_GUARD_OFFSET,
        };
        let (fs, gs) = (badc::GuardSeg::Fs, badc::GuardSeg::Gs);
        for (flags, want) in [
            (
                &["-mcmodel=kernel", "-mstack-protector-guard=tls"][..],
                tls(gs),
            ),
            (&["-mstack-protector-guard=tls", "-mcmodel=kernel"], tls(gs)),
            (
                &["-mcmodel=kernel", "-mstack-protector-guard-reg=fs"],
                tls(fs),
            ),
            (&["-mstack-protector-guard=tls"], tls(fs)),
            (&["-mstack-protector-guard-reg=gs"], tls(gs)),
            // A symbol alone selects `tls` as a register does.
            (&["-mstack-protector-guard-symbol=g"], tls(fs)),
            (
                &["-mcmodel=kernel", "-mstack-protector-guard-symbol=g"],
                tls(gs),
            ),
            // No form named: the ABI's, which emission resolves per model.
            (&["-mcmodel=kernel"], badc::StackGuard::Abi),
        ] {
            assert_eq!(guard(flags), want, "{flags:?}");
        }
        let cli = parse(&[X64, "-mstack-protector-guard-symbol=g", "-c", "a.c"]);
        assert_eq!(cli.codegen.stack_protect.guard_symbol.as_str(), "g");
    }

    #[test]
    fn freestanding_and_shared_pick_the_image_shape() {
        assert!(parse(&["--freestanding", "a.c"]).freestanding);
        assert_eq!(parse(&["--shared", "a.c"]).mode, Mode::SharedLibrary);
        assert_eq!(parse(&["-shared", "a.c"]).mode, Mode::SharedLibrary);
        assert_eq!(parse(&["a.c"]).mode, Mode::NativeExecutable);
    }

    /// `-fno-plt` and `-fno-unroll-loops` reach the codegen options, the
    /// last of a pair winning; `-fms-extensions` is accepted;
    /// `-mno-outline-atomics` is an AArch64 option.
    #[test]
    fn plt_unroll_ms_extensions_and_outline_atomics_options() {
        let a64 = "--target=linux-aarch64";
        let cli = parse(&[
            X64,
            "-fno-plt",
            "-fno-unroll-loops",
            "-fms-extensions",
            "a.c",
        ]);
        assert!(cli.codegen.no_plt && !cli.codegen.unroll_loops);
        let cli = parse(&[
            X64,
            "-fno-plt",
            "-fplt",
            "-fno-unroll-loops",
            "-funroll-loops",
            "a.c",
        ]);
        assert!(!cli.codegen.no_plt && cli.codegen.unroll_loops);
        let cli = parse(&[X64, "-fno-tree-vectorize", "a.c"]);
        assert!(!cli.codegen.vectorize_loops && !cli.codegen.vectorize_slp);
        let cli = parse(&[X64, "-fno-tree-vectorize", "-ftree-slp-vectorize", "a.c"]);
        assert!(!cli.codegen.vectorize_loops && cli.codegen.vectorize_slp);
        let cli = parse(&[
            X64,
            "-fno-tree-slp-vectorize",
            "-fno-tree-loop-vectorize",
            "-ftree-vectorize",
            "a.c",
        ]);
        assert!(cli.codegen.vectorize_loops && cli.codegen.vectorize_slp);
        parse(&[a64, "-mno-outline-atomics", "a.c"]);
        assert!(
            reject(&[X64, "-mno-outline-atomics", "a.c"])
                .0
                .contains("AArch64 option")
        );
    }

    /// The ld64 options CMake's Darwin platform passes on every link:
    /// `-search_paths_first` names the search order the link keeps, and
    /// the header pads size the free space after the load commands.
    #[test]
    fn ld64_header_pad_and_search_order_options_parse() {
        let mac = "--target=macos-aarch64";
        let cli = parse(&[
            mac,
            "-Wl,-search_paths_first",
            "-Wl,-headerpad_max_install_names",
            "a.c",
        ]);
        assert!(cli.link.mach_o.header_pad_max_install_names);
        let cli = parse(&[mac, "-Wl,-headerpad,0x2000", "a.c"]);
        assert_eq!(cli.link.mach_o.header_pad, 0x2000);
        let cli = parse(&[mac, "-Xlinker", "-headerpad", "-Xlinker", "100", "a.c"]);
        assert_eq!(cli.link.mach_o.header_pad, 0x100);
        assert!(
            reject(&[mac, "-Wl,-headerpad,1k", "a.c"])
                .0
                .contains("not hexadecimal")
        );
    }

    /// ld64's `-stack_size` is hexadecimal with or without `0x`, a
    /// multiple of the page, at most 512 MiB on arm64, and sizes a main
    /// executable's stack only.
    #[test]
    fn ld64_stack_size_parses_and_applies_to_a_main_executable() {
        let mac = "--target=macos-aarch64";
        for (arg, size) in [("0x10000000", 0x1000_0000), ("4000000", 0x400_0000)] {
            let cli = parse(&[mac, &format!("-Wl,-stack_size,{arg}"), "a.c"]);
            assert_eq!(cli.link.mach_o.stack_size, size, "{arg}");
            assert_eq!(cli.link_refusal(false), None, "{arg}");
        }
        for (arg, why) in [
            ("1m", "not hexadecimal"),
            ("0x4001", "not a multiple of the 0x4000-byte page"),
            ("0x20004000", "exceeds 512 MiB"),
        ] {
            let err = reject(&[mac, &format!("-Wl,-stack_size,{arg}"), "a.c"]).0;
            assert!(err.contains(why), "{arg}: {err}");
        }
        let refusal = |args: &[&str]| parse(args).link_refusal(false).map(|r| r.1);
        assert_eq!(
            refusal(&[mac, "-shared", "-Wl,-stack_size,0x10000", "a.c"]),
            Some("it sizes a main executable's stack")
        );
        assert_eq!(
            refusal(&["--target=linux-x64", "-Wl,-stack_size,0x10000", "a.c"]),
            Some("it is ld64's, for a Mach-O image")
        );
    }

    /// `-Wl,` and `-Xlinker` hand their arguments to the link options
    /// one by one, an operand possibly from the next group; an argument
    /// that is no option is an input in its place; the linker's `-O1`
    /// is not the compiler's; an option the link does not implement is
    /// refused by name.
    #[test]
    fn linker_arguments_reach_the_link_options() {
        let cli = parse(&[X64, "-Wl,-z,max-page-size=65536,-Map=out.map", "a.c"]);
        assert_eq!(cli.link.z.max_page_size(), Some(65536));
        assert_eq!(cli.link.map_path, Some(PathBuf::from("out.map")));
        let cli = parse(&[
            X64,
            "-Xlinker",
            "-z",
            "-Xlinker",
            "max-page-size=4096",
            "a.c",
        ]);
        assert_eq!(cli.link.z.max_page_size(), Some(4096));
        let cli = parse(&[X64, "-Wl,-z", "-Wl,max-page-size=8192", "a.c"]);
        assert_eq!(cli.link.z.max_page_size(), Some(8192));
        let cli = parse(&[X64, "-Wl,-O1,--as-needed,-no-pie", "a.c"]);
        assert!(
            !cli.front.optimize,
            "the linker's -O1 is not the compiler's"
        );
        assert_eq!(cli.exec_form(), badc::ExecForm::Placed);
        let cli = parse(&[X64, "-Wl,--whole-archive,libx.a,--no-whole-archive", "a.c"]);
        assert_eq!(cli.positional[1..], ["libx.a", "a.c"]);
        assert_eq!(
            cli.link.markers,
            [
                (1, LinkMarker::WholeArchive(true)),
                (2, LinkMarker::WholeArchive(false))
            ]
        );
        for (args, want) in [
            (
                &[X64, "-Wl,--version-script=v.map", "a.c"][..],
                "badc: error: unsupported linker option `--version-script=v.map`",
            ),
            (
                &[X64, "-Wl,-rpath,/opt/lib", "a.c"][..],
                "badc: error: unsupported linker option `-rpath`",
            ),
            (
                &[X64, "a.c", "-Wl,-z"][..],
                "badc: error: -z requires a keyword",
            ),
            (
                &[X64, "a.c", "-Xlinker"][..],
                "badc: error: -Xlinker requires an argument",
            ),
            (
                &[X64, "-Wl,", "a.c"][..],
                "badc: error: `-Wl,` passes the linker an empty argument",
            ),
        ] {
            assert_eq!(reject(args).0, want, "{args:?}");
        }
    }

    /// GNU ld's `--gc-sections` / `--no-gc-sections` and ld64's
    /// `-dead_strip` are taken on each format, plainly and through `-Wl,`
    /// and `-Xlinker`; the last one holds.
    #[test]
    fn gc_sections_and_dead_strip_are_taken_on_each_format() {
        for target in [
            "--target=linux-x64",
            "--target=linux-aarch64",
            "--target=macos-aarch64",
            "--target=windows-x64",
            "--target=windows-arm64",
        ] {
            for spelling in ["--gc-sections", "-dead_strip"] {
                let wl = format!("-Wl,{spelling}");
                for args in [
                    &[target, spelling, "a.c"][..],
                    &[target, wl.as_str(), "a.c"],
                    &[target, "-Xlinker", spelling, "a.c"],
                ] {
                    let cli = parse(args);
                    assert!(cli.gc_sections(), "{args:?}");
                    assert_eq!(cli.link_refusal(false), None, "{args:?}");
                }
            }
            let off = parse(&[target, "-Wl,-dead_strip,--no-gc-sections", "a.c"]);
            assert!(!off.gc_sections(), "{target}");
            assert!(!parse(&[target, "a.c"]).gc_sections(), "{target}");
        }
    }

    /// A WebAssembly link collects unreached functions and data segments
    /// unless `--no-gc-sections` comes last, as wasm-ld does.
    #[test]
    fn a_wasm_link_collects_sections_by_default() {
        for target in ["--target=wasm32", "--target=wasm32-wasi"] {
            assert!(parse(&[target, "a.c"]).gc_sections(), "{target}");
            for off in ["--no-gc-sections", "-Wl,--no-gc-sections"] {
                assert!(
                    !parse(&[target, off, "a.c"]).gc_sections(),
                    "{target} {off}"
                );
            }
            let on = parse(&[target, "-Wl,--no-gc-sections,--gc-sections", "a.c"]);
            assert!(on.gc_sections(), "{target}");
        }
    }

    /// A reference no input defines is a load-time import in an ELF shared
    /// library unless `-z defs`, in a Mach-O image under the last
    /// `-undefined` that is not `error`, and never in a PE image.
    #[test]
    fn each_format_allows_undefined_as_its_linker() {
        const MAC: &str = "--target=macos-aarch64";
        let allows = |args: &[&str]| parse(args).allows_undefined();
        assert!(allows(&[X64, "-shared", "a.c"]));
        assert!(!allows(&[X64, "-shared", "-Wl,-z,defs", "a.c"]));
        assert!(!allows(&[X64, "a.c"]));
        assert!(!allows(&[MAC, "-shared", "a.c"]));
        assert!(!allows(&[MAC, "-shared", "-Wl,-undefined,error", "a.c"]));
        for treatment in ["warning", "suppress", "dynamic_lookup"] {
            assert!(allows(&[MAC, "-shared", "-undefined", treatment, "a.c"]));
            let wl = format!("-Wl,-undefined,{treatment}");
            assert!(allows(&[MAC, wl.as_str(), "a.c"]), "{treatment}");
        }
        let last = [MAC, "-Wl,-undefined,dynamic_lookup,-undefined,error", "a.c"];
        assert!(!allows(&last));
        assert!(!allows(&["--target=windows-x64", "-shared", "a.c"]));
        let (msg, _) = reject(&[MAC, "-Wl,-undefined,lazy", "a.c"]);
        assert_eq!(
            msg,
            "badc: error: -undefined `lazy`: expected error, warning, suppress or dynamic_lookup"
        );
    }

    /// The last of `-pie` / `-no-pie` picks an ELF executable's form,
    /// `--freestanding` places the image whatever else is given, and a
    /// form the output cannot take is refused rather than ignored.
    #[test]
    fn pie_and_no_pie_pick_the_executable_form() {
        use badc::ExecForm;
        let form = |args: &[&str]| parse(args).exec_form();
        assert_eq!(form(&[X64, "a.c"]), ExecForm::Pie);
        assert_eq!(form(&[X64, "-no-pie", "a.c"]), ExecForm::Placed);
        assert_eq!(form(&[A64, "-pie", "-no-pie", "a.c"]), ExecForm::Placed);
        assert_eq!(form(&[X64, "-no-pie", "-pie", "a.c"]), ExecForm::Pie);
        assert_eq!(
            form(&[X64, "--freestanding", "-no-pie", "a.c"]),
            ExecForm::Freestanding
        );
        assert_eq!(form(&[X64, "-no-pie", "-c", "a.c"]), ExecForm::Placed);
        let (msg, _) = reject(&[X64, "--freestanding", "-pie", "a.c"]);
        assert!(msg.contains("`-pie` contradicts `--freestanding`"), "{msg}");
        for target in ["--target=macos-aarch64", "--target=windows-x64"] {
            let (msg, _) = reject(&[target, "-no-pie", "a.c"]);
            assert!(
                msg.contains("always position-independent"),
                "{target}: {msg}"
            );
            parse(&[target, "-no-pie", "-c", "a.c"]);
            parse(&[target, "-no-pie", "--shared", "a.c"]);
        }
    }

    #[test]
    fn print_file_name_answers_whatever_else_the_line_asks() {
        // The name is printed and the run exits, compiling nothing.
        for args in [
            &["-print-file-name=include"][..],
            &["-c", "a.c", "--target=nonesuch", "-print-file-name=include"],
        ] {
            match parse_args(argv(args)) {
                Ok(Parsed::PrintFileName(name)) => assert_eq!(name, "include"),
                other => panic!("{args:?}: expected a file name, got {}", outcome(&other)),
            }
        }
    }

    #[test]
    fn install_is_decided_before_the_target() {
        match parse_args(argv(&["--install", "/tmp/dest"])) {
            Ok(Parsed::Install { dir, quiet }) => {
                assert_eq!(dir.unwrap(), PathBuf::from("/tmp/dest"));
                assert!(!quiet);
            }
            other => panic!("expected an install, got {}", outcome(&other)),
        }
        match parse_args(argv(&["--install", "-q"])) {
            Ok(Parsed::Install { dir, quiet }) => {
                assert!(dir.is_none());
                assert!(quiet);
            }
            other => panic!("expected an install, got {}", outcome(&other)),
        }
    }

    #[test]
    fn vm_modes_take_their_own_flags() {
        let cli = parse(&["--interp", "--track-pointers", "--trace", "a.c"]);
        assert_eq!(cli.mode, Mode::Interp);
        assert!(cli.track_pointers && cli.trace);
        assert_eq!(parse(&["--jit", "a.c"]).mode, Mode::Jit);
        assert_eq!(
            reject(&["--track-pointers", "a.c"]).0,
            "badc: --track-pointers / --trace require --interp (current mode is (default))"
        );
        assert_eq!(
            reject(&["--jit", "-o", "x", "a.c"]).0,
            "badc: -o is only meaningful for native compilation (current mode is --jit)"
        );
    }

    #[test]
    fn preprocess_only_has_two_spellings() {
        assert_eq!(parse(&["-E", "a.c"]).mode, Mode::DumpPp);
        assert_eq!(parse(&["--dump-pp", "a.c"]).mode, Mode::DumpPp);
    }

    #[test]
    fn syntax_only_combines_with_the_output_modes() {
        let cli = parse(&["-fsyntax-only", "-c", "a.c"]);
        assert!(cli.syntax_only && cli.compile_only);
        assert!(!parse(&["a.c"]).syntax_only);
    }

    #[test]
    fn link_map_takes_both_spellings_and_requires_a_link() {
        assert_eq!(
            parse(&[X64, "-Map=link.map", "a.c"]).link.map_path.unwrap(),
            PathBuf::from("link.map")
        );
        assert_eq!(
            parse(&[X64, "-Map", "link.map", "a.c"])
                .link
                .map_path
                .unwrap(),
            PathBuf::from("link.map")
        );
        assert!(parse(&[X64, "--print-map", "a.c"]).link.print_map);
        assert_eq!(
            reject(&["-Map"]),
            ("badc: error: -Map requires a file argument".to_string(), 1)
        );
        assert_eq!(
            reject(&["-c", "-Map=x.map", "a.c"]).0,
            "badc: -Map / --print-map require a link (current mode is -c)"
        );
    }

    #[test]
    fn at_most_one_mode_flag_applies() {
        assert_eq!(
            reject(&["--jit", "--interp", "a.c"]).0,
            "badc: --interp can't be combined with --jit -- both pick an \
             output mode (Mode::Interp vs Mode::Jit). See --help."
        );
    }

    #[test]
    fn help_and_version_stop_reading_the_rest() {
        for flag in ["-h", "--help"] {
            match parse_args(argv(&[flag, "--no-such-option"])) {
                Ok(Parsed::Print(text)) => assert!(text.starts_with("usage: badc")),
                other => panic!("{flag}: expected the usage, got {}", outcome(&other)),
            }
        }
        match parse_args(argv(&["--version", "--no-such-option"])) {
            Ok(Parsed::Print(text)) => assert_eq!(text, badc::BUILD_INFO),
            other => panic!(
                "--version: expected the build info, got {}",
                outcome(&other)
            ),
        }
    }

    /// gcc's `-v`: alone it reports the version; with inputs the build
    /// goes on and reports it first. The linker's `-v` reports the
    /// linker's own version line.
    #[test]
    fn v_reports_the_version_and_the_build_goes_on() {
        for args in [&["-v"][..], &["-Wl,-v"][..]] {
            match parse_args(argv(args)) {
                Ok(Parsed::Print(text)) => assert_eq!(text, badc::BUILD_INFO),
                other => panic!("{args:?}: expected the build info, got {}", outcome(&other)),
            }
        }
        let cli = parse(&["-v", "-Wl,-v", "-c", "a.c"]);
        assert_eq!(
            cli.diagnostics.first().map(String::as_str),
            Some(badc::BUILD_INFO)
        );
        assert_eq!(cli.diagnostics.last(), Some(&badc::ld_identity()));
        assert!(
            reject(&["-v", "--no-such-option", "a.c"])
                .0
                .contains("unknown option")
        );
    }

    /// clang's `-fgnuc-version=`: the claimed GNU C version, turning the
    /// identity on; `0` turns it off; the last of it and `--gnu` wins.
    #[test]
    fn gnuc_version_sets_the_claimed_version() {
        let front = parse(&["-fgnuc-version=4.7", "a.c"]).front;
        assert!(front.gnu && front.gnuc_version == Some([4, 7, 0]));
        let front = parse(&["--gnu", "-fgnuc-version=0", "a.c"]).front;
        assert!(!front.gnu);
        let front = parse(&["-fgnuc-version=0", "--gnu", "a.c"]).front;
        assert!(front.gnu && front.gnuc_version.is_none());
        for bad in ["4.x", "1.2.3.4", ""] {
            let arg = format!("-fgnuc-version={bad}");
            assert!(
                reject(&[&arg, "a.c"]).0.contains("is not a version"),
                "{bad}"
            );
        }
    }

    /// `-x`: the language of the inputs after it, until the next
    /// `-x`; `-x none` returns to the file name's suffix.
    #[test]
    fn x_names_the_language_of_the_inputs_after_it() {
        use SourceKind::{Asm, C};
        let cli = parse(&[
            "-c",
            "a.c",
            "-x",
            "assembler",
            "b",
            "c.c",
            "-xc",
            "d.s",
            "-x",
            "none",
            "e.s",
        ]);
        let kinds: Vec<_> = ["a.c", "b", "c.c", "d.s", "e.s"]
            .map(|p| cli.front.source_kind(p))
            .into();
        let asm = Asm { preprocess: false };
        let c = C {
            preprocessed: false,
        };
        assert!(kinds == [c, asm, asm, c, asm]);
        let cli = parse(&[
            "-c",
            "-x",
            "assembler-with-cpp",
            "f",
            "-x",
            "cpp-output",
            "g",
        ]);
        assert!(cli.front.source_kind("f") == Asm { preprocess: true });
        assert!(cli.front.source_kind("g") == C { preprocessed: true });
        assert_eq!(
            reject(&["-x", "c++", "a.c"]),
            ("badc: error: language `c++` not recognized".to_string(), 1)
        );
        assert_eq!(
            reject(&["-c", "a.c", "-x"]),
            ("badc: error: -x requires a language".to_string(), 1)
        );
    }

    #[test]
    fn an_unknown_dash_token_is_an_option_not_an_input() {
        assert_eq!(
            reject(&["--no-such-option", "a.c"]),
            (
                "badc: error: unknown option `--no-such-option`".to_string(),
                1
            )
        );
        // `-` alone is the stdin source and stays a positional.
        assert_eq!(
            parse(&["-c", "-"]).positional,
            vec!["badc".to_string(), "-".to_string()]
        );
    }

    #[test]
    fn the_ld_option_surface_reaches_the_link_options() {
        let cli = parse(&[
            "-T",
            "link.ld",
            "--orphan-handling=warn",
            "--build-id=sha1",
            "-z",
            "max-page-size=0x1000",
            "-z",
            "pack-relative-relocs",
            "--emit-relocs",
            "--export-all",
            "--export-data",
            "-X",
            "--discard-none",
            "--no-apply-dynamic-relocs",
            "--strip-debug",
            "--fix-cortex-a53-843419",
            "a.o",
        ]);
        assert_eq!(cli.link.script_path.unwrap(), PathBuf::from("link.ld"));
        assert_eq!(cli.link.orphan_handling, badc::OrphanHandling::Warn);
        assert_eq!(cli.link.build_id, badc::BuildId::Sha1);
        assert_eq!(cli.link.z.max_page_size(), Some(0x1000));
        assert!(cli.link.z.pack_relative_relocs());
        assert!(cli.link.emit_relocs && cli.link.export_all && cli.link.export_data);
        assert!(
            !cli.link.discard_locals && cli.link.discard_none,
            "the last of -X and --discard-none holds"
        );
        assert!(!cli.link.apply_dynamic_relocs);
        assert!(cli.link.strip_debug && cli.link.fix_cortex_a53_843419);
        assert_eq!(
            parse(&["--script=x.ld", "a.o"]).link.script_path.unwrap(),
            PathBuf::from("x.ld")
        );
        assert_eq!(
            parse(&["-Tx.ld", "a.o"]).link.script_path.unwrap(),
            PathBuf::from("x.ld")
        );
        assert_eq!(
            reject(&["-z", "nope", "a.o"]),
            ("badc: error: unsupported -z keyword `nope`".to_string(), 1)
        );
        assert_eq!(
            reject(&["-z", "max-page-size=3", "a.o"]),
            (
                "badc: error: -z max-page-size requires a power of two".to_string(),
                1
            )
        );
        assert_eq!(
            reject(&["-T"]),
            (
                "badc: error: -T/--script requires a file argument".to_string(),
                1
            )
        );
    }

    #[test]
    fn ld_emulation_names_a_target_only_when_none_was_given() {
        assert_eq!(parse(&["-melf_x86_64", "a.c"]).target, Target::LinuxX64);
        assert_eq!(
            parse(&["-m", "aarch64linux", "a.c"]).target,
            Target::LinuxAarch64
        );
        assert_eq!(
            parse(&[X64, "-maarch64linux", "a.c"]).target,
            Target::LinuxX64
        );
        assert_eq!(
            reject(&["-m", "nope", "a.c"]),
            ("badc: error: unknown emulation `nope`".to_string(), 1)
        );
        assert_eq!(
            reject(&["-m"]),
            ("badc: error: -m requires an emulation name".to_string(), 1)
        );
    }

    /// Each marker stands before the positional input it precedes
    /// (`positional[0]` is argv[0]), so a `-l` inside a span stays inside.
    #[test]
    fn link_markers_keep_their_place_among_the_positionals() {
        let cli = parse(&[
            "a.o",
            "--whole-archive",
            "b.a",
            "-lx",
            "--no-whole-archive",
            "-Wl,--start-group,-ly,c.a,-)",
            "-lz",
        ]);
        assert_eq!(cli.positional[1..], ["a.o", "b.a", "c.a"]);
        assert_eq!(
            cli.link.markers,
            [
                (2, LinkMarker::WholeArchive(true)),
                (3, LinkMarker::Lib("x".to_string())),
                (3, LinkMarker::WholeArchive(false)),
                (3, LinkMarker::Group(true)),
                (3, LinkMarker::Lib("y".to_string())),
                (4, LinkMarker::Group(false)),
                (4, LinkMarker::Lib("z".to_string())),
            ]
        );
        for (args, msg) in [
            (
                &["--start-group", "--start-group", "a.a"][..],
                "may not be nested",
            ),
            (&["a.a", "--end-group"], "--end-group without --start-group"),
            (&["-Wl,-(", "a.a"], "--start-group without --end-group"),
        ] {
            let (text, code) = reject(args);
            assert!(text.contains(msg) && code == 1, "{args:?}: {text}");
        }
    }

    #[test]
    fn home_and_sysroot_take_both_spellings() {
        use std::path::Path;
        let cli = parse(&["--badc-home=/h", "--sysroot=/r", "a.c"]);
        assert_eq!(cli.badc_home.as_deref(), Some(Path::new("/h")));
        assert_eq!(cli.sysroot.as_deref(), Some(Path::new("/r")));
        let cli = parse(&["--badc-home", "/h", "--sysroot", "/r", "a.c"]);
        assert_eq!(cli.badc_home.as_deref(), Some(Path::new("/h")));
        assert_eq!(cli.sysroot.as_deref(), Some(Path::new("/r")));
        // An empty operand is the withdrawal the driver acts on.
        let cli = parse(&["--badc-home=", "--sysroot=", "a.c"]);
        assert_eq!(cli.badc_home.as_deref(), Some(Path::new("")));
        assert_eq!(cli.sysroot.as_deref(), Some(Path::new("")));
        assert!(reject(&["a.c", "--badc-home"]).0.contains("--badc-home"));
        assert!(reject(&["a.c", "--sysroot"]).0.contains("--sysroot"));
    }

    #[test]
    fn entry_and_subsystem_override_the_source_pragmas() {
        let cli = parse(&["--entry=start", "--subsystem=efi_application", "a.o"]);
        assert_eq!(cli.link.entry.as_deref(), Some("start"));
        assert_eq!(cli.link.subsystem, Some(badc::Subsystem::EfiApplication));
        assert!(
            reject(&["--subsystem=nope", "a.o"])
                .0
                .contains("unknown kind `nope`")
        );
        let gui = parse(&["-mconsole", "-mwindows", "a.o"]);
        assert_eq!(gui.link.subsystem, Some(badc::Subsystem::Windows));
        let cui = parse(&["-mwindows", "-mconsole", "a.o"]);
        assert_eq!(cui.link.subsystem, Some(badc::Subsystem::Console));
    }

    #[test]
    fn subsystem_kinds_are_taken_in_any_case_and_with_dashes_for_underscores() {
        use badc::Subsystem::*;
        for (spelling, want) in [
            ("console", Console),
            ("CONSOLE", Console),
            ("Console", Console),
            ("cui", Console),
            ("WINDOWS", Windows),
            ("GUI", Windows),
            ("NT", Native),
            ("Native", Native),
            ("Driver", Driver),
            ("efi-application", EfiApplication),
            ("EFI_Application", EfiApplication),
            ("EFI-BOOT-SERVICE-DRIVER", EfiBootServiceDriver),
            ("efi_runtime_driver", EfiRuntimeDriver),
            ("EFI-ROM", EfiRom),
            ("Efi-Rom", EfiRom),
        ] {
            let cli = parse(&[&format!("--subsystem={spelling}"), "a.o"]);
            assert_eq!(cli.link.subsystem, Some(want), "{spelling}");
        }
        let (msg, _) = reject(&["--subsystem=efi", "a.o"]);
        assert!(
            msg.contains("unknown kind `efi`") && msg.contains(badc::Subsystem::KINDS),
            "got: {msg}"
        );
    }

    /// `-std=` selects the GNU dialect and the edition, as gcc 16 names
    /// them; any other name is rejected.
    #[test]
    fn dialect_selects_the_edition_and_strict_conformance() {
        assert!(parse(&["-std=gnu11", "a.c"]).front.gnu_dialect);
        assert!(!parse(&["-std=c99", "a.c"]).front.gnu_dialect);
        assert!(!parse(&["-std=iso9899:1999", "a.c"]).front.gnu_dialect);
        assert!(parse(&["--gnu", "a.c"]).front.gnu);
        // Trigraphs follow an ISO dialect before C23 unless a flag says.
        let trigraphs = |args: &[&str]| parse(args).front.compile_options("a.c").trigraphs;
        assert!(trigraphs(&["-std=c17", "a.c"]) && trigraphs(&["-std=iso9899:1999", "a.c"]));
        assert!(!trigraphs(&["a.c"]) && !trigraphs(&["-std=gnu17", "a.c"]));
        assert!(!trigraphs(&["-std=c23", "a.c"]));
        assert!(trigraphs(&["-std=gnu11", "-trigraphs", "a.c"]));
        assert!(!trigraphs(&["-std=c99", "-fno-trigraphs", "a.c"]));
        assert!(parse(&["--target=windows-x64", "--msvc", "a.c"]).front.msvc);
        let (message, _) = reject(&[X64, "--msvc", "-c", "a.c"]);
        assert!(
            message.contains("`--msvc` applies to the Windows targets"),
            "{message}"
        );
        assert!(parse(&["-nostdinc", "a.c"]).front.nostdinc);
        let lib = parse(&["-nostdlibinc", "a.c"]).front;
        assert!(lib.nostdlibinc && !lib.nostdinc);
        let edition = |s: &str| parse(&[s, "a.c"]).front.std.0;
        assert_eq!(parse(&["a.c"]).front.std.0, Some(201710));
        assert_eq!(edition("-std=gnu89"), None);
        assert_eq!(edition("-std=iso9899:199409"), Some(199409));
        assert_eq!(edition("-std=c9x"), Some(199901));
        assert_eq!(edition("-std=gnu18"), Some(201710));
        assert_eq!(edition("-std=c2x"), Some(202311));
        assert_eq!(edition("-std=iso9899:2024"), Some(202311));
        assert_eq!(edition("-std=gnu2y"), Some(202500));
        for name in ["fortran", "c95", "c24", "gnu", "c"] {
            assert_eq!(
                reject(&[&format!("-std={name}"), "a.c"]),
                (
                    format!("badc: error: unknown C dialect `{name}` (-std=)"),
                    1
                )
            );
        }
    }

    #[test]
    fn an_unknown_target_is_a_command_line_error() {
        // A misspelled target is the user's input, not a broken
        // invariant, so it reports like every other rejected option.
        assert_eq!(
            reject(&["--target=linux-x86", "-c", "a.c"]),
            (
                "badc: error: unknown target `linux-x86` (--target=); badc targets \
                 `macos-aarch64`, `linux-aarch64`, `linux-x64`, `windows-x64`, \
                 `windows-arm64`, `wasm32`, `wasm32-wasi`, `wasm64`, `wasm64-wasi`"
                    .to_string(),
                1
            )
        );
        assert_eq!(
            parse(&["--target=x86_64-unknown-linux-gnu", "-c", "a.c"])
                .target
                .id_str(),
            "linux-x64"
        );
        assert_eq!(
            parse(&["--target=wasm64-unknown-unknown", "-c", "a.c"])
                .target
                .id_str(),
            "wasm64"
        );
        assert_eq!(
            parse(&["--target=wasm64-wasip1", "-c", "a.c"])
                .target
                .id_str(),
            "wasm64-wasi"
        );
    }

    #[test]
    fn quiet_and_include_tracing_are_flags_of_the_run() {
        assert!(parse(&["-q", "a.c"]).quiet);
        assert!(parse(&["--quiet", "a.c"]).quiet);
        assert!(parse(&["-H", "a.c"]).front.show_includes);
        assert!(parse(&["--show-includes", "a.c"]).front.show_includes);
        assert_eq!(parse(&["--inline-cap=7", "a.c"]).codegen.inline_cap, 7);
        assert_eq!(
            reject(&["--inline-cap=x", "a.c"]),
            (
                "badc: error: --inline-cap=N requires a non-negative integer".to_string(),
                1
            )
        );
    }

    /// `-Winline` reaches the emitter in the codegen options' diagnostic
    /// configuration, and the diagnostic grammar's negation, ordering
    /// and `-Werror=` forms apply to it.
    #[test]
    fn the_inline_report_follows_its_diagnostic_level() {
        use badc::diag::{Code, Level};
        let level = |args: &[&str]| {
            let cli = parse(args);
            cli.codegen
                .relocatable_options(false, false, &cli.front.diag)
                .diag
                .level(Code::INLINE)
        };
        assert_eq!(level(&["a.c"]), Level::Ignore);
        assert_eq!(level(&["-Winline", "a.c"]), Level::Warning);
        assert_eq!(level(&["-Winline", "-Wno-inline", "a.c"]), Level::Ignore);
        assert_eq!(level(&["-Werror=inline", "a.c"]), Level::Error);
        // Not a member of any group.
        assert_eq!(level(&["-Wall", "-Wextra", "a.c"]), Level::Ignore);
    }

    /// gcc's `-pthread`, `-pedantic` / `-pedantic-errors` and `-dM`, and the
    /// Darwin driver's `-arch`, which names the macOS target's arm64 alone.
    #[test]
    fn gcc_and_darwin_driver_options_take_their_meanings() {
        let defines = parse(&["-pthread", "-c", "a.c"]).front.defines;
        assert!(defines.contains(&("_REENTRANT".to_string(), "1".to_string())));
        let diag = |args: &[&str]| format!("{:?}", parse(args).front.diag);
        assert_eq!(diag(&["-pedantic", "a.c"]), diag(&["-Wpedantic", "a.c"]));
        assert_eq!(
            diag(&["-pedantic-errors", "a.c"]),
            diag(&["-Werror=pedantic", "a.c"])
        );
        assert!(parse(&["-dM", "-E", "a.c"]).front.dump_macros);
        let mac = "--target=macos-aarch64";
        parse(&[mac, "-arch", "arm64", "-c", "a.c"]);
        for (args, want) in [
            (
                &[mac, "-arch", "x86_64"][..],
                "badc does not build for macOS",
            ),
            (
                &[mac, "-arch", "sparc"][..],
                "invalid arch name `-arch sparc`",
            ),
            (
                &[X64, "-arch", "x86_64"][..],
                "unsupported option `-arch` for target `linux-x64`",
            ),
        ] {
            let args = [args, &["-c", "a.c"]].concat();
            let (message, _) = reject(&args);
            assert!(message.contains(want), "{args:?}: {message}");
        }
        let hidden = parse(&["-fvisibility=hidden", "-c", "a.c"])
            .front
            .default_visibility;
        assert_eq!(hidden, Some(badc::SymVisibility::Hidden));
        let last = parse(&["-fvisibility=hidden", "-fvisibility=default", "-c", "a.c"]);
        assert_eq!(last.front.default_visibility, None);
        let (message, _) = reject(&["-fvisibility=secret", "-c", "a.c"]);
        assert!(
            message.contains("unrecognized visibility value"),
            "{message}"
        );
    }

    #[test]
    fn help_lists_the_code_generation_link_and_debug_options() {
        for opt in [
            "-mcmodel=",
            "-mno-sse",
            "-mgeneral-regs-only",
            "-mstrict-align",
            "-mindirect-branch=",
            "-mfunction-return=",
            "-mharden-sls=",
            "-fcf-protection=",
            "-mbranch-protection=",
            "-T <script>",
            "--whole-archive",
            "--start-group",
            "--ld <args>",
            "--dump-ssa",
            "--verify-ssa",
            "--inline-cap=",
            "--dump-native-link",
            "\n  -P ",
        ] {
            assert!(USAGE.contains(opt), "--help omits `{}`", opt.trim());
        }
    }

    /// `all` names every check where checks are turned off, trapped or
    /// recovered, `bounds-strict` included. It turns no check on, so
    /// `-fsanitize=all` is an error that lists the checks and groups. A bare
    /// `-fsanitize-trap` is `-fsanitize-trap=all`.
    #[test]
    fn sanitize_all_names_every_check_and_enables_none() {
        let every = (badc::SanitizerCheck::ALL.iter()).fold(0, |m, c| m | c.bit());
        let strict = badc::SanitizerCheck::named("bounds-strict").unwrap();
        let (message, _) = reject(&["-fsanitize=all", "a.c"]);
        assert!(
            message.starts_with("badc: error: -fsanitize=all"),
            "{message}"
        );
        for name in [
            "bounds-strict",
            "returns-nonnull-attribute",
            "undefined",
            "integer",
        ] {
            assert!(message.contains(name), "{name}: {message}");
        }
        let off = parse(&["-fsanitize=bounds-strict", "-fno-sanitize=all", "a.c"]);
        assert_eq!(off.front.sanitize.enabled, 0);
        for trap in [
            "-fsanitize-trap=all",
            "-fsanitize-trap",
            "-fsanitize-undefined-trap-on-error",
        ] {
            let cli = parse(&["-fsanitize=undefined,bounds-strict", trap, "a.c"]);
            assert_eq!(cli.front.sanitize.trap & every, every, "{trap}");
        }
        let abort = parse(&[
            "-fsanitize=bounds-strict",
            "-fno-sanitize-recover=all",
            "a.c",
        ]);
        assert_eq!(abort.front.sanitize.recover & strict, 0);
    }

    /// `-march=native` reads each extension of the x86-64-v3 baseline from
    /// the host; one the map does not know reads as absent and the option
    /// fails on every CPU.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn the_host_map_reads_every_baseline_extension() {
        for name in badc::X86Features::baseline_names() {
            assert!(host_x86_ext(name).is_some(), "{name}");
        }
    }

    /// gcc's `-finline-stringops[=fn,...]`: bare, every function; a list,
    /// those; `-fno-inline-stringops[=fn,...]` takes them out, in order. A
    /// name outside the four is refused.
    #[test]
    fn inline_stringops_takes_gcc_lists() {
        use badc::InlineStringOps as S;
        let named = |n| S::named(n).unwrap();
        let ops = |args: &[&str]| parse(args).front.inline_stringops;
        assert_eq!(ops(&["-finline-stringops", "a.c"]), S::ALL);
        assert_eq!(ops(&["-finline-stringops=memset", "a.c"]), named("memset"));
        assert_eq!(
            ops(&[
                "-finline-stringops=memset,memcpy",
                "-fno-inline-stringops=memset",
                "a.c"
            ]),
            named("memcpy")
        );
        assert_eq!(
            ops(&["-finline-stringops", "-fno-inline-stringops", "a.c"]),
            S::default()
        );
        let (message, _) = reject(&["-finline-stringops=strlen", "a.c"]);
        assert!(message.contains("strlen"), "{message}");
    }

    #[test]
    fn aliasing_fast_math_isysroot_and_target_spellings() {
        // `-fno-strict-aliasing` is a no-op because aliasing is not assumed;
        // `-fno-fast-math` clears a `Fast` FP contract without disturbing an
        // explicit `Off`.
        let _ = parse(&["-fno-strict-aliasing", "a.c"]);
        assert_eq!(
            parse(&["-ffp-contract=fast", "-fno-fast-math", "a.c"])
                .front
                .fp_contract,
            badc::FpContract::On
        );
        assert_eq!(
            parse(&["-ffp-contract=off", "-fno-fast-math", "a.c"])
                .front
                .fp_contract,
            badc::FpContract::Off
        );

        // `-isysroot <dir>` aliases `--sysroot <dir>`.
        assert_eq!(
            parse(&["-isysroot", "/sdk", "a.c"]).sysroot.as_deref(),
            Some(std::path::Path::new("/sdk"))
        );
        assert!(reject(&["a.c", "-isysroot"]).0.contains("-isysroot"));

        // `-target <spec>` and `--target <spec>` alias `--target=<spec>`, and
        // Clang's versioned Darwin triples map to `macos-aarch64`.
        for spec in [
            "aarch64-apple-macosx12.0.0",
            "aarch64-apple-macos15",
            "aarch64-apple-darwin24.1",
            "arm64-apple-macosx14.5",
            "arm64-apple-darwin",
        ] {
            assert_eq!(
                parse(&["-target", spec, "-c", "a.c"]).target.id_str(),
                "macos-aarch64",
                "{spec}"
            );
        }
        assert_eq!(
            parse(&["--target", "linux-x64", "-c", "a.c"])
                .target
                .id_str(),
            "linux-x64"
        );
        assert!(
            reject(&["-target", "aarch64-apple-macosxfoo", "-c", "a.c"])
                .0
                .contains("unknown target")
        );
        assert!(reject(&["a.c", "-target"]).0.contains("-target"));
    }

    #[cfg(feature = "modula2")]
    #[test]
    fn modula2_extensions_select_the_frontend() {
        use SourceKind::{Asm, C, Modula2};
        let cli = parse(&[
            "-c",
            "a.c",
            "b.s",
            "c.mod",
            "D.MOD",
            "e.m2",
            "f.mi",
            "g.def",
            "H.DEF",
            "i.md",
            "-xc",
            "j.mod",
            "-x",
            "modula2-pim",
            "k.txt",
            "-x",
            "none",
            "l.c",
        ]);
        let c = C {
            preprocessed: false,
        };
        let asm = Asm { preprocess: false };
        let m2 = Modula2 { dialect: None };
        let m2_pim = Modula2 {
            dialect: Some(badc::m2::Dialect::Pim),
        };
        assert!(cli.front.source_kind("a.c") == c);
        assert!(cli.front.source_kind("b.s") == asm);
        for p in ["c.mod", "D.MOD", "e.m2", "f.mi", "g.def", "H.DEF", "i.md"] {
            assert!(cli.front.source_kind(p) == m2, "{p}");
        }
        assert!(cli.front.source_kind("j.mod") == c);
        assert!(cli.front.source_kind("k.txt") == m2_pim);
        assert!(cli.front.source_kind("l.c") == c);
        let cli = parse(&["--m2-dialect=gm2-pim", "a.mod"]);
        assert_eq!(cli.front.m2_dialect, badc::m2::Dialect::Gm2Pim);
        assert!(reject(&["--m2-dialect=gnu", "a.mod"]).0.contains("gm2-iso"));
    }
}
