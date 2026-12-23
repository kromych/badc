//! Inline assembly: the output types of Zig's `zirAsm`, and the register
//! classes of the operand rules the C frontend applies.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::AsmConstraint;
use crate::zig::ast::{AsmExpr, ContainerLayout, PtrSize};
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::{TypeId, TypeKind};

use super::FnAnalyzer;

impl FnAnalyzer<'_> {
    pub(super) fn check_asm(&mut self, asm: &AsmExpr, span: Span) -> HirExpr {
        if asm.outputs.is_empty() && !asm.is_volatile {
            self.sema.err(
                self.file,
                span,
                "assembly expression with no output must be marked volatile",
            );
        }
        let env = self.current_comptime_env();
        let template = self
            .sema
            .eval_comptime_expr(self.file, self.cid, &env, asm.template, None)
            .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
            .unwrap_or_default();
        let mut outputs = Vec::with_capacity(asm.outputs.len());
        let mut classes = Vec::with_capacity(asm.outputs.len());
        let mut ret_output = None;
        let mut ret_ty = TypeId::VOID;
        for (idx, out) in asm.outputs.iter().enumerate() {
            let (target, ty, op_span) = if let Some(ty_expr) = out.ret_ty {
                let ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, &env, ty_expr)
                    .unwrap_or(TypeId::USIZE);
                ret_output = Some(outputs.len());
                ret_ty = ty;
                (None, ty, self.expr_span(ty_expr))
            } else if let Some(tgt_expr) = out.target {
                let target = self.check_expr(tgt_expr, None);
                if self.place_is_const(&target) {
                    let msg = alloc::format!("asm cannot output to const `{}`", out.name);
                    self.sema.err(self.file, target.span, &msg);
                }
                let (ty, op_span) = (target.ty, target.span);
                (Some(target), ty, op_span)
            } else {
                continue;
            };
            self.check_asm_output_type(ty, op_span);
            let class = self.check_asm_operand(&out.constraint, true, idx, &classes, ty, op_span);
            classes.push(class);
            outputs.push(HirAsmOutput {
                name: out.name.clone(),
                constraint: out.constraint.clone(),
                target,
                ty,
            });
        }
        let mut inputs = Vec::with_capacity(asm.inputs.len());
        for inp in &asm.inputs {
            let mut expr = self.check_expr(inp.expr, None);
            match self.sema.types.get(expr.ty) {
                TypeKind::ComptimeInt => expr = self.coerce_hir(expr, TypeId::USIZE),
                TypeKind::ComptimeFloat => expr = self.coerce_hir(expr, TypeId::F64),
                _ => {}
            }
            let n = classes.len();
            self.check_asm_operand(&inp.constraint, false, n, &classes, expr.ty, expr.span);
            inputs.push(HirAsmInput {
                name: inp.name.clone(),
                constraint: inp.constraint.clone(),
                expr,
            });
        }
        HirExpr {
            kind: HirExprKind::Asm {
                template,
                outputs,
                inputs,
                clobbers: asm.clobbers.clone(),
                ret_output,
                volatile: asm.is_volatile,
            },
            ty: ret_ty,
            span,
        }
    }

    /// Reports an output of type `ty`, which `zirAsm` refuses, with its notes.
    fn check_asm_output_type(&mut self, ty: TypeId, span: Span) {
        let types = &self.sema.types;
        let note = |n: &str| Some(vec![String::from(n)]);
        let notes = match types.get(ty) {
            TypeKind::Int { .. }
            | TypeKind::Float { .. }
            | TypeKind::Bool
            | TypeKind::Vector(_) => None,
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                note("consider separate outputs for `ptr` and `len`")
            }
            TypeKind::Pointer(_) => None,
            TypeKind::Optional(c) => match types.get(*c) {
                TypeKind::Pointer(p) if p.size != PtrSize::Slice && !p.is_allowzero => None,
                _ => Some(Vec::new()),
            },
            TypeKind::Enum(e) if !e.tag_explicit => Some(vec![
                String::from("integer tag type of enum is inferred"),
                String::from("consider explicitly specifying the integer tag type"),
            ]),
            TypeKind::Enum(_) => None,
            TypeKind::Struct(s) if s.layout != ContainerLayout::Packed => {
                note("struct types cannot be passed to inline assembly")
            }
            TypeKind::Union(u) if u.layout != ContainerLayout::Packed => {
                note("union types cannot be passed to inline assembly")
            }
            TypeKind::Struct(_) | TypeKind::Union(_) => None,
            TypeKind::Array(_) => note("array types cannot be passed to inline assembly"),
            _ => Some(Vec::new()),
        };
        if let Some(notes) = notes {
            let msg = alloc::format!(
                "invalid inline assembly output type `{}`",
                types.type_name(ty)
            );
            let notes = notes.into_iter().map(|n| (span, n)).collect();
            self.sema.err_with_notes(self.file, span, &msg, notes);
        }
    }

    /// The class of an operand with constraint `cstr` and type `ty`, after
    /// reporting a constraint the frontend does not take or a type its class
    /// cannot hold. `classes` are those of the outputs before it.
    fn check_asm_operand(
        &mut self,
        cstr: &str,
        is_output: bool,
        n_outputs: usize,
        classes: &[AsmConstraint],
        ty: TypeId,
        span: Span,
    ) -> AsmConstraint {
        let target = self.sema.config.target;
        let class = match crate::zig::asm::constraint_class(target, cstr, is_output, n_outputs) {
            Ok(c) => c,
            Err(msg) => {
                self.sema.err(self.file, span, &msg);
                return AsmConstraint::Reg;
            }
        };
        let held = match class {
            AsmConstraint::Match(n) => classes.get(n as usize).copied().unwrap_or(class),
            c => c,
        };
        self.sema.ensure_type_laid_out(ty);
        let op = crate::zig::asm::operand_type(&self.sema.types, ty);
        if let Err((_, msg)) = crate::badc_codegen::asm::asm_operand_width(target, cstr, held, op) {
            self.sema.err(self.file, span, &msg);
        }
        class
    }
}
