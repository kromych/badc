//! Assembler source text: statement and label splitting, comment
//! stripping, the local-label forms, and the identifier substitution
//! the inline-asm templates run before parsing.

use super::*;

/// Whether `c` may continue a symbol name: an ASCII letter or digit, `_`,
/// `.`, `$`, or a byte above 0x7f, which GNU as reads as part of a multibyte
/// character (a C17 extended identifier spelled in UTF-8).
pub(crate) const fn is_symbol_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'$') || c >= 0x80
}

/// [`is_symbol_byte`] over characters.
pub(crate) const fn is_symbol_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$') || !c.is_ascii()
}

/// Peel the labels leading a statement from the rest of it. Any number of
/// labels may share a statement with the directive or instruction that
/// follows (`1: .irp num,...`), so the first token is not always the
/// directive. Returns the label text, empty when there is none, and the
/// remainder, empty when the statement is labels only.
pub(crate) fn split_leading_labels(s: &str) -> (alloc::vec::Vec<&str>, &str) {
    let mut labels = alloc::vec::Vec::new();
    let mut end = 0usize;
    loop {
        let rest = s[end..].trim_start();
        let off = s.len() - rest.len();
        let name = if rest.starts_with('"') {
            match scan_quoted_symbol(rest) {
                Some((_, len)) => len,
                None => break,
            }
        } else {
            rest.find(|c: char| !is_symbol_char(c))
                .unwrap_or(rest.len())
        };
        if name == 0 || !rest[name..].starts_with(':') {
            break;
        }
        // `name::` is the global-label spelling; both colons belong to it.
        let colons = if rest[name + 1..].starts_with(':') {
            2
        } else {
            1
        };
        labels.push(&rest[..name + colons]);
        end = off + name + colons;
    }
    (labels, s[end..].trim_start())
}

/// Label numbers at and above this mark are interned named labels
/// (`name:` definitions); below it, numeric local labels (`1:`).
pub(crate) const NAMED_LABEL_BASE: u32 = 1 << 31;

/// The definition of label `num` a reference at `site` binds: a named label's
/// only one, a numeric label's next after `site` if `forward`, else its last.
pub fn bind_label(defs: &[(u32, usize)], num: u32, forward: bool, site: usize) -> Option<usize> {
    let mut defs = defs.iter().filter(|&&(n, _)| n == num).map(|&(_, at)| at);
    if num >= NAMED_LABEL_BASE {
        defs.next()
    } else if forward {
        defs.filter(|&at| at > site).min()
    } else {
        defs.filter(|&at| at <= site).max()
    }
}

/// Peel one leading label definition off a statement, returning the label
/// name and the remainder. A name is a symbol name; an all-digit name is a
/// numeric local.
pub(crate) fn split_label_def(piece: &str) -> Option<(&str, &str)> {
    let colon = piece.find(':')?;
    if colon == 0 {
        return None;
    }
    let name = &piece.as_bytes()[..colon];
    let named = !name[0].is_ascii_digit() && name.iter().all(|&c| is_symbol_byte(c));
    if named || name.iter().all(u8::is_ascii_digit) {
        Some((&piece[..colon], &piece[colon + 1..]))
    } else {
        None
    }
}

/// Named labels defined in a template's code text, in definition order --
/// the intern order the `NAMED_LABEL_BASE + index` label numbers use. Both
/// arch parsers and the emitters' section materialization read this, so a
/// reference resolves a name to the same number everywhere.
pub(crate) fn scan_label_names(text: &str) -> alloc::vec::Vec<&str> {
    let mut names: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
    for piece in split_asm_statements(text) {
        let mut p = piece.trim();
        while let Some((name, rest)) = split_label_def(p) {
            if !name.as_bytes()[0].is_ascii_digit() && !names.contains(&name) {
                names.push(name);
            }
            p = rest.trim();
        }
    }
    names
}

/// Give each definition of a numeric local label the template defines more
/// than once a number of its own, and rewrite every `Nb` / `Nf` reference to
/// the definition it binds to: the nearest one before it, or after it, in
/// the text. The section blocks and the deferred replacement region look a
/// label up by number, not by where the reference sits, so after this a
/// number names one definition wherever it is read. The new numbers lie above
/// every number the text names. `None` when no numeric label repeats.
pub(crate) fn number_local_labels_apart(text: &str) -> Option<alloc::string::String> {
    use alloc::collections::BTreeMap;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let mut defs: BTreeMap<u32, u32> = BTreeMap::new();
    let mut top = 0u32;
    for piece in split_asm_statements(text) {
        let mut p = piece.trim();
        while let Some((name, rest)) = split_label_def(p) {
            if digits(name)
                && let Ok(n) = name.parse::<u32>()
            {
                *defs.entry(n).or_default() += 1;
                top = top.max(n);
            }
            p = rest.trim();
        }
    }
    defs.retain(|_, k| *k > 1);
    if defs.is_empty() {
        return None;
    }
    let ident = is_symbol_byte;
    let b = text.as_bytes();
    // A reference may name a number no definition carries; stay above it too.
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            i = quoted_run(b, i).0;
            continue;
        }
        let start = i;
        while i < b.len() && ident(b[i]) {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let tok = &text[start..i];
        if let Some(n) = tok
            .strip_suffix(['b', 'f'])
            .filter(|d| digits(d))
            .and_then(|d| d.parse::<u32>().ok())
        {
            top = top.max(n);
        }
    }
    // The instances of each repeated number, in definition order.
    let mut fresh: BTreeMap<u32, alloc::vec::Vec<u32>> = BTreeMap::new();
    for (&n, &k) in &defs {
        let first = top + 1;
        top += k;
        fresh.insert(n, (first..first + k).collect());
    }
    let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
    let mut out: alloc::vec::Vec<u8> = alloc::vec::Vec::with_capacity(text.len() + 16);
    let (mut i, mut stmt_start) = (0usize, true);
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            let end = quoted_run(b, i).0;
            out.extend_from_slice(&b[i..end]);
            i = end;
            stmt_start = false;
            continue;
        }
        if !ident(c) {
            out.push(c);
            i += 1;
            stmt_start = matches!(c, b'\n' | b';') || (stmt_start && c.is_ascii_whitespace());
            continue;
        }
        let start = i;
        while i < b.len() && ident(b[i]) {
            i += 1;
        }
        let tok = &text[start..i];
        let is_def = stmt_start && b.get(i) == Some(&b':') && b.get(i + 1) != Some(&b':');
        let renamed = if is_def && digits(tok) {
            tok.parse::<u32>().ok().and_then(|n| {
                let names = fresh.get(&n)?;
                let k = seen.entry(n).or_default();
                *k += 1;
                Some(names[*k - 1])
            })
        } else {
            tok.strip_suffix(['b', 'f'])
                .filter(|d| digits(d))
                .and_then(|d| d.parse::<u32>().ok())
                .and_then(|n| {
                    let names = fresh.get(&n)?;
                    let k = seen.get(&n).copied().unwrap_or(0);
                    let at = if tok.ends_with('b') {
                        k.checked_sub(1)?
                    } else {
                        k
                    };
                    names.get(at).copied()
                })
        };
        match renamed {
            Some(m) if is_def => out.extend_from_slice(alloc::format!("{m}").as_bytes()),
            Some(m) => {
                out.extend_from_slice(alloc::format!("{m}{}", &tok[tok.len() - 1..]).as_bytes())
            }
            None => out.extend_from_slice(tok.as_bytes()),
        }
        // A label definition keeps the statement open for another one.
        stmt_start = is_def;
        if is_def {
            out.push(b':');
            i += 1;
        }
    }
    // Only whole tokens were replaced, by ASCII digits, so the text stays UTF-8.
    alloc::string::String::from_utf8(out).ok()
}

