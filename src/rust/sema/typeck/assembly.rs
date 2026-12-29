//! The operands of inline assembly (Reference, `asm.register-operands`).

use alloc::format;
use alloc::vec::Vec;

use super::body::*;
use super::defs::*;
use super::repr::Size;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::sema::registers::{self, Held, Register};
use crate::rust::span::Span;
use crate::rust::target_features::TargetFeatures;

/// A value in a register before or after the code.
pub(super) struct InRegister {
    register: Register,
    ty: Ty,
    span: Span,
    /// The code reads it.
    is_input: bool,
    /// The type of another value that the register has before the code.
    before: Option<Ty>,
}

/// A register that an operand names.
struct Named<'e> {
    name: &'e str,
    register: Register,
    /// Whether it has a value while the code still reads its inputs, and after the code.
    times: [bool; 2],
}

/// When an operand needs its register.
#[derive(Clone, Copy)]
enum Role {
    In,
    Out { is_late: bool, is_discarded: bool },
    InOut,
}

impl Role {
    fn times(self) -> [bool; 2] {
        match self {
            Self::In => [true, false],
            Self::Out { is_late, .. } => [!is_late, true],
            Self::InOut => [true, true],
        }
    }
}

impl Checker<'_> {
    /// Checks the operands of an `asm!`. The result says whether the end of a label is reached.
    pub(super) fn asm_operands(
        &mut self,
        operands: &[AsmOperandSpec],
        template: &[AsmPiece],
    ) -> Res<bool> {
        let mut reaches_end = false;
        let mut named = Vec::new();
        self.asm_modifiers(operands, template)?;
        for o in operands {
            self.cx.span = o.span;
            match &o.kind {
                AsmOperandKind::In { reg, expr } => {
                    let register = self.asm_register(reg, Role::In, &mut named)?;
                    self.asm_input(expr, register)?;
                }
                AsmOperandKind::Out { reg, late, expr } => {
                    let role = Role::Out {
                        is_late: *late,
                        is_discarded: expr.is_none(),
                    };
                    let register = self.asm_register(reg, role, &mut named)?;
                    if let Some(e) = expr {
                        self.asm_place(e, register, None)?;
                    }
                }
                AsmOperandKind::InOut {
                    reg,
                    in_expr,
                    output,
                    ..
                } => {
                    let register = self.asm_register(reg, Role::InOut, &mut named)?;
                    match output {
                        AsmOutput::Same => self.asm_place(in_expr, register, None)?,
                        AsmOutput::Discarded => _ = self.asm_input(in_expr, register)?,
                        AsmOutput::Place(e) => {
                            let before = self.asm_input(in_expr, register)?;
                            self.asm_place(e, register, Some(before))?;
                        }
                    }
                }
                AsmOperandKind::Const(e) => {
                    self.names.push(InScope::Barrier);
                    self.expr(e, Expect::None)?;
                    self.names.pop();
                }
                AsmOperandKind::Sym(e) => {
                    self.expr(e, Expect::None)?;
                    let value = self.out.values.get(&expr_key(e));
                    if !matches!(value, Some(Value::Fn(..) | Value::Static(_))) {
                        return self.err("a `sym` operand must be a function or a static");
                    }
                }
                AsmOperandKind::Label(b) => {
                    let diverges = self.diverges;
                    let ty = self.block(b, Expect::Has(self.sema.tys.unit))?;
                    reaches_end |= ty != self.sema.tys.never;
                    self.diverges = diverges;
                }
            }
        }
        Ok(reaches_end)
    }

    /// Whether the registers have the names that the modifiers in the template ask for.
    fn asm_modifiers(&mut self, operands: &[AsmOperandSpec], template: &[AsmPiece]) -> Res<()> {
        let target = self.sema.config.target;
        for piece in template {
            let AsmPiece::Operand {
                index,
                modifier: modifier @ Some(name),
                span,
            } = piece
            else {
                continue;
            };
            let Some(Ok(register)) =
                (operands[*index].kind.reg()).map(|reg| registers::find(target, reg))
            else {
                continue;
            };
            if register.class.modifier(*modifier, target).is_none() {
                self.cx.span = *span;
                let message = "for this register class";
                return self.err(format!("invalid asm template modifier `{name}` {message}"));
            }
        }
        Ok(())
    }

    /// The register or the class for an operand. `others` are the registers of those before it.
    fn asm_register<'e>(
        &mut self,
        reg: &'e AsmReg,
        role: Role,
        others: &mut Vec<Named<'e>>,
    ) -> Res<Register> {
        let target = self.sema.config.target;
        let register = match registers::find(target, reg) {
            Ok(register) => register,
            Err(message) => return self.err(message),
        };
        let is_discarded = matches!(role, Role::Out { is_discarded, .. } if is_discarded);
        // Code can overwrite any register.
        if !is_discarded || register.number.is_none() {
            let own = self.own_features();
            let all = &self.sema.config.features;
            let has = |f: &str| own.has(f) || all.contains(f);
            let why = register.class.unusable(target, has);
            if let Some(message) = why {
                return self.err(message);
            }
        }
        let AsmReg::Named(name) = reg else {
            return Ok(register);
        };
        let times = role.times();
        let mut same = others.iter().filter(|o| o.register.overlaps(register));
        let is_shared = |o: &&Named<'_>| o.times.iter().zip(times).any(|(&a, b)| a && b);
        if let Some(other) = same.find(is_shared) {
            let other = other.name;
            return self.err(format!(
                "register `{name}` conflicts with register `{other}`"
            ));
        }
        others.push(Named {
            name,
            register,
            times,
        });
        Ok(register)
    }

    /// The target features that the function enables.
    fn own_features(&mut self) -> TargetFeatures {
        let def = self.item.as_ref().map(|(def, _)| *def);
        let around = def.and_then(|def| self.sema.def_info(def).ok());
        around.map_or_else(TargetFeatures::default, |f| f.sig.features.clone())
    }

    /// The place that a register is for. `before` is the type of its input, if that is another
    /// expression.
    fn asm_place(&mut self, e: &Expr, register: Register, before: Option<Ty>) -> Res<()> {
        let ty = self.expr(e, Expect::None)?;
        self.registers.push(InRegister {
            register,
            ty,
            span: e.span,
            is_input: false,
            before,
        });
        Ok(())
    }

    /// The type of the value for a register. References and function items are passed as pointers.
    fn asm_input(&mut self, e: &Expr, register: Register) -> Res<Ty> {
        let ty = self.expr(e, Expect::None)?;
        self.cx.span = e.span;
        let ty = self.known(ty)?;
        let to = match self.kind(ty) {
            TyKind::Ref(mutable, t) => Some(self.sema.tys.mk(TyKind::Ptr(mutable, t))),
            _ => self.fn_ptr_of(ty),
        };
        if let Some(to) = to {
            self.coerce_expr(e, ty, to)?;
        }
        let ty = to.unwrap_or(ty);
        self.registers.push(InRegister {
            register,
            ty,
            span: e.span,
            is_input: true,
            before: None,
        });
        Ok(ty)
    }

    /// Whether the values of registers have types that fit there. Later statements can determine
    /// the types.
    pub(super) fn check_registers(&mut self) -> Res<()> {
        for value in core::mem::take(&mut self.registers) {
            self.cx.span = value.span;
            let ty = self.known(value.ty)?;
            // An input without a value ends the code before the assembly.
            if value.is_input && ty == self.sema.tys.never {
                continue;
            }
            let held = self.held(ty)?;
            if let Some(before) = value.before {
                let before = self.known(before)?;
                let is_same = match self.held(before)? {
                    // Integers and pointers can take the place of each other.
                    Some(Held::Vector(_)) | None => before == ty,
                    before => before == held,
                };
                if !is_same && before != self.sema.tys.never {
                    return self.err("incompatible types for asm inout argument");
                }
            }
            let Some(held) = held else {
                continue;
            };
            let (shown, target) = (self.show(ty), self.sema.config.target);
            let class = value.register.class;
            let own = self.own_features();
            let all = &self.sema.config.features;
            let has = |f: &str| own.has(f) || all.contains(f);
            let why = class.refuses(held, &shown, target, has);
            if let Some(message) = why {
                return self.err(message);
            }
        }
        Ok(())
    }

    /// What a register has for a value of the type, if its size does not depend on parameters.
    fn held(&mut self, ty: Ty) -> Res<Option<Held>> {
        let make = match self.kind(ty) {
            TyKind::Error => return Ok(None),
            TyKind::Int(_) | TyKind::FnPtr(_) => Held::Int,
            TyKind::Float(_) => Held::Float,
            TyKind::Ptr(_, t) if self.cx.is_unsized(t) => {
                let ty = self.show(ty);
                let message = "cannot use value of unsized pointer type";
                return self.err(format!("{message} `{ty}` for inline assembly"));
            }
            TyKind::Ptr(..) => Held::Int,
            TyKind::Adt(id, args) if Some(id) == self.cx.lang.maybe_uninit => {
                return args[0].ty().map_or(Ok(None), |t| self.held(t));
            }
            TyKind::Adt(id, _) if self.sema.adt_decl(id)?.repr.is_simd => Held::Vector,
            _ => {
                let ty = self.show(ty);
                let message = format!("cannot use value of type `{ty}` for inline assembly");
                return self.err(message);
            }
        };
        Ok(match self.cx.size(ty) {
            Size::Is(bytes) => Some(make(bytes)),
            _ => None,
        })
    }
}
