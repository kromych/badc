//! Call-frame information from assembler `.cfi_*` directives, built into
//! CIE/FDE records that reach the object writer as ordinary [`AsmSection`]s.
//!
//! `.eh_frame` is the runtime table: `SHF_ALLOC`, `zR` augmentation with a
//! PC-relative FDE pointer, read through `PT_GNU_EH_FRAME`. `.debug_frame`
//! is the offline one: not allocated, absolute FDE addresses, `cie_id`
//! all-ones. `.cfi_sections` selects; the default is `.eh_frame`.

use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::asm::{AsmRelocKind, AsmSection, AsmSectionReloc, AsmSectionTarget};
use crate::badc_codegen::map_syms::{MapClass, MapMarks};

// Call-frame instruction opcodes. The low-opcode forms pack an operand into
// the top two bits; `DW_CFA_ADVANCE_LOC_HI`, `DW_CFA_OFFSET_HI` and
// `DW_CFA_RESTORE_HI` are those prefixes.
pub(crate) const DW_CFA_NOP: u8 = 0x00;
pub(crate) const DW_CFA_ADVANCE_LOC_HI: u8 = 0x40;
pub(crate) const DW_CFA_OFFSET_HI: u8 = 0x80;
pub(crate) const DW_CFA_RESTORE_HI: u8 = 0xc0;
pub(crate) const DW_CFA_ADVANCE_LOC1: u8 = 0x02;
pub(crate) const DW_CFA_ADVANCE_LOC2: u8 = 0x03;
pub(crate) const DW_CFA_ADVANCE_LOC4: u8 = 0x04;
pub(crate) const DW_CFA_OFFSET_EXTENDED: u8 = 0x05;
pub(crate) const DW_CFA_RESTORE_EXTENDED: u8 = 0x06;
pub(crate) const DW_CFA_UNDEFINED: u8 = 0x07;
pub(crate) const DW_CFA_SAME_VALUE: u8 = 0x08;
pub(crate) const DW_CFA_REGISTER: u8 = 0x09;
pub(crate) const DW_CFA_REMEMBER_STATE: u8 = 0x0a;
pub(crate) const DW_CFA_RESTORE_STATE: u8 = 0x0b;
pub(crate) const DW_CFA_DEF_CFA: u8 = 0x0c;
pub(crate) const DW_CFA_DEF_CFA_REGISTER: u8 = 0x0d;
pub(crate) const DW_CFA_DEF_CFA_OFFSET: u8 = 0x0e;
pub(crate) const DW_CFA_OFFSET_EXTENDED_SF: u8 = 0x11;
pub(crate) const DW_CFA_DEF_CFA_OFFSET_SF: u8 = 0x13;
pub(crate) const DW_CFA_VAL_OFFSET: u8 = 0x14;
pub(crate) const DW_CFA_VAL_OFFSET_SF: u8 = 0x15;
/// `DW_CFA_GNU_window_save`, and on AArch64 `DW_CFA_AARCH64_negate_ra_state`.
pub(crate) const DW_CFA_NEGATE_RA_STATE: u8 = 0x2d;

/// `DW_EH_PE_pcrel | DW_EH_PE_sdata4`: the FDE pointer encoding the `zR`
/// augmentation advertises. A 4-byte PC-relative displacement keeps the
/// section free of load-time relocations in a shared object.
const DW_EH_PE_PCREL_SDATA4: u8 = 0x1b;

/// Which of the two tables a unit's CFI lands in. `.cfi_sections` sets it;
/// with no directive the unit emits `.eh_frame` alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CfiSections {
    pub eh_frame: bool,
    pub debug_frame: bool,
}

impl Default for CfiSections {
    fn default() -> Self {
        CfiSections {
            eh_frame: true,
            debug_frame: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CfiArch {
    X86,
    X86_64,
    Aarch64,
}

/// Address width and architecture of the unit the frames describe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CfiTarget {
    pub arch: CfiArch,
    pub addr_bytes: u8,
}

impl CfiTarget {
    /// Factor every code offset by this before encoding an advance.
    fn code_align(self) -> u64 {
        match self.arch {
            CfiArch::Aarch64 => 4,
            _ => 1,
        }
    }

    /// Factor every saved-register offset by this. Negative, so a register
    /// stored below the CFA takes a positive factored operand.
    fn data_align(self) -> i64 {
        match self.arch {
            CfiArch::X86 => -4,
            _ => -8,
        }
    }

    fn return_column(self) -> u64 {
        match self.arch {
            CfiArch::X86 => 8,
            CfiArch::X86_64 => 16,
            CfiArch::Aarch64 => 30,
        }
    }

    /// Initial rules `.cfi_startproc` installs without `simple`: the ABI's
    /// state at a function's entry instruction.
    fn default_rules(self) -> Vec<CfiOp> {
        match self.arch {
            CfiArch::X86 => alloc::vec![
                CfiOp::DefCfa {
                    reg: CfiReg::Num(4),
                    off: 4,
                },
                CfiOp::Offset {
                    reg: CfiReg::Num(8),
                    off: -4,
                },
            ],
            CfiArch::X86_64 => alloc::vec![
                CfiOp::DefCfa {
                    reg: CfiReg::Num(7),
                    off: 8,
                },
                CfiOp::Offset {
                    reg: CfiReg::Num(16),
                    off: -8,
                },
            ],
            // The AArch64 PCS puts the incoming CFA at `sp`, with the return
            // address live in x30 rather than memory.
            CfiArch::Aarch64 => alloc::vec![CfiOp::DefCfa {
                reg: CfiReg::Num(31),
                off: 0,
            }],
        }
    }
}

/// A register operand. Names resolve against the arch's table at encode
/// time, where the address width that picks between the 32- and 64-bit x86
/// numbering is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CfiReg {
    Num(u64),
    Name(String),
}

impl CfiReg {
    fn resolve(&self, t: CfiTarget) -> Result<u64, String> {
        match self {
            CfiReg::Num(n) => Ok(*n),
            CfiReg::Name(n) => reg_number(n, t).ok_or_else(|| {
                alloc::format!("`.cfi_*` names register `{n}`, unknown to the target")
            }),
        }
    }
}

/// x86-64 psABI DWARF register numbers, in numbering order.
const X86_64_REGS: &[&str] = &[
    "rax", "rdx", "rcx", "rbx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15", "rip",
];

const X86_REGS: &[&str] = &[
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "eip", "eflags",
];

/// i386 segment registers, numbered from 40.
const X86_SEG_REGS: &[&str] = &["es", "cs", "ss", "ds", "fs", "gs"];

fn reg_number(name: &str, t: CfiTarget) -> Option<u64> {
    let n = name.strip_prefix('%').unwrap_or(name);
    if let Some(rest) = n.strip_prefix('r').filter(|_| t.arch == CfiArch::Aarch64) {
        return rest.parse::<u64>().ok().filter(|&v| v < 32);
    }
    // Each view of a register names its column.
    let numbered = |prefix: char, below: u64| {
        let digits = n.strip_prefix(prefix)?;
        digits.parse::<u64>().ok().filter(|&v| v < below)
    };
    match t.arch {
        CfiArch::Aarch64 => match n {
            "sp" | "wsp" => Some(31),
            "lr" => Some(30),
            _ => numbered('x', 31).or_else(|| numbered('w', 31)).or_else(|| {
                let vector = ['v', 'b', 'h', 's', 'd', 'q'].into_iter();
                vector.flat_map(|p| numbered(p, 32)).next().map(|v| v + 64)
            }),
        },
        CfiArch::X86_64 => X86_64_REGS.iter().position(|r| *r == n).map(|i| i as u64),
        CfiArch::X86 => X86_REGS
            .iter()
            .position(|r| *r == n)
            .map(|i| i as u64)
            .or_else(|| {
                X86_SEG_REGS
                    .iter()
                    .position(|r| *r == n)
                    .map(|i| i as u64 + 40)
            }),
    }
}

/// One `.cfi_*` directive, with operands parsed but registers unresolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CfiOp {
    StartProc {
        simple: bool,
    },
    EndProc,
    Sections(CfiSections),
    SignalFrame,
    ReturnColumn(CfiReg),
    DefCfa {
        reg: CfiReg,
        off: i64,
    },
    DefCfaRegister(CfiReg),
    DefCfaOffset(i64),
    AdjustCfaOffset(i64),
    Offset {
        reg: CfiReg,
        off: i64,
    },
    RelOffset {
        reg: CfiReg,
        off: i64,
    },
    ValOffset {
        reg: CfiReg,
        off: i64,
    },
    NegateRaState,
    Register {
        reg: CfiReg,
        from: CfiReg,
    },
    Restore(CfiReg),
    Undefined(CfiReg),
    SameValue(CfiReg),
    RememberState,
    RestoreState,
    Escape(Vec<u8>),
    /// A Windows x64 `.seh_*` directive, which the PE unwind table takes
    /// and the DWARF tables skip.
    Seh(SehOp),
}

/// The `.seh_*` directives: a function's start (`.seh_proc`) and end,
/// its prologue steps as the PE unwind codes describe them, and on arm64
/// each epilogue's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SehOp {
    Proc(String),
    Step(crate::badc_codegen::PrologueStep),
    /// One arm64 instruction's step, in a prologue or an epilogue.
    A64(crate::badc_codegen::A64Step),
    EndPrologue,
    StartEpilogue,
    EndEpilogue,
    EndProc,
}

