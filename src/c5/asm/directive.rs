//! Directive parsing: a prepared statement stream is read into section
//! blocks and the items each directive contributes -- data, strings,
//! fill, symbol declarations, relocations and the section switches
//! themselves.

use super::*;
use crate::c5::codegen::ssa::cfi;

/// The syntax a template is read in: the architecture's, and for a
/// Mach-O target Apple's reading of a `.section` operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AsmDialect {
    pub aarch64: bool,
    pub mach_o: bool,
}

impl AsmDialect {
    /// The GNU assembler's syntax, which ELF and COFF targets take.
    pub(crate) const fn gnu(aarch64: bool) -> Self {
        Self {
            aarch64,
            mach_o: false,
        }
    }

    pub(crate) fn of(aarch64: bool, format: crate::c5::codegen::BinaryFormat) -> Self {
        Self {
            mach_o: format == crate::c5::codegen::BinaryFormat::MachO,
            ..Self::gnu(aarch64)
        }
    }
}

/// The GNU syntax of each architecture, which the unit tests read in.
#[cfg(test)]
pub(crate) const GNU_X64: AsmDialect = AsmDialect::gnu(false);
#[cfg(test)]
pub(crate) const GNU_A64: AsmDialect = AsmDialect::gnu(true);

/// Split a template into its code text and its section blocks. Returns
/// `None` when the template has no section directives (the common case).
/// The stream starts at the code stream; `.section` switches it,
/// `.previous` swaps it with the one the last switch left, and
/// `.pushsection` / `.popsection` save and restore both.
pub(crate) fn extract_asm_sections(
    text: &str,
    dialect: AsmDialect,
) -> Result<Option<AsmExtract>, alloc::string::String> {
    let mut errors = alloc::vec::Vec::new();
    let ex = extract_asm_sections_impl(text, dialect, false, &mut errors);
    AsmErrors::check(errors)?;
    Ok(ex)
}

/// What a function-scope template splits into: the code stream the arch
/// backend encodes, the named-section blocks, and the symbol directives the
/// code stream carried, which apply to the unit rather than to a section.
#[derive(Debug)]
pub(crate) struct AsmExtract {
    pub code: alloc::string::String,
    pub blocks: alloc::vec::Vec<AsmSectionBlock>,
    pub sym_items: alloc::vec::Vec<AsmSectionItem>,
}

impl AsmExtract {
    /// The linkage-only form of a file-scope template: outside its sections
    /// it declares external names and defines nothing, so there is no
    /// trampoline body to assemble as `.text`. `.globl` is the only such
    /// declaration a C symbol of the unit takes; the others bind a symbol the
    /// file-scope parse records on its own channels.
    pub(crate) fn is_linkage_only(&self) -> bool {
        self.code.trim().is_empty()
            && self
                .sym_items
                .iter()
                .all(|i| matches!(i, AsmSectionItem::Global(_)))
    }

    /// The names its `.globl` / `.global` statements declare.
    pub(crate) fn globl_names(&self) -> impl Iterator<Item = &str> {
        self.sym_items.iter().filter_map(|i| match i {
            AsmSectionItem::Global(n) => Some(n.as_str()),
            _ => None,
        })
    }
}

/// File-scope variant: the whole template is section-scoped, starting in
/// `.text`, so a trampoline body (labels + instructions in the default
/// section) is assembled into a `.text` block rather than left in the code
/// stream. `.text`/`.data`/`.rodata`/`.bss` switch the base section.
pub(crate) fn extract_file_scope_asm_sections(
    text: &str,
    dialect: AsmDialect,
) -> Result<alloc::vec::Vec<AsmSectionBlock>, AsmErrors> {
    let mut errors = alloc::vec::Vec::new();
    let blocks = extract_file_scope_asm_sections_noting(text, dialect, &mut errors);
    AsmErrors::check(errors).map(|()| blocks)
}

/// As [`extract_file_scope_asm_sections`], going on past a bad statement.
pub(crate) fn extract_file_scope_asm_sections_noting(
    text: &str,
    dialect: AsmDialect,
    errors: &mut alloc::vec::Vec<AsmError>,
) -> alloc::vec::Vec<AsmSectionBlock> {
    extract_asm_sections_impl(text, dialect, true, errors)
        .expect("file-scope extraction always yields sections")
        .blocks
}

/// ELF relocation type number for a `.reloc` type name. The names are
/// architecture-qualified, so one table serves every target.
fn elf_reloc_type_by_name(name: &str) -> Option<u32> {
    Some(match name {
        "R_X86_64_NONE" | "R_386_NONE" | "R_AARCH64_NONE" => 0,
        "R_X86_64_64" | "R_386_32" => 1,
        "R_X86_64_PC32" | "R_386_PC32" => 2,
        "R_X86_64_GOT32" | "R_386_GOT32" => 3,
        "R_X86_64_PLT32" | "R_386_PLT32" => 4,
        "R_X86_64_GOTPCREL" => 9,
        "R_X86_64_32" | "R_386_GOTPC" => 10,
        "R_X86_64_32S" => 11,
        "R_X86_64_16" => 12,
        "R_X86_64_PC16" => 13,
        "R_X86_64_8" => 14,
        "R_X86_64_PC8" => 15,
        "R_386_16" => 20,
        "R_386_PC16" => 21,
        "R_386_8" => 22,
        "R_386_PC8" => 23,
        "R_X86_64_PC64" => 24,
        "R_AARCH64_ABS64" => 257,
        "R_AARCH64_ABS32" => 258,
        "R_AARCH64_ABS16" => 259,
        "R_AARCH64_PREL64" => 260,
        "R_AARCH64_PREL32" => 261,
        "R_AARCH64_PREL16" => 262,
        "R_AARCH64_JUMP26" => 282,
        "R_AARCH64_CALL26" => 283,
        _ => return None,
    })
}

/// Parse `.reloc offset, TYPE[, expression]`. The offset is a constant
/// measured from the start of the section the directive sits in, or `.` and
/// an optional constant, measured from the location counter; the
/// expression is a symbol with an optional constant addend, a bare
/// constant (the section itself), or absent. The directive deposits no bytes.
fn parse_reloc_directive(rest: &str) -> Result<AsmSectionItem, alloc::string::String> {
    let bad = || alloc::format!("inline asm: `.reloc {rest}` is not `offset, TYPE[, expr]`");
    let mut args = split_top_commas(rest).into_iter();
    let (Some(off), Some(ty)) = (args.next(), args.next()) else {
        return Err(bad());
    };
    let off = off.trim();
    let from_here = off.starts_with('.')
        && off[1..]
            .trim_start()
            .chars()
            .next()
            .is_none_or(|c| c == '+' || c == '-');
    let offset = match from_here {
        true => match off[1..].trim() {
            "" => Some(0),
            rest => eval_const_expr(&alloc::format!("0{rest}")),
        }
        .and_then(|v| i32::try_from(v).ok())
        .map(|v| v as u32 as i64),
        false => eval_const_expr(off).filter(|&v| (0..=u32::MAX as i64).contains(&v)),
    };
    let (Some(offset), Some(rtype)) = (offset, elf_reloc_type_by_name(ty)) else {
        return Err(bad());
    };
    let expr = args.next().unwrap_or("").trim();
    if args.next().is_some() {
        return Err(bad());
    }
    // `sym`, `sym +/- <const expr>`, or a bare constant.
    let split = expr
        .char_indices()
        .skip(1)
        .find(|&(_, c)| c == '+' || c == '-');
    let (name, addend) = match split {
        Some((i, sign)) => {
            let a = eval_const_expr(&expr[i + 1..]).ok_or_else(bad)?;
            (expr[..i].trim(), if sign == '-' { -a } else { a })
        }
        None => (expr, 0),
    };
    let (target, addend) = match eval_const_expr(name) {
        Some(v) => (alloc::string::String::new(), v + addend),
        None if is_asm_symbol_name(name) => (alloc::string::String::from(name), addend),
        None if name.is_empty() => (alloc::string::String::new(), addend),
        None => return Err(bad()),
    };
    Ok(AsmSectionItem::Reloc {
        offset: offset as u32,
        from_here,
        rtype,
        target,
        addend,
    })
}

/// Directives resolved against the unit's symbol table rather than
/// against the section they sit in. An assignment is one: it defines a
/// symbol of the unit, not a location in the stream it sits in.
fn is_asm_sym_directive(tok: &str) -> bool {
    matches!(
        tok,
        ".globl"
            | ".global"
            | ".weak"
            | ".local"
            | ".hidden"
            | ".internal"
            | ".protected"
            | ".variant_pcs"
            | ".private_extern"
            | ".type"
            | ".size"
            | ".set"
            | ".equ"
            | ".equiv"
            | ".comm"
            | ".lcomm"
    )
}

/// Whether a template's statements hold one. A spelling test gates the
/// statement scan: a template with none keeps its text verbatim, since
/// extraction reconstructs the code stream it returns.
fn asm_text_has_sym_directive(text: &str) -> bool {
    if !(text.contains(".glob")
        || text.contains(".weak")
        || text.contains(".local")
        || text.contains(".hidden")
        || text.contains(".internal")
        || text.contains(".protected")
        || text.contains(".variant_pcs")
        || text.contains(".private_extern")
        || text.contains(".type")
        || text.contains(".size")
        || text.contains(".set")
        || text.contains(".equ")
        || text.contains("comm"))
    {
        return false;
    }
    split_asm_statements(text).into_iter().any(|stmt| {
        let mut s = stmt.trim();
        while let Some((_, rest)) = peel_leading_label(s) {
            s = rest;
        }
        is_asm_sym_directive(split_first_token(s).0)
    })
}

/// Parse one symbol directive into items. `.globl a, b` declares each name;
/// the rest take a name plus their own arguments.
fn sym_directive_items(
    tok: &str,
    rest: &str,
    is_aarch64: bool,
) -> Result<alloc::vec::Vec<AsmSectionItem>, alloc::string::String> {
    if matches!(
        tok,
        ".globl" | ".global" | ".weak" | ".local" | ".hidden" | ".internal" | ".protected"
    ) && rest.contains(',')
    {
        let mut items = alloc::vec::Vec::new();
        for part in split_unquoted_commas(rest) {
            items.push(parse_section_item(tok, part.trim(), is_aarch64)?);
        }
        return Ok(items);
    }
    // Apple's private external symbol: global to the link, hidden from the
    // image's dynamic symbols.
    if tok == ".private_extern" {
        return Ok(alloc::vec![
            parse_section_item(".globl", rest, is_aarch64)?,
            parse_section_item(".hidden", rest, is_aarch64)?,
        ]);
    }
    Ok(alloc::vec![parse_section_item(tok, rest, is_aarch64)?])
}

