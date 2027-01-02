//! The assembly listing `-S` writes, against the object `-c` writes for the
//! same source. Over the snapshot fixtures each listed instruction starts
//! where llvm-objdump decodes one, holds the bytes the object holds, and
//! reads as the instruction llvm-objdump names, with the same operands
//! where neither side names a symbol; an A64 field a relocation fills names
//! the relocation's symbol. The passes that change bytes after an
//! instruction is formed each leave the listing describing the object:
//! branch relaxation, a branch patched in place, the re-emission over
//! truncated bytes, alignment fill, and the writer's rewrite of an address
//! load into a load from the GOT.
//!
//! The disassembler is `llvm-objdump`, or an `objdump` that is LLVM's; a
//! host with neither skips the corpus check.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    cmd
}

/// The listing `badc -S` writes for `src` under `flags`.
fn listing(dir: &Path, name: &str, src: &str, flags: &[&str]) -> String {
    listing_for("linux-x64", dir, name, src, flags)
}

/// [`listing`] for `target`.
fn listing_for(target: &str, dir: &Path, name: &str, src: &str, flags: &[&str]) -> String {
    let c = dir.join(format!("{name}.c"));
    std::fs::write(&c, src).unwrap();
    let s = dir.join(format!("{name}.s"));
    let out = badc()
        .arg(format!("--target={target}"))
        .args(["-q", "-S"])
        .args(flags)
        .arg(&c)
        .arg("-o")
        .arg(&s)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "-S failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::read_to_string(&s).unwrap()
}

/// One row of a listing or of llvm-objdump's output.
#[derive(Debug, Clone)]
struct Row {
    bytes: Vec<u8>,
    text: String,
    /// The directives a listing writes ahead of the row to mark it
    /// (`.tlsdesccall sym`).
    marks: String,
}

/// A listing's rows by (section, offset), and its labels by offset.
type Rows = BTreeMap<(String, u64), Row>;

/// `xx ` byte tokens, or one `xxxxxxxx` A64 word, ahead of the text of a
/// row.
fn split_bytes(mut rest: &str) -> (Vec<u8>, &str) {
    let mut bytes = Vec::new();
    let r = rest.trim_start_matches([' ', '\t']);
    if let Some(w) = r
        .get(..8)
        .filter(|w| w.bytes().all(|b| b.is_ascii_hexdigit()))
        && r.as_bytes()
            .get(8)
            .is_some_and(|b| *b == b' ' || *b == b'\t')
    {
        let word = u32::from_str_radix(w, 16).unwrap();
        return (word.to_le_bytes().to_vec(), r[9..].trim());
    }
    loop {
        let r = rest.trim_start_matches([' ', '\t']);
        let token = r
            .get(..2)
            .filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit()));
        let sep = r
            .as_bytes()
            .get(2)
            .is_some_and(|b| *b == b' ' || *b == b'\t');
        match token {
            Some(t) if sep => {
                bytes.push(u8::from_str_radix(t, 16).unwrap());
                rest = &r[3..];
            }
            _ => return (bytes, r.trim()),
        }
    }
}

/// The `<offset>:` head of a row line.
fn row_offset(line: &str) -> Option<(u64, &str)> {
    let (head, rest) = line.trim_start().split_once(':')?;
    let off = u64::from_str_radix(head, 16).ok()?;
    rest.starts_with([' ', '\t']).then_some((off, rest))
}

fn parse_listing(text: &str) -> (Rows, BTreeMap<u64, String>) {
    let mut rows = Rows::new();
    let mut labels = BTreeMap::new();
    let mut pending = Vec::new();
    let mut marks = String::new();
    let mut section = String::from(".text");
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("\t.section\t") {
            section = name.trim().to_string();
        } else if let Some(mark) = line.strip_prefix("\t.tlsdesccall\t") {
            marks = mark.trim().to_string();
        } else if let Some((off, rest)) = row_offset(line) {
            let (bytes, text) = split_bytes(rest);
            for l in pending.drain(..) {
                labels.insert(off, l);
            }
            let text = text.to_string();
            let marks = core::mem::take(&mut marks);
            rows.insert((section.clone(), off), Row { bytes, text, marks });
        } else if let Some(l) = line.strip_suffix(':').filter(|l| !l.contains(' ')) {
            pending.push(l.to_string());
        }
    }
    (rows, labels)
}

const PREFIXES: [&str; 14] = [
    "lock", "rep", "repne", "repe", "data16", "addr32", "rex64", "rex.W", "cs", "ds", "es", "fs",
    "gs", "ss",
];

/// The relocations llvm-objdump lists after each row, by the row's
/// (section, offset): the field's offset, the type, the symbol and addend.
type Relocs = BTreeMap<(String, u64), Vec<(u64, String, String)>>;

/// llvm-objdump's rows by (section, offset), a section met again numbered
/// `name#n`; a prefix it prints on a line of its own joins the instruction.
/// Its comment starts at `//` on A64 and at `#` otherwise. The relocations
/// of each row follow it.
fn parse_objdump(text: &str, a64: bool) -> (Rows, Relocs) {
    let mut rows = Rows::new();
    let mut relocs = Relocs::new();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut section = None;
    let mut held: Option<((String, u64), Row)> = None;
    let mut last: Option<(String, u64)> = None;
    for line in text.lines() {
        if let Some(name) = line
            .strip_prefix("Disassembly of section ")
            .and_then(|s| s.strip_suffix(':'))
        {
            let n = seen.entry(name.to_string()).or_default();
            *n += 1;
            section = Some(if *n == 1 {
                name.to_string()
            } else {
                format!("{name}#{n}")
            });
            continue;
        }
        let (Some(s), Some((off, rest))) = (&section, row_offset(line)) else {
            continue;
        };
        let (bytes, text) = split_bytes(rest);
        // A relocation of the last row's field, whose symbol the listing names.
        if let Some(r) = text
            .strip_prefix("R_AARCH64_")
            .or(text.strip_prefix("R_X86_64_"))
        {
            let mut t = r.split_whitespace();
            let (kind, sym) = (t.next().unwrap_or_default(), t.next().unwrap_or_default());
            if let Some(k) = &last {
                let entry = (off, kind.to_string(), sym.replace('\u{1}', ""));
                relocs.entry(k.clone()).or_default().push(entry);
            }
            continue;
        }
        if bytes.is_empty() {
            continue;
        }
        let text = match a64 {
            true => text.split("//").next().unwrap(),
            false => text.split(" #").next().unwrap().split('#').next().unwrap(),
        };
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let key = (s.clone(), off);
        last = Some(key.clone());
        if let Some((k, mut row)) = held.take() {
            if k.0 == key.0 && k.1 + row.bytes.len() as u64 == off {
                row.bytes.extend(bytes);
                row.text = format!("{} {text}", row.text);
                rows.insert(k, row);
                continue;
            }
            rows.insert(k, row);
        }
        if PREFIXES.contains(&text.as_str()) {
            let marks = String::new();
            held = Some((key, Row { bytes, text, marks }));
            continue;
        }
        let marks = String::new();
        rows.insert(key, Row { bytes, text, marks });
    }
    (rows, relocs)
}

/// The mnemonic, the prefixes ahead of it included, and the operands, split
/// at the commas outside parentheses.
fn split_insn(text: &str) -> (String, Vec<String>) {
    // `{disp32}` names the encoding's form and adds no byte.
    let mut words = text.split_whitespace().filter(|&w| w != "{disp32}");
    let mut mnemonic = Vec::new();
    for w in words.by_ref() {
        mnemonic.push(w);
        if !PREFIXES.contains(&w) {
            break;
        }
    }
    let rest = words.collect::<Vec<_>>().join(" ");
    let mut ops = Vec::new();
    let (mut depth, mut cur) = (0, String::new());
    for ch in rest.chars() {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            ',' if depth == 0 => {
                ops.push(cur.trim().to_string());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        ops.push(cur.trim().to_string());
    }
    (mnemonic.join(" "), ops)
}

fn number(s: &str) -> Option<i128> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(s) => (true, s),
        None => (false, s),
    };
    let v = i128::from_str_radix(s.strip_prefix("0x")?, 16).ok()?;
    Some(if neg { -v } else { v })
}

