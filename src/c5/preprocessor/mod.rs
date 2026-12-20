//! Preprocessor that runs before the lexer.
//!
//! Line-based: each input line becomes a macro-substituted line of
//! output, or a blank line for a directive or an inactive conditional
//! branch. Line counts are preserved one-for-one -- including the
//! blank fillers emitted for each consumed `\` continuation -- so
//! lexer and parser error messages keep accurate line numbers.
//!
//! Directives:
//!
//! * `#define NAME BODY` / `#define NAME(params) BODY` -- object- and
//!   function-like macros; a body may span lines with a trailing `\`.
//!   Expansion is recursive and cycle-safe. `#undef NAME` removes a
//!   definition. The CLI's `-D NAME` predefines with body `1` and
//!   `-D NAME=` with an empty body (see [`Preprocessor::define`]).
//! * `#ifdef` / `#ifndef` / `#if` / `#elif` / `#else` / `#endif`,
//!   nestable. The operand is a C integer constant expression
//!   evaluated at 64 bits, plus `defined(NAME)` / `defined NAME`; an
//!   identifier that is no macro evaluates to 0 (C99 6.10.1).
//! * `#include <name.h>` / `#include "name.h"` -- the filesystem
//!   search paths first (the quoted form also searching the including
//!   file's directory), then the embedded registry (see
//!   [`super::headers`]). A repeat include is dropped once the header
//!   has used `#pragma once`.
//! * `#error MESSAGE` aborts compilation; `#warning MESSAGE` reports a
//!   diagnostic and continues; `#line` (and the GNU `# NN "file"`
//!   marker) adjusts the reported line number and file name.
//!
//! Pragmas:
//!
//! * `#pragma once` -- drop further `#include` of the same header.
//! * `#pragma dylib(name, "path")` -- introduce a logical dylib the
//!   codegen attaches bindings to. `name` is the c5-side handle (e.g.
//!   `libc`); `path` is the loader search name or filesystem path
//!   (`libc.so.6`, `/usr/lib/libSystem.B.dylib`, `msvcrt.dll`).
//! * `#pragma binding(dylib_name::local_name, "real_symbol")` -- bind
//!   the c5-side identifier `local_name` to `real_symbol` exported by
//!   `dylib_name`, so a call to `local_name` lands on that import.
//!   Naming the dylib makes the pair order-independent.
//! * `#pragma pack(push|pop|N)` -- struct field alignment.
//! * `#pragma GCC visibility push(vis)` / `pop` -- ELF visibility for the
//!   declarations in the pragma's extent.
//! * `#pragma intrinsic("name")` -- mark a name (e.g. `alloca`) as a
//!   compiler intrinsic.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};

use crate::hash::HashMap;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use super::codegen::{BinaryFormat, CodeModel, ElfClass, Target};
use super::diag::{Code, Diagnostic, Loc, Sink};
use super::error::C5Error;

/// One declared dylib plus the bindings that target it. Created
/// by `#pragma dylib(name, "path")`; populated by subsequent
/// `#pragma binding(name::c4_fn, "real_symbol")` directives that
/// reference this dylib through its `name`.
#[derive(Debug, Clone)]
pub struct DylibSpec {
    /// c5-side identifier for this dylib (`libc`, `kernel32`), named by
    /// each binding's `name::c4_fn` left-hand side.
    pub name: String,
    /// Path or loader-search name (`/usr/lib/libSystem.B.dylib`,
    /// `libc.so.6`, `msvcrt.dll`), passed through to the IAT entry /
    /// DT_NEEDED record verbatim.
    ///
    /// Read by tests; the codegen reads the same path through the
    /// `ResolvedDylib` view built during import resolution.
    #[allow(dead_code)]
    pub path: String,
    /// Bindings whose qualifier referenced `Self::name`.
    pub bindings: Vec<Binding>,
    /// The declaration came from a header the compiler ships, so it
    /// states what that header's functions bind through rather than a
    /// dependency of the program: `<math.h>` names libm whether or not
    /// the unit calls one of its functions. Such a library reaches the
    /// image only when an import routes to it. A declaration in the
    /// unit's own source is a load-time dependency and is recorded
    /// whether or not a symbol binds through it, which is how a program
    /// pulls in a library it reaches only by runtime lookup.
    pub own_header: bool,
}

/// One `#pragma binding(dylib::local_name, "real_symbol")` declaration.
/// Owned by the [`DylibSpec`] whose `name` matched the qualifier.
#[derive(Debug, Clone)]
pub struct Binding {
    // The prototype fields below are filled by the parser when it folds
    // a Sys symbol's prototype onto the binding; the preprocessor sees
    // no prototypes and leaves them at their defaults.
    /// The prototype ended with `, ...)`, so the call site needs the
    /// platform's variadic ABI (macOS arm64 stack packing, SysV
    /// `xor eax, eax`).
    pub is_variadic: bool,
    /// The declaration has a parameter type list (C17 6.7.6.3), so a call
    /// to a non-variadic one passes no System V vector-register count.
    pub prototyped: bool,
    /// Fixed (non-variadic) parameter count, meaningful only with
    /// `is_variadic`: AAPCS64 passes those in registers and spills only
    /// the variadic tail.
    pub fixed_args: usize,
    /// Return type, encoded as `Symbol::type_` is, or `None` before a
    /// prototype. The codegen reads it to decide whether a libc return needs
    /// sign- or zero-extension -- the Win64 ABI leaves the upper 32 bits of
    /// RAX undefined for an `int` return, which a 64-bit comparison would
    /// then read.
    pub return_type_tag: Option<i64>,
    /// Per-fixed-parameter type tags, encoded as `return_type_tag` is.
    /// Carried into `ResolvedImport` so the DWARF emitter can type each
    /// PLT trampoline's `DW_TAG_formal_parameter` children.
    pub param_types: Vec<i64>,
    /// c5-side name the source uses (e.g. `printf`).
    pub local_name: String,
    /// Symbol name exported by the dylib. Differs from `local_name` on
    /// macOS (leading `_`) and for Windows aliases (`mprotect` ->
    /// `VirtualProtect`).
    ///
    /// Read by tests; the codegen reads the same string through the
    /// `ResolvedImport` view built during import resolution.
    #[allow(dead_code)]
    pub real_symbol: String,
    /// The `#pragma binding(data <lib>::<name>, "...")` form: a data
    /// object, which resolves to a COPY relocation binding the host's
    /// symbol into the image rather than to a PLT/GOT call slot.
    pub is_data: bool,
}

/// One function-like macro entry: parameter list + body. Object-like
/// macros are stored separately in `macros` as plain strings.
#[derive(Debug, Clone, PartialEq)]
struct FnMacro {
    /// Named parameters in source order, *not* including the `...` of
    /// a variadic macro -- variadics are flagged by `is_variadic` and
    /// the trailing arguments accessed through `__VA_ARGS__`.
    params: Vec<String>,
    body: String,
    /// `true` for `#define foo(a, ...)` -- any extra arguments are
    /// joined with `, ` and substituted for `__VA_ARGS__` in the body.
    is_variadic: bool,
    /// The variadic-tail name for the GNU C named-rest form
    /// `#define foo(a, rest...)`: `Some("rest")`. The body reaches the
    /// trailing arguments through this name in addition to
    /// `__VA_ARGS__`. `None` for the standard `...` form.
    va_name: Option<String>,
}

/// What `#pragma push_macro` saves of a name: its definition, or that
/// it had none.
#[derive(Debug, Clone, PartialEq)]
enum SavedMacro {
    Undefined,
    Object(String),
    Function(FnMacro),
}

/// Output of a successful preprocessor run: the substituted source
/// for the lexer plus the side data the codegen will pick up later.
pub(crate) struct Preprocessor {
    // Hash maps rather than BTreeMaps: `macros` is probed once per
    // source identifier, where a tree walk's log-N string-prefix
    // compares measured as the frontend's hot spot.
    macros: HashMap<String, String>,
    /// `-fgnuc-version=`: the GNU C version the identity claims.
    gnuc_version: Option<[u32; 3]>,
    /// The GNU C identity macros are defined (`--gnu`).
    gnu: bool,
    /// Compilation target; Windows include resolution is
    /// case-insensitive, matching its filesystems.
    target: Target,
    /// The `wchar_t` in force for this unit, tracking `-fshort-wchar`
    /// through [`Self::set_unit_model`]. `#if` types an `L'...'`
    /// constant by it, and the `__WCHAR_*__` predefines report it.
    pub(super) wchar: crate::c5::codegen::WcharType,
    /// Whether plain `char` is signed in this unit, tracking
    /// `-fsigned-char` / `-funsigned-char` through
    /// [`Self::set_plain_char_signed`]. `#if` types a single-character
    /// constant by it, and `__CHAR_UNSIGNED__` reports it.
    pub(super) char_signed: bool,
    fn_macros: HashMap<String, FnMacro>,
    /// `#pragma push_macro` saves per name, latest last; a name leaves
    /// the map when its last save is popped.
    pushed_macros: HashMap<String, Vec<SavedMacro>>,
    /// One entry per `#pragma dylib(name, "path")`, in the order
    /// declared. Each entry collects the bindings whose
    /// `name::c4_fn` qualifier referenced its [`DylibSpec::name`].
    pub dylibs: Vec<DylibSpec>,
    /// Index of `dylibs` by [`DylibSpec::name`]. Every `#pragma
    /// binding` looks its dylib up here; `parse_pragma_dylib` is the
    /// only site that appends to either.
    dylib_index: HashMap<String, usize>,
    /// One entry per `#pragma export(<name>)`, in declaration order.
    /// The compiler checks each name against a function defined in this
    /// unit and threads the list onto `Program::exports`, which the
    /// shared-object writers promote to externally visible symbols.
    /// Everything else keeps the c5 default, file-scope-static linkage.
    pub exports: Vec<String>,
    /// Membership half of `exports`, which keeps its declaration order
    /// because the export tables are written in it.
    export_names: BTreeSet<String>,
    /// `#pragma weak name` and `#pragma weak name = target`, in source order.
    pub weak_pragmas: Vec<(String, Option<String>)>,
    /// Files that opted in to single inclusion via `#pragma once`. A
    /// later `#include` that resolves to one of them, by any spelling, is
    /// dropped.
    pragma_once_files: BTreeSet<include::FileId>,
    /// Files the unit has read, which an `#import` skips.
    entered_files: BTreeSet<include::FileId>,
    /// Controlling macro of each processed file whose whole content sits
    /// inside one `#ifndef X` / `#endif` pair. While `X` is defined such
    /// a file contributes nothing, so a repeat `#include` of that file is
    /// dropped instead of being read and scanned again (C99 6.10.2).
    include_guards: HashMap<include::FileId, String>,
    /// Headers being expanded, innermost last, each with the search step
    /// that supplied it. `find_include` reads the step for its closed-set
    /// rule -- only a file served from the own set resolves its includes
    /// there first, so a foreign header whose spelling collides with a
    /// bundled name keeps `-I` order -- and resumes `#include_next` past it.
    include_stack: Vec<include::IncludeFrame>,
    /// The names of the files being read, the primary source first.
    open_files: Vec<String>,
    /// cl's quoted-include search (`--msvc`): after the including file's
    /// directory, those of the files that include it, innermost first.
    msvc_include_search: bool,
    /// `#include` search paths (the CLI's `-I` plus the driver's
    /// overlays), probed in order before the bundled in-binary headers,
    /// so an on-disk copy of a bundled header overrides it. Read only
    /// under `cfg(feature = "std")`; the no_std build keeps the field
    /// and resolves from the embedded set.
    search_paths: SearchPaths,
    /// On-disk copies of the compiler's own header set, probed by name
    /// ahead of the in-binary bodies. See `add_own_header_root`.
    own_header_roots: SearchPaths,
    /// Files an embedder supplies, by normalized path, read ahead of the
    /// filesystem. See `set_files`.
    files: alloc::collections::BTreeMap<String, Vec<u8>>,
    /// Directories probed for `#include "..."` only (the `-iquote`
    /// scope), after the including file's directory and before
    /// `search_paths`. An angle include never reads them.
    quote_search_paths: SearchPaths,
    /// `--embed-dir` directories: where `#embed <...>` searches, and
    /// `#embed "..."` after the including file's directory.
    embed_search_paths: SearchPaths,
    /// `-isystem` directories: probed after `search_paths` and before the
    /// bundled headers, and their headers are system headers.
    isystem_paths: SearchPaths,
    /// System header directories, probed only after the bundled headers:
    /// a third-party header the embedded set lacks (`zlib.h`,
    /// `libfdt.h`) resolves there, while a standard header keeps the
    /// embedded copy, which carries the `#pragma binding` metadata the
    /// system copy lacks. The driver fills them from the declared
    /// sysroot; empty without one, or under `--nostdinc`.
    system_fallback_paths: SearchPaths,
    /// `-nostdinc`: the bundled set and `system_fallback_paths` leave
    /// the search, so a name no `-I` / `-iquote` path carries is an
    /// error rather than badc's own libc.
    nostdinc: bool,
    /// clang's `-nostdlibinc`: as `nostdinc`, but the compiler's own
    /// headers ([`crate::c5::headers::compiler_header`]) stay.
    nostdlibinc: bool,
    /// The directory `-print-file-name=include` names. Wherever a search
    /// path names it, the compiler's own headers resolve there from the
    /// bundled set, and no other name does.
    compiler_include_dir: Option<String>,
    /// `-fno-builtin`: `#pragma intrinsic(name)` registers no library
    /// name, so a call spelled with it lowers as a call rather than as
    /// the instruction badc has for it. A reserved name stays bound.
    no_builtin: bool,
    /// `-fno-builtin-<name>`: the same for the names given.
    no_builtin_names: BTreeSet<String>,
    /// The most tokens one line's macro expansion holds.
    pub(crate) expansion_limit: usize,
    /// The `-include FILE` set: headers processed as if the user had
    /// written `#include "name"` at the top of the unit, resolved
    /// through the same chain.
    force_includes: Vec<String>,
    /// Filename for the unit's opening `#line 1 "..."` marker, hence for
    /// every diagnostic naming it. `"<source>"` until the CLI supplies
    /// the argv path. The DWARF emitter reads `Program::source_path`
    /// instead.
    source_label: String,
    /// The unit is one of the compiler's own C library sources
    /// ([`crate::CompileOptions::own_source`]).
    own_source: bool,
    /// Diagnostics from this pass and the state that resolves their
    /// level: what the command line asked for, and the diagnostic
    /// pragmas as the pass reaches them. Drained into
    /// `Compiler::warnings`, so one `Program::warnings` list carries
    /// every front-end diagnostic.
    pub sink: Sink,
    /// Include resolutions in directive order. Populated only when
    /// [`Self::set_track_includes`] is on. Renders the `-H` trace
    /// (via [`IncludeRecord::trace_line`]) and supplies the `-M`
    /// family's prerequisite list, so both read one list.
    pub include_records: Vec<IncludeRecord>,
    /// Where text the output does not copy verbatim from its source stands
    /// there, in output order: [`crate::c5::lexer::ColumnPlace`].
    pub column_places: Vec<crate::c5::lexer::ColumnPlace>,
    /// Where a number or character constant a macro's replacement list gave
    /// stands in the output, with the macro's name, in output order; kept
    /// with [`Self::macro_log`].
    pub literal_macros: Vec<(u32, String)>,
    /// The headers the bundled set or a system directory supplied, named
    /// as their line markers name them.
    pub system_headers: BTreeSet<String>,
    /// `true` when the build driver asked for include tracking (`-H`
    /// or a `-M`-family flag). Defaults to `false`; flipping it on
    /// costs one push to `include_records` per `#include` resolve
    /// attempt and nothing else.
    track_includes: bool,
    /// `true` for `-E` output: a pragma the pass consumes is also written
    /// at its position, `_Pragma` as a `#pragma` line, so the expansion
    /// compiles to the program its source does.
    keep_pragmas: bool,
    /// `true` for a `.i` unit, which translation phases 1-4 already
    /// produced: see [`Self::set_preprocessed`].
    preprocessed: bool,
    /// `true` for assembler-with-cpp input (a `.S` unit). A `#` line
    /// whose name is no directive then passes through with its tail
    /// macro-expanded, as GNU cpp does for assembler input; in C such
    /// a line is diagnosed and dropped.
    asm_source: bool,
    /// The edition `-std=` selects; see [`Self::set_std`].
    std: crate::c5::CStd,
    /// Whether translation phase 1 replaces trigraphs ([`Self::set_trigraphs`]).
    trigraphs: bool,
    /// `#pragma entrypoint(<id>)`: a non-`main` entry such as `WinMain`
    /// or a custom `_start`. `None` keeps `main`. Read by the compile
    /// pass for `entry_pc` and by the PE writer for
    /// AddressOfEntryPoint.
    pub entrypoint: Option<String>,
    /// `#pragma subsystem(<kind>)`, read by the PE writer for the
    /// optional header's Subsystem field. `None` keeps `console`;
    /// non-PE targets ignore it.
    pub subsystem: Option<Subsystem>,
    /// `#pragma comment(lib, "<name>")`: the unit's default libraries.
    pub default_libs: Vec<String>,
    /// `#pragma comment(linker, "<options>")` on a PE target.
    pub linker_directives: Vec<String>,
    /// The `__COUNTER__` predefine's per-unit counter: each expansion
    /// yields the current value and post-increments. A `Cell` because
    /// the substitution path takes `&self`.
    pub(crate) counter: Cell<i64>,
    /// First macro-expansion diagnostic of a substitution pass (C99
    /// 6.10.3p4 argument/parameter count mismatch). The substitution path
    /// returns a `String`, so the error is parked here and drained by the
    /// Result-returning caller (`process_named`, `eval_condition`).
    pending_error: RefCell<Option<C5Error>>,
    /// Warnings a substitution pass raised, with the buffer and line they
    /// point at, emitted once the line's output position is known.
    pending_warnings: RefCell<Vec<(Code, String, usize, String)>>,
    /// Lexed-body cache for the expansion engine, keyed by macro
    /// name and validated against the current body text, so a
    /// redefinition never serves stale tokens.
    body_toks: RefCell<crate::hash::HashMap<String, expand::CachedBody>>,
    /// A small id per macro name, for the hidesets' sorted id runs.
    hs_names: RefCell<crate::hash::HashMap<alloc::boxed::Box<str>, u32>>,
    /// Expansion-arena storage reused across lines.
    exp_scratch: RefCell<expand::ExpScratch>,
    /// Borland / Watcom `#pragma warn -<code>` codes the source asked to
    /// disable. No catalog row carries these identifiers, so the set
    /// records what the source asked for and filters nothing.
    pub(crate) warn_disabled: BTreeSet<alloc::string::String>,
    /// Diagnostic-pragma events this pass has recorded on the sink's
    /// `Control`. Read by [`Self::process_recording`] to tell whether
    /// the source pass left any.
    pub(crate) diag_pragmas: usize,
    /// `#pragma intrinsic("name")`: callable identifier to the
    /// `Intrinsic` discriminant the frontend stamps on the matching
    /// `Symbol::intrinsic`. A new one needs an `Intrinsic` variant in
    /// `op.rs` and an entry in [`Self::parse_pragma_intrinsic`].
    pub intrinsics: alloc::collections::BTreeMap<String, i64>,
    /// `#pragma function(name, ...)`: call-site intrinsics the unit calls
    /// and may define as functions, as MSVC's pragma makes them.
    pub functions: alloc::collections::BTreeSet<String>,
    /// MSVC-form `#pragma intrinsic` names no builtin answers, with the
    /// pragma's site: the compiler reports those no intrinsic header
    /// declares, as MSVC's C4163.
    pub unresolved_intrinsics: Vec<(String, Loc)>,
    /// Recording state for the source pass of a compile that may retry
    /// with an extended force-include list; see [`Self::process_recording`].
    /// `None` outside that pass.
    reuse: Option<Box<ReuseRecorder>>,
    /// Definition order for [`Self::logged_macros`]; `None` unless
    /// `adopt_aro`, under the `zig` feature, asked for it.
    macro_log: Option<macro_log::MacroLog>,
    /// The Aro configuration `zig translate-c` runs, whose predefines and
    /// feature-check operators the unit takes.
    #[cfg(feature = "zig")]
    aro: Option<alloc::boxed::Box<aro::Unit>>,
}

