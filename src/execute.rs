//! In-process entry points. Supply the bundled runtime unless the caller
//! has already chosen the sources for the run.

use crate::badc_backend::jit;
use crate::badc_codegen::diag::Diagnostic;
use crate::{C5Error, JitModule, NativeOptions, Program, Target};
#[cfg(feature = "linker")]
use crate::{CompileOptions, JitProcess, OnDemandSources};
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
        Some(&sources),
        #[cfg(not(feature = "linker"))]
        None,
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
    jit::run(program, args, options, Some(sources), report)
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
        Some(&sources),
        #[cfg(not(feature = "linker"))]
        None,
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

/// Select the same library members for the interpreter as for a native link.
pub struct BundledRuntime;

impl crate::badc_backend::vm::DefaultRuntime for BundledRuntime {
    fn with_sources<T>(
        target: Target,
        run: impl FnOnce(crate::badc_backend::RunSources<'_>) -> T,
    ) -> T {
        #[cfg(feature = "linker")]
        {
            run(Some(&OnDemandSources::new(
                target,
                CompileOptions::default(),
            )))
        }
        #[cfg(not(feature = "linker"))]
        {
            let _ = target;
            run(None)
        }
    }
}

/// Interpreter using the bundled runtime by default.
pub type Vm<H> = crate::badc_backend::vm::Vm<H, BundledRuntime>;

/// Interpreter debugger using the bundled runtime by default.
pub type VmDebugger<H> = crate::badc_backend::vm::VmDebugger<H, BundledRuntime>;
