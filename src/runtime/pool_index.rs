//! The external names an on-demand source defines under one compile's
//! settings, read from its file-scope declarations once it is preprocessed
//! under them, without compiling it. A header holds an external definition
//! for the one includer that defines the macro spelling its specifiers (C17
//! 6.9p5), so only such an `#include` is kept.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::C5Error;
use crate::badc_codegen::asm::asm_symbol_name;
use crate::badc_codegen::target::{BinaryFormat, Target};
use crate::c5::compiler::{CompileOptions, Compiler};

/// The external names `body` defines when compiled for `target` under `options`.
pub fn source_definitions(
    body: &str,
    target: Target,
    options: &CompileOptions,
) -> Result<BTreeSet<String>, C5Error> {
    let source = defining_includes(body);
    let (text, aliases) = Compiler::preprocess_weak_aliases(source, target, options.clone())?;
    let mut out = definitions(&text, target, options.gnu89_inline);
    out.extend(aliases);
    Ok(out)
}

/// `body` with each `#include` line blank but those of a header that holds
/// a definition for a macro `body` defines above it.
fn defining_includes(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut defined: Vec<&str> = Vec::new();
    let mut continued = false;
    for line in body.lines() {
        let directive = (line.trim_start().strip_prefix('#')).map(str::trim_start);
        let include = directive
            .and_then(|d| d.strip_prefix("include"))
            .map(|rest| {
                let rest = rest.trim_start_matches("_next").trim_start();
                let name = rest
                    .get(1..)
                    .and_then(|r| r.split(['>', '"']).next())
                    .unwrap_or("");
                let macros = crate::c5::headers::definition_macros(name);
                !defined.iter().any(|m| macros.contains(m))
            });
        if let Some(name) = directive.and_then(|d| d.strip_prefix("define")) {
            let name = name.trim_start();
            let end = name.find(|c: char| !(c == '_' || c.is_ascii_alphanumeric()));
            defined.push(&name[..end.unwrap_or(name.len())]);
        }
        let drop = continued || include == Some(true);
        if !drop {
            out.push_str(line);
        }
        continued = drop && line.ends_with('\\');
        out.push('\n');
    }
    out
}

#[derive(Clone, PartialEq, Debug)]
enum Tok<'a> {
    Word(&'a str),
    /// A string literal's characters, escapes decoded.
    Str(String),
    Other,
    Punct(u8),
}

/// The tokens of preprocessed text; a line that starts with `#` is skipped.
fn tokens(text: &str) -> Vec<Tok<'_>> {
    let bytes = text.as_bytes();
    let mut toks = Vec::new();
    let (mut i, mut line_start) = (0, true);
    let ident = |b: u8| b == b'_' || b == b'$' || b.is_ascii_alphanumeric();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' || b.is_ascii_whitespace() {
            line_start |= b == b'\n';
            i += 1;
            continue;
        }
        if line_start && b == b'#' {
            i = text[i..].find('\n').map_or(bytes.len(), |e| i + e);
            continue;
        }
        line_start = false;
        let start = i;
        if ident(b) {
            while i < bytes.len() && ident(bytes[i]) {
                i += 1;
            }
            let word = &text[start..i];
            match bytes.get(i) {
                Some(b'"' | b'\'') if matches!(word, "L" | "u" | "U" | "u8") => {}
                _ if b.is_ascii_digit() => toks.push(Tok::Other),
                _ => toks.push(Tok::Word(word)),
            }
        } else if b == b'"' || b == b'\'' {
            let mut s = String::new();
            i += 1;
            while i < bytes.len() && bytes[i] != b {
                let c = if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'n' => '\n',
                        b't' => '\t',
                        c => c as char,
                    }
                } else {
                    bytes[i] as char
                };
                s.push(c);
                i += 1;
            }
            i += 1;
            toks.push(if b == b'"' { Tok::Str(s) } else { Tok::Other });
        } else {
            toks.push(Tok::Punct(b));
            i += 1;
        }
    }
    toks
}