/// Insertion-ordered set of directories. `#include` probes them in
/// order, so the sequence is part of the resolution rule; the set half
/// keeps a repeated `-I` out without scanning what is already there.
#[derive(Default)]
pub(crate) struct SearchPaths {
    order: Vec<String>,
    seen: BTreeSet<String>,
}

impl SearchPaths {
    fn add(&mut self, path: &str) {
        if !self.seen.contains(path) {
            self.seen.insert(path.to_string());
            self.order.push(path.to_string());
        }
    }

    #[cfg(feature = "std")]
    pub(super) fn iter(&self) -> impl Iterator<Item = &String> {
        self.order.iter()
    }
}

/// Identifier-membership filter for the pass-reuse check. A bit set
/// keyed on a fixed hash, safe in one direction: a hit may be a false
/// positive (the retry then falls back to a full run), a miss is exact.
/// `Cell` bits, since the expansion sites record through `&Preprocessor`.
pub(crate) struct ObsFilter {
    mask: usize,
    bits: alloc::boxed::Box<[Cell<u64>]>,
}

impl ObsFilter {
    /// One bit per source byte keeps distinct identifiers sparse;
    /// clamped so tiny units stay accurate and huge ones stay cheap.
    fn sized_for(source_len: usize) -> Self {
        let bits = source_len.next_power_of_two().clamp(1 << 17, 1 << 24);
        ObsFilter {
            mask: bits - 1,
            bits: alloc::vec![Cell::new(0u64); bits / 64].into_boxed_slice(),
        }
    }

    #[inline]
    fn probes(&self, h: u64) -> [usize; 2] {
        [h as usize & self.mask, (h >> 32) as usize & self.mask]
    }

    #[inline]
    fn set(&self, h: u64) {
        for i in self.probes(h) {
            let w = &self.bits[i / 64];
            w.set(w.get() | 1u64 << (i % 64));
        }
    }

    #[inline]
    fn hit(&self, h: u64) -> bool {
        self.probes(h)
            .into_iter()
            .all(|i| self.bits[i / 64].get() & (1u64 << (i % 64)) != 0)
    }
}