/// Parse a `.seh_*` directive of x64 or `arm64`; `eval` folds a numeric
/// operand.
pub(crate) fn parse_seh_directive(
    tok: &str,
    rest: &str,
    arm64: bool,
    eval: &dyn Fn(&str) -> Option<i64>,
) -> Result<SehOp, String> {
    match tok {
        ".seh_proc" if !rest.is_empty() => return Ok(SehOp::Proc(String::from(rest))),
        ".seh_endprologue" => return Ok(SehOp::EndPrologue),
        ".seh_endproc" => return Ok(SehOp::EndProc),
        _ if arm64 => return parse_a64_seh(tok, rest, eval),
        _ => {}
    }
    use crate::badc_codegen::PrologueStep as S;
    const REGS: [&str; 16] = [
        "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12",
        "r13", "r14", "r15",
    ];
    let ops: Vec<&str> = rest.split(',').map(str::trim).collect();
    let reg = |s: &str, prefix: &str| -> Option<u8> {
        let name = s.strip_prefix('%').unwrap_or(s);
        match prefix {
            "xmm" => name
                .strip_prefix("xmm")?
                .parse()
                .ok()
                .filter(|&n: &u8| n < 16),
            _ => REGS.iter().position(|r| *r == name).map(|n| n as u8),
        }
    };
    let num = |s: &str| eval(s).and_then(|v| u32::try_from(v).ok());
    let bad = || alloc::format!("bad `{tok} {rest}`");
    Ok(match tok {
        ".seh_pushreg" => SehOp::Step(S::Push(reg(ops[0], "").ok_or_else(bad)?)),
        ".seh_stackalloc" => SehOp::Step(S::Alloc(num(ops[0]).ok_or_else(bad)?)),
        // The PE unwind codes name the frame register; badc's frames use rbp.
        ".seh_setframe" if ops.len() == 2 && reg(ops[0], "") == Some(5) => {
            let off = num(ops[1])
                .filter(|o| o % 16 == 0 && *o <= 240)
                .ok_or_else(bad)?;
            SehOp::Step(S::SetFrame(off))
        }
        ".seh_savexmm" if ops.len() == 2 => {
            let xmm = reg(ops[0], "xmm").ok_or_else(bad)?;
            let off = num(ops[1]).filter(|o| o % 16 == 0).ok_or_else(bad)?;
            SehOp::Step(S::SaveXmm { xmm, off })
        }
        _ => return Err(alloc::format!("`{tok}` is not supported")),
    })
}

/// An arm64 `.seh_*` directive: the step of the instruction it follows, or
/// an epilogue's bounds.
fn parse_a64_seh(
    tok: &str,
    rest: &str,
    eval: &dyn Fn(&str) -> Option<i64>,
) -> Result<SehOp, String> {
    use crate::badc_codegen::A64Step as S;
    let ops: Vec<&str> = rest.split(',').map(str::trim).collect();
    let bad = || alloc::format!("bad `{tok} {rest}`");
    let num = |s: &str| eval(s).and_then(|v| u32::try_from(v).ok()).ok_or_else(bad);
    // `x19`..`x30` (`fp`, `lr`) or `d8`..`d15`, and the offset after it.
    let reg = |fp: bool| -> Result<(u8, u32), String> {
        let r = match (fp, ops[0]) {
            (false, "fp") => 29,
            (false, "lr") => 30,
            (false, r) => r
                .strip_prefix('x')
                .and_then(|n| n.parse().ok())
                .ok_or_else(bad)?,
            (true, r) => r
                .strip_prefix('d')
                .and_then(|n| n.parse().ok())
                .ok_or_else(bad)?,
        };
        Ok((r, num(ops.get(1).ok_or_else(bad)?)?))
    };
    let save = |fp: bool, pair: bool, pre: bool| -> Result<SehOp, String> {
        let (reg, bytes) = reg(fp)?;
        let reg2 = pair.then_some(reg + 1);
        Ok(SehOp::A64(S::SaveReg {
            fp,
            reg,
            reg2,
            pre,
            bytes,
        }))
    };
    Ok(match tok {
        ".seh_startepilogue" => SehOp::StartEpilogue,
        ".seh_endepilogue" => SehOp::EndEpilogue,
        ".seh_nop" => SehOp::A64(S::Nop),
        ".seh_pac_sign_lr" => SehOp::A64(S::PacSignLr),
        ".seh_set_fp" => SehOp::A64(S::SetFp),
        ".seh_add_fp" => SehOp::A64(S::AddFp(num(ops[0])?)),
        ".seh_stackalloc" => SehOp::A64(S::Alloc(num(ops[0])?)),
        ".seh_save_fplr" => SehOp::A64(S::SaveFpLr(num(ops[0])?)),
        ".seh_save_fplr_x" => SehOp::A64(S::SaveFpLrX(num(ops[0])?)),
        ".seh_save_reg" => save(false, false, false)?,
        ".seh_save_reg_x" => save(false, false, true)?,
        ".seh_save_regp" => save(false, true, false)?,
        ".seh_save_regp_x" => save(false, true, true)?,
        ".seh_save_freg" => save(true, false, false)?,
        ".seh_save_freg_x" => save(true, false, true)?,
        ".seh_save_fregp" => save(true, true, false)?,
        ".seh_save_fregp_x" => save(true, true, true)?,
        _ => return Err(alloc::format!("`{tok}` is not supported")),
    })
}

/// Each `.seh_proc` function's prologue steps, keyed by its name, with
/// each step's offset counted from the function's start.
pub(crate) fn seh_unwind(
    records: &[CfiRecord],
) -> Result<Vec<(String, crate::badc_codegen::UnwindSteps)>, String> {
    use crate::badc_codegen::{A64Exit, A64Step, PrologueStep, UnwindSteps};
    /// The function open: its name and opening record, its x64 steps, its
    /// arm64 prologue steps and exits, and the epilogue open.
    struct Open<'r> {
        name: &'r String,
        start: &'r CfiRecord,
        x64: Vec<(u32, PrologueStep)>,
        a64: Vec<A64Step>,
        exits: Vec<A64Exit>,
        epilogue: Option<A64Exit>,
        arm64: bool,
    }
    // An arm64 step follows its instruction, the one 4 bytes past the last.
    let gap = |name: &String| {
        alloc::format!(
            "`.seh_proc {name}`: an instruction of its prologue or epilogue has no `.seh_*` directive (`.seh_nop` stands for one)"
        )
    };
    let mut out = Vec::new();
    let mut open: Option<Open<'_>> = None;
    for r in records {
        let CfiOp::Seh(op) = &r.op else { continue };
        let at = |o: &Open<'_>| r.offset - o.start.offset;
        match (op, open.as_mut()) {
            (SehOp::Proc(name), None) => {
                open = Some(Open {
                    name,
                    start: r,
                    x64: Vec::new(),
                    a64: Vec::new(),
                    exits: Vec::new(),
                    epilogue: None,
                    arm64: false,
                });
            }
            (_, Some(o)) if o.start.key != r.key => {
                return Err(alloc::format!(
                    "`.seh_proc {}` must end in its section",
                    o.name
                ));
            }
            (SehOp::Step(step), Some(o)) => o.x64.push((at(o), *step)),
            (SehOp::A64(step), Some(o)) => {
                let off = at(o);
                o.arm64 = true;
                match &mut o.epilogue {
                    Some(e) if off == e.at + 4 * (e.steps.len() as u32 + 1) => e.steps.push(*step),
                    None if off == 4 * (o.a64.len() as u32 + 1) => o.a64.push(*step),
                    _ => return Err(gap(o.name)),
                }
            }
            (SehOp::EndPrologue, Some(_)) => {}
            (SehOp::StartEpilogue, Some(o)) if o.epilogue.is_none() => {
                o.arm64 = true;
                o.epilogue = Some(A64Exit {
                    at: at(o),
                    steps: Vec::new(),
                });
            }
            (SehOp::EndEpilogue, Some(o)) if o.epilogue.is_some() => {
                let e = o.epilogue.take().unwrap();
                o.exits.push(e);
            }
            (SehOp::EndProc, Some(o)) if o.epilogue.is_none() => {
                let o = open.take().unwrap();
                let steps = match o.arm64 {
                    true => UnwindSteps::A64 {
                        steps: o.a64,
                        exits: o.exits,
                        saves: Vec::new(),
                    },
                    false => UnwindSteps::X64 {
                        leaf: o.x64.is_empty(),
                        steps: o.x64,
                        saves: Vec::new(),
                        exits: Vec::new(),
                    },
                };
                out.push((o.name.clone(), steps));
            }
            _ => {
                return Err(String::from(
                    "a `.seh_*` directive out of `.seh_proc` order",
                ));
            }
        }
    }
    match open {
        Some(o) => Err(alloc::format!(
            "`.seh_proc {}` has no `.seh_endproc`",
            o.name
        )),
        None => Ok(out),
    }
}

/// A directive at the point the assembler reached it: the section it was
/// written in and the byte offset the location counter held there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CfiRecord {
    /// Section identity key, as [`crate::badc_codegen::asm::section_key_of`] spells it.
    pub key: String,
    pub offset: u32,
    pub op: CfiOp,
}