/// The index past the group opening at `toks[at]`.
fn group_end(toks: &[Tok<'_>], at: usize) -> usize {
    let mut depth = 0usize;
    for (i, t) in toks.iter().enumerate().skip(at) {
        match t {
            Tok::Punct(b'(' | b'[' | b'{') => depth += 1,
            Tok::Punct(b')' | b']' | b'}') => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    toks.len()
}

/// A keyword whose parenthesized operand declares nothing.
fn is_operand_keyword(w: &str) -> bool {
    matches!(
        w,
        "__attribute__"
            | "__attribute"
            | "__declspec"
            | "__asm__"
            | "__asm"
            | "asm"
            | "_Alignas"
            | "alignas"
            | "_Atomic"
            | "__typeof__"
            | "__typeof"
            | "typeof"
            | "typeof_unqual"
            | "_Pragma"
            | "__pragma"
            | "_Static_assert"
            | "static_assert"
    )
}

/// A keyword that names no declarator.
fn is_keyword(w: &str) -> bool {
    matches!(
        w,
        "typedef"
            | "static"
            | "extern"
            | "auto"
            | "register"
            | "inline"
            | "__inline"
            | "__inline__"
            | "_Noreturn"
            | "_Thread_local"
            | "__thread"
            | "thread_local"
            | "const"
            | "volatile"
            | "restrict"
            | "__restrict"
            | "__restrict__"
            | "__extension__"
            | "void"
            | "char"
            | "short"
            | "int"
            | "long"
            | "float"
            | "double"
            | "signed"
            | "__signed__"
            | "unsigned"
            | "_Bool"
            | "bool"
            | "_Complex"
            | "__int128"
            | "_Float16"
            | "_Float128"
            | "__fp16"
    )
}

/// The position of the name a declarator declares, and whether it is a function.
fn declarator(toks: &[Tok<'_>]) -> Option<(usize, bool)> {
    let paren = toks.iter().position(|t| *t == Tok::Punct(b'('));
    // `T (*f)(void)` and `T (f)(void)` group the declarator; `f(void)` does not.
    let grouped = |k: usize| {
        let close = group_end(toks, k);
        let inner = &toks[k + 1..close - 1];
        toks.get(close) == Some(&Tok::Punct(b'('))
            && (inner.first() == Some(&Tok::Punct(b'*')) || matches!(inner, [Tok::Word(_)]))
    };
    match paren {
        Some(k)
            if k > 0 && matches!(toks[k - 1], Tok::Word(w) if !is_keyword(w)) && !grouped(k) =>
        {
            Some((k - 1, true))
        }
        Some(k) => {
            let close = group_end(toks, k);
            let (at, function) = declarator(&toks[k + 1..close - 1])?;
            let pointer = toks[k + 1..k + 1 + at].contains(&Tok::Punct(b'*'));
            let called = toks.get(close) == Some(&Tok::Punct(b'('));
            Some((k + 1 + at, function || (!pointer && called)))
        }
        None => {
            let end = (toks.iter().position(|t| *t == Tok::Punct(b'['))).unwrap_or(toks.len());
            let last = toks[..end]
                .iter()
                .rposition(|t| matches!(t, Tok::Word(w) if !is_keyword(w)))?;
            Some((last, false))
        }
    }
}

/// The names a file-scope `asm` statement defines and makes global or weak.
fn asm_definitions<'a>(text: &'a str, format: BinaryFormat, out: &mut BTreeSet<String>) {
    let (mut labels, mut global) = (BTreeSet::<&'a str>::new(), BTreeSet::<&'a str>::new());
    for stmt in text.split(['\n', ';']).map(str::trim) {
        let mut words = stmt.split(|c: char| c.is_ascii_whitespace() || c == ',');
        let words = &mut words.by_ref().filter(|w| !w.is_empty());
        match words.next() {
            Some(".globl" | ".global" | ".weak" | ".private_extern") => global.extend(words),
            Some(".set" | ".equ") => labels.extend(words.next()),
            Some(w)
                if w.ends_with(':')
                    && !w[..w.len() - 1].starts_with(|c: char| c.is_ascii_digit()) =>
            {
                labels.insert(&w[..w.len() - 1]);
            }
            _ => {}
        }
    }
    let defined = labels.intersection(&global);
    out.extend(defined.map(|n| String::from(asm_symbol_name(format, n))));
}

/// Which specifiers the file-scope declarations of one function spell, as
/// the compiler's inline census records them.
#[derive(Default, Clone, Copy)]
struct Spelling {
    static_: bool,
    extern_: bool,
    noninline_decl: bool,
    plain_inline: bool,
    extern_inline: bool,
    gnu_inline: bool,
    noninline_def: bool,
}

/// What the file-scope declarations of a unit state about its names.
#[derive(Default)]
struct Facts<'a> {
    labels: BTreeMap<&'a str, String>,
    objects: Vec<&'a str>,
    functions: Vec<&'a str>,
    spelling: BTreeMap<&'a str, Spelling>,
    /// Names a body or an initializer spells, and those `used` keeps.
    used: BTreeSet<&'a str>,
}

impl<'a> Facts<'a> {
    fn refer(&mut self, toks: &[Tok<'a>]) {
        self.used.extend(toks.iter().filter_map(|t| match t {
            Tok::Word(w) => Some(*w),
            _ => None,
        }));
    }

    /// Whether function `n` is defined externally: C17 6.7.4p7, or GNU89 for
    /// the unit or under `gnu_inline`; with the Microsoft extensions, a COMDAT
    /// kept where a declaration spells `extern` or the unit refers to it.
    fn external(&self, n: &str, gnu89: bool, microsoft: bool) -> bool {
        let s = self.spelling.get(n).copied().unwrap_or_default();
        if s.static_ {
            return false;
        }
        if !(s.plain_inline || s.extern_inline) {
            return true;
        }
        if microsoft && !s.gnu_inline {
            return s.extern_ || self.used.contains(n);
        }
        if gnu89 || s.gnu_inline {
            return !s.extern_inline || s.plain_inline || s.noninline_def;
        }
        s.noninline_decl || s.extern_inline
    }
}

/// The external names preprocessed `text` defines: functions with a body or
/// an alias, objects but those `extern` declares without an initializer, and
/// the global labels of file-scope `asm`, each under its `asm` label.
fn definitions(text: &str, target: Target, gnu89: bool) -> BTreeSet<String> {
    let format = target.binary_format();
    let toks = tokens(text);
    let mut out = BTreeSet::new();
    let mut facts = Facts::default();
    let mut i = 0;
    while i < toks.len() {
        if let Tok::Word("__asm__" | "__asm" | "asm") = toks[i] {
            let end = group_end(&toks, i + 1);
            let asm: String = (toks[i + 1..end].iter())
                .filter_map(|t| {
                    if let Tok::Str(s) = t {
                        Some(s.as_str())
                    } else {
                        None
                    }
                })
                .collect();
            asm_definitions(&asm, format, &mut out);
            i = end;
            continue;
        }
        i = declaration(&toks, i, &mut facts);
    }
    let microsoft = target.ms_extensions();
    let functions = (facts.functions.iter()).filter(|n| facts.external(n, gnu89, microsoft));
    let label = |n: &str| {
        facts
            .labels
            .get(n)
            .map(|l| String::from(asm_symbol_name(format, l)))
    };
    let defined = facts.objects.iter().chain(functions);
    out.extend(defined.map(|&n| label(n).unwrap_or_else(|| String::from(n))));
    out
}

/// Read the declaration at `toks[at]` into `facts`; returns the index past it.
fn declaration<'a>(toks: &[Tok<'a>], at: usize, facts: &mut Facts<'a>) -> usize {
    let (mut storage, mut inline, mut i) = (None, false, at);
    let (mut gnu_inline, mut used) = (false, false);
    loop {
        // One init-declarator, attributes and tag bodies left out.
        let (mut decl, mut alias, mut label) = (Vec::new(), false, None);
        let mut body = false;
        while let Some(t) = toks.get(i) {
            match t {
                Tok::Punct(b',' | b';' | b'=') => break,
                Tok::Punct(b'{') if decl.contains(&Tok::Punct(b')')) => {
                    body = true;
                    break;
                }
                Tok::Punct(b'{') => i = group_end(toks, i),
                Tok::Word(w @ ("static" | "extern" | "typedef")) => {
                    storage = Some(*w);
                    i += 1;
                }
                Tok::Word("inline" | "__inline" | "__inline__") => {
                    inline = true;
                    i += 1;
                }
                Tok::Word("struct" | "union" | "enum") => {
                    i += 1 + usize::from(matches!(toks.get(i + 1), Some(Tok::Word(_))));
                }
                Tok::Word(w)
                    if is_operand_keyword(w) && toks.get(i + 1) == Some(&Tok::Punct(b'(')) =>
                {
                    let end = group_end(toks, i + 1);
                    let operand = &toks[i + 1..end];
                    let spells = |names: &[&str]| {
                        (operand.iter()).any(|t| matches!(t, Tok::Word(w) if names.contains(w)))
                    };
                    alias |= operand.windows(2).any(|p| {
                        matches!(p[0], Tok::Word("alias" | "__alias__")) && p[1] == Tok::Punct(b'(')
                    });
                    gnu_inline |= spells(&["gnu_inline", "__gnu_inline__"]);
                    used |= spells(&["used", "__used__"]);
                    if matches!(*w, "__asm__" | "__asm" | "asm") {
                        label = operand.iter().find_map(|t| match t {
                            Tok::Str(s) => Some(s.clone()),
                            _ => None,
                        });
                    }
                    i = end;
                }
                Tok::Punct(b'(' | b'[') => {
                    let end = group_end(toks, i);
                    decl.extend_from_slice(&toks[i..end]);
                    i = end;
                }
                t => {
                    decl.push(t.clone());
                    i += 1;
                }
            }
        }
        let name = declarator(&decl).map(|(k, function)| (decl[k].clone(), function));
        let initialized = toks.get(i) == Some(&Tok::Punct(b'='));
        if let Some((Tok::Word(n), function)) = name
            && storage != Some("typedef")
        {
            if let Some(l) = label {
                facts.labels.insert(n, l);
            }
            if used {
                facts.used.insert(n);
            }
            let spelled = storage == Some("extern");
            if function {
                let s = facts.spelling.entry(n).or_default();
                s.static_ |= storage == Some("static");
                s.extern_ |= spelled;
                s.gnu_inline |= gnu_inline;
                match (inline, spelled) {
                    (false, _) => s.noninline_decl = true,
                    (true, false) => s.plain_inline = true,
                    (true, true) => s.extern_inline = true,
                }
                s.noninline_def |= body && !inline;
                if body || alias {
                    facts.functions.push(n);
                }
            } else if storage != Some("static") && (!spelled || initialized || alias) {
                facts.objects.push(n);
            }
        }
        if body {
            let end = group_end(toks, i);
            facts.refer(&toks[i..end]);
            return end;
        }
        if initialized {
            let start = i;
            while i < toks.len() && !matches!(toks[i], Tok::Punct(b',' | b';')) {
                i = match toks[i] {
                    Tok::Punct(b'(' | b'[' | b'{') => group_end(toks, i),
                    _ => i + 1,
                };
            }
            facts.refer(&toks[start..i]);
        }
        match toks.get(i) {
            Some(Tok::Punct(b',')) => i += 1,
            Some(_) => return i + 1,
            None => return i,
        }
    }
}
