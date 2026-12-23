use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::c5::ident::{self, Dollar, key};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

pub(super) struct CondFrame {
    /// Whether the enclosing branch was active at the time of
    /// `#if` / `#ifdef`. A nested true branch inside an inactive
    /// outer branch must still be inactive.
    pub(super) parent_active: bool,
    /// Whether *this* arm of the conditional emits source.
    pub(super) this_branch_taken: bool,
    /// Whether *any* arm so far has emitted source. Used by
    /// `#else` to decide whether to take.
    pub(super) any_branch_taken: bool,
    /// Already-seen `#else` -- a second one is a hard error.
    pub(super) saw_else: bool,
}

impl CondFrame {
    // `this_branch_taken` is written by every transition and read by
    // none; kept because it is what the frame means.
    #[allow(dead_code)]
    fn _retain_field(&self) -> bool {
        self.this_branch_taken
    }
}

/// Progress of the multiple-inclusion shape check over one file: does
/// its whole content sit inside a single `#ifndef X` / `#endif` pair,
/// with nothing but white space outside? If so, re-including the file
/// while `X` is defined takes the false arm over the entire body and
/// contributes nothing, so the file need not be read at all.
///
/// The scan runs alongside the normal line loop and only observes; it
/// is driven by [`IncludeGuardScan::line`], called once per line with
/// the conditional-nesting depth at that point.
#[derive(Default)]
pub(super) struct IncludeGuardScan {
    state: GuardState,
    name: Option<String>,
}

#[derive(Default, PartialEq)]
enum GuardState {
    /// Before the opening conditional; only white space is allowed.
    #[default]
    Leading,
    /// Inside the guard's body.
    Open,
    /// Past the matching `#endif`; only white space is allowed.
    Closed,
    /// Something outside the guard would be lost by skipping the file.
    Disqualified,
}

impl IncludeGuardScan {
    /// Observe one line. `directive` is its parse when the line is one,
    /// `depth` the conditional-nesting depth before the line is applied.
    pub(super) fn line(
        &mut self,
        line: &str,
        directive: Option<&Directive<'_>>,
        depth: usize,
        dollar: Dollar,
    ) {
        if self.state == GuardState::Open && depth == 0 {
            self.state = GuardState::Closed;
        }
        if line.trim().is_empty() {
            return;
        }
        match self.state {
            GuardState::Leading => match guard_opened_by(directive, dollar) {
                Some(name) if depth == 0 => {
                    self.name = Some(name.into());
                    self.state = GuardState::Open;
                }
                _ => self.state = GuardState::Disqualified,
            },
            // An `#else` / `#elif` arm of the guard itself is what runs
            // when the macro is defined, so the file does not go quiet on
            // re-inclusion. `depth == 1` selects the guard's own frame.
            GuardState::Open
                if depth == 1
                    && matches!(directive, Some(Directive::Else | Directive::Elif(_))) =>
            {
                self.state = GuardState::Disqualified;
            }
            GuardState::Closed => self.state = GuardState::Disqualified,
            GuardState::Open | GuardState::Disqualified => {}
        }
    }

    /// The controlling macro, once the whole file has been observed and
    /// `depth` has returned to zero. `None` when the file is not wholly
    /// guarded.
    pub(super) fn finish(mut self, depth: usize) -> Option<String> {
        if self.state == GuardState::Open && depth == 0 {
            self.state = GuardState::Closed;
        }
        (self.state == GuardState::Closed).then_some(self.name)?
    }
}

/// The macro a conditional tests for absence, for the two spellings a
/// header guard takes: `#ifndef X` and `#if !defined X` / `!defined(X)`.
fn guard_opened_by<'a>(directive: Option<&'a Directive<'a>>, dollar: Dollar) -> Option<&'a str> {
    match directive? {
        Directive::Ifndef(name) => Some(name),
        Directive::If(expr) => super::text::if_operand_undefined_name(expr, dollar),
        _ => None,
    }
}