/// The first named label a template's code text defines twice. A name has
/// one definition and a second is an error; a numeric local may repeat, and
/// each reference binds by direction.
pub(crate) fn duplicate_label_name(text: &str) -> Option<&str> {
    let mut seen: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
    for piece in split_asm_statements(text) {
        let mut p = piece.trim();
        while let Some((name, rest)) = split_label_def(p) {
            if !name.as_bytes()[0].is_ascii_digit() {
                if seen.contains(&name) {
                    return Some(name);
                }
                seen.push(name);
            }
            p = rest.trim();
        }
    }
    None
}

/// Whether an inline statement describes the frame to unwinders. It has no code
/// bytes, and the bodies of inline assembly get no unwind information.
pub(crate) fn describes_frame(stmt: &str) -> bool {
    stmt.starts_with(".cfi_")
}

/// Split a template into statements at `;` and newlines, with `;` inside a
/// double-quoted run kept (a quoted macro argument carries whole
/// instruction sequences: `M "a; b", ...`). A newline always
/// separates, as a string literal cannot span one.
pub(crate) fn split_asm_statements(text: &str) -> alloc::vec::Vec<&str> {
    if !text.contains('"') {
        return text.split([';', '\n']).collect();
    }
    split_asm_statement_lines(text)
        .into_iter()
        .map(|(_, s)| s)
        .collect()
}