/// A bare section directive naming a well-known section (`.text` == `.section
/// .text`). File-scope asm uses these shorthands to place a trampoline
/// body. The dotted-suffix form is not a shorthand.
fn base_section_shorthand(tok: &str) -> bool {
    matches!(
        tok,
        ".text" | ".data" | ".data1" | ".sdata" | ".rodata" | ".bss" | ".sbss"
    )
}

fn extract_asm_sections_impl(
    text: &str,
    dialect: AsmDialect,
    file_scope: bool,
    errors: &mut alloc::vec::Vec<AsmError>,
) -> Option<AsmExtract> {
    let is_aarch64 = dialect.aarch64;
    // Intel-syntax statements reach the rest of the pass in AT&T syntax.
    let restated = match is_aarch64 {
        true => None,
        false => crate::c5::codegen::x86_64::intel::restate(text, errors),
    };
    let text = restated.as_deref().unwrap_or(text);
    if !file_scope
        && restated.is_none()
        && !text.contains(".pushsection")
        && !text.contains(".section")
        && !text.contains(".subsection")
        && !asm_text_has_sym_directive(text)
    {
        return None;
    }
    let mut code = alloc::string::String::with_capacity(text.len());
    let mut sym_items: alloc::vec::Vec<AsmSectionItem> = alloc::vec::Vec::new();
    let mut blocks: alloc::vec::Vec<AsmSectionBlock> = alloc::vec::Vec::new();
    let mut first = FirstBlocks::default();
    // The current stream (`None` is the code stream; file-scope asm has none
    // and starts in `.text`), the stream the latest section change left,
    // which `.previous` swaps in, and the `.pushsection` frames. A frame
    // holds both as they stood at the push and `.popsection` restores both,
    // so a push/pop pair leaves a later `.previous` where the `.section`
    // before the pair put it.
    let mut now: Option<usize> = if file_scope {
        let text = parse_section_args(".text").expect("`.text` is a section");
        Some(first.push(&mut blocks, text))
    } else {
        None
    };
    let mut prev: Option<Option<usize>> = None;
    let mut pushed: alloc::vec::Vec<(Option<usize>, Option<Option<usize>>)> =
        alloc::vec::Vec::new();
    // Encoding mode over the linear input, and the mode each block was
    // last told about.
    let mut code_mode: Option<&str> = None;
    let mut block_code_mode: alloc::collections::BTreeMap<usize, &str> =
        alloc::collections::BTreeMap::new();
    // Open `.rept` bodies of the current section and their lines; items nest
    // into the top until `.endr` closes it into a `Rept` item.
    let mut rept_stack: alloc::vec::Vec<(
        u32,
        alloc::string::String,
        alloc::vec::Vec<AsmSectionItem>,
    )> = alloc::vec::Vec::new();
    // The line and the arms of an open deferred conditional.
    let mut cond_arms: Option<(u32, alloc::vec::Vec<AsmCondArm>)> = None;
    // The names `.local` declared so far, which make a later `.comm` local.
    let mut locals: alloc::collections::BTreeSet<alloc::string::String> =
        alloc::collections::BTreeSet::new();
    for (line, piece) in split_asm_statement_lines(text) {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        // A bad statement is reported and left out; the rest assemble.
        let mut statement = || -> Result<(), alloc::string::String> {
            // Peel any leading `name:` labels: they are statements preceding
            // the rest of the line, so a section directive or an
            // instruction may follow a label on the same line, with or without
            // whitespace after the colon (`1:\t.pushsection ...`, `name:push %rcx`).
            // A label goes to the current stream; a leading token that is not a
            // valid label is left in place as the statement.
            let mut stmt = piece;
            while let Some((name, rest)) = peel_leading_label(stmt) {
                if !rept_stack.is_empty() {
                    return Err(alloc::format!(
                        "inline asm: label `{name}` inside `.rept` would be defined repeatedly"
                    ));
                }
                match now {
                    None => {
                        code.push_str(name);
                        code.push_str(":\n");
                    }
                    Some(idx) => {
                        let label = parse_asm_symbol(name)
                            .unwrap_or_else(|| alloc::string::String::from(name));
                        blocks[idx].push(line, AsmSectionItem::Label(label));
                    }
                }
                stmt = rest;
            }
            if stmt.is_empty() {
                return Ok(());
            }
            let (tok, rest) = split_first_token(stmt);
            // A `.rept` body collects items until its `.endr`; section switches
            // inside it have no meaning worth carrying.
            if !rept_stack.is_empty() {
                match tok {
                    ".endr" => {
                        let (at, count, items) = rept_stack.pop().expect("nonempty checked");
                        let item = AsmSectionItem::Rept { count, items };
                        match rept_stack.last_mut() {
                            Some((_, _, outer)) => outer.push(item),
                            None => match now {
                                Some(idx) => blocks[idx].push(at, item),
                                None => {
                                    return Err(alloc::string::String::from(
                                        "inline asm: `.rept` outside a section",
                                    ));
                                }
                            },
                        }
                    }
                    ".rept" | ".rep" => rept_stack.push((
                        line,
                        alloc::string::String::from(rest),
                        alloc::vec::Vec::new(),
                    )),
                    ".pushsection" | ".section" | ".popsection" | ".previous" | ".subsection" => {
                        return Err(alloc::format!(
                            "inline asm: `{tok}` inside `.rept` is not supported"
                        ));
                    }
                    _ => {
                        let item = parse_section_item(tok, rest, is_aarch64)?;
                        rept_stack
                            .last_mut()
                            .expect("nonempty checked")
                            .2
                            .push(item);
                    }
                }
                return Ok(());
            }
            // A conditional the expansion deferred: its condition reads section
            // labels and its branches emit no bytes, so the arms accumulate into
            // one item the layout values.
            if let Some((at, arms)) = &mut cond_arms {
                match tok {
                    ".endif" => {
                        let (at, item) = (*at, AsmSectionItem::CondDiag(core::mem::take(arms)));
                        cond_arms = None;
                        match now {
                            Some(idx) => blocks[idx].push(at, item),
                            None => {
                                return Err(alloc::string::String::from(
                                    "inline asm: `.if` outside a section",
                                ));
                            }
                        }
                    }
                    ".else" | ".elseif" => arms.push(AsmCondArm {
                        tok: alloc::string::String::from(if tok == ".else" { "" } else { ".if" }),
                        cond: alloc::string::String::from(rest.trim()),
                        diags: alloc::vec::Vec::new(),
                    }),
                    ".error" | ".warning" => {
                        use crate::c5::diag::Code;
                        let arm = arms.last_mut().expect("an arm is open");
                        let code = match tok {
                            ".error" => Code::ASSEMBLER,
                            _ => Code::ASM_WARNING,
                        };
                        if !arm.diags.iter().any(|d| d.1 == Code::ASSEMBLER) {
                            let msg = alloc::string::String::from(rest.trim().trim_matches('"'));
                            arm.diags.push((line, code, msg));
                        }
                    }
                    _ => {
                        return Err(alloc::format!(
                            "inline asm: `{tok}` inside a conditional over section labels would emit bytes"
                        ));
                    }
                }
                return Ok(());
            }
            if matches!(
                tok,
                ".if" | ".ifeq" | ".ifne" | ".ifgt" | ".iflt" | ".ifge" | ".ifle"
            ) {
                cond_arms = Some((
                    line,
                    alloc::vec![AsmCondArm {
                        tok: alloc::string::String::from(tok),
                        cond: alloc::string::String::from(rest.trim()),
                        diags: alloc::vec::Vec::new(),
                    }],
                ));
                return Ok(());
            }
            if matches!(tok, ".rept" | ".rep") && now.is_some() {
                rept_stack.push((
                    line,
                    alloc::string::String::from(rest),
                    alloc::vec::Vec::new(),
                ));
                return Ok(());
            }
            if tok == ".local" {
                locals.extend(
                    rest.split(',')
                        .map(|n| alloc::string::String::from(n.trim())),
                );
            }
            // A common symbol in any section; a local one goes in `.bss`.
            if matches!(tok, ".comm" | ".lcomm") {
                let (name, size, align) = parse_common_args(tok, rest)?;
                let local = tok == ".lcomm" || locals.contains(name);
                let align = align.unwrap_or(match (tok, size) {
                    (".lcomm", 0) => 1,
                    (".lcomm", s) => (1u64 << s.ilog2()).min(8),
                    _ if local => 1,
                    (_, s) => s.max(1).next_power_of_two().min(16),
                });
                if local {
                    let idx = match first.base(".bss") {
                        Some(i) => i,
                        None => first.push(&mut blocks, parse_section_args(".bss")?),
                    };
                    for (t, r) in [
                        (".balign", alloc::format!("{align}")),
                        (".type", alloc::format!("{name}, @object")),
                        (".size", alloc::format!("{name}, {size}")),
                    ] {
                        let item = parse_section_item(t, &r, is_aarch64)?;
                        blocks[idx].push(line, item);
                    }
                    blocks[idx].push(
                        line,
                        AsmSectionItem::Label(alloc::string::String::from(name)),
                    );
                    let fill = parse_section_item(".zero", &alloc::format!("{size}"), is_aarch64)?;
                    blocks[idx].push(line, fill);
                } else {
                    let item = AsmSectionItem::Common {
                        name: alloc::string::String::from(name),
                        size,
                        align,
                    };
                    match now {
                        Some(idx) => blocks[idx].push(line, item),
                        None => sym_items.push(item),
                    }
                }
                return Ok(());
            }
            match tok {
                ".pushsection" | ".section" => {
                    let block = reenter_section(&blocks, &first, rest, dialect.mach_o)?;
                    let idx = first.push(&mut blocks, block);
                    if tok == ".pushsection" {
                        pushed.push((now, prev));
                    }
                    prev = Some(now);
                    now = Some(idx);
                    return Ok(());
                }
                ".popsection" => {
                    let Some(frame) = pushed.pop() else {
                        return Err(alloc::string::String::from(
                            "inline asm: `.popsection` without `.pushsection`",
                        ));
                    };
                    (now, prev) = frame;
                    return Ok(());
                }
                // Before any section change there is nothing to return to, and
                // the directive is ignored.
                ".previous" => {
                    if let Some(p) = prev {
                        prev = Some(now);
                        now = p;
                    }
                    return Ok(());
                }
                // File-scope base-section shorthands (`.text`, `.data`, ...): switch
                // the current base to that section, reusing an existing block of the
                // same name so repeated switches accumulate into one section. An
                // operand is the subsection (`.text subsection`).
                _ if file_scope && base_section_shorthand(tok) => {
                    let base = match first.base(tok) {
                        Some(i) => i,
                        None => first.push(&mut blocks, parse_section_args(tok)?),
                    };
                    let idx = match rest.trim() {
                        "" | "0" => base,
                        number => {
                            let subsection = number.parse().map_err(|_| {
                                alloc::format!("inline asm: bad `{tok}` subsection `{rest}`")
                            })?;
                            let block = AsmSectionBlock {
                                subsection,
                                items: alloc::vec::Vec::new(),
                                ..blocks[base].clone_identity()
                            };
                            first.push(&mut blocks, block)
                        }
                    };
                    prev = Some(now);
                    now = Some(idx);
                    return Ok(());
                }
                // `.subsection N` switches to the numbered subsection of the
                // current section: same identity and address space, laid out
                // after every lower-numbered block. The function-body path
                // handles its replacement `.subsection` in the deferred-region
                // splitter before extraction; one reaching here is rejected
                // rather than emitted inline (both sequences would execute).
                ".subsection" => {
                    if !file_scope {
                        return Err(alloc::string::String::from(
                            "inline asm: `.subsection` is not supported (deferred replacement code)",
                        ));
                    }
                    let n: u32 = rest.trim().parse().map_err(|_| {
                        alloc::format!("inline asm: bad `.subsection` number `{rest}`")
                    })?;
                    let cur = now.expect("file scope always in a section");
                    let block = AsmSectionBlock {
                        subsection: n,
                        items: alloc::vec::Vec::new(),
                        ..blocks[cur].clone_identity()
                    };
                    let idx = first.push(&mut blocks, block);
                    prev = Some(now);
                    now = Some(idx);
                    return Ok(());
                }
                _ => {}
            }
            match now {
                // A symbol directive names a symbol of the unit, not a location in
                // the stream it sits in, so it leaves the code stream here as it
                // leaves the instruction stream of a section.
                None if is_asm_sym_directive(tok) => {
                    sym_items.extend(sym_directive_items(tok, rest, is_aarch64)?);
                }
                // The remaining statement is an instruction, kept verbatim for the
                // arch backend to encode.
                None => {
                    code.push_str(stmt);
                    code.push('\n');
                }
                // Instructions assemble in any section (an x86 replacement
                // sequence in an `"ax"` section, a trampoline body in
                // `.rodata`); the section flags set the object section's
                // attributes, not whether code is admitted.
                Some(idx) => {
                    // `.code16` / `.code32` / `.code64` is assembler state over the
                    // linear input, not a property of a section: it holds across
                    // section switches. Blocks accumulate per section name,
                    // so re-entering one re-asserts the mode in effect.
                    if is_code_mode_directive(tok) {
                        code_mode = Some(tok);
                        block_code_mode.insert(idx, tok);
                    } else if let Some(m) = code_mode
                        && block_code_mode.get(&idx) != Some(&m)
                    {
                        blocks[idx]
                            .push(line, AsmSectionItem::Code(alloc::string::String::from(m)));
                        block_code_mode.insert(idx, m);
                    }
                    for item in sym_directive_items(tok, rest, is_aarch64)? {
                        blocks[idx].push(line, item);
                    }
                }
            }
            Ok(())
        };
        if let Err(text) = statement() {
            errors.push(AsmError::at(line, text));
        }
    }
    if let Some(&(line, ..)) = rept_stack.first() {
        let text = alloc::string::String::from("inline asm: `.rept` without `.endr`");
        errors.push(AsmError::at(line, text));
    }
    Some(AsmExtract {
        code,
        blocks,
        sym_items,
    })
}

