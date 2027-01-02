//! The text of x86-64 instructions for the assembly listing: AT&T syntax in
//! LLVM's spelling. Immediates and displacements print in hex; a
//! general-purpose instruction carries its operand-size suffix.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::table::{Mnem, Opnd};
pub(crate) use crate::badc_codegen::listing::{Operand, Text};

const R64: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];
const R32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d",
    "r13d", "r14d", "r15d",
];
const R16: [&str; 16] = [
    "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w",
    "r14w", "r15w",
];
const R8: [&str; 16] = [
    "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b",
    "r13b", "r14b", "r15b",
];
const HIGH_BYTE: [&str; 4] = ["ah", "ch", "dh", "bh"];

/// `%reg` of general-purpose register `num` at `width` bytes.
pub fn gpr(num: u8, width: u8) -> String {
    let n = usize::from(num & 15);
    let name = match width {
        8 => R64[n],
        4 => R32[n],
        2 => R16[n],
        _ => R8[n],
    };
    format!("%{name}")
}

/// `%xmmN`, `%ymmN` or `%zmmN` for a vector register of `bytes` bytes.
pub(crate) fn vreg(num: u8, bytes: u8) -> String {
    match bytes {
        32 => format!("%ymm{num}"),
        64 => format!("%zmm{num}"),
        _ => format!("%xmm{num}"),
    }
}

/// `%xmmN`.
pub(crate) fn xmm(num: u8) -> String {
    vreg(num, 16)
}

/// A signed value in hex: `0x10`, `-0x8`.
pub(crate) fn hex(v: i64) -> String {
    if v < 0 {
        format!("-{:#x}", v.unsigned_abs())
    } else {
        format!("{v:#x}")
    }
}

/// An immediate operand: `$0x10`, `$-0x8`.
pub(crate) fn imm(v: i64) -> String {
    format!("${}", hex(v))
}

/// The AT&T operand-size suffix of a `width`-byte operation.
pub(crate) fn suffix(width: u8) -> char {
    match width {
        8 => 'q',
        4 => 'l',
        2 => 'w',
        _ => 'b',
    }
}

/// An assembler operand: a register by its range of the assembler's
/// numbering, memory, or an immediate.
pub(crate) fn concrete(c: super::asm::Concrete) -> String {
    use super::asm::{Concrete, MASK_BASE, XMM_BASE, YMM_BASE, ZMM_BASE};
    use crate::badc_codegen::ir::AsmRegSize;
    let width = |size: AsmRegSize| match size {
        AsmRegSize::Byte => 1,
        AsmRegSize::Word => 2,
        AsmRegSize::Long => 4,
        AsmRegSize::Quad => 8,
    };
    match c {
        Concrete::Reg { reg, size } => match reg {
            0..16 => gpr(reg, width(size)),
            16..24 => format!("%mm{}", reg - 16),
            24..40 => format!("%cr{}", reg - 24),
            40..48 => format!("%db{}", reg - 40),
            48..54 => format!(
                "%{}",
                ["es", "cs", "ss", "ds", "fs", "gs"][usize::from(reg - 48)]
            ),
            r if (XMM_BASE..YMM_BASE).contains(&r) => format!("%xmm{}", r - XMM_BASE),
            r if (YMM_BASE..128).contains(&r) => format!("%ymm{}", r - YMM_BASE),
            128 => String::from("%st"),
            129..136 => format!("%st({})", reg - 128),
            r if (ZMM_BASE..MASK_BASE).contains(&r) => format!("%zmm{}", r - ZMM_BASE),
            r => format!("%k{}", r - MASK_BASE),
        },
        Concrete::HighReg(n) => format!("%{}", HIGH_BYTE[usize::from(n.wrapping_sub(4) & 3)]),
        Concrete::Mem {
            base,
            index,
            scale,
            disp,
            ..
        } => mem(Some(base), index, scale, disp),
        Concrete::AbsMem { disp, .. } => hex(i64::from(disp)),
        Concrete::Moffs { addr, .. } => hex(addr),
        Concrete::Vsib {
            base,
            index,
            scale,
            disp,
        } => {
            let d = if disp != 0 {
                hex(i64::from(disp))
            } else {
                String::new()
            };
            let reg = Concrete::Reg {
                reg: index,
                size: AsmRegSize::Quad,
            };
            format!("{d}({},{},{scale})", gpr(base, 8), concrete(reg))
        }
        Concrete::IndexMem {
            index, scale, disp, ..
        } => mem(None, Some(index), scale, disp),
        Concrete::RipRel { disp, .. } => format!("{}(%rip)", hex(i64::from(disp))),
        Concrete::Imm(v) => imm(v),
    }
}

