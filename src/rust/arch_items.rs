//! The modules of `core::arch` have thousands of functions. A compilation reads the ones that its
//! program names, and what these need.

use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::{HashMap, HashSet};

/// Whether a module leaves out an unused function or constant with this name. The names of NEON
/// begin with `v` and end with the type of the lanes.
pub(super) fn can_leave_out(name: &str) -> bool {
    let is_neon = || name.starts_with('v') && name.ends_with(|c: char| c.is_ascii_digit());
    name.starts_with('_') || is_neon()
}

fn is_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The name of the function or the constant that `item` declares.
fn declared(item: &str) -> Option<&str> {
    let line = item.lines().find(|line| line.starts_with("pub "))?;
    let line = line["pub ".len()..].trim_start_matches("unsafe ");
    let name = line
        .strip_prefix("fn ")
        .or_else(|| line.strip_prefix("const "))?;
    name.split(|c| !is_part(c)).next()
}

/// The items of the module `text` that a program with `names` needs, on their lines. A blank line
/// ends an item.
pub(super) fn needed(text: &str, names: &HashSet<String>) -> String {
    let items: Vec<&str> = text.split("\n\n").collect();
    let (mut unused, mut pending) = (HashMap::default(), Vec::new());
    let mut is_needed = alloc::vec![false; items.len()];
    for (i, item) in items.iter().enumerate() {
        match declared(item).filter(|name| can_leave_out(name)) {
            Some(name) if !names.contains(name) => {
                unused.insert(name, i);
            }
            _ => {
                is_needed[i] = true;
                pending.push(i);
            }
        }
    }
    while let Some(i) = pending.pop() {
        for word in items[i].split(|c| !is_part(c)) {
            if let Some(k) = unused.remove(word) {
                is_needed[k] = true;
                pending.push(k);
            }
        }
    }
    let mut kept = String::with_capacity(text.len() / 8);
    for (item, is_needed) in items.iter().zip(is_needed) {
        match is_needed {
            true => kept.push_str(item),
            false => kept.extend(item.chars().filter(|&c| c == '\n')),
        }
        kept.push_str("\n\n");
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = "use crate::fmt;

macro_rules! vectors { ($($name:ident)*) => { $(
    pub struct $name;
)* } }

pub const _MM_MASK: u32 = 1;

#[target_feature(enable = \"sse\")]
pub fn _mm_first(a: f32) -> f32 {
    _mm_second(a)
}

pub unsafe fn _mm_second<const N: i32>(a: f32) -> f32;

pub fn vaddq_u8() {}

pub fn other() {}
";

    fn names(text: &str) -> Vec<&str> {
        text.split("\n\n").filter_map(declared).collect()
    }

    #[test]
    fn a_module_has_what_the_program_names_and_what_that_needs() {
        let of = |names: &[&str]| {
            let names = names.iter().map(|&n| String::from(n)).collect();
            needed(MODULE, &names)
        };
        assert_eq!(names(&of(&[])), ["other"]);
        assert_eq!(names(&of(&["_mm_second"])), ["_mm_second", "other"]);
        let first = of(&["_mm_first", "vaddq_u8"]);
        assert_eq!(
            names(&first),
            ["_mm_first", "_mm_second", "vaddq_u8", "other"]
        );
        assert!(first.starts_with("use crate::fmt;\n\nmacro_rules!"));
        assert!(of(&["_MM_MASK"]).contains("pub const _MM_MASK"));
        // What is there keeps its line.
        let line = |text: &str| text.lines().position(|line| line.contains("vaddq_u8"));
        assert_eq!(line(&first), line(MODULE));
    }
}
