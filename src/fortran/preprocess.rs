//! Lightweight C-style preprocessor and Fortran `INCLUDE` expander.
//!
//! Handles `#define`, `#undef`, `#ifdef`, `#ifndef`, `#if`, `#elif`, `#else`,
//! `#endif`, `#include`, and Fortran `INCLUDE 'file'` lines under `no_std + alloc`.

use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::diag::{FortranError, Phase};
use super::span::Span;
use super::token::SourceForm;

/// Configuration for Fortran preprocessing and `INCLUDE` expansion.
#[derive(Debug, Clone, Default)]
pub struct PreprocessOptions {
    /// Whether C-style `#` directives and macro substitution are active (`.F` / `.F90`).
    pub enable_cpp: bool,
    /// Predefined macros `(NAME, VALUE)`.
    pub defines: BTreeMap<String, String>,
    /// Preloaded include files keyed by path or basename.
    pub include_files: BTreeMap<String, String>,
    /// Source form (used to detect Fortran `INCLUDE` lines).
    pub form: SourceForm,
}

#[derive(Debug, Clone)]
struct MacroDef {
    params: Option<Vec<String>>,
    body: String,
}

#[derive(Debug, Clone, Copy)]
struct CondFrame {
    parent_active: bool,
    branch_active: bool,
    any_taken: bool,
    seen_else: bool,
    open_span: Span,
}

const MAX_TOTAL_INCLUDES: usize = 4096;
const MAX_PREPROCESSED_BYTES: usize = 16 * 1024 * 1024;

struct PreprocessBudget {
    total_includes: usize,
    max_bytes: usize,
    overflow: bool,
}