/// Eight-bytes-at-a-time multiplicative hash with a mixing finalizer,
/// so both probe indices draw on well-spread bits. The filter must
/// hash identically in the recording run and the retry run, so the
/// macro map's per-instance-seeded hasher cannot key it; this runs
/// once per identifier occurrence, hence the chunked walk.
#[inline]
fn obs_hash(name: &str) -> u64 {
    const K: u64 = 0x517c_c1b7_2722_0a95;
    let bytes = name.as_bytes();
    let mut h = bytes.len() as u64;
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for c in chunks {
        h = (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(K);
    }
    let mut tail = 0u64;
    for &b in remainder {
        tail = tail << 8 | b as u64;
    }
    h = (h.rotate_left(5) ^ tail).wrapping_mul(K);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^ (h >> 33)
}

/// Live recording for the source pass; drained into [`PpReuse`].
struct ReuseRecorder {
    /// Names the pass looked up, tested in a conditional, or
    /// defined / undefined.
    filter: ObsFilter,
    /// The pass expanded `__COUNTER__`.
    counter_used: Cell<bool>,
    /// Files the pass checked against the `#pragma once` / include-guard
    /// registries.
    consulted_includes: BTreeSet<include::FileId>,
    /// Files the pass imported.
    imported: BTreeSet<include::FileId>,
    /// `#pragma` directives feeding the side outputs the compile
    /// consumes, in source order: (args, line, filename).
    pragma_events: Vec<(String, usize, String)>,
}

/// One completed run's source pass, reusable by a re-run whose
/// force-include list extends this run's: the state at source entry,
/// what the pass observed of it, and what the pass produced.
pub(crate) struct PpReuse {
    source_text: String,
    /// Where the source's output began, which the recorded offsets count from.
    source_start: usize,
    macros: HashMap<String, String>,
    fn_macros: HashMap<String, FnMacro>,
    pushed_macros: HashMap<String, Vec<SavedMacro>>,
    once_files: BTreeSet<include::FileId>,
    entered_files: BTreeSet<include::FileId>,
    include_guards: HashMap<include::FileId, String>,
    counter: i64,
    warn_disabled: BTreeSet<String>,
    /// Whether the recorded source pass left diagnostic-pragma events.
    diag_pragmas: bool,
    filter: ObsFilter,
    counter_used: bool,
    consulted_includes: BTreeSet<include::FileId>,
    imported: BTreeSet<include::FileId>,
    pragma_events: Vec<(String, usize, String)>,
    warnings: Vec<Diagnostic>,
    unresolved_intrinsics: Vec<(String, Loc)>,
    include_records: Vec<IncludeRecord>,
    column_places: Vec<crate::c5::lexer::ColumnPlace>,
}

// Test hook: how many times the source (as opposed to the preamble or
// a reused pass) has been fully preprocessed on this thread.
#[cfg(any(test, feature = "codegen_test"))]
std::thread_local! {
    pub(crate) static FULL_SOURCE_PASSES: Cell<usize> = const { Cell::new(0) };
}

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

/// C99 5.2.4.2.2 floating-point characteristics in the gcc / clang
/// `__FLT_*` / `__DBL_*` / `__LDBL_*` spellings, which third-party
/// headers test directly and `<float.h>` derives its own names from.
/// `float` is IEEE binary32 and `double` binary64 everywhere; the
/// `__LDBL_*` row follows the target ABI's `long double` (x87 80-bit
/// on System V x86-64, binary128 on AAPCS64 ELF, binary64 elsewhere).
fn install_float_characteristics(macros: &mut HashMap<String, String>, target: Target) {
    const COMMON: &[(&str, &str)] = &[
        ("__FLT_RADIX__", "2"),
        ("__FLT_MANT_DIG__", "24"),
        ("__FLT_DIG__", "6"),
        ("__FLT_MIN_EXP__", "(-125)"),
        ("__FLT_MIN_10_EXP__", "(-37)"),
        ("__FLT_MAX_EXP__", "128"),
        ("__FLT_MAX_10_EXP__", "38"),
        ("__FLT_DECIMAL_DIG__", "9"),
        ("__FLT_EPSILON__", "1.19209290e-7F"),
        ("__FLT_MIN__", "1.17549435e-38F"),
        ("__FLT_MAX__", "3.40282347e+38F"),
        ("__FLT_NORM_MAX__", "3.40282347e+38F"),
        ("__FLT_DENORM_MIN__", "1.40129846e-45F"),
        ("__DBL_MANT_DIG__", "53"),
        ("__DBL_DIG__", "15"),
        ("__DBL_MIN_EXP__", "(-1021)"),
        ("__DBL_MIN_10_EXP__", "(-307)"),
        ("__DBL_MAX_EXP__", "1024"),
        ("__DBL_MAX_10_EXP__", "308"),
        ("__DBL_DECIMAL_DIG__", "17"),
        ("__DBL_EPSILON__", "2.2204460492503131e-16"),
        ("__DBL_MIN__", "2.2250738585072014e-308"),
        ("__DBL_MAX__", "1.7976931348623157e+308"),
        ("__DBL_NORM_MAX__", "1.7976931348623157e+308"),
        ("__DBL_DENORM_MIN__", "4.9406564584124654e-324"),
    ];
    // (MANT_DIG, DIG, MIN_EXP, MIN_10_EXP, MAX_EXP, MAX_10_EXP,
    //  DECIMAL_DIG, EPSILON, MIN, MAX, DENORM_MIN); MAX doubles as
    //  NORM_MAX and DECIMAL_DIG as the C99 5.2.4.2.2 __DECIMAL_DIG__.
    const LDBL_F64: (
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
    ) = (
        "53",
        "15",
        "(-1021)",
        "(-307)",
        "1024",
        "308",
        "17",
        "2.2204460492503131e-16L",
        "2.2250738585072014e-308L",
        "1.7976931348623157e+308L",
        "4.9406564584124654e-324L",
    );
    const LDBL_X87: (
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
    ) = (
        "64",
        "18",
        "(-16381)",
        "(-4931)",
        "16384",
        "4932",
        "21",
        "1.08420217248550443400745280086994171e-19L",
        "3.36210314311209350626267781732175260e-4932L",
        "1.18973149535723176502126385303097021e+4932L",
        "3.64519953188247460252840593361941982e-4951L",
    );
    const LDBL_BIN128: (
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
        &str,
    ) = (
        "113",
        "33",
        "(-16381)",
        "(-4931)",
        "16384",
        "4932",
        "36",
        "1.92592994438723585305597794258492732e-34L",
        "3.36210314311209350626267781732175260e-4932L",
        "1.18973149535723176508575932662800702e+4932L",
        "6.47517511943802511092443895822764655e-4966L",
    );
    let (mant, dig, min_exp, min_10, max_exp, max_10, dec_dig, eps, min, max, denorm) =
        match target.long_double() {
            crate::c5::codegen::LongDoubleKind::F64 => LDBL_F64,
            crate::c5::codegen::LongDoubleKind::X87 => LDBL_X87,
            crate::c5::codegen::LongDoubleKind::Binary128 => LDBL_BIN128,
        };
    let ldbl: &[(&str, &str)] = &[
        ("__LDBL_MANT_DIG__", mant),
        ("__LDBL_DIG__", dig),
        ("__LDBL_MIN_EXP__", min_exp),
        ("__LDBL_MIN_10_EXP__", min_10),
        ("__LDBL_MAX_EXP__", max_exp),
        ("__LDBL_MAX_10_EXP__", max_10),
        ("__LDBL_DECIMAL_DIG__", dec_dig),
        ("__LDBL_EPSILON__", eps),
        ("__LDBL_MIN__", min),
        ("__LDBL_MAX__", max),
        ("__LDBL_NORM_MAX__", max),
        ("__LDBL_DENORM_MIN__", denorm),
        // C99 5.2.4.2.2p11: decimal digits for the widest supported
        // format, i.e. the long double row's.
        ("__DECIMAL_DIG__", dec_dig),
    ];
    for (name, value) in COMMON.iter().chain(ldbl) {
        macros.insert((*name).to_string(), (*value).to_string());
    }
    for prefix in ["__FLT", "__DBL", "__LDBL"] {
        for trait_name in ["HAS_DENORM", "HAS_INFINITY", "HAS_QUIET_NAN"] {
            macros.insert(format!("{prefix}_{trait_name}__"), "1".to_string());
        }
    }
}

/// Install every predefine whose spelling or value follows the unit's
/// model, replacing whatever a previous call left; sole owner of these
/// names, so re-selecting leaves nothing from the other model behind.
///
/// `Elf32` on an x86 target is `-m16` / `-m32`, preprocessed as i386:
/// `__i386__` for `__x86_64__`, ILP32 for LP64, 32-bit
/// pointer / `long` / `size_t` / `wchar_t`, no `__int128`, and
/// `__code_model_32__`. `Elf32` never reaches an AArch64 target, which
/// would mean AArch32; the driver refuses the flag there.
///
/// `short_wchar` is `-fshort-wchar`; see [`Target::wchar_type`].
fn install_data_model(
    macros: &mut HashMap<String, String>,
    target: Target,
    class: ElfClass,
    code_model: CodeModel,
    short_wchar: bool,
) {
    let i386_ilp32 = class.is32() && target.is_x86_64();
    let ilp32 = i386_ilp32 || target.is_ilp32();
    // Both reserved spellings; the unreserved `i386` stays out, as bare
    // `linux` / `unix` do.
    const X86_64_NAMES: &[&str] = &["__x86_64__", "__x86_64", "__amd64__", "__amd64"];
    const I386_NAMES: &[&str] = &["__i386__", "__i386"];
    // The x86-64 baseline ISA, predefined for every x86-64 target; the i686
    // baseline of `-m32` has none of it.
    const X86_64_ISA: &[&str] = &[
        "__MMX__",
        "__SSE__",
        "__SSE2__",
        "__SSE_MATH__",
        "__SSE2_MATH__",
        "__FXSR__",
    ];
    for name in X86_64_NAMES
        .iter()
        .chain(I386_NAMES)
        .chain(X86_64_ISA)
        .chain(&[
            "__LP64__",
            "_LP64",
            "__ILP32__",
            "_ILP32",
            "__SIZEOF_INT128__",
            "__WCHAR_TYPE__",
            "__code_model_32__",
            "__code_model_small__",
            "__code_model_kernel__",
        ])
    {
        macros.remove(*name);
    }
    if target.is_x86_64() {
        let names: &[&[&str]] = if i386_ilp32 {
            &[I386_NAMES]
        } else {
            &[X86_64_NAMES, X86_64_ISA]
        };
        for name in names.iter().flat_map(|n| n.iter()) {
            macros.insert(name.to_string(), "1".to_string());
        }
    }
    // Windows is LLP64 -- 32-bit `long`, 64-bit pointer -- so neither.
    let model_macros: &[&str] = match (ilp32, target.is_windows()) {
        (true, _) => &["__ILP32__", "_ILP32"],
        (false, false) => &["__LP64__", "_LP64"],
        (false, true) => &[],
    };
    for name in model_macros {
        macros.insert(name.to_string(), "1".to_string());
    }
    // Lets a header write `typedef __SIZE_TYPE__ size_t;` blind.
    // i386 uses `unsigned int`/`int`; Clang wasm32 and LP64 use
    // `unsigned long`/`long`; Windows LLP64 uses `unsigned long long`/`long long`.
    let (size_ty, ptrdiff_ty) = match (i386_ilp32, target.is_windows()) {
        (true, _) => ("unsigned int", "int"),
        (false, true) => ("unsigned long long", "long long"),
        (false, false) => ("unsigned long", "long"),
    };
    macros.insert("__SIZE_TYPE__".to_string(), size_ty.to_string());
    macros.insert("__PTRDIFF_TYPE__".to_string(), ptrdiff_ty.to_string());
    macros.insert("__INTPTR_TYPE__".to_string(), ptrdiff_ty.to_string());
    macros.insert("__UINTPTR_TYPE__".to_string(), size_ty.to_string());
    install_stdint_model(macros, target, i386_ilp32, ilp32);
    let ptr_bytes = if ilp32 { "4" } else { "8" };
    for name in [
        "__SIZEOF_POINTER__",
        "__SIZEOF_SIZE_T__",
        "__SIZEOF_PTRDIFF_T__",
    ] {
        macros.insert(name.to_string(), ptr_bytes.to_string());
    }
    let long_bytes = if ilp32 || target.is_windows() {
        "4"
    } else {
        "8"
    };
    macros.insert("__SIZEOF_LONG__".to_string(), long_bytes.to_string());
    // The i386 SysV ABI keeps the x87 `long double` in 12 bytes.
    let long_double = if i386_ilp32 {
        12
    } else {
        target.long_double().size()
    };
    macros.insert(
        "__SIZEOF_LONG_DOUBLE__".to_string(),
        long_double.to_string(),
    );
    // Undefined on i386, which has no `__int128`.
    if !i386_ilp32 {
        macros.insert("__SIZEOF_INT128__".to_string(), "16".to_string());
    }
    // `wchar_t`'s width, underlying type and range, all from the one
    // `WcharType` the target defines, so the four predefines and the
    // `<stddef.h>` typedef that keys on `__WCHAR_TYPE__` cannot disagree.
    let wchar = target.wchar_type(short_wchar);
    macros.insert("__SIZEOF_WCHAR_T__".to_string(), wchar.bytes.to_string());
    macros.insert("__WCHAR_WIDTH__".to_string(), (8 * wchar.bytes).to_string());
    macros.insert(
        "__WCHAR_TYPE__".to_string(),
        wchar.spelling(i386_ilp32).to_string(),
    );
    let (wchar_max, wchar_min) = wchar.bound_macros();
    macros.insert("__WCHAR_MAX__".to_string(), wchar_max);
    macros.insert("__WCHAR_MIN__".to_string(), wchar_min);
    // An x86 unit names the selected code model; an aarch64 one defines
    // no such macro. An ELFCLASS32 object is the 32-bit model whatever
    // `-mcmodel` says.
    if target.is_x86_64() {
        let model = match (i386_ilp32, code_model) {
            (true, _) => "__code_model_32__",
            (false, CodeModel::Small) => "__code_model_small__",
            (false, CodeModel::Kernel) => "__code_model_kernel__",
        };
        macros.insert(model.to_string(), "1".to_string());
    }
}

/// The `<stdint.h>` types each platform's own headers give, under gcc's and
/// clang's predefined names. glibc makes `int64_t`, `intmax_t` and the
/// fastest 16- and 32-bit types `long` on LP64; Apple's headers make them
/// `long long`, `long`, `short` and `int`; Windows `long long`, `long long`
/// and `int`; glibc on ILP32 `long long`, `long long` and `int`. The constant
/// suffixes, the limits and the `<inttypes.h>` length modifiers follow.
fn install_stdint_model(
    macros: &mut HashMap<String, String>,
    target: Target,
    i386_ilp32: bool,
    ilp32: bool,
) {
    let lp64 = !ilp32 && !target.is_windows();
    let apple = target == Target::MacOSAarch64;
    let int64 = if lp64 && !apple { "long" } else { "long long" };
    let intmax = if lp64 { "long" } else { "long long" };
    let intptr = match (i386_ilp32, target.is_windows()) {
        (true, _) => "int",
        (false, true) => "long long",
        (false, false) => "long",
    };
    let (fast16, fast32) = match (lp64, apple) {
        (true, false) => ("long", "long"),
        (true, true) => ("short", "int"),
        (false, _) => ("int", "int"),
    };
    let suffix = |ty: &str| match ty {
        "long" => "L",
        "long long" => "LL",
        _ => "",
    };
    let length = |ty: &str| match ty {
        "short" => "h",
        "long" => "l",
        "long long" => "ll",
        _ => "",
    };
    let limits = |ty: &str| match ty {
        "short" => ("32767".to_string(), "65535".to_string()),
        "int" => ("2147483647".to_string(), "4294967295U".to_string()),
        "long" if !lp64 => ("2147483647L".to_string(), "4294967295UL".to_string()),
        _ => {
            let s = suffix(ty);
            (
                format!("9223372036854775807{s}"),
                format!("18446744073709551615U{s}"),
            )
        }
    };
    // `__INTPTR_TYPE__` is the data model's, installed with `__SIZE_TYPE__`.
    for (name, ty) in [
        ("INT64", int64),
        ("INTMAX", intmax),
        ("INTPTR", intptr),
        ("INT_FAST16", fast16),
        ("INT_FAST32", fast32),
    ] {
        let (s, l) = (suffix(ty), length(ty));
        if name != "INTPTR" {
            macros.insert(format!("__{name}_TYPE__"), ty.to_string());
            macros.insert(format!("__U{name}_TYPE__"), format!("unsigned {ty}"));
        }
        if matches!(name, "INT64" | "INTMAX") {
            macros.insert(format!("__{name}_C_SUFFIX__"), s.to_string());
            macros.insert(format!("__U{name}_C_SUFFIX__"), format!("U{s}"));
        }
        if matches!(name, "INTPTR" | "INT_FAST16" | "INT_FAST32") {
            let (max, umax) = limits(ty);
            macros.insert(format!("__{name}_MAX__"), max);
            macros.insert(format!("__U{name}_MAX__"), umax);
        }
        for conv in ["d", "i"] {
            macros.insert(format!("__{name}_FMT{conv}__"), format!("\"{l}{conv}\""));
        }
        for conv in ["o", "u", "x", "X"] {
            macros.insert(format!("__U{name}_FMT{conv}__"), format!("\"{l}{conv}\""));
        }
    }
    let (max, umax) = limits(intptr);
    macros.insert("__PTRDIFF_MAX__".to_string(), max);
    macros.insert("__SIZE_MAX__".to_string(), umax);
    // `wint_t`, as each platform's C library makes it: glibc's `unsigned
    // int`, Apple's `int`, the Windows C runtime's `unsigned short`.
    let (wint, wint_size, wint_min, wint_max) = match target {
        Target::WindowsX64 | Target::WindowsAarch64 => ("unsigned short", "2", "0", "0xffff"),
        Target::LinuxX64 | Target::LinuxAarch64 => ("unsigned int", "4", "0U", "0xffffffffU"),
        Target::MacOSAarch64
        | Target::Wasm32
        | Target::Wasm32Wasi
        | Target::Wasm64
        | Target::Wasm64Wasi => ("int", "4", "(-__WINT_MAX__ - 1)", "2147483647"),
    };
    macros.insert("__WINT_TYPE__".to_string(), wint.to_string());
    macros.insert("__SIZEOF_WINT_T__".to_string(), wint_size.to_string());
    macros.insert("__WINT_MIN__".to_string(), wint_min.to_string());
    macros.insert("__WINT_MAX__".to_string(), wint_max.to_string());
    // `__<T>_WIDTH__`, each the width of the type predefined for `T`.
    let bits = |ty: &str| match ty {
        "short" => 16,
        "int" => 32,
        "long" if !lp64 => 32,
        _ => 64,
    };
    for (name, width) in [
        ("SCHAR", 8),
        ("SHRT", 16),
        ("INT", 32),
        ("LONG", bits("long")),
        ("LONG_LONG", 64),
        ("INTMAX", bits(intmax)),
        ("INTPTR", bits(intptr)),
        ("PTRDIFF", bits(intptr)),
        ("SIZE", bits(intptr)),
        ("INT_LEAST8", 8),
        ("INT_LEAST16", 16),
        ("INT_LEAST32", 32),
        ("INT_LEAST64", 64),
        ("INT_FAST8", 8),
        ("INT_FAST16", bits(fast16)),
        ("INT_FAST32", bits(fast32)),
        ("INT_FAST64", 64),
        ("SIG_ATOMIC", 32),
        ("WINT", if target.is_windows() { 16 } else { 32 }),
    ] {
        macros.insert(format!("__{name}_WIDTH__"), width.to_string());
    }
}

/// The targets one predefine row covers.
#[derive(Clone, Copy)]
enum PredefOn {
    Every,
    Aarch64,
    X86_64,
    Wasm,
    Wasm32,
    Wasm64,
    Wasi,
    MacOS,
    Linux,
    Windows,
    /// Targets whose objects are ELF, whichever the OS.
    Elf,
    /// Targets whose code is position-independent whatever the flags:
    /// the Mach-O and PE ones.
    AlwaysPic,
    /// Targets whose plain `char` is unsigned. C99 6.2.5p15 leaves the
    /// choice to the implementation; `__CHAR_UNSIGNED__` reports it.
    UnsignedChar,
}

impl PredefOn {
    fn covers(self, target: Target) -> bool {
        match self {
            PredefOn::Every => true,
            PredefOn::Aarch64 => matches!(
                target,
                Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64
            ),
            PredefOn::X86_64 => target.is_x86_64(),
            PredefOn::Wasm => target.is_wasm(),
            PredefOn::Wasm32 => matches!(target, Target::Wasm32 | Target::Wasm32Wasi),
            PredefOn::Wasm64 => matches!(target, Target::Wasm64 | Target::Wasm64Wasi),
            PredefOn::Wasi => target.is_wasi(),
            PredefOn::MacOS => matches!(target, Target::MacOSAarch64),
            PredefOn::Linux => matches!(target, Target::LinuxAarch64 | Target::LinuxX64),
            PredefOn::Windows => matches!(target, Target::WindowsX64 | Target::WindowsAarch64),
            PredefOn::Elf => target.binary_format() == BinaryFormat::Elf,
            PredefOn::AlwaysPic => matches!(
                target.binary_format(),
                BinaryFormat::MachO | BinaryFormat::Pe
            ),
            PredefOn::UnsignedChar => !target.plain_char_signed(),
        }
    }
}

/// Object-like predefines with a fixed replacement list, grouped by the
/// targets they cover. The names begin with a double underscore, which
/// C99 7.1.3 reserves to the implementation, so they cannot collide
/// with user identifiers. Predefines whose spelling or value
/// follows the unit's model are installed by
/// [`install_float_characteristics`] and [`install_data_model`] instead,
/// which own those names; the GCC identity set is opt-in through
/// [`Preprocessor::enable_gnu`].
static PREDEFINES: &[(PredefOn, &[(&str, &str)])] = &[
    (
        PredefOn::Every,
        &[
            // C17 6.10.8. `__STDC_HOSTED__` is 0 under `-ffreestanding`
            // (`set_hosted`); `__STDC_VERSION__` is C17's unless `-std=`
            // selects another edition (`set_std`). `__DATE__` / `__TIME__`
            // come from [`install_translation_time`].
            ("__STDC__", "1"),
            ("__STDC_HOSTED__", "1"),
            ("__STDC_VERSION__", "201710L"),
            // C23 6.10.8.1: the `__has_embed` results, for `#embed`, which
            // every edition takes.
            ("__STDC_EMBED_NOT_FOUND__", "0"),
            ("__STDC_EMBED_FOUND__", "1"),
            ("__STDC_EMBED_EMPTY__", "2"),
            // C17 6.10.8.3: the optional features badc does not provide.
            // `<stdatomic.h>` and variable-length arrays are provided.
            ("__STDC_NO_COMPLEX__", "1"),
            ("__STDC_NO_THREADS__", "1"),
            // C11 6.10.8.2: `char16_t` / `char32_t` hold the UTF-16 /
            // UTF-32 code units of the character, which is what `u"..."`
            // and `U"..."` encode here.
            ("__STDC_UTF_16__", "1"),
            ("__STDC_UTF_32__", "1"),
            // Memory-order arguments to the `__atomic_*` builtins, in
            // the numbering `<stdatomic.h>`'s `memory_order` enumeration
            // matches; the builtins read them (`ir::MemOrder::from_c11`).
            ("__ATOMIC_RELAXED", "0"),
            ("__ATOMIC_CONSUME", "1"),
            ("__ATOMIC_ACQUIRE", "2"),
            ("__ATOMIC_RELEASE", "3"),
            ("__ATOMIC_ACQ_REL", "4"),
            ("__ATOMIC_SEQ_CST", "5"),
            // Byte order; every supported target is little-endian.
            // `__LITTLE_ENDIAN__` is defined too: byte-order-detecting
            // code commonly gates on it directly rather than comparing
            // `__BYTE_ORDER__`. `__BIG_ENDIAN__` stays undefined.
            ("__ORDER_LITTLE_ENDIAN__", "1234"),
            ("__ORDER_BIG_ENDIAN__", "4321"),
            ("__ORDER_PDP_ENDIAN__", "3412"),
            ("__BYTE_ORDER__", "__ORDER_LITTLE_ENDIAN__"),
            ("__LITTLE_ENDIAN__", "1"),
            // Type sizes no data model moves; the rest come from
            // `install_data_model`. C99 5.2.4.2.1 fixes CHAR_BIT at 8
            // on every supported target.
            ("__CHAR_BIT__", "8"),
            ("__SIZEOF_SHORT__", "2"),
            ("__SIZEOF_INT__", "4"),
            ("__SIZEOF_LONG_LONG__", "8"),
            ("__SIZEOF_FLOAT__", "4"),
            ("__SIZEOF_DOUBLE__", "8"),
            // C11 6.4.4.4p2-p4 / 7.28: `char16_t` is `uint_least16_t`
            // and `char32_t` is `uint_least32_t`, the types `u'c'` and
            // `U'c'` take. Neither tracks `wchar_t`.
            ("__CHAR16_TYPE__", "unsigned short"),
            ("__CHAR32_TYPE__", "unsigned int"),
            // The largest fundamental alignment: what a bare
            // `__attribute__((aligned))` resolves to and where `__int128`
            // and 16-aligned automatics are placed.
            ("__BIGGEST_ALIGNMENT__", "16"),
        ],
    ),
    (
        PredefOn::Aarch64,
        // `__arm64__` is the Apple spelling. `__AARCH64EL__`
        // reports the little-endian variant, which arch-dispatch code
        // keys its aarch64 branch on.
        &[
            ("__aarch64__", "1"),
            ("__arm64__", "1"),
            ("__AARCH64EL__", "1"),
        ],
    ),
    (
        PredefOn::X86_64,
        // x86 named address spaces (`int __seg_gs *p`): defined where the
        // qualifiers are available, and an access through one rides a
        // segment-override prefix.
        &[("__SEG_FS", "1"), ("__SEG_GS", "1")],
    ),
    (
        PredefOn::Wasm,
        &[
            ("__wasm__", "1"),
            ("__wasm", "1"),
            ("__wasm_sign_ext__", "1"),
            ("__wasm_bulk_memory__", "1"),
            ("__wasm_nontrapping_fptoint__", "1"),
        ],
    ),
    (PredefOn::Wasm32, &[("__wasm32__", "1"), ("__wasm32", "1")]),
    (
        PredefOn::Wasm64,
        &[
            ("__wasm64__", "1"),
            ("__wasm64", "1"),
            ("__wasm_memory64__", "1"),
        ],
    ),
    (PredefOn::Wasi, &[("__wasi__", "1")]),
    (PredefOn::UnsignedChar, &[("__CHAR_UNSIGNED__", "1")]),
    // Defined for the ELF object format; sources key ELF-only directives
    // and attributes on it (`.type`, `.size`, `.symver`, `.hidden`,
    // `@progbits` section types, visibility).
    (PredefOn::Elf, &[("__ELF__", "1")]),
    // Off ELF, code is position-independent with or without `-fPIC`; on ELF
    // the driver derives them from the PIC flags.
    (PredefOn::AlwaysPic, &[("__pic__", "2"), ("__PIC__", "2")]),
    (
        PredefOn::MacOS,
        &[
            ("__APPLE__", "1"),
            apple_cc(false),
            ("__MACH__", "1"),
            // The default deployment target, 11.0, which
            // `Preprocessor::set_macos_min` moves.
            ("__ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__", "110000"),
            ("__ENVIRONMENT_OS_VERSION_MIN_REQUIRED__", "110000"),
        ],
    ),
    (
        PredefOn::Linux,
        &[
            ("__linux__", "1"),
            ("__unix__", "1"),
            // badc links the GNU C library on Linux, so source gating a
            // glibc-only feature (pthread_getattr_np, __GLIBC_PREREQ)
            // keys on these instead of a degraded fallback. A 2.17
            // baseline.
            ("__GLIBC__", "2"),
            ("__GLIBC_MINOR__", "17"),
        ],
    ),
    (
        PredefOn::Windows,
        // `_WIN64` holds because both Windows targets are 64-bit.
        // `__int8/16/32/64` are mingw-gcc builtins used by essentially
        // all Windows API code, so they belong to the target surface;
        // the rest of the MSVC mimicry (`_MSC_VER`, `__MINGW32__`, the
        // `__declspec(x)` decorators, the SAL annotations) stays in the
        // opt-in `msvc_compat.h`.
        &[
            ("_WIN32", "1"),
            ("_WIN64", "1"),
            ("__BADC_WINDOWS__", "1"),
            ("__int8", "char"),
            ("__int16", "short"),
            ("__int32", "int"),
            ("__int64", "long long"),
        ],
    ),
];

/// One predefine whose replacement list depends on the target or on the
/// build driver's arguments.
type DerivedPredef = (&'static str, fn(&PredefEnv<'_>) -> String);

