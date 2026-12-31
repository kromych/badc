//! badc -- compilers for C, C3, Fortran, Hare, Modula-2, Rust, and Zig that
//! share an SSA optimizer, an assembler, a linker, an in-process JIT, and
//! an SSA interpreter. The code generators write ELF, PE32+, and Mach-O
//! images for x86-64 and ARM64 and WebAssembly modules for 32- and 64-bit
//! targets, freestanding or with WASI Preview 1. The `full` feature includes
//! the C frontend and all targets. Enable `c3`, `fortran`, `hare`, `modula2`,
//! `rust`, or `zig` for the other frontends.
//!
//! For C, `Compiler::new(source).compile()` returns a [`Program`].
//! [`emit_native`] / [`emit_native_with_options`] lower it to bytes
//! you can write to disk; [`jit_run`] / [`jit_run_with_options`]
//! load and execute it in-process; `Vm::new(program).run()` ([`Vm`])
//! interprets the pre-lifted SSA functions under a
//! pointer-tracking runtime. [`NativeOptions::with_optimize`]
//! runs the SSA optimizer under the native and JIT paths.
//!
//! ## no_std
//!
//! Build the library with `--no-default-features` to drop `std`. In
//! that mode the [`StdHost`] adapter -- file IO, env vars, real
//! stdin/stdout -- goes with it; consumers wire up their own [`Host`]
//! and construct the VM with `Vm::with_host(program, my_host)`.
//! Everything else -- lexer, compiler, VM dispatch, pointer tracking,
//! mprotect, optimizer -- runs on `extern crate alloc`.

// The host test harness uses std even when the library under test has
// no host services enabled. Keep feature selection independent of the
// test harness's prelude.
#![cfg_attr(not(any(feature = "std", test)), no_std)]
// A build without a feature of `full` gates out the users of code it
// still compiles: the writers' support without `native-emit`, the link's
// without `linker`, the emitter for the other architecture without its
// `target-*`. Those are deliberate slim builds, so they allow the dead
// code rather than gate each item; the `full` build keeps the lint.
#![cfg_attr(not(feature = "full"), allow(dead_code))]
// `+` and `-` at the start of a doc-comment line are heavy-use
// markdown bullets in this codebase's narrative comments
// (declarator / parser shapes, ABI option-bit lists). Rust 1.95
// started flagging them as "list item without indentation" /
// "overindented". The intent is paragraphs, not lists; silencing
// the lint at the crate root is less invasive than rewriting
// every comment.
#![allow(clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]

extern crate alloc;

#[cfg(not(test))]
use ::badc_codegen::compiler_version;
/// GNU C dialect version claimed under `--gnu`: the preprocessor
/// derives `__GNUC__` / `__GNUC_MINOR__` / `__GNUC_PATCHLEVEL__`
/// and `__VERSION__` from it, and [`VERSION_LINE`] states it, so
/// the claim cannot drift between the macros and the banner. See
/// `Preprocessor::enable_gnu` for what backs the value and what
/// bounds it.
pub const GNU_COMPAT_VERSION: &str = compiler_version!(gnu);

/// One-line compiler identification: name, release version, the
/// gcc-compatibility statement, and the commit the compiler was
/// built from where its source named one, in the family style of
/// `gcc (GCC) 14.2.0` / `clang version 19.0.0`. This is the first
/// line of `--version`, so a build that keeps `head -n1` of
/// `$(CC) --version` as its compiler's name in what it produces
/// records which compiler build produced it, not merely which release.
///
/// This is deliberately not [`OUTPUT_MARKER`]. The commit belongs
/// in what identifies the compiler to a person or a build system;
/// it must not reach emitted objects, whose bytes have to be a
/// function of the source, flags and target alone.
#[cfg(badc_git_commit)]
pub const VERSION_LINE: &str = compiler_version!(line, ", git ", env!("BADC_GIT_ID"));

/// As above, for a build whose source named no commit.
#[cfg(not(badc_git_commit))]
pub const VERSION_LINE: &str = compiler_version!(line);

/// Compiler identification reported by `--version`:
/// [`VERSION_LINE`] followed by the git commit / branch / remote
/// captured by `build.rs` at the time badc itself was built, so
/// the human invoking the tool can see exactly which checkout it
/// came from.
///
/// The git tail is NOT baked into emitted binaries: the fields
/// vary with the build environment (a git checkout yields a hash;
/// an exported tree yields `unknown`) and change on every commit,
/// which would make the compiler's output depend on where badc
/// was built. Output carries the reproducible [`OUTPUT_MARKER`]
/// instead.
#[cfg(badc_git)]
pub const BUILD_INFO: &str = concat!(
    compiler_version!(line, ", git ", env!("BADC_GIT_ID")),
    "\n        commit ",
    env!("BADC_GIT_COMMIT"),
    "\n        branch ",
    env!("BADC_GIT_BRANCH"),
    "\n        remote ",
    env!("BADC_GIT_REMOTE")
);