/// `name` with AT&T-order assembler operands `ops` and the decorators of an
/// EVEX form: the mask on the destination, a broadcast on the memory operand,
/// and a rounding control as an operand behind the immediates.
pub(crate) fn att(name: &str, ops: &[super::asm::Concrete], decor: super::simd::Decor) -> String {
    use super::asm::Concrete;
    // A compare's predicate immediate reads as the mnemonic it names.
    let (v, rest) = match name.strip_prefix('v') {
        Some(rest) => ("v", rest),
        None => ("", name),
    };
    if let Some(kind) = rest.strip_prefix("cmp")
        && matches!(kind, "ps" | "pd" | "ss" | "sd")
        && let Some(&Concrete::Imm(p)) = ops.first()
        && (0..if v.is_empty() { 8 } else { 32 }).contains(&p)
    {
        let predicate = super::asm::predicate_name(p as usize);
        return att(&format!("{v}cmp{predicate}{kind}"), &ops[1..], decor);
    }
    // A far or near indirect branch's operand takes AT&T's `*`.
    let indirect = ["call", "jmp", "lcall", "ljmp"]
        .iter()
        .any(|b| name.starts_with(b));
    let is_imm = |o: &Concrete| matches!(o, Concrete::Imm(_));
    let mut words: Vec<String> = Vec::with_capacity(ops.len() + 1);
    for o in ops {
        let star = if indirect && !is_imm(o) { "*" } else { "" };
        let lanes = match o {
            Concrete::Reg { .. } | Concrete::HighReg(_) | Concrete::Imm(_) => String::new(),
            _ if decor.bcast == 0 => String::new(),
            _ => format!("{{1to{}}}", decor.bcast),
        };
        words.push(format!("{star}{}{lanes}", concrete(*o)));
    }
    if let Some(to) = words.last_mut()
        && decor.mask != 0
    {
        *to += &format!(" {{%k{}}}", decor.mask);
        *to += if decor.zeroing { " {z}" } else { "" };
    }
    if let Some(rc) = decor.rc {
        let at = ops.iter().take_while(|o| is_imm(o)).count();
        words.insert(at, format!("{{{}}}", rc.name()));
    }
    let space = if words.is_empty() { "" } else { " " };
    format!("{name}{space}{}", words.join(", "))
}

/// A data directive over `bytes` in `width`-byte little-endian units:
/// `.byte`, `.short`, `.long` or `.quad`.
pub(crate) fn data(width: u8, bytes: &[u8]) -> String {
    let mut s = String::from(match width {
        8 => ".quad",
        4 => ".long",
        2 => ".short",
        _ => ".byte",
    });
    for (k, unit) in bytes.chunks(usize::from(width.max(1))).enumerate() {
        s.push_str(if k == 0 { " " } else { ", " });
        let mut v = 0u64;
        for (i, b) in unit.iter().enumerate() {
            v |= u64::from(*b) << (8 * i);
        }
        s.push_str(&format!("{v:#x}"));
    }
    s
}

/// The name of a legacy prefix byte.
pub(crate) fn prefix_name(b: u8) -> &'static str {
    match b {
        0xF0 => "lock",
        0xF2 => "repne",
        0xF3 => "rep",
        0x2E => "cs",
        0x36 => "ss",
        0x3E => "ds",
        0x26 => "es",
        0x64 => "fs",
        0x65 => "gs",
        0x66 => "data16",
        0x67 => "addr32",
        _ => "?",
    }
}

