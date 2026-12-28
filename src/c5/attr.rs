//! The attribute names badc's parser recognizes. The parser and the
//! `__has_attribute` operator read this one table, so the operator reports
//! exactly the GNU attributes the parser applies or accepts.

use crate::badc_codegen::target::{BinaryFormat, Target};

/// What an attribute name does once parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attr {
    Packed,
    Unused,
    Noreturn,
    ReturnsTwice,
    ThreadLocal,
    Dllexport,
    Dllimport,
    Aligned,
    Constructor,
    Destructor,
    AlwaysInline,
    Noinline,
    GnuInline,
    Naked,
    Weak,
    WeakImport,
    Selectany,
    Used,
    NoInstrumentFunction,
    NoStackProtector,
    NoSanitize,
    Uninitialized,
    DesignatedInit,
    TransparentUnion,
    MsAbi,
    SysvAbi,
    Aarch64SvePcs,
    VectorSize,
    Mode,
    Cleanup,
    Section,
    Alias,
    Visibility,
    PatchableFunctionEntry,
    /// `error("message")` / `warning("message")`: a call to the function
    /// left in the emitted code is diagnosed with the message.
    CallDiagnostic,
    /// `nonnull` / `nonnull(N, ...)`: pointer parameters a call must not
    /// pass null to, which `-fsanitize=nonnull-attribute` checks.
    Nonnull,
    /// `returns_nonnull`, which `-fsanitize=returns-nonnull-attribute` checks.
    ReturnsNonnull,
    /// `address_space(N)`: non-generic address space number for DWARF
    /// `DW_AT_address_class`.
    AddressSpace,
    /// `deprecated`, with an optional message.
    Deprecated,
    /// `availability(platform, ...)`, clang's and Darwin GCC's.
    Availability,
    /// clang's `unavailable`, with an optional message: a use is an error.
    Unavailable,
    /// WebAssembly `import_module("m")`: an undefined function's import module.
    ImportModule,
    /// WebAssembly `import_name("f")`: an undefined function's import field.
    ImportName,
    /// WebAssembly `export_name("name")`: a function's export name.
    ExportName,
    /// `fallthrough` on a null statement, the annotation -Wimplicit-fallthrough
    /// takes.
    Fallthrough,
    /// Parsed with its operands and without effect on the code badc emits.
    Accepted,
}

/// Where a name is an attribute: a GNU `__attribute__` (which
/// `__has_attribute` reports), or only a C23 `[[...]]` or `__declspec` one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spelling {
    Gnu,
    Other,
}

use Attr::*;
use Spelling::{Gnu, Other};

const TABLE: &[(&str, Attr, Spelling)] = &[
    ("packed", Packed, Gnu),
    ("unused", Unused, Gnu),
    ("maybe_unused", Unused, Other),
    ("noreturn", Noreturn, Gnu),
    ("thread", ThreadLocal, Other),
    ("dllexport", Dllexport, Gnu),
    ("dllimport", Dllimport, Gnu),
    ("aligned", Aligned, Gnu),
    ("align", Aligned, Other),
    ("constructor", Constructor, Gnu),
    ("destructor", Destructor, Gnu),
    ("always_inline", AlwaysInline, Gnu),
    ("noinline", Noinline, Gnu),
    ("gnu_inline", GnuInline, Gnu),
    ("naked", Naked, Gnu),
    ("weak", Weak, Gnu),
    ("weak_import", WeakImport, Gnu),
    ("selectany", Selectany, Gnu),
    ("used", Used, Gnu),
    ("no_instrument_function", NoInstrumentFunction, Gnu),
    ("no_stack_protector", NoStackProtector, Gnu),
    ("no_sanitize", NoSanitize, Gnu),
    ("uninitialized", Uninitialized, Gnu),
    ("designated_init", DesignatedInit, Gnu),
    ("transparent_union", TransparentUnion, Gnu),
    ("ms_abi", MsAbi, Gnu),
    ("sysv_abi", SysvAbi, Gnu),
    ("aarch64_sve_pcs", Aarch64SvePcs, Gnu),
    ("vector_size", VectorSize, Gnu),
    ("mode", Mode, Gnu),
    ("cleanup", Cleanup, Gnu),
    ("section", Section, Gnu),
    // MSVC's `__declspec(allocate("name"))`: the object's section, as GNU `section`.
    ("allocate", Section, Other),
    ("alias", Alias, Gnu),
    ("visibility", Visibility, Gnu),
    ("patchable_function_entry", PatchableFunctionEntry, Gnu),
    ("deprecated", Deprecated, Gnu),
    ("const", Accepted, Gnu),
    ("pure", Accepted, Gnu),
    ("malloc", Accepted, Gnu),
    ("flatten", Accepted, Gnu),
    ("format", Accepted, Gnu),
    ("format_arg", Accepted, Gnu),
    ("sentinel", Accepted, Gnu),
    ("nonnull", Nonnull, Gnu),
    ("returns_nonnull", ReturnsNonnull, Gnu),
    ("address_space", AddressSpace, Gnu),
    ("import_module", ImportModule, Gnu),
    ("import_name", ImportName, Gnu),
    ("export_name", ExportName, Gnu),
    ("warn_unused_result", Accepted, Gnu),
    ("alloc_size", Accepted, Gnu),
    ("alloc_align", Accepted, Gnu),
    ("assume_aligned", Accepted, Gnu),
    ("cold", Accepted, Gnu),
    ("hot", Accepted, Gnu),
    ("may_alias", Accepted, Gnu),
    ("fallthrough", Fallthrough, Gnu),
    ("nothrow", Accepted, Gnu),
    ("returns_twice", ReturnsTwice, Gnu),
    ("noclone", Accepted, Gnu),
    ("error", CallDiagnostic, Gnu),
    ("warning", CallDiagnostic, Gnu),
    ("unavailable", Unavailable, Gnu),
    ("availability", Availability, Gnu),
    // Validated for its feature names; badc emits every instruction its
    // intrinsic surface carries on x86-64, so it selects nothing further.
    ("target", Accepted, Gnu),
];

