//! The operands and the template of `core::arch::asm!`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{FnId, GlobalId};
use crate::badc_codegen::{BinaryFormat, Target};
use crate::rust::ast::AsmOptions;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::{TY_U64, TY_U128, TypeId};

type Res<T> = Result<T, RustError>;

fn fail<T>(span: Span, msg: impl Into<String>) -> Res<T> {
    Err(RustError::new(Phase::Sema, span, msg.into()))
}

/// The registers of an operand as the source gives them.
#[derive(Clone, Copy)]
pub(super) struct Reg {
    pub reg: HirAsmReg,
    class: Class,
}

#[derive(Clone, Copy)]
enum Class {
    General,
    /// The low bytes of the general registers.
    Byte,
    /// The vector registers of AArch64.
    Vector,
    /// The vector registers of x86-64 by the names that have this modifier.
    Sse(&'static str),
    /// The mask register of x86-64 with this number, for a value of this many bytes. The operand
    /// is in a general register, from and to which the code moves it.
    Mask(u8, u64),
    /// One register that the source names.
    Explicit,
}

impl Reg {
    /// The registers for a value of `bytes` bytes.
    pub fn holding(self, bytes: u64) -> Self {
        let class = match self.class {
            Class::Mask(number, _) => Class::Mask(number, bytes),
            class => class,
        };
        Self { class, ..self }
    }
}

/// What a placeholder stands for.
enum Arg {
    /// The operand of this number among the outputs.
    Output(usize, Class),
    /// The operand of this number among the inputs, which follow the outputs.
    Input(usize, Class),
    Text(String),
    Label(usize),
}

/// The operands of one macro call, in the order of the source.
pub(super) struct Asm {
    target: Target,
    args: Vec<(Option<String>, Arg)>,
    /// The number of the last mask register in use.
    last_mask: u8,
    outputs: Vec<HirAsmOperand>,
    inputs: Vec<HirAsmOperand>,
    labels: Vec<HirBlock>,
    sym_fns: Vec<FnId>,
    sym_globals: Vec<GlobalId>,
}

impl Asm {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            args: Vec::new(),
            last_mask: 0,
            outputs: Vec::new(),
            inputs: Vec::new(),
            labels: Vec::new(),
            sym_fns: Vec::new(),
            sym_globals: Vec::new(),
        }
    }

    fn arg(&mut self, name: &Option<String>, arg: Arg) {
        self.args.push((name.clone(), arg));
    }

    pub fn input(&mut self, name: &Option<String>, reg: Reg, expr: HirExpr) {
        self.arg(name, Arg::Input(self.inputs.len(), reg.class));
        let reg = reg.reg;
        self.inputs.push(HirAsmOperand::In { reg, expr });
    }

    /// An output that is written to `place`, or a register that the code only overwrites.
    pub fn output(&mut self, name: &Option<String>, reg: Reg, late: bool, place: Option<HirExpr>) {
        self.arg(name, Arg::Output(self.outputs.len(), reg.class));
        let reg = reg.reg;
        let ty = place.as_ref().map_or(whole_register(reg), |p| p.ty);
        self.outputs.push(HirAsmOperand::Out {
            reg,
            late,
            place,
            ty,
        });
    }

    pub fn in_out(
        &mut self,
        name: &Option<String>,
        reg: Reg,
        late: bool,
        in_expr: HirExpr,
        out_place: Option<HirExpr>,
    ) {
        self.arg(name, Arg::Output(self.outputs.len(), reg.class));
        let ty = out_place.as_ref().map_or(in_expr.ty, |p| p.ty);
        self.outputs.push(HirAsmOperand::InOut {
            reg: reg.reg,
            late,
            in_expr,
            out_place,
            ty,
        });
    }

    pub fn constant(&mut self, name: &Option<String>, value: i128) {
        self.arg(name, Arg::Text(value.to_string()));
    }

    pub fn label(&mut self, name: &Option<String>, block: HirBlock) {
        self.arg(name, Arg::Label(self.labels.len()));
        self.labels.push(block);
    }

    /// A function or static with the symbol `link_name`.
    pub fn symbol(&mut self, name: &Option<String>, item: &HirExprKind, link_name: &str) {
        match item {
            HirExprKind::FnRef(id) => self.sym_fns.push(*id),
            HirExprKind::Global(id) => self.sym_globals.push(*id),
            _ => {}
        }
        let format = self.target.binary_format();
        let text = crate::badc_codegen::asm::asm_symbol_spelling(format, link_name).into_owned();
        self.arg(name, Arg::Text(text));
    }

    pub fn inline(
        self,
        pieces: &[String],
        clobber_abis: &[String],
        options: &AsmOptions,
        span: Span,
    ) -> Res<HirInlineAsm> {
        let template = self.template(pieces, options, span)?;
        let (mut clobber_regs, mut clobber_fp_regs) = (0, 0);
        for abi in clobber_abis {
            let (general, vector) = clobbers(abi, self.target, span)?;
            clobber_regs |= general;
            clobber_fp_regs |= vector;
        }
        let mut operands = self.outputs;
        operands.extend(self.inputs);
        Ok(HirInlineAsm {
            template,
            operands,
            labels: self.labels,
            sym_fns: self.sym_fns,
            sym_globals: self.sym_globals,
            clobber_regs,
            clobber_fp_regs,
            clobber_memory: !options.nomem && !options.readonly,
            volatile: !options.pure_asm,
            noreturn: options.noreturn,
        })
    }

    /// The code of a naked function or of the file, which has no registers and labels of its own.
    pub fn naked(self, pieces: &[String], options: &AsmOptions, span: Span) -> Res<HirNakedAsm> {
        if !self.is_basic() {
            return fail(span, "only `const` and `sym` operands are allowed here");
        }
        Ok(HirNakedAsm {
            template: self.template(pieces, options, span)?,
            sym_fns: self.sym_fns,
            sym_globals: self.sym_globals,
        })
    }

    fn is_basic(&self) -> bool {
        self.outputs.is_empty() && self.inputs.is_empty() && self.labels.is_empty()
    }

    /// The template in the syntax of the assembler, which refers to operands by `%` and numbers.
    fn template(&self, pieces: &[String], options: &AsmOptions, span: Span) -> Res<String> {
        let raw = pieces.join("\n");
        let mut out = String::with_capacity(raw.len() + 32);
        let is_intel = !self.target.is_aarch64() && !options.att_syntax;
        if is_intel && !raw.trim().is_empty() {
            out.push_str(".intel_syntax noprefix\n");
        }
        let (before, after) = self.mask_moves(is_intel);
        out.push_str(&before);
        let percent = if self.is_basic() { "%" } else { "%%" };
        if options.raw {
            out.push_str(&raw.replace('%', percent));
            return Ok(out);
        }
        let mut next = 0;
        let mut rest = raw.as_str();
        while let Some(at) = rest.find(['%', '{', '}']) {
            out.push_str(&rest[..at]);
            let (found, after) = (rest.as_bytes()[at], &rest[at + 1..]);
            rest = after;
            match (found, after.as_bytes().first()) {
                (b'%', _) => out.push_str(percent),
                (b'{', Some(b'{')) | (b'}', Some(b'}')) => {
                    out.push(char::from(found));
                    rest = &after[1..];
                }
                (b'{', _) => {
                    let Some(end) = after.find('}') else {
                        return fail(span, "expected `}` in the template of `asm!`");
                    };
                    self.placeholder(&after[..end], &mut next, &mut out, options, span)?;
                    rest = &after[end + 1..];
                }
                _ => return fail(span, "unmatched `}` in the template of `asm!`"),
            }
        }
        out.push_str(rest);
        if !after.is_empty() {
            out.push('\n');
            out.push_str(&after);
        }
        Ok(out)
    }

    /// The moves between the mask registers and the general registers that have the operands,
    /// before and after the code.
    fn mask_moves(&self, is_intel: bool) -> (String, String) {
        let (mut before, mut after) = (String::new(), String::new());
        for (_, arg) in &self.args {
            let (operand, class, is_read, is_written) = match *arg {
                Arg::Input(i, class) => (self.outputs.len() + i, class, true, false),
                Arg::Output(i, class) => {
                    let is_read = matches!(self.outputs[i], HirAsmOperand::InOut { .. });
                    (i, class, is_read, true)
                }
                _ => continue,
            };
            let Class::Mask(number, bytes) = class else {
                continue;
            };
            let (name, view) = match bytes {
                8 => ("kmovq", 'q'),
                4 => ("kmovd", 'k'),
                _ => ("kmovw", 'k'),
            };
            let general = format!("%{view}{operand}");
            let mask = format!("{}k{number}", if is_intel { "" } else { "%%" });
            let line = |to: &str, from: &str| match is_intel {
                true => format!("{name} {to}, {from}\n"),
                false => format!("{name} {from}, {to}\n"),
            };
            if is_read {
                before += &line(&mask, &general);
            }
            if is_written {
                after += &line(&general, &mask);
            }
        }
        (before, after)
    }

    fn placeholder(
        &self,
        spec: &str,
        next: &mut usize,
        out: &mut String,
        options: &AsmOptions,
        span: Span,
    ) -> Res<()> {
        let (name, modifier) = spec.split_once(':').unwrap_or((spec, ""));
        let (name, modifier) = (name.trim(), modifier.trim());
        let index = match name {
            "" => {
                *next += 1;
                Some(*next - 1)
            }
            _ if name.bytes().all(|b| b.is_ascii_digit()) => name.parse().ok(),
            _ => self
                .args
                .iter()
                .position(|(n, _)| n.as_deref() == Some(name)),
        };
        let Some((_, arg)) = index.and_then(|i| self.args.get(i)) else {
            return fail(span, format!("no operand for the placeholder `{{{spec}}}`"));
        };
        let (number, class) = match arg {
            Arg::Output(i, class) => (*i, *class),
            Arg::Input(i, class) => (self.outputs.len() + i, *class),
            Arg::Text(_) | Arg::Label(_) if !modifier.is_empty() => {
                return fail(span, "a template modifier needs an operand in a register");
            }
            Arg::Text(text) => {
                out.push_str(text);
                return Ok(());
            }
            Arg::Label(i) => {
                out.push_str(&format!("%l{i}"));
                return Ok(());
            }
        };
        let view = match (self.target.is_aarch64(), class, modifier) {
            (_, Class::Explicit, _) => {
                let msg = "explicit register arguments cannot be used in the asm template";
                return fail(span, msg);
            }
            (true, Class::General, "" | "x") => "x",
            (true, Class::General, "w") => "w",
            (true, Class::Vector, "" | "v") => "",
            (true, Class::Vector, "b" | "h" | "s" | "d" | "q") => modifier,
            (false, Class::General, "" | "r") => "q",
            (false, Class::General, "e") => "k",
            (false, Class::General, "x") => "w",
            (false, Class::General, "l") | (false, Class::Byte, "") => "b",
            (false, Class::General, "h") => "h",
            (_, Class::Sse(view), "") => view,
            (_, Class::Sse(_), "x") => "x",
            (_, Class::Sse(_), "y") => "t",
            (_, Class::Sse(_), "z") => "g",
            (_, Class::Mask(mask, _), "") => {
                let percent = if options.att_syntax { "%%" } else { "" };
                out.push_str(&format!("{percent}k{mask}"));
                return Ok(());
            }
            _ => {
                let msg = format!("the template modifier `{modifier}` is not supported here");
                return fail(span, msg);
            }
        };
        out.push_str(&format!("%{view}{number}"));
        Ok(())
    }

    /// The register or the register class of this name.
    pub fn register(&mut self, name: &str, span: Span) -> Res<Reg> {
        let found = match self.target.is_aarch64() {
            true => aarch64_register(name),
            // The code cannot use k0 as a mask.
            false if name == "kreg" && self.last_mask < 7 => {
                self.last_mask += 1;
                Some((HirAsmReg::Reg, Class::Mask(self.last_mask, 8)))
            }
            false => x86_register(name),
        };
        match found {
            Some((reg, class)) => Ok(Reg { reg, class }),
            None => fail(span, format!("invalid register `{name}`")),
        }
    }
}

