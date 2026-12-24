//! Checks the operands of `core::arch::asm!`.

use alloc::boxed::Box;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::asm::Asm;
use super::super::const_eval::ConstVal;
use super::BodyChecker;

impl BodyChecker<'_> {
    pub(super) fn check_inline_asm(
        &mut self,
        a: &InlineAsmExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let asm = self.asm_operands(&a.operands)?;
        let asm = asm.inline(&a.templates, &a.clobber_abis, &a.options, span)?;
        let ty = if a.options.noreturn {
            TY_NEVER
        } else {
            TY_UNIT
        };
        let kind = HirExprKind::InlineAsm(Box::new(asm));
        Ok(HirExpr { kind, ty, span })
    }

    pub(super) fn check_naked_asm(
        &mut self,
        a: &NakedAsmExpr,
        span: Span,
    ) -> Result<HirNakedAsm, RustError> {
        let asm = self.asm_operands(&a.operands)?;
        asm.naked(&a.templates, &a.options, span)
    }

    fn asm_operands(&mut self, operands: &[AsmOperandSpec]) -> Result<Asm, RustError> {
        let mut asm = Asm::new(self.sema.config.target);
        for o in operands {
            match &o.kind {
                AsmOperandKind::In { reg, expr } => {
                    let reg = asm.register(reg, o.span)?;
                    let is_general = matches!(reg.reg, HirAsmReg::Reg | HirAsmReg::FixedGp(_));
                    let is_open = matches!(expr.kind, ExprKind::IntLit { suffix: None, .. });
                    let hint = (is_general && is_open).then_some(TY_USIZE);
                    let value = self.check_expr(expr, hint)?;
                    asm.input(&o.name, reg, value);
                }
                AsmOperandKind::Out { reg, late, expr } => {
                    let reg = asm.register(reg, o.span)?;
                    let place = expr
                        .as_ref()
                        .map(|e| self.check_expr(e, None))
                        .transpose()?;
                    asm.output(&o.name, reg, *late, place);
                }
                AsmOperandKind::InOut {
                    reg,
                    late,
                    in_expr,
                    out_expr,
                    is_split,
                } => {
                    let reg = asm.register(reg, o.span)?;
                    let value = self.check_expr(in_expr, None)?;
                    let place = match out_expr {
                        Some(e) => Some(self.check_expr(e, Some(value.ty))?),
                        None if *is_split => None,
                        None => Some(value.clone()),
                    };
                    asm.in_out(&o.name, reg, *late, value, place);
                }
                AsmOperandKind::Const(e) => {
                    let (mod_id, self_ty) = (self.mod_id, self.self_ty);
                    let value = match self.sema.eval_const_expr(e, None, mod_id, self_ty)?.0 {
                        ConstVal::Int(v) => v,
                        ConstVal::Bool(b) => i128::from(b),
                        ConstVal::Char(c) => i128::from(c),
                        _ => {
                            let msg = "a `const` operand must be an integer";
                            return Err(RustError::new(Phase::Sema, o.span, msg));
                        }
                    };
                    asm.constant(&o.name, value);
                }
                AsmOperandKind::Sym(e) => {
                    let item = self.check_expr(e, None)?.kind;
                    let link_name = match &item {
                        HirExprKind::FnRef(id) => &self.sema.fn_sigs[id.0 as usize].link_name,
                        HirExprKind::ExternFnRef(id) => {
                            &self.sema.extern_fns[id.0 as usize].link_name
                        }
                        HirExprKind::Global(id) => &self.sema.globals[id.0 as usize].link_name,
                        _ => {
                            let msg = "a `sym` operand must be a function or a static";
                            return Err(RustError::new(Phase::Sema, o.span, msg));
                        }
                    };
                    asm.symbol(&o.name, &item, link_name);
                }
                AsmOperandKind::Label(b) => {
                    let block = self.check_block(b, Some(TY_UNIT))?;
                    asm.label(&o.name, block);
                }
            }
        }
        Ok(asm)
    }
}

impl super::super::Sema {
    pub(crate) fn lower_global_asms(&mut self) {
        for item in core::mem::take(&mut self.pending_global_asms) {
            let found = if crate::rust::next() {
                self.lower_file_asm(&item)
            } else {
                BodyChecker::new_minimal(self, item.mod_id, item.file)
                    .check_naked_asm(&item.asm, item.span)
            };
            match found {
                Ok(asm) => self.file_asm.push(asm),
                Err(e) => {
                    let path = &self.files[item.file.0 as usize].path;
                    self.errors.push(e.or_at(item.span).or_in(path));
                }
            }
        }
    }
}