/// `.comm` / `.lcomm name, size[, align]` in the ELF syntax. TODO: the Mach-O
/// syntax gives the alignment as a power of two.
fn parse_common_args<'a>(
    tok: &str,
    rest: &'a str,
) -> Result<(&'a str, u64, Option<u64>), alloc::string::String> {
    let bad = || alloc::format!("inline asm: `{tok} {rest}` is not `name, size[, align]`");
    let args = split_top_commas(rest);
    let (name, size) = match args.as_slice() {
        [n, s] | [n, s, _] => (n.trim(), *s),
        _ => return Err(bad()),
    };
    let size = eval_const_expr(size).filter(|v| *v >= 0).ok_or_else(bad)? as u64;
    if !is_asm_symbol_name(name) {
        return Err(bad());
    }
    let align = match args.get(2) {
        Some(a) => Some(
            eval_const_expr(a)
                .filter(|v| *v > 0 && (*v as u64).is_power_of_two())
                .ok_or_else(|| {
                    alloc::format!("inline asm: `{tok}` alignment `{a}` is not a power of two")
                })? as u64,
        ),
        None => None,
    };
    Ok((name, size, align))
}

/// Whether a directive selects the x86 encoding mode.
fn is_code_mode_directive(tok: &str) -> bool {
    matches!(tok, ".code16" | ".code32" | ".code64")
}

/// A section's identity: its name, its group's name and the section it is
/// ordered after.
type BlockIdentity = (
    alloc::string::String,
    Option<alloc::string::String>,
    Option<alloc::string::String>,
    Option<u32>,
);

fn block_identity(b: &AsmSectionBlock) -> BlockIdentity {
    let group = b.group.as_ref().map(|g| g.name.clone());
    (b.name.clone(), group, b.link.clone(), b.unique)
}

/// The first block of each section identity and of each name's subsection
/// 0, which a directive entering a section again asks for. Every block of
/// a statement list is pushed through it.
#[derive(Default)]
struct FirstBlocks {
    of_section: crate::hash::HashMap<BlockIdentity, usize>,
    of_base: crate::hash::HashMap<alloc::string::String, usize>,
}

impl FirstBlocks {
    fn push(&mut self, blocks: &mut alloc::vec::Vec<AsmSectionBlock>, b: AsmSectionBlock) -> usize {
        let at = blocks.len();
        self.of_section.entry(block_identity(&b)).or_insert(at);
        if b.subsection == 0 && b.unique.is_none() {
            self.of_base.entry_ref(b.name.as_str()).or_insert(at);
        }
        blocks.push(b);
        at
    }

    /// The first block of `b`'s section.
    fn same_section<'a>(
        &self,
        blocks: &'a [AsmSectionBlock],
        b: &AsmSectionBlock,
    ) -> Option<&'a AsmSectionBlock> {
        let at = self.of_section.get(&block_identity(b)).copied();
        at.map(|i| &blocks[i])
    }

    /// The first block named `name` in subsection 0.
    fn base(&self, name: &str) -> Option<usize> {
        self.of_base.get(name).copied()
    }
}

/// The block a `.section` / `.pushsection` with arguments `rest` opens.
/// A section is identified by its name, its group and the section it is
/// ordered after: entering one again without a flags string keeps its
/// attributes, and with a different type, attributes or entry size is an
/// error -- except for a special name, whose first attributes stand.
fn reenter_section(
    prior: &[AsmSectionBlock],
    first: &FirstBlocks,
    rest: &str,
    mach_o: bool,
) -> Result<AsmSectionBlock, alloc::string::String> {
    let (block, written) = parse_section_directive(rest, mach_o)?;
    let Some(first) = first.same_section(prior, &block) else {
        return Ok(block);
    };
    let changed = |what: &str| {
        Err(alloc::format!(
            "inline asm: changed section {what} for `{}`",
            block.name
        ))
    };
    if special_section(&block.name).is_none() {
        let kind = |b: &AsmSectionBlock| b.sh_type.clone().unwrap_or_else(|| "progbits".into());
        if written.sh_type && kind(&block) != kind(first) {
            return changed("type");
        }
        let attrs = |b: &AsmSectionBlock| {
            let mut letters: alloc::vec::Vec<char> =
                b.flags.chars().filter(|c| "awxeMST".contains(*c)).collect();
            letters.sort_unstable();
            letters.dedup();
            (letters, b.group.as_ref().is_some_and(|g| g.comdat))
        };
        if written.flags && attrs(&block) != attrs(first) {
            return changed("attributes");
        }
        if written.flags && block.flags.contains('M') && block.entsize != first.entsize {
            return changed("entity size");
        }
    }
    Ok(first.clone_identity())
}

/// The ELF section an Apple `.section SEGMENT,SECTION[,TYPE[,ATTRIBUTES]]`
/// stands for: one the Mach-O writer lays out itself
/// ([`crate::c5::mach_o_name::standard_section`]), or the pair as its name,
/// classified as the Mach-O reader classifies one -- `pure_instructions`
/// code, the rest of `__TEXT` read-only data, a `zerofill` section
/// zero-fill, the rest of `__DATA` writable data.
fn mach_o_section(
    seg: &str,
    sect: &str,
    rest: &[&str],
) -> Result<AsmSectionBlock, alloc::string::String> {
    let code = rest
        .iter()
        .any(|a| a.split('+').any(|a| a.trim() == "pure_instructions"));
    let zerofill = rest.first().is_some_and(|t| t.trim() == "zerofill");
    let standard = crate::c5::mach_o_name::standard_section(seg, sect);
    let (name, flags, sh_type) = match (seg, standard) {
        (_, Some(".text")) => (".text", "ax", "progbits"),
        (_, Some(".rodata")) => (".rodata", "a", "progbits"),
        (_, Some(".bss")) => (".bss", "aw", "nobits"),
        (_, Some(name)) => (name, "aw", "progbits"),
        ("__TEXT", _) if code => ("", "ax", "progbits"),
        ("__TEXT", _) => ("", "a", "progbits"),
        ("__DATA" | "__DATA_CONST", _) if zerofill => ("", "aw", "nobits"),
        ("__DATA" | "__DATA_CONST", _) => ("", "aw", "progbits"),
        _ => {
            return Err(alloc::format!(
                "inline asm: section `{seg},{sect}` is in a segment the Mach-O writer \
                 places no section of"
            ));
        }
    };
    let name = match name {
        "" => alloc::format!("{seg},{sect}"),
        n => alloc::string::String::from(n),
    };
    Ok(AsmSectionBlock {
        name,
        flags: alloc::string::String::from(flags),
        sh_type: Some(alloc::string::String::from(sh_type)),
        entsize: 0,
        link: None,
        group: None,
        unique: None,
        subsection: 0,
        items: alloc::vec::Vec::new(),
    })
}