/// Segment override `prefix` (`64` fs, `65` gs, ...) on the instruction's
/// memory operand: the first operand with a base, an index or no `$` and
/// no `%`. With no memory operand it reads ahead of the mnemonic (`cs nop`).
pub(crate) fn segment(text: &mut Text, prefix: u8) {
    let seg = match prefix {
        0x26 => "%es:",
        0x2E => "%cs:",
        0x36 => "%ss:",
        0x3E => "%ds:",
        0x64 => "%fs:",
        _ => "%gs:",
    };
    match memory_operand(&text.text) {
        Some(at) => text.insert(at, seg),
        None => text.insert(0, &format!("{} ", prefix_name(prefix))),
    }
}

/// Padding's redundant overrides `prefix` as llvm-objdump reads them: `%cs:`
/// on a memory operand, else nothing.
pub(crate) fn pad_prefix(text: &mut Text, prefix: u8) {
    if prefix == 0x2E
        && let Some(at) = memory_operand(&text.text)
    {
        text.insert(at, "%cs:");
    }
}

/// Where the first memory operand of `text` starts, past a `*`.
fn memory_operand(text: &str) -> Option<usize> {
    let ops = text.find(' ')? + 1;
    let mut at = ops;
    let mut depth = 0;
    let bytes = text.as_bytes();
    for i in ops..=bytes.len() {
        match bytes.get(i) {
            Some(b'(') => depth += 1,
            Some(b')') => depth -= 1,
            Some(b',') | None if depth == 0 => {
                let op = text[at..i].trim_start();
                let start = i - op.len();
                if op.contains('(') || !(op.starts_with('$') || op.starts_with('%')) {
                    return Some(start + usize::from(op.starts_with('*')));
                }
                at = i + 1;
            }
            _ => {}
        }
    }
    None
}

/// `disp(%base,%index,scale)`; a zero displacement and a unit scale are
/// left out.
pub(crate) fn mem(base: Option<u8>, index: Option<u8>, scale: u8, disp: i32) -> String {
    let mut s = if disp != 0 || (base.is_none() && index.is_none()) {
        hex(i64::from(disp))
    } else {
        String::new()
    };
    s.push('(');
    if let Some(b) = base {
        s.push_str(&gpr(b, 8));
    }
    if let Some(i) = index {
        s.push(',');
        s.push_str(&gpr(i, 8));
        if scale != 1 {
            s.push_str(&format!(",{scale}"));
        }
    }
    s.push(')');
    s
}

/// `disp(%base)`.
pub(crate) fn mem_at(base: u8, disp: i32) -> String {
    mem(Some(base), None, 1, disp)
}

/// The relocated field of a catalog instruction the listing names: its offset
/// in the instruction, and whether it is the displacement of a RIP-relative or
/// base-less indexed memory operand or the immediate.
#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Disp(u8),
    Imm(u8),
}

/// A catalog operand. The `slot` field is returned as the text split around
/// it.
fn opnd(o: Opnd, slot: Option<Slot>) -> (String, Option<String>) {
    let slotted = matches!(slot, Some(Slot::Disp(_)));
    match o {
        Opnd::Reg { num, width } => (gpr(num, width), None),
        Opnd::HighByteReg(n) => (
            format!("%{}", HIGH_BYTE[usize::from(n.wrapping_sub(4) & 3)]),
            None,
        ),
        Opnd::Mem {
            base,
            index,
            scale,
            disp,
            ..
        } => (mem(Some(base), index, scale, disp), None),
        Opnd::AbsMem { disp, .. } => (hex(i64::from(disp)), None),
        Opnd::RipRel { disp, .. } if !slotted => (format!("{}(%rip)", hex(disp.into())), None),
        Opnd::RipRel { .. } => (String::new(), Some(String::from("(%rip)"))),
        Opnd::IndexMem {
            index, scale, disp, ..
        } if !slotted => (mem(None, Some(index), scale, disp), None),
        Opnd::IndexMem { index, scale, .. } => {
            let tail = if scale == 1 {
                format!("(,{})", gpr(index, 8))
            } else {
                format!("(,{},{scale})", gpr(index, 8))
            };
            (String::new(), Some(tail))
        }
        Opnd::Imm(_) if matches!(slot, Some(Slot::Imm(_))) => {
            (String::from("$"), Some(String::new()))
        }
        Opnd::Imm(v) => (imm(v), None),
    }
}

