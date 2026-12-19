//! Dual-mode (free-form and fixed-form) Fortran 90/77 lexer.
//!
//! Assembles logical lines (resolving `&` continuations in free-form or column-6
//! continuations in fixed-form), splits `;`-separated statements, captures
//! statement labels, and tokenizes each logical statement.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::diag::{FortranError, Phase};
use super::span::Span;
use super::token::{KindSpec, LogicalStmt, SourceForm, Token, TokenKind};

struct RawLine {
    label: Option<u32>,
    text: String,
    offsets: Vec<u32>,
    start_off: u32,
}

impl RawLine {
    fn push_slice(&mut self, slice: &str, src_start: usize) {
        self.text.push_str(slice);
        for k in 0..slice.len() {
            self.offsets.push((src_start + k) as u32);
        }
    }

    fn push_char(&mut self, ch: char, src_start: usize) {
        self.text.push(ch);
        for k in 0..ch.len_utf8() {
            self.offsets.push((src_start + k) as u32);
        }
    }
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

/// Scan `<n>H` Hollerith prefix starting at digit byte `start`.
/// Returns `Some((n, body_start))` when digits (> 0) are followed by `h`/`H`.
fn scan_hollerith_prefix(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let mut j = start;
    let mut n = 0usize;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        n = n
            .saturating_mul(10)
            .saturating_add((bytes[j] - b'0') as usize);
        j += 1;
    }
    if n > 0 && j < bytes.len() && matches!(bytes[j], b'h' | b'H') {
        Some((n, j + 1))
    } else {
        None
    }
}

fn suppresses_hollerith_prefix(prefix: &[u8]) -> bool {
    let stmt_part = match prefix.iter().rposition(|&c| c == b';') {
        Some(sc) => &prefix[sc + 1..],
        None => prefix,
    };
    let p = stmt_part.trim_ascii();
    if p.eq_ignore_ascii_case(b"do") {
        return true;
    }
    if let Some(colon) = p.iter().position(|&c| c == b':') {
        let lhs = p[..colon].trim_ascii();
        let rhs = p[colon + 1..].trim_ascii();
        if !lhs.is_empty()
            && lhs[0].is_ascii_alphabetic()
            && lhs.iter().all(|&c| is_ident_byte(c))
            && rhs.eq_ignore_ascii_case(b"do")
        {
            return true;
        }
    }
    if let Some(before_star) = p.strip_suffix(b"*") {
        let kw = before_star.trim_ascii();
        if kw.eq_ignore_ascii_case(b"integer")
            || kw.eq_ignore_ascii_case(b"real")
            || kw.eq_ignore_ascii_case(b"complex")
            || kw.eq_ignore_ascii_case(b"logical")
            || kw.eq_ignore_ascii_case(b"character")
        {
            return true;
        }
    }
    false
}

fn hollerith_span_end(bytes: &[u8], seg_start: usize, i: usize, limit: usize) -> Option<usize> {
    if !bytes[i].is_ascii_digit() || (i > seg_start && is_ident_byte(bytes[i - 1])) {
        return None;
    }
    let (n, h_start) = scan_hollerith_prefix(&bytes[..limit], i)?;
    if suppresses_hollerith_prefix(&bytes[seg_start..i]) {
        return None;
    }
    if let Some(p) = bytes[seg_start..i]
        .iter()
        .rposition(|&c| !c.is_ascii_whitespace())
    {
        let abs_p = seg_start + p;
        if bytes[abs_p] == b'.' && !(abs_p > seg_start && bytes[abs_p - 1].is_ascii_alphabetic()) {
            return None;
        }
    }
    let end = h_start.checked_add(n)?;
    (end <= limit).then_some(end)
}

/// Lex a Fortran source file into a sequence of logical statements.
pub fn lex(source: &str, form: SourceForm) -> Result<Vec<LogicalStmt>, Vec<FortranError>> {
    let mut errors = Vec::new();
    let lines = match form {
        SourceForm::Free => assemble_free_lines(source),
        SourceForm::Fixed { line_length } => assemble_fixed_lines(source, line_length),
    };

    let mut stmts = Vec::new();
    let fixed = form.is_fixed();
    for line in lines {
        for piece in split_semicolons(&line) {
            let Some(stmt) = tokenize_statement(&piece, fixed, &mut errors) else {
                continue;
            };
            stmts.push(stmt);
        }
    }

    if errors.is_empty() {
        Ok(stmts)
    } else {
        Err(errors)
    }
}

