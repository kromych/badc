//! Atomic operations use the same operands and orders in both evaluation modes.

use alloc::boxed::Box;
use alloc::format;

use super::comptime_val::*;
use super::eval::{EvalFlow, EvalFrame};
use super::options::{self, AtomicOrder};
use super::{EvalSite, Sema};
use crate::zig::ast::{BinaryOp, ExprId, UnaryOp};
use crate::zig::hir::HirAtomicRmwOp;
use crate::zig::span::Span;
use crate::zig::types::{FileId, TypeId, TypeKind};

#[derive(Clone, Copy)]
pub(super) enum Atomic {
    Load,
    Store,
    Rmw(HirAtomicRmwOp),
    Cmpxchg,
}

impl Sema {
    pub(super) fn atomic_pointer(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        ty: TypeId,
        ptr: TypeId,
    ) -> Option<TypeId> {
        let data = match self.types.get(ty) {
            TypeKind::Int { .. } | TypeKind::Enum(_) | TypeKind::Bool => "integer",
            TypeKind::Struct(_) if self.types.is_packed(ty) => "integer",
            TypeKind::Float { .. } if !name.starts_with("cmpxchg") => "float",
            TypeKind::Pointer(p) if p.size != crate::zig::ast::PtrSize::Slice => "pointer",
            TypeKind::Optional(_) if !self.types.is_aggregate(ty) => "pointer",
            _ => {
                let found = self.types.type_name(ty);
                self.err(
                    file,
                    span,
                    format!("invalid atomic operand type `{found}` for @{name}"),
                );
                return None;
            }
        };
        let bits = self.types.bit_size_of(ty);
        if bits > 128 {
            self.err(
                file,
                span,
                format!("expected 128-bit {data} type or smaller, found {bits}-bit {data} type"),
            );
            return None;
        }
        let one = self.types.intern_one_ptr(ty, name == "atomicLoad");
        let (TypeKind::Pointer(src), TypeKind::Pointer(dst)) =
            (self.types.get(ptr), self.types.get(one))
        else {
            return Some(one);
        };
        let mut dst = dst.clone();
        dst.is_allowzero = src.is_allowzero;
        dst.is_volatile = src.is_volatile;
        Some(self.types.intern_ptr(dst))
    }

    pub(super) fn atomic_op(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        ty: TypeId,
        runtime: bool,
    ) -> Option<Atomic> {
        let EvalSite { file, cid, .. } = site;
        match name {
            "atomicLoad" => return Some(Atomic::Load),
            "atomicStore" => return Some(Atomic::Store),
            "cmpxchgWeak" | "cmpxchgStrong" => return Some(Atomic::Cmpxchg),
            "atomicRmw" => {}
            _ => return None,
        }
        let cv = self
            .builtin_option((file, cid), frame, args[2], options::ATOMIC_RMW_OP, runtime)
            .known()?;
        let span = self.files[file.0 as usize].ast.expr(args[2]).span;
        let op = self.atomic_rmw_op(file, span, &cv)?;
        let only = match self.types.get(ty) {
            TypeKind::Enum(_) if op != HirAtomicRmwOp::Xchg => Some("enum only allowed with .Xchg"),
            TypeKind::Bool if op != HirAtomicRmwOp::Xchg => Some("bool only allowed with .Xchg"),
            TypeKind::Float { .. }
                if matches!(
                    op,
                    HirAtomicRmwOp::And
                        | HirAtomicRmwOp::Nand
                        | HirAtomicRmwOp::Or
                        | HirAtomicRmwOp::Xor
                ) =>
            {
                Some("float only allowed with .Xchg, .Add, .Sub, .Max, and .Min")
            }
            _ => None,
        };
        if let Some(rule) = only {
            self.err(file, span, format!("@atomicRmw with {rule}"));
            return None;
        }
        Some(Atomic::Rmw(op))
    }