/// Whether a section directive wrote a flags string and a type.
#[derive(Clone, Copy)]
struct SectionWritten {
    flags: bool,
    sh_type: bool,
}

/// Parse the argument list of `.pushsection` / `.section`:
/// `name[,"flags"[,@type][,entsize][,link][,group[,comdat]]][,unique,N]`.
/// The entry size follows when the flags hold `M`, the ordering section
/// when they hold `o` and the group name when they hold `G`, in that
/// order; `M` without an entry size and `G` without a group name are
/// dropped.
fn parse_section_args(rest: &str) -> Result<AsmSectionBlock, alloc::string::String> {
    parse_section_directive(rest, false).map(|(block, _)| block)
}

/// [`parse_section_args`], with what the directive wrote. For a Mach-O
/// target a quoted operand holding a comma is text the operands after it
/// continue, as Apple's `as` reads it: `"__DATA,__x",regular` is
/// `__DATA,__x,regular`, and with no operand after it the directive is
/// an error.
fn parse_section_directive(
    rest: &str,
    mach_o: bool,
) -> Result<(AsmSectionBlock, SectionWritten), alloc::string::String> {
    let bad = |p: &str| alloc::format!("inline asm: bad section argument `{p}`");
    fn unquote(p: &str) -> Option<&str> {
        p.strip_prefix('"').and_then(|p| p.strip_suffix('"'))
    }
    let mut parts = split_top_commas(rest).into_iter().peekable();
    if mach_o
        && let Some(spec) = parts
            .peek()
            .and_then(|p| unquote(p))
            .filter(|p| p.contains(','))
    {
        parts.next();
        if parts.peek().is_none() {
            return Err(alloc::format!(
                "inline asm: a comma must follow the quoted Mach-O section operand \
                 `\"{spec}\"`: write `.section {spec}`"
            ));
        }
        let mut fields = spec.split(',').map(str::trim);
        let (seg, sect) = (fields.next().unwrap_or(""), fields.next().unwrap_or(""));
        if seg.is_empty() || sect.is_empty() {
            return Err(bad(spec));
        }
        let rest: alloc::vec::Vec<&str> = fields.chain(parts).collect();
        let written = SectionWritten {
            flags: true,
            sh_type: true,
        };
        return Ok((mach_o_section(seg, sect, &rest)?, written));
    }
    // The name may be quoted (`.section ".table","a"`); the quotes
    // are syntax, not part of the section name.
    let name = parts
        .next()
        .map(|n| unquote(n).unwrap_or(n))
        .filter(|n| !n.is_empty())
        .ok_or_else(|| alloc::string::String::from("inline asm: section name expected"))?;
    // Apple's `segment,section`, which no ELF directive spells: a second
    // operand that is neither a flags string nor a type.
    if !name.starts_with('.')
        && let Some(sect) = parts.next_if(|p| is_asm_symbol_name(p))
    {
        let rest: alloc::vec::Vec<&str> = parts.collect();
        let block = mach_o_section(name, sect, &rest)?;
        let written = SectionWritten {
            flags: true,
            sh_type: true,
        };
        return Ok((block, written));
    }
    let mut flags = alloc::string::String::new();
    if let Some(f) = parts.next_if(|p| p.starts_with('"')) {
        flags = alloc::string::String::from(unquote(f).ok_or_else(|| bad(f))?);
    }
    let sh_type = parts
        .next_if(|p| p.starts_with(['@', '%', '"']))
        .map(|t| alloc::string::String::from(unquote(t).unwrap_or(&t[1..])));
    let written = SectionWritten {
        flags: !flags.is_empty(),
        sh_type: sh_type.is_some(),
    };
    let mut entsize = 0u32;
    if flags.contains('M') {
        if let Some(e) = parts.next() {
            entsize = eval_const_expr(e)
                .filter(|v| (0..=u32::MAX as i64).contains(v))
                .ok_or_else(|| bad(e))? as u32;
        }
        if entsize == 0 {
            flags.retain(|c| c != 'M');
        }
    }
    let link = if flags.contains('o') {
        parts
            .next()
            .map(|l| alloc::string::String::from(unquote(l).unwrap_or(l)))
    } else {
        None
    };
    // A `.gnu.linkonce` group without a linkage is a COMDAT one.
    let mut group = None;
    if flags.contains('G') {
        match parts.next().map(|g| unquote(g).unwrap_or(g)) {
            Some(g) if !g.is_empty() => {
                let comdat = parts.next_if(|p| *p == "comdat").is_some()
                    || name.starts_with(".gnu.linkonce");
                group = Some(AsmSectionGroup {
                    name: alloc::string::String::from(g),
                    comdat,
                    selection: None,
                });
            }
            _ => flags.retain(|c| c != 'G'),
        }
    }
    // The COFF form names a COMDAT selection and the symbol whose section
    // decides it; the section joins that symbol's group.
    if group.is_none()
        && let Some(selection) = parts.peek().and_then(|p| ComdatSelection::from_keyword(p))
    {
        parts.next();
        let symbol = parts
            .next()
            .map(|s| unquote(s).unwrap_or(s))
            .unwrap_or(name);
        group = Some(AsmSectionGroup {
            name: alloc::string::String::from(symbol),
            comdat: true,
            selection: Some(selection),
        });
    }
    // `unique,N` closes the list: a section apart from every other of
    // its name, one per ID.
    let unique = match parts.next_if(|p| *p == "unique") {
        Some(u) => Some(
            (parts.next())
                .and_then(eval_const_expr)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| bad(u))?,
        ),
        None => None,
    };
    if let Some(p) = parts.next() {
        return Err(bad(p));
    }
    let sh_type = match special_section(name) {
        Some(special) => {
            special.merge_flags(name, &mut flags);
            special.section_type(sh_type)
        }
        None => sh_type,
    };
    let block = AsmSectionBlock {
        name: alloc::string::String::from(name),
        flags,
        sh_type,
        entsize,
        link,
        group,
        unique,
        subsection: 0,
        items: alloc::vec::Vec::new(),
    };
    Ok((block, written))
}

/// How a special section's name may continue past its prefix.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SpecialRest {
    /// The prefix is the whole name.
    None,
    /// The prefix alone or followed by `.` and anything.
    Dotted,
    /// Anything.
    Any,
}

/// A name that implies an ELF section type and attributes (bfd's
/// `special_sections` table, first match wins).
struct SpecialSection {
    prefix: &'static str,
    rest: SpecialRest,
    sh_type: &'static str,
    flags: &'static str,
}

/// The rows an assembler source names; the sections a link editor
/// synthesizes (`.dynamic`, `.rela*`, `.symtab`, ...) are left out.
/// TODO: the x86-64 large-model names (`.ldata`, `.lbss`, `.lrodata`),
/// which take `SHF_X86_64_LARGE`.
const SPECIAL_SECTIONS: &[SpecialSection] = {
    use SpecialRest::{Any, Dotted, None};
    const fn row(
        prefix: &'static str,
        rest: SpecialRest,
        sh_type: &'static str,
        flags: &'static str,
    ) -> SpecialSection {
        SpecialSection {
            prefix,
            rest,
            sh_type,
            flags,
        }
    }
    &[
        row(".bss", Dotted, "nobits", "aw"),
        row(".data", Dotted, "progbits", "aw"),
        row(".data1", None, "progbits", "aw"),
        row(".fini", None, "progbits", "ax"),
        row(".fini_array", Dotted, "fini_array", "aw"),
        row(".gnu.linkonce.b", Dotted, "nobits", "aw"),
        row(".gnu.linkonce.n", Dotted, "nobits", "aw"),
        row(".gnu.linkonce.p", Dotted, "progbits", "aw"),
        row(".init", None, "progbits", "ax"),
        row(".init_array", Dotted, "init_array", "aw"),
        row(".noinit", Dotted, "nobits", "aw"),
        row(".note.GNU-stack", None, "progbits", ""),
        row(".note", Any, "note", ""),
        row(".persistent.bss", None, "nobits", "aw"),
        row(".persistent", Dotted, "progbits", "aw"),
        row(".preinit_array", Dotted, "preinit_array", "aw"),
        row(".rodata", Dotted, "progbits", "a"),
        row(".rodata1", None, "progbits", "a"),
        row(".tbss", Dotted, "nobits", "awT"),
        row(".tdata", Dotted, "progbits", "awT"),
        row(".text", Dotted, "progbits", "ax"),
    ]
};

fn special_section(name: &str) -> Option<&'static SpecialSection> {
    SPECIAL_SECTIONS.iter().find(|s| {
        name.strip_prefix(s.prefix)
            .is_some_and(|rest| match s.rest {
                SpecialRest::None => rest.is_empty(),
                SpecialRest::Dotted => rest.is_empty() || rest.starts_with('.'),
                SpecialRest::Any => true,
            })
    })
}

impl SpecialSection {
    /// The type a directive gives the section: the name's when the
    /// directive gives none, and the name's array type over any other
    /// (`@progbits` on `.init_array`).
    fn section_type(&self, given: Option<alloc::string::String>) -> Option<alloc::string::String> {
        let array = self.sh_type.ends_with("_array");
        match given {
            Some(t) if !array => Some(t),
            _ => Some(alloc::string::String::from(self.sh_type)),
        }
    }

    /// The name's attributes add to the written ones unless the
    /// written ones hold another attribute; the link-order, retain and
    /// exclude flags do not count, nor do `M` and `S` after a `.`-suffix
    /// (`.rodata.str1.1`).
    fn merge_flags(&self, name: &str, flags: &mut alloc::string::String) {
        let suffixed = self.rest == SpecialRest::Dotted && name.len() > self.prefix.len();
        let foreign = flags.chars().any(|c| {
            !self.flags.contains(c)
                && !matches!(c, 'o' | 'R' | 'e')
                && !(suffixed && matches!(c, 'M' | 'S'))
        });
        if !foreign {
            let missing: alloc::string::String =
                self.flags.chars().filter(|&c| !flags.contains(c)).collect();
            flags.push_str(&missing);
        }
    }
}

