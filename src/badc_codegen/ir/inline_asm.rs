//! Inline assembly operands, constraints, and template properties.

use super::*;

/// Register-name size for an inline-asm template `%`-reference, from a
/// GNU C operand-size modifier (`%b`/`%w`/`%k`/`%q` -> byte/word/long/quad
/// sub-register name). Absent modifier defaults to the operand's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsmRegSize {
    Byte,
    Word,
    Long,
    Quad,
}

impl AsmRegSize {
    pub fn from_width(width: u8) -> AsmRegSize {
        match width {
            1 => AsmRegSize::Byte,
            2 => AsmRegSize::Word,
            4 => AsmRegSize::Long,
            _ => AsmRegSize::Quad,
        }
    }
    pub fn bytes(self) -> u8 {
        match self {
            AsmRegSize::Byte => 1,
            AsmRegSize::Word => 2,
            AsmRegSize::Long => 4,
            AsmRegSize::Quad => 8,
        }
    }
}

/// Constraint on one extended-asm operand (x86_64 register classes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AsmConstraint {
    /// Any allocatable general register (`r`, or the register arm of
    /// `rm`/`g`).
    Reg,
    /// Any allocatable SIMD/FP register (AArch64 `w`): the operand value is
    /// held in a `d`/`s` register and `%N` resolves to it.
    Fp,
    /// A specific general register named by a class letter (`a`->rax,
    /// `b`->rbx, `c`->rcx, `d`->rdx, `S`->rsi, `D`->rdi); the value is
    /// the architectural register number.
    Fixed(u8),
    /// An operand naming a `register T v asm("reg")` variable: the
    /// operand IS that register. `%N` resolves to it, and no value moves
    /// in or out -- the variable has no storage behind it, so there is
    /// nothing to load from or store back to. The register is also left
    /// out of the save / restore set, since the binding's purpose is for
    /// the asm to see and affect that exact register.
    Bound(u8),
    /// Matching constraint (`"0".."9"`): shares the register assigned to
    /// the operand at that index (an earlier output).
    Match(u8),
    /// Register-or-immediate (`g`, `ri`, `rI`, `ci`): an input whose value
    /// is a constant the immediate class `imm` admits (`i` / `n` admit any
    /// constant, a range letter its range) prints as that immediate;
    /// otherwise the value is loaded into a register -- the architectural
    /// register `reg` names, or any allocatable one when `None`.
    RegOrImm { reg: Option<u8>, imm: char },
    /// Immediate-only (`i`, `n`).
    Imm,
    /// GCC `X`, any operand. `asm::resolve_any_operands` settles it as the
    /// SSA builder finishes the function, before any pass reads it: to `Imm`
    /// for a constant or a link-time address, which prints as `i` prints
    /// one, and to `Reg` otherwise.
    Any,
    /// A memory operand (`m`, `=m`, `+m`): the operand argument is the
    /// object's address, and the template `%N` is a memory reference
    /// through it (not a register). Assigned a register to hold the
    /// address; the instruction dereferences that register.
    Mem,
    /// A flag output (`=@cc<cond>`): the asm block's condition flags are
    /// the operand's value. The payload is the x86_64 condition-code
    /// nibble; after the template runs, `set<cond>` materializes 0 or 1
    /// into the destination, zero-extended to the operand width.
    Flags(u8),
    /// AArch64 `Q` (`Q`, `=Q`, `+Q`): a memory operand whose address is a
    /// single base register with no offset, the addressing mode the
    /// acquire/release and exclusive instructions take. Assigned a
    /// register to hold the address; a template `%N` substitutes as `[xN]`.
    MemBase,
}

/// x86 named-address-space qualifier on a memory operand's object
/// (`__seg_gs` / `__seg_fs`): the memory reference rides a segment
/// override prefix. `None` for an unqualified operand and on every
/// target without segment registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AsmSeg {
    None,
    Gs,
    Fs,
}