/// Built outside a checkout -- an exported tree, a crates.io
/// package -- so there is no provenance to report and the
/// identification is the version line alone.
#[cfg(not(badc_git))]
pub const BUILD_INFO: &str = VERSION_LINE;

/// Compiler-identification marker carried by every emitted
/// binary: appended to the code-section tail of final images so a
/// `strings` scan reveals the producer, and stored as the
/// `.comment` section of relocatable ELF objects, where a producer
/// records its version.
///
/// The marker is the release version only, never the git commit /
/// branch / remote -- so it is not [`VERSION_LINE`], which does
/// name the commit. The compiler's output must be reproducible:
/// the same source, flags, and target must yield identical bytes
/// regardless of where or from which checkout badc was built, and
/// the git fields vary with exactly that.
pub use badc_codegen::OUTPUT_MARKER;

// White-box tests exercise the optimizer, VM and object writers with real
// frontend programs. Production and CLI tests use the Cargo dependencies.
#[cfg(test)]
#[path = "badc_backend/mod.rs"]
mod backend;
#[cfg(not(test))]
use ::badc_backend::badc_backend as backend;
#[cfg(not(test))]
pub use ::badc_codegen::{badc_codegen, hash, math};

pub mod lz;

pub mod badc_backend {
    pub use crate::backend::*;
    pub use crate::execute::{Vm, VmDebugger};
    pub use crate::lz;
    #[cfg(feature = "linker")]
    pub use crate::runtime::TargetCLibrary;

    /// Run the linker driver with this compiler's version and provenance.
    #[cfg(feature = "linker")]
    pub fn run_ld(args: &[alloc::string::String]) -> i32 {
        crate::backend::run_ld(args, crate::BUILD_INFO)
    }
}
#[cfg(test)]
pub mod badc_codegen;
#[cfg(feature = "c3")]
pub mod c3;
pub mod c5;
mod depth;
mod translation_time;
pub use depth::fit_expr_depth_to_stack;
#[cfg(feature = "native-emit")]
mod emit;
mod execute;
#[cfg(feature = "fortran")]
pub mod fortran;
#[cfg(test)]
mod function_body_tests;
#[cfg(feature = "hare")]
pub mod hare;
#[cfg(test)]
#[path = "badc_codegen/hash/mod.rs"]
pub mod hash;
#[cfg(feature = "modula2")]
pub mod m2;
#[cfg(test)]
#[path = "badc_codegen/math/mod.rs"]
pub mod math;
#[cfg(feature = "linker")]
mod runtime;
#[cfg(feature = "rust")]
pub mod rust;
#[cfg(feature = "zig")]
pub mod zig;

pub use badc_backend::*;
pub use badc_codegen::asm::{AssemblerOptions, assemble};
#[cfg(feature = "std")]
pub use badc_codegen::use_jobserver;
pub use badc_codegen::{
    Aarch64ExtError, Aarch64Features, AllocationStats, AutoInclude, BinaryFormat, BuildId, C5Error,
    CExport, CodeModel, DEFAULT_SSP_BUFFER_SIZE, DylibLoad, ElfClass, ElfImageOptions, ExecForm,
    FixedReg, FixedRegs, GuardSeg, GuardSymbol, Hardening, IndirectBranch, LentThreads,
    MachOImageOptions, NativeOptions, OutputKind, PatchableEntry, PeImageOptions, Profiling,
    Program, SYSV_TLS_GUARD_OFFSET, StackGuard, StackProtect, StackProtector, StructDef,
    StructField, SymVisibility, Target, VariableInfo, X86ExtOption, X86Features, allocation_stats,
    diag, fixed_register, mach_o_symbol_name, set_backend_threads, set_thread_budget,
    set_worker_stack, stack_guard_sysreg,
};
#[cfg(feature = "linker")]
pub use badc_codegen::{Binding, DylibSpec, Linkage, Subsystem};
pub use c5::{
    AUTO_VAR_INIT_PATTERN_BYTE, AutoVarInit, CStd, CompileOptions, Compiler, FpContract,
    IncludeOrigin, IncludeRecord, IncludeStatus, InlineStringOps, LaxVectors, PredefinedKind,
    PredefinedSymbol, Preprocessed, Sanitize, SanitizerCheck, TargetSet, dep_escape,
    dep_prerequisites, dep_render, embedded_headers, predefined_symbols, source_text,
};
#[cfg(feature = "native-emit")]
pub use emit::{
    emit_native, emit_native_reporting, emit_native_with_options, emit_native_with_options_owned,
};
pub use execute::{jit_load, jit_run, jit_run_with_options};
#[cfg(feature = "linker")]
pub use execute::{jit_load_process, jit_run_with_sources};
#[cfg(feature = "linker")]
pub use runtime::*;
