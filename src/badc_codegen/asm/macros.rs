//! The assembler's preprocessing layer: constant conditionals, `.macro` /
//! `.rept` / `.irp` expansion with their argument binding, and the
//! subsection split. Runs over the source text before it is parsed
//! into section items.

use super::*;

/// One `.macro` parameter: its name, the `=default` bound when the
/// invocation supplies no argument, and whether `:vararg` makes it swallow
/// the remaining argument text.
#[derive(Clone)]
struct MacroParam {
    name: alloc::string::String,
    default: alloc::string::String,
    vararg: bool,
}

type MacroParams = alloc::vec::Vec<MacroParam>;

/// A local macro defined by `.macro` inside one inline-asm block.
struct AsmMacro {
    params: MacroParams,
    body: alloc::vec::Vec<alloc::string::String>,
    lines: alloc::vec::Vec<u32>,
    /// How often it has been invoked.
    count: u32,
}

/// What the counters of a body stand for where it is expanded.
#[derive(Clone, Copy)]
struct Counters {
    /// `\@`, which only a macro has.
    instance: Option<u32>,
    /// `\+`, the earlier invocations of the macro, or the earlier turns of the repetition.
    earlier: usize,
}

impl Counters {
    /// Those of a repetition's body after `earlier` turns.
    fn turn(earlier: usize) -> Self {
        Self {
            instance: None,
            earlier,
        }
    }
}

/// An error that ends the expansion, recorded in the state's list.
struct ExpandStop;

const MACRO_DEPTH_LIMIT: usize = 64;

/// Expand the assembler macro directives an inline-asm block uses to generate
/// instructions: `.rept`/`.rep`/`.irp`/`.irpc`/`.endr` (repeat),
/// `.macro`/`.endm`/`.purgem`
/// (local macro definition, invocation, removal), `.equ`/`.set` (symbol
/// assignment), and `.inst` (emit an `inst_width`-byte instruction word).
/// `.inst` expressions fold to a `.byte` run, `.double` / `.float` constants
/// to the `.quad` / `.long` of their encoding, macro invocations to their
/// expanded bodies, and `.equ` symbols resolve in every expression. `None`
/// when the template uses none of these (the common case).
///
/// `subst`, given for an extended-asm template, resolves an operand
/// reference (`%0` / `%w0` / `%c0`) to its register-name or constant text,
/// applied across the template before the directives run -- mirroring the
/// compiler substitution that precedes the assembler, so an operand register
/// is concrete before the `.equ` register-number table
/// (`.L__gpr_num_x1 = 1`) resolves it. A basic asm template takes `None`:
/// `%` is an operand reference only in an extended-asm template. The macro
/// and symbol tables are call-local, giving two expansions in one unit the
/// independence of a `.purgem`'d macro.
pub(crate) fn expand_asm_macros(
    text: &str,
    inst_width: usize,
    subst: Option<OperandSubst<'_>>,
) -> Result<AsmExpanded, alloc::string::String> {
    let Some(ex) = expand_macros(text, inst_width, subst, false) else {
        return Ok(AsmExpanded::default());
    };
    let warnings = AsmErrors::split(ex.errors.into_iter().map(|(_, e)| e).collect())?;
    Ok(AsmExpanded {
        text: Some(ex.text),
        warnings: warnings.into_iter().map(|e| e.text).collect(),
    })
}

/// An extended template's operand resolver: a reference (`%0`, `%w0`,
/// `%c0`) to its register or constant text.
pub(crate) type OperandSubst<'a> = &'a dyn Fn(&str) -> Option<alloc::string::String>;

/// A template's expansion, `None` when it needed none, and the warnings its
/// `.warning` directives raised.
#[derive(Debug, Default)]
pub(crate) struct AsmExpanded {
    pub text: Option<alloc::string::String>,
    pub warnings: alloc::vec::Vec<alloc::string::String>,
}

/// As [`expand_asm_macros`], over a unit's file-scope text. Every folded
/// assignment stays in the stream there: an assembly-time assignment is
/// an `SHN_ABS` symbol of the object, and the section layer
/// defines it from the directive. A function body's template is an
/// instruction stream with no carrier for such a symbol, so the entry point
/// above keeps only the assignments a later read needs. The lines a macro
/// invocation, `.rept` or `.irp` expands to come from the invocation's line.
/// The text takes no operand substitution: outside an extended-asm template
/// `%` is an ordinary character, so `%%` stays two.
pub(crate) fn expand_file_asm_macros(text: &str, inst_width: usize) -> Option<AsmPrepared> {
    expand_macros(text, inst_width, None, true)
}

/// The directives the expansion acts on when one leads a statement.
const EXPANDED_DIRECTIVES: &[&str] = &[
    ".irp",
    ".irpc",
    ".rept",
    ".rep",
    ".macro",
    ".purgem",
    ".inst",
    ".inst.n",
    ".inst.w",
    ".double",
    ".float",
    ".single",
    ".equ",
    ".set",
    ".equiv",
    ".unreq",
    ".if",
    ".ifeq",
    ".ifne",
    ".ifgt",
    ".iflt",
    ".ifge",
    ".ifle",
    ".ifc",
    ".ifnc",
    ".ifb",
    ".ifnb",
    ".ifdef",
    ".ifndef",
    ".ifnotdef",
    ".error",
    ".warning",
];

/// The directives whose operands the expansion evaluates, not passes on.
const EVALUATED_DIRECTIVES: &[&str] = &[
    ".rept",
    ".rep",
    ".inst",
    ".inst.n",
    ".inst.w",
    ".equ",
    ".set",
    ".equiv",
    ".if",
    ".ifeq",
    ".ifne",
    ".ifgt",
    ".iflt",
    ".ifge",
    ".ifle",
    ".ifc",
    ".ifnc",
    ".ifb",
    ".ifnb",
    ".ifdef",
    ".ifndef",
    ".ifnotdef",
    ".elseif",
    ".error",
    ".warning",
];

/// Whether the expansion evaluates the operands of the statement `tok rest`:
/// one of [`EVALUATED_DIRECTIVES`] or a `name = expr` assignment.
fn evaluates(tok: &str, rest: &str) -> bool {
    EVALUATED_DIRECTIVES.contains(&tok) || split_assignment(tok, rest).is_some()
}

/// Whether a statement of `text`, its labels aside, is one the expansion
/// acts on: it starts with one of [`EXPANDED_DIRECTIVES`], defines a `.req`
/// alias, or is a `name = expr` assignment. A directive's name elsewhere --
/// in a symbol name such as `bytes.equal`, or in a string -- is not one.
fn needs_expansion(text: &str) -> bool {
    split_asm_statements(text).into_iter().any(|s| {
        let (_, body) = split_leading_labels(s);
        let (tok, rest) = split_first_token(body);
        let name = tok.find('(').map_or(tok, |p| &tok[..p]);
        EXPANDED_DIRECTIVES.contains(&name)
            || rest.starts_with(".req")
            || split_assignment(tok, rest).is_some()
    })
}