/// Parse one directive inside a named section. A non-directive token is an
/// instruction kept as text for the arch backend to encode.
pub(crate) fn parse_section_item(
    tok: &str,
    rest: &str,
    is_aarch64: bool,
) -> Result<AsmSectionItem, alloc::string::String> {
    // `.inst`'s bytes are an instruction, not a data directive.
    if tok == INST_BYTES_DIRECTIVE {
        let mut bytes = alloc::vec::Vec::new();
        for arg in split_top_commas(rest) {
            bytes.push(
                eval_const_expr(arg).ok_or_else(|| {
                    alloc::format!("inline asm: `.inst` byte `{arg}` is not constant")
                })? as u8,
            );
        }
        return Ok(AsmSectionItem::CodeBytes {
            bytes,
            relocs: alloc::vec::Vec::new(),
            short: None,
        });
    }
    if let Some(w) = data_directive_width(tok, is_aarch64) {
        // A quoted symbol name in the value list may contain any character.
        let values = split_unquoted_commas(rest)
            .into_iter()
            .map(|v| parse_section_value(v.trim()))
            .collect::<Result<alloc::vec::Vec<_>, _>>()?;
        return Ok(AsmSectionItem::Data {
            width: w as u8,
            values,
        });
    }
    if let Some((kind, width)) = align_directive(tok) {
        return parse_align_item(kind, width, rest, is_aarch64);
    }
    match tok {
        ".org" => {
            // `.org new-lc[, fill]`. The fill byte is the last top-level
            // comma-separated argument; the origin keeps the rest, which is
            // itself an expression and may contain commas in no other form.
            let parts = split_top_commas(rest);
            let (rest, fill) = match parts.as_slice() {
                [_] => (rest, 0u8),
                [org, f] => {
                    let v = eval_const_expr(f)
                        .ok_or_else(|| alloc::format!("inline asm: bad `.org` fill `{f}`"))?;
                    (*org, v as u8)
                }
                _ => return Err(alloc::format!("inline asm: bad `.org` operands `{rest}`")),
            };
            let rest = rest.trim();
            if let Some(n) = parse_raw_int(rest).filter(|&n| n >= 0) {
                return Ok(AsmSectionItem::Org(n as u64, fill));
            }
            // `.org label + expr`: the target is a section-local label's offset
            // plus a constant. Split on the first `+`; the label must be a
            // backward numeric reference or a symbol name. `.` is the location
            // counter, not a symbol, so it takes the expression form below.
            let (label, addend) = rest
                .split_once('+')
                .map(|(l, r)| (l.trim(), r.trim()))
                .unwrap_or((rest, "0"));
            if label != "." && (numeric_label_digits(label).is_some() || is_asm_symbol_name(label))
            {
                return Ok(AsmSectionItem::OrgLabel {
                    label: alloc::string::String::from(label),
                    addend: alloc::string::String::from(addend),
                    fill,
                });
            }
            // A general location expression, deferred to layout.
            let probe = AsmExprCtx {
                resolve: &|_| Some(AsmExprLeaf::Abs(1)),
                const_of: &|_| Some(1),
                lax_div: true,
            };
            if eval_asm_value(rest, &probe).is_ok() {
                return Ok(AsmSectionItem::OrgExpr(
                    alloc::string::String::from(rest),
                    fill,
                ));
            }
            Err(alloc::format!("inline asm: bad `.org` offset `{rest}`"))
        }
        // The space-and-fill family. `.skip` and `.space` are the same
        // directive on ELF targets; `.zero` fixes the fill at zero; `.fill`
        // repeats a multi-byte unit.
        ".skip" | ".space" | ".zero" | ".fill" => parse_fill_directive(tok, rest),
        ".uleb128" | ".sleb128" => parse_leb128_directive(tok == ".sleb128", rest),
        _ if is_string_directive(tok) => parse_string_directive(tok, rest),
        ".globl" | ".global" => {
            let name = parse_asm_symbol(rest.trim())
                .ok_or_else(|| alloc::format!("inline asm: bad `{tok}` operand `{rest}`"))?;
            Ok(AsmSectionItem::Global(name))
        }
        // `.ltorg` flushes the AArch64 literal pool accumulated since the
        // previous flush. The arch backend fills the entries in before
        // layout; on a target without a pool the directive deposits nothing.
        ".ltorg" if is_aarch64 => Ok(AsmSectionItem::LiteralPool(alloc::vec::Vec::new())),
        // Assembler-state directives with no effect on the emitted object:
        // `.extern` declares what an unresolved name already is; the arch
        // selectors admit no more than the encoder's table does. `.loc`
        // names a source location for the debug line table, which badc
        // does not emit for asm bodies.
        ".extern" | ".arch" | ".arch_extension" | ".cpu" | ".ltorg" | ".loc" => {
            Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new()))
        }
        // AArch64 build attributes. None is recorded: a zero value says
        // what their absence does, and a set one is refused.
        ".aeabi_subsection" if is_aarch64 => Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new())),
        ".aeabi_attribute" if is_aarch64 => {
            match rest
                .rsplit(',')
                .next()
                .and_then(|v| parse_raw_int(v.trim()))
            {
                Some(0) => Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new())),
                _ => Err(alloc::format!(
                    "inline asm: the build attribute `{}` is not recorded",
                    rest.trim()
                )),
            }
        }
        // `.file "name"` names the unit's STT_FILE symbol; the numbered
        // DWARF form is line-table input like `.loc` and deposits nothing.
        ".file" => {
            if rest.trim_start().starts_with('"') {
                Ok(AsmSectionItem::File(parse_quoted_text(tok, rest)?))
            } else {
                Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new()))
            }
        }
        ".ident" => Ok(AsmSectionItem::Ident(parse_quoted_text(tok, rest)?)),
        // `.cfi_*` describes unwind state to a DWARF consumer and deposits no
        // bytes in this section; it is carried to the frame-table builder,
        // which pairs it with the offset the materializer reaches it at.
        // The `.def name; .scl n; .type n; .endef` block gives a COFF
        // symbol its storage class and type, which the symbol's own
        // definition and binding already decide here.
        ".def" | ".scl" | ".endef" => Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new())),
        // `.seh_*` is a function's PE unwind information, carried as `.cfi_*`
        // is, with the offset the materializer reaches it at.
        _ if tok.starts_with(".seh_") => {
            let ctx = AsmExprCtx {
                resolve: &|_| None,
                const_of: &|_| None,
                lax_div: false,
            };
            let eval = |s: &str| eval_asm_value(s, &ctx).ok().and_then(|v| v.to_abs());
            match cfi::parse_seh_directive(tok, rest.trim(), is_aarch64, &eval) {
                Ok(op) => Ok(AsmSectionItem::Cfi(cfi::CfiOp::Seh(op))),
                Err(m) => Err(alloc::format!("inline asm: {m}")),
            }
        }
        _ if tok.starts_with(".cfi_") => {
            // A frame operand is absolute: no leaf resolves, so an
            // expression naming a label folds to nothing and is rejected.
            let ctx = AsmExprCtx {
                resolve: &|_| None,
                const_of: &|_| None,
                lax_div: false,
            };
            let eval = |s: &str| eval_asm_value(s, &ctx).ok().and_then(|v| v.to_abs());
            match cfi::parse_cfi_directive(tok, rest, &eval) {
                Ok(Some(op)) => Ok(AsmSectionItem::Cfi(op)),
                Ok(None) => Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new())),
                Err(m) => Err(alloc::format!("inline asm: {m}")),
            }
        }
        // `.code16` / `.code32` / `.code64` select the x86 encoding mode for
        // the instructions that follow. The directive deposits no bytes; it
        // reaches the arch backend as a code item, which reads it as the
        // encoder state the rest of the stream assembles under.
        ".code16" | ".code32" | ".code64" if !is_aarch64 => {
            Ok(AsmSectionItem::Code(alloc::string::String::from(tok)))
        }
        // `.att_syntax [prefix]`: the syntax read here; `noprefix` is not.
        ".att_syntax" if !is_aarch64 && matches!(rest.trim(), "" | "prefix") => {
            Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new()))
        }
        ".weak" => {
            let name = parse_asm_symbol(rest.trim())
                .ok_or_else(|| alloc::format!("inline asm: bad `{tok}` operand `{rest}`"))?;
            Ok(AsmSectionItem::Weak(name))
        }
        ".local" => {
            let name = parse_asm_symbol(rest.trim())
                .ok_or_else(|| alloc::format!("inline asm: bad `{tok}` operand `{rest}`"))?;
            Ok(AsmSectionItem::Local(name))
        }
        ".hidden" | ".internal" | ".protected" => {
            let name = parse_asm_symbol(rest.trim())
                .ok_or_else(|| alloc::format!("inline asm: bad `{tok}` operand `{rest}`"))?;
            use crate::c5::program::SymVisibility;
            let vis = match tok {
                ".internal" => SymVisibility::Internal,
                ".protected" => SymVisibility::Protected,
                _ => SymVisibility::Hidden,
            };
            Ok(AsmSectionItem::Visibility { name, vis })
        }
        ".variant_pcs" if is_aarch64 => {
            let name = parse_asm_symbol(rest.trim())
                .ok_or_else(|| alloc::format!("inline asm: bad `{tok}` operand `{rest}`"))?;
            Ok(AsmSectionItem::VariantPcs(name))
        }
        ".reloc" => parse_reloc_directive(rest),
        // `.tlsdesccall sym`: the TLS descriptor call that follows, which the
        // link relaxes with the descriptor sequence (AAELF64).
        ".tlsdesccall" if is_aarch64 => {
            let name = parse_asm_symbol(rest.trim())
                .ok_or_else(|| alloc::format!("inline asm: bad `{tok}` operand `{rest}`"))?;
            Ok(AsmSectionItem::Reloc {
                offset: 0,
                from_here: true,
                rtype: crate::c5::object::elf_reloc_types::R_AARCH64_TLSDESC_CALL,
                target: name,
                addend: 0,
            })
        }
        // A `.set` / `.equ` names a symbol (`.set alias, target`, a unit-level
        // alias), an absolute value (a constant the expander re-emitted for a
        // name with external linkage), or an expression over section-local
        // locations (`.set .Lsz, . - f`). `.equiv` assigns the same way and
        // adds a redefinition error. TODO diagnose a redefinition.
        ".set" | ".equ" | ".equiv" => {
            // `.set ., expr` moves the location counter, as `.org` does.
            if let Some(v) = rest.trim_start().strip_prefix('.')
                && let Some(v) = v.trim_start().strip_prefix(',')
            {
                return parse_section_item(".org", v.trim(), is_aarch64);
            }
            let (Some(name), Some(value)) = split_sym_comma(rest)
                .filter(|(_, v)| !v.is_empty())
                .map(|(s, v)| (parse_asm_symbol(s), Some(v)))
                .unwrap_or((None, None))
            else {
                return Err(alloc::format!(
                    "inline asm: `{tok} {rest}` is not `name, value`"
                ));
            };
            // `.set name, .` values the location counter, not an alias.
            if value != "."
                && let Some(target) = parse_asm_symbol(value)
            {
                return Ok(AsmSectionItem::SymSet { name, target });
            }
            if let Some(v) = parse_raw_int(value) {
                return Ok(AsmSectionItem::AbsSet { name, value: v });
            }
            Ok(AsmSectionItem::SetExpr {
                name,
                expr: alloc::string::String::from(value),
            })
        }
        ".incbin" => parse_incbin_directive(rest),
        ".type" => parse_type_directive(rest),
        ".size" => parse_size_directive(rest),
        // `name = expr` in a section is the assignment spelling of `.set`
        // (a payload's length constants). The expander folds the constant
        // form it sees; one reaching here carries an expression or a symbol.
        _ if !tok.starts_with('.')
            && (rest.starts_with('=') && !rest.starts_with("==")
                || tok
                    .split_once('=')
                    .is_some_and(|(n, e)| is_asm_symbol_name(n) && !e.starts_with('='))) =>
        {
            let (name, expr) = match rest.strip_prefix('=') {
                Some(e) => (tok, alloc::string::String::from(e.trim())),
                None => {
                    let (n, e) = tok.split_once('=').expect("guard admits an assignment");
                    (n, alloc::format!("{} {rest}", e.trim()))
                }
            };
            if !is_asm_symbol_name(name) {
                return Err(alloc::format!("inline asm: bad assignment `{tok} {rest}`"));
            }
            let expr = alloc::string::String::from(expr.trim());
            if is_asm_symbol_name(&expr) && expr != "." {
                return Ok(AsmSectionItem::SymSet {
                    name: alloc::string::String::from(name),
                    target: expr,
                });
            }
            Ok(AsmSectionItem::SetExpr {
                name: alloc::string::String::from(name),
                expr,
            })
        }
        // A non-directive token is an instruction: a replacement sequence in
        // a pushed `"ax"` section, or a trampoline body assembled into
        // `.rodata`. Keep it as text; the arch backend encodes it to bytes and
        // relocations. A token spelled as a directive (`.`-prefixed) that is
        // not recognized is rejected below.
        _ if !tok.starts_with('.') => {
            let line = if rest.is_empty() {
                alloc::string::String::from(tok)
            } else {
                alloc::format!("{tok} {rest}")
            };
            Ok(AsmSectionItem::Code(line))
        }
        _ => Err(alloc::format!(
            "inline asm: unsupported directive `{tok}` in a named section"
        )),
    }
}