/// Parse a `.cfi_*` directive's operands. Numeric operands are absolute
/// expressions (`\sc - 4` after macro expansion), so `eval` supplies the
/// assembler's own constant folding. Returns `None` for a directive that
/// carries no frame state, which deposits nothing.
pub(crate) fn parse_cfi_directive(
    tok: &str,
    rest: &str,
    eval: &dyn Fn(&str) -> Option<i64>,
) -> Result<Option<CfiOp>, String> {
    let rest = rest.trim();
    let args: Vec<&str> = if rest.is_empty() {
        Vec::new()
    } else {
        rest.split(',').map(|a| a.trim()).collect()
    };
    let reg = |i: usize| -> Result<CfiReg, String> {
        let a = args
            .get(i)
            .ok_or_else(|| alloc::format!("`{tok}` needs a register operand"))?;
        Ok(parse_reg(a))
    };
    let num = |i: usize| -> Result<i64, String> {
        let a = args
            .get(i)
            .ok_or_else(|| alloc::format!("`{tok}` needs a numeric operand"))?;
        eval(a).ok_or_else(|| alloc::format!("`{tok}` operand `{a}` is not a constant"))
    };
    let op = match tok {
        ".cfi_startproc" => CfiOp::StartProc {
            simple: rest == "simple",
        },
        ".cfi_endproc" => CfiOp::EndProc,
        ".cfi_sections" => {
            let mut s = CfiSections {
                eh_frame: false,
                debug_frame: false,
            };
            for a in &args {
                match *a {
                    ".eh_frame" => s.eh_frame = true,
                    ".debug_frame" => s.debug_frame = true,
                    other => {
                        return Err(alloc::format!(
                            "`.cfi_sections` names `{other}`, which is no frame section"
                        ));
                    }
                }
            }
            CfiOp::Sections(s)
        }
        ".cfi_signal_frame" => CfiOp::SignalFrame,
        ".cfi_return_column" => CfiOp::ReturnColumn(reg(0)?),
        ".cfi_def_cfa" => CfiOp::DefCfa {
            reg: reg(0)?,
            off: num(1)?,
        },
        ".cfi_def_cfa_register" => CfiOp::DefCfaRegister(reg(0)?),
        ".cfi_def_cfa_offset" => CfiOp::DefCfaOffset(num(0)?),
        ".cfi_adjust_cfa_offset" => CfiOp::AdjustCfaOffset(num(0)?),
        ".cfi_offset" => CfiOp::Offset {
            reg: reg(0)?,
            off: num(1)?,
        },
        ".cfi_rel_offset" => CfiOp::RelOffset {
            reg: reg(0)?,
            off: num(1)?,
        },
        ".cfi_val_offset" => CfiOp::ValOffset {
            reg: reg(0)?,
            off: num(1)?,
        },
        ".cfi_negate_ra_state" | ".cfi_window_save" => CfiOp::NegateRaState,
        ".cfi_register" => CfiOp::Register {
            reg: reg(0)?,
            from: reg(1)?,
        },
        ".cfi_restore" => CfiOp::Restore(reg(0)?),
        ".cfi_undefined" => CfiOp::Undefined(reg(0)?),
        ".cfi_same_value" => CfiOp::SameValue(reg(0)?),
        ".cfi_remember_state" => CfiOp::RememberState,
        ".cfi_restore_state" => CfiOp::RestoreState,
        ".cfi_escape" => {
            let mut bytes = Vec::with_capacity(args.len());
            for a in &args {
                let v = eval(a).ok_or_else(|| {
                    alloc::format!("`.cfi_escape` operand `{a}` is not a constant")
                })?;
                bytes.push(v as u8);
            }
            CfiOp::Escape(bytes)
        }
        // A directive with no bearing on the tables' contents.
        ".cfi_label" | ".cfi_personality" | ".cfi_lsda" => return Ok(None),
        _ => return Err(alloc::format!("unsupported directive `{tok}`")),
    };
    Ok(Some(op))
}

fn parse_reg(a: &str) -> CfiReg {
    match parse_int(a) {
        Some(n) if n >= 0 && !a.starts_with('%') => CfiReg::Num(n as u64),
        _ => CfiReg::Name(String::from(a)),
    }
}

fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r.trim()),
        None => (false, s.strip_prefix('+').map(str::trim).unwrap_or(s)),
    };
    let v = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else {
        s.parse::<i64>().ok()?
    };
    Some(if neg { -v } else { v })
}

/// A frame description under construction: the code range it covers and the
/// call-frame instructions describing it.
struct Fde {
    key: String,
    start: u32,
    end: u32,
    signal: bool,
    /// `.cfi_return_column`'s override; the target's own column otherwise.
    return_column: Option<CfiReg>,
    /// Instructions and the section offset each applies from.
    ops: Vec<(u32, CfiOp)>,
}

/// Running CFA state, which lowers the offset-relative directives.
#[derive(Default, Clone, Copy)]
struct CfaState {
    offset: i64,
}

pub(crate) fn build_cfi_sections(
    records: &[CfiRecord],
    t: CfiTarget,
) -> Result<Vec<AsmSection>, String> {
    let (fdes, sections) = collect_fdes(records)?;
    if fdes.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    if sections.eh_frame {
        out.push(encode_table(&fdes, t, true)?);
    }
    if sections.debug_frame {
        out.push(encode_table(&fdes, t, false)?);
    }
    Ok(out)
}

/// Group the stream into frame descriptions and settle the tables asked for.
fn collect_fdes(records: &[CfiRecord]) -> Result<(Vec<Fde>, CfiSections), String> {
    let mut fdes: Vec<Fde> = Vec::new();
    let mut open: Option<Fde> = None;
    let mut sections = CfiSections::default();
    let mut saw_proc = false;
    for r in records {
        match &r.op {
            CfiOp::Sections(s) => {
                // The directive takes effect only before the first frame
                // opens; one inside a description leaves the choice alone.
                if !saw_proc {
                    sections = *s;
                }
            }
            CfiOp::StartProc { simple } => {
                if open.is_some() {
                    return Err(String::from(
                        "`.cfi_startproc` inside a frame description already open",
                    ));
                }
                saw_proc = true;
                let mut fde = Fde {
                    key: r.key.clone(),
                    start: r.offset,
                    end: r.offset,
                    signal: false,
                    return_column: None,
                    ops: Vec::new(),
                };
                if !simple {
                    fde.ops.push((r.offset, CfiOp::StartProc { simple: false }));
                }
                open = Some(fde);
            }
            CfiOp::EndProc => {
                let mut fde = open
                    .take()
                    .ok_or_else(|| String::from("`.cfi_endproc` with no `.cfi_startproc` open"))?;
                if fde.key != r.key {
                    return Err(String::from(
                        "a frame description must open and close in one section",
                    ));
                }
                fde.end = r.offset;
                fdes.push(fde);
            }
            CfiOp::SignalFrame => match open.as_mut() {
                Some(f) => f.signal = true,
                None => {
                    return Err(String::from(
                        "`.cfi_signal_frame` outside a frame description",
                    ));
                }
            },
            CfiOp::Seh(_) => {}
            CfiOp::ReturnColumn(reg) => match open.as_mut() {
                Some(f) => f.return_column = Some(reg.clone()),
                None => {
                    return Err(String::from(
                        "`.cfi_return_column` outside a frame description",
                    ));
                }
            },
            op => {
                let f = open.as_mut().ok_or_else(|| {
                    String::from("a `.cfi_*` state directive outside a frame description")
                })?;
                if f.key != r.key {
                    return Err(String::from(
                        "a frame description must open and close in one section",
                    ));
                }
                f.ops.push((r.offset, op.clone()));
            }
        }
    }
    if open.is_some() {
        return Err(String::from("`.cfi_startproc` with no `.cfi_endproc`"));
    }
    Ok((fdes, sections))
}

/// A CIE's identity: two frames share one when every field matches.
#[derive(PartialEq, Eq)]
struct CieKey {
    signal: bool,
    return_column: u64,
    initial: Vec<u8>,
}

/// Lower one frame's directives, splitting off the leading run that applies
/// at the frame's first byte. That run is the frame's initial state and
/// belongs in the CIE, which is what `DW_CFA_restore` names.
fn lower_fde(fde: &Fde, t: CfiTarget) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut initial = Vec::new();
    let mut body = Vec::new();
    let mut cfa = CfaState::default();
    let mut at = fde.start;
    let mut hoisting = true;
    for (off, op) in &fde.ops {
        if let CfiOp::StartProc { .. } = op {
            for d in t.default_rules() {
                encode_op(&mut initial, &d, &mut cfa, t)?;
            }
            continue;
        }
        // The initial run ends at the first instruction that describes a
        // later point in the frame.
        if hoisting && *off == fde.start && hoistable(op) {
            encode_op(&mut initial, op, &mut cfa, t)?;
            continue;
        }
        hoisting = false;
        if *off > at {
            write_advance(&mut body, (*off - at) as u64, t)?;
            at = *off;
        }
        encode_op(&mut body, op, &mut cfa, t)?;
    }
    Ok((initial, body))
}

/// Whether an instruction may join a CIE's initial run. The state-stack and
/// escape forms are excluded: their meaning depends on stream position.
fn hoistable(op: &CfiOp) -> bool {
    matches!(
        op,
        CfiOp::DefCfa { .. }
            | CfiOp::DefCfaRegister(_)
            | CfiOp::DefCfaOffset(_)
            | CfiOp::AdjustCfaOffset(_)
            | CfiOp::Offset { .. }
            | CfiOp::RelOffset { .. }
            | CfiOp::ValOffset { .. }
            | CfiOp::Register { .. }
            | CfiOp::Undefined(_)
            | CfiOp::SameValue(_)
    )
}