/// Preprocess Fortran source text (C directives when enabled, plus `INCLUDE` lines).
pub fn preprocess(source: &str, opts: &PreprocessOptions) -> Result<String, Vec<FortranError>> {
    let mut macros: BTreeMap<String, MacroDef> = BTreeMap::new();
    for (k, v) in &opts.defines {
        macros.insert(
            k.clone(),
            MacroDef {
                params: None,
                body: v.clone(),
            },
        );
    }
    let mut out = String::with_capacity(source.len());
    let mut errors = Vec::new();
    let mut pp_budget = PreprocessBudget {
        total_includes: 0,
        max_bytes: MAX_PREPROCESSED_BYTES.max(source.len().saturating_mul(4)),
        overflow: false,
    };
    preprocess_rec(
        source,
        opts,
        &mut macros,
        &mut out,
        &mut errors,
        0,
        &mut pp_budget,
    );
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

fn push_budgeted(
    out: &mut String,
    s: &str,
    line_span: Span,
    pp_budget: &mut PreprocessBudget,
    errors: &mut Vec<FortranError>,
) -> bool {
    if out.len().saturating_add(s.len()) > pp_budget.max_bytes {
        pp_budget.overflow = true;
        errors.push(FortranError::new(
            Phase::Preprocess,
            line_span,
            "preprocessed output exceeds size limit",
        ));
        return false;
    }
    out.push_str(s);
    true
}

#[allow(clippy::too_many_arguments)]
fn expand_include(
    inc_name: &str,
    missing_label: &str,
    line_span: Span,
    opts: &PreprocessOptions,
    macros: &mut BTreeMap<String, MacroDef>,
    out: &mut String,
    errors: &mut Vec<FortranError>,
    depth: usize,
    pp_budget: &mut PreprocessBudget,
) -> bool {
    let Some(content) = lookup_include(&opts.include_files, inc_name) else {
        errors.push(FortranError::new(
            Phase::Preprocess,
            line_span,
            format!("cannot find {missing_label} `{inc_name}`"),
        ));
        return false;
    };
    pp_budget.total_includes += 1;
    if pp_budget.total_includes > MAX_TOTAL_INCLUDES {
        pp_budget.overflow = true;
        errors.push(FortranError::new(
            Phase::Preprocess,
            line_span,
            "total include expansion limit exceeded",
        ));
        return true;
    }
    preprocess_rec(content, opts, macros, out, errors, depth + 1, pp_budget);
    if pp_budget.overflow {
        return true;
    }
    let _ = push_budgeted(out, "\n", line_span, pp_budget, errors);
    true
}

fn preprocess_rec(
    source: &str,
    opts: &PreprocessOptions,
    macros: &mut BTreeMap<String, MacroDef>,
    out: &mut String,
    errors: &mut Vec<FortranError>,
    depth: usize,
    pp_budget: &mut PreprocessBudget,
) {
    if pp_budget.overflow {
        return;
    }
    if depth > 64 {
        pp_budget.overflow = true;
        errors.push(FortranError::new(
            Phase::Preprocess,
            Span::DUMMY,
            "include nesting depth exceeded",
        ));
        return;
    }

    let mut stack: Vec<CondFrame> = Vec::new();
    let is_active = |s: &[CondFrame]| s.last().is_none_or(|f| f.parent_active && f.branch_active);

    let (body_src, bom_off) = match source.strip_prefix('\u{FEFF}') {
        Some(rest) => (rest, '\u{FEFF}'.len_utf8()),
        None => (source, 0),
    };
    let stripped_src: Cow<'_, str> = if opts.enable_cpp && body_src.contains("/*") {
        Cow::Owned(strip_c_block_comments(body_src, opts.form.is_fixed()))
    } else {
        Cow::Borrowed(body_src)
    };
    let mut raw_lines: Vec<(&str, Span)> = Vec::new();
    let mut byte_pos = bom_off;
    for seg in stripped_src.split('\n') {
        let trimmed = seg.trim_end_matches('\r');
        let sp = if depth == 0 {
            Span::new(byte_pos as u32, (byte_pos + trimmed.len()) as u32)
        } else {
            Span::DUMMY
        };
        raw_lines.push((trimmed, sp));
        byte_pos += seg.len() + 1;
    }
    let mut open_quote: Option<u8> = None;
    let mut idx = 0usize;
    while idx < raw_lines.len() && !pp_budget.overflow {
        let (first_line, line_span) = raw_lines[idx];
        let mut line = first_line.to_string();
        let line_start_idx = idx;
        idx += 1;

        if opts.enable_cpp && line.trim_start().starts_with('#') {
            // Join backslash-continued directive lines.
            while line.ends_with('\\') && idx < raw_lines.len() {
                line.pop();
                line.push_str(raw_lines[idx].0);
                idx += 1;
            }
            let dir_body = line.trim_start()[1..].trim();
            let (dir, rest) = split_ident(dir_body);
            let rest = rest.trim();
            match dir {
                "ifdef" => {
                    let parent = is_active(&stack);
                    let (name, _) = split_ident(rest);
                    let cond = parent && macros.contains_key(name);
                    stack.push(CondFrame {
                        parent_active: parent,
                        branch_active: cond,
                        any_taken: cond,
                        seen_else: false,
                        open_span: line_span,
                    });
                }
                "ifndef" => {
                    let parent = is_active(&stack);
                    let (name, _) = split_ident(rest);
                    let cond = parent && !macros.contains_key(name);
                    stack.push(CondFrame {
                        parent_active: parent,
                        branch_active: cond,
                        any_taken: cond,
                        seen_else: false,
                        open_span: line_span,
                    });
                }
                "if" => {
                    let parent = is_active(&stack);
                    let mut budget = MacroBudget::default();
                    let cond = parent && eval_if_expr(rest, macros, &mut budget) != 0;
                    if budget.overflow {
                        pp_budget.overflow = true;
                        errors.push(FortranError::new(
                            Phase::Preprocess,
                            line_span,
                            "macro expansion exceeds size limit",
                        ));
                        return;
                    }
                    stack.push(CondFrame {
                        parent_active: parent,
                        branch_active: cond,
                        any_taken: cond,
                        seen_else: false,
                        open_span: line_span,
                    });
                }
                "elif" => {
                    if let Some(top) = stack.last_mut() {
                        if top.seen_else {
                            errors.push(FortranError::new(
                                Phase::Preprocess,
                                line_span,
                                "#elif after #else",
                            ));
                        } else if !top.parent_active || top.any_taken {
                            top.branch_active = false;
                        } else {
                            let mut budget = MacroBudget::default();
                            let cond = eval_if_expr(rest, macros, &mut budget) != 0;
                            if budget.overflow {
                                pp_budget.overflow = true;
                                errors.push(FortranError::new(
                                    Phase::Preprocess,
                                    line_span,
                                    "macro expansion exceeds size limit",
                                ));
                                return;
                            }
                            top.branch_active = cond;
                            if cond {
                                top.any_taken = true;
                            }
                        }
                    } else {
                        errors.push(FortranError::new(
                            Phase::Preprocess,
                            line_span,
                            "unmatched #elif",
                        ));
                    }
                }
                "else" => {
                    if let Some(top) = stack.last_mut() {
                        if top.seen_else {
                            errors.push(FortranError::new(
                                Phase::Preprocess,
                                line_span,
                                "duplicate #else",
                            ));
                        } else {
                            top.seen_else = true;
                            top.branch_active = top.parent_active && !top.any_taken;
                            top.any_taken = true;
                        }
                    } else {
                        errors.push(FortranError::new(
                            Phase::Preprocess,
                            line_span,
                            "unmatched #else",
                        ));
                    }
                }
                "endif" => {
                    if stack.pop().is_none() {
                        errors.push(FortranError::new(
                            Phase::Preprocess,
                            line_span,
                            "unmatched #endif",
                        ));
                    }
                }
                "define" if is_active(&stack) => {
                    let (name, after_name) = split_ident(rest);
                    if !name.is_empty() {
                        if after_name.starts_with('(') {
                            if let Some(close) = after_name.find(')') {
                                let params_str = &after_name[1..close];
                                let params: Vec<String> = params_str
                                    .split(',')
                                    .map(|p| p.trim().to_string())
                                    .filter(|p| !p.is_empty())
                                    .collect();
                                let body = strip_block_comments(&after_name[close + 1..]);
                                macros.insert(
                                    name.to_string(),
                                    MacroDef {
                                        params: Some(params),
                                        body,
                                    },
                                );
                            }
                        } else {
                            let body = strip_block_comments(after_name);
                            macros.insert(name.to_string(), MacroDef { params: None, body });
                        }
                    }
                }
                "undef" if is_active(&stack) => {
                    let (name, _) = split_ident(rest);
                    macros.remove(name);
                }
                "include" if is_active(&stack) => {
                    if let Some(inc_name) = parse_include_arg(rest)
                        && expand_include(
                            &inc_name,
                            "included file",
                            line_span,
                            opts,
                            macros,
                            out,
                            errors,
                            depth,
                            pp_budget,
                        )
                    {
                        if pp_budget.overflow {
                            return;
                        }
                        continue;
                    }
                }
                "error" if is_active(&stack) => {
                    errors.push(FortranError::new(
                        Phase::Preprocess,
                        line_span,
                        format!("#error {rest}"),
                    ));
                }
                _ => {}
            }
            // Preserve line count for diagnostics.
            for _ in line_start_idx..idx {
                if !push_budgeted(out, "\n", line_span, pp_budget, errors) {
                    return;
                }
            }
            continue;
        }

        if !is_active(&stack) {
            if !push_budgeted(out, "\n", line_span, pp_budget, errors) {
                return;
            }
            continue;
        }

        let is_fixed_comment = opts.form.is_fixed()
            && line
                .as_bytes()
                .first()
                .is_some_and(|b| matches!(b, b'c' | b'C' | b'*' | b'!' | b'd' | b'D'));
        let has_fixed_tab =
            opts.form.is_fixed() && line.as_bytes()[..line.len().min(6)].contains(&b'\t');
        let code_line = if has_fixed_tab {
            line.as_str()
        } else {
            truncate_fixed_code_line(&line, opts.form)
        };
        let is_comment_or_blank =
            is_fixed_comment || is_blank_or_bang_comment(code_line, opts.form, has_fixed_tab);
        let expanded = if opts.enable_cpp && !macros.is_empty() && !is_comment_or_blank {
            let mut budget = MacroBudget::default();
            let res =
                expand_line_macros(code_line, macros, opts.form, &mut open_quote, &mut budget);
            if budget.overflow {
                pp_budget.overflow = true;
                errors.push(FortranError::new(
                    Phase::Preprocess,
                    line_span,
                    "macro expansion exceeds size limit",
                ));
                return;
            }
            res
        } else {
            line
        };

        // Handle Fortran `INCLUDE 'filename'` / `INCLUDE "filename"`.
        if let Some(inc_name) = parse_fortran_include(&expanded, opts.form)
            && expand_include(
                &inc_name,
                "INCLUDE file",
                line_span,
                opts,
                macros,
                out,
                errors,
                depth,
                pp_budget,
            )
        {
            if pp_budget.overflow {
                return;
            }
            continue;
        }

        if !push_budgeted(out, &expanded, line_span, pp_budget, errors) {
            return;
        }
        if idx < raw_lines.len() && !push_budgeted(out, "\n", line_span, pp_budget, errors) {
            return;
        }
    }

    if let Some(top) = stack.last() {
        errors.push(FortranError::new(
            Phase::Preprocess,
            top.open_span,
            "unterminated conditional preprocessing directive",
        ));
    }
}