/// [`split_asm_statements`] with the line each statement is on, from 1.
pub(crate) fn split_asm_statement_lines(text: &str) -> alloc::vec::Vec<(u32, &str)> {
    let b = text.as_bytes();
    let mut out = alloc::vec::Vec::new();
    let (mut start, mut line, mut i) = (0usize, 1u32, 0usize);
    while i < b.len() {
        match b[i] {
            b'"' => {
                i = quoted_run(b, i).0;
                continue;
            }
            b'\n' => {
                out.push((line, &text[start..i]));
                start = i + 1;
                line += 1;
            }
            b';' => {
                out.push((line, &text[start..i]));
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push((line, &text[start..]));
    out
}

/// Split off the first whitespace-delimited token and the trimmed remainder.
pub(crate) fn split_first_token(s: &str) -> (&str, &str) {
    match s.find(char::is_whitespace) {
        Some(p) => (&s[..p], s[p..].trim()),
        None => (s, ""),
    }
}

/// Peel a leading `name:` label from a statement. A label ends at the colon
/// and needs no whitespace before the statement that follows, so
/// `name:insn` is a label plus an instruction. Returns the label name and the
/// remainder (leading whitespace trimmed), or `None` when the statement does
/// not begin with a label. A colon reached only after other tokens (an
/// operand's `seg:` or a far branch's `$sel:$off`) leaves whitespace or a
/// sigil in the preceding text, which is not a valid label name.
pub(crate) fn peel_leading_label(stmt: &str) -> Option<(&str, &str)> {
    if stmt.starts_with('"') {
        let (_, len) = scan_quoted_symbol(stmt)?;
        let after = stmt[len..].trim_start();
        let rest = after.strip_prefix(':')?;
        return Some((&stmt[..len], rest.trim_start()));
    }
    let colon = stmt.find(':')?;
    // Whitespace may separate the label from its colon (`0 :`).
    let name = stmt[..colon].trim_end();
    if !is_asm_symbol_name(name) && !is_numeric_label(name) {
        return None;
    }
    Some((name, stmt[colon + 1..].trim_start()))
}

/// An assembler symbol name: identifier characters, not starting with a
/// digit (which would be a local numeric label, not a symbol definition).
pub(crate) fn is_asm_symbol_name(name: &str) -> bool {
    !name.is_empty() && !name.as_bytes()[0].is_ascii_digit() && name.bytes().all(is_symbol_byte)
}

/// A symbol name in double quotes at the start of `s`, a quote in it spelled
/// `\"`: the name with a backslash taking the character after it, and the
/// byte length with both quotes. An empty name, or one running past the
/// line, is not a name.
pub(crate) fn scan_quoted_symbol(s: &str) -> Option<(alloc::string::String, usize)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'"') {
        return None;
    }
    let mut out = alloc::vec::Vec::new();
    let mut i = 1usize;
    while i < b.len() {
        match b[i] {
            b'"' => {
                if out.is_empty() {
                    return None;
                }
                let name = alloc::string::String::from_utf8(out).ok()?;
                return Some((name, i + 1));
            }
            b'\n' => return None,
            b'\\' => {
                i += 1;
                let c = *b.get(i)?;
                if c == b'\n' {
                    return None;
                }
                out.push(c);
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    None
}

/// A bare or double-quoted symbol name, without its quotes.
pub(crate) fn parse_asm_symbol(s: &str) -> Option<alloc::string::String> {
    if s.starts_with('"') {
        let (name, len) = scan_quoted_symbol(s)?;
        (len == s.len()).then_some(name)
    } else if is_asm_symbol_name(s) {
        Some(alloc::string::String::from(s))
    } else {
        None
    }
}

/// A symbol name as the assembler reads it back: bare when it is a bare
/// name, else in double quotes with `"` and `\\` escaped.
pub(crate) fn format_asm_symbol(name: &str) -> alloc::string::String {
    if is_asm_symbol_name(name) {
        return alloc::string::String::from(name);
    }
    let mut out = alloc::string::String::with_capacity(name.len() + 2);
    out.push('"');
    for ch in name.chars() {
        if matches!(ch, '"' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

/// The double-quoted run at `b[start]`: the index past it, and whether its
/// closing quote ends it. A run is a `.ascii` / `.asciz` / `.string` operand,
/// whose bytes are data, a quoted symbol name, which names one symbol, or a
/// quoted macro argument; the scans of the text around it do not read its
/// contents as labels, symbols, separators or comments. A backslash takes
/// the byte after it, and no run spans a line.
pub(crate) fn quoted_run(b: &[u8], start: usize) -> (usize, bool) {
    let mut i = start + 1;
    while i < b.len() {
        match b[i] {
            b'"' => return (i + 1, true),
            b'\n' => break,
            b'\\' if b.get(i + 1).is_some_and(|&c| c != b'\n') => i += 2,
            _ => i += 1,
        }
    }
    (i, false)
}

/// The runs of `text` in order, each with whether it is a double-quoted run
/// ([`quoted_run`]) or the text between two.
pub(crate) fn asm_text_runs(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let b = text.as_bytes();
    let mut i = 0;
    core::iter::from_fn(move || {
        let start = i;
        let quoted = *b.get(i)? == b'"';
        i = if quoted {
            quoted_run(b, i).0
        } else {
            text[i..].find('"').map_or(b.len(), |p| i + p)
        };
        Some((&text[start..i], quoted))
    })
}

/// The first `needle` in `s` outside double-quoted runs.
pub(crate) fn find_unquoted_byte(s: &str, needle: u8) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => i = quoted_run(b, i).0,
            c if c == needle => return Some(i),
            _ => i += 1,
        }
    }
    None
}

/// `s` split on the commas outside double-quoted runs.
pub(crate) fn split_unquoted_commas(s: &str) -> alloc::vec::Vec<&str> {
    let b = s.as_bytes();
    let mut out = alloc::vec::Vec::new();
    let (mut start, mut i) = (0usize, 0usize);
    while i < b.len() {
        match b[i] {
            b'"' => i = quoted_run(b, i).0,
            b',' => {
                out.push(&s[start..i]);
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    out.push(&s[start..]);
    out
}

/// A `symbol, rest` directive argument split at the comma after the symbol,
/// which in double quotes may hold commas of its own; both parts trimmed.
pub(crate) fn split_sym_comma(s: &str) -> Option<(&str, &str)> {
    let t = s.trim();
    let sym_end = if t.starts_with('"') {
        scan_quoted_symbol(t)?.1
    } else {
        t.find(',')?
    };
    let rest = t[sym_end..].trim_start().strip_prefix(',')?.trim();
    Some((t[..sym_end].trim(), rest))
}

/// A `.set` value written as a symbol at a byte offset (`sym`, `sym + 8`,
/// `sym - 4`). The name it assigns is an alias of `sym` at that offset
/// wherever the unit's layout does not place the value itself. `None` for
/// any other expression, including one over the location counter.
pub(crate) fn asm_sym_offset_expr(expr: &str) -> Option<(&str, i64)> {
    let expr = expr.trim();
    let named = |s: &str| is_asm_symbol_name(s) && s != ".";
    if named(expr) {
        return Some((expr, 0));
    }
    let at = expr.find(['+', '-'])?;
    let (sym, rest) = expr.split_at(at);
    let sym = sym.trim();
    let v = parse_raw_int(rest[1..].trim())?;
    named(sym).then(|| (sym, if rest.starts_with('-') { -v } else { v }))
}

/// A local numeric label: all decimal digits (`2`, `14470`). Its
/// definition (`2:`) and references (`2b` / `2f`) are local to one asm
/// instance, so the materializer renames each to a unique symbol.
pub(crate) fn is_numeric_label(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|c| c.is_ascii_digit())
}

/// The assembler's local label prefix on ELF.
pub(crate) const LOCAL_LABEL_PREFIX: &str = ".L";

/// A named label that is an assembler temporary: it stays out
/// of `.symtab` unless `-L` / `--keep-locals` is given, whatever `.type`
/// and `.size` name it, and references to it reduce to its section plus
/// an addend.
pub fn is_local_label(name: &str) -> bool {
    name.starts_with(LOCAL_LABEL_PREFIX)
}

/// Prefix of the name a numeric label in a pushed section is renamed to.
pub(crate) const ASMSEC_LABEL_PREFIX: &str = ".Lc5_asmsec_";

/// Prefix of the name each definition of a multiply-defined numeric
/// label is renamed to.
pub(crate) const MULTIDEF_LABEL_PREFIX: &str = ".Lc5ll_";

/// A stand-in this module generated for a numeric label: a name no source
/// can spell, kept out of `.symtab` even under `-L`.
pub fn is_generated_local_label(name: &str) -> bool {
    name.starts_with(ASMSEC_LABEL_PREFIX) || name.starts_with(MULTIDEF_LABEL_PREFIX)
}

/// Split a numeric-label reference into its digits, dropping a trailing
/// direction suffix (`14472b` / `14471f` -> `14472` / `14471`).
/// Returns `None` when the reference is not a numeric label.
pub(crate) fn numeric_label_digits(name: &str) -> Option<&str> {
    let digits = name.strip_suffix(['b', 'f']).unwrap_or(name);
    is_numeric_label(digits).then_some(digits)
}

/// One local (numeric) label occurrence in a template: a definition
/// (`2:`) or a reference (`2f` / `2b`). `start`..`end` spans the token in the
/// source text -- the digits for a definition (the `:` stays), the digits and
/// the direction letter for a reference.
struct LocalLabelTok<'a> {
    start: usize,
    end: usize,
    num: &'a str,
    /// `Some(forward)` for a reference, `None` for a definition.
    reference: Option<bool>,
}

/// Scan a template for local (numeric) label definitions (`2:`) and
/// references (`2f` / `2b`). A digit run is a label token only at a token
/// boundary -- so `0x1f`, `sym1`, and a fractional `0.5f` are skipped -- and,
/// for a reference, only when the direction letter ends the token (`2foo` is a
/// symbol, not `2f`).
fn scan_local_label_tokens(text: &str) -> alloc::vec::Vec<LocalLabelTok<'_>> {
    let b = text.as_bytes();
    let n = b.len();
    let mut out = alloc::vec::Vec::new();
    let mut i = 0;
    while i < n {
        if b[i] == b'"' {
            i = quoted_run(b, i).0;
            continue;
        }
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let boundary = i == 0 || {
            let p = b[i - 1];
            !is_symbol_byte(p) || p == b'$'
        };
        let ds = i;
        while i < n && b[i].is_ascii_digit() {
            i += 1;
        }
        let de = i;
        if !boundary {
            continue;
        }
        if i < n && (b[i] == b'b' || b[i] == b'f') {
            let ends = i + 1 >= n || !(b[i + 1].is_ascii_alphanumeric() || b[i + 1] == b'_');
            if ends {
                out.push(LocalLabelTok {
                    start: ds,
                    end: i + 1,
                    num: &text[ds..de],
                    reference: Some(b[i] == b'f'),
                });
                i += 1;
                continue;
            }
        }
        // Horizontal whitespace may separate a label from its colon.
        let mut c = i;
        while c < n && (b[c] == b' ' || b[c] == b'\t') {
            c += 1;
        }
        if c < n && b[c] == b':' {
            out.push(LocalLabelTok {
                start: ds,
                end: de,
                num: &text[ds..de],
                reference: None,
            });
        }
    }
    out
}

/// Rewrite local (numeric) labels defined more than once in one asm
/// instance to per-definition unique names, binding each `Nf` / `Nb`
/// reference to the nearest definition in its direction by source position
/// (`f` a greater position, `b` a not-greater one). The rest of the pipeline
/// resolves a label as a single-definition symbol, so this turns the
/// multiple-definition case -- a template reusing `1:` across nested
/// replacement blocks or in a repeated body -- into the handled named-label
/// case. The text is the macro expansion's, where each copy of a repeated body
/// defines its own labels. A number defined once keeps its numeric form (the
/// common case), so the result is `None` when no number is defined more than
/// once.
pub(crate) fn rewrite_multidef_local_labels(text: &str) -> Option<alloc::string::String> {
    let toks = scan_local_label_tokens(text);
    let mut def_counts: alloc::collections::BTreeMap<&str, usize> =
        alloc::collections::BTreeMap::new();
    for t in &toks {
        if t.reference.is_none() {
            *def_counts.entry(t.num).or_default() += 1;
        }
    }
    if def_counts.values().all(|&c| c < 2) {
        return None;
    }
    let uniq = next_asm_instance();
    // Each multiply-defined number's definitions in source order, paired with
    // the unique name assigned to that definition.
    let mut defs: alloc::collections::BTreeMap<
        &str,
        alloc::vec::Vec<(usize, alloc::string::String)>,
    > = alloc::collections::BTreeMap::new();
    for t in &toks {
        if t.reference.is_none() && def_counts[t.num] >= 2 {
            let v = defs.entry(t.num).or_default();
            let name = alloc::format!("{MULTIDEF_LABEL_PREFIX}{uniq}_{}_{}", t.num, v.len());
            v.push((t.start, name));
        }
    }
    let mut out = alloc::string::String::with_capacity(text.len());
    let mut last = 0;
    for t in &toks {
        let Some(list) = defs.get(t.num) else {
            continue; // defined once: keep the numeric form
        };
        let name = match t.reference {
            None => list.iter().find(|(p, _)| *p == t.start).map(|(_, s)| s),
            Some(true) => list
                .iter()
                .filter(|(p, _)| *p > t.start)
                .min_by_key(|(p, _)| *p)
                .map(|(_, s)| s),
            Some(false) => list
                .iter()
                .filter(|(p, _)| *p <= t.start)
                .max_by_key(|(p, _)| *p)
                .map(|(_, s)| s),
        };
        let Some(name) = name else {
            continue; // no definition in the reference's direction: leave it
        };
        out.push_str(&text[last..t.start]);
        out.push_str(name);
        last = t.end;
    }
    out.push_str(&text[last..]);
    Some(out)
}

/// Assembler comment syntax of a target.
///
/// Both targets accept `/* */` block comments anywhere, keep `;` and newline
/// as statement separators, and never strip inside a string literal. They
/// differ in the line-comment characters:
///
/// * x86-64: `#` and `//` start a comment anywhere in a line. `//` is not
///   valid after an operand, so no valid template gives it another meaning.
/// * aarch64: `//` starts a comment anywhere. `#` prefixes an immediate
///   (`mov x0, #1`) and starts a comment only as the first token of a
///   statement, which is where the `#`-prefixed line markers appear.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AsmComments {
    X86,
    A64,
}

/// The text as the assembler reads it: without comments, and on x86 with each register name
/// beside its `%`. `None` when that is the text as it stands.
pub(crate) fn scrub_asm_text(text: &str, syntax: AsmComments) -> Option<alloc::string::String> {
    let stripped = strip_asm_comments(text, syntax);
    let joined = match syntax {
        AsmComments::X86 => join_register_names(stripped.as_deref().unwrap_or(text)),
        AsmComments::A64 => None,
    };
    joined.or(stripped)
}

/// Drops the blanks between a `%` and the name after it, as GNU as does: `(% rdi)` is `(%rdi)`.
/// A `%` after an operand is the remainder operator and stays as it is. The words that start a
/// statement are no operands: a mnemonic with its prefixes, or the name of a directive.
fn join_register_names(text: &str) -> Option<alloc::string::String> {
    if !text.contains("% ") && !text.contains("%\t") {
        return None;
    }
    let b = text.as_bytes();
    let mut out = alloc::string::String::with_capacity(text.len());
    let (mut i, mut copied) = (0, 0);
    // What the statement has so far: only words, a directive's name, an operand just before `i`.
    let (mut only_words, mut directive, mut operand) = (true, false, false);
    while i < b.len() {
        match b[i] {
            b' ' | b'\t' | b'\r' => i += 1,
            b'\n' | b';' => {
                (only_words, directive, operand) = (true, false, false);
                i += 1;
            }
            // A label, whose statement starts after it.
            b':' if only_words => {
                (directive, operand) = (false, false);
                i += 1;
            }
            b'%' => {
                let name = i + 1 + usize::from(b.get(i + 1) == Some(&b'%'));
                let blanks = b[name..].iter().take_while(|c| matches!(c, b' ' | b'\t'));
                let end = name + blanks.count();
                let is_name = b
                    .get(end)
                    .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'\\');
                if end > name && is_name && !operand {
                    out.push_str(&text[copied..name]);
                    copied = end;
                }
                (only_words, operand) = (false, false);
                i = end;
            }
            b'"' => {
                i = quoted_run(b, i).0;
                (only_words, operand) = (false, true);
            }
            b'\'' => {
                i = parse_asm_char_const(b, i).map_or(i + 1, |(_, end)| end);
                (only_words, operand) = (false, true);
            }
            c if is_symbol_byte(c) => {
                let word = b[i..].iter().take_while(|&&c| is_symbol_byte(c)).count();
                operand = !only_words || directive;
                directive |= only_words && c == b'.';
                i += word;
            }
            c => {
                (only_words, operand) = (false, matches!(c, b')' | b']' | b'}'));
                i += 1;
            }
        }
    }
    if copied == 0 {
        return None;
    }
    out.push_str(&text[copied..]);
    Some(out)
}

/// `operands` without the blanks beside punctuation, as GNU as reads them: `%st (1)` is `%st(1)`.
/// One between two words stays, and so does all of a quoted name and of a character.
pub(crate) fn drop_operand_blanks(operands: &str) -> alloc::borrow::Cow<'_, str> {
    let b = operands.as_bytes();
    let is_word = |c: u8| is_symbol_byte(c) && c != b'$' || matches!(c, b'"' | b'\'');
    let is_blank = |c: u8| matches!(c, b' ' | b'\t');
    if !b.iter().any(|&c| is_blank(c)) {
        return alloc::borrow::Cow::Borrowed(operands);
    }
    let mut out = alloc::string::String::with_capacity(operands.len());
    let mut i = 0;
    while i < b.len() {
        let mut end = match b[i] {
            b'"' => quoted_run(b, i).0,
            b'\'' => parse_asm_char_const(b, i).map_or(i + 1, |(_, end)| end),
            _ => i + 1,
        };
        while !operands.is_char_boundary(end) {
            end += 1;
        }
        let beside = |c: Option<&u8>| c.is_none_or(|&c| !is_word(c));
        let next = b[end..].iter().find(|&&c| !is_blank(c));
        if !is_blank(b[i]) {
            out.push_str(&operands[i..end]);
        } else if !beside(next) && !beside(out.as_bytes().last()) {
            out.push(' ');
        }
        i = end;
    }
    alloc::borrow::Cow::Owned(out)
}

/// Strip assembler comments from an inline-asm template. A block comment
/// becomes one space so the tokens around it stay separate; a line comment
/// runs to the newline, which is kept because it separates statements.
/// A block comment's newlines follow the line it ends on.
/// Returns `None` when the template has no comment character.
///
/// Comments go before statement splitting: a line comment swallows any `;`
/// after it, and a `;` or newline inside a block comment does not separate
/// statements.
pub(crate) fn strip_asm_comments(text: &str, syntax: AsmComments) -> Option<alloc::string::String> {
    if !text.contains("/*") && !text.contains("//") && !text.contains('#') {
        return None;
    }
    let b = text.as_bytes();
    let mut out = alloc::string::String::with_capacity(text.len());
    let mut i = 0;
    // A statement starts at the template start and after every separator;
    // leading whitespace and label definitions do not end it, matching GNU
    // as, which comments `1: # text` but rejects `.balign 4 # text`.
    let mut at_stmt_start = true;
    // Everything seen since the statement start is label text or whitespace,
    // so a `:` here closes a label definition rather than ending the start.
    let mut in_label_prefix = true;
    let mut held_newlines = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            let start = i;
            i = quoted_run(b, i).0;
            out.push_str(&text[start..i]);
            at_stmt_start = false;
            in_label_prefix = false;
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            // An unterminated block comment runs to the end of the template.
            let end = text[i + 2..].find("*/").map_or(b.len(), |p| i + 2 + p + 2);
            held_newlines += b[i..end].iter().filter(|&&c| c == b'\n').count();
            i = end;
            out.push(' ');
            continue;
        }
        let line_comment = (c == b'/' && b.get(i + 1) == Some(&b'/'))
            || (c == b'#' && (syntax == AsmComments::X86 || at_stmt_start));
        if line_comment {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'\n' || c == b';' {
            at_stmt_start = true;
            in_label_prefix = true;
        } else if c == b':' && in_label_prefix {
            at_stmt_start = true;
        } else if !c.is_ascii_whitespace() {
            at_stmt_start = false;
            in_label_prefix &= is_symbol_byte(c);
        }
        // A multibyte character is copied whole.
        let len = text[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&text[i..i + len]);
        if c == b'\n' {
            out.extend(core::iter::repeat_n(
                '\n',
                core::mem::take(&mut held_newlines),
            ));
        }
        i += len;
    }
    Some(out)
}