fn encode_op(
    out: &mut Vec<u8>,
    op: &CfiOp,
    cfa: &mut CfaState,
    t: CfiTarget,
) -> Result<(), String> {
    let daf = t.data_align();
    match op {
        CfiOp::DefCfa { reg, off } => {
            cfa.offset = *off;
            out.push(DW_CFA_DEF_CFA);
            write_uleb128(out, reg.resolve(t)?);
            write_uleb128(out, *off as u64);
        }
        CfiOp::DefCfaRegister(reg) => {
            out.push(DW_CFA_DEF_CFA_REGISTER);
            write_uleb128(out, reg.resolve(t)?);
        }
        CfiOp::DefCfaOffset(off) => {
            cfa.offset = *off;
            write_def_cfa_offset(out, *off, daf);
        }
        CfiOp::AdjustCfaOffset(delta) => {
            cfa.offset += *delta;
            write_def_cfa_offset(out, cfa.offset, daf);
        }
        CfiOp::Offset { reg, off } => write_offset(out, reg.resolve(t)?, *off, daf)?,
        // The register sits at `cfa_reg + off`; the CFA is `cfa_reg +
        // cfa_offset`, so the CFA-relative distance is the difference.
        CfiOp::RelOffset { reg, off } => {
            write_offset(out, reg.resolve(t)?, *off - cfa.offset, daf)?
        }
        // The register's value, rather than the address it was saved at.
        CfiOp::ValOffset { reg, off } => {
            let r = reg.resolve(t)?;
            let factored = factor(*off, daf)?;
            if factored >= 0 {
                out.push(DW_CFA_VAL_OFFSET);
                write_uleb128(out, r);
                write_uleb128(out, factored as u64);
            } else {
                out.push(DW_CFA_VAL_OFFSET_SF);
                write_uleb128(out, r);
                write_sleb128(out, factored);
            }
        }
        CfiOp::NegateRaState => out.push(DW_CFA_NEGATE_RA_STATE),
        CfiOp::Register { reg, from } => {
            out.push(DW_CFA_REGISTER);
            write_uleb128(out, reg.resolve(t)?);
            write_uleb128(out, from.resolve(t)?);
        }
        CfiOp::Restore(reg) => {
            let r = reg.resolve(t)?;
            if r < 0x40 {
                out.push(DW_CFA_RESTORE_HI | r as u8);
            } else {
                out.push(DW_CFA_RESTORE_EXTENDED);
                write_uleb128(out, r);
            }
        }
        CfiOp::Undefined(reg) => {
            out.push(DW_CFA_UNDEFINED);
            write_uleb128(out, reg.resolve(t)?);
        }
        CfiOp::SameValue(reg) => {
            out.push(DW_CFA_SAME_VALUE);
            write_uleb128(out, reg.resolve(t)?);
        }
        CfiOp::RememberState => out.push(DW_CFA_REMEMBER_STATE),
        CfiOp::RestoreState => out.push(DW_CFA_RESTORE_STATE),
        CfiOp::Escape(b) => out.extend_from_slice(b),
        CfiOp::StartProc { .. }
        | CfiOp::EndProc
        | CfiOp::Seh(_)
        | CfiOp::Sections(_)
        | CfiOp::SignalFrame
        | CfiOp::ReturnColumn(_) => {}
    }
    Ok(())
}

fn write_def_cfa_offset(out: &mut Vec<u8>, off: i64, daf: i64) {
    if off >= 0 {
        out.push(DW_CFA_DEF_CFA_OFFSET);
        write_uleb128(out, off as u64);
    } else {
        out.push(DW_CFA_DEF_CFA_OFFSET_SF);
        write_sleb128(out, off / daf);
    }
}

/// Divide a CFA-relative byte offset by the data alignment factor.
fn factor(off: i64, daf: i64) -> Result<i64, String> {
    if off % daf != 0 {
        return Err(alloc::format!(
            "a saved-register offset of {off} is not a multiple of the data alignment factor {daf}"
        ));
    }
    Ok(off / daf)
}

fn write_offset(out: &mut Vec<u8>, reg: u64, off: i64, daf: i64) -> Result<(), String> {
    let factored = factor(off, daf)?;
    if factored >= 0 && reg < 0x40 {
        out.push(DW_CFA_OFFSET_HI | reg as u8);
        write_uleb128(out, factored as u64);
    } else if factored >= 0 {
        out.push(DW_CFA_OFFSET_EXTENDED);
        write_uleb128(out, reg);
        write_uleb128(out, factored as u64);
    } else {
        out.push(DW_CFA_OFFSET_EXTENDED_SF);
        write_uleb128(out, reg);
        write_sleb128(out, factored);
    }
    Ok(())
}

fn write_advance(out: &mut Vec<u8>, bytes: u64, t: CfiTarget) -> Result<(), String> {
    let caf = t.code_align();
    if !bytes.is_multiple_of(caf) {
        return Err(alloc::format!(
            "a frame advance of {bytes} bytes is not a multiple of the code alignment factor {caf}"
        ));
    }
    let n = bytes / caf;
    if n < 0x40 {
        out.push(DW_CFA_ADVANCE_LOC_HI | n as u8);
    } else if n <= 0xff {
        out.push(DW_CFA_ADVANCE_LOC1);
        out.push(n as u8);
    } else if n <= 0xffff {
        out.push(DW_CFA_ADVANCE_LOC2);
        out.extend_from_slice(&(n as u16).to_le_bytes());
    } else {
        out.push(DW_CFA_ADVANCE_LOC4);
        out.extend_from_slice(&(n as u32).to_le_bytes());
    }
    Ok(())
}

/// Build one frame table. `eh` picks the runtime form over the offline one.
fn encode_table(fdes: &[Fde], t: CfiTarget, eh: bool) -> Result<AsmSection, String> {
    let mut bytes: Vec<u8> = Vec::new();
    let mut relocs: Vec<AsmSectionReloc> = Vec::new();
    let mut cies: Vec<(CieKey, u32)> = Vec::new();
    for fde in fdes {
        let (initial, body) = lower_fde(fde, t)?;
        let column = match &fde.return_column {
            Some(r) => r.resolve(t)?,
            None => t.return_column(),
        };
        let key = CieKey {
            signal: fde.signal,
            return_column: column,
            initial,
        };
        let cie_off = match cies.iter().find(|(k, _)| *k == key) {
            Some((_, off)) => *off,
            None => {
                let off = bytes.len() as u32;
                write_cie(&mut bytes, &key, t, eh);
                cies.push((key, off));
                off
            }
        };
        write_fde(&mut bytes, &mut relocs, fde, cie_off, &body, t, eh);
    }
    // The last record absorbs the padding that keeps the section's length a
    // whole number of addresses, so concatenated unit tables stay aligned.
    let addr = t.addr_bytes as usize;
    if !bytes.len().is_multiple_of(addr) {
        let pad = addr - bytes.len() % addr;
        extend_last_record(&mut bytes, pad);
    }
    Ok(AsmSection {
        name: String::from(if eh { ".eh_frame" } else { ".debug_frame" }),
        flags: String::from(if eh { "a" } else { "" }),
        sh_type: None,
        entsize: 0,
        link: None,
        group: None,
        unique: None,
        bytes,
        relocs,
        labels: Vec::new(),
        align: t.addr_bytes as u32,
        after_insn: false,
        map_state: Some(MapClass::Data),
        map: MapMarks::default(),
    })
}

/// Offset of the final record's length field, found by walking the chain.
fn last_record_start(bytes: &[u8]) -> usize {
    let mut at = 0usize;
    let mut last = 0usize;
    while at + 4 <= bytes.len() {
        let len = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        last = at;
        at += 4 + len as usize;
    }
    last
}

/// Grow the table.s final record by `pad` `DW_CFA_nop`s.
fn extend_last_record(bytes: &mut Vec<u8>, pad: usize) {
    let at = last_record_start(bytes);
    let len = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    bytes[at..at + 4].copy_from_slice(&(len + pad as u32).to_le_bytes());
    bytes.extend(core::iter::repeat_n(DW_CFA_NOP, pad));
}

fn write_cie(out: &mut Vec<u8>, key: &CieKey, t: CfiTarget, eh: bool) {
    let start = out.len();
    out.extend_from_slice(&[0u8; 4]);
    if eh {
        out.extend_from_slice(&0u32.to_le_bytes());
    } else {
        out.extend_from_slice(&u32::MAX.to_le_bytes());
    }
    out.push(1);
    // `z` announces the augmentation-data block `R` fills with the FDE
    // pointer encoding; `.debug_frame` carries only the signal-frame mark.
    if eh {
        out.extend_from_slice(b"zR");
    }
    if key.signal {
        out.push(b'S');
    }
    out.push(0);
    write_uleb128(out, t.code_align());
    write_sleb128(out, t.data_align());
    // Version 1 carries the return column in a single byte.
    out.push(key.return_column as u8);
    if eh {
        write_uleb128(out, 1);
        out.push(DW_EH_PE_PCREL_SDATA4);
    }
    out.extend_from_slice(&key.initial);
    finish_record(out, start, record_align(t, eh));
}

