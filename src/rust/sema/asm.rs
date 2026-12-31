//! The operands and the template of `core::arch::asm!`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::registers::{Class, Register};
use super::{FnId, GlobalId};
use crate::badc_codegen::{BinaryFormat, Target};
use crate::rust::ast::{AsmOptions, AsmPiece};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::{TY_U64, TY_U128, TypeId};

type Res<T> = Result<T, RustError>;

fn fail<T>(span: Span, msg: impl Into<String>) -> Res<T> {
    Err(RustError::new(Phase::Sema, span, msg.into()))
}

/// Where an operand is.
#[derive(Clone, Copy)]
pub(super) struct Reg {
    reg: HirAsmReg,
    class: Class,
    /// The mask register of x86-64 with this number, for a value of this many bytes. The operand
    /// is in a general register, from and to which the code moves it.
    mask: Option<(u8, u64)>,
}

/// What a placeholder stands for.
enum Arg {
    /// The operand of this number among the outputs.
    Output(usize, Reg),
    /// The operand of this number among the inputs, which follow the outputs.
    Input(usize, Reg),
    Text(String),
    Label(usize),
    /// A register that the code overwrites and in which nothing is.
    Clobber,
}

/// The operands of one macro call, in the order of the source.
pub(super) struct Asm {
    target: Target,
    args: Vec<Arg>,
    /// The mask registers in use, a bit for each. The code cannot use k0 as a mask.
    masks: u8,
    outputs: Vec<HirAsmOperand>,
    inputs: Vec<HirAsmOperand>,
    labels: Vec<HirBlock>,
    sym_fns: Vec<FnId>,
    sym_globals: Vec<GlobalId>,
}

impl Asm {
    /// `registers` are those that the operands name.
    pub fn new(target: Target, registers: impl Iterator<Item = Register>) -> Self {
        let named = registers.filter(|r| r.class == Class::Kreg);
        let masks = named.filter_map(|r| r.number).fold(1, |m, n| m | 1 << n);
        Self {
            target,
            args: Vec::new(),
            masks,
            outputs: Vec::new(),
            inputs: Vec::new(),
            labels: Vec::new(),
            sym_fns: Vec::new(),
            sym_globals: Vec::new(),
        }
    }

    pub fn input(&mut self, reg: Reg, expr: HirExpr) {
        self.args.push(Arg::Input(self.inputs.len(), reg));
        let reg = reg.reg;
        self.inputs.push(HirAsmOperand::In { reg, expr });
    }

    /// An output that is written to `place`, or a register that the code only overwrites.
    pub fn output(&mut self, reg: Reg, late: bool, place: Option<HirExpr>) {
        self.args.push(Arg::Output(self.outputs.len(), reg));
        let reg = reg.reg;
        let ty = place.as_ref().map_or(whole_register(reg), |p| p.ty);
        self.outputs.push(HirAsmOperand::Out {
            reg,
            late,
            place,
            ty,
        });
    }

    pub fn in_out(&mut self, reg: Reg, late: bool, in_expr: HirExpr, out_place: Option<HirExpr>) {
        self.args.push(Arg::Output(self.outputs.len(), reg));
        let ty = out_place.as_ref().map_or(in_expr.ty, |p| p.ty);
        self.outputs.push(HirAsmOperand::InOut {
            reg: reg.reg,
            late,
            in_expr,
            out_place,
            ty,
        });
    }

    pub fn clobber(&mut self) {
        self.args.push(Arg::Clobber);
    }

    pub fn constant(&mut self, value: i128) {
        self.args.push(Arg::Text(value.to_string()));
    }

    pub fn label(&mut self, block: HirBlock) {
        self.args.push(Arg::Label(self.labels.len()));
        self.labels.push(block);
    }

    /// A function or static with the symbol `link_name`.
    pub fn symbol(&mut self, item: &HirExprKind, link_name: &str) {
        match item {
            HirExprKind::FnRef(id) => self.sym_fns.push(*id),
            HirExprKind::Global(id) => self.sym_globals.push(*id),
            _ => {}
        }
        let format = self.target.binary_format();
        let text = crate::badc_codegen::asm::asm_symbol_spelling(format, link_name).into_owned();
        self.args.push(Arg::Text(text));
    }

