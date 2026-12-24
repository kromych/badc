//! The warning options other compilers define. A diagnostic pragma naming
//! one that badc does not implement asks for nothing badc reports; a name
//! no compiler defines is a misspelling.

use super::foreign_names::NAMES;

/// gcc defines the option.
pub(super) const GCC: u8 = 1;
/// clang defines the option.
pub(super) const CLANG: u8 = 2;

/// Whether gcc or clang defines the warning option `-W<name>`, as a
/// diagnostic pragma matches it: the whole name, or a name ending in `=`
/// followed by any value.
pub fn defined_elsewhere(name: &str) -> bool {
    let find = |key: &str| NAMES.binary_search_by(|(n, _)| n.cmp(&key)).is_ok();
    find(name) || name.find('=').is_some_and(|eq| find(&name[..=eq]))
}

/// The slot of the warning option `name` in the gcc and clang table.
#[cfg(feature = "zig")]
pub(crate) fn foreign_warning_slot(name: &str) -> Option<u16> {
    let at = NAMES.binary_search_by(|(n, _)| n.cmp(&name));
    at.ok().map(|i| i as u16)
}

/// [`foreign_warning_slot`] at compile time, where a name the table does
/// not hold fails the build.
#[cfg(feature = "zig")]
pub(crate) const fn foreign_warning_slot_of(name: &[u8]) -> u16 {
    let (mut lo, mut hi) = (0, NAMES.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        match compare(NAMES[mid].0.as_bytes(), name) {
            core::cmp::Ordering::Less => lo = mid + 1,
            core::cmp::Ordering::Greater => hi = mid,
            core::cmp::Ordering::Equal => return mid as u16,
        }
    }
    panic!("not a gcc or clang warning option")
}

#[cfg(feature = "zig")]
const fn compare(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if a[i] != b[i] {
            return if a[i] < b[i] {
                core::cmp::Ordering::Less
            } else {
                core::cmp::Ordering::Greater
            };
        }
        i += 1;
    }
    if a.len() < b.len() {
        core::cmp::Ordering::Less
    } else if a.len() > b.len() {
        core::cmp::Ordering::Greater
    } else {
        core::cmp::Ordering::Equal
    }
}