/// One operand of an extended-asm statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AsmOperand {
    pub constraint: AsmConstraint,
    /// `=`/`+` output: the operand argument is the destination address.
    pub is_output: bool,
    /// `+` read-write output: the current value is loaded into the
    /// operand register before the instruction and stored after.
    pub is_rw: bool,
    /// Operand access width in bytes (from the C operand type). Drives
    /// the default register-name size of a `%N` reference and the width
    /// of the load / store through an output address.
    pub width: u8,
    /// Segment override for a memory operand whose object is
    /// `__seg_gs` / `__seg_fs`-qualified (x86 only).
    pub seg: AsmSeg,
    /// The argument is a constant or an address formed at the site
    /// (`asm::asm_operand_static`): no register, no slot, and its definition
    /// may be dead. Set by `asm::mark_static_operands` before allocation.
    pub static_arg: bool,
    /// A SIMD operand passing its value, not the object's address.
    /// An output's value, one per statement at most, is the instruction's
    /// own, and its argument `NO_VALUE`.
    pub value: bool,
    /// The operand's object is volatile-qualified, so the statement's write
    /// to it is an access the abstract machine performs (C99 6.7.3p6).
    pub volatile_object: bool,
    /// `&` output: the template writes it before it has read every input,
    /// so it may not share a register with one.
    pub early_clobber: bool,
    /// The registers of its file that an operand may take, as a mask: for an
    /// `Fp` one AArch64 `x` / `y` the first 16 / 8, x86 `Yz` and a named
    /// register one; for a general one x86 `Q` four; 0 for any.
    pub regs: u32,
}

/// A parsed GNU C extended-asm statement (`asm(template : outputs :
/// inputs : clobbers)`). The template's `%N` / `%<size>N` references
/// are substituted with the operands' assigned registers at emit time.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AsmBlock {
    /// Template bytes, adjacent-literal concatenation already resolved.
    pub template: Vec<u8>,
    /// Operands in `%N` numbering order (outputs first, then inputs).
    pub operands: Vec<AsmOperand>,
    /// Registers the template may destroy, as a bitmask over register
    /// numbers 0..15. The allocator keeps values live across the
    /// statement out of them; the emit saves and restores only the ones
    /// that still hold something (`Allocation::asm_preserve`).
    pub clobber_regs: u32,
    /// SIMD/FP registers named in the clobber list, as a bitmask over the FP
    /// register file (independent of `clobber_regs`): any view of a SIMD
    /// register on AArch64, an `xmm` register on x86-64.
    pub clobber_fp_regs: u32,
    /// The registers of both files among these that the template overwrites only after it has read
    /// its inputs: an input may have one if no other register is free.
    pub late_clobbers: (u32, u32),
    /// A `"memory"` clobber was listed: an ordering barrier for memory
    /// accesses (C practice for `asm volatile("" ::: "memory")`).
    pub clobber_memory: bool,
    /// A basic asm statement, with no operand lists: its template reaches the
    /// assembler without substitution (`%k1` is an opmask register).
    pub basic: bool,
    /// `asm volatile`, basic asm, `asm goto`, or extended asm with no outputs.
    pub volatile: bool,
}

/// The register class operand `i` of `operands` takes: a matching input
/// takes the class of the output it names.
pub(crate) fn asm_operand_class(operands: &[AsmOperand], i: usize) -> AsmConstraint {
    match operands[i].constraint {
        AsmConstraint::Match(n) => operands
            .get(n as usize)
            .map_or(AsmConstraint::Match(n), |o| o.constraint),
        c => c,
    }
}

impl AsmBlock {
    /// Whether an operand is a vector of 32 or 64 bytes.
    pub(crate) fn has_wide_operand(&self) -> bool {
        self.operands.iter().any(|o| o.width >= 32)
    }

    /// [`asm_operand_class`] of operand `i`.
    pub(crate) fn operand_class(&self, i: usize) -> AsmConstraint {
        asm_operand_class(&self.operands, i)
    }