/// Assemble free-form logical lines, handling `&` continuations (both code and
/// string continuations) and `!` line comments.
fn assemble_free_lines(source: &str) -> Vec<RawLine> {
    let mut out = Vec::new();
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    // Skip UTF-8 BOM if present.
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        pos = 3;
    }

    let mut cur: Option<RawLine> = None;
    let mut in_quote: Option<u8> = None;

    while pos < len {
        let line_start = pos;
        while pos < len && bytes[pos] != b'\n' {
            pos += 1;
        }
        let mut line_end = pos;
        if pos < len && bytes[pos] == b'\n' {
            pos += 1;
        }
        if line_end > line_start && bytes[line_end - 1] == b'\r' {
            line_end -= 1;
        }

        let mut seg_start = line_start;
        // Skip empty / comment-only lines even during continuation (ISO 1539 3.3.1.3).
        let mut s = seg_start;
        while s < line_end && matches!(bytes[s], b' ' | b'\t') {
            s += 1;
        }
        if s == line_end || bytes[s] == b'!' {
            continue;
        }
        if cur.is_some() && bytes[s] == b'&' {
            seg_start = s + 1;
        }

        // Scan segment to locate inline `!` comment (outside quotes) and trailing `&`.
        let mut scan_q = in_quote;
        let mut code_end = line_end;
        let mut i = seg_start;
        while i < line_end {
            let b = bytes[i];
            if let Some(q) = scan_q {
                if b == q {
                    if i + 1 < line_end && bytes[i + 1] == q {
                        i += 2;
                        continue;
                    }
                    scan_q = None;
                }
            } else if b == b'\'' || b == b'"' {
                scan_q = Some(b);
            } else if let Some(end) = hollerith_span_end(bytes, seg_start, i, line_end) {
                i = floor_char_boundary(source, end);
                continue;
            } else if b == b'!' {
                code_end = i;
                break;
            }
            i += 1;
        }

        // Trim trailing whitespace when outside a string literal.
        let mut trimmed_end = code_end;
        if scan_q.is_none() {
            while trimmed_end > seg_start && matches!(bytes[trimmed_end - 1], b' ' | b'\t') {
                trimmed_end -= 1;
            }
        }

        let continued = if scan_q.is_some() {
            // Inside an open character literal, trailing `&` continues the string.
            let mut te = line_end;
            while te > seg_start && matches!(bytes[te - 1], b' ' | b'\t') {
                te -= 1;
            }
            if te > seg_start && bytes[te - 1] == b'&' {
                trimmed_end = te - 1;
                true
            } else {
                false
            }
        } else if trimmed_end > seg_start && bytes[trimmed_end - 1] == b'&' {
            trimmed_end -= 1;
            true
        } else {
            false
        };

        let target = cur.get_or_insert_with(|| RawLine {
            label: None,
            text: String::new(),
            offsets: Vec::new(),
            start_off: line_start as u32,
        });

        target.push_slice(&source[seg_start..trimmed_end], seg_start);

        if continued {
            in_quote = scan_q;
        } else {
            in_quote = None;
            if let Some(finished) = cur.take()
                && !finished.text.trim().is_empty()
            {
                out.push(finished);
            }
        }
    }

    if let Some(finished) = cur.take()
        && !finished.text.trim().is_empty()
    {
        out.push(finished);
    }
    out
}