fn expand_macros(
    text: &str,
    inst_width: usize,
    subst: Option<OperandSubst<'_>>,
    keep_sets: bool,
) -> Option<AsmPrepared> {
    if !needs_expansion(text) {
        return None;
    }
    let substituted = subst.map(|subst| subst_asm_operands(text, subst));
    let (lines, stmts): (alloc::vec::Vec<u32>, alloc::vec::Vec<alloc::string::String>) =
        split_asm_statement_lines(substituted.as_deref().unwrap_or(text))
            .into_iter()
            .map(|(line, s)| (line, alloc::string::String::from(s.trim())))
            .unzip();
    let mut st = ExpandState {
        keep_sets,
        extended: subst.is_some(),
        exported: asm_exported_names(&stmts),
        forward_set: forward_set_names(&stmts),
        ..Default::default()
    };
    let mut out = alloc::string::String::with_capacity(text.len());
    let _ = expand_statements(&stmts, &lines, &mut st, &mut out, inst_width, 0);
    st.note_line(&out, 0);
    Some(AsmPrepared {
        text: out,
        origin: st.origin,
        errors: st.errors,
    })
}

/// State a macro expansion carries and mutates: the macro table, `.equ`
/// values, `.req` register aliases, and whether `.altmacro` is in effect.
/// Nested expansions share one instance, so a definition or a mode change
/// inside a macro body is visible to what it invokes.
#[derive(Default)]
struct ExpandState {
    macros: alloc::collections::BTreeMap<alloc::string::String, AsmMacro>,
    equ: alloc::collections::BTreeMap<alloc::string::String, i64>,
    aliases: alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
    altmacro: bool,
    /// Whether the text is an extended-asm template, whose `%%` is `%` to
    /// the directives the expansion evaluates.
    extended: bool,
    /// Whether every folded assignment is re-emitted, which the file-scope
    /// stream takes and a function body's does not.
    keep_sets: bool,
    /// Names the unit declares `.globl` / `.global` / `.weak`. A folded
    /// `.set` over one of them stays in the stream so the section parse
    /// defines the absolute symbol the declaration promises; folding it
    /// away would leave the declaration naming nothing.
    exported: alloc::collections::BTreeSet<alloc::string::String>,
    /// Names an earlier statement read before any `.set` assigned them.
    /// Folding such an assignment away would leave that read naming nothing,
    /// so it stays in the stream for the section layer to define.
    forward_set: alloc::collections::BTreeSet<alloc::string::String>,
    /// Names defined by the statements expanded so far, which is what
    /// `.ifdef` answers against: a label, an assignment, or a common block,
    /// in any section, taken only from branches that emit. A declaration
    /// (`.globl`) or a reference to an undefined name defines nothing.
    defined: alloc::collections::BTreeSet<alloc::string::String>,
    /// The input line and macro context of the statement being expanded.
    line: u32,
    ctx: u32,
    /// Where each output line up to output offset `origin_at` came from.
    origin: AsmOrigin,
    origin_at: usize,
    errors: alloc::vec::Vec<(u32, AsmError)>,
}

impl ExpandState {
    fn error(&mut self, text: alloc::string::String) {
        self.report(crate::badc_codegen::diag::Code::ASSEMBLER, text);
    }

    fn report(&mut self, code: crate::badc_codegen::diag::Code, text: alloc::string::String) {
        let e = AsmError {
            line: self.line,
            invoked_at: self.origin.invoked_at(self.ctx),
            text,
            code,
        };
        self.errors.push((self.origin.len() as u32, e));
    }

    fn fatal(&mut self, text: alloc::string::String) -> ExpandStop {
        self.error(text);
        ExpandStop
    }

    /// Attribute the lines written since the last call to `self.line`; go on to `line`.
    fn note_line(&mut self, out: &str, line: u32) {
        let written = out[self.origin_at..]
            .bytes()
            .filter(|&b| b == b'\n')
            .count();
        self.origin.push(self.line, self.ctx, written);
        self.origin_at = out.len();
        self.line = line;
    }

    /// Re-emit a folded assignment the stream still needs: every one where
    /// the name becomes a symbol of the object, else one with external
    /// linkage or one an earlier statement already referenced.
    fn keep_exported_set(&self, name: &str, value: i64, out: &mut alloc::string::String) {
        if self.keep_sets || self.exported.contains(name) || self.forward_set.contains(name) {
            let formatted = format_asm_symbol(name);
            out.push_str(&alloc::format!(".set {formatted}, {value}\n"));
        }
    }
}

/// Names a statement reads before any `.set` / `.equ` assigns them. The
/// expander has no value to substitute at such a read, so it passes the name
/// through and the later assignment has to stay in the stream to define it.
/// A reassignment is not one of these: every read after the first assignment
/// folds, so re-emitting it would put a directive in a stream that only holds
/// instructions.
fn forward_set_names(
    stmts: &[alloc::string::String],
) -> alloc::collections::BTreeSet<alloc::string::String> {
    let ident = is_symbol_char;
    let mut used: alloc::collections::BTreeSet<alloc::string::String> =
        alloc::collections::BTreeSet::new();
    let mut assigned: alloc::collections::BTreeSet<alloc::string::String> =
        alloc::collections::BTreeSet::new();
    let mut out = alloc::collections::BTreeSet::new();
    for s in stmts {
        let (_, body) = split_leading_labels(s);
        let (tok, rest) = split_first_token(body);
        if matches!(tok, ".equ" | ".set" | ".equiv")
            && let Some((raw_sym, _)) = split_sym_comma(rest)
            && let Some(sym) = parse_asm_symbol(raw_sym)
        {
            if used.contains(&sym) && !assigned.contains(&sym) {
                out.insert(sym.clone());
            }
            assigned.insert(sym);
        }
        // The names `body` reads, bare and double-quoted. A string
        // directive's operands are data bytes and read none.
        if is_string_directive(tok) {
            continue;
        }
        let bytes = body.as_bytes();
        let (mut i, mut code) = (0usize, 0usize);
        while i <= bytes.len() {
            if i < bytes.len() && bytes[i] != b'"' {
                i += 1;
                continue;
            }
            used.extend(
                body[code..i]
                    .split(|c: char| !ident(c))
                    .filter(|t| !t.is_empty())
                    .map(alloc::string::String::from),
            );
            if i == bytes.len() {
                break;
            }
            if let Some((qsym, _)) = scan_quoted_symbol(&body[i..]) {
                used.insert(qsym);
            }
            i = quoted_run(bytes, i).0;
            code = i;
        }
    }
    out
}

/// The `.globl` / `.global` / `.weak` names a statement list declares.
fn asm_exported_names(
    stmts: &[alloc::string::String],
) -> alloc::collections::BTreeSet<alloc::string::String> {
    let mut out = alloc::collections::BTreeSet::new();
    for s in stmts {
        let (_, s) = split_leading_labels(s);
        let (tok, rest) = split_first_token(s);
        if matches!(tok, ".globl" | ".global" | ".weak") {
            for name in split_unquoted_commas(rest) {
                if let Some(name) = parse_asm_symbol(name.trim()) {
                    out.insert(name);
                }
            }
        }
    }
    out
}