/// `__APPLE_CC__`, which Darwin compilers define and TargetConditionals.h
/// requires beside `__GNUC__`: gcc's 1, or clang's 6000 where `clang`.
pub(super) const fn apple_cc(clang: bool) -> (&'static str, &'static str) {
    ("__APPLE_CC__", if clang { "6000" } else { "1" })
}

/// Comparing the string-literal rows below with `#if X == "..."` is a c5
/// extension over C99 6.10.1p4, which restricts a `#if` controlling
/// expression to an integer constant expression; see
/// doc/std-conformance.md.
static DERIVED_PREDEFINES: &[DerivedPredef] = &[
    ("__BADC_VERSION__", |e| format!("\"{}\"", e.crate_version)),
    ("__BADC_TARGET__", |e| format!("\"{}\"", e.target_spec)),
    // The prefix a C identifier takes as an assembler symbol: Mach-O's
    // leading underscore, none on ELF and on the 64-bit PE targets.
    ("__USER_LABEL_PREFIX__", |e| {
        match e.target.binary_format() {
            crate::c5::codegen::BinaryFormat::MachO => String::from("_"),
            _ => String::new(),
        }
    }),
    // `long double` takes the target ABI's storage size.
    // `__SIZEOF_FLOAT80__` and `__SIZEOF_FLOAT128__` stay undefined with
    // the types absent.
    ("__SIZEOF_LONG_DOUBLE__", |e| {
        e.target.long_double().size().to_string()
    }),
];

/// What a [`DERIVED_PREDEFINES`] body reads.
struct PredefEnv<'a> {
    target: Target,
    target_spec: &'a str,
    crate_version: &'a str,
}

/// C99 6.10.8p1: `__DATE__` (`"Mmm dd yyyy"`, the day space-padded)
/// and `__TIME__` (`"hh:mm:ss"`) for the translation time `secs`,
/// seconds since the Unix epoch, rendered in UTC so the pair depends on
/// the instant alone and not on the translating host's time zone.
fn install_translation_time(macros: &mut HashMap<String, String>, secs: i64) {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    macros.insert(
        "__DATE__".to_string(),
        format!("\"{} {:>2} {}\"", months[(m - 1) as usize], d, y),
    );
    macros.insert(
        "__TIME__".to_string(),
        format!(
            "\"{:02}:{:02}:{:02}\"",
            tod / 3600,
            (tod % 3600) / 60,
            tod % 60
        ),
    );
}

/// Gregorian `(year, month, day)` of a day count from 1970-01-01
/// (Howard Hinnant's `civil_from_days`, era-based, valid for any day).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The translation time a preprocessor starts with when its driver
/// names none: the clock, or the epoch where the build has no clock
/// (C99 6.10.8p1 lets an implementation supply a valid date when the
/// date of translation is not available).
fn default_translation_time() -> i64 {
    #[cfg(feature = "std")]
    if crate::c5::host::STD_HAS_CLOCK {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    } else {
        0
    }
    #[cfg(not(feature = "std"))]
    {
        0
    }
}

/// Function-like predefines. The `__counted_by` family spells the
/// `counted_by` bounds attribute, which badc does not implement; empty is
/// the fallback the kernel UAPI headers take when the compiler lacks it,
/// and `__has_attribute(counted_by)` reports 0 to match.
static PREDEFINED_FN_MACROS: &[(&str, &[&str], &str)] = &[
    ("__counted_by", &["m"], ""),
    ("__counted_by_le", &["m"], ""),
    ("__counted_by_be", &["m"], ""),
];

/// Whether `old` is still the fallback [`PREDEFINED_FN_MACROS`] gives `name`.
fn is_fallback_predefine(name: &str, old: &FnMacro) -> bool {
    PREDEFINED_FN_MACROS.iter().any(|&(n, params, body)| {
        n == name
            && old.body == body
            && old
                .params
                .iter()
                .map(String::as_str)
                .eq(params.iter().copied())
    })
}

impl Preprocessor {
    /// Build a preprocessor with the standard predefines installed:
    /// the [`PREDEFINES`] table for this target, the derived rows, the
    /// target's floating-point characteristics and data model, and the
    /// function-like set.
    pub fn new(target_spec: &str, target: Target, crate_version: &str) -> Self {
        let env = PredefEnv {
            target,
            target_spec,
            crate_version,
        };
        let mut macros: HashMap<String, String> = HashMap::default();
        for (on, rows) in PREDEFINES {
            if on.covers(target) {
                for (name, body) in *rows {
                    macros.insert((*name).to_string(), (*body).to_string());
                }
            }
        }
        for (name, body) in DERIVED_PREDEFINES {
            macros.insert((*name).to_string(), body(&env));
        }
        install_translation_time(&mut macros, default_translation_time());
        install_float_characteristics(&mut macros, target);
        install_data_model(
            &mut macros,
            target,
            ElfClass::Elf64,
            CodeModel::Small,
            false,
        );
        let fn_macros: HashMap<String, FnMacro> = PREDEFINED_FN_MACROS
            .iter()
            .map(|(name, params, body)| {
                (
                    (*name).to_string(),
                    FnMacro {
                        params: params.iter().map(|p| (*p).to_string()).collect(),
                        body: (*body).to_string(),
                        is_variadic: false,
                        va_name: None,
                    },
                )
            })
            .collect();
        let intrinsics: alloc::collections::BTreeMap<String, i64> = builtins::preseeded(target)
            .map(|(name, id)| (name.to_string(), id))
            .collect();
        Self {
            gnuc_version: None,
            gnu: false,
            macros,
            target,
            wchar: target.wchar_type(false),
            char_signed: target.plain_char_signed(),
            fn_macros,
            pushed_macros: HashMap::default(),
            dylibs: Vec::new(),
            dylib_index: HashMap::default(),
            exports: Vec::new(),
            weak_pragmas: Vec::new(),
            export_names: BTreeSet::new(),
            pragma_once_files: BTreeSet::new(),
            entered_files: BTreeSet::new(),
            include_guards: HashMap::default(),
            include_stack: Vec::new(),
            open_files: Vec::new(),
            msvc_include_search: false,
            search_paths: SearchPaths::default(),
            own_header_roots: SearchPaths::default(),
            files: alloc::collections::BTreeMap::new(),
            quote_search_paths: SearchPaths::default(),
            embed_search_paths: SearchPaths::default(),
            isystem_paths: SearchPaths::default(),
            system_fallback_paths: SearchPaths::default(),
            nostdinc: false,
            nostdlibinc: false,
            compiler_include_dir: None,
            no_builtin: false,
            no_builtin_names: BTreeSet::new(),
            expansion_limit: expand::MAX_EXPANSION_TOKENS,
            force_includes: Vec::new(),
            source_label: "<source>".to_string(),
            own_source: false,
            sink: Sink::default(),
            include_records: Vec::new(),
            column_places: Vec::new(),
            literal_macros: Vec::new(),
            system_headers: BTreeSet::new(),
            track_includes: false,
            keep_pragmas: false,
            preprocessed: false,
            asm_source: false,
            std: crate::c5::CStd::default(),
            trigraphs: false,
            entrypoint: None,
            subsystem: None,
            default_libs: Vec::new(),
            linker_directives: Vec::new(),
            counter: Cell::new(0),
            pending_error: RefCell::new(None),
            pending_warnings: RefCell::new(Vec::new()),
            body_toks: RefCell::new(crate::hash::HashMap::default()),
            hs_names: RefCell::new(crate::hash::HashMap::default()),
            exp_scratch: RefCell::new(expand::ExpScratch::default()),
            warn_disabled: BTreeSet::new(),
            diag_pragmas: 0,
            intrinsics,
            functions: alloc::collections::BTreeSet::new(),
            unresolved_intrinsics: Vec::new(),
            reuse: None,
            macro_log: None,
            #[cfg(feature = "zig")]
            aro: None,
        }
    }

    /// Set the translation time `__DATE__` / `__TIME__` describe, as
    /// seconds since the Unix epoch. The driver passes
    /// `SOURCE_DATE_EPOCH` here, or the instant one invocation
    /// started, so every unit of a build reports the same time.
    pub fn set_translation_time(&mut self, secs: i64) {
        install_translation_time(&mut self.macros, secs);
    }

    /// Re-select the predefines that follow the unit's model: `-m16` /
    /// `-m32` select the i386 set through `class`, `-mcmodel` names the
    /// x86-64 model, and `-fshort-wchar` narrows `wchar_t`; see
    /// [`install_data_model`].
    pub fn set_unit_model(&mut self, class: ElfClass, model: CodeModel, short_wchar: bool) {
        self.wchar = self.target.wchar_type(short_wchar);
        install_data_model(&mut self.macros, self.target, class, model, short_wchar);
    }

    /// The macOS deployment target `version`, `xxxx.yy.zz` in nibbles, 11.0
    /// for none: the `__ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__` and
    /// `__ENVIRONMENT_OS_VERSION_MIN_REQUIRED__` the SDK's availability
    /// macros read, in the SDK's version-constant form: `MMmmpp` from
    /// 10.10 on, `MMmp` before, the patch capped at 9.
    pub fn set_macos_min(&mut self, version: Option<u32>) {
        let v = version.unwrap_or(11 << 16);
        let (major, minor, patch) = (v >> 16, (v >> 8) & 0xff, v & 0xff);
        let spelled = if major > 10 || (major == 10 && minor >= 10) {
            major * 10000 + minor * 100 + patch
        } else {
            major * 100 + minor * 10 + patch.min(9)
        };
        for name in [
            "__ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__",
            "__ENVIRONMENT_OS_VERSION_MIN_REQUIRED__",
        ] {
            self.macros.insert(name.to_string(), spelled.to_string());
        }
    }

    /// `-mno-sse` / `-mgeneral-regs-only`: the SSE feature macros go;
    /// `__MMX__` stays.
    pub fn drop_simd_macros(&mut self) {
        for name in ["__SSE__", "__SSE2__", "__SSE_MATH__", "__SSE2_MATH__"] {
            self.macros.remove(name);
        }
    }

    /// The Arm C Language Extensions macros of the AArch64 extensions the
    /// unit targets and of the target, `short_wchar` for `-fshort-wchar`.
    pub fn set_aarch64_features(
        &mut self,
        features: crate::c5::Aarch64Features,
        short_wchar: bool,
    ) {
        let pe = self.target.is_windows();
        for (name, value) in features.macros(short_wchar || pe, pe) {
            self.macros.insert(name.into(), value.into());
        }
    }

    /// The x86 extensions' feature macros, and `__BIGGEST_ALIGNMENT__`
    /// 32 under AVX, for `-m<ext>` and `-march=`.
    pub fn set_x86_features(&mut self, features: crate::c5::X86Features) {
        if !features.mmx() {
            self.macros.remove("__MMX__");
        }
        for name in features.macros() {
            self.macros.insert(name.into(), "1".into());
        }
        if features.biggest_alignment() > 16 {
            let align = features.biggest_alignment().to_string();
            self.macros.insert("__BIGGEST_ALIGNMENT__".into(), align);
        }
    }

    /// Define or clear `__wasm_simd128__` for `-msimd128` / `-mno-simd128`.
    pub fn set_wasm_simd128(&mut self, on: bool) {
        if on {
            self.macros.insert("__wasm_simd128__".into(), "1".into());
        } else {
            self.macros.remove("__wasm_simd128__");
        }
    }

    /// Define or clear `__wasm_tail_call__` for `-mtail-call` / `-mno-tail-call`.
    pub fn set_wasm_tail_call(&mut self, on: bool) {
        if on {
            self.macros.insert("__wasm_tail_call__".into(), "1".into());
        } else {
            self.macros.remove("__wasm_tail_call__");
        }
    }

    /// Define or clear `__wasm_exception_handling__` and `__WASM_EXCEPTIONS__`
    /// for `-fwasm-exceptions` / `-fno-wasm-exceptions`.
    pub fn set_wasm_exceptions(&mut self, on: bool) {
        if on {
            self.macros
                .insert("__wasm_exception_handling__".into(), "1".into());
            self.macros.insert("__WASM_EXCEPTIONS__".into(), "1".into());
        } else {
            self.macros.remove("__wasm_exception_handling__");
            self.macros.remove("__WASM_EXCEPTIONS__");
        }
    }

    /// Define or clear `__wasm_atomics__` for `-matomics` / `-mno-atomics`.
    pub fn set_wasm_atomics(&mut self, on: bool) {
        if on {
            self.macros.insert("__wasm_atomics__".into(), "1".into());
        } else {
            self.macros.remove("__wasm_atomics__");
        }
    }

    /// Select plain `char`'s signedness for this unit (`-fsigned-char` /
    /// `-funsigned-char`), moving `__CHAR_UNSIGNED__` with it so a
    /// header cannot read one answer while the front end uses another.
    pub fn set_plain_char_signed(&mut self, signed: bool) {
        self.char_signed = signed;
        if signed {
            self.macros.remove("__CHAR_UNSIGNED__");
        } else {
            self.macros
                .insert("__CHAR_UNSIGNED__".to_string(), "1".to_string());
        }
    }

    /// The identity cl 19.28 (the first with `/std:c17`) gives a C17 unit:
    /// `_MSC_VER` and its companions and the `_M_*` architecture macro, with
    /// `__STDC__` undefined, as cl leaves it without `/Zc:__STDC__`, and
    /// cl's search for a quoted include.
    pub fn enable_msvc(&mut self, target: Target) {
        self.msvc_include_search = true;
        self.macros.remove("__STDC__");
        let mut set = |name: &str, value: &str| {
            self.macros.insert(name.to_string(), value.to_string());
        };
        set("_MSC_VER", "1928");
        set("_MSC_FULL_VER", "192829333");
        set("_MSC_BUILD", "0");
        set("_MSC_EXTENSIONS", "1");
        set("_INTEGRAL_MAX_BITS", "64");
        // cl's C17 mode leaves out the optional atomics and variable length
        // arrays too (C17 6.10.8.3), as measured on cl 19.44 and 19.52.
        set("__STDC_NO_ATOMICS__", "1");
        set("__STDC_NO_VLA__", "1");
        // cl takes `_alloca` for its intrinsic whatever the unit declares:
        // an undeclared call compiles to the stack allocation (cl 19.52).
        let alloca = crate::c5::op::Intrinsic::Alloca as i64;
        self.intrinsics.insert("_alloca".to_string(), alloca);
        if target.is_x86_64() {
            set("_M_X64", "100");
            set("_M_AMD64", "100");
        } else {
            set("_M_ARM64", "1");
        }
    }

    /// Define the GCC identity macros (`--gnu`), which badc claims only
    /// on request: it implements most of the GNU C surface but not all
    /// of it. Exactly one of `__GNUC_STDC_INLINE__` /
    /// `__GNUC_GNU_INLINE__` reports the inline linkage model headers
    /// key their inline declarations on. `__STRICT_ANSI__` accompanies
    /// `__GNUC__` as under `-std=c11`, so portable code takes the
    /// standard path for the GNU-only features badc lacks.
    /// `-fgnuc-version=`: the version [`Self::enable_gnu`] claims.
    pub fn set_gnuc_version(&mut self, version: [u32; 3]) {
        self.gnuc_version = Some(version);
    }

