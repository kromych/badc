//! Library entry points for object and image emission.

use crate::badc_backend::object;
use crate::{C5Error, NativeEmit, NativeOptions, Program, Target};

pub fn emit_native(program: &Program, target: Target) -> Result<Vec<u8>, C5Error> {
    emit_native_with_options(program, target, NativeOptions::default())
}

/// Variant of [`emit_native`] that accepts user-controllable
/// [`NativeOptions`].
pub fn emit_native_with_options(
    program: &Program,
    target: Target,
    options: NativeOptions,
) -> Result<Vec<u8>, C5Error> {
    emit_native_with_options_owned(program.clone(), target, options)
}

/// [`emit_native_with_options`] taking the program by value.
pub fn emit_native_with_options_owned(
    program: Program,
    target: Target,
    options: NativeOptions,
) -> Result<Vec<u8>, C5Error> {
    emit_native_with_options_named(program, target, options, None)
}

/// Variant of [`emit_native_with_options`] that records the shared
/// library's own name in the image (PE export-directory Name, Mach-O
/// `LC_ID_DYLIB` install name) so a consumer linking against it by name
/// references the file it loads at runtime. Discards the lowering's
/// diagnostics; see [`emit_native_reporting`].
pub fn emit_native_with_options_named(
    program: Program,
    target: Target,
    options: NativeOptions,
    shared_lib_name: Option<&str>,
) -> Result<Vec<u8>, C5Error> {
    emit_native_reporting(program, target, options, shared_lib_name).map(|e| {
        crate::badc_codegen::print_ssa_dump(&e.ssa_dump);
        e.image
    })
}

/// [`emit_native_with_options_owned`] handing the lowering's
/// diagnostics to the caller, which prints them at the level each
/// resolved to. The entries returning the bytes alone drop them: a
/// caller that supplied no `NativeOptions::diag` has nothing to say
/// about them.
pub fn emit_native_reporting(
    program: Program,
    target: Target,
    options: NativeOptions,
    shared_lib_name: Option<&str>,
) -> Result<NativeEmit, C5Error> {
    object::emit_native_reporting(
        program,
        target,
        options,
        shared_lib_name,
        #[cfg(all(feature = "linker", feature = "target-wasm"))]
        Some(&crate::runtime::BundledRuntime),
        #[cfg(not(all(feature = "linker", feature = "target-wasm")))]
        None,
    )
}
