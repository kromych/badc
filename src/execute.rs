//! In-process entry points. Supply the bundled runtime unless the caller
//! has already chosen the sources for the run.

#[cfg(any(feature = "std", test))]
use crate::StdHost;
use crate::badc_backend::jit;
use crate::badc_codegen::diag::Diagnostic;
use crate::{C5Error, Host, JitModule, NativeOptions, Program, Vm, VmDebugger};
#[cfg(feature = "linker")]
use crate::{CompileOptions, JitProcess, OnDemandSources, Target};
use alloc::string::String;

/// Compile, lower, and run `program` in-process. Returns the exit
/// code as it would appear from a child process. `args` becomes the
/// hosted program's argv. Discards what the lowering reports; a
/// caller with a diagnostic configuration passes a reporter to
/// [`jit_run_with_options`].
pub fn jit_run(program: &Program, args: &[String]) -> Result<i32, C5Error> {
    jit_run_with_options(program, args, NativeOptions::default(), &mut |_| {})
}

/// Variant of [`jit_run`] that accepts user-controllable
/// [`NativeOptions`]. `optimize` runs the SSA optimization passes
/// before lowering (the same passes the native `-O` path uses, since
/// both share `x86_64::lower` / `aarch64::lower`); the other knobs
/// control `OutputKind`, DWARF emission, and so on.
///
/// `report` takes each diagnostic the lowering produced, before the
/// image runs: the image may call `exit`, which ends the process, so
/// a report cannot ride the return value. A row the command line
/// raised to an error fails the lowering instead.
pub fn jit_run_with_options(
    program: &Program,
    args: &[String],
    options: NativeOptions,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<i32, C5Error> {
    #[cfg(feature = "linker")]
    let sources = OnDemandSources::new(
        Target::host(),
        CompileOptions::default().with_optimize(options.optimize),
    );
    jit::run(
        program,
        args,
        options,
        #[cfg(feature = "linker")]
        &sources,
        report,
    )
}

/// [`jit_run_with_options`] joining `sources` as a native link joins them.
#[cfg(feature = "linker")]
pub fn jit_run_with_sources(
    program: &Program,
    args: &[String],
    options: NativeOptions,
    sources: &OnDemandSources,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<i32, C5Error> {
    jit::run(program, args, options, sources, report)
}

/// Map `program` into this process for the host and run its constructors,
/// without running `main`; `report` takes each diagnostic the lowering
/// produced. A program without `main` is compiled with
/// `CompileOptions::with_no_entry_point`.
pub fn jit_load(
    program: &Program,
    options: NativeOptions,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<JitModule, C5Error> {
    #[cfg(feature = "linker")]
    let sources = OnDemandSources::new(
        Target::host(),
        CompileOptions::default().with_optimize(options.optimize),
    );
    jit::jit_load(
        program,
        options,
        #[cfg(feature = "linker")]
        &sources,
        report,
    )
}

/// Map `program` into this process for the host to own it, joining
/// `sources` as a native link joins them; `report` takes each diagnostic
/// the lowering produced.
#[cfg(feature = "linker")]
pub fn jit_load_process(
    program: &Program,
    options: NativeOptions,
    sources: &OnDemandSources,
    report: &mut dyn FnMut(&Diagnostic),
) -> Result<JitProcess, C5Error> {
    jit::jit_load_process(program, options, sources, report)
}

/// `Vm::new` is only available with the `std` feature; it picks the
/// `StdHost` adapter as the default. In `no_std`, callers must use
/// [`Vm::with_host`] and supply their own host.
#[cfg(any(feature = "std", test))]
impl Vm<StdHost> {
    /// Construct a `Vm` with the default (std-backed) host. Trace is
    /// off by default -- chain [`Vm::with_trace`] to opt in.
    pub fn new(program: Program) -> Self {
        Self::with_host(program, StdHost::default())
    }
}

impl<H: Host> Vm<H> {
    /// Construct a `Vm` with an explicit `Host`. Required in `no_std`
    /// where there's no default; convenient in `std` for tests that
    /// want to stub IO. Trace defaults to off.
    /// The target's on-demand sources join as [`Vm::with_sources`] joins them.
    pub fn with_host(program: Program, host: H) -> Self {
        #[cfg(feature = "linker")]
        let sources = OnDemandSources::new(program.target, CompileOptions::default());
        Self::with_runtime(
            program,
            host,
            #[cfg(feature = "linker")]
            &sources,
        )
    }

    /// [`Vm::with_host`] joining `sources` as a native link joins them, for
    /// the names the interpreter's own library does not supply.
    #[cfg(feature = "linker")]
    pub fn with_sources(program: Program, host: H, sources: &OnDemandSources) -> Self {
        Self::with_runtime(program, host, sources)
    }
}

#[cfg(any(feature = "std", test))]
impl VmDebugger<StdHost> {
    pub fn new(program: Program) -> Self {
        Self::with_host(program, StdHost::default())
    }
}

impl<H: Host> VmDebugger<H> {
    /// As [`Vm::with_host`].
    pub fn with_host(program: Program, host: H) -> Self {
        #[cfg(feature = "linker")]
        let sources = OnDemandSources::new(program.target, CompileOptions::default());
        Self::with_runtime(
            program,
            host,
            #[cfg(feature = "linker")]
            &sources,
        )
    }

    /// As [`Vm::with_sources`].
    #[cfg(feature = "linker")]
    pub fn with_sources(program: Program, host: H, sources: &OnDemandSources) -> Self {
        Self::with_runtime(program, host, sources)
    }
}
