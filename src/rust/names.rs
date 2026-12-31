//! Names that the compiler makes.
//!
//! They contain `$`, which the lexer accepts in no identifier, so a source text cannot use them.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The mark of a name that the compiler makes.
pub const MARK: char = '$';

/// The first segment of a path that starts at the root of its crate, as all absolute paths and
/// those of imports do in the edition 2015. The crates have names there, too.
pub const ROOT: &str = "$/";

/// The first segment of a path that starts at the root of the crate `key`, as `$crate` in a
/// macro of that crate does. The crate with the path need not have a name for it.
pub fn crate_root(key: &str) -> String {
    format!("{MARK}:{key}")
}

/// The crate for which `crate_root` made the segment.
pub fn crate_key(segment: &str) -> Option<&str> {
    segment.strip_prefix("$:")
}

/// The first segment of a path into the library that the compiler makes. What the source calls
/// `core` does not matter for it, and it reaches what a program must not use.
pub const LIBRARY: &str = "$.";

pub fn library(path: &[&str]) -> Vec<String> {
    let segments = [LIBRARY].into_iter().chain(path.iter().copied());
    segments.map(String::from).collect()
}

/// Whether the first segment of a path means the same wherever the path is.
pub fn is_path_root(name: &str) -> bool {
    matches!(
        name,
        "" | "crate" | "self" | "super" | "Self" | ROOT | LIBRARY
    ) || crate_key(name).is_some()
}

/// A path as the source text has it.
pub fn path(segs: &[String]) -> String {
    let [first, rest @ ..] = segs else {
        return String::new();
    };
    let first = match first.as_str() {
        ROOT => "",
        LIBRARY => "core",
        first => crate_key(first).unwrap_or(first),
    };
    let rest = rest.iter().map(String::as_str);
    let segs: Vec<&str> = core::iter::once(first).chain(rest).collect();
    segs.join("::")
}

/// A name that differs from all others: the written one with a number.
pub fn unique(written: &str, number: u32) -> String {
    format!("{written}{MARK}{number}")
}

/// The name of an item where a local with the written name is in scope that it does not mean.
pub fn item(written: &str) -> String {
    format!("{written}{MARK}")
}

/// Whether `item` made the name.
pub fn is_item(name: &str) -> bool {
    name.len() > 1 && name.ends_with(MARK)
}

/// The name in the source text of the result of `unique` or `item`.
pub fn written(name: &str) -> &str {
    match name.rsplit_once(MARK) {
        Some((written, _)) if !written.is_empty() => written,
        _ => name,
    }
}

/// The name of a private item of the bundled library that is written `text` there. No other
/// source text can have it.
pub fn hidden(text: &str) -> Option<String> {
    let name = text.strip_prefix("__")?;
    Some(format!("{MARK}{name}"))
}

/// The text for which `hidden` gives `name`, or `name` itself.
pub fn spelled(name: &str) -> Cow<'_, str> {
    match name.strip_prefix(MARK) {
        Some(rest) => Cow::Owned(format!("__{rest}")),
        None => Cow::Borrowed(name),
    }
}

/// Whether the compiler made the whole name and not only added a number to a written one.
pub fn is_made(name: &str) -> bool {
    name.starts_with(MARK)
}