/// The AT&T mnemonic of catalog instruction `mnem` with Intel-order operands
/// `ops` and operation width `width`: its size suffix where AT&T takes one.
pub(crate) fn att_mnemonic(mnem: Mnem, width: Option<u8>, ops: &[Opnd]) -> String {
    let reg_width = |o: &Opnd| match *o {
        Opnd::Reg { width, .. } => Some(width),
        Opnd::HighByteReg(_) => Some(1),
        _ => None,
    };
    let opw = width.or_else(|| ops.iter().find_map(reg_width));
    let canon = canonical(mnem.name());
    let name = canon.as_str();
    let mut mnemonic = String::from(name);
    match name {
        "ret" | "call" | "pushf" | "popf" => mnemonic.push('q'),
        "jmp" if ops.iter().any(|o| !matches!(o, Opnd::Imm(_))) => mnemonic.push('q'),
        "movsx" | "movzx" => {
            let src = ops.get(1).and_then(|o| match *o {
                Opnd::Reg { width, .. } | Opnd::Mem { width, .. } => Some(width),
                Opnd::RipRel { width, .. } | Opnd::IndexMem { width, .. } => Some(width),
                _ => None,
            });
            let dst = ops.first().and_then(reg_width);
            mnemonic = format!(
                "mov{}{}{}",
                &name[3..4],
                suffix(src.unwrap_or(1)),
                suffix(dst.unwrap_or(8))
            );
        }
        "movsxd" => mnemonic = String::from("movslq"),
        _ if no_suffix(name) => {}
        _ => {
            if let Some(w) = opw {
                mnemonic.push(suffix(w));
            }
        }
    }
    mnemonic
}

/// The text of catalog instruction `mnem` with Intel-order operands `ops`,
/// `width` its operation width, and `slot` the field the operand slot names.
pub(crate) fn catalog(mnem: Mnem, width: Option<u8>, ops: &[Opnd], slot: Option<Slot>) -> Text {
    let mnemonic = att_mnemonic(mnem, width, ops);
    let canon = canonical(mnem.name());
    let name = canon.as_str();
    // A shift or rotate by one is the `D1` form, whose count is implied.
    let shift_by_one = matches!(
        name,
        "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcl" | "rcr"
    ) && matches!(ops.get(1), Some(Opnd::Imm(1)));
    let ops = if shift_by_one { &ops[..1] } else { ops };
    // An indirect branch's operand takes AT&T's `*`.
    let indirect = matches!(name, "call" | "jmp");
    let mut head = mnemonic;
    let mut at = None;
    let order: alloc::vec::Vec<&Opnd> = ops.iter().rev().collect();
    for (k, o) in order.into_iter().enumerate() {
        head.push_str(if k == 0 { " " } else { ", " });
        if indirect && !matches!(o, Opnd::Imm(_)) {
            head.push('*');
        }
        let (text, tail) = opnd(*o, slot);
        head.push_str(&text);
        if let Some(tail) = tail {
            at = Some(head.len());
            head.push_str(&tail);
        }
    }
    let rip = ops.iter().any(|o| matches!(o, Opnd::RipRel { .. }));
    match (at, slot) {
        (Some(at), Some(Slot::Disp(field))) if rip => Text {
            text: head,
            operand: Some((at, Operand::PcRel { field, width: 4 })),
        },
        (Some(at), Some(Slot::Disp(field) | Slot::Imm(field))) => Text {
            text: head,
            operand: Some((at, Operand::Field { field, width: 4 })),
        },
        _ => Text::from(head),
    }
}