fn whole_register(reg: HirAsmReg) -> TypeId {
    match reg {
        HirAsmReg::Reg | HirAsmReg::FixedGp(_) => TY_U64,
        HirAsmReg::Fp | HirAsmReg::FpLimit(_) | HirAsmReg::FixedFp(_) => TY_U128,
    }
}

/// The number after one of the prefixes, up to `last`.
fn numbered(name: &str, prefixes: &[&str], last: u8) -> Option<u8> {
    let digits = prefixes.iter().find_map(|p| name.strip_prefix(p))?;
    let n: u8 = digits.parse().ok()?;
    (n <= last && n.to_string() == digits).then_some(n)
}

fn aarch64_register(name: &str) -> Option<(HirAsmReg, Class)> {
    let general = |n| (HirAsmReg::FixedGp(n), Class::Explicit);
    Some(match name {
        "reg" => (HirAsmReg::Reg, Class::General),
        "vreg" => (HirAsmReg::Fp, Class::Vector),
        "vreg_low16" => (HirAsmReg::FpLimit(16), Class::Vector),
        "fp" => general(29),
        "lr" => general(30),
        _ => match numbered(name, &["x", "w"], 30) {
            Some(n) => general(n),
            None => {
                let n = numbered(name, &["v", "q", "d", "s", "h", "b"], 31)?;
                (HirAsmReg::FixedFp(n), Class::Explicit)
            }
        },
    })
}

