//! Names that the compiler makes.
//!
//! They contain `$`, which the lexer accepts in no identifier, so a source text cannot use them.

use alloc::format;
use alloc::string::String;

/// The mark of a name that the compiler makes.
pub const MARK: char = '$';

/// A name that differs from all others: the written one with a number.
pub fn unique(written: &str, number: u32) -> String {
    format!("{written}{MARK}{number}")
}

/// The name in the source text of the result of `unique`. Items have only written names.
pub fn written(name: &str) -> &str {
    match name.rsplit_once(MARK) {
        Some((written, _)) if !written.is_empty() => written,
        _ => name,
    }
}

/// The path to the item that a single name stands for if it is not a local.
pub fn item_path(path: &[String]) -> Option<[String; 1]> {
    let [name] = path else {
        return None;
    };
    let item = written(name);
    (item != name).then(|| [item.into()])
}

/// Whether the source text has the name, perhaps without its number.
pub fn is_written(name: &str) -> bool {
    !name.starts_with(MARK)
}