    pub fn enable_gnu(&mut self, gnu89_inline: bool, strict_ansi: bool) {
        // `crate::GNU_COMPAT_VERSION` claims 4.3.0, every feature of
        // which is backed. What 4.4 adds and real code selects on the
        // version -- per-function `__attribute__((target(...)))` and the
        // x86 intrinsic headers over the SSE2 / SSSE3 / SSE4.1 / AES-NI
        // / PCLMUL / RDRAND subset -- is backed as well.
        // TODO: raise the claim. That needs a forced-claim measurement
        // over a corpus at each rung above 4.4, not only at the
        // intrinsic surface.
        self.gnu = true;
        let claim = match self.gnuc_version {
            Some([major, minor, patch]) => alloc::format!("{major}.{minor}.{patch}"),
            None => crate::GNU_COMPAT_VERSION.to_string(),
        };
        let mut compat = claim.split('.');
        for name in ["__GNUC__", "__GNUC_MINOR__", "__GNUC_PATCHLEVEL__"] {
            let component = compat.next().expect("the claim is x.y.z");
            self.macros.insert(name.to_string(), component.to_string());
        }
        let inline_model_macro = if gnu89_inline {
            "__GNUC_GNU_INLINE__"
        } else {
            "__GNUC_STDC_INLINE__"
        };
        self.macros
            .insert(inline_model_macro.to_string(), "1".to_string());
        // Dialect version first, then the real producer, so a program
        // that reports `__VERSION__` as its compiler names badc.
        self.macros.insert(
            "__VERSION__".to_string(),
            alloc::format!(
                "\"{} Compatible badc {}\"",
                claim,
                env!("CARGO_PKG_VERSION")
            ),
        );
        // The `__sync_*` builtins lower for these widths, so the
        // capability macros a lock-free path tests are honest; 16 through
        // the paired compare-exchange.
        for w in [1u32, 2, 4, 8, 16] {
            self.macros.insert(
                alloc::format!("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_{w}"),
                "1".to_string(),
            );
        }
        // C11 7.17.5 lock-free property, in the spelling `<stdatomic.h>`
        // and lock-free paths test. Every type named here is at most 8
        // bytes wide on every supported target and the `__atomic_*`
        // builtins lower to a lock-free instruction at those widths, so
        // all are 2 (always lock-free).
        for name in [
            "BOOL", "CHAR", "CHAR16_T", "CHAR32_T", "WCHAR_T", "SHORT", "INT", "LONG", "LLONG",
            "POINTER",
        ] {
            self.macros.insert(
                alloc::format!("__GCC_ATOMIC_{name}_LOCK_FREE"),
                "2".to_string(),
            );
        }
        // `__atomic_test_and_set` sets the byte to 1.
        self.macros.insert(
            "__GCC_ATOMIC_TEST_AND_SET_TRUEVAL".to_string(),
            "1".to_string(),
        );
        // Report strict ISO conformance alongside `__GNUC__`, as
        // `-std=c11` does, so a header takes its standard-C path rather
        // than a GNU-dialect path for any extension badc does not
        // provide. Both the plain and `__`-prefixed spellings
        // of the extensions badc does implement stay available.
        // `-std=gnu*` clears it: a header then reaches the GNU-dialect
        // declarations the dialect promises.
        if strict_ansi {
            self.macros
                .insert("__STRICT_ANSI__".to_string(), "1".to_string());
        }
        // `=@cc<cond>` inline-asm flag outputs. Implemented for x86 only,
        // so the macro follows the target rather than the dialect alone.
        // `-m32` defines it too, so the test is the target and not the
        // `__x86_64__` predefine.
        if self.target.is_x86_64() {
            self.macros
                .insert("__GCC_ASM_FLAG_OUTPUTS__".to_string(), "1".to_string());
        }
    }

    /// Enable / disable include tracking. When on, every `#include`
    /// resolution -- successful, cached or missing -- appends to
    /// `include_records`, which feeds both the CLI's `-H` trace and
    /// the `-M` family's dependency output.
    pub fn set_track_includes(&mut self, enabled: bool) {
        self.track_includes = enabled;
    }

    /// Write the pragmas the pass consumes into its output. See
    /// [`Self::keep_pragmas`].
    pub fn set_keep_pragmas(&mut self, on: bool) {
        self.keep_pragmas = on;
    }

    /// Read the source as preprocessed already, as a `.i` unit is read:
    /// its text is not macro-expanded, nothing is included, the
    /// `-include` list included, and of the directives only line
    /// markers, `#line` and `#pragma` act. `#define` / `#undef`, which
    /// gcc's `-dD` output carries, are accepted without effect; any other
    /// directive is an error.
    pub fn set_preprocessed(&mut self, on: bool) {
        self.preprocessed = on;
    }

    /// Mark the input as assembler-with-cpp (a `.S` unit).
    pub fn set_asm_source(&mut self, on: bool) {
        self.asm_source = on;
    }

    /// Compile to the edition `std` of the C standard: `__STDC_VERSION__`
    /// takes its value, undefined for C90 (C99 6.10.8), and C23 reads the
    /// keywords `true` and `false` in `#if` as 1 and 0 (C23 6.10.2).
    pub fn set_std(&mut self, std: crate::c5::CStd) {
        self.std = std;
        match std.0 {
            Some(v) => self.define("__STDC_VERSION__", &format!("{v}L")),
            None => self.undef("__STDC_VERSION__"),
        }
    }

    /// Replace trigraphs in every file of the unit (C17 5.2.1.1).
    pub fn set_trigraphs(&mut self, on: bool) {
        self.trigraphs = on;
    }

    pub(super) fn c23_keywords(&self) -> bool {
        self.std.c23_keywords()
    }

    /// Whether `$` forms identifiers in this unit: in C, not in
    /// assembler-with-cpp.
    pub(super) fn dollar(&self) -> Dollar {
        if self.asm_source {
            Dollar::Punct
        } else {
            Dollar::Ident
        }
    }