fn x86_register(name: &str) -> Option<(HirAsmReg, Class)> {
    /// The names of the first eight registers, by number.
    const NAMES: [&[&str]; 8] = [
        &["rax", "eax", "ax", "al", "ah"],
        &["rcx", "ecx", "cx", "cl", "ch"],
        &["rdx", "edx", "dx", "dl", "dh"],
        &["rbx", "ebx", "bx", "bl", "bh"],
        &["rsp", "esp", "sp", "spl"],
        &["rbp", "ebp", "bp", "bpl"],
        &["rsi", "esi", "si", "sil"],
        &["rdi", "edi", "di", "dil"],
    ];
    Some(match name {
        "reg" | "reg_abcd" => (HirAsmReg::Reg, Class::General),
        "reg_byte" => (HirAsmReg::Reg, Class::Byte),
        "xmm_reg" => (HirAsmReg::Fp, Class::Sse("x")),
        "ymm_reg" => (HirAsmReg::Fp, Class::Sse("t")),
        "zmm_reg" => (HirAsmReg::Fp, Class::Sse("g")),
        _ => {
            if let Some(n) = NAMES.iter().position(|names| names.contains(&name)) {
                return Some((HirAsmReg::FixedGp(n as u8), Class::Explicit));
            }
            if let Some(n) = numbered(name, &["xmm", "ymm", "zmm"], 31) {
                return Some((HirAsmReg::FixedFp(n), Class::Explicit));
            }
            let n = numbered(name.trim_end_matches(['d', 'w', 'b']), &["r"], 15)?;
            let is_name = n >= 8 && name.len() <= 1 + n.to_string().len() + 1;
            return is_name.then_some((HirAsmReg::FixedGp(n), Class::Explicit));
        }
    })
}