/// Assemble fixed-form logical lines (columns 1..5 label, column 6 continuation,
/// columns 7..line_length code, column-1 comment indicators, and DEC tab extension).
fn assemble_fixed_lines(source: &str, line_length: usize) -> Vec<RawLine> {
    let mut out = Vec::new();
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        pos = 3;
    }

    let mut cur: Option<RawLine> = None;
    let mut in_quote: Option<u8> = None;

    while pos < len {
        let line_start = pos;
        while pos < len && bytes[pos] != b'\n' {
            pos += 1;
        }
        let mut line_end = pos;
        if pos < len && bytes[pos] == b'\n' {
            pos += 1;
        }
        if line_end > line_start && bytes[line_end - 1] == b'\r' {
            line_end -= 1;
        }

        if line_start == line_end {
            continue;
        }
        let first = bytes[line_start];
        // Column-1 comment lines (`C`, `c`, `*`, `!`, `d`, `D`).
        if matches!(first, b'c' | b'C' | b'*' | b'!' | b'd' | b'D') {
            continue;
        }
        // Check for DEC/gfortran tab-formatted fixed-form line (tab in cols 1..6).
        let tab_pos = (line_start..(line_start + 6).min(line_end)).find(|&k| bytes[k] == b'\t');
        let (is_cont, label, code_start, eff_end) = if let Some(tp) = tab_pos {
            let mut s = line_start;
            while s < line_end && matches!(bytes[s], b' ' | b'\t') {
                s += 1;
            }
            if s == line_end || bytes[s] == b'!' {
                continue;
            }
            let lbl = parse_label_field(&bytes[line_start..tp]);
            let after_tab = tp + 1;
            if after_tab < line_end && matches!(bytes[after_tab], b'1'..=b'9') {
                (true, None, after_tab + 1, line_end)
            } else {
                (false, lbl, after_tab, line_end)
            }
        } else {
            let raw_limit = if line_length == 0 {
                line_end
            } else {
                line_start.saturating_add(line_length).min(line_end)
            };
            let col_limit = floor_char_boundary(source, raw_limit);
            // Blank or `!`-only lines within columns 1..line_length are skipped;
            // column-6 `!` is a continuation indicator rather than a comment.
            let mut s = line_start;
            while s < col_limit && matches!(bytes[s], b' ' | b'\t') {
                s += 1;
            }
            if s == col_limit || (bytes[s] == b'!' && s != line_start + 5) {
                continue;
            }
            let lbl_end = floor_char_boundary(source, (line_start + 5).min(col_limit));
            let lbl = parse_label_field(&bytes[line_start..lbl_end]);
            let cont_char = if line_start + 5 < col_limit {
                bytes[line_start + 5]
            } else {
                b' '
            };
            let is_cont = cont_char != b' ' && cont_char != b'0';
            let code_start = floor_char_boundary(source, (line_start + 6).min(col_limit));
            (is_cont, lbl, code_start, col_limit)
        };

        if !is_cont {
            if let Some(finished) = cur.take()
                && (!finished.text.trim().is_empty() || finished.label.is_some())
            {
                out.push(finished);
            }
            in_quote = None;
            cur = Some(RawLine {
                label,
                text: String::new(),
                offsets: Vec::new(),
                start_off: line_start as u32,
            });
        } else if cur.is_none() {
            cur = Some(RawLine {
                label: None,
                text: String::new(),
                offsets: Vec::new(),
                start_off: line_start as u32,
            });
        }

        let target = cur.as_mut().expect("cur initialized");
        let mut i = code_start;
        while i < eff_end {
            let b = bytes[i];
            if let Some(q) = in_quote {
                if b == q {
                    if i + 1 < eff_end && bytes[i + 1] == q {
                        target.push_char(q as char, i);
                        target.push_char(q as char, i + 1);
                        i += 2;
                        continue;
                    }
                    in_quote = None;
                }
                let ch = source[i..eff_end].chars().next().expect("valid utf-8");
                target.push_char(ch, i);
                i += ch.len_utf8();
            } else if b == b'!' {
                break;
            } else if let Some(end) = hollerith_span_end(bytes, code_start, i, eff_end) {
                let h_end = floor_char_boundary(source, end);
                target.push_slice(&source[i..h_end], i);
                i = h_end;
            } else {
                if b == b'\'' || b == b'"' {
                    in_quote = Some(b);
                }
                let ch = source[i..eff_end].chars().next().expect("valid utf-8");
                target.push_char(ch, i);
                i += ch.len_utf8();
            }
        }
        // In fixed-form, if a character literal remains open at end of a short physical
        // line before column `line_length`, Fortran pads the remainder of the line with spaces.
        if in_quote.is_some() && line_length > 0 && tab_pos.is_none() {
            let physical_cols = eff_end.saturating_sub(line_start);
            if physical_cols < line_length {
                let pad = line_length - physical_cols;
                let off = eff_end.saturating_sub(1) as u32;
                for _ in 0..pad {
                    target.text.push(' ');
                    target.offsets.push(off);
                }
            }
        }
    }

    if let Some(finished) = cur.take()
        && (!finished.text.trim().is_empty() || finished.label.is_some())
    {
        out.push(finished);
    }
    out
}