/// The condition-code spellings LLVM prints for the synonyms the catalog
/// also names: `cmovz` reads `cmove`, `setnae` reads `setb`.
fn canonical(name: &str) -> String {
    const SYNONYMS: [(&str, &str); 14] = [
        ("z", "e"),
        ("nz", "ne"),
        ("c", "b"),
        ("nc", "ae"),
        ("nae", "b"),
        ("nb", "ae"),
        ("na", "be"),
        ("nbe", "a"),
        ("nge", "l"),
        ("nl", "ge"),
        ("ng", "le"),
        ("nle", "g"),
        ("pe", "p"),
        ("po", "np"),
    ];
    for prefix in ["cmov", "set", "j"] {
        if let Some(cc) = name.strip_prefix(prefix)
            && let Some((_, c)) = SYNONYMS.iter().find(|(s, _)| *s == cc)
        {
            return format!("{prefix}{c}");
        }
    }
    // The accumulator extensions read in AT&T's spelling.
    String::from(match name {
        "cdqe" => "cltq",
        "cqo" => "cqto",
        "cdq" => "cltd",
        "cwde" => "cwtl",
        "cbw" => "cbtw",
        "cwd" => "cwtd",
        _ => name,
    })
}

/// The text of an instruction the assembler's tables encode as `m`,
/// spelled `name`, with AT&T-order `ops`: a catalog instruction reads as
/// the lowering's own do, another as `name` spells it. `field` is the
/// offset of a RIP-relative displacement.
pub(crate) fn asm_text(
    name: &str,
    m: super::asm::Mnemonic,
    suffix: Option<crate::badc_codegen::ir::AsmRegSize>,
    ops: &[super::asm::Concrete],
    field: Option<u8>,
) -> Text {
    let catalog_form = super::asm::to_table(m, suffix, ops)
        .and_then(|(name, w, ops)| Some((Mnem::from_name(name)?, w, ops)));
    let rip = ops
        .iter()
        .find(|o| matches!(o, super::asm::Concrete::RipRel { .. }));
    let decor = match m {
        super::asm::Mnemonic::Avx512 { decor, .. } => decor,
        _ => Default::default(),
    };
    match (catalog_form, rip.zip(field)) {
        (Some((mnem, w, ops)), _) => catalog(mnem, w, &ops, field.map(Slot::Disp)),
        // The RIP-relative displacement reads as the field the relocation
        // or the layout fills.
        (None, Some((&rip, field))) => {
            let mut text = att(name, ops, decor);
            let disp = concrete(rip);
            match text.find(&disp) {
                Some(at) => {
                    text.replace_range(at..at + disp.len(), "(%rip)");
                    Text {
                        text,
                        operand: Some((at, Operand::PcRel { field, width: 4 })),
                    }
                }
                None => Text::from(text),
            }
        }
        (None, None) => Text::from(att(name, ops, decor)),
    }
}

/// Mnemonics printed without an operand-size suffix: the operand size is
/// implied or the operation has none.
fn no_suffix(name: &str) -> bool {
    matches!(
        name,
        "cltq"
            | "cqto"
            | "cltd"
            | "cwtl"
            | "cbtw"
            | "cwtd"
            | "cqo"
            | "cdq"
            | "cdqe"
            | "leave"
            | "nop"
            | "pause"
            | "ud2"
            | "int3"
            | "syscall"
            | "endbr64"
            | "lfence"
            | "mfence"
            | "sfence"
            | "rdtsc"
            | "rdtscp"
            | "cpuid"
            | "hlt"
            | "invlpga"
            | "invept"
            | "invpcid"
            | "invvpid"
    ) || name.starts_with('j')
        || name.starts_with("set")
}
