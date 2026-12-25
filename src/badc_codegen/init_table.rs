//! The sections that list functions to run at the start and at the end of a
//! program.

use alloc::string::{String, ToString};

/// The startup table a constructor-table section's entries join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitTable {
    /// `.init_array[.NNNNN]` / `.ctors`: lower priority first, `None` last.
    Init(Option<u32>),
    /// `.fini_array[.NNNNN]` / `.dtors`, run in reverse.
    Fini(Option<u32>),
    /// The C runtime's `.CRT$X<t><suffix>`, holding `<t><suffix>`: every
    /// unit's entries are ordered by it, as link.exe orders a grouped
    /// section's contributions, and each table runs forward.
    Crt(String),
}

/// The table of an `.init_array` / `.fini_array` section, its
/// `.NNNNN` priority variants and the C runtime's tables. `None` for any
/// other name, including the `.rela.*` companions. A non-numeric or
/// out-of-range suffix is treated as the bare (unprioritized) form.
pub(crate) fn init_table(name: &str) -> Option<InitTable> {
    if let Some(table) = crt_init_table(name) {
        return Some(table);
    }
    let (table, rest): (fn(Option<u32>) -> InitTable, _) =
        if let Some(r) = name.strip_prefix(".init_array") {
            (InitTable::Init, r)
        } else {
            (InitTable::Fini, name.strip_prefix(".fini_array")?)
        };
    if rest.is_empty() {
        return Some(table(None));
    }
    let digits = rest.strip_prefix('.')?;
    match digits.parse::<u32>() {
        Ok(p) if p <= 65535 => Some(table(Some(p))),
        _ => Some(table(None)),
    }
}

/// The C runtime's tables the image calls: its C initializers
/// (`.CRT$XI*`), constructors (`.CRT$XC*`), pre-terminators (`.CRT$XP*`),
/// terminators (`.CRT$XT*`) and TLS callbacks (`.CRT$XL*`).
pub(crate) fn crt_init_table(name: &str) -> Option<InitTable> {
    let rest = name.strip_prefix(".CRT$X")?;
    matches!(rest.as_bytes().first()?, b'I' | b'C' | b'P' | b'T' | b'L')
        .then(|| InitTable::Crt(rest.to_string()))
}