/// True when an extended-asm statement moves no value and lowers to no
/// machine code: it has no output, and after comment stripping the
/// template holds only whitespace and statement separators. Its operand
/// staging -- register saves, captures, input loads, output store-backs
/// -- is then dead and the frame scratch region it would use is not
/// reserved. The IR instruction stays: it still orders memory accesses.
/// The per-arch scratch sizing and emitters share this so the region and
/// the staging agree.
///
/// Operand placement is the statement's effect, not the template's: an
/// input tied to an output (`"0"`, or naming the same fixed register) is
/// loaded into the output's register and that register is stored back to
/// the output object, so the object takes the input's value even from an
/// empty template -- the `RELOC_HIDE` idiom. `Bound` names a register
/// with no object behind it, and `Flags` materializes a `setcc`.
pub(crate) fn asm_statement_is_noop(
    asm: &crate::badc_codegen::ir::AsmBlock,
    syntax: AsmComments,
) -> bool {
    if asm.operands.iter().any(|op| {
        matches!(
            op.constraint,
            crate::badc_codegen::ir::AsmConstraint::Flags(_)
        ) || (op.is_output
            && !matches!(
                op.constraint,
                crate::badc_codegen::ir::AsmConstraint::Bound(_)
            ))
    }) {
        return false;
    }
    let Ok(raw) = core::str::from_utf8(&asm.template) else {
        return false;
    };
    let stripped = strip_asm_comments(raw, syntax);
    let text = stripped.as_deref().unwrap_or(raw);
    text.bytes().all(|b| b.is_ascii_whitespace() || b == b';')
}