/// Scan source text and collect all filenames referenced by `#include` or Fortran `INCLUDE`.
pub fn collect_include_names(source: &str, form: SourceForm, enable_cpp: bool) -> Vec<String> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let raw_lines: Vec<&str> = source.split('\n').collect();
    let mut names = Vec::new();
    let mut idx = 0usize;
    while idx < raw_lines.len() {
        let first = raw_lines[idx].trim_end_matches('\r');
        idx += 1;
        if enable_cpp && first.trim_start().starts_with('#') {
            let mut line = first.to_string();
            while line.ends_with('\\') && idx < raw_lines.len() {
                line.pop();
                line.push_str(raw_lines[idx].trim_end_matches('\r'));
                idx += 1;
            }
            let dir_body = line.trim_start()[1..].trim();
            let (dir, rest) = split_ident(dir_body);
            if dir == "include"
                && let Some(inc) = parse_include_arg(rest.trim())
            {
                names.push(inc);
            }
        } else if let Some(inc) = parse_fortran_include(first, form) {
            names.push(inc);
        }
    }
    names
}

fn truncate_fixed_code_line(line: &str, form: SourceForm) -> &str {
    let SourceForm::Fixed { line_length } = form else {
        return line;
    };
    if line_length == 0 || line.len() <= line_length {
        return line;
    }
    let has_lead_tab = line.as_bytes().iter().take(6).any(|&b| b == b'\t');
    if has_lead_tab {
        return line;
    }
    let mut end = line_length;
    while end > 0 && !line.is_char_boundary(end) {
        end -= 1;
    }
    &line[..end]
}

fn lookup_include<'a>(files: &'a BTreeMap<String, String>, name: &str) -> Option<&'a str> {
    if let Some(s) = files.get(name) {
        return Some(s.as_str());
    }
    let lower = name.to_ascii_lowercase();
    for (k, v) in files {
        if k.eq_ignore_ascii_case(&lower) {
            return Some(v.as_str());
        }
    }
    None
}

fn parse_include_arg(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.len() < 2 {
        return None;
    }
    let close = match bytes[0] {
        b'"' => b'"',
        b'<' => b'>',
        b'\'' => b'\'',
        _ => return None,
    };
    let end = bytes[1..].iter().position(|&b| b == close)?;
    Some(s[1..1 + end].to_string())
}

