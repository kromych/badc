//! Mach-O spells the C identifier `f` as the symbol `_f`; badc's names carry
//! the C spelling. A Mach-O symbol without the underscore (an asm label
//! `"x"`, a label `x:`) leads with [`RAW`]. The Mach-O writer and readers and
//! assembly's output convert; ELF and PE names are the symbols as written.

use alloc::borrow::Cow;

/// Leads the name of a Mach-O symbol written without the C underscore.
pub(crate) const RAW: char = '\u{1}';

/// How Mach-O spells the symbol `name`.
pub(crate) fn spelling(name: &str) -> Cow<'_, str> {
    match name.strip_prefix(RAW) {
        Some(raw) => Cow::Borrowed(raw),
        None => Cow::Owned(alloc::format!("_{name}")),
    }
}

/// badc's name for the Mach-O symbol `sym`.
pub fn name(sym: &str) -> Cow<'_, str> {
    match sym.strip_prefix('_') {
        Some(c_name) => Cow::Borrowed(c_name),
        None if sym.is_empty() => Cow::Borrowed(sym),
        None => Cow::Owned(alloc::format!("{RAW}{sym}")),
    }
}

/// `text` without the marker, which leaves a raw name as the file spells it.
pub(crate) fn shown(text: &str) -> Cow<'_, str> {
    match text.contains(RAW) {
        true => Cow::Owned(text.replace(RAW, "")),
        false => Cow::Borrowed(text),
    }
}

/// The ELF section badc's objects spell the Apple section `seg,sect` as: one
/// the Mach-O writer lays out itself. Another pair keeps `seg,sect` as its
/// name.
pub(crate) fn standard_section(seg: &str, sect: &str) -> Option<&'static str> {
    match (seg, sect) {
        ("__TEXT", "__text") => Some(".text"),
        ("__TEXT", "__const") => Some(".rodata"),
        ("__DATA" | "__DATA_CONST", "__const") => Some(".data.rel.ro"),
        ("__DATA", "__data") => Some(".data"),
        ("__DATA", "__bss" | "__common") => Some(".bss"),
        _ => None,
    }
}

/// A segment or section name: 1 to 16 bytes, which the load command holds.
fn section_field(f: &str) -> bool {
    (1..=16).contains(&f.len()) && !f.contains(',')
}

/// The segment and section of a section named `seg,sect`.
pub(crate) fn section_pair(name: &str) -> Option<(&str, &str)> {
    let (seg, sect) = name.split_once(',')?;
    (section_field(seg) && section_field(sect)).then_some((seg, sect))
}

/// The section `seg,sect` whose start (`true`) or end ld64's
/// `section$start$seg$sect` / `section$end$seg$sect` names, given badc's name
/// of the symbol. The segment ends at the first `$`.
pub(crate) fn section_bound(name: &str) -> Option<(&str, &str, bool)> {
    let raw = name.strip_prefix(RAW)?;
    let (rest, start) = match raw.strip_prefix("section$start$") {
        Some(rest) => (rest, true),
        None => (raw.strip_prefix("section$end$")?, false),
    };
    let (seg, sect) = rest.split_once('$')?;
    (section_field(seg) && section_field(sect)).then_some((seg, sect, start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_round_trips_through_its_mach_o_spelling() {
        for (sym, internal) in [
            ("_f", "f"),
            ("__f", "_f"),
            ("other", "\u{1}other"),
            ("", ""),
        ] {
            assert_eq!(name(sym), internal);
            if !sym.is_empty() {
                assert_eq!(spelling(internal), sym);
            }
        }
        assert_eq!(shown("undefined `\u{1}other`"), "undefined `other`");
    }

    #[test]
    fn a_section_bound_names_its_segment_and_section() {
        for (sym, bound) in [
            (
                "\u{1}section$start$__DATA$__x",
                Some(("__DATA", "__x", true)),
            ),
            (
                "\u{1}section$end$__TEXT$a$b",
                Some(("__TEXT", "a$b", false)),
            ),
            ("section$start$__DATA$__x", None),
            ("\u{1}section$start$__DATA", None),
            ("\u{1}section$start$__DATA$__seventeen_bytes", None),
        ] {
            assert_eq!(section_bound(sym), bound, "{sym:?}");
        }
        assert_eq!(section_pair("__DATA,__x"), Some(("__DATA", "__x")));
        assert_eq!(section_pair(".data"), None);
        assert_eq!(section_pair("a,b,c"), None);
    }
}