#[allow(clippy::too_many_arguments)]
fn write_fde(
    out: &mut Vec<u8>,
    relocs: &mut Vec<AsmSectionReloc>,
    fde: &Fde,
    cie_off: u32,
    body: &[u8],
    t: CfiTarget,
    eh: bool,
) {
    let start = out.len();
    out.extend_from_slice(&[0u8; 4]);
    if eh {
        // Distance back to the CIE, which is how `.eh_frame` names it.
        out.extend_from_slice(&((out.len() as u32) - cie_off).to_le_bytes());
    } else {
        // An offset into this section, which the link must rebase.
        relocs.push(AsmSectionReloc {
            offset: out.len() as u32,
            width: 4,
            kind: AsmRelocKind::Data,
            pcrel: false,
            branch: false,
            signed: false,
            target: AsmSectionTarget::OwnSection(cie_off),
            addend: 0,
        });
        out.extend_from_slice(&[0u8; 4]);
    }
    // The frame's first byte. `.eh_frame` states it PC-relative, so a
    // shared object needs no load-time relocation to read the table.
    let width = if eh { 4 } else { t.addr_bytes };
    relocs.push(AsmSectionReloc {
        offset: out.len() as u32,
        width,
        kind: AsmRelocKind::Data,
        pcrel: eh,
        branch: false,
        signed: false,
        target: AsmSectionTarget::SectionStart(fde.key.clone()),
        addend: fde.start as i64,
    });
    out.extend_from_slice(&[0u8; 8][..width as usize]);
    let range = (fde.end - fde.start) as u64;
    out.extend_from_slice(&range.to_le_bytes()[..width as usize]);
    if eh {
        write_uleb128(out, 0);
    }
    out.extend_from_slice(body);
    finish_record(out, start, record_align(t, eh));
}

/// Pad a record to `align` and back-patch the length field, which counts
/// everything after itself.
fn finish_record(out: &mut Vec<u8>, start: usize, align: usize) {
    while !(out.len() - start).is_multiple_of(align) {
        out.push(DW_CFA_NOP);
    }
    let len = (out.len() - start - 4) as u32;
    out[start..start + 4].copy_from_slice(&len.to_le_bytes());
}

/// `.debug_frame` aligns a record to the address size, `.eh_frame` to the
/// 32-bit DWARF length unit.
fn record_align(t: CfiTarget, eh: bool) -> usize {
    if eh { 4 } else { t.addr_bytes as usize }
}

/// DWARF 4 7.6 unsigned LEB128. The single encoder for every consumer in
/// the tree: the CFI tables here and the `.debug_*` writers under
/// `object`, which depends on `codegen` rather than the reverse.
pub(crate) fn write_uleb128(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let mut b = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            b |= 0x80;
        }
        out.push(b);
        if value == 0 {
            break;
        }
    }
}

/// DWARF 4 7.6 signed LEB128. The continuation test reads the shifted
/// value against the sign bit of the group just emitted, so the result is
/// the canonical shortest encoding.
pub(crate) fn write_sleb128(out: &mut Vec<u8>, mut value: i64) {
    loop {
        let mut b = (value & 0x7f) as u8;
        value >>= 7;
        let done = (value == 0 && b & 0x40 == 0) || (value == -1 && b & 0x40 != 0);
        if !done {
            b |= 0x80;
        }
        out.push(b);
        if done {
            break;
        }
    }
}

/// The CFA and saved registers an arm64 function's recorded steps have set
/// up: the CFA's distance above `sp` and, once x29 is the frame, above x29,
/// and each saved register's slot offset from the CFA.
#[derive(Clone, Default)]
struct A64Frame {
    sp: i64,
    fp: Option<i64>,
    on_fp: bool,
    saved: Vec<(u64, i64)>,
    signed: bool,
}

impl A64Frame {
    fn cfa(&self) -> CfiOp {
        match (self.on_fp, self.fp) {
            (true, Some(off)) => CfiOp::DefCfa {
                reg: CfiReg::Num(29),
                off,
            },
            _ => CfiOp::DefCfa {
                reg: CfiReg::Num(31),
                off: self.sp,
            },
        }
    }

    /// Move sp to `sp` below the CFA. A slot sp rises past no longer holds
    /// its register, which the epilogue has reloaded.
    fn set_sp(&mut self, sp: i64, ops: &mut Vec<CfiOp>) {
        self.sp = sp;
        let (gone, kept) = self.saved.iter().partition(|&&(_, slot)| slot < -sp);
        self.saved = kept;
        for (reg, _) in gone {
            ops.push(CfiOp::Restore(CfiReg::Num(reg)));
        }
    }

    fn grow(&mut self, by: i64, ops: &mut Vec<CfiOp>) {
        self.set_sp(self.sp + by, ops);
        if !self.on_fp {
            ops.push(CfiOp::DefCfaOffset(self.sp));
        }
    }

    fn save(&mut self, reg: u64, slot: i64, ops: &mut Vec<CfiOp>) {
        self.saved.push((reg, slot));
        ops.push(CfiOp::Offset {
            reg: CfiReg::Num(reg),
            off: slot,
        });
    }

    fn restore(&mut self, reg: u64, ops: &mut Vec<CfiOp>) {
        self.saved.retain(|&(r, _)| r != reg);
        ops.push(CfiOp::Restore(CfiReg::Num(reg)));
    }

    /// A save's x or (`fp`) d register as DWARF numbers it.
    fn number(fp: bool, r: u8) -> u64 {
        u64::from(r) + if fp { 64 } else { 0 }
    }

    /// The rules after prologue step `step`.
    fn enter(&mut self, step: crate::badc_codegen::A64Step, ops: &mut Vec<CfiOp>) {
        use crate::badc_codegen::A64Step as S;
        match step {
            S::Nop => {}
            // DW_CFA_val_expression x18, DW_OP_breg18 -8. The
            // caller's x18 is a value, not a slot containing that value.
            S::ShadowLr => ops.push(CfiOp::Escape(alloc::vec![0x16, 18, 2, 0x82, 0x78])),
            S::PacSignLr => {
                self.signed = !self.signed;
                ops.push(CfiOp::NegateRaState);
            }
            S::Alloc(n) => self.grow(i64::from(n), ops),
            S::SaveFpLrX(n) => {
                self.grow(i64::from(n), ops);
                self.save(29, -self.sp, ops);
                self.save(30, 8 - self.sp, ops);
            }
            S::SetFp => {
                (self.fp, self.on_fp) = (Some(self.sp), true);
                ops.push(self.cfa());
            }
            S::SaveReg {
                fp,
                reg,
                reg2,
                pre,
                bytes,
            } => {
                if pre {
                    self.grow(i64::from(bytes), ops);
                }
                let slot = if pre { 0 } else { i64::from(bytes) } - self.sp;
                self.save(Self::number(fp, reg), slot, ops);
                if let Some(r2) = reg2 {
                    self.save(Self::number(fp, r2), slot + 8, ops);
                }
            }
            S::SaveFpLr(off) => {
                let slot = i64::from(off) - self.sp;
                self.save(29, slot, ops);
                self.save(30, slot + 8, ops);
            }
            S::AddFp(off) => {
                (self.fp, self.on_fp) = (Some(self.sp - i64::from(off)), true);
                ops.push(self.cfa());
            }
        }
    }

    /// The rules after epilogue step `step`, the reverse of the prologue's.
    fn leave(&mut self, step: crate::badc_codegen::A64Step, ops: &mut Vec<CfiOp>) {
        use crate::badc_codegen::A64Step as S;
        match step {
            S::Nop => {}
            S::ShadowLr => ops.push(CfiOp::Restore(CfiReg::Num(18))),
            S::PacSignLr => {
                self.signed = !self.signed;
                ops.push(CfiOp::NegateRaState);
            }
            S::Alloc(n) => self.grow(-i64::from(n), ops),
            S::SaveFpLrX(n) => {
                self.restore(29, ops);
                self.restore(30, ops);
                self.grow(-i64::from(n), ops);
            }
            // `mov sp, x29` and `sub sp, x29, #off`.
            S::SetFp | S::AddFp(_) => {
                let off = if let S::AddFp(off) = step { off } else { 0 };
                let fp = self.fp.unwrap_or(self.sp);
                self.on_fp = false;
                self.set_sp(fp + i64::from(off), ops);
                ops.push(self.cfa());
            }
            S::SaveReg {
                fp,
                reg,
                reg2,
                pre,
                bytes,
            } => {
                self.restore(Self::number(fp, reg), ops);
                if let Some(r2) = reg2 {
                    self.restore(Self::number(fp, r2), ops);
                }
                if pre {
                    self.grow(-i64::from(bytes), ops);
                }
            }
            S::SaveFpLr(_) => {
                self.restore(29, ops);
                self.restore(30, ops);
            }
        }
    }
}

/// A function's CFI, each instruction at its offset from the function's start.
pub(crate) type FrameOps = Vec<(u32, CfiOp)>;