fn parse_label_field(field: &[u8]) -> Option<u32> {
    let mut val = 0u32;
    let mut any = false;
    for &b in field {
        if b.is_ascii_digit() {
            any = true;
            val = val.saturating_mul(10).saturating_add(u32::from(b - b'0'));
        }
    }
    if any && val > 0 { Some(val) } else { None }
}

/// Split a logical line into `;`-separated statements (ignoring `;` inside quotes).
fn split_semicolons(line: &RawLine) -> Vec<RawLine> {
    let bytes = line.text.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    let mut in_quote: Option<u8> = None;
    let mut first_part = true;

    while i < bytes.len() {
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
        if b == b'\'' || b == b'"' {
            in_quote = Some(b);
            i += 1;
            continue;
        }
        if let Some(end) = hollerith_span_end(bytes, start, i, bytes.len()) {
            i = end;
            continue;
        }
        if b == b';' {
            let sub = &line.text[start..i];
            if !sub.trim().is_empty() || (first_part && line.label.is_some()) {
                let s_off = line.offsets.get(start).copied().unwrap_or(line.start_off);
                parts.push(RawLine {
                    label: if first_part { line.label } else { None },
                    text: sub.to_string(),
                    offsets: line.offsets[start..i].to_vec(),
                    start_off: s_off,
                });
                first_part = false;
            }
            start = i + 1;
        }
        i += 1;
    }

    let tail = &line.text[start..];
    if !tail.trim().is_empty() || (first_part && line.label.is_some()) {
        let s_off = line.offsets.get(start).copied().unwrap_or(line.start_off);
        parts.push(RawLine {
            label: if first_part { line.label } else { None },
            text: tail.to_string(),
            offsets: line.offsets[start..].to_vec(),
            start_off: s_off,
        });
    }
    parts
}