    /// What follows the `#`, or its digraph `%:`, that opens a directive
    /// line (C99 6.10p2); `None` for a text line.
    fn directive_text<'l>(&self, line: &'l str) -> Option<&'l str> {
        let line = line.trim_start();
        line.strip_prefix('#')
            .or_else(|| line.strip_prefix("%:").filter(|_| !self.asm_source))
    }

    /// Override the filename label used for the top-level translation
    /// unit's leading line marker. Default is `"<source>"`; the CLI
    /// passes the argv path so error messages name the file the user
    /// actually opened. No-op when the path is empty (stdin / fixture
    /// paths leave the placeholder in place).
    pub fn set_source_label(&mut self, label: &str) {
        if !label.is_empty() {
            self.source_label = label.to_string();
        }
    }

    /// Resolve the unit's own `#include`s as a bundled header's.
    pub fn set_own_source(&mut self, on: bool) {
        self.own_source = on;
    }

    /// Append a filesystem search path probed before the bundled
    /// headers on `#include`. Paths are tried in insertion order;
    /// the first matching `<path>/<name>` wins. Plumb in from
    /// `-I path` on the CLI; built-in defaults like `./include`
    /// can be added the same way at startup so users don't have
    /// to repeat them on every invocation.
    pub fn add_search_path(&mut self, path: &str) {
        self.search_paths.add(path);
    }

    /// Append an on-disk copy of the compiler's own header set (the
    /// source tree's `libc/include` or `libc/compiler/include`,
    /// `$BADC_HOME/include`). A bundled
    /// name found there replaces the in-binary body, keeping one
    /// identity per header name so `#pragma once` and the include
    /// guards see a single file however the include was reached.
    pub fn add_own_header_root(&mut self, path: &str) {
        self.own_header_roots.add(path);
    }

    /// Append a `#include "..."`-only search path (the `-iquote` scope).
    /// Probed after the including file's directory and before the `-I`
    /// paths; angle includes never read it.
    pub fn add_quote_path(&mut self, path: &str) {
        self.quote_search_paths.add(path);
    }

    /// Append an `--embed-dir` directory (see `embed_search_paths`).
    pub fn add_embed_path(&mut self, path: &str) {
        self.embed_search_paths.add(path);
    }

    /// Append an `-isystem` directory (see `isystem_paths`).
    pub fn add_isystem_path(&mut self, path: &str) {
        self.isystem_paths.add(path);
    }

    /// Append a system header directory probed only after the bundled
    /// headers (see [`Preprocessor::system_fallback_paths`]). The
    /// driver adds the declared sysroot's standard include directories
    /// here, the way a compiler driver's system include path resolves
    /// third-party headers without shadowing the standard headers.
    pub fn add_system_fallback_path(&mut self, path: &str) {
        self.system_fallback_paths.add(path);
    }

    /// `-nostdinc`: take the standard library headers off the `#include`
    /// search. See [`Preprocessor::nostdinc`].
    /// Files `#include` and `#embed` read ahead of the filesystem, keyed by
    /// path: an include resolves through the same search, so a file a
    /// directory step names is found whether it is on disk or here.
    pub fn set_files(&mut self, files: &alloc::collections::BTreeMap<String, Vec<u8>>) {
        self.files = (files.iter())
            .filter_map(|(path, body)| Some((include::normal_path(path)?, body.clone())))
            .collect();
    }

    pub fn set_nostdinc(&mut self, on: bool) {
        self.nostdinc = on;
    }

    /// `-nostdlibinc`: the same, keeping the compiler's own headers. See
    /// [`Preprocessor::nostdlibinc`].
    pub fn set_nostdlibinc(&mut self, on: bool) {
        self.nostdlibinc = on;
    }

    /// Name the directory `-print-file-name=include` prints. See
    /// [`Preprocessor::compiler_include_dir`].
    pub fn set_compiler_include_dir(&mut self, dir: &str) {
        self.compiler_include_dir = Some(dir.to_string());
    }

    /// `-fno-builtin` / `-ffreestanding`, the preprocessor's half. See
    /// [`Preprocessor::no_builtin`].
    pub fn set_no_builtin(&mut self, on: bool) {
        self.no_builtin = on;
    }

    /// `-fno-builtin-<name>`, the preprocessor's half: `name` alone is
    /// opaque, as `-fno-builtin` makes every library name.
    pub fn set_no_builtin_name(&mut self, name: &str) {
        self.no_builtin_names.insert(name.to_string());
    }

    /// Stop a line's macro expansion at `tokens`, reporting it.
    pub fn set_expansion_limit(&mut self, tokens: usize) {
        self.expansion_limit = tokens;
    }

    /// `__STDC_HOSTED__`: 1 for a hosted implementation, 0 for a
    /// freestanding one (`-ffreestanding`, C99 6.10.8).
    pub fn set_hosted(&mut self, hosted: bool) {
        self.define("__STDC_HOSTED__", if hosted { "1" } else { "0" });
    }

    /// Add a header to splice in front of the user's translation
    /// unit, before any source line is preprocessed: `-include FILE`.
    /// The name is resolved through the same chain as a regular
    /// `#include "name"` -- filesystem search paths first (so a
    /// checked-in copy of the header wins), then the embedded
    /// registry. Order matters: multiple `-include` flags expand
    /// top-to-bottom in the order given.
    pub fn add_force_include(&mut self, name: &str) {
        self.force_includes.push(name.to_string());
    }

    /// Predefine a macro from the build driver -- the CLI's `-D NAME` /
    /// `-D NAME=VALUE` plumbs through here, `-D NAME` with body `"1"` and
    /// `-D NAME=` with an empty one. The pair is the operand `NAME BODY`
    /// of a `#define`, so `-D 'F(x)=x+1'` defines a function-like macro;
    /// an operand the directive rejects is an error of the pass. Late
    /// definitions in source still win.
    pub fn define(&mut self, name: &str, body: &str) {
        self.define_logged(name, body, ("<command line>", 1, 1));
    }

    /// [`Self::define`], logged at `site`: file, line and column.
    pub(super) fn define_logged(&mut self, name: &str, body: &str, site: (&str, u32, u32)) {
        let operand = format!("{name} {body}");
        let dollar = self.dollar();
        let error = match directive::define_operand(&operand, dollar) {
            Directive::DefineFn(name, params, body) => directive::macro_name_error(name, dollar)
                .or_else(|| directive::macro_params_error(&params, dollar))
                .or_else(|| {
                    self.apply_define_fn(name, &params, body);
                    None
                }),
            Directive::Define(name, body) => {
                directive::macro_name_error(name, dollar).or_else(|| {
                    self.apply_define(name, body);
                    None
                })
            }
            Directive::DefineUnclosed(name, params) => Some(
                directive::macro_name_error(name, dollar)
                    .unwrap_or_else(|| directive::unclosed_params_error(&params, dollar)),
            ),
            _ => None,
        };
        if let Some(text) = error {
            let loc = Some(Loc::new("<command-line>", 1));
            self.sink
                .emit(Code::MACRO, loc, format!("`-D {name}`: {text}"));
        }
        self.log_define(name.split('(').next().unwrap_or(name), site);
    }

    /// Drop a predefine -- the CLI's `-U NAME` plumbs here. Removes
    /// from both the object-like and function-like tables so a
    /// header that conditionally re-defines the same name on a
    /// different shape gets a clean slate. Object-like and fn-like
    /// macros never coexist in `cpp` (a `#define X` shadows a prior
    /// `#define X(a)` and vice versa); this mirrors that.
    pub fn undef(&mut self, name: &str) {
        let name = ident::key(name);
        self.macros.remove(&*name);
        self.fn_macros.remove(&*name);
        self.log_undef(&name);
    }

    /// A `#define` line per macro defined now, sorted, as `-dM` prints
    /// them, without the names the expansion site supplies.
    pub fn macro_definitions(&self) -> Vec<String> {
        const DYNAMIC: [&str; 8] = [
            "__FILE__",
            "__LINE__",
            "__COUNTER__",
            "__DATE__",
            "__TIME__",
            "__TIMESTAMP__",
            "__INCLUDE_LEVEL__",
            "__BASE_FILE__",
        ];
        let object = (self.macros.iter()).map(|(n, b)| (n.clone(), format!("#define {n} {b}")));
        let function = self.fn_macros.iter().map(|(n, m)| {
            let mut params = m.params.join(",");
            if m.is_variadic {
                let rest = m.va_name.as_deref().unwrap_or_default();
                if !params.is_empty() {
                    params.push(',');
                }
                params = format!("{params}{rest}...");
            }
            (n.clone(), format!("#define {n}({params}) {}", m.body))
        });
        let mut lines: Vec<(String, String)> = object
            .chain(function)
            .filter(|(n, _)| !DYNAMIC.contains(&n.as_str()))
            .collect();
        lines.sort();
        lines.into_iter().map(|(_, l)| l).collect()
    }

    /// Run the preprocessor over `source` and return the substituted
    /// text suitable for the lexer. Within a single source file each
    /// input line maps to exactly one output line so lexer-level
    /// error reports stay grounded in the original buffer; an
    /// `#include` directive expands to (header_lines + 1) output
    /// lines, which shifts user-source line numbers downstream of
    /// the include but keeps lines *within* a file aligned.
    pub fn process(&mut self, source: &str) -> Result<String, C5Error> {
        let mut out = String::with_capacity(source.len());
        self.process_preamble(&mut out)
            .map_err(|e| self.failed(e))?;
        self.process_source(source, &mut out)
            .map_err(|e| self.failed(e))?;
        self.fail_on_errors()?;
        Ok(out)
    }

    /// [`Self::process`] leaving the diagnostics in the sink, an error
    /// among them included: `-E` writes the whole text and then fails.
    /// An error the pass cannot go past ends it there: the text before
    /// it is returned, and its diagnostic joins the sink's.
    pub fn process_to_end(&mut self, source: &str) -> Result<String, C5Error> {
        let mut out = String::with_capacity(source.len());
        let run = self.process_preamble(&mut out);
        match run.and_then(|()| self.process_source(source, &mut out)) {
            Err(C5Error::Compile(diagnostics)) => {
                for d in diagnostics {
                    self.sink.record(d);
                }
            }
            Err(e) => return Err(self.failed(e)),
            Ok(()) => {}
        }
        Ok(out)
    }

    /// [`Self::process`] over a unit that is no program's source, one
    /// reading what a header declares, which the source-pass count omits.
    pub(crate) fn process_probe(&mut self, unit: &str) -> Result<String, C5Error> {
        let mut out = String::with_capacity(unit.len());
        let label = self.source_label.clone();
        (self.process_named(unit, &label, &mut out)).map_err(|e| self.failed(e))?;
        self.fail_on_errors()?;
        Ok(out)
    }

    /// A hard error leaves the pass with the diagnostics reported
    /// before it, which the sink would otherwise keep for a caller that
    /// never comes.
    fn failed(&mut self, e: C5Error) -> C5Error {
        e.after(self.sink.take())
    }

    /// Fail the pass when a diagnostic resolved to `Error`: an `#error`, or
    /// a level a `#pragma` raised. Reported at the end of the pass rather
    /// than at the site, so the unit is read whole first; the error
    /// carries every diagnostic the pass produced.
    fn fail_on_errors(&self) -> Result<(), C5Error> {
        if !self.sink.has_errors() {
            return Ok(());
        }
        Err(C5Error::Compile(self.sink.diagnostics().to_vec()))
    }

    /// Process one synthesized `#include "name"` per `-include FILE`
    /// ahead of the user's source, through the same machinery a written
    /// `#include` takes, so a failure inside such a header names that
    /// header. The synthesized buffer is labeled `<force-include>`, so
    /// a diagnostic on one of its lines does not claim a line of the
    /// user's source.
    fn process_preamble(&mut self, out: &mut String) -> Result<(), C5Error> {
        if self.force_includes.is_empty() || self.preprocessed {
            return Ok(());
        }
        let mut preamble = String::new();
        for name in &self.force_includes.clone() {
            preamble.push_str(&format!("#include \"{name}\"\n"));
        }
        self.process_named(&preamble, "<force-include>", out)
    }

    fn process_source(&mut self, source: &str, out: &mut String) -> Result<(), C5Error> {
        #[cfg(any(test, feature = "codegen_test"))]
        FULL_SOURCE_PASSES.with(|c| c.set(c.get() + 1));
        let label = self.source_label.clone();
        self.entered_files.insert(self.current_file_id(&label));
        self.process_named(source, &label, out)
    }

    /// As [`Self::process`], additionally recording what the source pass
    /// read of the state the preamble left, so a later run whose
    /// force-include list extends this one can prove the pass reusable
    /// ([`Self::process_reusing`]).
    pub(crate) fn process_recording(&mut self, source: &str) -> Result<(String, PpReuse), C5Error> {
        let mut out = String::with_capacity(source.len());
        self.process_preamble(&mut out)
            .map_err(|e| self.failed(e))?;
        let source_start = out.len();
        let n_warnings = self.sink.diagnostics().len();
        let n_unresolved = self.unresolved_intrinsics.len();
        let n_records = self.include_records.len();
        let n_places = self.column_places.len();
        let entry_macros = self.macros.clone();
        let entry_fn_macros = self.fn_macros.clone();
        let entry_pushed = self.pushed_macros.clone();
        let entry_once = self.pragma_once_files.clone();
        let entry_entered = self.entered_files.clone();
        let entry_guards = self.include_guards.clone();
        let entry_counter = self.counter.get();
        let entry_warn_disabled = self.warn_disabled.clone();
        let entry_diag_pragmas = self.diag_pragmas;
        self.reuse = Some(Box::new(ReuseRecorder {
            filter: ObsFilter::sized_for(source.len()),
            counter_used: Cell::new(false),
            consulted_includes: BTreeSet::new(),
            imported: BTreeSet::new(),
            pragma_events: Vec::new(),
        }));
        let result = self.process_source(source, &mut out);
        let rec = *self.reuse.take().expect("recorder installed above");
        result.map_err(|e| self.failed(e))?;
        let cache = PpReuse {
            source_text: out[source_start..].to_string(),
            source_start,
            macros: entry_macros,
            fn_macros: entry_fn_macros,
            pushed_macros: entry_pushed,
            once_files: entry_once,
            entered_files: entry_entered,
            include_guards: entry_guards,
            counter: entry_counter,
            warn_disabled: entry_warn_disabled,
            diag_pragmas: self.diag_pragmas != entry_diag_pragmas,
            filter: rec.filter,
            counter_used: rec.counter_used.get(),
            consulted_includes: rec.consulted_includes,
            imported: rec.imported,
            pragma_events: rec.pragma_events,
            warnings: self.sink.diagnostics()[n_warnings..].to_vec(),
            unresolved_intrinsics: self.unresolved_intrinsics[n_unresolved..].to_vec(),
            include_records: self.include_records[n_records..].to_vec(),
            column_places: (self.column_places[n_places..].iter())
                .map(|p| p.moved(-(source_start as i64)))
                .collect(),
        };
        self.fail_on_errors()?;
        Ok((out, cache))
    }

    /// Run `process` for a force-include list extending the one `prior`
    /// was recorded under, reusing `prior`'s source pass when the
    /// extension cannot change it. `None` when that cannot be shown, and
    /// the caller runs a full pass on a fresh preprocessor; on `Some`,
    /// this preprocessor's side outputs are what a full run would leave.
    ///
    /// Beyond its own text and the filesystem, the source pass reads the
    /// macro tables and their `push_macro` saves, the once / include-guard
    /// registries, the `__COUNTER__` position and the pragma-warning
    /// state, and appends to the side outputs. Each read is checked below
    /// against what the recorded pass observed; the appends are replayed.
    pub(crate) fn process_reusing(&mut self, prior: &PpReuse) -> Option<String> {
        let mut out = String::new();
        self.process_preamble(&mut out).ok()?;
        if self.counter.get() != prior.counter && prior.counter_used {
            return None;
        }
        if self.warn_disabled != prior.warn_disabled {
            return None;
        }
        // The recorded pass's diagnostic pragmas are keyed on output
        // offsets, which this run's longer preamble shifts.
        if prior.diag_pragmas {
            return None;
        }
        // Names the extension defines, redefines or undefines must be
        // ones the recorded pass never looked up, tested or (un)defined:
        // an identifier that was no macro then and is one now (or the
        // reverse, or a changed body) expands differently.
        if self.macro_delta_observed(prior) {
            return None;
        }
        // A once / guard registration for a file the pass resolved flips
        // that resolution between open and skip.
        if self
            .pragma_once_files
            .symmetric_difference(&prior.once_files)
            .any(|f| prior.consulted_includes.contains(f))
        {
            return None;
        }
        let mut entered = self
            .entered_files
            .symmetric_difference(&prior.entered_files);
        if entered.any(|f| prior.imported.contains(f)) {
            return None;
        }
        let guards_changed = self
            .include_guards
            .iter()
            .filter(|(k, v)| prior.include_guards.get(*k) != Some(*v))
            .map(|(k, _)| k)
            .chain(
                prior
                    .include_guards
                    .keys()
                    .filter(|k| !self.include_guards.contains_key(*k)),
            );
        if guards_changed
            .into_iter()
            .any(|f| prior.consulted_includes.contains(f))
        {
            return None;
        }
        // Replay the pass's side-output contributions onto this run's
        // state through the regular appliers, so ordering and conflict
        // rules hold as in a full run; a conflict the full run would
        // diagnose falls back to it. What the appliers reported comes
        // back through `prior.warnings`, at its own position.
        let reported = self.sink.diagnostics().len();
        let unresolved = self.unresolved_intrinsics.len();
        for (args, line, file) in &prior.pragma_events {
            let site = Site {
                file,
                line: *line,
                offset: out.len() as u32,
            };
            self.parse_pragma(args, site).ok()?;
        }
        // The recorded positions move with this run's preamble.
        let shift = |loc: &Loc| Loc {
            offset: (loc.offset).map(|o| (o as usize + out.len() - prior.source_start) as u32),
            ..loc.clone()
        };
        self.sink.truncate(reported);
        for warning in &prior.warnings {
            let mut warning = warning.clone();
            warning.loc = warning.loc.as_ref().map(shift);
            self.sink.record(warning);
        }
        self.unresolved_intrinsics.truncate(unresolved);
        (self.unresolved_intrinsics)
            .extend((prior.unresolved_intrinsics.iter()).map(|(n, l)| (n.clone(), shift(l))));
        self.include_records
            .extend(prior.include_records.iter().cloned());
        (self.column_places).extend(
            prior
                .column_places
                .iter()
                .map(|p| p.moved(out.len() as i64)),
        );
        out.push_str(&prior.source_text);
        // A replayed diagnostic that resolved to an error has to fail
        // the unit; the caller's full pass reports it.
        self.fail_on_errors().ok()?;
        Some(out)
    }

    /// Whether any macro-table or `push_macro` difference against
    /// `prior`'s source-entry snapshot touches a name the recorded pass
    /// observed.
    fn macro_delta_observed(&self, prior: &PpReuse) -> bool {
        let obj = self
            .macros
            .iter()
            .filter(|(k, v)| prior.macros.get(*k) != Some(*v))
            .map(|(k, _)| k)
            .chain(
                prior
                    .macros
                    .keys()
                    .filter(|k| !self.macros.contains_key(*k)),
            );
        let func = self
            .fn_macros
            .iter()
            .filter(|(k, v)| prior.fn_macros.get(*k) != Some(*v))
            .map(|(k, _)| k)
            .chain(
                prior
                    .fn_macros
                    .keys()
                    .filter(|k| !self.fn_macros.contains_key(*k)),
            );
        let pushed = self
            .pushed_macros
            .iter()
            .filter(|(k, v)| prior.pushed_macros.get(*k) != Some(*v))
            .map(|(k, _)| k)
            .chain(
                prior
                    .pushed_macros
                    .keys()
                    .filter(|k| !self.pushed_macros.contains_key(*k)),
            );
        obj.chain(func)
            .chain(pushed)
            .any(|name| prior.filter.hit(obs_hash(name)))
    }

    /// Record `name` as observed by the source pass. Called wherever
    /// expansion, a conditional, a guard probe or a define / undef
    /// consults the macro tables.
    #[inline]
    pub(super) fn obs_note(&self, name: &str) {
        if let Some(r) = self.reuse.as_deref() {
            r.filter.set(obs_hash(name));
        }
    }

    /// Record that the source pass consumed a `__COUNTER__` value.
    #[inline]
    pub(super) fn obs_note_counter(&self) {
        if let Some(r) = self.reuse.as_deref() {
            r.counter_used.set(true);
        }
    }

    /// Report a diagnostic, resolved against the command line and the
    /// diagnostic pragmas recorded up to `site`. The pass reads the
    /// unit in output order, so every pragma that can cover `site` is
    /// already recorded when this runs.
    pub(crate) fn warn(&mut self, code: Code, site: Site<'_>, text: String) {
        // A system header's warnings are suppressed, but `#warning`.
        if self.in_system_header()
            && code != WARNING_DIRECTIVE
            && code.default_level() == crate::c5::diag::Level::Warning
        {
            return;
        }
        self.sink.emit(code, Some(site.loc()), text);
    }

    /// Recursive entry point. `filename` labels the buffer so error
    /// messages and `#pragma once` can name what they're talking
    /// about; the top-level call uses `"<source>"`, `#include`'d
    /// files use the header name (`"stdio.h"`).
    fn process_named(
        &mut self,
        source: &str,
        filename: &str,
        out: &mut String,
    ) -> Result<(), C5Error> {
        // A UTF-8 byte-order mark opening the file is accepted and
        // skipped.
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let source = if self.trigraphs {
            replace_trigraphs(source)
        } else {
            alloc::borrow::Cow::Borrowed(source)
        };
        // C99 5.1.1.2 phases 2 and 3, fused into one scan: every `\\\n`
        // joins lines so the line-by-line preprocessor never sees a
        // continuation, and comments are removed before substitution so
        // a `#define X 0 /* note */` body cannot emit a stray `*/` into
        // a surrounding comment. A blank line per consumed continuation
        // preserves the one-for-one line count that `__LINE__` and every
        // diagnostic depend on.
        let stripped = unfold_and_strip_placed(&source);
        // C17 5.1.1.2p1, phase 3: a source file does not end in a partial
        // comment. The rest of the file would be read as part of it.
        if let Some(at) = stripped.open_comment {
            let line = 1 + source.as_bytes()[..at]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
            return Err(C5Error::at(
                Code::INVALID_TOKEN,
                filename,
                line,
                "unterminated comment",
            ));
        }
        let placed = Placed {
            stripped: &stripped,
            source: &source,
        };
        out.reserve(stripped.text.len());
        self.open_files.push(filename.to_string());
        let mut pass = LinePass::new(self, out, filename, &stripped.text);
        pass.placed = Some(placed);
        let result = pass.run().and_then(|()| pass.finish());
        self.open_files.pop();
        result
    }

    /// Install an object-like macro definition.
    fn apply_define(&mut self, name: &str, body: &str) {
        let name = ident::key(name);
        self.obs_note(&name);
        self.fn_macros.remove(&*name);
        self.macros.insert(name.into_owned(), body.to_string());
    }

    /// Directives whose whole effect is on the macro table or the
    /// conditional stack. Both the top-level line loop and the
    /// macro-argument line joiner dispatch through this so the two
    /// cannot drift; `None` means the directive belongs to neither
    /// group and the caller must handle it. `presumed` is the
    /// `#line`-adjusted number an `#if` expression evaluates against,
    /// `diag` the buffer line a diagnostic cites.
    fn apply_cond_or_macro_directive(
        &mut self,
        directive: &Directive<'_>,
        active: bool,
        cond_stack: &mut Vec<CondFrame>,
        presumed: usize,
        site: Site<'_>,
    ) -> Result<Option<bool>, C5Error> {
        let (diag, filename) = (site.line, site.file);
        let mut push_branch = |taken: bool| {
            cond_stack.push(CondFrame {
                parent_active: active,
                this_branch_taken: taken,
                any_branch_taken: taken,
                saw_else: false,
            });
            taken
        };
        let next_active = match directive {
            Directive::Define(name, body) => {
                if active {
                    if let Some(text) = directive::macro_name_error(name, self.dollar()) {
                        return Err(C5Error::at(Code::MACRO, filename, diag, text));
                    }
                    self.check_paste_placement(name, body, filename, diag);
                    self.check_macro_redefinition(name, None, body, site);
                    self.apply_define(name, body);
                }
                active
            }
            Directive::DefineFn(name, params, body) => {
                if active {
                    let error = directive::macro_name_error(name, self.dollar())
                        .or_else(|| directive::macro_params_error(params, self.dollar()));
                    if let Some(text) = error {
                        return Err(C5Error::at(Code::MACRO, filename, diag, text));
                    }
                    self.check_paste_placement(name, body, filename, diag);
                    self.check_macro_redefinition(name, Some(params), body, site);
                    self.apply_define_fn(name, params, body);
                }
                active
            }
            Directive::DefineUnclosed(name, params) => {
                if active {
                    let dollar = self.dollar();
                    let text = directive::macro_name_error(name, dollar)
                        .unwrap_or_else(|| directive::unclosed_params_error(params, dollar));
                    return Err(C5Error::at(Code::MACRO, filename, diag, text));
                }
                active
            }
            Directive::Undef(name) => {
                if active {
                    self.apply_undef(name);
                }
                active
            }
            // C99 6.10.1: `#ifdef` is true when the name is defined as
            // any macro -- object-like or function-like.
            Directive::Ifdef(name) => push_branch(active && self.is_defined_name(name)),
            Directive::Ifndef(name) => push_branch(active && !self.is_defined_name(name)),
            Directive::If(expr) => {
                push_branch(active && self.eval_condition(expr, presumed, filename)?)
            }
            Directive::Elif(expr) => {
                // The expression eval needs a `&Self` while the frame
                // update borrows `cond_stack`: check eligibility
                // first, evaluate, then mutate.
                let eligible = elif_eligible(cond_stack, filename, diag)?;
                let cond = eligible && self.eval_condition(expr, presumed, filename)?;
                apply_elif(cond_stack, cond, filename, diag)?
            }
            Directive::Else => apply_else(cond_stack, filename, diag)?,
            Directive::Endif => apply_endif(cond_stack, filename, diag)?,
            // The pass goes on to the end of the unit and then fails,
            // reporting every `#error` it reaches.
            Directive::Error(message) => {
                if active {
                    self.warn(
                        Code::ERROR_DIRECTIVE,
                        site,
                        format!("#error {}", message.trim()),
                    );
                }
                active
            }
            // GNU C extension, standardized in C23: same shape as
            // `#error` but compilation continues.
            Directive::Warning(message) => {
                if active {
                    self.warn(
                        WARNING_DIRECTIVE,
                        site,
                        format!("#warning {}", message.trim()),
                    );
                }
                active
            }
            _ => return Ok(None),
        };
        Ok(Some(next_active))
    }

    /// The macros the processed source left defined, of either kind.
    pub(crate) fn macro_names(&self) -> impl Iterator<Item = &str> {
        (self.macros.keys())
            .chain(self.fn_macros.keys())
            .map(String::as_str)
    }

    /// C99 6.10.1 `defined`: any macro of either kind, plus the
    /// `__has_*` operator names the preprocessor implements and the
    /// predefines expanded from context. The context-expanded ones
    /// hold no table entry, but C99 6.10.8 makes them macros, so
    /// `#ifdef __FILE__` and the `#ifdef __COUNTER__` feature probe
    /// must see them.
    pub(super) fn is_defined_name(&self, name: &str) -> bool {
        let name = ident::key(name);
        self.obs_note(&name);
        self.macros.contains_key(&*name)
            || self.fn_macros.contains_key(&*name)
            || is_operator_name(&name)
            || self.check_operator(&name).is_some()
            || super::preprocessor::expand::is_dynamic_predefine(&name)
    }

    /// Install a function-like macro definition. A trailing `...`
    /// (C99 6.10.3) or the GNU C named-rest form `name...` makes the
    /// macro variadic; the named form additionally binds the trailing
    /// arguments to `name`.
    fn apply_define_fn(&mut self, name: &str, params: &[&str], body: &str) {
        let name = ident::key(name).into_owned();
        self.obs_note(&name);
        let f = self.fn_macro(params, body);
        self.macros.remove(&name);
        self.fn_macros.insert(name, f);
    }

    /// The function-like macro `params` and `body` define.
    fn fn_macro(&self, params: &[&str], body: &str) -> FnMacro {
        let mut is_variadic = false;
        let mut va_name = None;
        let mut params = params;
        if let Some(last) = params.last().copied() {
            if last == "..." {
                is_variadic = true;
                params = &params[..params.len() - 1];
            } else if let Some(prefix) = last.strip_suffix("...") {
                let prefix = prefix.trim();
                if ident::is_ident(prefix, self.dollar()) {
                    is_variadic = true;
                    va_name = Some(ident::key(prefix).into_owned());
                    params = &params[..params.len() - 1];
                }
            }
        }
        FnMacro {
            params: params.iter().map(|s| ident::key(s).into_owned()).collect(),
            body: body.to_string(),
            is_variadic,
            va_name,
        }
    }

    /// C99 6.10.3p2: a macro may be redefined only as the same kind with
    /// the same parameters and an identical replacement list, white-space
    /// separation aside (6.10.3p1). Any other redefinition outside a
    /// system header warns; the new definition wins. A fallback of
    /// [`PREDEFINED_FN_MACROS`] is a stand-in rather than a predefine, so
    /// a definition replaces it silently.
    fn check_macro_redefinition(
        &mut self,
        name: &str,
        params: Option<&[&str]>,
        body: &str,
        site: Site<'_>,
    ) {
        if self.in_system_header() {
            return;
        }
        let key = ident::key(name);
        let dollar = self.dollar();
        let same = match (self.macros.get(&*key), self.fn_macros.get(&*key), params) {
            (None, None, _) => true,
            (_, Some(old), _) if is_fallback_predefine(name, old) => true,
            (Some(old), _, None) => expand::replacement_lists_identical(old, body, dollar),
            (_, Some(old), Some(params)) => {
                let new = self.fn_macro(params, body);
                (&old.params, old.is_variadic, &old.va_name)
                    == (&new.params, new.is_variadic, &new.va_name)
                    && expand::replacement_lists_identical(&old.body, body, dollar)
            }
            _ => false,
        };
        if !same {
            self.warn(MACRO_REDEFINED, site, format!("`{name}` redefined"));
        }
    }

    /// Whether the line being read belongs to a system header, where
    /// warnings are suppressed.
    pub(super) fn in_system_header(&self) -> bool {
        self.include_stack.last().is_some_and(|f| !f.user())
    }

    /// Remove a macro definition of either kind.
    fn apply_undef(&mut self, name: &str) {
        let name = ident::key(name);
        self.obs_note(&name);
        self.macros.remove(&*name);
        self.fn_macros.remove(&*name);
    }

    /// Record the first macro-expansion diagnostic of a pass; later
    /// errors are dropped so the earliest source-order one wins.
    fn record_pp_error(&self, err: C5Error) {
        let mut slot = self.pending_error.borrow_mut();
        if slot.is_none() {
            *slot = Some(err);
        }
    }

    fn park_warning(&self, code: Code, file: &str, line: usize, text: String) {
        self.pending_warnings
            .borrow_mut()
            .push((code, file.to_string(), line, text));
    }

    /// Emit the parked warnings at output position `offset`.
    fn emit_parked_warnings(&mut self, offset: u32) {
        for (code, file, line, text) in self.pending_warnings.take() {
            let site = Site {
                file: &file,
                line,
                offset,
            };
            self.warn(code, site, text);
        }
    }

    /// Drain any parked macro-expansion diagnostic.
    fn take_pending_error(&self) -> Result<(), C5Error> {
        match self.pending_error.borrow_mut().take() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

/// The catalog rows this pass reports. `preprocessor_codes_are_live`
/// checks each against the catalog.
pub(crate) const WARNING_DIRECTIVE: Code = Code::new(1002);
pub(crate) const MALFORMED_DIRECTIVE: Code = Code::new(1003);
pub(crate) const UNKNOWN_PRAGMA: Code = Code::new(1004);
pub(crate) const PRAGMA_SYNTAX: Code = Code::new(1005);
pub(crate) const PRAGMA_POP_WITHOUT_PUSH: Code = Code::new(1006);
pub(crate) const IGNORED_PRAGMA_INTRINSIC: Code = Code::new(1007);
pub(crate) const DATE_TIME: Code = Code::new(1008);
pub(crate) const UNDEF: Code = Code::new(1009);
pub(crate) const MACRO_REDEFINED: Code = Code::new(1015);
pub(crate) const EXPANSION_TO_DEFINED: Code = Code::new(1016);
pub(crate) const IMPORT_DIRECTIVE: Code = Code::new(1017);
pub(crate) const UNKNOWN_WARNING_OPTION: Code = Code::new(7002);

/// Where a diagnostic from this pass points: the buffer's name and the
/// line within it, plus the position in the output that the diagnostic
/// pragmas resolve on.
#[derive(Clone, Copy)]
pub(crate) struct Site<'a> {
    pub file: &'a str,
    pub line: usize,
    pub offset: u32,
}