/// Whether listing operand `l` names what llvm-objdump's `o` does: equal,
/// or a symbol or a displacement the listing names where the object holds
/// a field a relocation or the layout fills. Immediates compare at the
/// operation's width.
fn same_operand(l: &str, o: &str, bits: u32) -> bool {
    // The two names of the top of the x87 stack.
    if l == o || (l, o) == ("%st", "%st(0)") {
        return true;
    }
    let (l, o) = match (l.strip_prefix('*'), o.strip_prefix('*')) {
        (Some(l), Some(o)) => (l, o),
        (None, None) => (l, o),
        _ => return false,
    };
    let seg = |s: &str| match s
        .get(..4)
        .filter(|p| p.starts_with('%') && p.ends_with(':'))
    {
        Some(p) => (p.to_string(), s[4..].to_string()),
        None => (String::new(), s.to_string()),
    };
    let ((ls, l), (os, o)) = (seg(l), seg(o));
    if ls != os {
        return false;
    }
    if let (Some(a), Some(b)) = (l.strip_prefix('$'), o.strip_prefix('$')) {
        let mask = if bits >= 64 {
            u64::MAX as i128
        } else {
            (1i128 << bits) - 1
        };
        return match (number(a), number(b)) {
            (Some(x), Some(y)) => x & mask == y & mask,
            (None, Some(_)) => true,
            _ => false,
        };
    }
    if let (Some(lp), Some(op)) = (l.find('('), o.find('(')) {
        let (ld, od) = (&l[..lp], &o[..op]);
        let disp = |d: &str| if d.is_empty() { Some(0) } else { number(d) };
        return l[lp..] == o[op..]
            && (l[lp..] == *"(%rip)" || disp(ld).is_none() || disp(ld) == disp(od));
    }
    // A branch or call target: llvm-objdump names its address.
    !l.starts_with(['%', '$']) && number(&l).is_none() && (o.contains('<') || number(&o).is_some())
}

/// Whether A64 listing operand `l` names what llvm-objdump's `o` does:
/// equal, the address llvm-objdump also names by a symbol, or a symbol the
/// listing names where the object holds a field a relocation (`reloc`) or
/// the layout fills.
fn same_operand_a64(l: &str, o: &str, reloc: bool) -> bool {
    let bare = o.split(" <").next().unwrap();
    if l == o || l == bare {
        return true;
    }
    let symbolic = |s: &str| {
        let s = s.trim_start_matches('[').trim_end_matches([']', '!']);
        let s = s.rsplit(", ").next().unwrap_or(s);
        s.starts_with(':')
            || (s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '.')
                && !s.contains(' '))
    };
    if symbolic(l) && (o.contains(" <") || reloc || bare.trim_start_matches('#').starts_with("0x"))
    {
        return true;
    }
    // A zero offset a relocation, or a fixup badc records in a note of its
    // own, fills, which llvm-objdump leaves out.
    match l.strip_prefix('[').and_then(|l| l.split_once(", ")) {
        Some((base, field)) if field.starts_with(':') => o == format!("[{base}]"),
        _ => false,
    }
}

/// The object and function symbols of llvm-objdump's symbol table by
/// section: (value, size, name).
type Symbols = BTreeMap<String, Vec<(u64, u64, String)>>;

fn parse_symbols(text: &str) -> Symbols {
    let mut syms = Symbols::new();
    let table = text.split("SYMBOL TABLE:").nth(1).unwrap_or_default();
    for line in table.lines().skip(1).take_while(|l| !l.is_empty()) {
        let t: Vec<&str> = line.split_whitespace().collect();
        let kind = t.len() >= 5
            && (t[1..t.len() - 3].iter().any(|f| *f == "O" || *f == "F")
                || t[t.len() - 3].starts_with(".tbss")
                || t[t.len() - 3].starts_with(".tdata"));
        if !kind {
            continue;
        }
        let (Ok(value), Ok(size)) = (
            u64::from_str_radix(t[0], 16),
            u64::from_str_radix(t[t.len() - 2], 16),
        ) else {
            continue;
        };
        let name = t[t.len() - 1].replace('\u{1}', "");
        syms.entry(t[t.len() - 3].to_string())
            .or_default()
            .push((value, size, name));
    }
    syms
}

/// The x86-64 relocation types whose field counts from its own end.
fn pc_relative(kind: &str) -> bool {
    matches!(
        kind,
        "PC32"
            | "PLT32"
            | "GOTPCREL"
            | "GOTPCRELX"
            | "REX_GOTPCRELX"
            | "GOTTPOFF"
            | "GOTPC32_TLSDESC"
            | "TLSGD"
            | "TLSLD"
    )
}

/// `sym` (`name`, `name+0x..` or `name-0x..`) with `by` added to its addend.
fn shift_addend(sym: &str, by: i128) -> String {
    let (base, addend) = match sym.find(['+', '-']).filter(|&i| i > 0) {
        Some(i) => {
            let v = number(&sym[i + 1..]).unwrap_or(0);
            (&sym[..i], if sym.as_bytes()[i] == b'-' { -v } else { v })
        }
        None => (sym, 0),
    };
    match addend + by {
        0 => base.to_string(),
        a if a > 0 => format!("{base}+{a:#x}"),
        a => format!("{base}-{:#x}", -a),
    }
}

/// `text` without the `@` operators that follow a symbol.
fn without_operators(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..at]);
        rest = rest[at + 1..].trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    }
    out + rest
}

/// The spellings a listing may name relocation symbol `sym` by: itself, or
/// for a section's symbol plus an addend, an object or function the section
/// holds there.
fn reloc_names(sym: &str, syms: &Symbols) -> Vec<String> {
    let mut names = vec![sym.to_string()];
    let (base, addend) = match sym.find(['+', '-']).filter(|&i| i > 0) {
        Some(i) => (
            &sym[..i],
            number(&sym[i + 1..]).map(|v| if sym.as_bytes()[i] == b'-' { -v } else { v }),
        ),
        None => (sym, Some(0)),
    };
    let Some(a) = addend else { return names };
    // llvm-objdump leaves a thread-local section's own symbol unnamed.
    let sections: Vec<&str> = match base.is_empty() || base.starts_with(['+', '-']) {
        true => syms
            .keys()
            .map(String::as_str)
            .filter(|s| s.starts_with(".t"))
            .collect(),
        false => vec![base],
    };
    let a = if base.starts_with(['+', '-']) {
        number(&base[1..]).map_or(a, |v| if base.starts_with('-') { -v } else { v })
    } else {
        a
    };
    for (value, size, name) in sections.iter().filter_map(|s| syms.get(*s)).flatten() {
        let (value, size) = (*value as i128, (*size).max(1) as i128);
        if (value..value + size).contains(&a) {
            names.push(match a - value {
                0 => name.clone(),
                d => format!("{name}+{d:#x}"),
            });
        }
    }
    names
}