/// Expand a macro, `.rept` or `.irp` body one level down; a macro body
/// (`invoked`) runs in a context naming the invoking line.
#[allow(clippy::too_many_arguments)]
fn expand_body(
    stmts: &[alloc::string::String],
    lines: &[u32],
    invoked: bool,
    st: &mut ExpandState,
    out: &mut alloc::string::String,
    inst_width: usize,
    depth: usize,
) -> Result<(), ExpandStop> {
    if depth > MACRO_DEPTH_LIMIT {
        let m = alloc::string::String::from("inline asm: macro expansion nested too deep");
        return Err(st.fatal(m));
    }
    let (line, outer) = (st.line, st.ctx);
    st.note_line(out, line);
    if invoked {
        st.ctx = st.origin.enter(line, outer);
    }
    let r = expand_statements(stmts, lines, st, out, inst_width, depth);
    st.note_line(out, line);
    st.ctx = outer;
    r
}

/// `lines` gives each statement's input line. A bad statement's error goes
/// to `st`; an `Err` ends the whole expansion.
fn expand_statements(
    stmts: &[alloc::string::String],
    lines: &[u32],
    st: &mut ExpandState,
    out: &mut alloc::string::String,
    inst_width: usize,
    depth: usize,
) -> Result<(), ExpandStop> {
    // Conditional-assembly stack, evaluated as the macro expands so a `.ifc` /
    // `.if` can test a `.set` symbol or a substituted operand: each frame is
    // (this branch emits, some branch already taken, the `.if` line).
    let mut cond: alloc::vec::Vec<(bool, bool, u32)> = alloc::vec::Vec::new();
    let emitting = |c: &[(bool, bool, u32)]| c.iter().all(|&(on, ..)| on);
    let mut i = 0usize;
    while i < stmts.len() {
        st.note_line(out, lines[i]);
        let s = stmts[i].as_str();
        i += 1;
        if s.is_empty() {
            continue;
        }
        // Labels may share a statement with what follows them
        // (`1: .irp ...`). Peel them so the directive is the first token;
        // one statement each names the same address.
        let (labels, s) = split_leading_labels(s);
        if emitting(&cond) {
            for l in &labels {
                let raw = l.trim_end_matches(':');
                let key = parse_asm_symbol(raw).unwrap_or_else(|| alloc::string::String::from(raw));
                st.defined.insert(key);
                out.push_str(l);
                out.push('\n');
            }
        }
        if s.is_empty() {
            continue;
        }
        let (tok, rest) = split_first_token(s);
        // A common block defines its name, whichever branch below routes the
        // statement itself.
        if emitting(&cond)
            && matches!(tok, ".comm" | ".lcomm")
            && let Some(name) = rest.split(',').next()
        {
            st.defined.insert(alloc::string::String::from(name.trim()));
        }
        // A directive or macro name ends at the first character that
        // cannot be part of one, so no space is needed before a parenthesized
        // operand list: `.inst(expr)`, and a macro invoked in the C-macro
        // spelling (`STACK_FRAME_NON_STANDARD(func)`).
        let (tok, rest) = match tok.find('(') {
            Some(p)
                if (tok.starts_with(".inst") && p >= 5) || st.macros.contains_key(&tok[..p]) =>
            {
                (&tok[..p], &s[p..])
            }
            _ => (tok, rest),
        };
        // A statement the expansion evaluates reads an extended template as
        // GCC outputs it, `%%` as `%`; the text it passes on stays a template
        // for the parser.
        let (raw, output);
        raw = rest;
        let rest = if st.extended && rest.contains("%%") && evaluates(tok, rest) {
            output = rest.replace("%%", "%");
            output.as_str()
        } else {
            rest
        };
        // Conditional directives are tracked whether or not the enclosing
        // branch emits, so nesting stays balanced across dead branches.
        match tok {
            ".if" | ".ifeq" | ".ifne" | ".ifgt" | ".iflt" | ".ifge" | ".ifle" => {
                // A condition over names only the layout can value, guarding
                // branches that emit no bytes: copy the region through so the
                // section layer values it once the labels are placed. The
                // difference is fixed at the `.if` only while the two labels
                // sit in one fixed-size run.
                if emitting(&cond)
                    && cond_reads_symbols(rest, &st.equ)
                    && let Some(next) = cond_region_is_diagnostic_only(stmts, i)
                {
                    for k in i - 1..next {
                        st.note_line(out, lines[k]);
                        out.push_str(&stmts[k]);
                        out.push('\n');
                    }
                    i = next;
                    continue;
                }
                // A condition with no value takes neither branch.
                let frame = if !emitting(&cond) {
                    (false, false, st.line)
                } else {
                    match if_taken(tok, rest, &st.equ) {
                        Ok(taken) => (taken, taken, st.line),
                        Err(m) => {
                            st.error(m);
                            (false, true, st.line)
                        }
                    }
                };
                cond.push(frame);
                continue;
            }
            ".ifc" | ".ifnc" => {
                let taken = emitting(&cond) && ifc_taken(tok, rest);
                cond.push((taken, taken, st.line));
                continue;
            }
            // Blank test: true when the argument is empty after macro
            // substitution (`.ifb \tmp`).
            ".ifb" | ".ifnb" => {
                let taken = emitting(&cond) && (rest.trim().is_empty() == (tok == ".ifb"));
                cond.push((taken, taken, st.line));
                continue;
            }
            // Defined test against what the expansion has defined so far
            // (`.ifdef .Lframe_regcount`, a label an earlier macro expansion
            // placed). The test is one-pass, so a definition further
            // down the stream does not count.
            ".ifdef" | ".ifndef" | ".ifnotdef" => {
                let defined = st.defined.contains(rest.trim());
                let taken = emitting(&cond) && (defined == (tok == ".ifdef"));
                cond.push((taken, taken, st.line));
                continue;
            }
            ".elseif" => {
                let outer = emitting(&cond[..cond.len().saturating_sub(1)]);
                let Some(&mut (_, done, _)) = cond.last_mut() else {
                    st.error(alloc::string::String::from(
                        "inline asm: `.elseif` without `.if`",
                    ));
                    continue;
                };
                let taken = outer
                    && !done
                    && if_taken(".if", rest, &st.equ).unwrap_or_else(|m| {
                        st.error(m);
                        false
                    });
                let f = cond.last_mut().expect("a frame is open");
                f.0 = taken;
                f.1 |= taken;
                continue;
            }
            ".else" => {
                let outer = emitting(&cond[..cond.len().saturating_sub(1)]);
                match cond.last_mut() {
                    Some(f) => {
                        f.0 = outer && !f.1;
                        f.1 = true;
                    }
                    None => st.error(alloc::string::String::from(
                        "inline asm: `.else` without `.if`",
                    )),
                }
                continue;
            }
            ".endif" => {
                if cond.pop().is_none() {
                    st.error(alloc::string::String::from(
                        "inline asm: `.endif` without `.if`",
                    ));
                }
                continue;
            }
            _ => {}
        }
        if !emitting(&cond) {
            // A dead branch: skip it, but consume any macro / repeat body so its
            // `.endm` / `.endr` does not leak into the enclosing stream.
            let skipped = match tok {
                ".macro" => collect_body(stmts, i, ".macro", ".endm"),
                ".irp" | ".irpc" | ".rept" | ".rep" => collect_repeat_body(stmts, i),
                _ => continue,
            };
            i = skipped.map_err(|m| st.fatal(m))?.1;
            continue;
        }
        match tok {
            ".error" => {
                let msg = rest.trim().trim_matches('"');
                st.error(alloc::format!("inline asm: `.error` {msg}"));
            }
            ".warning" => {
                let msg = rest.trim().trim_matches('"');
                st.report(
                    crate::badc_codegen::diag::Code::ASM_WARNING,
                    alloc::format!("`.warning` {msg}"),
                );
            }
            ".macro" => {
                let header = parse_macro_header(rest);
                let (body, next) =
                    collect_body(stmts, i, ".macro", ".endm").map_err(|m| st.fatal(m))?;
                let lines = lines[i..next - 1].to_vec();
                match header {
                    Ok((name, params)) => {
                        st.macros.insert(
                            name,
                            AsmMacro {
                                params,
                                body,
                                lines,
                                count: 0,
                            },
                        );
                    }
                    Err(m) => st.error(m),
                }
                i = next;
            }
            ".endm" => st.error(alloc::string::String::from(
                "inline asm: `.endm` without `.macro`",
            )),
            ".purgem" => {
                let name = rest.trim();
                if st.macros.remove(name).is_none() {
                    st.error(alloc::format!(
                        "inline asm: `.purgem` of undefined macro `{name}`"
                    ));
                }
            }
            // Alternate macro syntax. Only the `%expr` argument evaluation is
            // interpreted; the mode carries into nested expansions, which is
            // where an invocation written inside a macro body reads it.
            ".altmacro" | ".noaltmacro" => st.altmacro = tok == ".altmacro",
            ".irp" | ".irpc" => {
                let header = parse_irp_header(rest, tok == ".irpc");
                let (body, next) = collect_repeat_body(stmts, i).map_err(|m| st.fatal(m))?;
                let body_lines = &lines[i..next - 1];
                i = next;
                let (var, values) = match header {
                    Ok(h) => h,
                    Err(m) => {
                        st.error(m);
                        continue;
                    }
                };
                for (earlier, val) in values.iter().enumerate() {
                    let mut map = alloc::collections::BTreeMap::new();
                    map.insert(var.clone(), val.clone());
                    let turn = Counters::turn(earlier);
                    let (lines, expanded) = subst_body(&body, body_lines, &map, turn);
                    expand_body(&expanded, &lines, false, st, out, inst_width, depth + 1)?;
                }
            }
            ".rept" | ".rep" => {
                let (body, next) = collect_repeat_body(stmts, i).map_err(|m| st.fatal(m))?;
                let body_lines = &lines[i..next - 1];
                i = next;
                let table = &st.equ;
                match eval_asm_expr_with_labels(rest, &|t| table.get(t).copied()) {
                    // An empty body expands to nothing however often.
                    Some(_) if body.iter().all(|s| s.trim().is_empty()) => {}
                    Some(n) => {
                        // The expansion's text is bounded as a section is:
                        // each statement of it lays at least nothing.
                        let text: i64 = body.iter().map(|s| s.len() as i64 + 1).sum();
                        if n.max(0).saturating_mul(text) > super::section::MAX_SECTION_BYTES {
                            return Err(st.fatal(alloc::format!(
                                "inline asm: `.rept {rest}` expands its {text}-character body \
                                 past {:#x} characters",
                                super::section::MAX_SECTION_BYTES
                            )));
                        }
                        let none = alloc::collections::BTreeMap::new();
                        let counts = body.iter().any(|s| s.contains("\\+"));
                        for earlier in 0..n.max(0) as usize {
                            let d = depth + 1;
                            if !counts {
                                expand_body(&body, body_lines, false, st, out, inst_width, d)?;
                                continue;
                            }
                            let turn = Counters::turn(earlier);
                            let (lines, turned) = subst_body(&body, body_lines, &none, turn);
                            expand_body(&turned, &lines, false, st, out, inst_width, d)?;
                        }
                    }
                    // A count over labels (`(662b-661b) / 4`) defers to the
                    // section layer, which knows the offsets; the body
                    // expands once here.
                    None => {
                        out.push_str(".rept ");
                        out.push_str(rest);
                        out.push('\n');
                        expand_body(&body, body_lines, false, st, out, inst_width, depth + 1)?;
                        out.push_str(".endr\n");
                    }
                }
            }
            ".endr" => st.error(alloc::string::String::from(
                "inline asm: `.endr` without `.rept` or `.irp`",
            )),
            ".equ" | ".set" | ".equiv" => {
                // A single-argument `.set` (`.set noreorder`) is not a symbol
                // assignment; pass it through unchanged.
                let Some((raw_sym, expr)) = split_sym_comma(rest) else {
                    out.push_str(s);
                    out.push('\n');
                    continue;
                };
                let key = parse_asm_symbol(raw_sym)
                    .unwrap_or_else(|| alloc::string::String::from(raw_sym));
                st.defined.insert(key.clone());
                let table = &st.equ;
                match eval_asm_expr_with_labels(expr, &|t| table.get(t).copied()) {
                    Some(v) => {
                        st.equ.insert(key.clone(), v);
                        st.keep_exported_set(&key, v, out);
                    }
                    None if bind_register_equate(
                        &key,
                        expr,
                        split_sym_comma(raw).map_or(expr, |(_, e)| e),
                        st,
                    ) => {}
                    // A value the expander cannot fold names a symbol or reads
                    // the location counter; neither is known before layout, so
                    // pass it through for the section parser.
                    None => {
                        out.push_str(s);
                        out.push('\n');
                    }
                }
            }
            ".inst" | ".inst.n" | ".inst.w" => {
                for arg in split_top_commas(rest) {
                    let table = &st.equ;
                    let Some(v) = eval_asm_expr_with_labels(arg, &|t| table.get(t).copied()) else {
                        st.error(alloc::format!(
                            "inline asm: `.inst` operand `{arg}` is not constant"
                        ));
                        break;
                    };
                    let bytes = (v as u64).to_le_bytes();
                    out.push_str(INST_BYTES_DIRECTIVE);
                    out.push(' ');
                    for (k, b) in bytes.iter().take(inst_width).enumerate() {
                        if k > 0 {
                            out.push_str(", ");
                        }
                        out.push_str(&alloc::format!("0x{b:02x}"));
                    }
                    out.push('\n');
                }
            }
            // IEEE 754 binary64 (`.double`) and binary32 (`.float`, `.single`)
            // constants, laid as the integer directive of their width.
            ".double" | ".float" | ".single" => {
                let double = tok == ".double";
                let mut words = alloc::vec::Vec::new();
                for arg in split_top_commas(rest).into_iter().map(str::trim) {
                    let bits = if double {
                        arg.parse::<f64>().ok().map(f64::to_bits)
                    } else {
                        arg.parse::<f32>().ok().map(|v| u64::from(v.to_bits()))
                    };
                    match bits {
                        Some(b) => words.push(alloc::format!("{b:#x}")),
                        None if arg.is_empty() => {}
                        None => st.error(alloc::format!(
                            "inline asm: `{tok}` operand `{arg}` is not a floating-point constant"
                        )),
                    }
                }
                if !words.is_empty() {
                    let int = if double { ".quad" } else { ".long" };
                    out.push_str(&alloc::format!("{int} {}\n", words.join(", ")));
                }
            }
            ".unreq" => {
                st.aliases.remove(rest.trim());
            }
            _ => {
                // `name = expr`: the assignment spelling of `.set`.
                // A foldable value joins the symbol table; one over
                // locations is rewritten to `.set` for the section parser.
                if let Some((aname, aexpr)) = split_assignment(tok, rest) {
                    let aexpr = aexpr.trim();
                    let raw_expr = split_assignment(tok, raw).map(|(_, e)| e);
                    let raw_expr = raw_expr.as_deref().map_or(aexpr, str::trim);
                    st.defined.insert(alloc::string::String::from(aname));
                    let table = &st.equ;
                    match eval_asm_expr_with_labels(aexpr, &|t| table.get(t).copied()) {
                        Some(v) => {
                            st.equ.insert(alloc::string::String::from(aname), v);
                            st.keep_exported_set(aname, v, out);
                        }
                        None if bind_register_equate(aname, aexpr, raw_expr, st) => {}
                        None => {
                            out.push_str(&alloc::format!(".set {aname}, {aexpr}\n"));
                        }
                    }
                    continue;
                }
                // `alias .req reg` defines a register alias; every later
                // identifier use of the alias substitutes the register.
                if let Some(reg) = rest.strip_prefix(".req").and_then(|r| {
                    let reg = r.trim();
                    (r.starts_with(char::is_whitespace) && !reg.is_empty()).then_some(reg)
                }) {
                    let resolved = st.aliases.get(reg).cloned();
                    st.aliases.insert(
                        alloc::string::String::from(tok),
                        resolved.unwrap_or_else(|| alloc::string::String::from(reg)),
                    );
                } else if st.macros.contains_key(tok) {
                    // Bind arguments to parameters, then expand and re-process
                    // the body (which may define, invoke, or purge st.macros).
                    // Each invocation takes a fresh `\@` instance number.
                    let counters = st.macros.get_mut(tok).map_or(Counters::turn(0), |def| {
                        def.count += 1;
                        Counters {
                            instance: Some(next_asm_instance()),
                            earlier: def.count as usize - 1,
                        }
                    });
                    let def = &st.macros[tok];
                    let equ = |t: &str| st.equ.get(t).map(|v| alloc::format!("{v}"));
                    let evaluate = |e: &str| eval_const_expr(&subst_asm_idents_text(e, &equ));
                    let evaluate = st.altmacro.then_some(&evaluate as Evaluate<'_>);
                    let map = bind_macro_args(&def.params, rest, evaluate);
                    let (lines, expanded) = subst_body(&def.body, &def.lines, &map, counters);
                    expand_body(&expanded, &lines, true, st, out, inst_width, depth + 1)?;
                } else {
                    // A pass-through line. Resolve any `.equ` symbol and
                    // register alias so a `.short`/`.long` value (the
                    // exception-table register field) is constant and an
                    // aliased operand names its register when the section
                    // pass reads it. An alias with an arrangement suffix
                    // (`cbciv.16b`) substitutes the register part.
                    if st.equ.is_empty() && st.aliases.is_empty() {
                        out.push_str(s);
                    } else {
                        out.push_str(&subst_asm_idents_text(s, &|t| {
                            if let Some(a) = st.aliases.get(t) {
                                return Some(a.clone());
                            }
                            if let Some((head, tail)) = t.split_once('.')
                                && let Some(a) = st.aliases.get(head)
                            {
                                return Some(alloc::format!("{a}.{tail}"));
                            }
                            st.equ.get(t).map(|v| alloc::format!("{v}"))
                        }));
                    }
                    out.push('\n');
                }
            }
        }
    }
    if let Some(&(.., line)) = cond.first() {
        st.line = line;
        st.error(alloc::string::String::from(
            "inline asm: unterminated `.if` in macro expansion",
        ));
    }
    Ok(())
}

/// A statement's `name = expr` or `name=expr`, the assignment spelling of
/// `.set`, from its first token and the rest: the name and the expression.
/// `==` is a comparison.
fn split_assignment<'a>(tok: &'a str, rest: &str) -> Option<(&'a str, alloc::string::String)> {
    if is_asm_symbol_name(tok) {
        rest.strip_prefix('=')
            .filter(|r| !r.starts_with('='))
            .map(|e| (tok, alloc::string::String::from(e.trim())))
    } else {
        tok.split_once('=')
            .filter(|(n, e)| is_asm_symbol_name(n) && !e.starts_with('='))
            .map(|(n, e)| (n, alloc::format!("{e} {rest}")))
    }
}