    pub(super) fn atomic_orders(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        op: Atomic,
        args: &[ExprId],
        runtime: bool,
    ) -> Option<()> {
        use AtomicOrder::*;
        let EvalSite { file, cid, .. } = site;
        let mut order = |i: usize| {
            let span = self.files[file.0 as usize].ast.expr(args[i]).span;
            let cv = self
                .builtin_option((file, cid), frame, args[i], options::ATOMIC_ORDER, runtime)
                .known()?;
            Some((span, self.atomic_order(file, span, &cv)?))
        };
        let (at, msg) = match op {
            Atomic::Load => match order(2)? {
                (s, Release | AcqRel) => (
                    s,
                    "@atomicLoad atomic ordering must not be release or acq_rel",
                ),
                _ => return Some(()),
            },
            Atomic::Store => match order(3)? {
                (s, Acquire | AcqRel) => (
                    s,
                    "@atomicStore atomic ordering must not be acquire or acq_rel",
                ),
                _ => return Some(()),
            },
            Atomic::Rmw(_) => match order(4)? {
                (s, Unordered) => (s, "@atomicRmw atomic ordering must not be unordered"),
                _ => return Some(()),
            },
            Atomic::Cmpxchg => {
                let ((success, s), (failure, f)) = (order(4)?, order(5)?);
                if s < Monotonic {
                    (
                        success,
                        "success atomic ordering must be monotonic or stricter",
                    )
                } else if f < Monotonic {
                    (
                        failure,
                        "failure atomic ordering must be monotonic or stricter",
                    )
                } else if f > s {
                    (
                        failure,
                        "failure atomic ordering must be no stricter than success",
                    )
                } else if matches!(f, Release | AcqRel) {
                    (
                        failure,
                        "failure atomic ordering must not be release or acq_rel",
                    )
                } else {
                    return Some(());
                }
            }
        };
        self.err(file, at, msg);
        None
    }