/// Tokenize one logical statement into a [`LogicalStmt`].
fn tokenize_statement(
    line: &RawLine,
    fixed: bool,
    errors: &mut Vec<FortranError>,
) -> Option<LogicalStmt> {
    let text = line.text.as_str();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    let off = |idx: usize| -> u32 {
        line.offsets
            .get(idx)
            .copied()
            .or_else(|| line.offsets.last().map(|&o| o + 1))
            .unwrap_or(line.start_off)
    };

    while i < len && matches!(bytes[i], b' ' | b'\t') {
        i += 1;
    }

    // In free-form, a leading unsigned integer is a statement label.
    let mut label = line.label;
    if !fixed && label.is_none() && i < len && bytes[i].is_ascii_digit() {
        let d_start = i;
        let mut val = 0u32;
        while i < len && bytes[i].is_ascii_digit() {
            val = val
                .saturating_mul(10)
                .saturating_add(u32::from(bytes[i] - b'0'));
            i += 1;
        }
        // Only a label if followed by whitespace and something else.
        if i < len && matches!(bytes[i], b' ' | b'\t') {
            label = Some(val);
            while i < len && matches!(bytes[i], b' ' | b'\t') {
                i += 1;
            }
        } else {
            i = d_start;
        }
    }

    if i >= len {
        // Standalone label with no statement body (rare); ignore.
        return None;
    }

    let stmt_start = off(i);

    // Special-case `FORMAT (...)`: capture format body verbatim if no top-level `=`.
    if let Some((fmt_span, body)) = try_lex_format_stmt(text, i, fixed, &off) {
        let stmt_end = off(len.saturating_sub(1)) + 1;
        return Some(LogicalStmt {
            label,
            tokens: alloc::vec![
                Token::new(TokenKind::Ident(String::from("format")), fmt_span),
                Token::new(
                    TokenKind::FormatSpec(body),
                    Span::new(fmt_span.end, stmt_end)
                ),
            ],
            span: Span::new(stmt_start, stmt_end),
            fixed_form: fixed,
        });
    }

    let mut tokens: Vec<Token> = Vec::new();
    while i < len {
        let b = bytes[i];
        if matches!(b, b' ' | b'\t') {
            i += 1;
            continue;
        }
        let tok_start = off(i);

        // String literal `'...'` or `"..."` (plus optional postfix BOZ `'FF'X`).
        if b == b'\'' || b == b'"' {
            let Some((s, next_i)) = lex_quoted(text, i) else {
                errors.push(FortranError::new(
                    Phase::Lex,
                    Span::new(tok_start, tok_start + 1),
                    "unterminated character literal",
                ));
                return None;
            };
            i = next_i;
            // Check legacy postfix BOZ literal: `'FF'X`, `'77'O`, `'101'B`, `'FF'Z`.
            if i < len
                && matches!(
                    bytes[i],
                    b'b' | b'B' | b'o' | b'O' | b'z' | b'Z' | b'x' | b'X'
                )
                && (i + 1 >= len || !bytes[i + 1].is_ascii_alphanumeric())
                && is_valid_boz_digits(&s, bytes[i])
            {
                let radix = boz_radix(bytes[i]);
                i += 1;
                tokens.push(Token::new(
                    TokenKind::BozLit { radix, digits: s },
                    Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                ));
            } else {
                tokens.push(Token::new(
                    TokenKind::StringLit {
                        value: s,
                        kind: None,
                    },
                    Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                ));
            }
            continue;
        }

        // BOZ prefix literal `B'...'`, `O'...'`, `Z'...'`, `X'...'`.
        if matches!(b, b'b' | b'B' | b'o' | b'O' | b'z' | b'Z' | b'x' | b'X')
            && i + 1 < len
            && matches!(bytes[i + 1], b'\'' | b'"')
        {
            let radix = boz_radix(b);
            let Some((s, next_i)) = lex_quoted(text, i + 1) else {
                errors.push(FortranError::new(
                    Phase::Lex,
                    Span::new(tok_start, tok_start + 2),
                    "unterminated BOZ literal",
                ));
                return None;
            };
            i = next_i;
            tokens.push(Token::new(
                TokenKind::BozLit { radix, digits: s },
                Span::new(tok_start, off(i.saturating_sub(1)) + 1),
            ));
            continue;
        }

        // Identifiers, keywords, or `kind_'string'` character literals.
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
            {
                i += 1;
            }
            // Kind-prefixed string literal: `c_char_'abc'` or `ascii_"abc"`.
            if i < len && matches!(bytes[i], b'\'' | b'"') && i > start + 1 && bytes[i - 1] == b'_'
            {
                let kind_name = text[start..i - 1].to_ascii_lowercase();
                if let Some((s, next_i)) = lex_quoted(text, i) {
                    i = next_i;
                    tokens.push(Token::new(
                        TokenKind::StringLit {
                            value: s,
                            kind: Some(KindSpec::Name(kind_name)),
                        },
                        Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                    ));
                    continue;
                }
            }
            let ident = text[start..i].to_ascii_lowercase();
            tokens.push(Token::new(
                TokenKind::Ident(ident),
                Span::new(tok_start, off(i.saturating_sub(1)) + 1),
            ));
            continue;
        }

        // Numeric literal, Hollerith `nH...`, or integer-kind string `1_'abc'`.
        if b.is_ascii_digit() || (b == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            if b.is_ascii_digit() {
                let suppress_fixed_hollerith = fixed
                    && ((tokens.last().is_some_and(|t| t.is_ident("do"))
                        && (tokens.len() == 1
                            || (tokens.len() == 3 && tokens[1].kind == TokenKind::Colon)))
                        || (tokens.len() == 2
                            && tokens[1].kind == TokenKind::Star
                            && matches!(
                                &tokens[0].kind,
                                TokenKind::Ident(kw)
                                    if matches!(
                                        kw.as_str(),
                                        "integer"
                                            | "real"
                                            | "complex"
                                            | "logical"
                                            | "character"
                                    )
                            )));
                if !suppress_fixed_hollerith
                    && let Some((n, h_start)) = scan_hollerith_prefix(bytes, i)
                {
                    let rem = len.saturating_sub(h_start);
                    let max_pad = if fixed { 256 } else { 0 };
                    if n > rem.saturating_add(max_pad) {
                        errors.push(FortranError::new(
                            Phase::Lex,
                            Span::new(tok_start, off(len.saturating_sub(1)) + 1),
                            format!("Hollerith literal length {n} exceeds remaining line"),
                        ));
                        return None;
                    }
                    let h_end = floor_char_boundary(text, h_start.saturating_add(n).min(len));
                    let mut val = String::from(&text[h_start..h_end]);
                    while val.len() < n {
                        val.push(' ');
                    }
                    i = h_end;
                    tokens.push(Token::new(
                        TokenKind::StringLit {
                            value: val,
                            kind: None,
                        },
                        Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                    ));
                    continue;
                }
                let mut j = i;
                let mut n = 0usize;
                while j < len && bytes[j].is_ascii_digit() {
                    n = n
                        .saturating_mul(10)
                        .saturating_add((bytes[j] - b'0') as usize);
                    j += 1;
                }
                // Check integer-kind string `1_'abc'`.
                if j + 1 < len
                    && bytes[j] == b'_'
                    && matches!(bytes[j + 1], b'\'' | b'"')
                    && let Some((s, next_i)) = lex_quoted(text, j + 1)
                {
                    i = next_i;
                    tokens.push(Token::new(
                        TokenKind::StringLit {
                            value: s,
                            kind: Some(KindSpec::Int(n as i64)),
                        },
                        Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                    ));
                    continue;
                }
            }
            let (tok, next_i) = lex_number(text, i, fixed, tok_start, &off);
            i = next_i;
            tokens.push(tok);
            continue;
        }

        // Dot operators / logical literals / assumed-rank `..`.
        if b == b'.' {
            if bytes.get(i + 1) == Some(&b'.') {
                i += 2;
                tokens.push(Token::new(
                    TokenKind::DotDot,
                    Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                ));
                continue;
            }
            if let Some((kind, next_i)) = try_lex_dot_token(text, i, fixed) {
                i = next_i;
                tokens.push(Token::new(
                    kind,
                    Span::new(tok_start, off(i.saturating_sub(1)) + 1),
                ));
                continue;
            }
            errors.push(FortranError::new(
                Phase::Lex,
                Span::new(tok_start, tok_start + 1),
                "unexpected `.`",
            ));
            i += 1;
            continue;
        }

        // Two-character and single-character punctuation / operators.
        let next = bytes.get(i + 1).copied();
        let (kind, adv) = match (b, next) {
            (b'(', Some(b'/')) => (TokenKind::ArrayOpen, 2),
            (b'/', Some(b')')) => (TokenKind::ArrayClose, 2),
            (b':', Some(b':')) => (TokenKind::DoubleColon, 2),
            (b'=', Some(b'>')) => (TokenKind::Arrow, 2),
            (b'=', Some(b'=')) => (TokenKind::Eq, 2),
            (b'/', Some(b'=')) => (TokenKind::Ne, 2),
            (b'<', Some(b'=')) => (TokenKind::Le, 2),
            (b'>', Some(b'=')) => (TokenKind::Ge, 2),
            (b'*', Some(b'*')) => (TokenKind::Power, 2),
            (b'/', Some(b'/')) => (TokenKind::Concat, 2),
            (b'(', _) => (TokenKind::LParen, 1),
            (b')', _) => (TokenKind::RParen, 1),
            (b'[', _) => (TokenKind::LBracket, 1),
            (b']', _) => (TokenKind::RBracket, 1),
            (b',', _) => (TokenKind::Comma, 1),
            (b':', _) => (TokenKind::Colon, 1),
            (b'%', _) => (TokenKind::Percent, 1),
            (b'=', _) => (TokenKind::Assign, 1),
            (b'+', _) => (TokenKind::Plus, 1),
            (b'-', _) => (TokenKind::Minus, 1),
            (b'*', _) => (TokenKind::Star, 1),
            (b'/', _) => (TokenKind::Slash, 1),
            (b'<', _) => (TokenKind::Lt, 1),
            (b'>', _) => (TokenKind::Gt, 1),
            _ => {
                let ch = text[i..].chars().next().expect("valid utf-8");
                errors.push(FortranError::new(
                    Phase::Lex,
                    Span::new(tok_start, tok_start + ch.len_utf8() as u32),
                    format!("unexpected character `{ch}`"),
                ));
                i += ch.len_utf8();
                continue;
            }
        };
        i += adv;
        tokens.push(Token::new(
            kind,
            Span::new(tok_start, off(i.saturating_sub(1)) + 1),
        ));
    }

    if tokens.is_empty() {
        return None;
    }
    let stmt_end = tokens.last().map_or(stmt_start, |t| t.span.end);
    Some(LogicalStmt {
        label,
        tokens,
        span: Span::new(stmt_start, stmt_end),
        fixed_form: fixed,
    })
}