fn parse_fortran_include(line: &str, form: SourceForm) -> Option<String> {
    let check = match form {
        SourceForm::Fixed { line_length } => {
            let b = line.as_bytes();
            if b.is_empty() || matches!(b[0], b'c' | b'C' | b'*' | b'!' | b'd' | b'D') {
                return None;
            }
            if let Some(tp) = b[..b.len().min(6)].iter().position(|&c| c == b'\t') {
                if !b[..tp].iter().all(|&c| c == b' ') {
                    return None;
                }
                line[tp + 1..].trim_start()
            } else {
                let trimmed = truncate_fixed_code_line(line, SourceForm::Fixed { line_length });
                if trimmed.len() > 6
                    && trimmed.is_char_boundary(6)
                    && trimmed.as_bytes()[..6].iter().all(|&c| c == b' ')
                {
                    trimmed[6..].trim_start()
                } else {
                    return None;
                }
            }
        }
        SourceForm::Free => line.trim_start(),
    };
    if check.len() < 9
        || !check
            .as_bytes()
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case(b"include"))
    {
        return None;
    }
    let after = &check[7..];
    let first = after.as_bytes().first().copied()?;
    if !first.is_ascii_whitespace() && first != b'\'' && first != b'"' {
        return None;
    }
    let rest = after.trim_start();
    let q = *rest.as_bytes().first()?;
    if q != b'\'' && q != b'"' {
        return None;
    }
    let mut name = String::new();
    let bytes = rest.as_bytes();
    let mut i = 1;
    let mut seg_start = 1;
    while i < bytes.len() {
        if bytes[i] == q {
            name.push_str(&rest[seg_start..i]);
            if i + 1 < bytes.len() && bytes[i + 1] == q {
                name.push(q as char);
                i += 2;
                seg_start = i;
                continue;
            }
            let tail = rest[i + 1..].trim_start();
            if tail.is_empty() || tail.starts_with('!') {
                return Some(name);
            }
            return None;
        }
        i += 1;
    }
    None
}

const MAX_MACRO_DEPTH: usize = 32;
const MAX_MACRO_OUTPUT: usize = 4 * 1024 * 1024;
const MAX_MACRO_STEPS: usize = 65_536;
const MAX_PP_EXPR_DEPTH: usize = 128;
const MAX_PP_TOKENS: usize = 16_384;

#[derive(Default)]
struct MacroBudget {
    steps: usize,
    overflow: bool,
}

impl MacroBudget {
    fn tick(&mut self) -> bool {
        self.steps += 1;
        if self.steps > MAX_MACRO_STEPS {
            self.overflow = true;
            return false;
        }
        true
    }
}

fn push_next_char(src: &str, i: &mut usize, out: &mut String) {
    let ch = src[*i..].chars().next().expect("valid utf-8 boundary");
    out.push(ch);
    *i += ch.len_utf8();
}

fn split_ident(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    (&s[..i], &s[i..])
}

fn copy_quoted_literal_status(src: &str, i: &mut usize, out: &mut String) -> Option<Option<u8>> {
    let bytes = src.as_bytes();
    let &q = bytes.get(*i)?;
    if q != b'\'' && q != b'"' {
        return None;
    }
    out.push(q as char);
    *i += 1;
    while *i < bytes.len() {
        if bytes[*i] == q {
            out.push(q as char);
            *i += 1;
            if *i < bytes.len() && bytes[*i] == q {
                out.push(q as char);
                *i += 1;
            } else {
                return Some(None);
            }
        } else {
            push_next_char(src, i, out);
        }
    }
    Some(Some(q))
}

fn copy_quoted_literal(src: &str, i: &mut usize, out: &mut String) -> bool {
    copy_quoted_literal_status(src, i, out).is_some()
}

fn strip_block_comments(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if copy_quoted_literal(s, &mut i, &mut out) {
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            } else {
                i = bytes.len();
            }
            out.push(' ');
            continue;
        }
        push_next_char(s, &mut i, &mut out);
    }
    out.trim().to_string()
}

fn has_exp_at(bytes: &[u8], idx: usize) -> bool {
    let Some(&e) = bytes.get(idx) else {
        return false;
    };
    if !matches!(e, b'e' | b'E' | b'd' | b'D') {
        return false;
    }
    let mut j = idx + 1;
    if matches!(bytes.get(j), Some(b'+' | b'-')) {
        j += 1;
    }
    bytes.get(j).is_some_and(u8::is_ascii_digit)
}

fn skip_numeric_literal(text: &str, i: &mut usize, out: &mut String) -> bool {
    let bytes = text.as_bytes();
    let start = *i;
    let starts_dot = bytes[start] == b'.' && bytes.get(start + 1).is_some_and(u8::is_ascii_digit);
    if !bytes[start].is_ascii_digit() && !starts_dot {
        return false;
    }
    let mut j = start;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        j += 1;
    }
    if bytes.get(j) == Some(&b'.') {
        let next = bytes.get(j + 1);
        let is_decimal = next.is_some_and(u8::is_ascii_digit)
            || has_exp_at(bytes, j + 1)
            || !next.is_some_and(u8::is_ascii_alphabetic);
        if is_decimal {
            j += 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
        }
    }
    if has_exp_at(bytes, j) {
        j += 1;
        if matches!(bytes.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
    }
    while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
        j += 1;
    }
    out.push_str(&text[start..j]);
    *i = j;
    true
}

fn is_blank_or_bang_comment(code_line: &str, form: SourceForm, has_fixed_tab: bool) -> bool {
    let b = code_line.as_bytes();
    let Some(first_non_ws) = b.iter().position(|&c| !matches!(c, b' ' | b'\t')) else {
        return true;
    };
    if b[first_non_ws] != b'!' {
        return false;
    }
    // In fixed form without a leading tab, column 6 (`idx == 5`) `!` is a continuation marker.
    !form.is_fixed() || has_fixed_tab || first_non_ws != 5
}

