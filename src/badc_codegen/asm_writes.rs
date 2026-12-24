//! The registers an asm block writes, for a language whose asm blocks leave
//! the clobbers to the compiler.

use alloc::vec::Vec;

use super::{aarch64, clobber_registers, x86_64};
use crate::badc_codegen::target::Target;

/// The `(gpr, fpr)` masks of the registers an extended-asm template may write:
/// each register it names and each one its instructions write implicitly, less
/// the stack and frame pointers. An asm block whose clobbers the language infers
/// takes these.
pub(crate) fn asm_template_writes(target: Target, template: &[u8]) -> (u32, u32) {
    use crate::badc_codegen::asm::{AsmComments, strip_asm_comments};
    let a64 = target.is_aarch64();
    let raw = alloc::string::String::from_utf8_lossy(template);
    let syntax = if a64 {
        AsmComments::A64
    } else {
        AsmComments::X86
    };
    let stripped = strip_asm_comments(&raw, syntax);
    let text = stripped.as_deref().unwrap_or(&raw);
    let kept = if a64 {
        !(1 << 29 | 1 << 31)
    } else {
        !(1 << 4 | 1 << 5)
    };
    let (mut gpr, mut fpr) = (0, 0);
    let mut rep = false;
    for stmt in text.split(['\n', ';']) {
        let (mut mnem, mut rest) = split_word(stmt);
        while mnem.ends_with(':') {
            (mnem, rest) = split_word(rest);
        }
        let mut lower = mnem.to_ascii_lowercase();
        while !a64 && let Some(repeats) = x86_64::asm::prefix_kind(&lower) {
            rep |= repeats;
            (mnem, rest) = split_word(rest);
            lower = mnem.to_ascii_lowercase();
        }
        if lower.is_empty() || lower.starts_with('.') {
            continue;
        }
        let (g, f) = if a64 {
            aarch64::asm::implicit_writes(&lower)
        } else {
            x86_64::asm::implicit_writes(&lower, operand_count(rest), rep)
        };
        rep = false;
        gpr |= g;
        fpr |= f;
        for name in named_registers(rest, a64) {
            if let Some((g, f)) = clobber_registers(target, name) {
                gpr |= g;
                fpr |= f;
            }
        }
    }
    (gpr & kept, fpr)
}

/// The first whitespace-delimited word of `s` and the text after it.
fn split_word(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    s.split_at(s.find(char::is_whitespace).unwrap_or(s.len()))
}

/// The number of comma-separated operands in `text`, commas inside a memory
/// operand's parentheses, brackets or braces aside.
fn operand_count(text: &str) -> usize {
    if text.trim().is_empty() {
        return 0;
    }
    let mut depth = 0i32;
    let mut n = 1;
    for c in text.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => n += 1,
            _ => {}
        }
    }
    n
}

/// The register names an extended-asm operand text spells: `%%name` on x86, a
/// bare word on AArch64. An operand reference (`%0`, `%w1`) names none.
fn named_registers(text: &str, a64: bool) -> Vec<&str> {
    let b = text.as_bytes();
    let word = |i: usize| (b.get(i)).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let mut names = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let escaped = b[i] == b'%' && b.get(i + 1) == Some(&b'%');
        let start = i + usize::from(b[i] == b'%') + usize::from(escaped);
        let mut end = start;
        while word(end) {
            end += 1;
        }
        let bare = a64 && start == i;
        if end > start && (escaped || bare) && !b[start].is_ascii_digit() {
            names.push(&text[start..end]);
        }
        i = end.max(i + 1);
    }
    names
}