/// `name = %reg` / `.set name, %reg`: the register equate, the same
/// binding `name .req reg` makes. Records the alias, spelled as `raw`, the
/// value as the template writes it, and reports that the assignment defined
/// no symbol; a value that is neither a register name nor an established
/// alias leaves the assignment for the section parser.
fn bind_register_equate(name: &str, expr: &str, raw: &str, st: &mut ExpandState) -> bool {
    let reg = match st.aliases.get(expr) {
        Some(r) => r.clone(),
        None => {
            let bare = expr.strip_prefix('%').unwrap_or("");
            if bare.is_empty() || !bare.bytes().all(|c| c.is_ascii_alphanumeric()) {
                return false;
            }
            // The alias substitutes into text the parser reads, so it keeps
            // the template's spelling.
            alloc::string::String::from(raw)
        }
    };
    st.aliases.insert(alloc::string::String::from(name), reg);
    true
}

/// Whether an `.if`-family directive takes its branch: evaluate the
/// condition expression against the current `.set` symbol table and apply the
/// directive's relation to zero.
fn if_taken(
    tok: &str,
    rest: &str,
    equ: &alloc::collections::BTreeMap<alloc::string::String, i64>,
) -> Result<bool, alloc::string::String> {
    let v = eval_asm_expr_with_labels(rest, &|t| equ.get(t).copied())
        .ok_or_else(|| alloc::format!("inline asm: non-constant `{tok}` condition `{rest}`"))?;
    asm_if_relation(tok, v)
}

