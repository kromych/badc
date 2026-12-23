//! Bindings the bundled C headers declare for each target.

use crate::c5::headers;
use crate::c5::linker::target_libc::{HeaderBindings, TargetCLibrary};
use crate::c5::preprocessor::Preprocessor;
use crate::c5::program::DylibSpec;
use crate::c5::target::Target;

struct BundledHeaders;

impl HeaderBindings for BundledHeaders {
    fn candidates(&self, name: &str) -> (&'static [&'static str], &'static [&'static str]) {
        (
            headers::headers_declaring(name),
            headers::headers_binding_symbol(name),
        )
    }

    fn libraries(&self, target: Target, header: &str) -> Option<Vec<DylibSpec>> {
        let source = format!("#define _GNU_SOURCE 1\n#include <{header}>\n");
        let mut pp = Preprocessor::new(target.id_str(), target, "0");
        pp.process(&source).ok()?;
        Some(pp.dylibs)
    }
}

impl TargetCLibrary {
    pub fn new(target: Target) -> Self {
        Self::with_headers(target, &BundledHeaders)
    }
}

/// Every `(soname, symbol)` the bundled headers bind for `target`, in
/// sorted order. The link's description of the target's libraries: the
/// symbol-version manifest under `libc/versions/` is keyed by it, and
/// `--dump-bindings` prints it.
pub fn library_bindings(target: Target) -> alloc::vec::Vec<(String, String)> {
    let mut out = alloc::vec::Vec::new();
    for (name, _, _) in headers::embedded_headers() {
        let Some(libraries) = BundledHeaders.libraries(target, name) else {
            continue;
        };
        for spec in &libraries {
            for b in &spec.bindings {
                out.push((spec.path.clone(), b.real_symbol.clone()));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The target's C library as a walk over every bundled header finds it.
pub(crate) fn full_set(target: Target) -> TargetCLibrary {
    let mut lib = TargetCLibrary::new(target);
    for (name, _, _) in headers::embedded_headers() {
        lib.scan(name);
    }
    lib
}

/// `libc/bindings/<target>.txt`, which `--dump-c-library` prints: every
/// name the target's C library exports as the bundled headers describe it,
/// the set [`TargetCLibrary::admit`] answers from. A `[<dylib> <path>]` line
/// opens each library; a row states a name, the symbol the library exports
/// it under, and `data` for an object. A name two libraries export is
/// listed under the first, which a link admits it from.
pub fn c_library_table(target: Target) -> String {
    let lib = full_set(target);
    lib.table()
}