fn fixed_cont_prefix_len(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    if let Some(tp) = b[..b.len().min(6)].iter().position(|&c| c == b'\t') {
        if b.get(tp + 1).is_some_and(|c| matches!(c, b'1'..=b'9')) {
            return Some(tp + 2);
        }
        return None;
    }
    if b.len() >= 6
        && line.is_char_boundary(6)
        && b[..5].iter().all(|&c| c == b' ')
        && !matches!(b[5], b' ' | b'0')
    {
        Some(6)
    } else {
        None
    }
}

fn expand_line_macros(
    line: &str,
    macros: &BTreeMap<String, MacroDef>,
    form: SourceForm,
    open_quote: &mut Option<u8>,
    budget: &mut MacroBudget,
) -> String {
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    if form.is_fixed() {
        if let Some(pfx) = fixed_cont_prefix_len(line) {
            out.push_str(&line[..pfx]);
            i = pfx;
        } else {
            *open_quote = None;
        }
    }
    if let Some(q) = *open_quote {
        let bytes = line.as_bytes();
        if !form.is_fixed() {
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                out.push(bytes[i] as char);
                i += 1;
            }
            if bytes.get(i) == Some(&b'&') {
                out.push('&');
                i += 1;
            }
        }
        let mut closed = false;
        while i < bytes.len() {
            if bytes[i] == q {
                out.push(q as char);
                i += 1;
                if bytes.get(i) == Some(&q) {
                    out.push(q as char);
                    i += 1;
                } else {
                    closed = true;
                    break;
                }
            } else {
                push_next_char(line, &mut i, &mut out);
            }
        }
        if closed {
            *open_quote = None;
        } else {
            if !form.is_fixed() && !line.trim_end_matches([' ', '\t']).ends_with('&') {
                *open_quote = None;
            }
            return out;
        }
    }
    let mut active = Vec::new();
    let rest = expand_macros_inner(
        &line[i..],
        macros,
        &mut active,
        0,
        true,
        Some((form, open_quote)),
        budget,
    );
    if budget.overflow || out.len().saturating_add(rest.len()) > MAX_MACRO_OUTPUT {
        budget.overflow = true;
        return String::new();
    }
    out.push_str(&rest);
    out
}

#[allow(clippy::too_many_arguments)]
fn expand_fn_macro_call(
    text: &str,
    ident_end: usize,
    m: &MacroDef,
    params: &[String],
    macros: &BTreeMap<String, MacroDef>,
    active: &mut Vec<String>,
    depth: usize,
    fortran_comments: bool,
    budget: &mut MacroBudget,
) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut j = ident_end;
    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    if j >= bytes.len() || bytes[j] != b'(' {
        return None;
    }
    let (args, after_call) = parse_macro_args(text, j)?;
    if !budget.tick() {
        return Some((String::new(), after_call));
    }
    let mut expanded_args = Vec::with_capacity(args.len().min(params.len()));
    let mut args_bytes = 0usize;
    for a in args.iter().take(params.len()) {
        let ea = expand_macros_inner(a, macros, active, depth + 1, fortran_comments, None, budget);
        if budget.overflow {
            return Some((String::new(), after_call));
        }
        args_bytes = args_bytes.saturating_add(ea.len());
        if args_bytes > MAX_MACRO_OUTPUT {
            budget.overflow = true;
            return Some((String::new(), after_call));
        }
        expanded_args.push(ea);
    }
    let subst = substitute_params(&m.body, params, &expanded_args, fortran_comments, budget);
    Some((subst, after_call))
}