/// Spellings of an instruction that llvm-objdump names otherwise:
/// a template's mnemonic without the suffix its operands imply, a string
/// or port operation without its implicit operands, a register exchange in
/// GNU as's operand order, the ModRM `reg` operand first, and a segment
/// override on an instruction with no memory operand or a REX.W on one
/// whose operand is 64 bits wide already (a Win64 epilogue's indirect
/// jump), which llvm-objdump leaves out and GNU objdump writes ahead of the
/// mnemonic.
fn alias(lm: &str, lops: &[String], om: &str, oops: &[String]) -> bool {
    let base = |m: &str| m.rsplit(' ').next().unwrap_or(m).to_string();
    let (lb, ob) = (base(lm), base(om));
    let string_op = ["stos", "lods", "movs", "scas", "cmps", "ins", "outs"]
        .iter()
        .any(|s| {
            lb.strip_prefix(s)
                .is_some_and(|r| ["b", "w", "l", "q"].contains(&r))
        });
    match lb.as_str() {
        "fwait" => ob == "wait" && lops == oops,
        "pushf" | "popf" => ob == format!("{lb}q") && lops == oops,
        "crc32" => ob.len() == 6 && ob.starts_with("crc32") && lops == oops,
        "invlpga" => ob == "invlpga",
        _ if lm.split_once(' ').is_some_and(|(p, m)| {
            ["cs", "ds", "es", "fs", "gs", "ss", "rex.W"].contains(&p) && m == om
        }) =>
        {
            lops == oops
        }
        "xchgq" | "xchgl" | "xchgw" | "xchgb" => {
            lm == om
                && lops.len() == 2
                && oops.len() == 2
                && lops[0] == oops[1]
                && lops[1] == oops[0]
        }
        _ => string_op && lm == om && lops.is_empty(),
    }
}

/// The first difference between a listing and llvm-objdump's decoding of
/// the object, `None` when they agree.
fn compare(listing: &str, objdump: &str, a64: bool) -> Vec<String> {
    let (lrows, _) = parse_listing(listing);
    let (orows, relocs) = parse_objdump(objdump, a64);
    let syms = parse_symbols(objdump);
    let mut issues = Vec::new();
    let mut after_data = false;
    for ((section, off), row) in &lrows {
        let at = format!("{section}+{off:#x}");
        if row.text.ends_with("# no text") {
            issues.push(format!("{at}: bytes no row describes"));
            continue;
        }
        // Data the unit placed in the text, which llvm-objdump decodes as
        // instructions that may run past the next instruction's start.
        if row.text.starts_with('.') {
            after_data = true;
            continue;
        }
        let Some(o) = orows.get(&(section.clone(), *off)) else {
            if !after_data {
                issues.push(format!("{at}: `{}` starts inside an instruction", row.text));
            }
            continue;
        };
        after_data = false;
        if o.bytes != row.bytes {
            issues.push(format!(
                "{at}: `{}` holds {:02x?}, the object {:02x?}",
                row.text, row.bytes, o.bytes
            ));
            continue;
        }
        let (lm, lops) = split_insn(&row.text);
        let (om, oops) = split_insn(&o.text);
        let rel = relocs.get(&(section.clone(), *off));
        // An x86-64 row that names a symbol names the one the object
        // relocates its field against; one whose field reads as the value
        // it holds names none.
        let names_symbol = lops.iter().any(|o| {
            let o = o.trim_start_matches(['*', '$']);
            let o = o.split(['(', '@']).next().unwrap_or_default();
            !o.is_empty() && !o.starts_with(['%', '-']) && number(o).is_none()
        });
        for (field, kind, sym) in rel.into_iter().flatten().filter(|_| a64 || names_symbol) {
            // An x86-64 pc-relative field counts from the instruction's end.
            let end = *off + row.bytes.len() as u64;
            let sym = match pc_relative(kind) {
                true => shift_addend(sym, (end - field) as i128),
                false => sym.clone(),
            };
            // An x86-64 operator such as `@tpoff` follows the symbol, ahead
            // of an addend.
            let text = format!("{} {}", without_operators(&row.text), row.marks);
            if !reloc_names(&sym, &syms)
                .iter()
                .any(|n| text.contains(n.as_str()))
            {
                issues.push(format!("{at}: `{}` does not name `{sym}`", row.text));
            }
        }
        if a64 {
            // A relocated move-wide names its shift through the operator's
            // group (`:tprel_g1:`), where llvm-objdump writes `lsl #16`.
            let mut oops = oops;
            if rel.is_some()
                && matches!(om.as_str(), "movz" | "movk")
                && oops.last().is_some_and(|o| o.starts_with("lsl"))
            {
                oops.pop();
            }
            let same = lm == om
                && lops.len() == oops.len()
                && (lops.iter().zip(&oops)).all(|(l, o)| same_operand_a64(l, o, rel.is_some()));
            if !same {
                issues.push(format!("{at}: `{}`, llvm-objdump `{}`", row.text, o.text));
            }
            continue;
        }
        let bits = match om.chars().last() {
            Some('b') => 8,
            Some('w') => 16,
            Some('l') => 32,
            _ => 64,
        };
        let same = lm == om
            && lops.len() == oops.len()
            && lops
                .iter()
                .zip(&oops)
                .all(|(l, o)| same_operand(l, o, bits));
        if !same && !alias(&lm, &lops, &om, &oops) {
            issues.push(format!("{at}: `{}`, llvm-objdump `{}`", row.text, o.text));
        }
    }
    issues
}

/// An LLVM disassembler, or none.
fn llvm_objdump() -> Option<&'static str> {
    ["llvm-objdump", "objdump"].into_iter().find(|tool| {
        Command::new(tool)
            .arg("--version")
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("LLVM"))
    })
}

/// The flags a snapshot fixture pins for `target`, `-c` aside.
fn fixture_flags(src: &str, target: &str) -> Vec<String> {
    let mut flags = Vec::new();
    for line in src.lines() {
        let Some(rest) = line.trim_start().strip_prefix("//") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(spec) = rest.strip_prefix("snapshot-flags") else {
            continue;
        };
        let (scope, list) = match spec.split_once(':') {
            Some((scope, list)) => (scope.trim(), list),
            None => continue,
        };
        if scope.is_empty() || scope == format!("({target})") {
            flags.extend(
                list.split_whitespace()
                    .filter(|f| *f != "-c")
                    .map(String::from),
            );
        }
    }
    flags
}

/// The corpora the listings are checked over: a target and the flags the
/// fixtures compile with beyond their own. The optimizing one goes first,
/// as its fixtures take the longest to compile.
const CORPORA: [(&str, &[&str]); 5] = [
    ("linux-x64", &["-O"]),
    ("linux-x64", &[]),
    ("windows-x64", &[]),
    ("linux-aarch64", &[]),
    ("windows-arm64", &[]),
];

/// The fixtures one llvm-objdump run decodes.
const CHUNK: usize = 8;

/// llvm-objdump's output for each of `objs`, in the order it decoded them.
fn per_object<'a>(text: &'a str, objs: &[PathBuf]) -> Vec<&'a str> {
    let starts: Vec<usize> = (objs.iter())
        .map(|o| {
            let head = format!("{}:\tfile format", o.display());
            text.find(&head).unwrap_or_else(|| panic!("no `{head}`"))
        })
        .chain([text.len()])
        .collect();
    starts.windows(2).map(|w| &text[w[0]..w[1]]).collect()
}