/// The relation to zero a `.if`-family directive applies to its condition's
/// value.
pub(crate) fn asm_if_relation(tok: &str, v: i64) -> Result<bool, alloc::string::String> {
    Ok(match tok {
        ".ifeq" => v == 0,
        ".ifne" | ".if" => v != 0,
        ".ifgt" => v > 0,
        ".iflt" => v < 0,
        ".ifge" => v >= 0,
        ".ifle" => v <= 0,
        _ => {
            return Err(alloc::format!(
                "inline asm: unsupported conditional `{tok}`"
            ));
        }
    })
}

/// Whether a `.if` condition reads a name the expansion cannot value: a
/// label, or a symbol defined elsewhere in the unit. Numeric literals,
/// assignments the expansion has made, and the register text a `%`-prefixed
/// name spells are all valued here.
fn cond_reads_symbols(
    rest: &str,
    equ: &alloc::collections::BTreeMap<alloc::string::String, i64>,
) -> bool {
    let b = rest.as_bytes();
    let ident = is_symbol_byte;
    let mut i = 0usize;
    while i < b.len() {
        if !ident(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && ident(b[i]) {
            i += 1;
        }
        let tok = &rest[start..i];
        let register_text = start > 0 && b[start - 1] == b'%';
        let numeric = tok.as_bytes()[0].is_ascii_digit()
            && numeric_label_digits(tok).is_none_or(|d| d.len() == tok.len())
            && parse_asm_number(tok).is_some();
        if !register_text && !numeric && !equ.contains_key(tok) {
            return true;
        }
    }
    false
}

/// Statement index just past the `.endif` of a conditional region whose
/// branches emit no bytes, so its outcome cannot change the section layout
/// and the condition may be valued after it. `from` is the statement after
/// the `.if`. `None` when a branch emits, or when the region nests another
/// conditional, whose liveness the outer condition would decide.
fn cond_region_is_diagnostic_only(stmts: &[alloc::string::String], from: usize) -> Option<usize> {
    for (n, s) in stmts.iter().enumerate().skip(from) {
        let (labels, s) = split_leading_labels(s);
        if !labels.is_empty() {
            return None;
        }
        if s.is_empty() {
            continue;
        }
        match split_first_token(s).0 {
            ".endif" => return Some(n + 1),
            ".error" | ".warning" | ".else" | ".elseif" => {}
            _ => return None,
        }
    }
    None
}

/// Whether an `.ifc` / `.ifnc` string-comparison takes its branch. The
/// two arguments are separated by a comma and compared after trimming
/// surrounding whitespace (`.ifc %eax, %eax`).
fn ifc_taken(tok: &str, rest: &str) -> bool {
    let (a, b) = match rest.split_once(',') {
        Some((a, b)) => (a.trim(), b.trim()),
        None => (rest.trim(), ""),
    };
    (a == b) == (tok == ".ifc")
}

/// Replace each character constant in a macro argument with its numeric
/// value (`m 'r'` binds `114`).
fn fold_char_consts(a: &str) -> alloc::string::String {
    if !a.contains('\'') {
        return alloc::string::String::from(a);
    }
    let b = a.as_bytes();
    let mut out = alloc::string::String::with_capacity(a.len());
    let mut i = 0usize;
    while i < b.len() {
        match parse_asm_char_const(b, i) {
            Some((v, next)) => {
                out.push_str(&alloc::format!("{v}"));
                i = next;
            }
            None => {
                out.push(b[i] as char);
                i += 1;
            }
        }
    }
    out
}

/// Strip one level of enclosing double quotes from a macro / `.irp`
/// argument.
fn unquote_arg(a: &str) -> &str {
    a.strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(a)
}

/// Gives an absolute expression its value.
type Evaluate<'a> = &'a dyn Fn(&str) -> Option<i64>;

/// Bind a macro invocation's arguments to its parameters. A `key=value`
/// argument whose key names a parameter binds by keyword; the rest fill the
/// still-unbound parameters positionally, in order. An enclosing quote pair
/// is stripped from each bound value. An unsupplied parameter binds to its
/// `=default`, or to the empty string; a `:vararg` parameter takes the whole
/// remaining argument text.
fn bind_macro_args(
    params: &MacroParams,
    rest: &str,
    evaluate: Option<Evaluate<'_>>,
) -> alloc::collections::BTreeMap<alloc::string::String, alloc::string::String> {
    let args = split_macro_args(rest);
    // Under `.altmacro` a `%`-led argument is an expression that `evaluate`
    // gives the value of at the invocation, bound as its decimal value. A
    // `:vararg` parameter takes the raw text, so this applies only where a
    // single argument binds.
    let value = |a: &str| match evaluate.zip(a.strip_prefix('%')) {
        Some((evaluate, e)) => match evaluate(e) {
            Some(v) => alloc::format!("{v}"),
            None => alloc::string::String::from(unquote_arg(a)),
        },
        None => fold_char_consts(unquote_arg(a)),
    };
    let is_keyword = |a: &str| {
        a.split_once('=')
            .is_some_and(|(k, _)| params.iter().any(|p| p.name == k.trim()))
    };
    let mut map = alloc::collections::BTreeMap::new();
    for a in &args {
        if is_keyword(a) {
            let (k, v) = a.split_once('=').unwrap();
            map.insert(alloc::string::String::from(k.trim()), value(v.trim()));
        }
    }
    let unbound: alloc::vec::Vec<&MacroParam> = params
        .iter()
        .filter(|p| !map.contains_key(&p.name))
        .collect();
    let mut positional = args.iter().enumerate().filter(|(_, a)| !is_keyword(a));
    for p in unbound {
        if p.vararg {
            // The raw remaining argument text, separators included.
            let text = match positional.next() {
                Some((i, a)) => {
                    let off = a.as_ptr() as usize - rest.as_ptr() as usize;
                    let _ = i;
                    alloc::string::String::from(rest[off..].trim())
                }
                None => alloc::string::String::new(),
            };
            map.insert(p.name.clone(), text);
            break;
        }
        // An argument supplied empty takes the parameter's default; a
        // parameter with no default takes the empty string either way.
        match positional.next() {
            Some((_, a)) if !a.is_empty() => {
                map.insert(p.name.clone(), value(a));
            }
            _ => {
                map.insert(p.name.clone(), p.default.clone());
            }
        }
    }
    for p in params {
        map.entry(p.name.clone())
            .or_insert_with(|| p.default.clone());
    }
    map
}

/// The directive a statement names, with any leading labels peeled as the
/// expansion loop peels them (`1: .endr`).
fn stmt_directive(s: &str) -> &str {
    split_first_token(split_leading_labels(s).1).0
}

/// Collect a `.macro` body up to its matching `close`, nesting-aware.
fn collect_body(
    stmts: &[alloc::string::String],
    start: usize,
    open: &str,
    close: &str,
) -> Result<(alloc::vec::Vec<alloc::string::String>, usize), alloc::string::String> {
    let mut depth = 1i32;
    let mut body = alloc::vec::Vec::new();
    let mut i = start;
    while i < stmts.len() {
        let first = stmt_directive(stmts[i].as_str());
        if first == open {
            depth += 1;
        } else if first == close {
            depth -= 1;
            if depth == 0 {
                return Ok((body, i + 1));
            }
        }
        body.push(stmts[i].clone());
        i += 1;
    }
    Err(alloc::format!("inline asm: `{open}` without `{close}`"))
}

/// Collect a `.rept` / `.irp` body up to its matching `.endr`. Every repeat
/// directive closes with `.endr`, so the nesting count spans the family
/// rather than one spelling: a `.rept` inside an `.irp` closes first.
fn collect_repeat_body(
    stmts: &[alloc::string::String],
    start: usize,
) -> Result<(alloc::vec::Vec<alloc::string::String>, usize), alloc::string::String> {
    let mut depth = 1i32;
    let mut body = alloc::vec::Vec::new();
    let mut i = start;
    while i < stmts.len() {
        match stmt_directive(stmts[i].as_str()) {
            ".rept" | ".rep" | ".irp" | ".irpc" => depth += 1,
            ".endr" => {
                depth -= 1;
                if depth == 0 {
                    return Ok((body, i + 1));
                }
            }
            _ => {}
        }
        body.push(stmts[i].clone());
        i += 1;
    }
    Err(alloc::string::String::from(
        "inline asm: `.rept` / `.irp` without `.endr`",
    ))
}

/// Parse a `.macro` header `NAME[,] p1[, p2 ...]`. A parameter may carry a
/// `=default` (bound when the invocation supplies no argument), a `:req`
/// qualifier (dropped; binding is positional either way), or `:vararg`
/// (binds the rest of the argument text).
fn parse_macro_header(
    rest: &str,
) -> Result<(alloc::string::String, MacroParams), alloc::string::String> {
    // Parameters split like invocation arguments: a parenthesised
    // `=default` may contain spaces.
    let toks = split_macro_args(rest);
    let mut it = toks.into_iter().filter(|t| !t.is_empty());
    let name = it.next().ok_or("inline asm: `.macro` without a name")?;
    let params = it
        .map(|p| {
            // The formal name, the `=` / `:` separator and the text after it
            // are separate tokens, so whitespace may border either
            // (`regsize = 64`, `tsk : req`).
            let (head, default) = match p.split_once('=') {
                Some((h, d)) => (h.trim_end(), alloc::string::String::from(d.trim())),
                None => (p, alloc::string::String::new()),
            };
            let (pname, qual) = match head.split_once(':') {
                Some((n, q)) => (n.trim_end(), q.trim()),
                None => (head, ""),
            };
            MacroParam {
                name: alloc::string::String::from(pname),
                default,
                vararg: qual == "vararg",
            }
        })
        .collect();
    Ok((alloc::string::String::from(name), params))
}

/// Parse a `.irp` header `VAR,v1,v2,...`; with no values the body expands once
/// with the symbol empty. `per_char` selects `.irpc`,
/// whose values are the individual characters of the operands.
fn parse_irp_header(
    rest: &str,
    per_char: bool,
) -> Result<
    (
        alloc::string::String,
        alloc::vec::Vec<alloc::string::String>,
    ),
    alloc::string::String,
> {
    let rest = rest.trim();
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    if end == 0 {
        return Err(alloc::string::String::from(
            "inline asm: `.irp` without a symbol",
        ));
    }
    let var = alloc::string::String::from(&rest[..end]);
    let items = rest[end..].split(|c: char| c == ',' || c.is_whitespace());
    let mut values: alloc::vec::Vec<alloc::string::String> = if per_char {
        items.flat_map(|t| t.chars()).map(Into::into).collect()
    } else {
        items
            .filter(|t| !t.is_empty())
            .map(alloc::string::String::from)
            .collect()
    };
    if values.is_empty() {
        values.push(alloc::string::String::new());
    }
    Ok((var, values))
}

/// Substitute a macro / `.irp` body's parameters and re-split the result into
/// statements, each on its body line. An argument may hold `;`-separated statements (a
/// whole instruction sequence passed as one argument), and the expansion is
/// re-scanned, so a separator that arrives through a parameter separates.
fn subst_body(
    body: &[alloc::string::String],
    lines: &[u32],
    map: &alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
    counters: Counters,
) -> (alloc::vec::Vec<u32>, alloc::vec::Vec<alloc::string::String>) {
    let mut out = (alloc::vec::Vec::new(), alloc::vec::Vec::new());
    for (&at, stmt) in lines.iter().zip(body) {
        let stmt = subst_params(stmt, map, counters);
        if stmt.contains(';') {
            for s in split_asm_statements(&stmt) {
                out.0.push(at);
                out.1.push(alloc::string::String::from(s.trim()));
            }
        } else {
            out.0.push(at);
            out.1.push(stmt);
        }
    }
    out
}

/// Substitute `\param` in a macro / `.irp` body with its bound value. `\()`
/// is an empty name separator; `\@` and `\+` are `counters`; an unbound
/// `\name` stays verbatim.
fn subst_params(
    line: &str,
    map: &alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
    counters: Counters,
) -> alloc::string::String {
    if !line.contains('\\') {
        return alloc::string::String::from(line);
    }
    let mut out = alloc::string::String::with_capacity(line.len());
    let mut rest = line;
    while let Some(pos) = rest.find('\\') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        if let Some(tail) = after.strip_prefix("()") {
            rest = tail;
            continue;
        }
        if let Some(tail) = after.strip_prefix('@')
            && let Some(n) = counters.instance
        {
            out.push_str(&alloc::format!("{n}"));
            rest = tail;
            continue;
        }
        if let Some(tail) = after.strip_prefix('+') {
            out.push_str(&alloc::format!("{}", counters.earlier));
            rest = tail;
            continue;
        }
        let end = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..end];
        match map.get(name) {
            Some(v) => {
                out.push_str(v);
                rest = &after[end..];
            }
            None => {
                out.push('\\');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Substitute the operand references (`%0` / `%w0` / `%c0`) of an extended
/// template's text outside its double-quoted runs with the text `subst`
/// yields. The result stays a template for the parser, which reads `%%` as a
/// literal percent: `%%` and a reference `subst` does not resolve are kept
/// as written. The quoted runs are left to [`subst_quoted_operands`].
fn subst_asm_operands(text: &str, subst: OperandSubst<'_>) -> alloc::string::String {
    let mut out = alloc::string::String::with_capacity(text.len());
    for (run, quoted) in asm_text_runs(text) {
        if quoted {
            out.push_str(run);
        } else {
            subst_operand_refs(run, subst, false, &mut out);
        }
    }
    out
}

/// An extended template's double-quoted runs, string data and quoted symbol
/// names, as GCC outputs the template (Extended Asm): `%%` is `%`, and an
/// operand reference `subst` resolves is its text, inside strings as
/// elsewhere. No later pass reads a quoted run as a template, so every
/// extended template takes this, expanded or not. `None` when no run holds
/// a `%`.
pub(crate) fn subst_quoted_operands(
    text: &str,
    subst: OperandSubst<'_>,
) -> Option<alloc::string::String> {
    if !asm_text_runs(text).any(|(run, quoted)| quoted && run.contains('%')) {
        return None;
    }
    let mut out = alloc::string::String::with_capacity(text.len());
    for (run, quoted) in asm_text_runs(text) {
        if quoted {
            subst_operand_refs(run, subst, true, &mut out);
        } else {
            out.push_str(run);
        }
    }
    Some(out)
}

/// Write `text` to `out` with each operand reference `subst` resolves
/// replaced by its text; `%%` becomes `%` when `collapse`, else stays.
fn subst_operand_refs(
    text: &str,
    subst: OperandSubst<'_>,
    collapse: bool,
    out: &mut alloc::string::String,
) {
    let mut rest = text;
    while let Some(pos) = rest.find('%') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let ab = after.as_bytes();
        if ab.first() == Some(&b'%') {
            out.push_str(if collapse { "%" } else { "%%" });
            rest = &after[1..];
            continue;
        }
        // `%` + optional modifier letter + digits.
        let mut j = 0;
        if ab.first().is_some_and(u8::is_ascii_alphabetic) {
            j += 1;
        }
        let dig = j;
        while j < ab.len() && ab[j].is_ascii_digit() {
            j += 1;
        }
        if j > dig
            && let Some(r) = subst(&rest[pos..pos + 1 + j])
        {
            out.push_str(&r);
            rest = &after[j..];
            continue;
        }
        out.push('%');
        rest = after;
    }
    out.push_str(rest);
}

/// Split a macro invocation's arguments: commas separate; whitespace
/// separates unless it borders an expression operator
/// (`ldr_l x1, sym + 24` keeps `sym + 24` whole, `m 3 4` splits) or the
/// argument began with `(` (`nops (662b-661b) / 4`). Quoted runs and
/// bracketed groups are opaque. A comma with no argument before it supplies
/// an empty one (`m 1,,3` binds three), so only whitespace runs collapse.
fn split_macro_args(s: &str) -> alloc::vec::Vec<&str> {
    let b = s.as_bytes();
    // `%` is not one of them: `m 1 % 2` is three arguments,
    // and an AT&T register operand leads with it (`m %r8 %r9` is two).
    let is_op = |c: u8| {
        matches!(
            c,
            b'+' | b'-' | b'*' | b'/' | b'|' | b'&' | b'^' | b'~' | b'<' | b'>' | b'='
        )
    };
    let mut parts: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
    let mut depth = 0i32;
    let mut quoted = false;
    let mut start = 0usize;
    let mut paren_led = false;
    let mut in_arg = false;
    // Whether whitespace closed the previous argument, so a comma reaching
    // this one is its separator rather than an empty argument.
    let mut ws_terminated = false;
    let mut last_comma = false;
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        // A character constant is one token, separators included:
        // `m 'r', ' ', ':'` binds three arguments.
        if !quoted
            && c == b'\''
            && let Some((_, next)) = parse_asm_char_const(b, i)
        {
            in_arg = true;
            i = next;
            continue;
        }
        if !in_arg && !c.is_ascii_whitespace() {
            in_arg = true;
            paren_led = c == b'(';
        }
        let split = match c {
            b'"' => {
                quoted = !quoted;
                false
            }
            _ if quoted => false,
            b'(' | b'[' | b'{' => {
                depth += 1;
                false
            }
            b')' | b']' | b'}' => {
                depth -= 1;
                false
            }
            b',' => depth == 0,
            _ if depth == 0 && c.is_ascii_whitespace() && in_arg && !paren_led => {
                let prev = b[..i].iter().rev().find(|c| !c.is_ascii_whitespace());
                let next = b[i..].iter().find(|c| !c.is_ascii_whitespace());
                !(prev.copied().is_some_and(is_op) || next.copied().is_some_and(is_op))
            }
            _ => false,
        };
        if split {
            let p = s[start..i].trim();
            let comma = c == b',';
            // A comma terminates an argument even when it is empty, except
            // where whitespace already terminated the one before it
            // (`m 1 , 2` is two arguments, `m 1,,2` is three).
            if !p.is_empty() || (comma && !ws_terminated) {
                parts.push(p);
                ws_terminated = !comma;
            } else if comma {
                ws_terminated = false;
            }
            last_comma = comma;
            start = i + 1;
            in_arg = false;
        }
        i += 1;
    }
    let p = s[start..].trim();
    if !p.is_empty() || last_comma {
        parts.push(p);
    }
    parts
}

/// Split a directive argument list on top-level commas, ignoring commas
/// nested in `()` / `[]` / `{}` or inside a double-quoted run (a macro
/// argument may quote a whole instruction, commas included).
/// Empty pieces are dropped.
pub(crate) fn split_top_commas(s: &str) -> alloc::vec::Vec<&str> {
    let mut parts = alloc::vec::Vec::new();
    let b = s.as_bytes();
    let mut depth = 0i32;
    let (mut start, mut i) = (0usize, 0usize);
    while i < b.len() {
        match b[i] {
            b'"' => {
                i = quoted_run(b, i).0;
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                let p = s[start..i].trim();
                if !p.is_empty() {
                    parts.push(p);
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    let p = s[start..].trim();
    if !p.is_empty() {
        parts.push(p);
    }
    parts
}

/// Split an AArch64 inline-asm template into its main stream and the
/// `.subsection` replacement code that follows the main content in the
/// section. A replacement sequence in `.subsection 1` bracketed by
/// `.previous` stays out of the main sequence's fall-through path, and a
/// template may chain several. Returns `(main,
/// deferred)`: `deferred` holds every region, ordered by subsection number
/// and then by position. It is
/// empty (and `main` is `text` unchanged) when there is no `.subsection` or
/// when a shape is one this pass does not lift: nested in a `.pushsection`,
/// without a closing `.previous`, nested in another region, or a
/// non-numeric subsection number. `extract_asm_sections` then rejects the
/// left-in `.subsection` rather than this dropping it silently.
pub(crate) fn split_asm_subsections(text: &str) -> (alloc::string::String, alloc::string::String) {
    let unchanged = || {
        (
            alloc::string::String::from(text),
            alloc::string::String::new(),
        )
    };
    if !text.contains(".subsection") {
        return unchanged();
    }
    let mut main = alloc::string::String::with_capacity(text.len());
    // Each region's subsection number and lines, in source order.
    let mut regions: alloc::vec::Vec<(u32, alloc::string::String)> = alloc::vec::Vec::new();
    // `.pushsection` / `.popsection` nesting; a `.subsection` is a code-stream
    // directive only at depth 0.
    let mut push_depth: i32 = 0;
    let mut in_deferred = false;
    for line in text.split('\n') {
        let t = line.trim();
        let tok = t.split(char::is_whitespace).next().unwrap_or("");
        match tok {
            ".pushsection" | ".section" if !in_deferred => {
                push_depth += 1;
            }
            ".popsection" if !in_deferred => {
                push_depth -= 1;
            }
            ".subsection" if push_depth == 0 && !in_deferred => {
                let n = t[tok.len()..].trim();
                match n.parse::<u32>() {
                    Ok(0) | Err(_) => return unchanged(),
                    Ok(n) => {
                        in_deferred = true;
                        regions.push((n, alloc::string::String::new()));
                        continue;
                    }
                }
            }
            ".subsection" => return unchanged(),
            ".previous" if in_deferred => {
                in_deferred = false;
                continue;
            }
            _ => {}
        }
        let out = match regions.last_mut() {
            Some((_, lines)) if in_deferred => lines,
            _ => &mut main,
        };
        out.push_str(line);
        out.push('\n');
    }
    // A region left open (no `.previous`) is a shape this pass does not lift.
    if in_deferred {
        return unchanged();
    }
    regions.sort_by_key(|&(n, _)| n);
    let deferred = regions.into_iter().map(|(_, lines)| lines).collect();
    (main, deferred)
}