/// The CFI of an arm64 function from what its emitter recorded, at offsets
/// from its start: the prologue's steps, one instruction each, from `frame`
/// (0, or where the frame path starts behind an early return); each
/// frame-bottom save after its store; each epilogue between a remember-state
/// at its first instruction -- where the CFA moves onto `sp` unless a step
/// of its own does that -- and a restore-state past its `ret` or branch;
/// and the entry state again from `early`, an early return's start, to the
/// end.
pub(crate) fn a64_frame_ops(
    u: &crate::badc_codegen::A64Unwind,
    frame: u32,
    early: Option<u32>,
) -> FrameOps {
    use crate::badc_codegen::A64Step as S;
    let mut out: Vec<(u32, CfiOp)> = alloc::vec![(0, CfiOp::StartProc { simple: false })];
    let mut f = A64Frame::default();
    let size = u.end - u.begin;
    let mut ops = Vec::new();
    for (k, &step) in u.steps.iter().enumerate() {
        f.enter(step, &mut ops);
        out.extend(ops.drain(..).map(|op| (frame + 4 * (k as u32 + 1), op)));
    }
    let fp = f.fp.unwrap_or(f.sp);
    for s in &u.saves {
        let slot = -fp - i64::from(s.below_fp);
        f.save(A64Frame::number(s.fp, s.reg), slot, &mut ops);
        if let Some(r2) = s.reg2 {
            f.save(A64Frame::number(s.fp, r2), slot + 8, &mut ops);
        }
        out.extend(ops.drain(..).map(|op| (s.at, op)));
    }
    for exit in &u.exits {
        let mut epilogue = f.clone();
        out.push((exit.at, CfiOp::RememberState));
        let from_fp = exit
            .steps
            .iter()
            .any(|s| matches!(s, S::SetFp | S::AddFp(_)));
        if epilogue.on_fp && !from_fp {
            epilogue.on_fp = false;
            out.push((exit.at, epilogue.cfa()));
        }
        for (k, &step) in exit.steps.iter().enumerate() {
            epilogue.leave(step, &mut ops);
            out.extend(ops.drain(..).map(|op| (exit.at + 4 * (k as u32 + 1), op)));
        }
        let past = exit.at + 4 * (exit.steps.len() as u32 + 1);
        if past < size {
            out.push((past, CfiOp::RestoreState));
        }
    }
    if let Some(early) = early.filter(|&e| e < size) {
        out.push((
            early,
            CfiOp::DefCfa {
                reg: CfiReg::Num(31),
                off: 0,
            },
        ));
        for &(reg, _) in &f.saved {
            out.push((early, CfiOp::Restore(CfiReg::Num(reg))));
        }
        if u.steps.contains(&S::ShadowLr) {
            out.push((early, CfiOp::Restore(CfiReg::Num(18))));
        }
        if f.signed {
            out.push((early, CfiOp::NegateRaState));
        }
    }
    out.sort_by_key(|&(at, _)| at);
    out
}

/// The CFI of an x86_64 function from what its emitter recorded, at offsets
/// from its start: the prologue's steps, each later save from its store,
/// each epilogue between remember- and restore-state, and the entry rules
/// again from `early`, an early return's start.
pub(crate) fn x64_frame_ops(u: &crate::badc_codegen::FnUnwind, early: Option<u32>) -> FrameOps {
    use crate::badc_codegen::{PrologueStep as P, X64ExitStep as E};
    // System V AMD64 3.6.2 numbers rax, rdx, rcx, rbx, rsi, rdi, rbp, rsp,
    // then r8-r15, the return address and xmm0-15.
    const DWARF_GPR: [u64; 16] = [0, 2, 1, 3, 7, 6, 4, 5, 8, 9, 10, 11, 12, 13, 14, 15];
    let (rbp, rsp) = (CfiReg::Num(6), CfiReg::Num(7));
    let number = |reg: u8, xmm: bool| {
        if xmm {
            17 + u64::from(reg)
        } else {
            DWARF_GPR[usize::from(reg & 15)]
        }
    };
    let mut out: FrameOps = alloc::vec![(0, CfiOp::StartProc { simple: false })];
    if u.leaf {
        return out;
    }
    let (mut cfa, mut fp) = (8i64, None::<i64>);
    let mut saved = Vec::new();
    let mut save = |out: &mut FrameOps, at: u32, reg: u64, off: i64| {
        saved.push(reg);
        out.push((
            at,
            CfiOp::Offset {
                reg: CfiReg::Num(reg),
                off,
            },
        ));
    };
    for &(at, step) in &u.steps {
        match (step, fp) {
            (P::Push(r), None) => {
                cfa += 8;
                out.push((at, CfiOp::DefCfaOffset(cfa)));
                save(&mut out, at, number(r, false), -cfa);
            }
            (P::Alloc(n), None) => {
                cfa += i64::from(n);
                out.push((at, CfiOp::DefCfaOffset(cfa)));
            }
            (P::SaveXmm { xmm, off }, _) => {
                save(&mut out, at, number(xmm, true), i64::from(off) - cfa)
            }
            (P::SetFrame(off), None) => {
                fp = Some(cfa - i64::from(off));
                let op = match off {
                    0 => CfiOp::DefCfaRegister(rbp.clone()),
                    _ => CfiOp::DefCfa {
                        reg: rbp.clone(),
                        off: cfa - i64::from(off),
                    },
                };
                out.push((at, op));
            }
            // rsp moves below a frame the CFA no longer follows.
            _ => {}
        }
    }
    if let Some(fp) = fp {
        for s in &u.saves {
            save(
                &mut out,
                s.at,
                number(s.reg, s.xmm),
                -fp - i64::from(s.below_fp),
            );
        }
    }
    let size = u.end - u.begin;
    let entry = |out: &mut FrameOps, at: u32, kept: &[u64]| {
        out.push((
            at,
            CfiOp::DefCfa {
                reg: rsp.clone(),
                off: 8,
            },
        ));
        for &reg in kept {
            out.push((at, CfiOp::Restore(CfiReg::Num(reg))));
        }
    };
    for exit in &u.exits {
        let Some(&(first, _)) = exit.steps.first() else {
            continue;
        };
        out.push((first, CfiOp::RememberState));
        let mut kept = saved.clone();
        // With no frame pointer the CFA follows rsp up through each step.
        let mut sp_cfa = cfa;
        for &(at, step) in &exit.steps {
            match step {
                E::Pop(r) if r != 5 || fp.is_none() => {
                    let reg = number(r, false);
                    kept.retain(|&k| k != reg);
                    out.push((at, CfiOp::Restore(CfiReg::Num(reg))));
                    if fp.is_none() {
                        sp_cfa -= 8;
                        out.push((at, CfiOp::DefCfaOffset(sp_cfa)));
                    }
                }
                E::Dealloc(n) => {
                    sp_cfa -= i64::from(n);
                    out.push((at, CfiOp::DefCfaOffset(sp_cfa)));
                }
                E::LoadXmm(x) => {
                    let reg = number(x, true);
                    kept.retain(|&k| k != reg);
                    out.push((at, CfiOp::Restore(CfiReg::Num(reg))));
                }
                E::Pop(_) | E::Leave => {
                    entry(&mut out, at, &kept);
                    kept.clear();
                }
            }
        }
        if exit.end < size {
            out.push((exit.end, CfiOp::RestoreState));
        }
    }
    if let Some(early) = early.filter(|&e| e < size) {
        entry(&mut out, early, &saved);
    }
    out.sort_by_key(|&(at, _)| at);
    out
}

/// The compact unwind mode an arm64 function's body frame fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum A64Body {
    /// The entry's rules: sp unmoved and nothing saved.
    Frameless,
    /// The CFA at `x29 + 16`, the frame record below it, nothing else saved.
    Record,
    /// Anything else, which an FDE describes.
    Fde,
}

pub(crate) fn a64_body(u: &crate::badc_codegen::A64Unwind) -> A64Body {
    let mut f = A64Frame::default();
    let mut ops = Vec::new();
    for &step in &u.steps {
        f.enter(step, &mut ops);
    }
    if f.sp == 0 && f.saved.is_empty() {
        A64Body::Frameless
    } else if f.on_fp && f.fp == Some(16) && f.saved == [(29, -16), (30, -8)] && u.saves.is_empty()
    {
        A64Body::Record
    } else {
        A64Body::Fde
    }
}

/// The instructions of an FDE for `ops` at offsets from its function's
/// start, under a CIE that states `t`'s entry rules.
pub(crate) fn fde_instructions(ops: &[(u32, CfiOp)], t: CfiTarget) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cfa = CfaState::default();
    let mut at = 0;
    for (off, op) in ops {
        if let CfiOp::StartProc { .. } = op {
            for d in t.default_rules() {
                encode_op(&mut Vec::new(), &d, &mut cfa, t)?;
            }
            continue;
        }
        if *off > at {
            write_advance(&mut out, u64::from(*off - at), t)?;
            at = *off;
        }
        encode_op(&mut out, op, &mut cfa, t)?;
    }
    Ok(out)
}

/// An FDE for each of `funcs`, its pointer to the text at `begin`.
fn text_fdes(funcs: &[(u32, u32, FrameOps)]) -> Vec<Fde> {
    (funcs.iter())
        .map(|(begin, end, ops)| Fde {
            key: String::from(".text"),
            start: *begin,
            end: *end,
            signal: false,
            return_column: None,
            ops: ops
                .iter()
                .map(|(at, op)| (begin + at, op.clone()))
                .collect(),
        })
        .collect()
}

/// A relocatable object's `.eh_frame` for `funcs` -- each its `[begin,
/// end)` text offsets and its CFI at offsets from `begin` -- each FDE's
/// PC-relative pointer relocated against its function's text.
pub(crate) fn eh_frame_section(
    funcs: &[(u32, u32, FrameOps)],
    t: CfiTarget,
) -> Result<AsmSection, String> {
    let mut section = encode_table(&text_fdes(funcs), t, true)?;
    for r in &mut section.relocs {
        r.target = AsmSectionTarget::Text(r.addend as usize);
        r.addend = 0;
    }
    Ok(section)
}