/// Compare the listing with the object for every snapshot fixture `-c`
/// compiles in each of [`CORPORA`]; returns (compared, issues) by corpus.
fn corpora(tool: &str) -> Vec<(usize, Vec<String>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/c");
    let mut fixtures: Vec<(u64, PathBuf)> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .map(|p| (std::fs::metadata(&p).map_or(0, |m| m.len()), p))
        .collect();
    // The larger sources first, so that the run does not end on a long
    // compile.
    fixtures.sort_by(|a, b| b.cmp(a));
    let fixtures: Vec<PathBuf> = fixtures.into_iter().map(|(_, p)| p).collect();
    let dir = TempDir::new("badc-listing-corpora");
    let tasks: Vec<(usize, &[PathBuf])> = (0..CORPORA.len())
        .flat_map(|c| fixtures.chunks(CHUNK).map(move |chunk| (c, chunk)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![(0usize, Vec::new()); CORPORA.len()]);
    let workers = common::threads(1);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                while let Some(&(c, chunk)) =
                    tasks.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let (target, extra) = CORPORA[c];
                    let (mut compiled, mut issues, mut built) = (0, Vec::new(), Vec::new());
                    for fx in chunk {
                        let src = std::fs::read_to_string(fx).unwrap_or_default();
                        let stem = dir.join(format!("{c}-{}", fx.file_stem().unwrap().display()));
                        let (obj, asm) = (stem.with_extension("o"), stem.with_extension("s"));
                        let run = |mode: &str, out: &Path| {
                            badc()
                                .arg(format!("--target={target}"))
                                .arg("-q")
                                .args(extra)
                                .args(fixture_flags(&src, target))
                                .arg(fx)
                                .args([mode, "-o"])
                                .arg(out)
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::piped())
                                .spawn()
                                .unwrap()
                        };
                        let (to_obj, to_asm) = (run("-c", &obj), run("-S", &asm));
                        let to_obj = to_obj.wait_with_output().unwrap();
                        let out = to_asm.wait_with_output().unwrap();
                        // A fixture the target does not compile has no object.
                        if !to_obj.status.success() {
                            continue;
                        }
                        compiled += 1;
                        let name = fx.file_name().unwrap().to_string_lossy().into_owned();
                        if out.status.success() {
                            built.push((name, obj, asm));
                        } else {
                            let err = String::from_utf8_lossy(&out.stderr);
                            issues.push(format!("{name}: -S failed: {err}"));
                        }
                    }
                    if !built.is_empty() {
                        let objs: Vec<PathBuf> = built.iter().map(|b| b.1.clone()).collect();
                        let dis = Command::new(tool)
                            .args(["-dr", "-t"])
                            .args(&objs)
                            .output()
                            .unwrap();
                        let dis = String::from_utf8_lossy(&dis.stdout);
                        for ((name, _, asm), dis) in built.iter().zip(per_object(&dis, &objs)) {
                            let found = compare(
                                &std::fs::read_to_string(asm).unwrap(),
                                dis,
                                target.ends_with("arm64") || target.ends_with("aarch64"),
                            );
                            issues.extend(found.into_iter().map(|i| format!("{name}: {i}")));
                        }
                    }
                    let mut r = results.lock().unwrap();
                    r[c].0 += compiled;
                    r[c].1.extend(issues);
                }
            });
        }
    });
    results.into_inner().unwrap()
}

#[test]
fn every_listed_instruction_is_the_one_the_object_holds() {
    let Some(tool) = llvm_objdump() else {
        common::skip("no LLVM objdump on PATH");
        return;
    };
    for ((target, extra), (compared, issues)) in CORPORA.iter().zip(corpora(tool)) {
        assert!(
            compared > 1000,
            "{target} {extra:?}: {compared} fixtures compiled"
        );
        assert!(
            issues.is_empty(),
            "{target} {extra:?}: {} differences, first: {:#?}",
            issues.len(),
            &issues[..issues.len().min(20)]
        );
    }
}

/// The decorators of an EVEX instruction: a mask, zeroing, a broadcast, and a
/// rounding control.
#[test]
fn an_evex_instruction_is_listed_with_its_decorators() {
    let dir = TempDir::new("evex-decorators");
    let insns = [
        "vmovups %zmm1, %zmm2 {%k1} {z}",
        "vmovups %zmm1, (%rax) {%k7}",
        "vaddps (%rax){1to16}, %zmm1, %zmm2 {%k2}",
        "vaddps {ru-sae}, %zmm1, %zmm2, %zmm3",
        "vrndscaleps $0x1, {sae}, %zmm1, %zmm2",
    ];
    let src = format!("void f(void) {{ __asm__(\"{}\"); }}\n", insns.join("\\n"));
    let text = listing(&dir, "evex", &src, &[]).replace('\t', " ");
    for insn in insns {
        assert!(text.contains(insn), "`{insn}` is not in:\n{text}");
    }
}

/// The rows a listing holds, in order: (offset, length, text).
fn rows(listing: &str) -> Vec<(u64, usize, String)> {
    let (rows, _) = parse_listing(listing);
    rows.into_iter()
        .map(|((_, off), r)| (off, r.bytes.len(), r.text))
        .collect()
}

/// The rows tile the text: each starts where the previous ends, and every
/// byte is described.
fn assert_tiled(listing: &str) {
    let rows = rows(listing);
    for w in rows.windows(2) {
        assert_eq!(w[0].0 + w[0].1 as u64, w[1].0, "{:?} then {:?}", w[0], w[1]);
    }
    assert!(
        rows.iter().all(|r| !r.2.ends_with("# no text")),
        "{listing}"
    );
}

/// The offset of label `name`.
fn label(listing: &str, name: &str) -> u64 {
    let (_, labels) = parse_listing(listing);
    *labels
        .iter()
        .find(|(_, l)| *l == name)
        .unwrap_or_else(|| panic!("no label `{name}` in\n{listing}"))
        .0
}

/// The target of the branch row at `off`, from its displacement field.
fn branch_target(listing: &str, off: u64) -> u64 {
    let (rows, _) = parse_listing(listing);
    let row = rows.iter().find(|((_, o), _)| *o == off).unwrap().1;
    let disp = match row.bytes.as_slice() {
        [0xEB | 0x70..=0x7F, d] => i64::from(*d as i8),
        [0xE9 | 0xE8, d @ ..] | [0x0F, 0x80..=0x8F, d @ ..] => {
            i64::from(i32::from_le_bytes(d.try_into().unwrap()))
        }
        b => panic!("not a direct branch: {b:02x?}"),
    };
    (off as i64 + row.bytes.len() as i64 + disp) as u64
}

/// The branch rows of a listing: (offset, length, mnemonic, target text).
fn branches(listing: &str) -> Vec<(u64, usize, String, String)> {
    rows(listing)
        .into_iter()
        .filter_map(|(off, len, text)| {
            let (m, ops) = split_insn(&text);
            (m.starts_with('j') && !ops[0].starts_with('*')).then(|| (off, len, m, ops[0].clone()))
        })
        .collect()
}

/// A short loop takes rel8 branches and one over a long body keeps rel32:
/// relaxation re-emits the body over the truncated bytes, and each branch
/// names the label of the block its final displacement reaches.
#[test]
fn relaxed_and_long_branches_name_their_targets() {
    let dir = TempDir::new("badc-listing-relax");
    let src = "volatile int sink;\n\
        int f(int n) { int s = 0; for (int i = 0; i < n; i++) s += i; return s; }\n\
        int g(int n) { int s = 0; for (int i = 0; i < n; i++) {\n\
        #define T sink = i; sink = i + 1; sink = i + 2; sink = i + 3;\n\
        T T T T T T T T T T T T } return s; }\n";
    let l = listing(&dir, "relax", src, &["-O"]);
    assert_tiled(&l);
    let all = branches(&l);
    assert!(all.iter().any(|b| b.1 == 2), "no rel8 branch:\n{l}");
    assert!(all.iter().any(|b| b.1 >= 5), "no rel32 branch:\n{l}");
    for (off, _, m, target) in all {
        assert_eq!(
            label(&l, &target),
            branch_target(&l, off),
            "{m} {target}\n{l}"
        );
    }
}