/// Whether `name` spells a template label reference: a numeric `Nb` / `Nf`
/// or a name in the template's intern table.
pub(crate) fn is_template_label(name: &str, names: &[&str]) -> bool {
    names.contains(&name) || numeric_label_digits(name).is_some_and(|d| d.len() < name.len())
}

/// The `%cN` / `%PN` operand reference at the start of `s`: its index and
/// its length.
fn const_ref_at(s: &str) -> Option<(u8, usize)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'%') || !matches!(b.get(1), Some(b'c' | b'P')) {
        return None;
    }
    let n = b[2..].iter().take_while(|c| c.is_ascii_digit()).count();
    Some((s.get(2..2 + n)?.parse().ok()?, 2 + n))
}

/// Whether `expr` holds a `%cN` / `%PN` operand reference and every `%` in
/// it starts one.
pub(crate) fn only_const_refs(expr: &str) -> bool {
    let mut refs = expr
        .match_indices('%')
        .map(|(i, _)| const_ref_at(&expr[i..]));
    refs.next().is_some_and(|r| r.is_some()) && refs.all(|r| r.is_some())
}

/// `expr` with each `%cN` / `%PN` replaced by operand N's constant, which
/// GCC prints without punctuation; `Err(N)` for an operand with none.
pub(crate) fn substitute_const_refs(
    expr: &str,
    const_of: &dyn Fn(u8) -> Option<i64>,
) -> Result<alloc::string::String, u8> {
    let mut out = alloc::string::String::with_capacity(expr.len());
    let mut rest = expr;
    while let Some(p) = rest.find('%') {
        out.push_str(&rest[..p]);
        let Some((idx, len)) = const_ref_at(&rest[p..]) else {
            out.push('%');
            rest = &rest[p + 1..];
            continue;
        };
        out.push_str(&alloc::format!("({})", const_of(idx).ok_or(idx)?));
        rest = &rest[p + len..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Whether every leaf of `expr` is a template label or a literal, so the
/// emitted stream settles its value with no relocation.
pub(crate) fn is_template_label_expr(expr: &str, names: &[&str]) -> bool {
    let all = core::cell::Cell::new(true);
    let resolve = |t: &str| {
        all.set(all.get() && is_template_label(t, names));
        Some(AsmExprLeaf::Abs(0))
    };
    let ctx = AsmExprCtx {
        resolve: &resolve,
        const_of: &|_| None,
        lax_div: true,
    };
    eval_asm_value(expr, &ctx).is_ok() && all.get()
}

/// The stream offset a template label reference stands for, under the
/// local-label rule: `Nb` binds to the nearest definition at or before `at`,
/// `Nf` to the nearest after it, a name to its single definition. `names` is
/// the template's intern table.
pub(crate) fn template_label_offset(
    name: &str,
    at: usize,
    label_defs: &[(u32, usize)],
    names: &[&str],
) -> Option<i64> {
    let nearest =
        |num: u32, forward: bool| bind_label(label_defs, num, forward, at).map(|o| o as i64);
    if let Some(idx) = names.iter().position(|&n| n == name) {
        return nearest(NAMED_LABEL_BASE + idx as u32, false);
    }
    let digits = numeric_label_digits(name)?;
    if digits.len() == name.len() {
        return None;
    }
    nearest(digits.parse().ok()?, name.ends_with('f'))
}

/// Substitute each identifier `resolve` knows with its value, leaving other
/// tokens -- numeric literals, unknown symbols, the location counter `.` --
/// as written. Identifier characters are the assembler's: alphanumeric plus
/// `_` / `.` / `$`; `$` continues a name but does not start one, so the AT&T
/// immediate sigil in `$sym` separates from the name it prefixes while a
/// symbol spelled `x$y` stays one token.
pub(crate) fn subst_asm_idents(
    text: &str,
    resolve: &dyn Fn(&str) -> Option<i64>,
) -> alloc::string::String {
    subst_asm_idents_text(text, &|t| resolve(t).map(|v| alloc::format!("{v}")))
}

/// Text-valued form of [`subst_asm_idents`]: the resolver yields the
/// replacement text (a register alias, a folded number).
pub(crate) fn subst_asm_idents_text(
    text: &str,
    resolve: &dyn Fn(&str) -> Option<alloc::string::String>,
) -> alloc::string::String {
    let b = text.as_bytes();
    let ident = is_symbol_byte;
    let ident_start = |c: u8| ident(c) && c != b'$';
    let mut out = alloc::string::String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            let start = i;
            i = quoted_run(b, i).0;
            out.push_str(&text[start..i]);
        } else if ident_start(b[i]) {
            let start = i;
            while i < b.len() && ident(b[i]) {
                i += 1;
            }
            let tok = &text[start..i];
            match resolve(tok) {
                Some(v) => out.push_str(&v),
                None => out.push_str(tok),
            }
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod asm_comment_tests {
    use super::*;

    fn x86(t: &str) -> alloc::string::String {
        strip_asm_comments(t, AsmComments::X86).unwrap_or_else(|| t.into())
    }
    fn a64(t: &str) -> alloc::string::String {
        strip_asm_comments(t, AsmComments::A64).unwrap_or_else(|| t.into())
    }

    #[test]
    fn a_register_name_joins_its_percent_sign() {
        let x86 = |t: &str| scrub_asm_text(t, AsmComments::X86);
        for (text, joined) in [
            ("movq % r8, %%\trax", "movq %r8, %%rax"),
            ("a: push % rbx # x\nrep movsb", "a: push %rbx \nrep movsb"),
            (".cfi_offset % rbp, -16", ".cfi_offset %rbp, -16"),
            (
                ".macro m r\npush % \\r\n.endm",
                ".macro m r\npush %\\r\n.endm",
            ),
        ] {
            assert_eq!(x86(text).as_deref(), Some(joined));
        }
        // The remainder operator, a string, and a character.
        for text in [".long a % b, (a) % b", ".ascii \"% r\"", "cmpb $'%, %al"] {
            assert_eq!(x86(text), None, "{text}");
        }
        assert_eq!(scrub_asm_text("bl % x", AsmComments::A64), None);
    }

    /// A template with no comment character is returned untouched.
    #[test]
    fn no_comment_chars_is_none() {
        assert!(strip_asm_comments("mov %rax, %rbx", AsmComments::X86).is_none());
        assert!(strip_asm_comments("mov x0, x1", AsmComments::A64).is_none());
    }

    /// Block comments are stripped on both targets, including multi-line and
    /// mid-instruction forms, and leave a separator behind.
    #[test]
    fn block_comments_stripped_on_both_targets() {
        assert_eq!(x86("mov %rax, %rbx /* tail */"), "mov %rax, %rbx  ");
        assert_eq!(a64("mov x0, x1 /* tail */"), "mov x0, x1  ");
        // Multi-line: the newline inside the comment does not separate.
        assert_eq!(x86("/* a\nb */ nop"), "  nop");
        // Mid-instruction: the surrounding tokens stay separate.
        assert_eq!(x86("mov %rax,/* c */%rbx"), "mov %rax, %rbx");
        // A `;` inside a block comment does not split a statement.
        assert_eq!(a64("mov x0, x1 /* a ; b */"), "mov x0, x1  ");
        // A block comment spanning a newline joins the statements around it.
        assert_eq!(
            a64("mov x0, x1 /* a\nb */ mov x2, x3"),
            "mov x0, x1   mov x2, x3"
        );
    }

    /// x86-64 takes `#` as a line comment anywhere in the line; the comment
    /// swallows a following `;` because it runs to the newline.
    #[test]
    fn x86_hash_is_a_line_comment() {
        assert_eq!(x86("mov %rax, %rbx # trailing"), "mov %rax, %rbx ");
        assert_eq!(x86("nop # a ; nop\nnop"), "nop \nnop");
        assert_eq!(x86("# whole line\nnop"), "\nnop");
    }

    /// aarch64 takes `#` as the immediate prefix, not a comment, unless it
    /// opens a statement (template start, after a newline, or after a `;`).
    #[test]
    fn a64_hash_is_an_immediate_not_a_comment() {
        assert_eq!(a64("mov x0, #1"), "mov x0, #1");
        assert_eq!(
            a64("movz x3, #0x1234, lsl #16"),
            "movz x3, #0x1234, lsl #16"
        );
        // Statement-opening `#` comments to end of line, leading whitespace
        // included, and swallows a `;` after it.
        assert_eq!(a64("   # lead\nmov x0, #1"), "   \nmov x0, #1");
        assert_eq!(
            a64("mov x0, #1 ; # c ; mov x2, #3\nnop"),
            "mov x0, #1 ; \nnop"
        );
        // A label definition does not end the statement start, so a `#` after
        // one comments; after a directive operand it stays an immediate.
        assert_eq!(a64("1: # c\nmov x0, #1"), "1: \nmov x0, #1");
        assert_eq!(a64("lbl: # c\nmov x0, #1"), "lbl: \nmov x0, #1");
        assert_eq!(
            a64(".balign 4 # not a comment"),
            ".balign 4 # not a comment"
        );
    }

    /// `//` is a line comment on both targets: it is aarch64's comment
    /// character, and on x86-64 it is not valid after an operand, so no
    /// template relies on it.
    #[test]
    fn slash_slash_is_a_line_comment() {
        assert_eq!(a64("mov x0, x1 // tail"), "mov x0, x1 ");
        assert_eq!(x86("mov %rax, %rbx // tail"), "mov %rax, %rbx ");
        assert_eq!(a64("// whole\nmov x0, x1"), "\nmov x0, x1");
    }

    /// `;` separates statements on both targets and is never a comment.
    #[test]
    fn semicolon_is_a_separator_not_a_comment() {
        assert_eq!(x86("nop ; nop # c"), "nop ; nop ");
        assert_eq!(a64("mov x0, #1 ; mov x2, #3"), "mov x0, #1 ; mov x2, #3");
    }

    /// A comment character inside a string literal is data, so a quoted
    /// section name or `.ascii` payload survives intact.
    #[test]
    fn comment_chars_inside_strings_are_kept() {
        assert_eq!(x86(".ascii \"a /* b\""), ".ascii \"a /* b\"");
        assert_eq!(x86(".section \"a#b\",\"a\" # c"), ".section \"a#b\",\"a\" ");
        assert_eq!(a64(".ascii \"x // y\""), ".ascii \"x // y\"");
        // An escaped quote does not end the literal.
        assert_eq!(x86(".ascii \"a\\\" /* b\""), ".ascii \"a\\\" /* b\"");
    }

    /// The condition-code output macro shape from the sweep: a block comment
    /// between two instructions of one template.
    #[test]
    fn block_comment_between_instructions() {
        let t = "btl %2,%1\n\t/* output condition code c*/\n\tsetc %[_cc_c]\n";
        assert_eq!(x86(t), "btl %2,%1\n\t \n\tsetc %[_cc_c]\n");
    }
}

#[cfg(test)]
mod asm_noop_tests {
    use super::*;
    use crate::badc_codegen::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};

    fn block(template: &str, constraints: &[AsmConstraint]) -> AsmBlock {
        AsmBlock {
            template: template.as_bytes().to_vec(),
            operands: constraints
                .iter()
                .map(|&constraint| AsmOperand {
                    constraint,
                    is_output: false,
                    is_rw: false,
                    width: 8,
                    seg: AsmSeg::None,
                    static_arg: false,
                    value: false,
                    volatile_object: false,
                    early_clobber: false,
                    regs: 0,
                })
                .collect(),
            clobber_regs: 0x8,
            clobber_fp_regs: 0,
            late_clobbers: (0, 0),
            clobber_memory: true,
            basic: false,
            volatile: true,
        }
    }

    /// Templates that lower to nothing: empty, whitespace, statement
    /// separators, comments. Operands and clobbers do not change that.
    #[test]
    fn empty_forms_are_noop() {
        for t in ["", " \n\t", ";;\n", "/* note */", "// note", "# note"] {
            let b = block(t, &[AsmConstraint::Reg, AsmConstraint::Bound(5)]);
            assert!(asm_statement_is_noop(&b, AsmComments::X86), "x86 {t:?}");
            assert!(asm_statement_is_noop(&b, AsmComments::A64), "a64 {t:?}");
        }
    }

    /// Any remaining statement text keeps the full lowering, and a flag
    /// output materializes a `setcc` even with an empty template.
    #[test]
    fn content_and_flag_outputs_are_not_noop() {
        assert!(!asm_statement_is_noop(&block("nop", &[]), AsmComments::X86));
        // aarch64 `#` comments only open a statement; here it is an operand.
        assert!(!asm_statement_is_noop(
            &block("mov x0, #1", &[]),
            AsmComments::A64
        ));
        assert!(!asm_statement_is_noop(
            &block("", &[AsmConstraint::Flags(4)]),
            AsmComments::X86
        ));
    }

    /// An output carries a value out of the statement, so the staging
    /// stands even with an empty template: `"=r"(o) : "0"(i)` has to
    /// leave `i` in `o`. A `Bound` output names a register with no
    /// object behind it and keeps the elision.
    #[test]
    fn outputs_are_not_noop() {
        let mut b = block("", &[AsmConstraint::Reg, AsmConstraint::Match(0)]);
        b.operands[0].is_output = true;
        assert!(!asm_statement_is_noop(&b, AsmComments::X86));
        assert!(!asm_statement_is_noop(&b, AsmComments::A64));

        let mut rw = block("", &[AsmConstraint::Reg]);
        rw.operands[0].is_output = true;
        rw.operands[0].is_rw = true;
        assert!(!asm_statement_is_noop(&rw, AsmComments::X86));

        let mut bound = block("", &[AsmConstraint::Bound(4)]);
        bound.operands[0].is_output = true;
        assert!(asm_statement_is_noop(&bound, AsmComments::X86));
    }
}

/// badc's name for a symbol assembly for `format` writes: on Mach-O the
/// file's name ([`crate::badc_codegen::mach_o_name::name`]), except a numeric or `.L`
/// label, which the assembler resolves and keeps out of the object. ELF
/// and PE assembly writes the symbols as they are.
pub fn asm_symbol_name(
    format: crate::badc_codegen::target::BinaryFormat,
    name: &str,
) -> alloc::borrow::Cow<'_, str> {
    if format != crate::badc_codegen::target::BinaryFormat::MachO || is_assembler_local(name) {
        return alloc::borrow::Cow::Borrowed(name);
    }
    crate::badc_codegen::mach_o_name::name(name)
}

/// How assembly for `format` spells badc's symbol `name`, the inverse of
/// [`asm_symbol_name`].
pub fn asm_symbol_spelling(
    format: crate::badc_codegen::target::BinaryFormat,
    name: &str,
) -> alloc::borrow::Cow<'_, str> {
    if format != crate::badc_codegen::target::BinaryFormat::MachO || is_assembler_local(name) {
        return alloc::borrow::Cow::Borrowed(name);
    }
    crate::badc_codegen::mach_o_name::spelling(name)
}

fn is_assembler_local(name: &str) -> bool {
    is_local_label(name) || numeric_label_digits(name).is_some()
}