/// The general and the vector registers that a call of a function with this ABI may change.
fn clobbers(abi: &str, target: Target, span: Span) -> Res<(u32, u32)> {
    // rax, rcx, rdx, r8-r11, and the vector registers: a callee preserves only the lower
    // 128 bits of xmm6-xmm15.
    const WIN64: (u32, u32) = (0x0f07, 0xffff);
    // These, rsi, and rdi.
    const SYSV64: (u32, u32) = (0x0fc7, 0xffff);
    // x0-x17, the link register, and the vector registers: a callee preserves only the lower
    // halves of v8-v15.
    const AAPCS64: (u32, u32) = (0x4003_ffff, u32::MAX);
    const X18: u32 = 1 << 18;
    let format = target.binary_format();
    match (target.is_aarch64(), abi) {
        // x18 belongs to the platform on Darwin and Windows.
        (true, "C" | "system" | "efiapi") => match format {
            BinaryFormat::Elf => Ok((AAPCS64.0 | X18, AAPCS64.1)),
            _ => Ok(AAPCS64),
        },
        (false, "win64" | "efiapi") => Ok(WIN64),
        (false, "C" | "system") if format == BinaryFormat::Pe => Ok(WIN64),
        (false, "C" | "system" | "sysv64") => Ok(SYSV64),
        _ => fail(span, format!("invalid ABI for `clobber_abi`: `{abi}`")),
    }
}