/// An `.eh_frame` table of `funcs` -- each its `[begin, end)` text offsets
/// and its CFI at offsets from `begin` -- as an [`EhFrameBlock`]: the bytes,
/// each FDE's PC-relative pointer to its function as a text field, and each
/// FDE's offset with its function's.
///
/// [`EhFrameBlock`]: crate::badc_codegen::EhFrameBlock
pub(crate) fn eh_frame_block(
    funcs: &[(u32, u32, FrameOps)],
    t: CfiTarget,
) -> Result<crate::badc_codegen::EhFrameBlock, String> {
    use crate::badc_codegen::{EhFrameBlock, EhFrameField, EhFrameTarget};
    let table = encode_table(&text_fdes(funcs), t, true)?;
    let mut block = EhFrameBlock {
        bytes: table.bytes,
        fields: Vec::new(),
        fdes: Vec::new(),
    };
    for r in &table.relocs {
        let AsmSectionTarget::SectionStart(_) = &r.target else {
            return Err(String::from(
                "an `.eh_frame` field naming anything but the text",
            ));
        };
        block.fields.push(EhFrameField {
            offset: r.offset,
            width: r.width,
            target: EhFrameTarget::Text(r.addend as u64),
        });
        // The pointer follows the FDE's length and CIE pointer.
        block.fdes.push((r.offset - 8, r.addend as u64));
    }
    Ok(block)
}

#[cfg(test)]
mod leb128_tests {
    use super::*;

    /// Canonical byte count for a signed LEB128 value: the significant
    /// bits plus one sign bit, rounded up to whole 7-bit groups. Derived
    /// from DWARF 4 7.6 rather than from the encoder, so a shared bug
    /// cannot hide.
    fn sleb128_len(v: i64) -> usize {
        let magnitude = if v < 0 { !v } else { v };
        let significant = 64 - magnitude.leading_zeros() as usize;
        (significant + 1).div_ceil(7).max(1)
    }

    fn uleb128_len(v: u64) -> usize {
        (64 - v.leading_zeros() as usize).div_ceil(7).max(1)
    }

    fn decode_sleb128(bytes: &[u8]) -> (i64, usize) {
        let mut result: i64 = 0;
        let mut shift = 0u32;
        for (i, b) in bytes.iter().enumerate() {
            result |= ((b & 0x7f) as i64) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                if shift < 64 && b & 0x40 != 0 {
                    result |= -1i64 << shift;
                }
                return (result, i + 1);
            }
        }
        panic!("unterminated sleb128");
    }

    fn decode_uleb128(bytes: &[u8]) -> (u64, usize) {
        let mut result: u64 = 0;
        let mut shift = 0u32;
        for (i, b) in bytes.iter().enumerate() {
            result |= ((b & 0x7f) as u64) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                return (result, i + 1);
            }
        }
        panic!("unterminated uleb128");
    }

    fn sleb(v: i64) -> Vec<u8> {
        let mut out = Vec::new();
        write_sleb128(&mut out, v);
        out
    }

    #[test]
    fn sleb128_matches_dwarf_encoding() {
        let cases: &[(i64, &[u8])] = &[
            (0, &[0x00]),
            (1, &[0x01]),
            (5, &[0x05]),
            (-1, &[0x7f]),
            (63, &[0x3f]),
            (64, &[0xc0, 0x00]),
            (-63, &[0x41]),
            (-64, &[0x40]),
            (-65, &[0xbf, 0x7f]),
            (128, &[0x80, 0x01]),
            (1000, &[0xe8, 0x07]),
            (-1000, &[0x98, 0x78]),
            (8191, &[0xff, 0x3f]),
            (8192, &[0x80, 0xc0, 0x00]),
            (-8192, &[0x80, 0x40]),
            (-8193, &[0xff, 0xbf, 0x7f]),
            (2147483647, &[0xff, 0xff, 0xff, 0xff, 0x07]),
        ];
        for (v, want) in cases {
            assert_eq!(&sleb(*v)[..], *want, "sleb128({v})");
        }
    }

    #[test]
    fn sleb128_round_trips_at_canonical_length() {
        let mut values: Vec<i64> = (-5000..=5000).collect();
        values.extend([
            i32::MIN as i64,
            i32::MAX as i64,
            i64::MIN,
            i64::MAX,
            -(1 << 40),
            1 << 40,
        ]);
        for v in values {
            let bytes = sleb(v);
            assert_eq!(bytes.len(), sleb128_len(v), "sleb128({v}) length");
            assert_eq!(decode_sleb128(&bytes), (v, bytes.len()), "sleb128({v})");
        }
    }

    #[test]
    fn uleb128_round_trips_at_canonical_length() {
        let mut values: Vec<u64> = (0..=10000).collect();
        values.extend([u32::MAX as u64, u64::MAX, 1 << 40]);
        for v in values {
            let mut bytes = Vec::new();
            write_uleb128(&mut bytes, v);
            assert_eq!(bytes.len(), uleb128_len(v), "uleb128({v}) length");
            assert_eq!(decode_uleb128(&bytes), (v, bytes.len()), "uleb128({v})");
        }
    }
}

#[cfg(test)]
mod seh_tests {
    use super::*;

    /// The x64 `.seh_*` directives give each `.seh_proc` function its
    /// prologue steps at the offsets they follow; a function with none is
    /// a leaf, and a directive outside a function is refused.
    #[test]
    fn seh_directives_give_each_function_its_steps() {
        use crate::badc_codegen::{PrologueStep as S, UnwindSteps};
        let eval = |s: &str| s.parse::<i64>().ok();
        let at = |offset: u32, d: &str| {
            let (tok, rest) = d.split_once(' ').unwrap_or((d, ""));
            CfiRecord {
                key: String::from(".text"),
                offset,
                op: CfiOp::Seh(parse_seh_directive(tok, rest, false, &eval).expect(d)),
            }
        };
        let records = [
            at(0, ".seh_proc f"),
            at(1, ".seh_pushreg %rbp"),
            at(5, ".seh_stackalloc 48"),
            at(10, ".seh_setframe %rbp, 32"),
            at(10, ".seh_endprologue"),
            at(30, ".seh_endproc"),
            at(32, ".seh_proc g"),
            at(40, ".seh_endproc"),
        ];
        let got = seh_unwind(&records).unwrap();
        let steps = alloc::vec![(1, S::Push(5)), (5, S::Alloc(48)), (10, S::SetFrame(32))];
        let (saves, exits) = (Vec::new(), Vec::new());
        let f = UnwindSteps::X64 {
            leaf: false,
            steps,
            saves,
            exits,
        };
        assert_eq!(got[0], (String::from("f"), f));
        let leaf = UnwindSteps::X64 {
            leaf: true,
            steps: Vec::new(),
            saves: Vec::new(),
            exits: Vec::new(),
        };
        assert_eq!(got[1], (String::from("g"), leaf));
        assert!(parse_seh_directive(".seh_setframe", "%rbx, 0", false, &eval).is_err());
        assert!(parse_seh_directive(".seh_handler", "h, @except", false, &eval).is_err());
        assert!(seh_unwind(&records[1..2]).is_err());
    }

    /// arm64's directives give each prologue instruction its step, an
    /// epilogue its exit, and refuse an instruction none follows.
    #[test]
    fn arm64_seh_directives_give_steps_per_instruction() {
        use crate::badc_codegen::{A64Exit, A64Step as S, UnwindSteps};
        let eval = |s: &str| s.parse::<i64>().ok();
        let at = |offset: u32, d: &str| {
            let (tok, rest) = d.split_once(' ').unwrap_or((d, ""));
            CfiRecord {
                key: String::from(".text"),
                offset,
                op: CfiOp::Seh(parse_seh_directive(tok, rest, true, &eval).expect(d)),
            }
        };
        let records = [
            at(0, ".seh_proc f"),
            at(4, ".seh_save_fplr_x 32"),
            at(8, ".seh_save_regp x19, 16"),
            at(12, ".seh_set_fp"),
            at(12, ".seh_endprologue"),
            at(20, ".seh_startepilogue"),
            at(24, ".seh_save_fplr_x 32"),
            at(24, ".seh_endepilogue"),
            at(28, ".seh_endproc"),
        ];
        let pair = S::SaveReg {
            fp: false,
            reg: 19,
            reg2: Some(20),
            pre: false,
            bytes: 16,
        };
        let exits = alloc::vec![A64Exit {
            at: 20,
            steps: alloc::vec![S::SaveFpLrX(32)]
        }];
        let steps = alloc::vec![S::SaveFpLrX(32), pair, S::SetFp];
        assert_eq!(
            seh_unwind(&records).unwrap()[0].1,
            UnwindSteps::A64 {
                steps,
                exits,
                saves: Vec::new()
            }
        );
        let mut gap = records.to_vec();
        gap[2].offset = 12;
        assert!(seh_unwind(&gap).unwrap_err().contains("`.seh_nop`"));
    }
}

#[cfg(test)]
mod frame_tests {
    /// A `.cfi_*` operand names a register by any of its views (`w29`,
    /// `b8`). The columns are the AArch64 DWARF register numbers.
    #[test]
    fn an_aarch64_register_view_names_the_registers_column() {
        let t = CfiTarget {
            arch: CfiArch::Aarch64,
            addr_bytes: 8,
        };
        for (name, column) in [
            ("x29", 29),
            ("w29", 29),
            ("w30", 30),
            ("w19", 19),
            ("sp", 31),
            ("wsp", 31),
            ("v8", 72),
            ("b8", 72),
            ("d9", 73),
            ("q31", 95),
            ("s0", 64),
            ("h15", 79),
        ] {
            assert_eq!(reg_number(name, t), Some(column), "{name}");
        }
        for name in ["w31", "x31", "b32", "z0", "wzr"] {
            assert_eq!(reg_number(name, t), None, "{name}");
        }
    }