/// The unsigned-to-double conversion skips forward over its large-value
/// path with branches whose displacements are patched once the path is
/// emitted; each reads as the label its patched field reaches.
#[test]
fn a_forward_branch_patched_in_place_names_its_target() {
    let dir = TempDir::new("badc-listing-patch");
    let l = listing(
        &dir,
        "patch",
        "double f(unsigned long x) { return x; }\n",
        &[],
    );
    assert_tiled(&l);
    let patched: Vec<_> = branches(&l)
        .into_iter()
        .filter(|b| b.3.starts_with(".Ltmp"))
        .collect();
    assert!(patched.len() >= 2, "{l}");
    for (off, _, m, target) in patched {
        assert_eq!(
            label(&l, &target),
            branch_target(&l, off),
            "{m} {target}\n{l}"
        );
    }
}

/// Functions aligned to 64 bytes are padded with one-byte `nop`s, each a
/// row of its own; a 32-byte-window padding is the multi-byte NOPs.
#[test]
fn alignment_fill_reads_as_no_ops() {
    let dir = TempDir::new("badc-listing-align");
    let src = "int a(int x) { return x + 1; }\nint b(int x) { return x * 3; }\n";
    let l = listing(&dir, "align", src, &["-falign-functions=64"]);
    assert_tiled(&l);
    assert_eq!(label(&l, "b") % 64, 0, "{l}");
    let fill: Vec<_> = rows(&l)
        .into_iter()
        .filter(|r| r.0 < label(&l, "b") && r.2 == "nop")
        .collect();
    // The longest no-ops that the processor manuals recommend, as few as fit.
    let bytes: usize = fill.iter().map(|r| r.1).sum();
    assert!(!fill.is_empty() && fill.len() <= bytes.div_ceil(9), "{l}");
    let src = "int h(int *p, int n) { int s = 0; for (int i = 0; i < n; i++) { if (p[i] > 3) s += p[i]; else s -= 2; } return s; }\n";
    let l = listing(
        &dir,
        "window",
        src,
        &["-O", "-mbranches-within-32B-boundaries"],
    );
    assert_tiled(&l);
}

/// An extern object's address under `-fPIC` is a `lea` the writer turns
/// into a load from the GOT; the listing reads the load the object holds.
#[test]
fn the_writer_s_got_load_reads_as_a_load() {
    let dir = TempDir::new("badc-listing-got");
    let src = "extern int counter;\nint *f(void) { return &counter; }\n";
    let l = listing(&dir, "got", src, &["-fPIC"]);
    assert_tiled(&l);
    assert!(l.contains(" movq\tcounter@GOTPCREL(%rip), %rax\n"), "{l}");
}

/// The addresses a call sets in its argument registers -- an object, a
/// function, and another unit's object -- read as the symbols they reach.
#[test]
fn address_arguments_name_their_symbols() {
    let dir = TempDir::new("badc-listing-args");
    let src = "int table[4];\nextern int counter;\n\
        static int helper(void) { return 1; }\n\
        void sink(int *t, int (*f)(void), int *c, long k);\n\
        long g(long a) { sink(table, helper, &counter, a); return a + 1; }\n";
    let l = listing(&dir, "args", src, &["-O"]);
    assert_tiled(&l);
    for row in [
        " leaq\ttable(%rip), %rdi\n",
        " leaq\thelper(%rip), %rsi\n",
        "counter@GOTPCREL(%rip), %rdx\n",
    ] {
        assert!(l.contains(row), "no `{row}` in\n{l}");
    }
}

/// With `-g`, a comment names the source line where the code of another line
/// starts, once for each run of rows and again in the next function.
#[test]
fn debug_info_names_the_source_lines() {
    let dir = TempDir::new("badc-listing-lines");
    let src = "int g(int);\nint a(int x) {\n  int y = g(x);\n  return y + 1;\n}\nint c(int x) { return x * 3; }\n";
    for target in ["linux-x64", "linux-aarch64", "windows-x64"] {
        let l = listing_for(target, &dir, "lines", src, &["-g", "-O"]);
        let marks: Vec<_> = l.lines().filter(|l| l.contains("lines.c:")).collect();
        let lines: Vec<_> = marks.iter().filter_map(|m| m.rsplit(':').next()).collect();
        assert_eq!(lines, ["3", "4", "6"], "{target}\n{l}");
        let plain = listing_for(target, &dir, "lines", src, &["-O"]);
        let code: Vec<_> = l.lines().filter(|l| !l.contains("lines.c:")).collect();
        assert_eq!(code, plain.lines().collect::<Vec<_>>(), "{target}");
    }
}