fn try_lex_format_stmt(
    text: &str,
    start: usize,
    fixed: bool,
    off: &dyn Fn(usize) -> u32,
) -> Option<(Span, String)> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let target = b"format";
    let mut i = start;
    for &tc in target {
        if fixed {
            while i < len && matches!(bytes[i], b' ' | b'\t') {
                i += 1;
            }
        }
        if i >= len || bytes[i].to_ascii_lowercase() != tc {
            return None;
        }
        i += 1;
    }
    let kw_end = i;
    while i < len && matches!(bytes[i], b' ' | b'\t') {
        i += 1;
    }
    if i >= len || bytes[i] != b'(' {
        return None;
    }
    let open = i;
    // Verify balanced parentheses to end of statement with no trailing tokens (rejects `FORMAT(I) = 1`).
    let mut depth = 0usize;
    let mut in_q: Option<u8> = None;
    let mut j = open;
    let mut close = None;
    while j < len {
        let b = bytes[j];
        if let Some(q) = in_q {
            if b == q {
                if j + 1 < len && bytes[j + 1] == q {
                    j += 2;
                    continue;
                }
                in_q = None;
            }
            j += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            in_q = Some(b);
            j += 1;
            continue;
        }
        // Skip Hollerith inside FORMAT so `)` in `1H)` does not close the FORMAT spec.
        if b.is_ascii_digit()
            && (j == 0 || !is_ident_byte(bytes[j - 1]))
            && let Some((n, h_start)) = scan_hollerith_prefix(bytes, j)
        {
            j = h_start.saturating_add(n).min(len);
            continue;
        }
        if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                close = Some(j);
                j += 1;
                break;
            }
        }
        j += 1;
    }
    let close = close?;
    if !text[j..].trim().is_empty() {
        return None;
    }
    let fmt_span = Span::new(off(start), off(kw_end.saturating_sub(1)) + 1);
    Some((fmt_span, text[open + 1..close].to_string()))
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$')
}