/// Parse the space-and-fill family into a single repetition item.
///
/// `.skip count[, fill]` and `.space count[, fill]` repeat one fill byte
/// (zero by default). `.zero count` fixes the fill at zero. `.fill
/// repeat[, size[, value]]` repeats the low `size` bytes of `value`, with
/// `size` defaulting to one and clamped to eight. The count is
/// kept as an expression: it may reference an operand constant, and is
/// resolved once the operand values are known.
pub(crate) fn parse_fill_operands<'a>(
    tok: &str,
    rest: &'a str,
) -> Result<(&'a str, u8, u32), alloc::string::String> {
    let mut fields = rest.split(',').map(str::trim);
    let count = fields.next().unwrap_or("").trim();
    if count.is_empty() {
        return Err(alloc::format!("inline asm: `{tok}` needs a count"));
    }
    let num = |f: Option<&str>| -> Result<Option<i64>, alloc::string::String> {
        match f {
            Some(s) if !s.is_empty() => Ok(Some(parse_raw_int(s).ok_or_else(|| {
                alloc::format!("inline asm: `{tok}` operand `{s}` is not a constant")
            })?)),
            _ => Ok(None),
        }
    };
    let (unit, value) = match tok {
        ".fill" => {
            let size = num(fields.next())?.unwrap_or(1);
            if size < 0 {
                return Err(alloc::format!("inline asm: bad `.fill` size `{size}`"));
            }
            // A unit above eight is clamped rather than rejected.
            (size.min(8) as u8, num(fields.next())?.unwrap_or(0) as u32)
        }
        // `.zero` is `.skip` under another name, fill operand included.
        _ => (1u8, num(fields.next())?.unwrap_or(0) as u32 & 0xff),
    };
    if fields.next().is_some() {
        return Err(alloc::format!("inline asm: too many `{tok}` operands"));
    }
    Ok((count, unit, value))
}

/// True for a directive of the space-and-fill family.
pub(crate) fn is_fill_directive(tok: &str) -> bool {
    matches!(tok, ".skip" | ".space" | ".zero" | ".fill")
}

/// `.ascii` / `.asciz` / `.string`: a comma-separated list of string
/// operands. Adjacent literals within one operand concatenate; `.asciz` and
/// `.string` append one NUL per operand, `.ascii` appends none.
/// Escapes are the assembler's: the C parse already consumed one level, so
/// `\\n` in source arrives here as `\n`.
/// The text of a directive taking one quoted string (`.file`, `.ident`),
/// with the assembler's escape processing.
fn parse_quoted_text(
    tok: &str,
    rest: &str,
) -> Result<alloc::string::String, alloc::string::String> {
    match parse_string_directive(".ascii", rest) {
        Ok(AsmSectionItem::Bytes(b)) => Ok(alloc::string::String::from_utf8_lossy(&b).into_owned()),
        Ok(_) => unreachable!(),
        Err(_) => Err(alloc::format!("inline asm: bad `{tok}` operand `{rest}`")),
    }
}

/// `.ascii`, `.asciz` and `.string`, whose operands are string literals: data
/// bytes, never symbol or label references.
pub(crate) fn is_string_directive(tok: &str) -> bool {
    matches!(tok, ".ascii" | ".asciz" | ".string")
}

pub(crate) fn parse_string_directive(
    tok: &str,
    rest: &str,
) -> Result<AsmSectionItem, alloc::string::String> {
    let b = rest.as_bytes();
    let mut bytes: alloc::vec::Vec<u8> = alloc::vec::Vec::new();
    let mut i = 0usize;
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && b[*i].is_ascii_whitespace() {
            *i += 1;
        }
    };
    loop {
        // One operand: one or more adjacent string literals.
        let mut any = false;
        loop {
            skip_ws(&mut i);
            if b.get(i) != Some(&b'"') {
                break;
            }
            i += 1;
            loop {
                let c = *b.get(i).ok_or_else(|| {
                    alloc::format!("inline asm: unterminated string in `{tok} {rest}`")
                })?;
                i += 1;
                match c {
                    b'"' => break,
                    b'\\' => {
                        let e = *b.get(i).ok_or_else(|| {
                            alloc::format!("inline asm: unterminated escape in `{tok} {rest}`")
                        })?;
                        i += 1;
                        match e {
                            b'n' => bytes.push(b'\n'),
                            b't' => bytes.push(b'\t'),
                            b'r' => bytes.push(b'\r'),
                            b'b' => bytes.push(8),
                            b'f' => bytes.push(12),
                            // Up to three octal digits.
                            b'0'..=b'7' => {
                                let mut v = (e - b'0') as u32;
                                for _ in 0..2 {
                                    match b.get(i) {
                                        Some(&d @ b'0'..=b'7') => {
                                            v = v * 8 + (d - b'0') as u32;
                                            i += 1;
                                        }
                                        _ => break,
                                    }
                                }
                                bytes.push(v as u8);
                            }
                            b'x' => {
                                // Any run of hex digits folds mod 256.
                                let mut v = 0u32;
                                let mut n = 0;
                                while let Some(d) = b.get(i).and_then(|c| (*c as char).to_digit(16))
                                {
                                    v = (v * 16 + d) & 0xff;
                                    i += 1;
                                    n += 1;
                                }
                                if n == 0 {
                                    return Err(alloc::format!(
                                        "inline asm: `\\x` without hex digits in `{tok} {rest}`"
                                    ));
                                }
                                bytes.push(v as u8);
                            }
                            // `\"`, `\\`, and any other escape: the character.
                            _ => bytes.push(e),
                        }
                    }
                    _ => bytes.push(c),
                }
            }
            any = true;
        }
        if !any {
            return Err(alloc::format!(
                "inline asm: string literal expected in `{tok} {rest}`"
            ));
        }
        if tok != ".ascii" {
            bytes.push(0);
        }
        skip_ws(&mut i);
        match b.get(i) {
            None => break,
            Some(b',') => i += 1,
            Some(_) => {
                return Err(alloc::format!(
                    "inline asm: junk after string in `{tok} {rest}`"
                ));
            }
        }
    }
    Ok(AsmSectionItem::Bytes(bytes))
}

/// `.uleb128` / `.sleb128 value[, value...]`: constant values are encoded
/// here; a list reading a label is left to the layout.
fn parse_leb128_directive(
    signed: bool,
    rest: &str,
) -> Result<AsmSectionItem, alloc::string::String> {
    let values: alloc::vec::Vec<&str> = split_top_commas(rest).into_iter().map(str::trim).collect();
    if values.iter().any(|v| v.is_empty()) {
        return Err(alloc::format!("inline asm: bad LEB128 operands `{rest}`"));
    }
    if let Some(consts) = values
        .iter()
        .map(|v| eval_const_expr(v))
        .collect::<Option<alloc::vec::Vec<_>>>()
    {
        let mut bytes = alloc::vec::Vec::new();
        for v in consts {
            super::layout::push_leb128(&mut bytes, signed, v, 0);
        }
        return Ok(AsmSectionItem::Bytes(bytes));
    }
    let probe = AsmExprCtx {
        resolve: &|_| Some(AsmExprLeaf::Abs(1)),
        const_of: &|_| Some(1),
        lax_div: true,
    };
    if let Some(bad) = values.iter().find(|v| eval_asm_value(v, &probe).is_err()) {
        return Err(alloc::format!("inline asm: bad LEB128 value `{bad}`"));
    }
    Ok(AsmSectionItem::Leb128 {
        signed,
        values: values
            .into_iter()
            .map(alloc::string::String::from)
            .collect(),
    })
}