    use super::*;
    use crate::badc_codegen::{A64Exit, A64Save, A64Step as S, A64Unwind};
    use alloc::collections::BTreeMap;

    /// The CFA rule, each saved register's slot and the return-address
    /// state that hold at one offset.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Row {
        cfa: (u64, i64),
        saved: BTreeMap<u64, i64>,
        signed: bool,
    }

    /// The row in effect after each offset an op names, from `entry`.
    fn rows_from(ops: &[(u32, CfiOp)], entry: &Row) -> BTreeMap<u32, Row> {
        let num = |r: &CfiReg| match r {
            CfiReg::Num(n) => *n,
            CfiReg::Name(n) => panic!("named register {n}"),
        };
        let (mut row, mut stack, mut out) = (Row::default(), Vec::new(), BTreeMap::new());
        for (at, op) in ops {
            match op {
                CfiOp::StartProc { .. } => row = entry.clone(),
                CfiOp::DefCfa { reg, off } => row.cfa = (num(reg), *off),
                CfiOp::DefCfaRegister(reg) => row.cfa.0 = num(reg),
                CfiOp::DefCfaOffset(off) => row.cfa.1 = *off,
                CfiOp::Offset { reg, off } => _ = row.saved.insert(num(reg), *off),
                CfiOp::Restore(reg) => _ = row.saved.remove(&num(reg)),
                CfiOp::RememberState => stack.push(row.clone()),
                CfiOp::RestoreState => row = stack.pop().expect("a remembered state"),
                CfiOp::NegateRaState => row.signed = !row.signed,
                other => panic!("unexpected {other:?}"),
            }
            out.insert(*at, row.clone());
        }
        out
    }

    fn rows(ops: &[(u32, CfiOp)]) -> BTreeMap<u32, Row> {
        rows_from(ops, &row((31, 0), &[], false))
    }

    fn row(cfa: (u64, i64), saved: &[(u64, i64)], signed: bool) -> Row {
        Row {
            cfa,
            saved: saved.iter().copied().collect(),
            signed,
        }
    }

    /// A frame record over saves at the frame bottom: `stp x29, x30, [sp,
    /// #-16]!; mov x29, sp; sub sp, sp, #80; stp x20, x21, [sp, #16]; str d8,
    /// [sp, #32]`. Each save holds from its store; an epilogue's `add sp`
    /// past the slots restores them, and the body's rules return past its
    /// `ret`.
    #[test]
    fn frame_bottom_saves_hold_until_sp_rises_past_them() {
        let exit = |at| A64Exit {
            at,
            steps: alloc::vec![S::SetFp, S::SaveFpLrX(16)],
        };
        let save = |at, fp, reg, reg2, below_fp| A64Save {
            at,
            fp,
            reg,
            reg2,
            below_fp,
        };
        let u = A64Unwind {
            begin: 0x100,
            end: 0x14c,
            steps: alloc::vec![S::SaveFpLrX(16), S::SetFp],
            exits: alloc::vec![exit(0x30), exit(0x40)],
            saves: alloc::vec![
                save(16, false, 20, Some(21), 64),
                save(20, true, 8, None, 48)
            ],
        };
        let rows = rows(&a64_frame_ops(&u, 0, None));
        let record = [(29, -16), (30, -8)];
        let body = [(20, -80), (21, -72), (29, -16), (30, -8), (72, -64)];
        assert_eq!(rows[&0], row((31, 0), &[], false));
        assert_eq!(rows[&4], row((31, 16), &record, false));
        assert_eq!(rows[&8], row((29, 16), &record, false));
        assert_eq!(rows[&20], row((29, 16), &body, false));
        assert_eq!(rows[&0x34], row((31, 16), &record, false));
        assert_eq!(rows[&0x38], row((31, 0), &[], false));
        assert_eq!(rows[&0x3c], rows[&20], "the body's rules past the `ret`");
        assert_eq!(rows[&0x48], row((31, 0), &[], false));
    }

    /// A signed frame folded into its first save behind an early return:
    /// the epilogue takes the CFA onto sp before it reloads x29, and the
    /// early return states the entry's rules, the return address unsigned.
    #[test]
    fn a_folded_frame_unwinds_through_its_epilogue_and_early_return() {
        let pair = S::SaveReg {
            fp: false,
            reg: 19,
            reg2: Some(20),
            pre: true,
            bytes: 32,
        };
        let u = A64Unwind {
            begin: 0,
            end: 0x38,
            steps: alloc::vec![S::PacSignLr, pair, S::SaveFpLr(16), S::AddFp(16)],
            exits: alloc::vec![A64Exit {
                at: 0x20,
                steps: alloc::vec![S::SaveFpLr(16), pair, S::PacSignLr],
            }],
            saves: Vec::new(),
        };
        let rows = rows(&a64_frame_ops(&u, 8, Some(0x30)));
        let body = [(19, -32), (20, -24), (29, -16), (30, -8)];
        let entry = row((31, 0), &[], false);
        assert_eq!(rows[&0], entry);
        assert_eq!(rows[&0xc], row((31, 0), &[], true));
        assert_eq!(rows[&0x18], row((29, 16), &body, true));
        assert_eq!(rows[&0x20], row((31, 32), &body, true));
        assert_eq!(rows[&0x24], row((31, 32), &body[..2], true));
        assert_eq!(rows[&0x28], row((31, 0), &[], true));
        assert_eq!(rows[&0x2c], entry);
        assert_eq!(rows[&0x30], entry);
    }

    /// `push rbp; mov rbp, rsp; sub rsp, 16`, then rbx and r12 pushed below
    /// the allocation; an epilogue popping both and leaving, a `ret`, and an
    /// early return. DWARF numbers rbx 3, rbp 6, rsp 7, r12 12, the return
    /// address 16.
    #[test]
    fn x86_64_saves_pops_and_leave_follow_each_instruction() {
        use crate::badc_codegen::{
            FnUnwind, PrologueStep as P, X64Exit, X64ExitStep as E, X64Save,
        };
        let save = |at, reg, below_fp| X64Save {
            at,
            reg,
            xmm: false,
            below_fp,
        };
        let u = FnUnwind {
            begin: 0x200,
            end: 0x240,
            leaf: false,
            steps: alloc::vec![(1, P::Push(5)), (4, P::SetFrame(0)), (8, P::Alloc(16))],
            saves: alloc::vec![save(10, 3, 24), save(12, 12, 32)],
            exits: alloc::vec![X64Exit {
                steps: alloc::vec![(0x31, E::Pop(12)), (0x32, E::Pop(3)), (0x33, E::Leave)],
                end: 0x34,
            }],
        };
        let entry = row((7, 8), &[(16, -8)], false);
        let rows = rows_from(&x64_frame_ops(&u, Some(0x38)), &entry);
        let ra_rbp = [(6, -16), (16, -8)];
        let body = [(3, -40), (6, -16), (12, -48), (16, -8)];
        assert_eq!(rows[&0], entry);
        assert_eq!(rows[&1], row((7, 16), &ra_rbp, false));
        assert_eq!(rows[&4], row((6, 16), &ra_rbp, false));
        assert_eq!(rows[&12], row((6, 16), &body, false));
        assert_eq!(
            rows[&0x31],
            row((6, 16), &[(3, -40), (6, -16), (16, -8)], false)
        );
        assert_eq!(rows[&0x32], row((6, 16), &ra_rbp, false));
        assert_eq!(rows[&0x33], entry);
        assert_eq!(rows[&0x34], rows[&12], "the body's rules past the `ret`");
        assert_eq!(rows[&0x38], entry, "the early return");
    }

    /// A frame with no pointer: `sub rsp, 24`, then rbx and r12 pushed; an
    /// epilogue popping both and adding the 24 back. The CFA stays rsp-based
    /// and follows every step down and back up.
    #[test]
    fn x86_64_a_frame_with_no_pointer_follows_rsp() {
        use crate::badc_codegen::{FnUnwind, PrologueStep as P, X64Exit, X64ExitStep as E};
        let u = FnUnwind {
            begin: 0x200,
            end: 0x240,
            leaf: false,
            steps: alloc::vec![(4, P::Alloc(24)), (5, P::Push(3)), (7, P::Push(12))],
            saves: Vec::new(),
            exits: alloc::vec![X64Exit {
                steps: alloc::vec![
                    (0x31, E::Pop(12)),
                    (0x32, E::Pop(3)),
                    (0x36, E::Dealloc(24))
                ],
                end: 0x37,
            }],
        };
        let entry = row((7, 8), &[(16, -8)], false);
        let rows = rows_from(&x64_frame_ops(&u, Some(0x38)), &entry);
        let body = [(3, -40), (12, -48), (16, -8)];
        assert_eq!(rows[&0], entry);
        assert_eq!(rows[&4], row((7, 32), &[(16, -8)], false));
        assert_eq!(rows[&5], row((7, 40), &[(3, -40), (16, -8)], false));
        assert_eq!(rows[&7], row((7, 48), &body, false));
        assert_eq!(rows[&0x31], row((7, 40), &[(3, -40), (16, -8)], false));
        assert_eq!(rows[&0x32], row((7, 32), &[(16, -8)], false));
        assert_eq!(rows[&0x36], entry);
        assert_eq!(rows[&0x37], rows[&7], "the body's rules past the `ret`");
        assert_eq!(rows[&0x38], entry, "the early return");
    }
}