fn lex_quoted(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let q = bytes[start];
    let mut i = start + 1;
    let mut seg_start = i;
    let mut s = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b == q {
            s.push_str(&text[seg_start..i]);
            if i + 1 < bytes.len() && bytes[i + 1] == q {
                s.push(q as char);
                i += 2;
                seg_start = i;
                continue;
            }
            return Some((s, i + 1));
        }
        i += 1;
    }
    None
}

fn boz_radix(prefix: u8) -> u8 {
    match prefix.to_ascii_lowercase() {
        b'b' => 2,
        b'o' => 8,
        _ => 16,
    }
}

fn is_valid_boz_digits(s: &str, prefix: u8) -> bool {
    let radix = boz_radix(prefix);
    !s.is_empty()
        && s.bytes().all(|b| match radix {
            2 => matches!(b, b'0' | b'1' | b' '),
            8 => matches!(b, b'0'..=b'7' | b' '),
            _ => b.is_ascii_hexdigit() || b == b' ',
        })
}

/// Peek whether `.` at `dot_idx` begins a dotted operator/literal `.ident.` rather than
/// a decimal point or exponent.
fn is_dot_operator_ahead(bytes: &[u8], dot_idx: usize, fixed: bool) -> bool {
    let len = bytes.len();
    let mut j = dot_idx + 1;
    let mut saw_alpha = false;
    while j < len {
        let b = bytes[j];
        if b.is_ascii_alphabetic() {
            saw_alpha = true;
            j += 1;
        } else if fixed && matches!(b, b' ' | b'\t') {
            j += 1;
        } else if b == b'.' {
            return saw_alpha;
        } else {
            return false;
        }
    }
    false
}