impl Site<'_> {
    fn loc(&self) -> Loc {
        Loc::in_unit(self.file, self.line as u32, self.offset)
    }
}

/// Whether a directive arm produced this line's output itself. When it
/// did not, the line becomes a blank filler so the output keeps one line
/// per input line.
#[derive(PartialEq)]
enum Emitted {
    Yes,
    No,
}

/// One pass of the line loop over one buffer: the output being built,
/// the conditional stack, and the presumed-location bookkeeping the
/// directive handlers share.
struct LinePass<'p, 's> {
    pp: &'p mut Preprocessor,
    out: &'p mut String,
    /// Physical buffer name: `#pragma once` identity and the file a
    /// diagnostic from this buffer names.
    filename: &'s str,
    /// File reported to the lexer. Starts at `filename`; a `#line N
    /// "other"` retargets it, and every later `#include` boundary in
    /// this buffer then restores to that name. The amalgamator depends
    /// on it: a `#line 1 "real.c"` at the top of a glued-in unit has to
    /// survive that unit's own includes.
    current_file: String,
    /// Presumed line number of the line about to be processed (C99
    /// 6.10.4). Not `idx + 1`: a `#line N` resets the lexer's counter,
    /// and a marker written in physical-buffer coordinates after that
    /// would shift every later attribution.
    presumed: usize,
    lines: Vec<&'s str>,
    idx: usize,
    /// Open `#if` / `#ifdef` frames, innermost last.
    cond: Vec<CondFrame>,
    active: bool,
    /// Watches for the `#ifndef X` / `#endif` wrapper that lets a repeat
    /// `#include` of this file be dropped; see `include_guards`.
    guard: IncludeGuardScan,
    /// Where the buffer's text stands in its source, for a buffer read
    /// from one.
    placed: Option<Placed<'s>>,
    /// The places of the line being substituted, reused across lines.
    places: Vec<expand::Place>,
    /// Where [`Stripped::span_at`] stands in the buffer's spans.
    span_cursor: usize,
}

/// Where a logical line stands: its offset in the buffer, the span holding
/// it, its source offset, and whether it is one physical line no comment or
/// splice interrupts.
#[derive(Clone, Copy)]
struct Stands {
    start: u32,
    span: Option<usize>,
    from: usize,
    simple: bool,
}

/// Where the text of a buffer phases 2 and 3 produced stands in its
/// source: the retained spans, and the source.
struct Placed<'s> {
    stripped: &'s Stripped,
    source: &'s str,
}

impl<'s> Placed<'s> {
    /// The source offset of the text at `at`.
    fn source_at(&self, at: u32) -> usize {
        (self.stripped.source_offset(at) as usize).min(self.source.len())
    }

    /// How many source lines the text at `at` stands below the source
    /// offset `from`, and its column.
    fn locate(&self, from: usize, at: u32) -> (u32, u32) {
        let src = self.source_at(at);
        let bytes = self.source.as_bytes();
        let line_start = bytes[..src]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |p| p + 1);
        let below = match from <= line_start {
            true => bytes[from..line_start]
                .iter()
                .filter(|&&b| b == b'\n')
                .count(),
            false => 0,
        };
        (below as u32, (src - line_start + 1) as u32)
    }
}

impl<'p, 's> LinePass<'p, 's> {
    fn new(
        pp: &'p mut Preprocessor,
        out: &'p mut String,
        filename: &'s str,
        source: &'s str,
    ) -> Self {
        // A leading marker attributes this buffer's tokens to
        // `(filename, 1)`. The lexer's `parse_line_marker` reads both
        // this GNU shape and the C99 `#line N "file"`.
        out.push_str(&format_line_marker(1, filename));
        LinePass {
            pp,
            out,
            filename,
            current_file: filename.into(),
            presumed: 1,
            // Manual line indexing so a function-like macro call
            // spanning several lines can be joined before substitution.
            lines: source.lines().collect(),
            idx: 0,
            cond: Vec::new(),
            active: true,
            guard: IncludeGuardScan::default(),
            placed: None,
            places: Vec::new(),
            span_cursor: 0,
        }
    }