/// `-S -o -` writes the listing to standard output, one per function with
/// its symbol as the label.
#[test]
fn dash_o_dash_writes_standard_output() {
    let dir = TempDir::new("badc-listing-stdout");
    let c = dir.join("s.c");
    std::fs::write(&c, "int sq(int x) { return x * x; }\n").unwrap();
    let out = badc()
        .args(["--target=linux-x64", "-q", "-O", "-S"])
        .arg(&c)
        .args(["-o", "-"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\nsq:\n") && text.contains("retq"), "{text}");
    assert!(!dir.join("-").exists());
}

/// The target of the A64 branch whose word `word` sits at `off`, from its
/// offset field; `None` for another instruction.
fn a64_branch_target(word: u32, off: u64) -> Option<u64> {
    let sext = |v: u32, bits: u32| i64::from(((v << (32 - bits)) as i32) >> (32 - bits));
    let words = match word {
        // b / bl, b.cond, cbz / cbnz, tbz / tbnz.
        w if w & 0x7C00_0000 == 0x1400_0000 => sext(w & 0x03FF_FFFF, 26),
        w if w & 0xFF00_0010 == 0x5400_0000 => sext((w >> 5) & 0x7_FFFF, 19),
        w if w & 0x7E00_0000 == 0x3400_0000 => sext((w >> 5) & 0x7_FFFF, 19),
        w if w & 0x7E00_0000 == 0x3600_0000 => sext((w >> 5) & 0x3FFF, 14),
        _ => return None,
    };
    Some((off as i64 + 4 * words) as u64)
}

/// Every A64 branch to a label within the text names the label its patched
/// field reaches, in a block's branch fixed up after layout, the `va_arg`
/// overflow test patched in place, and an inline-asm branch to a local
/// label that replaces its placeholder word; no placeholder survives.
#[test]
fn a64_patched_branches_name_their_targets() {
    let dir = TempDir::new("badc-listing-a64-branch");
    let src = "#include <stdarg.h>\n\
        int h(int *p, int n) { int s = 0; for (int i = 0; i < n; i++) {\n\
        if (p[i] > 3) s += p[i]; else s -= 2; } return s; }\n\
        int va(int n, ...) { va_list ap; va_start(ap, n); int x = va_arg(ap, int);\n\
        va_end(ap); return x; }\n\
        int as(int x) { int r; __asm__(\"cbz %w1, 1f\\n\\tmov %w0, #1\\n\\tb 2f\\n1:\\n\\t\"\n\
        \"mov %w0, #2\\n2:\" : \"=r\"(r) : \"r\"(x)); return r; }\n";
    for (target, flags) in [("linux-aarch64", &[][..]), ("windows-arm64", &["-O"][..])] {
        let l = listing_for(target, &dir, "branch", src, flags);
        assert_tiled(&l);
        assert!(!l.contains("udf"), "{l}");
        let (rows, _) = parse_listing(&l);
        let mut named = 0;
        for ((_, off), row) in &rows {
            let word = u32::from_le_bytes(row.bytes[..].try_into().unwrap());
            let Some(want) = a64_branch_target(word, *off) else {
                continue;
            };
            let (m, ops) = split_insn(&row.text);
            let target = ops.last().unwrap();
            assert_eq!(label(&l, target), want, "{target}: `{m}` at {off:#x}\n{l}");
            named += 1;
        }
        assert!(named >= 4, "{target}: {named} branches\n{l}");
    }
}

/// Under `-fPIC` an extern object's address on A64 is an `adrp` and `add`
/// pair the writer turns into a load from the GOT; the listing reads the
/// load the object holds, its offset the GOT slot's.
#[test]
fn a64_the_writer_s_got_load_reads_as_a_load() {
    let dir = TempDir::new("badc-listing-a64-got");
    let src = "extern int counter;\nint *f(void) { return &counter; }\n";
    let l = listing_for("linux-aarch64", &dir, "got", src, &["-fPIC"]);
    assert_tiled(&l);
    assert!(l.contains(" adrp\tx0, :got:counter\n"), "{l}");
    assert!(l.contains(" ldr\tx0, [x0, :got_lo12:counter]\n"), "{l}");
}

/// The system instructions an inline-asm template's parser encodes itself
/// read as instructions, not as the words they encode to.
#[test]
fn a64_parser_encoded_template_instructions_read_as_instructions() {
    let dir = TempDir::new("badc-listing-a64-sys");
    let src = "void f(void) { __asm__ volatile(\"msr daifset, #2\\n\\tdmb ish\\n\\t\"\n\
        \"dsb #0\\n\\tisb\\n\\tbti c\\n\\tclrex #3\"); }\n";
    let l = listing_for("linux-aarch64", &dir, "sys", src, &[]);
    assert_tiled(&l);
    for text in [
        "msr\tDAIFSet, #0x2",
        "dmb\tish",
        "ssbb",
        "isb",
        "bti\tc",
        "clrex\t#0x3",
    ] {
        assert!(l.contains(&format!(" {text}\n")), "{text}\n{l}");
    }
    assert!(!l.contains(".inst"), "{l}");
}

/// Functions aligned to 64 bytes on A64 are padded with 4-byte `nop`s, as
/// is an inline-asm `.balign`; an `.org` gap reads as the zeros it places.
#[test]
fn a64_alignment_fill_reads_as_no_ops() {
    let dir = TempDir::new("badc-listing-a64-align");
    let src = "int a(int x) { return x + 1; }\nint b(int x) { return x * 3; }\n";
    let l = listing_for(
        "linux-aarch64",
        &dir,
        "align",
        src,
        &["-falign-functions=64"],
    );
    assert_tiled(&l);
    assert_eq!(label(&l, "b") % 64, 0, "{l}");
    let fill: Vec<_> = rows(&l)
        .into_iter()
        .filter(|r| r.0 < label(&l, "b") && r.2 == "nop")
        .collect();
    assert!(!fill.is_empty() && fill.iter().all(|r| r.1 == 4), "{l}");
    let src = "int f(int x) { __asm__ volatile(\"add %w0, %w0, #1\\n\\t.balign 32\\n\\t\"\n\
        \"add %w0, %w0, #2\\n\\t.org . + 8\\n\\tnop\" : \"+r\"(x)); return x; }\n";
    let l = listing_for("linux-aarch64", &dir, "asm-align", src, &[]);
    assert_tiled(&l);
    let rows = rows(&l);
    let add2 = rows.iter().find(|r| r.2 == "add\tw0, w0, #0x2").expect(&l);
    assert_eq!(add2.0 % 32, 0, "{l}");
    assert!(rows.iter().any(|r| r.2 == ".zero\t8" && r.1 == 8), "{l}");
}

/// A tab, not a space, separates an instruction's mnemonic, prefixes
/// included, from its operands, so that the operands start in one column;
/// an instruction with no operand ends at its mnemonic.
#[test]
fn a_tab_starts_the_operands() {
    let dir = TempDir::new("badc-listing-tab");
    let src = "int f(int *p) { return __atomic_fetch_add(p, 1, __ATOMIC_SEQ_CST); }\n";
    let l = listing(&dir, "tab", src, &["-O"]);
    for text in [
        " movl\t$0x1, %eax\n",
        " lock xaddl\t%eax, (%rdi)\n",
        " retq\n",
    ] {
        assert!(l.contains(text), "{text:?}\n{l}");
    }
    let l = listing_for("linux-aarch64", &dir, "tab", src, &["-O"]);
    for text in [" ldaddal\tw1, w0, [x0]\n", " ret\n"] {
        assert!(l.contains(text), "{text:?}\n{l}");
    }
}

/// A Win64 tail call through a pointer ends in `REX.W JMP r64`, the form
/// the unwinder reads as the epilogue's transfer; its row spells the REX.W
/// as a prefix of `jmpq`, ahead of the tab, which reassembles to its bytes.
#[test]
fn a_win64_indirect_tail_jump_lists_its_rex_w_as_a_prefix() {
    let dir = TempDir::new("badc-listing-rex-w");
    let src = "int g(int (*h)(int), int x) { return h(x); }\n";
    let l = listing_for("windows-x64", &dir, "rexw", src, &["-O"]);
    assert!(
        l.contains("48 ff e0") && l.contains("rex.W jmpq\t*%rax"),
        "{l}"
    );
}

/// A field relocated against a section's own symbol names the object the
/// object file places there: a static array and a thread-local on A64.
/// What a Windows TLS access reads, which badc records in a note of its
/// own rather than a relocation, reads by name: the `_tls_index` slot and
/// the variable's offset in the `.tls` section, of this unit's variable or
/// another's.
#[test]
fn a64_address_references_name_their_objects() {
    let dir = TempDir::new("badc-listing-a64-objects");
    let src = "static int s[4];\nint f(int i) { return s[i & 3]; }\n\
        _Thread_local int t;\nint g(void) { return t; }\n\
        extern _Thread_local int e;\nint h(void) { return e; }\n";
    let l = listing_for("linux-aarch64", &dir, "objects", src, &[]);
    assert_tiled(&l);
    for text in [
        ", s\n",
        ", :lo12:s\n",
        ", :tprel_hi12:t, lsl #12\n",
        ", :tprel_lo12_nc:t\n",
    ] {
        assert!(l.contains(text), "{text}\n{l}");
    }
    let l = listing_for("windows-arm64", &dir, "objects", src, &[]);
    assert_tiled(&l);
    for text in [
        "adrp\tx17, _tls_index\n",
        "ldr\tw17, [x17, :lo12:_tls_index]\n",
        ", :secrel_hi12:t, lsl #12\n",
        ", :secrel_lo12:t\n",
        ", :secrel_hi12:e, lsl #12\n",
        ", :secrel_lo12:e\n",
    ] {
        assert!(l.contains(text), "{text}\n{l}");
    }
}

/// An x86-64 thread-local's offset names its variable: the local-exec
/// immediate a relocation fills (`@tpoff`), and the Windows block offset
/// badc records in a note of its own (`@secrel32`), of an internal-linkage
/// variable too, which the Windows object writes no symbol for. An
/// inline-asm RIP-relative operand outside the encoder's catalog names its
/// object.
#[test]
fn x86_thread_local_offsets_and_asm_rip_operands_name_their_symbols() {
    let dir = TempDir::new("badc-listing-x86-tls");
    let src = "_Thread_local int t;\nstatic _Thread_local long s[4];\n\
        int h(void) { return t; }\nlong g(int i) { return s[i & 3]; }\n\
        typedef int v4 __attribute__((vector_size(16)));\n\
        static const v4 k = {1, 2, 3, 4};\n\
        v4 f(v4 a) { __asm__(\"paddd %1, %0\" : \"+x\"(a) : \"m\"(k)); return a; }\n";
    let l = listing(&dir, "tls", src, &[]);
    for text in ["\t$t@tpoff, %r", "\t$s@tpoff, %r", "\tk(%rip), %xmm"] {
        assert!(l.contains(text), "{text}\n{l}");
    }
    let l = listing_for("windows-x64", &dir, "tls", src, &[]);
    for text in ["\tt@secrel32(%r", "\ts@secrel32(%r", "\tk(%rip), %xmm"] {
        assert!(l.contains(text), "{text}\n{l}");
    }
}

/// The `.text` bytes of an ELF64 relocatable object with the fields its
/// relocations fill zeroed, and those relocations as `(offset, type)`.
fn text_and_relocs(obj: &[u8]) -> (Vec<u8>, Vec<(usize, u32)>) {
    let x86 = u16::from_le_bytes([obj[0x12], obj[0x13]]) == 62;
    let rd32 = |o: usize| u32::from_le_bytes(obj[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(obj[o..o + 8].try_into().unwrap()) as usize;
    let rd16 = |o: usize| usize::from(u16::from_le_bytes([obj[o], obj[o + 1]]));
    let sh = |i: usize| rd64(0x28) + i * rd16(0x3a);
    let names = rd64(sh(rd16(0x3e)) + 0x18);
    let name = |i: usize| {
        let n = &obj[names + rd32(sh(i)) as usize..];
        &n[..n.iter().position(|&b| b == 0).unwrap()]
    };
    let text = (0..rd16(0x3c)).find(|&i| name(i) == b".text").unwrap();
    let (at, len) = (rd64(sh(text) + 0x18), rd64(sh(text) + 0x20));
    let mut bytes = obj[at..at + len].to_vec();
    let mut relocs = Vec::new();
    for i in
        (0..rd16(0x3c)).filter(|&i| rd32(sh(i) + 4) == 4 && rd32(sh(i) + 0x2c) as usize == text)
    {
        let (at, len) = (rd64(sh(i) + 0x18), rd64(sh(i) + 0x20));
        for e in (at..at + len).step_by(24) {
            let (off, kind) = (rd64(e), rd32(e + 8));
            // R_X86_64_64, DTPMOD64, DTPOFF64, TPOFF64 and PC64, and
            // R_AARCH64_ABS64 and PREL64, fill 8 bytes; an AArch64 field
            // lies within its 4-byte word.
            let width = match x86 {
                true if matches!(kind, 1 | 16 | 17 | 18 | 24) => 8,
                false if matches!(kind, 257 | 260) => 8,
                _ => 4,
            };
            bytes[off..off + width].fill(0);
            relocs.push((off, kind));
        }
    }
    relocs.sort_unstable();
    (bytes, relocs)
}

/// The listing, its offset and byte columns dropped, assembles to the code
/// and relocations `-c` writes: the code generator and the assembler encode
/// each instruction in the same form -- a REX prefix only where an operand
/// needs one, the shortest immediate, and the operand-size prefix ahead of
/// `lock`.
#[test]
fn a_listing_reassembles_to_the_code_the_object_holds() {
    let dir = TempDir::new("badc-listing-reassembles");
    let src = "static _Thread_local long tl;\n\
        int less(int a, int b) { return a < b; }\n\
        void put(char *p, char c) { *p = c; }\n\
        long scale(long x) { return x * 6; }\n\
        long *tls(void) { return &tl; }\n\
        short add16(short *p) { return __atomic_fetch_add(p, 1, 5); }\n\
        void or16(short *p, short v) { __atomic_fetch_or(p, v, 5); }\n\
        char xadd8(char *p, char v) { return __atomic_fetch_add(p, v, 5); }\n\
        char swap8(char *p, char v) { return __atomic_exchange_n(p, v, 5); }\n\
        long big(void) { return 0x123456789L; }\n\
        long quot(long a, long b) { return a / b; }\n\
        int ind(int (*f)(void)) { return f(); }\n\
        void relax(void) { __builtin_ia32_pause(); __atomic_thread_fence(5); }\n\
        int first(int n, ...) {\n\
            __builtin_va_list ap; __builtin_va_start(ap, n);\n\
            int v = __builtin_va_arg(ap, int); __builtin_va_end(ap); return v;\n\
        }\n";
    assert_reassembles("linux-x64", &dir, src, &[]);
}

/// The AArch64 listing reassembles likewise: the code generator's
/// encoders take their forms from the catalog the assembler reads.
#[test]
fn an_aarch64_listing_reassembles_to_the_code_the_object_holds() {
    let dir = TempDir::new("badc-listing-reassembles-a64");
    let src = "long ops(long a, long b) {\n\
            return a * b + a / b - a % b + (long)((unsigned long)a >> b) + (a << 3) - (a >> 2);\n\
        }\n\
        int ops32(int a, int b) { return a / b + (int)((unsigned)a / (unsigned)b) + a * b; }\n\
        long bits(unsigned long x) {\n\
            return __builtin_clzl(x) + __builtin_ctzl(x) + __builtin_bswap64(x)\n\
                + __builtin_bswap32((unsigned)x) + __builtin_clz((unsigned)x);\n\
        }\n\
        unsigned long rot(unsigned long x, int n) { return (x >> n) | (x << (64 - n)); }\n\
        long negs(long x) { return -x + ~x; }\n\
        long big(void) { return 0x123456789abcL; }\n\
        long idx(long *p, int i) { return p[i]; }\n\
        unsigned long hi(unsigned long a, unsigned long b) {\n\
            return (unsigned long)(((unsigned __int128)a * b) >> 64);\n\
        }\n\
        void frame(void) { volatile char buf[5000]; buf[0] = 1; }\n\
        long sel(long a, long b) { return a < b ? a : b; }\n\
        int same(long a, long b) { return a == b; }\n\
        int both(long a, long b) { return a > 0 && b > 7; }\n\
        long mask(long x) { return (x & 0xff00) | 0x10; }\n\
        unsigned long field(unsigned long x) { return (x >> 5) & 0x3f; }\n\
        long widen(int x, short y, signed char z) { return (long)x + y + z; }\n\
        unsigned rotw(unsigned x) { return (x >> 3) | (x << 29); }\n\
        unsigned long rotx(unsigned long x) { return (x >> 3) | (x << 61); }\n\
        unsigned long shifts(unsigned long x, long y) { return (x << 7) + (x >> 9) + (y >> 11); }\n\
        long ld(long *p, int *q, short *r, signed char *s, unsigned short *u, unsigned char *b) { return p[3] + q[5] + r[7] + s[9] + u[2] + b[4]; }\n\
        void st(long *p, int *q, short *r, char *s, long v) { p[1] = v; q[2] = v; r[3] = v; s[4] = v; }\n\
        long idx6(long *p, int *q, short *r, signed char *s, unsigned short *u, unsigned char *b, long i) { return p[i] + q[i] + r[i] + s[i] + u[i] + b[i]; }\n\
        void sti(long *p, int *q, short *r, char *s, long i, long v) { p[i] = v; q[i] = v; r[i] = v; s[i] = v; }\n\
        double fl(double *d, float *f, long i) { return d[i] + f[i] + d[3] + f[5]; }\n\
        void fs(double *d, float *f, long i, double v) { d[i] = v; f[i] = (float)v; d[2] = v; f[3] = (float)v; }\n\
        long far(long *p) { return p[-3] + p[600]; }\n\
        struct pair { long a, b; };\n\
        void cp(struct pair *d, const struct pair *s) { *d = *s; }\n\
        long ext(long a);\n\
        long keep(long a, long b, long c, long d) { long x = ext(a); long y = ext(b); return x + y + ext(c + x) + ext(d + y) + a + b + c + d; }\n\
        double fext(double);\n\
        double fkeep(double a, double b) { double x = fext(a); return x + fext(b) + a + b; }\n\
        double fd(double a, double b) { return (a + b) * (a - b) / b; }\n\
        float ff(float a, float b) { return (a + b) * (a - b) / b; }\n\
        double un(double a) { return __builtin_sqrt(a) + __builtin_fabs(a) - (-a) + __builtin_floor(a) + __builtin_ceil(a) + __builtin_trunc(a); }\n\
        float unf(float a) { return __builtin_sqrtf(a) + __builtin_fabsf(a) - (-a) + __builtin_floorf(a) + __builtin_ceilf(a) + __builtin_truncf(a); }\n\
        double cv(float f, long l, unsigned long u) { return (double)f + (double)l + (double)u + (float)l + (float)u; }\n\
        long tl(double d, float f) { return (long)d + (long)f + (long)(unsigned long)d + (long)(unsigned long)f; }\n\
        float nar(double d) { return (float)d; }\n\
        double imm(double a) { return a * 2.5 + 0.0 + 1.0e300; }\n\
        float immf(float a) { return a * 0.5f + 3.0f; }\n\
        double fm(double a, double b, double c) { return __builtin_fma(a, b, c) + __builtin_fma(-a, b, c) + __builtin_fma(a, b, -c) + __builtin_fma(-a, b, -c); }\n\
        float fmf(float a, float b, float c) { return __builtin_fmaf(a, b, c); }\n\
        int lt(double a, double b) { return a < b; }\n\
        int eqf(float a, float b) { return a == b; }\n\
        double pick(double a, double b) { return a < b ? a : b; }\n\
        float pickf(float a, float b) { return a > b ? a : b; }\n\
        long dbits(double d) { union { double d; long l; } u = { d }; return u.l; }\n\
        int fbits(float f) { union { float f; int i; } u = { f }; return u.i; }\n\
        double ms(double a, double b, double c) { return c - a * b; }\n\
        double nms(double a, double b, double c) { return a * b - c; }\n\
        long aadd(long *p, long v) { return __atomic_fetch_add(p, v, __ATOMIC_SEQ_CST); }\n\
        int aand(int *p, int v) { return __atomic_fetch_and(p, v, __ATOMIC_ACQUIRE); }\n\
        short aor(short *p, short v) { return __atomic_fetch_or(p, v, __ATOMIC_RELEASE); }\n\
        char axor(char *p, char v) { return __atomic_fetch_xor(p, v, __ATOMIC_RELAXED); }\n\
        long axchg(long *p, long v) { return __atomic_exchange_n(p, v, __ATOMIC_ACQ_REL); }\n\
        void ainc(int *p) { __atomic_fetch_add(p, 1, __ATOMIC_RELAXED); }\n\
        long aload(long *p) { return __atomic_load_n(p, __ATOMIC_ACQUIRE); }\n\
        int aloads(int *p) { return __atomic_load_n(p, __ATOMIC_SEQ_CST); }\n\
        void astore(long *p, long v) { __atomic_store_n(p, v, __ATOMIC_RELEASE); }\n\
        void astoreb(char *p, char v) { __atomic_store_n(p, v, __ATOMIC_SEQ_CST); }\n\
        int acas(long *p, long e, long d) { return __atomic_compare_exchange_n(p, &e, d, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST); }\n\
        int acash(short *p, short e, short d) { return __atomic_compare_exchange_n(p, &e, d, 0, __ATOMIC_ACQUIRE, __ATOMIC_ACQUIRE); }\n\
        int acas16(__int128 *p, __int128 e, __int128 d) { return __atomic_compare_exchange_n(p, &e, d, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST); }\n\
        __int128 aload16(__int128 *p) { return __atomic_load_n(p, __ATOMIC_SEQ_CST); }\n\
        void copyn(char *d, const char *s, unsigned long n) { __builtin_memcpy(d, s, 37); }\n\
        struct big { long a[9]; };\n\
        struct big pass(struct big b) { b.a[1] += 1; return b; }\n\
        typedef int v4i __attribute__((vector_size(16)));\n\
        typedef short v4h __attribute__((vector_size(8)));\n\
        typedef unsigned char v16b __attribute__((vector_size(16)));\n\
        typedef float v4f __attribute__((vector_size(16)));\n\
        typedef float v2f __attribute__((vector_size(8)));\n\
        typedef double v2d __attribute__((vector_size(16)));\n\
        typedef long v2l __attribute__((vector_size(16)));\n\
        v4i vi(v4i a, v4i b) { return (a + b) * (a - b) ^ (a & b) | b; }\n\
        v4h vh(v4h a, v4h b) { return a * b + a; }\n\
        v4f vf(v4f a, v4f b) { return (a + b) * (a - b) / b; }\n\
        v2f vf2(v2f a, v2f b) { return a * b - a; }\n\
        v2d vd(v2d a, v2d b) { return (a + b) / (a * b - b); }\n\
        int lane2(v4i a) { return a[2]; }\n\
        long lanel(v2l a) { return a[1]; }\n\
        short laneh(v4h a) { return a[3]; }\n\
        unsigned char laneb(v16b a) { return a[5]; }\n\
        v4i ins(v4i a, int x) { a[1] = x; return a; }\n\
        v4i splat(int x) { return (v4i){x, x, x, x}; }\n\
        v2l mk(long a, long b) { return (v2l){a, b}; }\n\
        v4f splatf(float x) { return (v4f){x, x, x, x}; }\n\
        int pop(unsigned long x) { return __builtin_popcountl(x); }\n\
        v4i cpy(v4i a, v4i b) { a[0] = b[3]; return a; }\n\
        float lanef(v4f a) { return a[2]; }\n\
        v4i vld(const int *p, v4i a) { a[2] = *p; return a; }\n\
        void vst(int *p, v4i a) { *p = a[3]; }\n\
        void *ra(void) { return __builtin_return_address(0); }\n\
        void callp(void (*f)(void)) { f(); }\n\
        void trap(void) { __builtin_trap(); }\n\
        _Thread_local int tlv;\n\
        int gettlv(void) { return tlv; }\n";
    let protect = ["-mbranch-protection=standard"];
    for flags in [&[][..], &["-O"], &protect, &["-mbranch-protection=bti"]] {
        assert_reassembles("linux-aarch64", &dir, src, flags);
    }
}

/// The listing of `src` for `target` under `flags`, its offset and byte
/// columns dropped, assembles to the code and relocations `-c` writes.
fn assert_reassembles(target: &str, dir: &Path, src: &str, flags: &[&str]) {
    let l = listing_for(target, dir, "forms", src, flags);
    let asm: String = l
        .lines()
        .map(|line| match row_offset(line) {
            Some((_, rest)) => format!("\t{}\n", split_bytes(rest).1),
            None => format!("{line}\n"),
        })
        .collect();
    let object = |src: &Path, obj: &Path| {
        let out = badc()
            .arg(format!("--target={target}"))
            .args(["-q", "-c"])
            .args(flags)
            .arg(src)
            .arg("-o")
            .arg(obj)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text_and_relocs(&std::fs::read(obj).unwrap())
    };
    let s = dir.join("listing.s");
    std::fs::write(&s, &asm).unwrap();
    let direct = object(&dir.join("forms.c"), &dir.join("forms.o"));
    let reassembled = object(&s, &dir.join("listing.o"));
    assert_eq!(direct.1, reassembled.1, "{flags:?}\n{asm}");
    assert!(direct.0 == reassembled.0, "{flags:?}\n{asm}");
}

/// A call or an address names the symbol the object binds, which a header
/// may redirect from the name the source spells.
#[test]
fn a_call_names_the_symbol_the_object_binds() {
    let dir = TempDir::new("badc-listing-binds");
    let src = "#include <errno.h>\nint e(void) { return errno; }\n";
    let l = listing(&dir, "binds", src, &[]);
    assert!(l.contains("callq\t__errno_location\n"), "{l}");
}