/// `#else` state transition on the innermost frame; returns the new
/// active state. Shared by the main directive loop and the
/// macro-argument line joiner so both agree on the semantics.
pub(super) fn apply_else(
    stack: &mut [CondFrame],
    filename: &str,
    line_no: usize,
) -> Result<bool, C5Error> {
    let frame = stack.last_mut().ok_or_else(|| {
        C5Error::at(
            Code::DIRECTIVE,
            filename,
            line_no,
            "`#else` with no matching `#if`",
        )
    })?;
    if frame.saw_else {
        return Err(C5Error::at(
            Code::DIRECTIVE,
            filename,
            line_no,
            "duplicate `#else` for the same `#if`",
        ));
    }
    frame.saw_else = true;
    let taken = frame.parent_active && !frame.any_branch_taken;
    frame.this_branch_taken = taken;
    frame.any_branch_taken |= taken;
    Ok(taken)
}

/// Whether an `#elif` on the innermost frame is eligible to take
/// (parent branch active, no earlier arm taken). C99 6.10.1p3: the
/// controlling expression of an ineligible group is not evaluated,
/// so the caller evaluates only when this returns true.
pub(super) fn elif_eligible(
    stack: &[CondFrame],
    filename: &str,
    line_no: usize,
) -> Result<bool, C5Error> {
    let frame = stack.last().ok_or_else(|| {
        C5Error::at(
            Code::DIRECTIVE,
            filename,
            line_no,
            "`#elif` with no matching `#if`",
        )
    })?;
    Ok(frame.parent_active && !frame.any_branch_taken)
}

/// `#elif` state transition with the already-evaluated condition;
/// returns the new active state.
pub(super) fn apply_elif(
    stack: &mut [CondFrame],
    cond: bool,
    filename: &str,
    line_no: usize,
) -> Result<bool, C5Error> {
    let frame = stack.last_mut().ok_or_else(|| {
        C5Error::at(
            Code::DIRECTIVE,
            filename,
            line_no,
            "`#elif` with no matching `#if`",
        )
    })?;
    if frame.saw_else {
        return Err(C5Error::at(
            Code::DIRECTIVE,
            filename,
            line_no,
            "`#elif` after `#else` for the same `#if`",
        ));
    }
    frame.this_branch_taken = cond;
    frame.any_branch_taken |= cond;
    Ok(cond)
}

/// `#endif` pops the innermost frame; returns the restored active state.
pub(super) fn apply_endif(
    stack: &mut Vec<CondFrame>,
    filename: &str,
    line_no: usize,
) -> Result<bool, C5Error> {
    let frame = stack.pop().ok_or_else(|| {
        C5Error::at(
            Code::DIRECTIVE,
            filename,
            line_no,
            "`#endif` with no matching `#if`",
        )
    })?;
    Ok(frame.parent_active)
}

/// The directives that include a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IncludeKind {
    Include,
    /// `#include_next`: the search resumes past the current file's step.
    Next,
    /// `#import`, a GNU extension: the file is included once.
    Import,
}

impl IncludeKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            IncludeKind::Include => "include",
            IncludeKind::Next => "include_next",
            IncludeKind::Import => "import",
        }
    }
}