fn bare(name: &str) -> &str {
    name.strip_prefix("__")
        .and_then(|n| n.strip_suffix("__"))
        .filter(|n| !n.is_empty())
        .unwrap_or(name)
}

fn lookup(name: &str) -> Option<&'static (&'static str, Attr, Spelling)> {
    let core = bare(name);
    TABLE.iter().find(|(n, ..)| *n == core)
}

/// The canonical spelling and effect of a bare or reserved attribute name.
pub(crate) fn attribute(name: &str) -> Option<(&'static str, Attr)> {
    lookup(name).map(|&(n, a, _)| (n, a))
}

/// The GNU attribute `name` names, which `__has_attribute` reports.
pub(crate) fn gnu_attribute(name: &str) -> Option<Attr> {
    lookup(name).and_then(|&(_, a, s)| (s == Gnu).then_some(a))
}

fn supported(attr: Attr, target: Target) -> bool {
    match attr {
        Dllimport | Dllexport => target.binary_format() == BinaryFormat::Pe,
        NoSanitize => matches!(target, Target::ElfAarch64(_)),
        Availability => target.binary_format() == BinaryFormat::MachO,
        _ => true,
    }
}

pub(crate) fn has_attribute(name: &str, target: Target) -> bool {
    gnu_attribute(name).is_some_and(|a| supported(a, target))
}

/// C23 6.7.13.2: a prefix is part of the attribute token. The parser
/// and `__has_c_attribute` resolve the same qualified names.
pub(crate) fn bracket_attribute(
    prefix: Option<&str>,
    name: &str,
    target: Target,
) -> Option<(&'static str, Attr)> {
    let Some(prefix) = prefix.map(bare) else {
        return match bare(name) {
            "deprecated" | "fallthrough" | "maybe_unused" | "noreturn" => attribute(name),
            "_Noreturn" => Some(("noreturn", Noreturn)),
            "nodiscard" => Some(("nodiscard", Accepted)),
            "unsequenced" => Some(("unsequenced", Accepted)),
            "reproducible" => Some(("reproducible", Accepted)),
            _ => None,
        };
    };
    let &(canonical, attr, Gnu) = lookup(name)? else {
        return None;
    };
    let known = match attr {
        Availability | Unavailable | AddressSpace => prefix == "clang",
        ImportModule | ImportName | ExportName => prefix == "clang" && target.is_wasm(),
        _ => prefix == "gnu" && supported(attr, target),
    };
    known.then_some((canonical, attr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_take_the_reserved_spelling() {
        for (i, (name, ..)) in TABLE.iter().enumerate() {
            assert!(TABLE[..i].iter().all(|(n, ..)| n != name), "{name} twice");
            assert_eq!(attribute(&alloc::format!("__{name}__")), attribute(name));
        }
        assert_eq!(attribute("_packed_"), None);
        assert_eq!(gnu_attribute("maybe_unused"), None);
        assert_eq!(attribute("maybe_unused"), Some(("maybe_unused", Unused)));
    }
}