    fn run(&mut self) -> Result<(), C5Error> {
        while self.idx < self.lines.len() {
            let line = self.lines[self.idx];
            let line_no = self.idx + 1;
            // A `#pragma warning(suppress: N)` on an earlier line
            // covers this one; its extent ends where this line's
            // output does.
            let closing = self.pp.sink.control().has_open_suppress();
            if self.pp.preprocessed {
                self.preprocessed_line(line, line_no)?;
                if closing {
                    let end = self.out.len() as u32;
                    self.pp.sink.control_mut().close_suppress(end);
                }
                continue;
            }
            let hash = self.pp.directive_text(line).map(|rest| {
                let spelling = rest.trim_start();
                (spelling, parse_directive(spelling, self.pp.asm_source))
            });
            // Assembler-with-cpp: a `#` line naming no directive is
            // text, not a directive; it passes through with its tail
            // macro-expanded, as GNU cpp emits it for assembler input.
            let asm_text =
                self.pp.asm_source && matches!(&hash, Some((s, Directive::Other)) if !s.is_empty());
            let depth = self.cond.len();
            match hash {
                Some((spelling, parsed)) if !asm_text => {
                    self.guard
                        .line(line, Some(&parsed), depth, self.pp.dollar());
                    let active = self.active;
                    self.directive(&parsed, spelling, line_no)?;
                    if active && self.pp.macro_log.is_some() {
                        self.log_directive(&parsed, line, line_no);
                    }
                }
                _ => {
                    self.guard.line(line, None, depth, self.pp.dollar());
                    self.content(line)?;
                }
            }
            let end = self.out.len() as u32;
            self.pp.emit_parked_warnings(end);
            if closing {
                let end = self.out.len() as u32;
                self.pp.sink.control_mut().close_suppress(end);
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<(), C5Error> {
        // A `suppress` on the buffer's last line has nothing left to
        // cover once the buffer ends.
        let end = self.out.len() as u32;
        self.pp.sink.control_mut().close_suppress(end);
        self.pp.take_pending_error()?;
        let depth = self.cond.len();
        if depth > 0 {
            // The text is whole; the pass goes on, and fails at its end.
            let site = self.site(self.presumed);
            let text = String::from("preprocessor: unterminated `#if` / `#ifdef` block");
            self.pp.warn(Code::DIRECTIVE, site, text);
        }
        // Only files reached through `#include` can be re-included.
        if !self.pp.include_stack.is_empty()
            && let Some(name) = self.guard.finish(depth)
        {
            let id = self.pp.current_file_id(self.filename);
            self.pp.include_guards.insert(id, name);
        }
        Ok(())
    }

    /// Where a diagnostic raised while handling the line at `line_no`
    /// points. The offset is where the output stands, which is where
    /// this line's text is about to go.
    fn site(&self, line_no: usize) -> Site<'s> {
        Site {
            file: self.filename,
            line: line_no,
            offset: self.out.len() as u32,
        }
    }

    /// One line of preprocessed input ([`Preprocessor::set_preprocessed`]):
    /// text as it stands, a line marker, `#line` or `#pragma` as in any
    /// unit, `#define` / `#undef` as a blank, and any other directive an
    /// error.
    fn preprocessed_line(&mut self, line: &str, line_no: usize) -> Result<(), C5Error> {
        let Some(spelling) = self.pp.directive_text(line).map(str::trim_start) else {
            self.out.push_str(line);
            self.blank();
            self.idx += 1;
            return Ok(());
        };
        let parsed = parse_directive(spelling, false);
        match parsed {
            Directive::Line { .. } | Directive::Pragma(_) => {
                self.directive(&parsed, spelling, line_no)
            }
            Directive::Define(..)
            | Directive::DefineFn(..)
            | Directive::DefineUnclosed(..)
            | Directive::Undef(_) => {
                self.blank();
                self.idx += 1;
                Ok(())
            }
            // C99 6.10.7: the null directive.
            Directive::Other if spelling.is_empty() => {
                self.blank();
                self.idx += 1;
                Ok(())
            }
            _ => {
                let name = spelling.split_whitespace().next().unwrap_or_default();
                Err(C5Error::at(
                    Code::DIRECTIVE,
                    self.filename,
                    line_no,
                    format!(
                        "`#{name}` in preprocessed input, which takes no directive but \
                         line markers, `#line` and `#pragma`"
                    ),
                ))
            }
        }
    }

    /// A blank filler for a directive or an inactive line, keeping the
    /// output's line count equal to the input's.
    fn blank(&mut self) {
        self.out.push('\n');
        self.presumed += 1;
    }

    /// A line marker for the presumed file at `line`.
    fn marker(&mut self, line: usize) {
        let marker = format_line_marker(line, &self.current_file);
        self.out.push_str(&marker);
    }

    fn directive(
        &mut self,
        parsed: &Directive<'_>,
        spelling: &str,
        line_no: usize,
    ) -> Result<(), C5Error> {
        let site = self.site(line_no);
        let emitted = match self.pp.apply_cond_or_macro_directive(
            parsed,
            self.active,
            &mut self.cond,
            self.presumed,
            site,
        )? {
            Some(next) => {
                self.active = next;
                Emitted::No
            }
            None => match parsed {
                Directive::Pragma(args) => self.pragma(args, spelling, site)?,
                Directive::IncludeMacro { args, kind } => {
                    self.include_macro(args, *kind, line_no)?
                }
                Directive::Include { name, quoted, kind } => {
                    self.include(name, *quoted, *kind, line_no)?
                }
                Directive::Line { line, file } => self.line_directive(*line, *file),
                Directive::LineMacro(args) => self.line_macro(args, line_no),
                Directive::Embed(operand) => self.embed(operand, line_no)?,
                Directive::Ident => Emitted::No,
                Directive::Other => {
                    self.unknown(spelling, line_no);
                    Emitted::No
                }
                // A first-line `#!/usr/bin/env badc`: no preprocessor
                // semantics, just skipped.
                Directive::Shebang => Emitted::No,
                // Spelled out rather than `_` so a new variant is a
                // compile error here as well as in
                // `apply_cond_or_macro_directive`, which consumed
                // every one of these.
                Directive::Define(..)
                | Directive::DefineFn(..)
                | Directive::DefineUnclosed(..)
                | Directive::Undef(..)
                | Directive::Ifdef(..)
                | Directive::Ifndef(..)
                | Directive::If(..)
                | Directive::Elif(..)
                | Directive::Else
                | Directive::Endif
                | Directive::Error(..)
                | Directive::Warning(..) => {
                    unreachable!("consumed by apply_cond_or_macro_directive")
                }
            },
        };
        if emitted == Emitted::No {
            self.blank();
        }
        self.idx += 1;
        Ok(())
    }

    fn pragma(&mut self, args: &str, spelling: &str, site: Site<'_>) -> Result<Emitted, C5Error> {
        if !self.active {
            return Ok(Emitted::No);
        }
        match parse_pragma_directive(args, self.pp.dollar()) {
            PragmaDirective::Once => {
                let id = self.pp.current_file_id(self.filename);
                self.pp.pragma_once_files.insert(id);
            }
            PragmaDirective::MacroStack(verb, operand) => {
                self.pp.parse_pragma_macro_stack(verb, operand, site)?;
            }
            // `#pragma pack(...)`, `#pragma GCC visibility ...` and
            // `#pragma STDC FP_CONTRACT` bind to their source position: a
            // struct after `pack(1)` packs at 1, one after the next
            // `pack()` does not. Batching them through the preprocessor's
            // accumulators would lose that order, so the line passes
            // through and the lexer folds it into its state in place.
            PragmaDirective::Other if self.pp.lexer_reads_pragma(args) => {
                self.pass_through(spelling);
                return Ok(Emitted::Yes);
            }
            PragmaDirective::Other => {
                self.pp.parse_pragma(args, site)?;
                if self.pp.keep_pragmas {
                    self.pass_through(spelling);
                    return Ok(Emitted::Yes);
                }
            }
        }
        Ok(Emitted::No)
    }

    /// The directive line `#<spelling>` as it stands, in place of the
    /// blank a consumed directive leaves.
    fn pass_through(&mut self, spelling: &str) {
        self.out.push('#');
        self.out.push_str(spelling);
        self.out.push('\n');
        self.presumed += 1;
    }

    /// An include directive with a literal header name. The
    /// closing marker restores the *presumed* location: `source_line`
    /// tracks what the lexer's counter reflects after the last marker
    /// emitted, which a `#line` in this buffer may have retargeted.
    fn include(
        &mut self,
        name: &str,
        quoted: bool,
        kind: IncludeKind,
        line_no: usize,
    ) -> Result<Emitted, C5Error> {
        if !self.active {
            return Ok(Emitted::No);
        }
        if kind == IncludeKind::Import && self.pp.gnu {
            let text = "`#import` is a deprecated GCC extension".to_string();
            self.pp.warn(IMPORT_DIRECTIVE, self.site(line_no), text);
        }
        (self.pp).process_include(name, kind, line_no, self.filename, quoted, self.out)?;
        self.presumed += 1;
        self.marker(self.presumed);
        Ok(Emitted::Yes)
    }

    /// C99 6.10.2p4: expand the operand and reparse the result as a
    /// `<...>` / `"..."` header name. Anything else is an error, as for
    /// an unrecognized directive. The
    /// spelling-faithful expansion keeps re-lex separators out of the
    /// header name.
    fn include_macro(
        &mut self,
        args: &str,
        kind: IncludeKind,
        line_no: usize,
    ) -> Result<Emitted, C5Error> {
        if !self.active {
            return Ok(Emitted::No);
        }
        let expanded = self.pp.substitute_spelling(args, self.filename, line_no);
        let trimmed = expanded.trim();
        let Some((name, quoted)) = header_name(trimmed) else {
            let site = self.site(line_no);
            let directive = kind.name();
            self.pp.warn(
                Code::DIRECTIVE,
                site,
                format!(
                    "#{directive} `{args}` expands to `{trimmed}`, \
                     which is not a `<header>` or `\"header\"` literal"
                ),
            );
            return Ok(Emitted::No);
        };
        self.include(name, quoted, kind, line_no)
    }

    /// C23 6.10.4: the directive line becomes the resource's byte list.
    fn embed(&mut self, operand: &str, line_no: usize) -> Result<Emitted, C5Error> {
        if !self.active {
            return Ok(Emitted::No);
        }
        let list = self.pp.embed_expansion(operand, self.filename, line_no)?;
        self.out.push_str(&list);
        self.blank();
        Ok(Emitted::Yes)
    }

    /// C99 6.10.4: `#line N` retargets the next line's number, and with
    /// `"file"` the reported file too; a bare `#line N` keeps the file.
    /// The marker replaces the directive line, one for one.
    fn line_directive(&mut self, line: usize, file: Option<&str>) -> Emitted {
        if !self.active {
            return Emitted::No;
        }
        if let Some(f) = file {
            self.current_file = crate::c5::lexer::decode_string_body(f.as_bytes());
        }
        self.marker(line);
        self.presumed = line;
        Emitted::Yes
    }

    /// C99 6.10.4 with an operand that is no digit sequence: expand,
    /// then reparse as `#line N ["file"]`. A result that still does not
    /// lead with a digit sequence is malformed; warn and skip.
    fn line_macro(&mut self, args: &str, line_no: usize) -> Emitted {
        if !self.active {
            return Emitted::No;
        }
        let expanded = self.pp.substitute(args, self.filename, line_no);
        let trimmed = expanded.trim();
        let mut split = trimmed.splitn(2, char::is_whitespace);
        if let Some(num) = split.next()
            && let Ok(line) = num.parse::<usize>()
        {
            if let Some(f) = split.next().and_then(|tail| {
                let t = tail.trim();
                t.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
            }) {
                self.current_file = crate::c5::lexer::decode_string_body(f.as_bytes());
            }
            self.marker(line);
            self.presumed = line;
            return Emitted::Yes;
        }
        let site = self.site(line_no);
        self.pp.warn(
            MALFORMED_DIRECTIVE,
            site,
            format!("#line `{args}` expands to `{trimmed}`, which is not a line number"),
        );
        Emitted::No
    }

    /// A non-directive (C17 6.10p1) in a group that is not skipped is an
    /// error: dropping the line loses what it meant.
    /// A bare `#` is the 6.10p9 null directive: consumed without effect.
    fn unknown(&mut self, spelling: &str, line_no: usize) {
        if !self.active || spelling.is_empty() {
            return;
        }
        let kw = spelling
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap_or("");
        let label = if kw.is_empty() {
            "(empty)".to_string()
        } else {
            format!("`#{kw}`")
        };
        let site = self.site(line_no);
        self.pp.warn(
            Code::DIRECTIVE,
            site,
            format!("invalid preprocessing directive {label}"),
        );
    }

    /// Where the logical line `buffer` (this buffer's, at `self.idx`)
    /// stands in the source, for a buffer read from one.
    fn line_stands(&mut self, buffer: &str) -> Option<Stands> {
        let placed = self.placed.as_ref()?;
        let line = self.lines[self.idx];
        let start = (line.as_ptr() as usize - placed.stripped.text.as_ptr() as usize) as u32;
        let span = placed.stripped.span_at(start, &mut self.span_cursor);
        let from = (placed.stripped.offset_in(span, start) as usize).min(placed.source.len());
        // A physical line no comment or splice interrupts stands at its own
        // columns: its offsets locate without a search.
        let simple = (from == 0 || placed.source.as_bytes()[from - 1] == b'\n')
            && !buffer.contains('\n')
            && (placed.stripped)
                .starts_after(span, start + buffer.len() as u32)
                .next()
                .is_none();
        Some(Stands {
            start,
            span,
            from,
            simple,
        })
    }

    /// Record where the line [`Self::line_stands`] placed, written as `len`
    /// bytes at `out_at`, stands in the source: an expanded line's tokens by
    /// `places`, another line's text by the retained spans inside it. A
    /// place is recorded only where the text stops following the last one,
    /// so a line that stands at its own position records none.
    fn place_columns(
        &mut self,
        stands: Stands,
        out_at: usize,
        len: usize,
        places: Option<&[expand::Place]>,
    ) {
        use crate::c5::lexer::ColumnPlace;
        let Some(placed) = &self.placed else {
            return;
        };
        let Stands {
            start,
            span,
            from,
            simple,
        } = stands;
        let stripped = placed.stripped;
        let locate = |at: u32| match simple {
            true => (0, at - start + 1),
            false => placed.locate(from, at),
        };
        // What the output line holds ahead of the text: the space a `#`
        // an expansion put first takes.
        let lead = (out_at - self.out[..out_at].rfind('\n').map_or(0, |p| p + 1)) as u32;
        let column_places = &mut self.pp.column_places;
        // The last place: its output offset, source line and column, and
        // whether the text runs on from it.
        let mut last: Option<(u32, (u32, u32), bool)> = None;
        let mut put = |rel: u32, at: u32, linear: bool| {
            let (line, column) = locate(at);
            // Source text running on, or a replacement at the same place.
            let follows = |(r, (l, c), lin): (u32, (u32, u32), bool)| match (lin, linear) {
                (true, true) => l == line && column.checked_sub(c) == rel.checked_sub(r),
                (false, false) => (l, c) == (line, column),
                _ => false,
            };
            // The output line's own column, where no place precedes.
            if last.map_or(linear && line == 0 && column == lead + rel + 1, follows) {
                return;
            }
            last = Some((rel, (line, column), linear));
            column_places.push(ColumnPlace {
                at: out_at as u32 + rel,
                line_delta: line,
                column,
                linear,
            });
        };
        match places {
            Some(places) => {
                for &(rel, origin, own) in places {
                    put(rel, start + origin, own);
                }
            }
            None if simple && lead == 0 => {}
            None => {
                put(0, start, true);
                for at in stripped.starts_after(span, start + len as u32) {
                    put(at - start, at, true);
                }
            }
        }
    }

    /// A content line: join what a multi-line macro invocation spans,
    /// substitute, and resolve any `_Pragma` operator (C99 6.10.9).
    fn content(&mut self, line: &str) -> Result<(), C5Error> {
        if !self.active {
            self.blank();
            self.idx += 1;
            return Ok(());
        }
        let (mut buffer, mut consumed) = self.join_invocation(line)?;
        loop {
            // A rescan that ends at a function-like macro name takes the
            // `(` of a later line (C99 6.10.3.4p1): the joined text is
            // expanded again, from the state the first expansion found.
            let counter = self.pp.counter.get();
            let had_error = self.pp.pending_error.borrow().is_some();
            // `__LINE__` and `__FILE__` give the presumed position, which a
            // `#line` can retarget (C99 6.10.4, 6.10.8); absent one it is the
            // physical one.
            let mut places = core::mem::take(&mut self.places);
            let mut literals = Vec::new();
            let stands = self.line_stands(&buffer);
            let runs = stands.is_some_and(|s| s.simple);
            let (substituted, tail) = self.pp.substitute_line(
                &buffer,
                &self.current_file,
                self.presumed,
                expand::Placing {
                    places: &mut places,
                    runs,
                    literals: self.pp.macro_log.is_some().then_some(&mut literals),
                },
            );
            let more = match tail {
                Tail::FnName => self
                    .paren_line(consumed)
                    .map(|_| JoinScan::awaiting_paren()),
                Tail::OpenArgs => {
                    (self.idx + consumed < self.lines.len()).then(JoinScan::open_args)
                }
                Tail::Complete => None,
            };
            if let Some(join) = more {
                drop(substituted);
                self.pp.counter.set(counter);
                if !had_error {
                    self.pp.pending_error.borrow_mut().take();
                }
                self.join_lines(&mut buffer, &mut consumed, join)?;
                continue;
            }
            let site = self.site(self.presumed);
            let processed =
                self.pp
                    .apply_pragma_operators(&substituted, site, &self.current_file)?;
            // A `#` an expansion puts first is text, not a directive; the
            // space keeps it so in the output, as GNU cpp writes it.
            if processed.starts_with('#') && !self.pp.asm_source {
                self.out.push(' ');
            }
            let at = self.out.len();
            self.out.push_str(&processed);
            if matches!(processed, alloc::borrow::Cow::Borrowed(_)) {
                let placed = literals.into_iter().map(|(rel, m)| (at as u32 + rel, m));
                self.pp.literal_macros.extend(placed);
            }
            // `_Pragma` resolved leaves text the places do not describe.
            if let Some(stands) = stands
                && matches!(processed, alloc::borrow::Cow::Borrowed(_))
            {
                let expanded = matches!(substituted, alloc::borrow::Cow::Owned(_));
                let places = expanded.then_some(&places[..]);
                self.place_columns(stands, at, processed.len(), places);
            }
            self.places = places;
            break;
        }
        // One newline for the line itself, one per joined continuation,
        // so source line numbering survives the join.
        for _ in 0..consumed {
            self.out.push('\n');
        }
        self.presumed += consumed;
        self.idx += consumed;
        Ok(())
    }

    /// Join the lines a function-like macro invocation spans into one
    /// buffer, returning it and the input lines consumed; per-line
    /// substitution would leave the call's `(` unmatched.
    ///
    /// A directive inside the argument list works on the same
    /// conditional stack as a top-level one, so an `#if` opened there
    /// may close after the call's `)` and the reverse. C99 6.10.3p11
    /// leaves the case undefined; such directives are processed as if
    /// the invocation were not present. Directive lines never
    /// become argument text; content lines join only while the current
    /// branch is active.
    fn join_invocation(&mut self, first: &str) -> Result<(String, usize), C5Error> {
        let mut buffer = String::from(first);
        let mut consumed = 1usize;
        let mut join = JoinScan::new();
        join.feed(&buffer, self.pp);
        self.join_lines(&mut buffer, &mut consumed, join)?;
        Ok((buffer, consumed))
    }

    /// The count of lines past `self.idx`, from `consumed` on and past
    /// blank ones, at which a line opening with `(` stands.
    fn paren_line(&self, consumed: usize) -> Option<usize> {
        let mut k = consumed;
        while self.idx + k < self.lines.len() && self.lines[self.idx + k].trim().is_empty() {
            k += 1;
        }
        let line = self.lines.get(self.idx + k)?;
        line.trim_start().starts_with('(').then_some(k)
    }

    /// Join to `buffer`, which holds the first `consumed` lines, the
    /// lines an invocation it opens spans, as `join` scans it.
    fn join_lines(
        &mut self,
        buffer: &mut String,
        consumed: &mut usize,
        mut join: JoinScan,
    ) -> Result<(), C5Error> {
        // The scan advances over appended bytes only; re-scanning the
        // grown buffer per joined line is quadratic in the invocation.
        while self.idx + *consumed < self.lines.len() {
            if !join.unclosed() {
                // A function-like macro name at the end of a line with its
                // `(` on a later one is still an invocation (C99 6.10.3:
                // white space, newlines included, may separate them).
                let Some(k) = join
                    .pending_head()
                    .then(|| self.paren_line(*consumed))
                    .flatten()
                else {
                    break;
                };
                for blank in *consumed..k {
                    buffer.push('\n');
                    buffer.push_str(self.lines[self.idx + blank]);
                }
                *consumed = k;
            }
            let cont = self.lines[self.idx + *consumed];
            *consumed += 1;
            let dline = self.presumed + *consumed - 1;
            if let Some(rest) = self.pp.directive_text(cont) {
                let parsed = parse_directive(rest.trim_start(), self.pp.asm_source);
                // `#embed` joins its byte list to the invocation. TODO:
                // `#include`, `#line` and `#pragma` inside an argument
                // list are consumed without effect; their output would
                // have to interleave with the joined expansion.
                if self.active {
                    match &parsed {
                        Directive::Embed(operand) => {
                            let list = self.pp.embed_expansion(operand, self.filename, dline)?;
                            let appended = buffer.len();
                            buffer.push('\n');
                            buffer.push_str(&list);
                            join.feed(&buffer[appended..], self.pp);
                            continue;
                        }
                        Directive::Other if !self.pp.asm_source => {
                            self.unknown(rest.trim_start(), dline);
                        }
                        _ => {}
                    }
                }
                let site = self.site(dline);
                if let Some(next) = self.pp.apply_cond_or_macro_directive(
                    &parsed,
                    self.active,
                    &mut self.cond,
                    dline,
                    site,
                )? {
                    self.active = next;
                }
            } else if self.active {
                let appended = buffer.len();
                buffer.push('\n');
                buffer.push_str(cont);
                join.feed(&buffer[appended..], self.pp);
            }
        }
        Ok(())
    }
}

#[cfg(feature = "zig")]
pub mod aro;
pub(super) mod builtins;
mod cond;
mod directive;
mod embed;
mod expand;
mod include;
mod macro_log;
mod pragma;
mod text;

#[cfg(test)]
mod tests;

use crate::c5::ident::{self, Dollar};
use builtins::is_operator_name;
use directive::{
    CondFrame, Directive, IncludeGuardScan, IncludeKind, apply_elif, apply_else, apply_endif,
    elif_eligible, format_line_marker, header_name, parse_directive,
};
use expand::{JoinScan, Tail};
pub use include::{IncludeOrigin, IncludeRecord, IncludeStatus};
pub use macro_log::MacroDef;
use pragma::{PragmaDirective, parse_pragma_directive};
use text::{Stripped, replace_trigraphs, unfold_and_strip_placed};