    pub(super) fn eval_atomic(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, .. } = site;
        let ty = self.arg_type(file, cid, frame, args[0])?;
        self.ensure_type_laid_out(ty);
        let ptr = self.arg_val(file, cid, frame, args[1], None)?;
        self.eval_atomic_pointer(site, frame, name, args, ty, ptr)
    }

    /// Fold using the checked pointer, without visiting its syntax again.
    pub(super) fn eval_atomic_pointer(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        ty: TypeId,
        ptr: TypedComptime,
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, span } = site;
        let loc = self.files[file.0 as usize].ast.expr(args[1]).span;
        let load = name == "atomicLoad";
        let pty = self.atomic_pointer(file, loc, name, ty, ptr.ty)?;
        if !self.coercion_ok(ptr.ty, pty, true)
            || matches!(self.types.get(ptr.ty),TypeKind::Pointer(p) if !load && p.is_const)
        {
            self.err_coercion(file, loc, ptr.ty, pty);
            return None;
        }
        let op = self.atomic_op(site, frame, name, args, ty, false)?;
        let result_ty = match op {
            Atomic::Store => TypeId::VOID,
            Atomic::Cmpxchg => self.types.intern_optional(ty),
            _ => ty,
        };
        let mut operand = |i: usize| {
            let v = self.arg_val(file, cid, frame, args[i], Some(ty))?;
            let at = self.files[file.0 as usize].ast.expr(args[i]).span;
            Some(self.coerce_comptime(file, at, v, ty))
        };
        let expected = if matches!(op, Atomic::Cmpxchg) {
            Some(operand(2)?)
        } else {
            None
        };
        let val = match op {
            Atomic::Load => None,
            Atomic::Store => Some(operand(2)?),
            _ => Some(operand(3)?),
        };
        self.atomic_orders(site, frame, op, args, false)?;
        if frame.mode.type_only {
            return Some(TypedComptime::new(result_ty, ComptimeVal::RuntimeValue));
        }
        if let Some(only) = one_possible_value(&self.types, ty) {
            let result = match op {
                Atomic::Store => ComptimeVal::Void,
                Atomic::Cmpxchg => ComptimeVal::Optional(None),
                _ => only,
            };
            return Some(TypedComptime::new(result_ty, result));
        }
        if ptr.val.holds_runtime() || ptr.val.targets_global() {
            self.err_comptime_failed(
                file,
                span,
                "unable to evaluate comptime expression",
                frame.stop,
            );
            return None;
        }
        let (result, new) = if matches!(op, Atomic::Store) {
            (ComptimeVal::Void, val?.val)
        } else {
            let old = self.read_comptime_ptr(&ptr.val, ty)?;
            let next = match op {
                Atomic::Load => return Some(TypedComptime::new(ty, old)),
                Atomic::Rmw(rmw) => {
                    self.atomic_rmw_value(site, rmw, TypedComptime::new(ty, old.clone()), val?)?
                }
                Atomic::Cmpxchg => {
                    let expected = expected?.val;
                    let new = val?.val;
                    if matches!(expected, ComptimeVal::Undef) || matches!(new, ComptimeVal::Undef) {
                        return Some(TypedComptime::new(result_ty, ComptimeVal::Undef));
                    }
                    if !self.comptime_eq(
                        &TypedComptime::new(ty, expected),
                        &TypedComptime::new(ty, old.clone()),
                    ) {
                        return Some(TypedComptime::new(
                            result_ty,
                            ComptimeVal::Optional(Some(Box::new(old))),
                        ));
                    }
                    new
                }
                Atomic::Store => unreachable!(),
            };
            let result = if matches!(op, Atomic::Cmpxchg) {
                ComptimeVal::Optional(None)
            } else {
                old
            };
            (result, next)
        };
        let ComptimeVal::Ptr(ComptimePtr::Slot {
            slot,
            mut path,
            offset,
        }) = ptr.val
        else {
            self.err(file, loc, "cannot assign to constant");
            return None;
        };
        if offset != 0 {
            path.push(ComptimePathStep::Index(offset));
        }
        if !self.heap.write_path(&self.types, slot, &path, new) {
            self.err(file, span, "unable to evaluate comptime expression");
            return None;
        }
        Some(TypedComptime::new(result_ty, result))
    }

    fn atomic_rmw_value(
        &mut self,
        site: EvalSite,
        op: HirAtomicRmwOp,
        mut old: TypedComptime,
        mut val: TypedComptime,
    ) -> Option<ComptimeVal> {
        use HirAtomicRmwOp::*;
        if op == Xchg {
            return Some(val.val);
        }
        let EvalSite { file, span, .. } = site;
        let ty = old.ty;
        if self.types.is_packed(ty) {
            let bits = self.types.backing_int_of(ty)?;
            old = self.comptime_bitcast(old, bits);
            val = self.comptime_bitcast(val, bits);
        }
        let bop = match op {
            Add if self.types.is_float(ty) => BinaryOp::Add,
            Sub if self.types.is_float(ty) => BinaryOp::Sub,
            Add => BinaryOp::AddWrap,
            Sub => BinaryOp::SubWrap,
            And | Nand => BinaryOp::BitAnd,
            Or => BinaryOp::BitOr,
            Xor => BinaryOp::BitXor,
            Max | Min => {
                let args = [(old, span), (val, span)];
                let v = self.comptime_min_max(file, span, &args, op == Max)?;
                return Some(if self.types.is_packed(ty) {
                    self.comptime_bitcast(v, ty).val
                } else {
                    v.val
                });
            }
            Xchg => unreachable!(),
        };
        let EvalFlow::Value(mut result) = self.eval_binary_values(file, span, bop, old, val) else {
            return None;
        };
        if op == Nand {
            let EvalFlow::Value(inverted) =
                self.eval_unary_val(file, span, UnaryOp::BitNot, result)
            else {
                return None;
            };
            result = inverted;
        }
        if self.types.is_packed(ty) {
            result = self.comptime_bitcast(result, ty);
        }
        Some(result.val)
    }
}
