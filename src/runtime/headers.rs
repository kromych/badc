//! Bindings the bundled C headers declare for each target.

use alloc::collections::BTreeSet;

use crate::badc_backend::linker::target_libc::{HeaderBindings, TargetCLibrary as Library};
use crate::badc_codegen::program::DylibSpec;
use crate::badc_codegen::target::Target;
use crate::c5::headers;
use crate::c5::preprocessor::Preprocessor;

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

/// Target library backed by the headers shipped with the compiler.
pub struct TargetCLibrary(pub(crate) Library);

impl core::ops::Deref for TargetCLibrary {
    type Target = Library;

    fn deref(&self) -> &Library {
        &self.0
    }
}

impl core::ops::DerefMut for TargetCLibrary {
    fn deref_mut(&mut self) -> &mut Library {
        &mut self.0
    }
}

impl TargetCLibrary {
    pub fn new(target: Target) -> Self {
        Self(Library::with_headers(target, &BundledHeaders))
    }

    /// A unit defining each of `names` the library exports as data,
    /// with the type its header declares -- the size of a copy of the
    /// library's object, which the header's data binding makes the image
    /// take -- aligned as the type and the manifest's placement require.
    /// `None` when no name is such an object; one no header declares takes
    /// the shape the manifest records. The type is taken while the name
    /// still denotes the declaration, or the macro a header puts in its
    /// place.
    pub fn copy_definitions(&self, names: &BTreeSet<String>) -> Option<String> {
        let copies: Vec<_> = names
            .iter()
            .filter_map(|name| self.data_binding(name).map(|binding| (name, binding)))
            .collect();
        if copies.is_empty() {
            return None;
        }
        let headers: BTreeSet<_> = copies.iter().map(|&(_, (header, _))| header).collect();
        let mut src = String::from("#define _GNU_SOURCE 1\n");
        for header in headers {
            src += &format!("#include <{header}>\n");
        }
        for (k, (name, (_, align))) in copies.into_iter().enumerate() {
            src += &format!(
                "typedef __typeof__({name}) __badc_copy_{k};\n#undef {name}\n\
                 _Alignas({align}) _Alignas(__badc_copy_{k}) __badc_copy_{k} {name};\n"
            );
        }
        Some(src)
    }
}

/// Every `(soname, symbol)` the bundled headers bind for `target`, in
/// sorted order. The link's description of the target's libraries: the
/// symbol-version manifest under `src/badc_backend/versions/` is keyed by it, and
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

/// `src/badc_codegen/bindings/<target>.txt`, which `--dump-c-library` prints: every
/// name the target's C library exports as the bundled headers describe it,
/// the set [`Library::admit`] answers from. A `[<dylib> <path>]` line
/// opens each library; a row states a name, the symbol the library exports
/// it under, and `data` for an object. A name two libraries export is
/// listed under the first, which a link admits it from.
pub fn c_library_table(target: Target) -> String {
    let lib = full_set(target);
    lib.table()
}