    pub fn inline(
        self,
        template: &[AsmPiece],
        clobber_abis: &[String],
        options: &AsmOptions,
        span: Span,
    ) -> Res<HirInlineAsm> {
        let template = self.template(template, options)?;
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
    pub fn naked(
        self,
        template: &[AsmPiece],
        options: &AsmOptions,
        span: Span,
    ) -> Res<HirNakedAsm> {
        if !self.is_basic() {
            return fail(span, "only `const` and `sym` operands are allowed here");
        }
        Ok(HirNakedAsm {
            template: self.template(template, options)?,
            sym_fns: self.sym_fns,
            sym_globals: self.sym_globals,
        })
    }

    fn is_basic(&self) -> bool {
        self.outputs.is_empty() && self.inputs.is_empty() && self.labels.is_empty()
    }

    /// The template in the syntax of the assembler, which refers to operands by `%` and numbers.
    fn template(&self, template: &[AsmPiece], options: &AsmOptions) -> Res<String> {
        let is_intel = !self.target.is_aarch64() && !options.att_syntax;
        let percent = if self.is_basic() { "%" } else { "%%" };
        let (mut code, after) = self.mask_moves(is_intel);
        for piece in template {
            match piece {
                AsmPiece::Text(text) => code += &text.replace('%', percent),
                AsmPiece::Operand {
                    index,
                    modifier,
                    span,
                } => code += &self.placeholder(*index, *modifier, is_intel, *span)?,
            }
        }
        if !after.is_empty() {
            code.push('\n');
            code += &after;
        }
        if is_intel && !code.trim().is_empty() {
            code.insert_str(0, ".intel_syntax noprefix\n");
        }
        Ok(code)
    }

    /// The moves between the mask registers and the general registers that have the operands,
    /// before and after the code.
    fn mask_moves(&self, is_intel: bool) -> (String, String) {
        let (mut before, mut after) = (String::new(), String::new());
        for arg in &self.args {
            let (operand, reg, is_read, is_written) = match *arg {
                Arg::Input(i, reg) => (self.outputs.len() + i, reg, true, false),
                Arg::Output(i, reg) => {
                    let is_read = matches!(self.outputs[i], HirAsmOperand::InOut { .. });
                    (i, reg, is_read, true)
                }
                _ => continue,
            };
            let Some((number, bytes)) = reg.mask else {
                continue;
            };
            let (name, modifier) = match bytes {
                8 => ("kmovq", 'q'),
                4 => ("kmovd", 'k'),
                _ => ("kmovw", 'k'),
            };
            let general = format!("%{modifier}{operand}");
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

    /// The text for the operand with the number `index`.
    fn placeholder(
        &self,
        index: usize,
        modifier: Option<char>,
        is_intel: bool,
        span: Span,
    ) -> Res<String> {
        let (number, reg) = match &self.args[index] {
            Arg::Output(i, reg) => (*i, reg),
            Arg::Input(i, reg) => (self.outputs.len() + i, reg),
            Arg::Text(text) => return Ok(text.clone()),
            Arg::Label(i) => return Ok(format!("%l{i}")),
            Arg::Clobber => return fail(span, "the register has no value"),
        };
        let Some(modifier) = reg.class.modifier(modifier, self.target) else {
            return fail(
                span,
                "invalid asm template modifier for this register class",
            );
        };
        Ok(match reg.mask {
            Some((mask, _)) => format!("{}k{mask}", if is_intel { "" } else { "%%" }),
            None => format!("%{modifier}{number}"),
        })
    }

    /// Any register of the class for an operand of `bytes` bytes.
    pub fn any(&mut self, class: Class, bytes: u64, span: Span) -> Res<Reg> {
        let number = None;
        let reg = self.place(Register { class, number }, Some(bytes), span)?;
        reg.map_or_else(|| fail(span, "the registers hold no values"), Ok)
    }

    /// Where an operand of `bytes` bytes is, or one without a value. A register in which the
    /// compiler has nothing needs no place if the code only overwrites it.
    pub fn place(
        &mut self,
        register: Register,
        bytes: Option<u64>,
        span: Span,
    ) -> Res<Option<Reg>> {
        let general = match register.number {
            Some(n) => HirAsmReg::FixedGp(n),
            None if register.class == Class::RegAbcd => HirAsmReg::Abcd,
            None => HirAsmReg::Reg,
        };
        let vector = match register.number {
            Some(n) => HirAsmReg::FixedFp(n),
            None if register.class == Class::VregLow16 => HirAsmReg::FpLimit(16),
            None => HirAsmReg::Fp,
        };
        let (reg, mask) = match register.class {
            Class::Reg | Class::RegAbcd | Class::RegByte => (general, None),
            Class::Xmm | Class::Ymm | Class::Zmm | Class::Vreg | Class::VregLow16 => (vector, None),
            Class::Kreg if bytes.is_none() && register.number.is_some() => return Ok(None),
            Class::Kreg => {
                let free = self.masks.trailing_ones() as u8;
                let number = register.number.unwrap_or(free);
                if number > 7 {
                    return fail(span, "more operands than mask registers");
                }
                self.masks |= 1 << number;
                (HirAsmReg::Reg, Some((number, bytes.unwrap_or(2))))
            }
            Class::Clobbers(_) => return Ok(None),
        };
        let class = register.class;
        Ok(Some(Reg { reg, class, mask }))
    }
}

fn whole_register(reg: HirAsmReg) -> TypeId {
    match reg {
        HirAsmReg::Reg | HirAsmReg::Abcd | HirAsmReg::FixedGp(_) => TY_U64,
        HirAsmReg::Fp | HirAsmReg::FpLimit(_) | HirAsmReg::FixedFp(_) => TY_U128,
    }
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
