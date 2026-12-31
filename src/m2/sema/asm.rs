//! GNU Modula-2's ASM statement, whose operands follow GCC's extended asm
//! as C's `asm` statement does: the constraint classes, operand types and
//! clobbers are the rules `crate::badc_codegen::asm` states for every frontend.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Sema;
use crate::badc_codegen::asm as rules;
use crate::badc_codegen::ir::{AsmBlock, AsmConstraint, AsmOperand, AsmSeg};
use crate::m2::ast::{AsmStmt, CompilationUnit, ExprKind};
use crate::m2::diag::ErrorKind;
use crate::m2::hir::{AsmCode, TypedAsmArg, TypedExprKind, TypedStmtKind};
use crate::m2::span::Span;
use crate::m2::types::{M2TypeId, M2TypeKind};

impl Sema {
    /// Classify the operands for the target and check each against its
    /// constraint: an output or a memory operand is a variable designator,
    /// and a register or immediate operand a scalar.
    pub(super) fn check_asm_stmt(
        &mut self,
        unit: &CompilationUnit,
        asm: &AsmStmt,
        span: Span,
    ) -> Option<TypedStmtKind> {
        if !cfg!(feature = "inline-asm") {
            self.error(ErrorKind::Semantic, span, rules::NO_INLINE_ASM);
            return None;
        }
        let target = self.target;
        if target.is_wasm() {
            let empty_tpl = asm.template.value.trim().is_empty();
            if !empty_tpl || !asm.outputs.is_empty() || !asm.inputs.is_empty() {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "inline assembly is not supported on WebAssembly targets",
                );
                return None;
            }
        }
        let is_x86 = !target.is_aarch64();
        let mut operands: Vec<AsmOperand> = Vec::new();
        let mut names: Vec<Option<String>> = Vec::new();
        let mut args = Vec::new();
        let outputs = asm.outputs.iter().map(|e| (true, e));
        for (is_output, el) in outputs.chain(asm.inputs.iter().map(|e| (false, e))) {
            if let Some(n) = &el.name
                && names.iter().flatten().any(|m| *m == n.name)
            {
                let text = format!("inline asm: duplicate operand name `{}`", n.name);
                self.error(ErrorKind::Semantic, n.span, text);
                return None;
            }
            let cstr = el.constraint.value.as_str();
            let n_outputs = if is_output {
                operands.len()
            } else {
                asm.outputs.len()
            };
            let Some((constraint, is_rw)) =
                rules::parse_asm_constraint(cstr, is_output, n_outputs, is_x86)
            else {
                let text = rules::asm_constraint_error(cstr, is_output, n_outputs);
                self.error(ErrorKind::Semantic, el.constraint.span, text);
                return None;
            };
            let class = rules::asm_constraint_class(&operands, constraint);
            let in_memory = matches!(constraint, AsmConstraint::Mem | AsmConstraint::MemBase);
            let expr = unit.expr(el.expr);
            let arg = if is_output || in_memory {
                let ExprKind::Designator(d) = &expr.kind else {
                    let what = if is_output {
                        "an output"
                    } else {
                        "a memory operand"
                    };
                    let text = format!("inline asm: {what} must be a variable designator");
                    self.error(ErrorKind::Semantic, expr.span, text);
                    return None;
                };
                let lv = self.check_lvalue(unit, d)?;
                if lv.packed().is_some() {
                    self.error(
                        ErrorKind::Type,
                        expr.span,
                        "cannot take the address of a bit-packed field",
                    );
                    return None;
                }
                TypedAsmArg::Address(lv)
            } else {
                let value = self.check_expr(unit, el.expr, None);
                // A floating register operand without a declared type
                // takes REAL, as a C double does.
                TypedAsmArg::Value(if value.ty == self.types.ty_real_lit {
                    self.coerce(value, self.types.ty_real)
                } else {
                    value
                })
            };
            let ty = match &arg {
                TypedAsmArg::Address(lv) => lv.ty,
                TypedAsmArg::Value(e) => e.ty,
            };
            if ty == self.types.ty_error {
                return None;
            }
            let scalar = self.asm_scalar(ty);
            if !(scalar || in_memory) {
                let text = format!(
                    "inline asm: a `{cstr}` operand is a scalar; an array or a record takes a \
                     memory constraint"
                );
                self.error(ErrorKind::Type, expr.span, text);
                return None;
            }
            let resolved = self.types.resolve_opaque(ty);
            let op_ty = rules::AsmOperandType {
                size: self.types.get(resolved).size,
                floating: self.types.is_real(resolved),
                scalar,
                vector: false,
            };
            let (width, scalar_fp) = match rules::asm_operand_width(target, cstr, class, op_ty) {
                Ok(w) => w,
                Err((_, text)) => {
                    self.error(ErrorKind::Type, expr.span, text);
                    return None;
                }
            };
            if constraint == AsmConstraint::Imm {
                let value = match &arg {
                    TypedAsmArg::Value(e) => match e.kind {
                        TypedExprKind::Int(v) => i64::try_from(v).ok(),
                        TypedExprKind::Char(c) => Some(i64::from(c)),
                        TypedExprKind::Bool(b) => Some(i64::from(b)),
                        _ => None,
                    },
                    TypedAsmArg::Address(_) => None,
                };
                if let Err(text) = rules::check_asm_immediate(cstr, is_x86, value) {
                    self.error(ErrorKind::Type, expr.span, text);
                    return None;
                }
            }
            operands.push(AsmOperand {
                constraint,
                is_output,
                is_rw,
                width,
                seg: AsmSeg::None,
                static_arg: false,
                value: scalar_fp && !is_output,
                volatile_object: false,
                early_clobber: rules::asm_early_clobber(cstr),
                regs: rules::asm_register_mask(target, constraint, cstr),
            });
            names.push(el.name.as_ref().map(|n| n.name.clone()));
            args.push(arg);
        }
        let mut clobbers = rules::AsmClobbers::default();
        for c in &asm.clobbers {
            if let Err(text) = clobbers.add(target, &c.value) {
                self.error(ErrorKind::Semantic, c.span, text);
                return None;
            }
        }
        if let Err(text) = rules::check_fixed_outputs(&operands) {
            self.error(ErrorKind::Semantic, span, text);
            return None;
        }
        let mut template = asm.template.value.clone().into_bytes();
        if names.iter().any(Option::is_some) {
            match rules::rewrite_named_operand_refs(&template, &names) {
                Ok(t) => template = t,
                Err(text) => {
                    self.error(ErrorKind::Semantic, asm.template.span, text);
                    return None;
                }
            }
        }
        let block = AsmBlock {
            template,
            clobber_regs: clobbers.regs | rules::fixed_operand_registers(&operands),
            operands,
            clobber_fp_regs: clobbers.fp_regs,
            late_clobbers: (0, 0),
            clobber_memory: clobbers.memory,
            basic: asm.basic,
            volatile: true,
        };
        Some(TypedStmtKind::Asm {
            code: AsmCode(Box::new(block)),
            args,
        })
    }

    /// A type a register holds: an ordinal, a real, a pointer, a procedure,
    /// a machine word or a set of at most 64 elements.
    fn asm_scalar(&self, ty: M2TypeId) -> bool {
        matches!(
            self.types.get(self.types.base_type(ty)).kind,
            M2TypeKind::Boolean
                | M2TypeKind::Char
                | M2TypeKind::Int { .. }
                | M2TypeKind::IntLit
                | M2TypeKind::Enum { .. }
                | M2TypeKind::Real(_)
                | M2TypeKind::RealLit
                | M2TypeKind::Address
                | M2TypeKind::Nil
                | M2TypeKind::Word
                | M2TypeKind::Byte
                | M2TypeKind::Pointer { .. }
                | M2TypeKind::Opaque { .. }
                | M2TypeKind::Procedure(_)
                | M2TypeKind::Set { words: ..=1, .. }
        )
    }
}