fn expand_macros_inner(
    text: &str,
    macros: &BTreeMap<String, MacroDef>,
    active: &mut Vec<String>,
    depth: usize,
    fortran_comments: bool,
    mut line_quote: Option<(SourceForm, &mut Option<u8>)>,
    budget: &mut MacroBudget,
) -> String {
    if budget.overflow || text.len() > MAX_MACRO_OUTPUT {
        budget.overflow = true;
        return String::new();
    }
    if depth >= MAX_MACRO_DEPTH {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < bytes.len() {
        if budget.overflow || out.len() > MAX_MACRO_OUTPUT {
            budget.overflow = true;
            return String::new();
        }
        if let Some(unclosed) = copy_quoted_literal_status(text, &mut i, &mut out) {
            if let (Some(q), Some((form, oq))) = (unclosed, &mut line_quote)
                && (form.is_fixed() || text.trim_end_matches([' ', '\t']).ends_with('&'))
            {
                **oq = Some(q);
            }
            continue;
        }
        let b = bytes[i];
        if fortran_comments && b == b'!' {
            if out.len().saturating_add(text.len() - i) > MAX_MACRO_OUTPUT {
                budget.overflow = true;
                return String::new();
            }
            out.push_str(&text[i..]);
            break;
        }
        if skip_numeric_literal(text, &mut i, &mut out) {
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &text[start..i];
            if !active.iter().any(|s| s == ident)
                && let Some(m) = macros.get(ident)
            {
                if let Some(params) = &m.params {
                    if let Some((subst, after_call)) = expand_fn_macro_call(
                        text,
                        i,
                        m,
                        params,
                        macros,
                        active,
                        depth,
                        fortran_comments,
                        budget,
                    ) {
                        if budget.overflow {
                            return String::new();
                        }
                        active.push(ident.to_string());
                        let re = expand_macros_inner(
                            &subst,
                            macros,
                            active,
                            depth + 1,
                            fortran_comments,
                            None,
                            budget,
                        );
                        active.pop();
                        if budget.overflow || out.len().saturating_add(re.len()) > MAX_MACRO_OUTPUT
                        {
                            budget.overflow = true;
                            return String::new();
                        }
                        out.push_str(&re);
                        i = after_call;
                        continue;
                    }
                    out.push_str(ident);
                } else {
                    if !budget.tick() {
                        return String::new();
                    }
                    active.push(ident.to_string());
                    let re = expand_macros_inner(
                        &m.body,
                        macros,
                        active,
                        depth + 1,
                        fortran_comments,
                        None,
                        budget,
                    );
                    active.pop();
                    if budget.overflow || out.len().saturating_add(re.len()) > MAX_MACRO_OUTPUT {
                        budget.overflow = true;
                        return String::new();
                    }
                    out.push_str(&re);
                }
            } else {
                out.push_str(ident);
            }
            continue;
        }
        push_next_char(text, &mut i, &mut out);
    }
    if out.len() > MAX_MACRO_OUTPUT {
        budget.overflow = true;
        return String::new();
    }
    out
}

fn parse_macro_args(text: &str, open_paren: usize) -> Option<(Vec<String>, usize)> {
    let bytes = text.as_bytes();
    let mut i = open_paren + 1;
    let mut depth = 1usize;
    let mut args = Vec::new();
    let mut cur_start = i;
    let mut in_quote: Option<u8> = None;

    while i < bytes.len() && depth > 0 {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == q {
                if i + 1 < bytes.len() && bytes[i + 1] == q {
                    i += 2;
                    continue;
                }
                in_quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' => in_quote = Some(b),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let slice = text[cur_start..i].trim();
                    if !args.is_empty() || !slice.is_empty() {
                        args.push(slice.to_string());
                    }
                    return Some((args, i + 1));
                }
            }
            b',' if depth == 1 => {
                args.push(text[cur_start..i].trim().to_string());
                cur_start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn substitute_params(
    body: &str,
    params: &[String],
    args: &[String],
    fortran_comments: bool,
    budget: &mut MacroBudget,
) -> String {
    if budget.overflow {
        return String::new();
    }
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    while i < bytes.len() {
        if out.len() > MAX_MACRO_OUTPUT {
            budget.overflow = true;
            return String::new();
        }
        if copy_quoted_literal(body, &mut i, &mut out) {
            continue;
        }
        let b = bytes[i];
        if fortran_comments && b == b'!' {
            if out.len().saturating_add(body.len() - i) > MAX_MACRO_OUTPUT {
                budget.overflow = true;
                return String::new();
            }
            out.push_str(&body[i..]);
            break;
        }
        if skip_numeric_literal(body, &mut i, &mut out) {
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &body[start..i];
            if let Some(pos) = params.iter().position(|p| p == ident) {
                if let Some(arg) = args.get(pos) {
                    if out.len().saturating_add(arg.len()) > MAX_MACRO_OUTPUT {
                        budget.overflow = true;
                        return String::new();
                    }
                    out.push_str(arg);
                }
            } else {
                out.push_str(ident);
            }
        } else {
            push_next_char(body, &mut i, &mut out);
        }
    }
    if out.len() > MAX_MACRO_OUTPUT {
        budget.overflow = true;
        return String::new();
    }
    out
}

fn eval_if_expr(expr: &str, macros: &BTreeMap<String, MacroDef>, budget: &mut MacroBudget) -> i64 {
    let mut active = Vec::new();
    let mut toks = Vec::new();
    tokenize_pp_expr(expr, macros, &mut active, 0, &mut toks, budget);
    let mut pos = 0;
    parse_pp_or(&toks, &mut pos, 0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PpTok {
    Num(i64),
    LParen,
    RParen,
    Bang,
    Tilde,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitAnd,
    BitXor,
    BitOr,
    And,
    Or,
}

fn tokenize_pp_expr(
    expr: &str,
    macros: &BTreeMap<String, MacroDef>,
    active: &mut Vec<String>,
    depth: usize,
    toks: &mut Vec<PpTok>,
    budget: &mut MacroBudget,
) {
    if depth >= MAX_MACRO_DEPTH || budget.overflow {
        return;
    }
    let bytes = expr.as_bytes();
    let mut i = 0;
    while i < bytes.len() && !budget.overflow {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = if i + 1 < bytes.len() {
                i + 2
            } else {
                bytes.len()
            };
            continue;
        }
        if toks.len() >= MAX_PP_TOKENS {
            budget.overflow = true;
            return;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let raw = expr[start..i].trim_end_matches(['u', 'U', 'l', 'L']);
            let val = if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
                u64::from_str_radix(hex, 16).unwrap_or(0) as i64
            } else if let Some(bin) = raw.strip_prefix("0b").or_else(|| raw.strip_prefix("0B")) {
                u64::from_str_radix(bin, 2).unwrap_or(0) as i64
            } else if raw.len() > 1 && raw.starts_with('0') {
                u64::from_str_radix(&raw[1..], 8).unwrap_or(0) as i64
            } else {
                raw.parse::<u64>().unwrap_or(0) as i64
            };
            toks.push(PpTok::Num(val));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &expr[start..i];
            if ident == "defined" {
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                let paren = if i < bytes.len() && bytes[i] == b'(' {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    true
                } else {
                    false
                };
                let ns = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let mname = &expr[ns..i];
                if paren {
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i] == b')' {
                        i += 1;
                    }
                }
                toks.push(PpTok::Num(i64::from(macros.contains_key(mname))));
            } else if !active.iter().any(|s| s == ident)
                && let Some(m) = macros.get(ident)
            {
                if let Some(params) = &m.params {
                    if let Some((subst, after_call)) = expand_fn_macro_call(
                        expr, i, m, params, macros, active, depth, false, budget,
                    ) {
                        if budget.overflow {
                            return;
                        }
                        active.push(ident.to_string());
                        tokenize_pp_expr(&subst, macros, active, depth + 1, toks, budget);
                        active.pop();
                        i = after_call;
                    } else {
                        toks.push(PpTok::Num(0));
                    }
                } else {
                    if !budget.tick() {
                        return;
                    }
                    active.push(ident.to_string());
                    tokenize_pp_expr(&m.body, macros, active, depth + 1, toks, budget);
                    active.pop();
                }
            } else {
                toks.push(PpTok::Num(0));
            }
            continue;
        }
        let next = bytes.get(i + 1).copied();
        match (b, next) {
            (b'=', Some(b'=')) => {
                toks.push(PpTok::Eq);
                i += 2;
            }
            (b'!', Some(b'=')) => {
                toks.push(PpTok::Ne);
                i += 2;
            }
            (b'<', Some(b'<')) => {
                toks.push(PpTok::Shl);
                i += 2;
            }
            (b'>', Some(b'>')) => {
                toks.push(PpTok::Shr);
                i += 2;
            }
            (b'<', Some(b'=')) => {
                toks.push(PpTok::Le);
                i += 2;
            }
            (b'>', Some(b'=')) => {
                toks.push(PpTok::Ge);
                i += 2;
            }
            (b'&', Some(b'&')) => {
                toks.push(PpTok::And);
                i += 2;
            }
            (b'|', Some(b'|')) => {
                toks.push(PpTok::Or);
                i += 2;
            }
            (b'(', _) => {
                toks.push(PpTok::LParen);
                i += 1;
            }
            (b')', _) => {
                toks.push(PpTok::RParen);
                i += 1;
            }
            (b'!', _) => {
                toks.push(PpTok::Bang);
                i += 1;
            }
            (b'~', _) => {
                toks.push(PpTok::Tilde);
                i += 1;
            }
            (b'+', _) => {
                toks.push(PpTok::Plus);
                i += 1;
            }
            (b'-', _) => {
                toks.push(PpTok::Minus);
                i += 1;
            }
            (b'*', _) => {
                toks.push(PpTok::Star);
                i += 1;
            }
            (b'/', _) => {
                toks.push(PpTok::Slash);
                i += 1;
            }
            (b'%', _) => {
                toks.push(PpTok::Percent);
                i += 1;
            }
            (b'<', _) => {
                toks.push(PpTok::Lt);
                i += 1;
            }
            (b'>', _) => {
                toks.push(PpTok::Gt);
                i += 1;
            }
            (b'&', _) => {
                toks.push(PpTok::BitAnd);
                i += 1;
            }
            (b'^', _) => {
                toks.push(PpTok::BitXor);
                i += 1;
            }
            (b'|', _) => {
                toks.push(PpTok::BitOr);
                i += 1;
            }
            _ => i += 1,
        }
    }
}

fn parse_pp_or(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    if depth > MAX_PP_EXPR_DEPTH {
        return 0;
    }
    let mut lhs = parse_pp_and(toks, pos, depth);
    while toks.get(*pos) == Some(&PpTok::Or) {
        *pos += 1;
        let rhs = parse_pp_and(toks, pos, depth);
        lhs = i64::from(lhs != 0 || rhs != 0);
    }
    lhs
}

fn parse_pp_and(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_bitor(toks, pos, depth);
    while toks.get(*pos) == Some(&PpTok::And) {
        *pos += 1;
        let rhs = parse_pp_bitor(toks, pos, depth);
        lhs = i64::from(lhs != 0 && rhs != 0);
    }
    lhs
}

fn parse_pp_bitor(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_bitxor(toks, pos, depth);
    while toks.get(*pos) == Some(&PpTok::BitOr) {
        *pos += 1;
        lhs |= parse_pp_bitxor(toks, pos, depth);
    }
    lhs
}

fn parse_pp_bitxor(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_bitand(toks, pos, depth);
    while toks.get(*pos) == Some(&PpTok::BitXor) {
        *pos += 1;
        lhs ^= parse_pp_bitand(toks, pos, depth);
    }
    lhs
}

fn parse_pp_bitand(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_eq(toks, pos, depth);
    while toks.get(*pos) == Some(&PpTok::BitAnd) {
        *pos += 1;
        lhs &= parse_pp_eq(toks, pos, depth);
    }
    lhs
}

fn parse_pp_eq(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_rel(toks, pos, depth);
    loop {
        match toks.get(*pos) {
            Some(PpTok::Eq) => {
                *pos += 1;
                let rhs = parse_pp_rel(toks, pos, depth);
                lhs = i64::from(lhs == rhs);
            }
            Some(PpTok::Ne) => {
                *pos += 1;
                let rhs = parse_pp_rel(toks, pos, depth);
                lhs = i64::from(lhs != rhs);
            }
            _ => break,
        }
    }
    lhs
}

fn parse_pp_rel(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_shift(toks, pos, depth);
    loop {
        match toks.get(*pos) {
            Some(PpTok::Lt) => {
                *pos += 1;
                lhs = i64::from(lhs < parse_pp_shift(toks, pos, depth));
            }
            Some(PpTok::Le) => {
                *pos += 1;
                lhs = i64::from(lhs <= parse_pp_shift(toks, pos, depth));
            }
            Some(PpTok::Gt) => {
                *pos += 1;
                lhs = i64::from(lhs > parse_pp_shift(toks, pos, depth));
            }
            Some(PpTok::Ge) => {
                *pos += 1;
                lhs = i64::from(lhs >= parse_pp_shift(toks, pos, depth));
            }
            _ => break,
        }
    }
    lhs
}

fn parse_pp_shift(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_add(toks, pos, depth);
    loop {
        match toks.get(*pos) {
            Some(PpTok::Shl) => {
                *pos += 1;
                let rhs = parse_pp_add(toks, pos, depth);
                lhs = if (0..64).contains(&rhs) {
                    lhs.wrapping_shl(rhs as u32)
                } else {
                    0
                };
            }
            Some(PpTok::Shr) => {
                *pos += 1;
                let rhs = parse_pp_add(toks, pos, depth);
                lhs = if (0..64).contains(&rhs) {
                    lhs.wrapping_shr(rhs as u32)
                } else if lhs < 0 {
                    -1
                } else {
                    0
                };
            }
            _ => break,
        }
    }
    lhs
}

fn parse_pp_add(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_mul(toks, pos, depth);
    loop {
        match toks.get(*pos) {
            Some(PpTok::Plus) => {
                *pos += 1;
                lhs = lhs.wrapping_add(parse_pp_mul(toks, pos, depth));
            }
            Some(PpTok::Minus) => {
                *pos += 1;
                lhs = lhs.wrapping_sub(parse_pp_mul(toks, pos, depth));
            }
            _ => break,
        }
    }
    lhs
}

fn parse_pp_mul(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    let mut lhs = parse_pp_unary(toks, pos, depth);
    loop {
        match toks.get(*pos) {
            Some(PpTok::Star) => {
                *pos += 1;
                lhs = lhs.wrapping_mul(parse_pp_unary(toks, pos, depth));
            }
            Some(PpTok::Slash) => {
                *pos += 1;
                let rhs = parse_pp_unary(toks, pos, depth);
                lhs = if rhs != 0 { lhs.wrapping_div(rhs) } else { 0 };
            }
            Some(PpTok::Percent) => {
                *pos += 1;
                let rhs = parse_pp_unary(toks, pos, depth);
                lhs = if rhs != 0 { lhs.wrapping_rem(rhs) } else { 0 };
            }
            _ => break,
        }
    }
    lhs
}

fn parse_pp_unary(toks: &[PpTok], pos: &mut usize, depth: usize) -> i64 {
    if depth > MAX_PP_EXPR_DEPTH {
        return 0;
    }
    match toks.get(*pos) {
        Some(PpTok::Bang) => {
            *pos += 1;
            i64::from(parse_pp_unary(toks, pos, depth + 1) == 0)
        }
        Some(PpTok::Tilde) => {
            *pos += 1;
            !parse_pp_unary(toks, pos, depth + 1)
        }
        Some(PpTok::Minus) => {
            *pos += 1;
            parse_pp_unary(toks, pos, depth + 1).wrapping_neg()
        }
        Some(PpTok::Plus) => {
            *pos += 1;
            parse_pp_unary(toks, pos, depth + 1)
        }
        Some(PpTok::LParen) => {
            *pos += 1;
            let v = parse_pp_or(toks, pos, depth + 1);
            if toks.get(*pos) == Some(&PpTok::RParen) {
                *pos += 1;
            }
            v
        }
        Some(PpTok::Num(n)) => {
            *pos += 1;
            *n
        }
        _ => 0,
    }
}

/// Replace C `/* ... */` block comments with spaces while preserving line breaks and byte offsets.
fn strip_c_block_comments(src: &str, fixed_form: bool) -> String {
    let bytes = src.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    let mut line_start = true;
    let mut in_line_comment = false;
    let mut quote: Option<u8> = None;
    let mut in_block = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_block {
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                out.push(b' ');
                out.push(b' ');
                i += 2;
                in_block = false;
                line_start = false;
            } else if b == b'\n' {
                out.push(b'\n');
                i += 1;
                line_start = true;
            } else if b == b'\r' {
                out.push(b'\r');
                i += 1;
            } else {
                out.push(b' ');
                i += 1;
            }
            continue;
        }
        if b == b'\n' {
            out.push(b'\n');
            i += 1;
            line_start = true;
            in_line_comment = false;
            quote = None;
            continue;
        }
        if in_line_comment {
            out.push(b);
            i += 1;
            continue;
        }
        if let Some(q) = quote {
            out.push(b);
            i += 1;
            if b == q {
                if bytes.get(i) == Some(&q) {
                    out.push(q);
                    i += 1;
                } else {
                    quote = None;
                }
            }
            continue;
        }
        if line_start && fixed_form && matches!(b, b'c' | b'C' | b'*') {
            in_line_comment = true;
            line_start = false;
            out.push(b);
            i += 1;
            continue;
        }
        line_start = false;
        if b == b'!' {
            in_line_comment = true;
            out.push(b);
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            out.push(b);
            i += 1;
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            in_block = true;
            out.push(b' ');
            out.push(b' ');
            i += 2;
            continue;
        }
        out.push(b);
        i += 1;
    }
    String::from_utf8(out).expect("valid utf-8 after space replacement")
}