pub(super) enum Directive<'a> {
    /// Object-like macro: `#define NAME body`.
    Define(&'a str, &'a str),
    /// Function-like macro: `#define NAME(p1, p2, ...) body`. The
    /// parens must be flush against the name -- a space (`#define
    /// NAME (...)`) parses as object-like with `(...)` as the body,
    /// matching the C standard.
    DefineFn(&'a str, Vec<&'a str>, &'a str),
    /// `#define NAME(p1, p2` with no `)` closing the parameter list,
    /// which C99 6.10.3p10 requires: an error that defines nothing.
    DefineUnclosed(&'a str, Vec<&'a str>),
    Undef(&'a str),
    Ifdef(&'a str),
    Ifndef(&'a str),
    If(&'a str),
    Else,
    /// `#elif <expr>` -- like `#else` followed by a re-evaluated
    /// `#if <expr>`, but only takes if no preceding branch did.
    Elif(&'a str),
    Endif,
    Pragma(&'a str),
    /// `#include "header"` (`quoted = true`) or `#include <header>`
    /// (`quoted = false`), or the same form of the other `kind`s. A
    /// quoted include searches the directory of the including file before
    /// the system search paths (C99 6.10.2p2-3); an angle include searches
    /// only the system paths.
    Include {
        name: &'a str,
        quoted: bool,
        kind: IncludeKind,
    },
    /// `#line N` or `#line N "file"` (C99 6.10.4). The filename
    /// is optional -- bare `#line N` keeps the current file and
    /// just retargets the line counter.
    Line {
        line: usize,
        file: Option<&'a str>,
    },
    /// `#embed <resource> params` or `#embed "resource" params`, or the
    /// macro-replaced pp-token form (C23 6.10.4): the operand as written.
    Embed(&'a str),
    /// `#ident "text"` / `#sccs "text"`, the version-string directives,
    /// accepted without effect.
    Ident,
    /// `#include <pp-tokens>` -- C99 6.10.2p4, or the same form of
    /// the other `kind`s. The operand isn't
    /// already in `<...>` or `"..."` form, so the preprocessor
    /// has to macro-substitute the tokens before reparsing the
    /// result as one of the two literal include forms. The raw
    /// text is carried verbatim; substitution happens in the
    /// handler.
    IncludeMacro {
        args: &'a str,
        kind: IncludeKind,
    },
    /// `#line pp-tokens` whose tokens are not already a literal line
    /// number (C99 6.10.4): the operand is macro-expanded and reparsed
    /// as `#line N ["file"]` in the handler.
    LineMacro(&'a str),
    /// `#error <message>` -- C99 sec 6.10.5. The diagnostic message is
    /// the literal text after `#error` up to the newline.
    Error(&'a str),
    /// `#warning <message>` -- an extension before C23, which
    /// standardizes it. Emits a `warning:` diagnostic but, unlike `#error`,
    /// compilation continues. Matches the diagnostic format every
    /// other warning site uses, so downstream tooling can scrape it.
    Warning(&'a str),
    Shebang,
    Other,
}

/// Append `s` as the body of a string literal, escaping `\` and `"`.
/// Three positions need it: the `#` operator (C99 6.10.3.2), a line
/// marker's filename, and `__FILE__` / `__BASE_FILE__`, whose expansion
/// is itself a string literal. A path is the case that reaches it in
/// practice: an unescaped `\U` in a Windows path opens a universal
/// character name.
pub(super) fn push_string_body(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
}

/// Format a GNU-style line marker (`# N "file"\n`) for the lexer.
/// Filenames get the minimum C-string escape (`\\` and `\"` are
/// escaped, everything else passes through). The lexer's
/// `parse_line_marker` decodes the same shape: it sets
/// `self.line = N - 1` and `self.file = file`, so the very next
/// `\n` consumed by the outer loop bumps `self.line` to `N` --
/// which means the next source line in the buffer is attributed
/// to `(file, N)`.
pub(super) fn format_line_marker(line: usize, file: &str) -> String {
    let mut escaped = String::with_capacity(file.len());
    push_string_body(file, &mut escaped);
    format!("# {line} \"{escaped}\"\n")
}

/// `#define`'s operand. The function-like form needs the `(` flush
/// against the name (C99 6.10.3p10; a space makes it object-like with
/// `(` opening the body).
pub(super) fn define_operand(after: &str, dollar: Dollar) -> Directive<'_> {
    let (name, rest_after_name) = split_ident(after.trim_start(), dollar);
    // Comments were removed in translation phase 3 (C99 5.1.1.2) before
    // directives execute, so a `//` or `/*` still here can only be
    // string- or char-literal content and must stay.
    let Some(after_paren) = rest_after_name.strip_prefix('(') else {
        return Directive::Define(name, rest_after_name.trim());
    };
    fn params(list: &str) -> Vec<&str> {
        if list.trim().is_empty() {
            Vec::new()
        } else {
            list.split(',').map(str::trim).collect()
        }
    }
    match after_paren.find(')') {
        Some(close) => Directive::DefineFn(
            name,
            params(&after_paren[..close]),
            after_paren[close + 1..].trim(),
        ),
        None => Directive::DefineUnclosed(name, after_paren.split(',').map(str::trim).collect()),
    }
}

/// The error for a parameter list the line ends inside.
pub(super) fn unclosed_params_error(params: &[&str], dollar: Dollar) -> String {
    let last = params.last().map_or("", |p| p.trim());
    if last.is_empty() {
        return String::from("macro parameter expected before end of line");
    }
    match macro_params_error(params, dollar) {
        Some(text) => text,
        None if last.ends_with("...") => String::from("expected `)` after `...`"),
        None => String::from("expected `)` before end of line"),
    }
}

/// The first macro parameter C99 6.10.3 rejects: each is an identifier
/// (6.4.2.1) declared once (p6), and the last may instead be `...` or GNU
/// `name...` (p1).
pub(super) fn macro_params_error(params: &[&str], dollar: Dollar) -> Option<String> {
    let last = params.len().checked_sub(1)?;
    for (i, &p) in params.iter().enumerate() {
        let name = match p.strip_suffix("...") {
            Some("") if i == last => continue,
            Some(n) if i == last && ident::is_ident(n.trim_end(), dollar) => n.trim_end(),
            _ if ident::is_ident(p, dollar) => p,
            _ => {
                let close = if i == last { ')' } else { ',' };
                return Some(match p.split_whitespace().next() {
                    None => format!("macro parameter expected before `{close}`"),
                    Some(head) if ident::is_ident(head, dollar) => {
                        format!("expected `,` or `)` after macro parameter `{head}`")
                    }
                    Some(_) => format!("`{p}` is not a macro parameter"),
                });
            }
        };
        if let Some(text) = ident::ident_error(name) {
            return Some(text);
        }
        if params[..i].iter().any(|q| key(q) == key(name)) {
            return Some(format!("duplicate macro parameter `{name}`"));
        }
    }
    None
}

/// Why `name` cannot be the identifier a `#define` names, if it cannot.
pub(super) fn macro_name_error(name: &str, dollar: Dollar) -> Option<String> {
    if !ident::is_ident(name, dollar) {
        return Some(String::from("macro name must be an identifier"));
    }
    ident::ident_error(name)
}

/// A `<header>` or `"header"` operand with the form that selects the
/// search rule (C99 6.10.2p2-p3). Shared with the `#include` /
/// `__has_include` operands that reach their literal form only after
/// macro expansion.
pub(super) fn header_name(s: &str) -> Option<(&str, bool)> {
    let trimmed = s.trim();
    trimmed
        .strip_prefix('<')
        .and_then(|n| n.strip_suffix('>'))
        .map(|n| (n.trim(), false))
        .or_else(|| {
            trimmed
                .strip_prefix('"')
                .and_then(|n| n.strip_suffix('"'))
                .map(|n| (n.trim(), true))
        })
}

/// `#line`'s operand: `N` with an optional `"file"` (C99 6.10.4). An
/// operand that is no digit sequence is macro-expanded and reparsed by
/// the handler; an empty one names no directive.
fn line_operand(after: &str) -> Option<Directive<'_>> {
    let trimmed = after.trim();
    let mut split = trimmed.splitn(2, char::is_whitespace);
    if let Some(num) = split.next()
        && let Ok(line) = num.parse::<usize>()
    {
        // A malformed file operand (an unclosed quote) leaves the file
        // unset, as every other malformed operand is dropped.
        let file = split.next().and_then(|tail| {
            let t = tail.trim();
            t.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        });
        return Some(Directive::Line { line, file });
    }
    (!trimmed.is_empty()).then_some(Directive::LineMacro(trimmed))
}

/// Classify the text after a `#`. `asm` selects assembler-with-cpp
/// rules, which differ in one place: the keyword-less line marker below.
///
/// C99 6.10 makes the directive name one preprocessing token, so the
/// leading identifier is taken whole. The arms are therefore mutually
/// exclusive whatever order they appear in: `include_next` never reads
/// as `include`, nor `ifdef` as `if`.
pub(super) fn parse_directive(rest: &str, asm: bool) -> Directive<'_> {
    let dollar = if asm { Dollar::Punct } else { Dollar::Ident };
    let (name, after) = split_ident(rest, dollar);
    let parsed = match name {
        "define" => Some(define_operand(after, dollar)),
        "undef" => Some(Directive::Undef(after.trim())),
        "ifdef" => Some(Directive::Ifdef(after.trim())),
        "ifndef" => Some(Directive::Ifndef(after.trim())),
        "if" => Some(Directive::If(after)),
        "elif" => Some(Directive::Elif(after)),
        "else" => Some(Directive::Else),
        "endif" => Some(Directive::Endif),
        "pragma" => Some(Directive::Pragma(after.trim())),
        "error" => Some(Directive::Error(after.trim_start())),
        "warning" => Some(Directive::Warning(after.trim_start())),
        "line" => line_operand(after),
        "embed" => Some(Directive::Embed(after.trim())),
        "ident" | "sccs" => Some(Directive::Ident),
        "include" | "include_next" | "import" => {
            let kind = match name {
                "include" => IncludeKind::Include,
                "include_next" => IncludeKind::Next,
                _ => IncludeKind::Import,
            };
            header_name(after)
                .map(|(name, quoted)| Directive::Include { name, quoted, kind })
                .or_else(|| {
                    // C99 6.10.2p4: an operand in neither literal form is
                    // macro-expanded and reparsed by the handler, which has
                    // the macro table.
                    let args = after.trim();
                    (!args.is_empty()).then_some(Directive::IncludeMacro { args, kind })
                })
        }
        _ => None,
    };
    if let Some(directive) = parsed {
        return directive;
    }
    if rest.starts_with('!') {
        return Directive::Shebang;
    }
    // GNU-style line marker: `# N "file" [flags]`. The C99 form is
    // `#line N "file"` (above); the amalgamator and `gcc -E` emit the
    // keyword-less variant too. Trailing flag
    // digits are GNU's enter / leave / system / extern markers, ignored
    // since c5 tracks only (file, line).
    //
    // Assembler input keeps the line as text: `#` opens a comment for
    // several assemblers, so GNU cpp passes every `# <n> ...` through
    // there and honors only `#line`.
    let trimmed = rest.trim();
    if !asm && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        let mut split = trimmed.splitn(2, char::is_whitespace);
        if let Some(num) = split.next()
            && let Ok(line) = num.parse::<usize>()
        {
            let file = split.next().and_then(|tail| {
                let t = tail.trim_start();
                // Trailing flags after the closing quote are optional --
                // match up to the next quote and discard the rest.
                t.strip_prefix('"')
                    .and_then(|s| s.find('"').map(|end| &s[..end]))
            });
            return Directive::Line { line, file };
        }
    }
    Directive::Other
}

/// Split off the leading identifier in `s`, returning `(ident,
/// rest)`. Used to peel the macro name from its replacement text.
pub(super) fn split_ident(s: &str, dollar: Dollar) -> (&str, &str) {
    s.split_at(ident::ident_len(s.as_bytes(), 0, dollar))
}