fn lex_number(
    text: &str,
    start: usize,
    fixed: bool,
    tok_start: u32,
    off: &dyn Fn(usize) -> u32,
) -> (Token, usize) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = start;
    let mut buf = String::new();
    let mut is_real = false;
    let mut is_double = false;

    while i < len && bytes[i].is_ascii_digit() {
        buf.push(bytes[i] as char);
        i += 1;
    }

    // Decimal point (must not belong to `.eq.`, `.and.`, etc.).
    if i < len && bytes[i] == b'.' && !is_dot_operator_ahead(bytes, i, fixed) {
        is_real = true;
        buf.push('.');
        i += 1;
        while i < len {
            if bytes[i].is_ascii_digit() {
                buf.push(bytes[i] as char);
                i += 1;
            } else if fixed && matches!(bytes[i], b' ' | b'\t') {
                // In fixed-form, fractional digits may contain spaces (`3.14159 26535D0`).
                let mut k = i;
                while k < len && matches!(bytes[k], b' ' | b'\t') {
                    k += 1;
                }
                if k < len && bytes[k].is_ascii_digit() {
                    i = k;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    // Exponent `E`/`D` (in fixed-form, allow intervening spaces like `1.0 D -5`).
    let mut exp_pos = i;
    if fixed && is_real {
        while exp_pos < len && matches!(bytes[exp_pos], b' ' | b'\t') {
            exp_pos += 1;
        }
    }
    if exp_pos < len && matches!(bytes[exp_pos], b'e' | b'E' | b'd' | b'D') {
        let mut k = exp_pos + 1;
        if fixed {
            while k < len && matches!(bytes[k], b' ' | b'\t') {
                k += 1;
            }
        }
        let sign = if k < len && matches!(bytes[k], b'+' | b'-') {
            let s = bytes[k];
            k += 1;
            if fixed {
                while k < len && matches!(bytes[k], b' ' | b'\t') {
                    k += 1;
                }
            }
            Some(s)
        } else {
            None
        };
        if k < len && bytes[k].is_ascii_digit() {
            is_real = true;
            if matches!(bytes[exp_pos], b'd' | b'D') {
                is_double = true;
            }
            buf.push('e');
            if let Some(s) = sign {
                buf.push(s as char);
            }
            while k < len && bytes[k].is_ascii_digit() {
                buf.push(bytes[k] as char);
                k += 1;
            }
            i = k;
        }
    }

    // Optional kind suffix `_8` or `_dp`.
    let kind = lex_kind_suffix(text, &mut i);
    let span = Span::new(tok_start, off(i.saturating_sub(1)) + 1);
    if is_real {
        // Normalize trailing `.` (e.g. `1.`) so Rust's f64 parser accepts it (`1.0`).
        if buf.ends_with('.') {
            buf.push('0');
        }
        (
            Token::new(
                TokenKind::RealLit {
                    text: buf,
                    is_double,
                    kind,
                },
                span,
            ),
            i,
        )
    } else {
        let value = buf.parse::<i128>().unwrap_or(0);
        (Token::new(TokenKind::IntLit { value, kind }, span), i)
    }
}

fn lex_kind_suffix(text: &str, i: &mut usize) -> Option<KindSpec> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    if *i >= len || bytes[*i] != b'_' {
        return None;
    }
    let start = *i + 1;
    if start >= len {
        return None;
    }
    if bytes[start].is_ascii_digit() {
        let mut j = start;
        let mut v = 0i64;
        while j < len && bytes[j].is_ascii_digit() {
            v = v
                .saturating_mul(10)
                .saturating_add(i64::from(bytes[j] - b'0'));
            j += 1;
        }
        *i = j;
        Some(KindSpec::Int(v))
    } else if bytes[start].is_ascii_alphabetic() {
        let mut j = start;
        while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
            j += 1;
        }
        let name = text[start..j].to_ascii_lowercase();
        *i = j;
        Some(KindSpec::Name(name))
    } else {
        None
    }
}

fn try_lex_dot_token(text: &str, start: usize, fixed: bool) -> Option<(TokenKind, usize)> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    let mut name = String::new();
    while i < len {
        let b = bytes[i];
        if b.is_ascii_alphabetic() {
            name.push(b.to_ascii_lowercase() as char);
            i += 1;
        } else if fixed && matches!(b, b' ' | b'\t') {
            i += 1;
        } else if b == b'.' {
            if name.is_empty() {
                return None;
            }
            i += 1;
            let kind = match name.as_str() {
                "true" => {
                    let k = lex_kind_suffix(text, &mut i);
                    TokenKind::LogicalLit {
                        value: true,
                        kind: k,
                    }
                }
                "false" => {
                    let k = lex_kind_suffix(text, &mut i);
                    TokenKind::LogicalLit {
                        value: false,
                        kind: k,
                    }
                }
                "eq" => TokenKind::Eq,
                "ne" => TokenKind::Ne,
                "lt" => TokenKind::Lt,
                "le" => TokenKind::Le,
                "gt" => TokenKind::Gt,
                "ge" => TokenKind::Ge,
                "not" => TokenKind::Not,
                "and" => TokenKind::And,
                "or" => TokenKind::Or,
                "eqv" => TokenKind::Eqv,
                "neqv" => TokenKind::Neqv,
                _ => TokenKind::DefinedOp(name),
            };
            return Some((kind, i));
        } else {
            return None;
        }
    }
    None
}