fn parse_fill_directive(tok: &str, rest: &str) -> Result<AsmSectionItem, alloc::string::String> {
    let (count, unit, value) = parse_fill_operands(tok, rest)?;
    Ok(AsmSectionItem::Fill {
        count: alloc::string::String::from(count),
        unit,
        value,
    })
}

/// Resolve a `.skip` / `.fill` repetition count. A negative count emits
/// nothing.
pub(crate) fn eval_fill_count(
    expr: &str,
    const_of: &dyn Fn(u8) -> Option<i64>,
) -> Result<i64, alloc::string::String> {
    let n = eval_asm_count(expr, const_of).ok_or_else(|| {
        alloc::format!("inline asm: fill count `{expr}` is not a constant expression")
    })?;
    Ok(n.max(0))
}

/// Fill-count evaluation with label leaves resolved through `resolve`
/// (section-relative offsets, so same-section differences fold) and the
/// location counter `.` at section offset `here` (`.fill sym - ., 1, 0xcc`
/// pads to a label).
pub(crate) fn eval_fill_count_with(
    expr: &str,
    here: i64,
    const_of: &dyn Fn(u8) -> Option<i64>,
    resolve: &dyn Fn(&str) -> Option<i64>,
) -> Option<i64> {
    let leaf = |t: &str| {
        if t == "." {
            return Some(AsmExprLeaf::Abs(here));
        }
        resolve(t).map(AsmExprLeaf::Abs)
    };
    let ctx = AsmExprCtx {
        resolve: &leaf,
        const_of,
        lax_div: false,
    };
    eval_asm_value(expr, &ctx).ok().and_then(|v| v.to_abs())
}

/// Append `count` repetitions of one fill unit: the low `unit` bytes of the
/// value zero-extended to eight, little-endian. A count that would take the
/// section past [`super::section::MAX_SECTION_BYTES`] appends nothing.
pub(crate) fn push_fill(
    out: &mut alloc::vec::Vec<u8>,
    count: i64,
    unit: u8,
    value: u32,
) -> Result<(), alloc::string::String> {
    let add = count.max(0).saturating_mul(i64::from(unit));
    super::section::check_section_size((out.len() as i64).saturating_add(add))?;
    let bytes = (value as u64).to_le_bytes();
    let unit = &bytes[..unit as usize];
    if unit.iter().all(|&b| b == unit[0]) {
        out.resize(out.len() + add as usize, unit.first().copied().unwrap_or(0));
    } else {
        out.reserve(add as usize);
        for _ in 0..count.max(0) {
            out.extend_from_slice(unit);
        }
    }
    Ok(())
}

/// Split a directive's leading symbol name from the rest of its operands.
/// The name ends at the first non-symbol character and one optional comma
/// follows, so `name, rest` and `name rest` are the same input.
fn split_symbol_operand(rest: &str) -> (&str, &str) {
    let rest = rest.trim();
    let end = if rest.starts_with('"') {
        scan_quoted_symbol(rest).map_or(0, |(_, len)| len)
    } else {
        rest.find(|c: char| !is_symbol_char(c))
            .unwrap_or(rest.len())
    };
    let (name, tail) = rest.split_at(end);
    let tail = tail.trim_start();
    (name, tail.strip_prefix(',').unwrap_or(tail).trim())
}

/// `.type name[,] type`. The comma is optional and the type word stands
/// bare or behind one `@` / `%` / `#` / `"` sigil, so `.type f STT_FUNC`
/// and `.type f, @function` name the same type. Each ELF type has a bare and
/// an `STT_` spelling; badc's symbol model covers function, object, and
/// untyped, and any other type is rejected.
pub(crate) fn parse_type_directive(rest: &str) -> Result<AsmSectionItem, alloc::string::String> {
    // COFF's `.type n` inside a `.def` block: see `.def`.
    if !rest.is_empty() && rest.trim().bytes().all(|b| b.is_ascii_digit()) {
        return Ok(AsmSectionItem::Bytes(alloc::vec::Vec::new()));
    }
    let (raw_name, ty) = split_symbol_operand(rest);
    let name = parse_asm_symbol(raw_name)
        .ok_or_else(|| alloc::format!("inline asm: bad `.type` symbol `{raw_name}`"))?;
    if ty.is_empty() {
        return Err(alloc::format!(
            "inline asm: `.type` expects `name, @type`, got `{rest}`"
        ));
    }
    let word = ty
        .strip_prefix(['@', '%', '#', '"'])
        .unwrap_or(ty)
        .trim_end_matches('"');
    let sym_type = match word {
        "function" | "STT_FUNC" => AsmSymType::Func,
        "object" | "STT_OBJECT" => AsmSymType::Object,
        "gnu_unique_object" => AsmSymType::GnuUniqueObject,
        "notype" | "STT_NOTYPE" => AsmSymType::NoType,
        _ => return Err(alloc::format!("inline asm: unsupported `.type` `{ty}`")),
    };
    Ok(AsmSectionItem::Type { name, sym_type })
}

/// `.size name, expr`. The expression is a byte count evaluated at
/// materialize time; parsing keeps it as text since label offsets are not
/// yet known.
fn parse_size_directive(rest: &str) -> Result<AsmSectionItem, alloc::string::String> {
    let Some((raw_name, expr)) = split_sym_comma(rest) else {
        return Err(alloc::format!(
            "inline asm: `.size` expects `name, expr`, got `{rest}`"
        ));
    };
    let name = parse_asm_symbol(raw_name)
        .ok_or_else(|| alloc::format!("inline asm: bad `.size` symbol `{raw_name}`"))?;
    if expr.is_empty() {
        return Err(alloc::string::String::from(
            "inline asm: empty `.size` expression",
        ));
    }
    Ok(AsmSectionItem::Size {
        name,
        expr: alloc::string::String::from(expr),
    })
}

/// `.incbin "path"[, skip[, count]]`: splice the named file's raw bytes at
/// this point in the section image, `count` of them (the rest of the file
/// when omitted) from offset `skip`. The path resolves against the
/// assembler's working directory, which is the compile's, so a relative
/// path reads relative to the compile cwd.
fn parse_incbin_directive(rest: &str) -> Result<AsmSectionItem, alloc::string::String> {
    let rest = rest.trim();
    let (path, args) = rest
        .strip_prefix('"')
        .and_then(|r| r.split_once('"'))
        .ok_or_else(|| {
            alloc::format!("inline asm: `.incbin` expects a quoted path, got `{rest}`")
        })?;
    let args = args.trim();
    let args = match args.strip_prefix(',') {
        Some(a) => super::macros::split_top_commas(a),
        None if args.is_empty() => alloc::vec::Vec::new(),
        None => {
            return Err(alloc::format!(
                "inline asm: `.incbin`: junk after the path (`{rest}`)"
            ));
        }
    };
    if args.len() > 2 {
        return Err(alloc::format!(
            "inline asm: `.incbin` takes a path, a skip and a count (`{rest}`)"
        ));
    }
    let arg = |k: usize, what: &str| -> Result<Option<usize>, alloc::string::String> {
        let Some(expr) = args.get(k) else {
            return Ok(None);
        };
        eval_asm_count(expr, &|_| None)
            .and_then(|n| usize::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| {
                alloc::format!(
                    "inline asm: `.incbin` {what} `{expr}` is not a non-negative constant"
                )
            })
    };
    let (skip, count) = (arg(0, "skip")?.unwrap_or(0), arg(1, "count")?);
    #[cfg(feature = "std")]
    {
        let bytes = std::fs::read(path).map_err(|e| {
            let resolved = std::env::current_dir()
                .map(|d| d.join(path).display().to_string())
                .unwrap_or_else(|_| alloc::string::String::from(path));
            alloc::format!("inline asm: `.incbin \"{path}\"`: cannot read `{resolved}`: {e}")
        })?;
        let end = count.map_or(Some(bytes.len()), |c| skip.checked_add(c));
        match end {
            Some(end) if skip <= bytes.len() && end <= bytes.len() => {
                Ok(AsmSectionItem::Bytes(bytes[skip..end].to_vec()))
            }
            _ => Err(alloc::format!(
                "inline asm: `.incbin \"{path}\"`: skip {skip} and count {} pass the end of \
                 its {} bytes",
                count.map_or(alloc::string::String::from("(rest)"), |c| alloc::format!(
                    "{c}"
                )),
                bytes.len()
            )),
        }
    }
    #[cfg(not(feature = "std"))]
    {
        let _ = (skip, count);
        Err(alloc::format!(
            "inline asm: `.incbin \"{path}\"` needs host filesystem access"
        ))
    }
}

/// If `s` is a single parenthesised group (the leading `(` matches the
/// trailing `)`), return its interior; otherwise `None`.
fn enclosed_by_parens(s: &str) -> Option<&str> {
    let b = s.as_bytes();
    if b.first() != Some(&b'(') || b.last() != Some(&b')') {
        return None;
    }
    let mut depth = 0u32;
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        if depth == 0 && i + 1 < b.len() {
            return None; // the leading paren closed before the end
        }
    }
    (depth == 0).then(|| s[1..s.len() - 1].trim())
}

/// Strip fully-enclosing parentheses from a label operand. A macro may
/// wrap its label in parentheses (`.long (1b) - .`); the parentheses are
/// grouping, so `(1b)` names the same label as `1b`.
fn strip_label_parens(s: &str) -> &str {
    let mut s = s.trim();
    while let Some(inner) = enclosed_by_parens(s) {
        s = inner;
    }
    s
}

/// If `s` ends with `- loc`, `loc` being `.` or a label or symbol name,
/// return the expression before it and `loc`; otherwise `None`.
fn strip_trailing_location(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_end();
    let at = s.rfind('-')?;
    let loc = s[at + 1..].trim();
    let name = is_symbol_byte;
    let is_loc = loc == "."
        || (!loc.is_empty()
            && loc.bytes().all(name)
            && eval_const_expr_ops(loc, &|_| Some(0)).is_none());
    is_loc.then(|| (s[..at].trim_end(), loc))
}