    /// True when this statement is a non-volatile extended asm computing a
    /// single register value purely from its operands and read-only machine
    /// state, with no memory syntax, directives, labels, or side effects.
    pub fn is_pure_value(&self) -> bool {
        if self.volatile
            || self.basic
            || self.clobber_memory
            || self.template.is_empty()
            || self.references_sp()
        {
            return false;
        }
        let mut outputs = 0usize;
        for o in &self.operands {
            if o.volatile_object
                || matches!(
                    o.constraint,
                    AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
                )
            {
                return false;
            }
            if o.is_output {
                outputs += 1;
                if !o.value {
                    return false;
                }
            }
        }
        outputs == 1 && Self::template_is_register_pure(&self.template)
    }

    pub(super) fn template_is_register_pure(t: &[u8]) -> bool {
        let Ok(s) = core::str::from_utf8(t) else {
            return false;
        };
        if s.bytes()
            .any(|b| matches!(b, b'[' | b'(' | b'.' | b':' | b'"'))
        {
            return false;
        }
        let mut has_insn = false;
        let bytes = s.as_bytes();
        let mut cleaned = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                cleaned.push(b' ');
            } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            } else {
                cleaned.push(bytes[i]);
                i += 1;
            }
        }
        let Ok(clean) = core::str::from_utf8(&cleaned) else {
            return false;
        };
        for stmt in clean.split(['\n', ';']) {
            let trimmed = stmt.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut word = trimmed
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if word.is_empty() {
                return false;
            }
            if matches!(word.as_str(), "rex" | "data16" | "addr32") {
                word = trimmed
                    .split(|c: char| c.is_ascii_whitespace())
                    .nth(1)
                    .unwrap_or("")
                    .to_ascii_lowercase();
            }
            let m = word.as_str();
            let impure = matches!(
                m,
                "b" | "bl"
                    | "blr"
                    | "br"
                    | "brk"
                    | "cbz"
                    | "cbnz"
                    | "tbz"
                    | "tbnz"
                    | "ret"
                    | "retq"
                    | "svc"
                    | "hvc"
                    | "smc"
                    | "hlt"
                    | "msr"
                    | "rdmsr"
                    | "wrmsr"
                    | "cli"
                    | "cld"
                    | "clac"
                    | "clts"
                    | "clrex"
                    | "eret"
                    | "lock"
                    | "dc"
                    | "ic"
                    | "tlbi"
                    | "at"
                    | "dsb"
                    | "dmb"
                    | "isb"
                    | "mfence"
                    | "lfence"
                    | "sfence"
                    | "pause"
                    | "yield"
                    | "wfi"
                    | "wfe"
                    | "sev"
                    | "sevl"
                    | "cpuid"
                    | "xgetbv"
                    | "xsetbv"
                    | "rdtsc"
                    | "rdtscp"
                    | "rdpmc"
                    | "rdseed"
                    | "rdrand"
                    | "in"
                    | "inb"
                    | "inw"
                    | "inl"
                    | "out"
                    | "outb"
                    | "outw"
                    | "outl"
                    | "sgdt"
                    | "sidt"
                    | "sldt"
                    | "str"
                    | "lgdt"
                    | "lidt"
                    | "lldt"
                    | "ltr"
            ) || m.starts_with("call")
                || m.starts_with("jmp")
                || m.starts_with('j')
                || m.starts_with("int")
                || m.starts_with("iret")
                || m.starts_with("sys")
                || m.starts_with("ud")
                || m.starts_with("push")
                || m.starts_with("pop")
                || m.starts_with("rep")
                || m.starts_with("movs")
                || m.starts_with("stos")
                || m.starts_with("lods")
                || m.starts_with("cmps")
                || m.starts_with("scas")
                || m.starts_with("xchg")
                || m.starts_with("cmpxchg")
                || m.starts_with("ld")
                || m.starts_with("st")
                || m.starts_with("cas")
                || m.starts_with("swp")
                || m.starts_with("clflush")
                || m.starts_with("fnst")
                || m.starts_with("fld")
                || m.starts_with("fxsave")
                || m.starts_with("fxrstor")
                || m.starts_with("nop")
                || (m == "mrs" && Self::mrs_reads_changing_state(trimmed));
            if impure {
                return false;
            }
            has_insn = true;
        }
        has_insn
    }

    /// Whether the system register an `mrs` statement reads changes with no
    /// write from software: the counter-timer, performance-monitor and
    /// random-number registers (`rdtsc`, `rdpmc` and `rdrand` on x86-64), or
    /// one named by its generic `s<op0>_<op1>_c<n>_c<m>_<op2>` encoding.
    fn mrs_reads_changing_state(stmt: &str) -> bool {
        let reg = stmt
            .split(',')
            .nth(1)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        reg.starts_with("cnt")
            || reg.starts_with("pm")
            || reg.starts_with("rndr")
            || (reg.starts_with('s') && reg.as_bytes().get(1).is_some_and(u8::is_ascii_digit))
    }

    /// True when the template names the stack pointer (a token
    /// [`sp_tokens`] finds) other than as text a directive keeps from every
    /// instruction ([`directive_keeps_token`]). Such asm can capture or
    /// switch the stack -- the setjmp / longjmp / stack-switch idioms -- so
    /// an activation of the surrounding frame may stay live while later code
    /// in the same frame runs, and may be resumed afterwards. Lifetimes are
    /// then not bounded by the CFG or the C block structure, and
    /// frame-storage sharing decisions must exclude the function.
    pub fn references_sp(&self) -> bool {
        let t = &self.template;
        self.names_bound_operand(false)
            || sp_tokens(t).any(|(start, _)| !directive_keeps_token(t, start))
    }

    /// True when the template names an x86-64 frame-pointer register (`rbp`,
    /// `ebp`, `bp`, `bpl`), including inside directives such as `.cfi_*`.
    pub fn references_bp(&self) -> bool {
        self.references_any(&[b"rbp", b"ebp", b"bp", b"bpl"])
    }

    /// True when the template names an AArch64 frame-pointer register (`x29`,
    /// `w29`, `fp`), including inside directives such as `.cfi_*`.
    pub fn references_x29(&self) -> bool {
        self.references_any(&[b"x29", b"w29", b"fp"])
    }

    fn references_any(&self, names: &[&[u8]]) -> bool {
        let t = &self.template;
        let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let mut i = 0;
        while i < t.len() {
            if !is_word(t[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < t.len() && is_word(t[i]) {
                i += 1;
            }
            if names.iter().any(|n| t[start..i].eq_ignore_ascii_case(n)) {
                return true;
            }
        }
        false
    }

    /// True when the template may leave the stack pointer moved, as a stack
    /// switch does: it lists sp as clobbered, names a bound output operand,
    /// or, with `target`'s assembler comments stripped, names sp other than
    /// as a read ([`reads_sp_token`]) or a kept base ([`keeps_sp_base`]).
    pub fn may_move_sp(&self, target: crate::badc_codegen::target::Target) -> bool {
        use crate::badc_codegen::asm::AsmComments;
        let syntax = if target.is_aarch64() {
            AsmComments::A64
        } else {
            AsmComments::X86
        };
        let raw = alloc::string::String::from_utf8_lossy(&self.template);
        let stripped = crate::badc_codegen::asm::strip_asm_comments(&raw, syntax);
        let t = stripped.as_deref().unwrap_or(&raw).as_bytes();
        self.clobbers_sp(target)
            || self.names_bound_operand(true)
            || sp_tokens(t).any(|(start, end)| {
                !keeps_sp_base(t, start, end, syntax) && !reads_sp_token(t, start, end, syntax)
            })
    }

    /// True when the clobber list names `target`'s stack pointer.
    pub fn clobbers_sp(&self, target: crate::badc_codegen::target::Target) -> bool {
        self.clobber_regs & (1 << if target.is_aarch64() { 31 } else { 4 }) != 0
    }

    /// An operand binding a storage-less register variable, an output one
    /// when `output`: the parser admits only the stack- and frame-pointer
    /// ones. A `%N` naming it reads or writes the register itself. One the
    /// template never names (a `"+r"` stack-pointer operand that only orders
    /// a call inside the body) gives the template no way to reach it.
    fn names_bound_operand(&self, output: bool) -> bool {
        self.operands.iter().enumerate().any(|(i, o)| {
            matches!(o.constraint, AsmConstraint::Bound(_))
                && (o.is_output || !output)
                && self.names_operand(i)
        })
    }

    /// True when the template carries a `%N` / `%<modifier>N` reference to
    /// operand `idx`. Names are already rewritten to indices; `%lN` names
    /// an `asm goto` label, `%%` and `%=` name no operand.
    pub fn names_operand(&self, idx: usize) -> bool {
        let t = &self.template;
        let mut i = 0;
        while i + 1 < t.len() {
            if t[i] != b'%' {
                i += 1;
                continue;
            }
            i += 1;
            if t[i] == b'%' {
                i += 1;
                continue;
            }
            let mut j = i;
            if t[j].is_ascii_alphabetic() {
                j += 1;
            }
            let digits = j;
            while j < t.len() && t[j].is_ascii_digit() {
                j += 1;
            }
            if j == digits {
                continue;
            }
            let label = t[i] == b'l' && digits == i + 1;
            let n = core::str::from_utf8(&t[digits..j])
                .ok()
                .and_then(|s| s.parse::<usize>().ok());
            if !label && n == Some(idx) {
                return true;
            }
            i = j;
        }
        false
    }
}

/// Byte ranges of the stack-pointer register names in `t`, matched without
/// regard to case as the assemblers match them: `rsp`, `esp`, `sp` and `spl`
/// on x86-64, `sp` and `wsp` on AArch64.
fn sp_tokens(t: &[u8]) -> impl Iterator<Item = (usize, usize)> + '_ {
    const NAMES: [&[u8]; 5] = [b"sp", b"wsp", b"rsp", b"esp", b"spl"];
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    core::iter::from_fn(move || {
        while i < t.len() {
            if !is_word(t[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < t.len() && is_word(t[i]) {
                i += 1;
            }
            if NAMES.iter().any(|n| t[start..i].eq_ignore_ascii_case(n)) {
                return Some((start, i));
            }
        }
        None
    })
}

/// Whether the sp token at `t[start..end]`, in text without comments, only reads
/// sp: an operand other than the destination (AT&T's last, Intel's and AArch64's
/// first) or of a compare, test or push, or a mention in a directive. An exchange
/// and BMI2 `mulx`, which writes two, count every operand as written. Labels ahead
/// of the mnemonic, glued to it or not, are skipped; mnemonics match in any case.
/// The statement holding `t[pos]`, split at newlines and `;`: its end, and
/// the span of its first word past any labels -- the mnemonic or directive.
fn statement_head(t: &[u8], pos: usize) -> (usize, usize, usize) {
    let line_start = t[..pos]
        .iter()
        .rposition(|&b| b == b'\n' || b == b';')
        .map_or(0, |p| p + 1);
    let line_end = t[pos..]
        .iter()
        .position(|&b| b == b'\n' || b == b';')
        .map_or(t.len(), |p| pos + p);
    let skip_blank = |at: usize| {
        (at..line_end)
            .find(|&k| !t[k].is_ascii_whitespace())
            .unwrap_or(line_end)
    };
    let word_end = |at: usize| {
        (at..line_end)
            .find(|&k| t[k].is_ascii_whitespace())
            .unwrap_or(line_end)
    };
    let label_byte =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'$' | b'%' | b'=');
    let mut at = skip_blank(line_start);
    while let Some(colon) = (at..line_end)
        .find(|&k| !label_byte(t[k]))
        .filter(|&k| k > at && t[k] == b':')
    {
        at = skip_blank(colon + 1);
    }
    (line_end, at, word_end(at))
}

/// Whether the token at `t[start]` is text a directive keeps from every
/// instruction: an argument of any directive but a repetition (`.irp`,
/// `.irpc`) whose body, to its `.endr`, holds an instruction the token may
/// be substituted into.
fn directive_keeps_token(t: &[u8], start: usize) -> bool {
    let (line_end, at, ops_at) = statement_head(t, start);
    let word = &t[at..ops_at];
    if !word.starts_with(b".") || ops_at > start {
        return false;
    }
    let repeats = |w: &[u8]| {
        [&b".irp"[..], b".irpc", b".rept"]
            .iter()
            .any(|d| w.eq_ignore_ascii_case(d))
    };
    if !repeats(word) {
        return true;
    }
    let (mut depth, mut pos) = (1, line_end + 1);
    while pos < t.len() {
        let (end, at, ops_at) = statement_head(t, pos);
        let w = &t[at..ops_at];
        if repeats(w) {
            depth += 1;
        } else if w.eq_ignore_ascii_case(b".endr") {
            depth -= 1;
            if depth == 0 {
                return true;
            }
        } else if !w.is_empty() && !w.starts_with(b".") {
            return false;
        }
        pos = end + 1;
    }
    true
}

fn reads_sp_token(
    t: &[u8],
    start: usize,
    end: usize,
    syntax: crate::badc_codegen::asm::AsmComments,
) -> bool {
    let x86 = syntax == crate::badc_codegen::asm::AsmComments::X86;
    let att = start > 0 && t[start - 1] == b'%';
    let (_, mut at, mut ops_at) = statement_head(t, start);
    let line_end = t[end..]
        .iter()
        .position(|&b| b == b'\n' || b == b';')
        .map_or(t.len(), |p| end + p);
    let skip_blank = |at: usize| {
        (at..start)
            .find(|&k| !t[k].is_ascii_whitespace())
            .unwrap_or(start)
    };
    let word_end = |at: usize| {
        (at..line_end)
            .find(|&k| t[k].is_ascii_whitespace())
            .unwrap_or(line_end)
    };
    let prefixes: [&[u8]; 6] = [b"lock", b"rep", b"repe", b"repne", b"repz", b"repnz"];
    if x86
        && prefixes
            .iter()
            .any(|p| t[at..ops_at].eq_ignore_ascii_case(p))
    {
        at = skip_blank(ops_at);
        ops_at = word_end(at);
    }
    let mnemonic = &t[at..ops_at];
    if mnemonic.starts_with(b".") {
        return true;
    }
    if mnemonic.is_empty() || ops_at > start {
        return false;
    }
    let (mut depth, mut index, mut count, mut inside) = (0i32, 0usize, 1usize, false);
    for (k, &b) in t[ops_at..line_end].iter().enumerate() {
        if ops_at + k == start {
            inside = depth > 0;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                count += 1;
                if ops_at + k < start {
                    index += 1;
                }
            }
            _ => {}
        }
    }
    // A memory operand's base is a read only where `keeps_sp_base` says so.
    if inside {
        return false;
    }
    let starts = |p: &[u8]| {
        mnemonic
            .get(..p.len())
            .is_some_and(|m| m.eq_ignore_ascii_case(p))
    };
    if starts(b"xchg") || starts(b"xadd") || starts(b"cmpxchg") || starts(b"mulx") {
        return false;
    }
    let compare = if x86 {
        starts(b"cmp") || starts(b"test") || starts(b"push")
    } else {
        [&b"cmp"[..], b"cmn", b"tst"]
            .iter()
            .any(|p| mnemonic.eq_ignore_ascii_case(p))
    };
    let destination = if att { count - 1 } else { 0 };
    compare || index != destination
}

/// Whether the stack-pointer token at `t[start..end]` is the base of a
/// memory operand that leaves sp unchanged: `disp(%rsp)` or `[rsp ...]` on
/// x86-64, which writes no base back, and on AArch64 `[sp ...]` with
/// neither `!` nor a post-index after the bracket.
fn keeps_sp_base(
    t: &[u8],
    start: usize,
    end: usize,
    syntax: crate::badc_codegen::asm::AsmComments,
) -> bool {
    let blank = |b: &u8| matches!(*b, b' ' | b'\t');
    match t[..start].iter().rev().find(|&b| !blank(b) && *b != b'%') {
        Some(b'(') => true,
        Some(b'[') if syntax == crate::badc_codegen::asm::AsmComments::X86 => true,
        Some(b'[') => match t[end..].iter().position(|&b| b == b']' || b == b'\n') {
            Some(c) if t[end + c] == b']' => !matches!(
                t[end + c + 1..].iter().find(|&b| !blank(b)),
                Some(b'!' | b',')
            ),
            _ => false,
        },
        _ => false,
    }
}