/// Parse an operand / goto-label relocation value: a `%cN` operand address
/// or `%lN` goto label, with an optional `+ addend` constant expression and
/// `- .` PC-relative marker. Returns `None` when `a` is not such a form (a
/// bare `%cN` stays a constant operand handled by the caller).
fn parse_operand_reloc(a: &str) -> Option<Result<AsmSectionValue, alloc::string::String>> {
    // The operand reference may be wrapped in one paren and subtract the
    // field's own position (`.long (%l[label]) - .`, canonicalized to
    // `(%l0) - .`); the closing paren must follow the operand index.
    let (a, paren) = match a.trim().strip_prefix('(') {
        Some(r) => (r.trim_start(), true),
        None => (a, false),
    };
    let rest = a.strip_prefix('%')?;
    let (goto, rest) = if let Some(r) = rest.strip_prefix('l') {
        (true, r)
    } else {
        // `%c` / `%P` name an operand address; anything else is not this form.
        (
            false,
            rest.strip_prefix('c').or_else(|| rest.strip_prefix('P'))?,
        )
    };
    let end = rest
        .bytes()
        .position(|c| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let idx: u8 = rest.get(..end)?.parse().ok()?;
    let after = rest[end..].trim_start();
    let after = if paren {
        after.strip_prefix(')')?.trim_start()
    } else {
        after
    };
    let (tail, minus) = match strip_trailing_location(after.trim()) {
        Some((base, loc)) => (base, Some(alloc::string::String::from(loc))),
        None => (after.trim(), None),
    };
    // A `%l` goto label always relocates; a `%c` operand only when a
    // location is subtracted or it carries an addend (a bare `%cN` is a
    // plain constant).
    let addend = match tail.strip_prefix('+') {
        Some(rest) => rest.trim(),
        None if tail.is_empty() => "",
        None => return None,
    };
    if !goto && minus.is_none() && addend.is_empty() {
        return None;
    }
    Some(Ok(AsmSectionValue::OperandReloc {
        idx,
        goto,
        addend: alloc::string::String::from(addend),
        minus,
    }))
}

/// Parse one data-directive value: a constant, an operand reference, or
/// a label / symbol reference (optionally `- .` PC-relative).
pub(crate) fn parse_section_value(a: &str) -> Result<AsmSectionValue, alloc::string::String> {
    if let Some(v) = eval_const_expr_wide(a) {
        return Ok(AsmSectionValue::Const(v));
    }
    if let Some((bare, op)) = split_reloc_op(a) {
        let (name, addend) = asm_expr_sym_addend(&bare)
            .ok_or_else(|| alloc::format!("inline asm: bad section value `{a}`"))?;
        return Ok(AsmSectionValue::RelocOp { name, addend, op });
    }
    // A fully-enclosing parenthesis group is grouping only; strip it so
    // `((insn) - .)` (the aarch64 exception table) reduces like `(insn) - .`
    // and `(((x)))` like `x`. A group that closes before the end
    // (`(a) - (b)`, `(1 << 15) | (%0)`) is left for the handling below.
    let a = strip_label_parens(a);
    // `%c0 - .` / `%c0 + %c1 - .` / `%l0 - .`: a relocation to an operand's
    // link-time address or an `asm goto` label.
    if let Some(v) = parse_operand_reloc(a) {
        return v;
    }
    if let Some(rest) = a.strip_prefix('%') {
        let body = rest
            .strip_prefix('c')
            .or_else(|| rest.strip_prefix('P'))
            .unwrap_or(rest);
        if !body.is_empty() && body.bytes().all(|c| c.is_ascii_digit()) {
            let idx: u8 = body
                .parse()
                .map_err(|_| alloc::format!("inline asm: bad operand reference `{a}`"))?;
            return Ok(AsmSectionValue::OperandConst(idx));
        }
        return Err(alloc::format!("inline asm: bad section value `{a}`"));
    }
    // A constant expression mixing integer literals with `%N` operand
    // constants (`(1 << 15) | (%0)`); deferred as text and resolved at
    // materialize time. Label / symbol references are not constants and fall
    // through to the forms below.
    if a.contains('%') && eval_const_expr_ops(a, &|_| Some(0)).is_some() {
        return Ok(AsmSectionValue::Expr(alloc::string::String::from(a)));
    }
    // A relocatable expression: one symbolic base (a label or symbol) plus a
    // constant addend, optionally `- .` PC-relative; or `label_a - label_b`, a
    // constant distance.
    match parse_reloc_expr(a) {
        Ok(v) => Ok(v),
        // Anything richer defers to the location-value evaluator at
        // materialize time, when label offsets and the location counter are
        // known. Placeholder leaves check the syntax only.
        Err(e) => {
            let probe = AsmExprCtx {
                resolve: &|_| Some(AsmExprLeaf::Abs(1)),
                const_of: &|_| Some(1),
                lax_div: true,
            };
            match eval_asm_value(a, &probe) {
                Ok(_) => Ok(AsmSectionValue::LocExpr(alloc::string::String::from(a))),
                Err(_) => Err(e),
            }
        }
    }
}

/// Whether `s` has a `+` or `-` at parenthesis depth zero past its first byte:
/// a real additive split rather than a leading sign on a single leaf.
fn has_top_level_addsub(s: &str) -> bool {
    let mut depth = 0i32;
    for (i, &c) in s.as_bytes().iter().enumerate() {
        match c {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b'+' | b'-' if depth == 0 && i > 0 => return true,
            _ => {}
        }
    }
    false
}

/// Append one additive term to `out`, distributing a `- ( ... )` sign into a
/// parenthesised sub-sum; a group wrapping a single leaf (`(1b)`) is unwrapped
/// and kept whole. Returns false on a malformed (empty) term.
fn push_reloc_term<'a>(
    term: &'a str,
    neg: bool,
    out: &mut alloc::vec::Vec<(bool, &'a str)>,
) -> bool {
    let t = term.trim();
    if t.is_empty() {
        return false;
    }
    if let Some(inner) = enclosed_by_parens(t)
        && has_top_level_addsub(inner)
    {
        return flatten_addsub_terms(inner, neg, out);
    }
    out.push((neg, strip_label_parens(t)));
    true
}

/// Flatten `s` into its additive terms, each tagged with whether it is
/// subtracted from the whole value. `outer_neg` is the sign inherited from an
/// enclosing `- ( ... )`. A double-quoted run is opaque (a quoted symbol name
/// may contain any character). Returns false on unbalanced parentheses or an
/// unterminated quote.
pub(crate) fn flatten_addsub_terms<'a>(
    s: &'a str,
    outer_neg: bool,
    out: &mut alloc::vec::Vec<(bool, &'a str)>,
) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = outer_neg ^ (b.get(i) == Some(&b'-'));
    if matches!(b.get(i), Some(b'+' | b'-')) {
        i += 1;
    }
    let (mut depth, mut start) = (0i32, i);
    while i < b.len() {
        match b[i] {
            b'"' => {
                let (end, closed) = quoted_run(b, i);
                if !closed {
                    return false;
                }
                i = end;
                continue;
            }
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            b'+' | b'-' if depth == 0 => {
                if !push_reloc_term(&s[start..i], neg, out) {
                    return false;
                }
                neg = outer_neg ^ (b[i] == b'-');
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    depth == 0 && push_reloc_term(&s[start..], neg, out)
}

/// Parse a section data value as a relocatable expression: a single symbolic
/// base (a label or symbol) plus a constant addend that folds literals and
/// `%cN` operand constants, optionally `- .` PC-relative. Two bare labels with
/// no addend are a constant distance ([`AsmSectionValue::LabelDiff`]).
fn parse_reloc_expr(a: &str) -> Result<AsmSectionValue, alloc::string::String> {
    let unsupported = || alloc::format!("inline asm: unsupported expression `{a}`");
    let mut terms = alloc::vec::Vec::new();
    if !flatten_addsub_terms(a, false, &mut terms) {
        return Err(unsupported());
    }
    // A symbol name, or a numeric-label reference (`2f`).
    let is_name = |s: &str| {
        is_asm_symbol_name(s) || numeric_label_digits(s).is_some_and(|d| d.len() < s.len())
    };
    // A term is a constant when it evaluates with the operand resolver treated
    // as present; a label or symbol reference does not.
    let is_const = |t: &str| eval_const_expr_ops(t, &|_| Some(0)).is_some();
    let (mut base, mut neg_name) = (None, None);
    let (mut names, mut dots) = (0usize, 0usize);
    let mut addend = alloc::string::String::new();
    for &(neg, t) in &terms {
        // A double-quoted symbol name is valid wherever a bare one is; the
        // quotes are not part of the name.
        let quoted = t.starts_with('"');
        if quoted || (t != "." && !is_const(t) && is_name(t)) {
            let name = match quoted {
                true => parse_asm_symbol(t)
                    .ok_or_else(|| alloc::format!("inline asm: bad section value `{t}`"))?,
                false => alloc::string::String::from(t),
            };
            names += 1;
            if neg {
                neg_name = Some(name);
            } else {
                base = Some(name);
            }
        } else if t == "." {
            dots += 1;
            if !neg {
                return Err(unsupported());
            }
        } else if is_const(t) {
            addend.push_str(if neg { " - " } else { " + " });
            addend.push_str(t);
        } else {
            return Err(alloc::format!("inline asm: bad section value `{t}`"));
        }
    }
    // `label_a - label_b`: a constant distance, no PC-relative term or addend.
    if names == 2
        && dots == 0
        && addend.is_empty()
        && let (Some(m), Some(s)) = (&base, neg_name)
    {
        return Ok(AsmSectionValue::LabelDiff {
            minuend: m.clone(),
            subtrahend: s,
        });
    }
    // A single relocation base with a folded constant addend. `- .` marks it
    // PC-relative; the addend is prefixed with `0` so its leading sign parses.
    match base {
        Some(name) if names == 1 && dots <= 1 => Ok(AsmSectionValue::Ref {
            name,
            pcrel: dots == 1,
            addend: if addend.is_empty() {
                addend
            } else {
                alloc::format!("0{addend}")
            },
        }),
        _ => Err(unsupported()),
    }
}

/// Whether a signed constant fits a data-directive field of `width` bytes,
/// accepting either a signed or an unsigned reading (`-128..=255` for a byte,
/// and so on). An 8-byte field holds any `i64`.
pub(crate) fn value_fits_width(v: i64, width: u8) -> bool {
    let bits = width as u32 * 8;
    if bits >= 64 {
        return true;
    }
    let signed_min = -(1i64 << (bits - 1));
    let unsigned_max = (1i64 << bits) - 1;
    (signed_min..=unsigned_max).contains(&v)
}
