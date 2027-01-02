//! Fields, slices, and assignment through a place.

use super::super::comptime_val::*;
use super::super::eval::HeldOperand;
use super::{FnAnalyzer, LocalEntry, ResultLoc};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::{Span, member_span};
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// A field or element used as the destination of an assignment. A
/// comptime field has a default value in the type and no storage.
pub(super) enum Place {
    Runtime(HirExpr),
    /// The value, and what the operand that it was taken from does.
    Fixed(TypedComptime, Option<HirExpr>),
}
use Place::{Fixed, Runtime};

impl Place {
    pub(super) fn read(
        self,
        ctx: &mut FnAnalyzer<'_>,
        target: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        match self {
            Runtime(h) => h,
            Fixed(v, first) => after(first, ctx.comptime_to_hir(v, target, span)),
        }
    }
}

/// `value` after the effects `first`.
pub(super) fn after(first: Option<HirExpr>, value: HirExpr) -> HirExpr {
    match first {
        Some(first) => super::after_effects(first, value),
        None => value,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    Value,
    Address,
    Store,
}

impl<'a> FnAnalyzer<'a> {
    pub(super) fn check_field(
        &mut self,
        base_expr: ExprId,
        name: (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        self.check_field_as(base_expr, name, target_ty, span, Access::Value)
            .read(self, target_ty, span)
    }

    /// The operand of `&` needs a place even for a single-valued field.
    pub(super) fn check_place_expr(&mut self, expr: ExprId, target: Option<TypeId>) -> HirExpr {
        self.until_end(expr, |s| s.check_place(expr, target))
    }

    fn check_place(&mut self, expr: ExprId, target: Option<TypeId>) -> HirExpr {
        let e = self.sema.files[self.file.0 as usize].ast.expr(expr);
        let span = e.span;
        match e.kind.clone() {
            ExprKind::Ident(n) if let Some(slot) = self.known_local_slot(&n) => {
                self.decl_place_hir(slot, span)
            }
            ExprKind::Ident(n)
                if self.lookup_local(&n).is_none()
                    && let Some(owner) = self.sema.declaring_container(self.cid, &n)
                    && let Some(slot) = self.decl_slot(owner, &n) =>
            {
                self.decl_place_hir(slot, span)
            }
            ExprKind::UnwrapOptional(base) => {
                let b = self.check_place_expr(base, None);
                self.optional_payload(b, target, span)
            }
            ExprKind::Field {
                base,
                name,
                name_at,
            } => self
                .check_field_as(base, (&name, name_at), target, span, Access::Address)
                .read(self, target, span),
            ExprKind::Index { base, index } => self
                .check_index(base, index, span, Access::Address)
                .read(self, target, span),
            _ => match self.check_branch_place(expr) {
                Some(place) => place,
                None => {
                    let value = self.check_expr(expr, target);
                    self.referenced(expr, value)
                }
            },
        }
    }

    /// `value`, which `expr` gives, where a place is asked for. The contents
    /// of a place that `expr` does not name, as in `@as(T, place)`, are copied
    /// to a temporary.
    fn referenced(&mut self, expr: ExprId, value: HirExpr) -> HirExpr {
        let reads_place = matches!(
            value.kind,
            HirExprKind::Local(_)
                | HirExprKind::Global(_)
                | HirExprKind::Deref(_)
                | HirExprKind::Field { .. }
                | HirExprKind::Index { .. }
                | HirExprKind::UnionPayload { .. }
                | HirExprKind::OptionalUnwrap { .. }
                | HirExprKind::ErrorUnionPayload(_)
        );
        if !reads_place || self.names_place(expr) {
            return value;
        }
        let (ty, span) = (value.ty, value.span);
        let local = self.alloc_local(String::from("__copy"), ty, false, None, span);
        let init = HirStmt::InitLocal {
            local,
            value: Some(value),
            span,
        };
        let copy = HirExpr {
            kind: HirExprKind::Local(local),
            ty,
            span,
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(copy)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// Whether AstGen passes the result location `ref` on to the place that
    /// `expr` names.
    fn names_place(&self, expr: ExprId) -> bool {
        match &self.sema.files[self.file.0 as usize].ast.expr(expr).kind {
            ExprKind::BuiltinCall { name, .. } => name == "field",
            ExprKind::Comptime(e) | ExprKind::NoSuspend(e) => self.names_place(*e),
            kind => self.is_place_syntax(expr) || kind.unwrapped().is_some(),
        }
    }

    /// The place a branching or unwrapping `expr`, or a part of one, gives: as
    /// AstGen's `ref` result location, its operand or its branches are taken
    /// by reference. `None` when `expr` is none of them.
    pub(super) fn check_branch_place(&mut self, expr: ExprId) -> Option<HirExpr> {
        let by_ref = ResultLoc::Ref(None);
        let mut whole = expr;
        while let ExprKind::Field { base, .. }
        | ExprKind::Index { base, .. }
        | ExprKind::UnwrapOptional(base) =
            self.sema.files[self.file.0 as usize].ast.expr(whole).kind
        {
            whole = base;
        }
        if whole != expr {
            let in_place = self.passes_result(whole, &by_ref)
                || self.unwrap_ref_operand(whole).is_some()
                || !self.names_place(whole);
            return in_place.then(|| self.check_place_expr(expr, None));
        }
        let ptr = match self.passes_result(expr, &by_ref) {
            true => self.check_expr_rl(expr, &by_ref),
            false => self.check_addr_of_unwrap(expr, self.expr_span(expr))?,
        };
        let TypeKind::Pointer(p) = self.sema.types.get(ptr.ty) else {
            return Some(ptr);
        };
        Some(HirExpr {
            ty: p.child,
            span: ptr.span,
            kind: HirExprKind::Deref(Box::new(ptr)),
        })
    }

    /// The operand of a condition or a `switch`, which one that captures a
    /// pointer (`by_ref`) takes in place.
    pub(super) fn check_captured(&mut self, expr: ExprId, by_ref: bool) -> HirExpr {
        if !by_ref {
            return self.check_expr(expr, None);
        }
        self.check_branch_place(expr).unwrap_or_else(|| {
            let value = self.check_expr(expr, None);
            self.referenced(expr, value)
        })
    }

    /// Only projections of the destination can select a comptime field.
    /// An index or a field name is a separate value expression.
    pub(super) fn check_store_place(&mut self, expr: ExprId) -> Place {
        let mut fixed = None;
        let place = self.until_end(expr, |s| match s.check_target(expr) {
            Runtime(h) => h,
            Fixed(value, first) => {
                fixed = Some((value, first));
                s.void_expr(s.expr_span(expr))
            }
        });
        match fixed.filter(|_| place.ty != TypeId::NORETURN) {
            Some((value, first)) => Fixed(value, first),
            None => Runtime(place),
        }
    }

    fn check_target(&mut self, expr: ExprId) -> Place {
        let e = self.sema.files[self.file.0 as usize].ast.expr(expr);
        let span = e.diagnostic_span();
        match e.kind.clone() {
            ExprKind::Field {
                base,
                name,
                name_at,
            } => self.check_field_as(base, (&name, name_at), None, span, Access::Store),
            ExprKind::BuiltinCall { name, args } if name == "field" && args.len() == 2 => {
                self.check_builtin_field(&args, None, span, true)
            }
            ExprKind::Index { base, index } => self.check_index(base, index, span, Access::Store),
            _ => Runtime(self.check_captured(expr, true)),
        }
    }

    fn projection_base(&mut self, expr: ExprId, access: Access) -> Place {
        let base = match access {
            Access::Store => return self.check_store_place(expr),
            Access::Address => {
                let h = self.check_place_expr(expr, None);
                if !self.is_place_syntax(expr)
                    && self.constant_place(&h).is_none()
                    && let Some(cv) = self.constant_operand(&h)
                    && let Some(place) = self.const_global_expr(&cv, None, None, h.span)
                {
                    return Runtime(place);
                }
                h
            }
            Access::Value => self.check_expr(expr, None),
        };
        match base {
            // A field projected from a comptime-only aggregate is a value,
            // even when the field itself has a runtime representation.
            HirExpr {
                kind:
                    HirExprKind::Comptime(v @ (ComptimeVal::Union { .. } | ComptimeVal::Struct(_))),
                ty,
                ..
            } => Fixed(TypedComptime::new(ty, v), None),
            h => Runtime(h),
        }
    }

    pub(super) fn check_builtin_field(
        &mut self,
        args: &[ExprId],
        target: Option<TypeId>,
        span: Span,
        store: bool,
    ) -> Place {
        let [base, name] = *args else {
            return Runtime(self.void_expr(span));
        };
        let env = self.current_comptime_env();
        let fname = self
            .sema
            .eval_comptime_expr(self.file, self.cid, &env, name, None)
            .and_then(|cv| cv.as_bytes(&self.sema.heap, &self.sema.types))
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        let access = if store { Access::Store } else { Access::Value };
        self.check_field_as(base, (&fname, self.expr_span(name)), target, span, access)
    }

    /// Field `idx` of the struct `base`; a `comptime` field is its value.
    pub(super) fn struct_field_read(
        &mut self,
        base: HirExpr,
        s: &StructInfo,
        idx: usize,
        span: Span,
    ) -> HirExpr {
        self.struct_field_place(base, s, idx, span)
            .read(self, None, span)
    }

    fn struct_field_place(
        &mut self,
        base: HirExpr,
        s: &StructInfo,
        idx: usize,
        span: Span,
    ) -> Place {
        let Some(f) = s.fields.get(idx) else {
            return Runtime(self.void_expr(span));
        };
        if let Some(ci) = f.comptime_val_idx.filter(|_| f.is_comptime) {
            let value = self.sema.comptime_defaults[ci].clone();
            return Fixed(value, self.effects_of(base));
        }
        Runtime(HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(base),
                field_idx: idx,
            },
            ty: f.ty,
            span,
        })
    }

    /// The length `len` of `base`, which its type gives.
    fn known_len(&mut self, base: HirExpr, len: i128, span: Span) -> Place {
        let kind = HirExprKind::Int(len);
        let ty = TypeId::USIZE;
        Runtime(after(self.effects_of(base), HirExpr { kind, ty, span }))
    }

    /// `base.fname`; under `&` or on a store a field with run-time
    /// values stays a place in its container even when its value is known.
    fn check_field_as(
        &mut self,
        base_expr: ExprId,
        (fname, name_at): (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
        access: Access,
    ) -> Place {
        let projected = self.projection_base(base_expr, access);
        let known = match &projected {
            Runtime(h) => self
                .bound_constant(base_expr)
                .or_else(|| self.constant_operand(h)),
            Fixed(..) => None,
        };
        self.project_field(projected, known, (fname, name_at), target_ty, span, access)
    }

    /// The checked receiver of a call can select a field in place of a
    /// method. Resolve it without repeating receiver analysis.
    pub(super) fn receiver_field(
        &mut self,
        receiver: HirExpr,
        known: Option<TypedComptime>,
        name: (&str, Span),
        span: Span,
    ) -> Place {
        self.project_field(Runtime(receiver), known, name, None, span, Access::Value)
    }

    fn project_field(
        &mut self,
        projected: Place,
        known: Option<TypedComptime>,
        (fname, name_at): (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
        access: Access,
    ) -> Place {
        if let Some(mut cv) = known {
            // A single-item pointer to a type reaches its declarations. A
            // field read through an inline capture also has a known value
            // when the pointer addresses immutable comptime data.
            if let TypeKind::Pointer(p) = self.sema.types.get(cv.ty)
                && p.size == PtrSize::One
                && (p.child == TypeId::TYPE
                    || access == Access::Value
                        && !p.is_volatile
                        && matches!(
                            self.sema.types.get(p.child),
                            TypeKind::Struct(_) | TypeKind::Union(_)
                        )
                        && match &cv.val {
                            ComptimeVal::Ptr(ComptimePtr::Const { .. }) => true,
                            ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. }) => {
                                self.sema.heap.is_const(*slot)
                            }
                            _ => false,
                        })
                && let Some(v) = self.sema.read_comptime_ptr(&cv.val, p.child)
            {
                cv = TypedComptime::new(p.child, v);
            }
            if cv.ty == TypeId::TYPE {
                if let Some(target_t) = cv.val.as_type() {
                    let owner = self.sema.types.container_id_of(target_t);
                    let at = (self.file, member_span(span, name_at));
                    if owner.is_some_and(|c| self.sema.is_hidden(c, fname, at)) {
                        return Runtime(self.void_expr(span));
                    }
                    if let Some(tcid) = owner
                        && let Some(binding) = self.sema.resolve_container_decl(tcid, fname)
                    {
                        if access == Access::Address
                            && let super::DeclBinding::Comptime(v) = &binding
                            && let Some(slot) = self.sema.decl_const_slot(tcid, fname, v)
                        {
                            return Runtime(self.decl_place_hir(slot, span));
                        }
                        return Runtime(self.binding_to_hir(binding, target_ty, span));
                    }
                    if let Some(val) = self
                        .sema
                        .eval_comptime_field_access(self.file, self.cid, cv, fname, span)
                    {
                        return Runtime(self.comptime_to_hir(val, target_ty, span));
                    }
                }
            } else if !matches!(cv.val, ComptimeVal::RuntimeValue)
                && matches!(
                    self.sema.types.get(cv.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                )
                && let Some(val) = self
                    .sema
                    .eval_comptime_field_access(self.file, self.cid, cv, fname, span)
                && (self.sema.comptime_only(val.ty)
                    || access == Access::Value
                        && matches!(
                            val.val,
                            ComptimeVal::Int(_)
                                | ComptimeVal::Float(_)
                                | ComptimeVal::Bool(_)
                                | ComptimeVal::Type(_)
                                | ComptimeVal::EnumLiteral(_)
                        ))
            {
                return Fixed(val, None);
            }
        }

        // A pointer field fixes only the pointer itself. A projection
        // through it therefore reads the pointer and resumes ordinary access.
        let mut base = match projected {
            Fixed(v, first)
                if matches!(
                    self.sema.types.get(v.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                ) =>
            {
                let (ty, reports) = (v.ty, self.sema.reports);
                if let Some(field) = self
                    .sema
                    .eval_comptime_field_access(self.file, self.cid, v, fname, span)
                {
                    return Fixed(field, first);
                }
                if self.sema.reports == reports {
                    self.sema
                        .report_missing_field(self.file, name_at, ty, fname);
                }
                return Runtime(self.void_expr(span));
            }
            place => place.read(self, None, span),
        };

        // Auto-dereference a single-item pointer: `ptr.field`, `ptr.len`.
        if let TypeKind::Pointer(p) = self.sema.types.get(base.ty).clone()
            && p.size == PtrSize::One
        {
            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone()
                && fname == "len"
            {
                return self.known_len(base, i128::from(a.len), span);
            }
            // `.ptr` of a pointer to an array: a many-item pointer to its elements.
            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone()
                && fname == "ptr"
            {
                let ty = self.sema.types.intern_ptr(PtrTypeInfo {
                    size: PtrSize::Many,
                    child: a.child,
                    sentinel: a.sentinel,
                    ..p
                });
                let kind = HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand: Box::new(base),
                };
                return Runtime(HirExpr { kind, ty, span });
            }
            base = HirExpr {
                kind: HirExprKind::Deref(Box::new(base)),
                ty: p.child,
                span,
            };
        }
        // Slice `.ptr` and `.len`
        if let TypeKind::Pointer(p) = self.sema.types.get(base.ty).clone()
            && p.size == PtrSize::Slice
        {
            if fname == "len" {
                if access == Access::Value
                    && let Some(n) = self.known_slice_len(&base)
                {
                    let len = HirExpr {
                        kind: HirExprKind::Int(n as i128),
                        ty: TypeId::USIZE,
                        span,
                    };
                    return Runtime(if self.constant_operand(&base).is_some() {
                        len
                    } else {
                        super::after_effects(base, len)
                    });
                }
                return Runtime(HirExpr {
                    kind: HirExprKind::SliceLen(Box::new(base)),
                    ty: TypeId::USIZE,
                    span,
                });
            }
            if fname == "ptr" {
                let mptr_ty = self.sema.types.intern_ptr(PtrTypeInfo {
                    size: PtrSize::Many,
                    ..p
                });
                return Runtime(HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(base)),
                    ty: mptr_ty,
                    span,
                });
            }
        }

        self.sema.ensure_fields(base.ty);

        Runtime(match self.sema.types.get(base.ty).clone() {
            TypeKind::Array(a) if fname == "len" => {
                return self.known_len(base, i128::from(a.len), span);
            }
            TypeKind::Struct(s) => {
                if s.is_tuple && fname == "len" {
                    return self.known_len(base, s.fields.len() as i128, span);
                }
                if let Some(idx) = s.fields.iter().position(|f| f.name == fname) {
                    return self.struct_field_place(base, &s, idx, span);
                }
                self.sema
                    .report_missing_field(self.file, name_at, base.ty, fname);
                self.void_expr(span)
            }
            TypeKind::Union(u) => {
                if let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if let Some(tag_ty) = u.tag_type() {
                        self.sema.generic_panic(PanicFn::InactiveUnionField, tag_ty);
                    }
                    return Runtime(HirExpr {
                        kind: HirExprKind::UnionPayload {
                            base: Box::new(base),
                            field_idx: idx,
                            checked: true,
                        },
                        ty: f.ty,
                        span,
                    });
                }
                self.sema
                    .report_missing_field(self.file, name_at, base.ty, fname);
                self.void_expr(span)
            }
            _ => {
                self.sema.err(
                    self.file,
                    span,
                    format!(
                        "cannot access field `{fname}` on type `{}`",
                        self.sema.types.type_name(base.ty)
                    ),
                );
                self.void_expr(span)
            }
        })
    }

    /// For `@ptrCast` of a single-item pointer of type `src` to the slice type
    /// `dst`, the many-item pointer the slice holds and its length: the
    /// pointee's bytes in `dst`'s elements, as Zig infers it.
    pub(super) fn ptr_cast_slice_len(
        &mut self,
        src: TypeId,
        dst: TypeId,
        span: Span,
    ) -> Option<(TypeId, u64)> {
        let types = &self.sema.types;
        let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (types.get(src), types.get(dst))
        else {
            return None;
        };
        if dp.size != PtrSize::Slice || sp.size == PtrSize::Slice {
            return None;
        }
        let (sp, dp) = (sp.clone(), dp.clone());
        let msg = match sp.size {
            PtrSize::Many => Some(String::from("many-item pointer")),
            PtrSize::C => Some(String::from("C pointer")),
            _ => None,
        };
        if let Some(what) = msg {
            let msg = format!("cannot infer length of slice from {what}");
            self.sema.err(self.file, span, msg);
            return None;
        }
        let (src_elem, src_len) = match types.get(sp.child) {
            TypeKind::Array(a) => (a.child, a.len),
            _ => (sp.child, 1),
        };
        let len = if src_elem == dp.child {
            src_len
        } else {
            let (se, de) = (self.sema.size_of(src_elem), self.sema.size_of(dp.child));
            let name = |t| self.sema.types.type_name(t);
            let msg = match (self.sema.types.get(src_elem), de) {
                (TypeKind::Opaque { .. }, _) => Some(format!(
                    "cannot infer length of slice of '{}' from pointer to opaque type '{}' with unknown size",
                    name(dp.child),
                    name(src_elem)
                )),
                (_, 0) => Some(format!(
                    "cannot infer length of slice of zero-bit '{}' from '{}'",
                    name(dp.child),
                    name(src)
                )),
                _ if (src_len * se) % de != 0 => Some(format!(
                    "type '{}' does not divide exactly into destination elements",
                    name(sp.child)
                )),
                _ => None,
            };
            if let Some(msg) = msg {
                self.sema.err(self.file, span, msg);
                return None;
            }
            src_len * se / de
        };
        let many = PtrTypeInfo {
            size: PtrSize::Many,
            ..dp
        };
        Some((self.sema.types.intern_ptr(many), len))
    }

    /// The pointer `index` elements of `elem_ty` past `base`, of type `ty`.
    fn advance_ptr(
        &mut self,
        base: HirExpr,
        index: HirExpr,
        elem_ty: TypeId,
        ty: TypeId,
        span: Span,
    ) -> HirExpr {
        let usize_expr = |kind| HirExpr {
            kind,
            ty: TypeId::USIZE,
            span,
        };
        let elem_sz = usize_expr(HirExprKind::Int(i128::from(self.sema.size_of(elem_ty))));
        let byte_off = usize_expr(HirExprKind::Binary {
            op: HirBinOp::MulWrap,
            lhs: Box::new(index),
            rhs: Box::new(elem_sz),
        });
        let ptr_int = usize_expr(HirExprKind::Cast {
            kind: HirCastKind::PtrToInt,
            operand: Box::new(base),
        });
        let sum = usize_expr(HirExprKind::Binary {
            op: HirBinOp::AddWrap,
            lhs: Box::new(ptr_int),
            rhs: Box::new(byte_off),
        });
        HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::IntToPtr,
                operand: Box::new(sum),
            },
            ty,
            span,
        }
    }

    /// `e`, evaluated ahead of the operands that follow it and read after
    /// them: with `by_ref` the place, which they can store to, else the value.
    fn held(&mut self, e: HirExpr, by_ref: bool, stmts: &mut Vec<HirStmt>) -> HirExpr {
        let (ty, span) = (e.ty, e.span);
        let init = match by_ref {
            true => HirExpr {
                ty: self.place_ptr_ty(&e, ty, false),
                span,
                kind: HirExprKind::AddrOf(Box::new(e)),
            },
            false => e,
        };
        let local = self.alloc_local(String::from("__held"), init.ty, false, None, span);
        let held = HirExpr {
            kind: HirExprKind::Local(local),
            ty: init.ty,
            span,
        };
        stmts.push(HirStmt::InitLocal {
            local,
            value: Some(init),
            span,
        });
        match by_ref {
            true => HirExpr {
                kind: HirExprKind::Deref(Box::new(held)),
                ty,
                span,
            },
            false => held,
        }
    }

    /// The address of `base` when it is known: that of a constant object,
    /// with its original allocation and path, or of a part of a variable.
    /// Projecting a field or an element must not copy it.
    pub(super) fn constant_place(&self, base: &HirExpr) -> Option<ComptimePtr> {
        let (ptr, step) = match &base.kind {
            HirExprKind::Global(id) => {
                let Some(slot) = self.sema.heap.global_const_slot(*id) else {
                    return match self.sema.global_addr(*id, 0) {
                        ComptimeVal::Ptr(ptr) => Some(ptr),
                        _ => None,
                    };
                };
                return Some(ComptimePtr::Slot {
                    slot,
                    path: vec![],
                    offset: 0,
                });
            }
            HirExprKind::Field { base, field_idx } => (
                self.constant_place(base)?,
                ComptimePathStep::Field(*field_idx),
            ),
            HirExprKind::Index { base, index } => {
                let i = self.constant_operand(index)?.as_usize()?;
                let ptr = match self.sema.types.get(base.ty) {
                    TypeKind::Array(_) => self.constant_place(base)?,
                    TypeKind::Pointer(_) => match self.constant_operand(base)?.val {
                        ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. } => ptr,
                        _ => return None,
                    },
                    _ => return None,
                };
                (ptr, ComptimePathStep::Index(i))
            }
            HirExprKind::OptionalUnwrap { base, .. }
                if matches!(
                    self.constant_operand(base)?.val,
                    ComptimeVal::Optional(Some(_))
                ) =>
            {
                (self.constant_place(base)?, ComptimePathStep::Payload)
            }
            HirExprKind::Deref(h) => match self.constant_operand(h)?.val {
                ComptimeVal::Ptr(p) => return Some(p),
                _ => return None,
            },
            _ => return None,
        };
        let (slot, mut path, offset) = match ptr {
            ComptimePtr::Slot { slot, path, offset } => (slot, path, offset),
            ComptimePtr::Global { id, offset } => {
                let types = &self.sema.types;
                let at = match (step, &base.kind) {
                    (ComptimePathStep::Index(i), _) => {
                        (i as u64).checked_mul(types.size_of(base.ty))?
                    }
                    (ComptimePathStep::Field(i), HirExprKind::Field { base, .. }) => {
                        match types.get(base.ty) {
                            TypeKind::Struct(s) if s.layout != ContainerLayout::Packed => {
                                s.fields.get(i)?.offset
                            }
                            _ => return None,
                        }
                    }
                    _ => return None,
                };
                let offset = offset.checked_add(i64::try_from(at).ok()?)?;
                return Some(ComptimePtr::Global { id, offset });
            }
            _ => return None,
        };
        if let ComptimePathStep::Index(i) = step {
            path.push(ComptimePathStep::Index(offset.checked_add(i)?));
        } else {
            if offset != 0 {
                path.push(ComptimePathStep::Index(offset));
            }
            path.push(step);
        }
        Some(ComptimePtr::Slot {
            slot,
            path,
            offset: 0,
        })
    }

    /// The operand `h` of the value `known` where a pointer to a part of it
    /// points: into the constant that holds it, else to a copy.
    pub(super) fn held_operand(&mut self, h: &HirExpr, known: &TypedComptime) -> HeldOperand {
        let object = match h.kind {
            HirExprKind::Local(id) => self.local_const_global(id, known, None, h.span),
            _ => None,
        };
        let place = match self.constant_place(object.as_ref().unwrap_or(h)) {
            Some(ComptimePtr::Slot {
                slot,
                path,
                offset: 0,
            }) => Some((slot, path)),
            _ => None,
        };
        HeldOperand {
            place,
            attrs: self.place_attrs(h),
        }
    }

    /// Take the address of a known array in place. Other sequences
    /// already carry their address as part of the checked value.
    fn slice_base(&mut self, h: &HirExpr, attrs: PlaceAttrs) -> Option<TypedComptime> {
        match self.sema.types.get(h.ty) {
            TypeKind::Array(_) => {
                let ptr = self.constant_place(h)?;
                let ty = self.sema.types.place_ptr(h.ty, attrs);
                Some(TypedComptime::new(ty, ComptimeVal::Ptr(ptr)))
            }
            TypeKind::Pointer(p) if !p.is_volatile => self.constant_operand(h),
            _ => None,
        }
    }

    /// Fold only bounds and sentinel checks that are known to succeed.
    /// Otherwise retain the runtime checks and any operand side effects.
    fn fold_slice(
        &mut self,
        base: TypedComptime,
        (start, end): (usize, usize),
        len: u64,
        sent: Option<Sentinel>,
        span: Span,
    ) -> Option<HirExpr> {
        use super::super::eval::{EvalFlow, SliceEnd};
        let len = usize::try_from(len).ok()?;
        let extra = self.sema.types.seq_sentinel(base.ty).is_some();
        if start > end
            || end.checked_add(sent.is_some() as usize)? > len.checked_add(extra as usize)?
        {
            return None;
        }
        let sentinel = if let Some(s) = sent {
            let EvalFlow::Value(actual) =
                self.sema
                    .eval_comptime_index(self.file, span, base.clone(), end)
            else {
                return None;
            };
            let expected = self.sema.types.sentinel_val(s);
            if actual.val.as_int().is_none() || actual.val.as_int() != expected.as_int() {
                return None;
            }
            Some((
                self.file,
                span,
                TypedComptime::new(actual.ty, expected.clone()),
            ))
        } else {
            None
        };
        let EvalFlow::Value(value) = self.sema.eval_comptime_slice(
            base,
            Some(start),
            SliceEnd::Explicit(Some(end)),
            sentinel,
            None,
            super::EvalMode::FOLD,
        ) else {
            return None;
        };
        // A projected pointer retains both the backing object and its
        // offset. Lowering to bytes here would lose that information.
        let slot = self.sema.const_slot(&value)?;
        Some(self.decl_place_hir(slot, span))
    }

    pub(super) fn check_slice(
        &mut self,
        base_expr: ExprId,
        start_expr: ExprId,
        end_expr: Option<ExprId>,
        sentinel_expr: Option<ExprId>,
        span: Span,
    ) -> HirExpr {
        let base = self.check_captured(base_expr, true);
        let base_ty = base.ty;
        let lo_raw = self.check_expr(start_expr, Some(TypeId::USIZE));
        let ct_start = self
            .known_operand(&lo_raw)
            .and_then(|v| u64::try_from(v.val.as_int()?).ok());
        let lo = self.coerce_hir(lo_raw, TypeId::USIZE);
        let hi_raw = end_expr.map(|e| self.check_expr(e, Some(TypeId::USIZE)));
        let env = self.current_comptime_env();
        let elem = match self.sema.types.get(base.ty) {
            TypeKind::Array(a) => a.child,
            TypeKind::Pointer(p) => match self.sema.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            _ => TypeId::U8,
        };
        // Zig's `analyzeSlice` resolves the elements' layout to address them.
        self.sema.ensure_type_laid_out(elem);
        let (file, cid) = (self.file, self.cid);
        let reports = self.sema.reports;
        let sent = sentinel_expr.and_then(|s| self.sema.eval_sentinel(file, cid, &env, s, elem));
        if let (Some(s), None) = (sentinel_expr, &sent)
            && self.sema.reports == reports
        {
            let sentinel = self.check_expr(s, Some(elem));
            if self.has_ended() {
                let bounds = [Some(lo), hi_raw, Some(sentinel)].into_iter().flatten();
                let operands = [(base, true)].into_iter().chain(bounds.map(|e| (e, false)));
                return self.effects_until_end(operands.collect());
            }
            let msg = "unable to resolve comptime value";
            self.sema.err(file, self.expr_span(s), msg);
        }

        // The pointer the slice goes through, or the array place it takes.
        let attrs = match self.sema.types.pointee_place(base.ty) {
            Some(a) => a,
            None => PlaceAttrs {
                is_const: self.place_is_const(&base),
                ..self.place_attrs(&base)
            },
        };
        let known_base = self.slice_base(&base, attrs);
        let known_len = match known_base.as_ref().map(|b| &b.val) {
            Some(ComptimeVal::Slice { len, .. }) => Some(*len as u64),
            Some(ComptimeVal::Bytes(b)) => Some(b.len() as u64),
            _ => None,
        };
        // The base is evaluated first. The bounds can store to it, and its
        // pointer and length are read after them.
        let types = &self.sema.types;
        let is_array = matches!(types.get(base.ty), TypeKind::Array(_));
        let bounds = [Some(&lo), hi_raw.as_ref()];
        let stores = !(bounds.iter().flatten()).all(|e| e.writes_nothing(types));
        let mut stmts = Vec::new();
        let base = self.held(base, is_array || stores, &mut stmts);
        let (base_ptr, base_len, base_ct_len, elem_ty) = match self.sema.types.get(base.ty).clone()
        {
            TypeKind::Array(a) => {
                let mptr = self.sema.types.intern_many_ptr(a.child, false, a.sentinel);
                let arr_ty = self.sema.types.intern_array(a.len, a.child, a.sentinel);
                let one_ptr_arr = self.sema.types.intern_one_ptr(arr_ty, false);
                let ptr = HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToPtr,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(base)),
                            ty: one_ptr_arr,
                            span,
                        }),
                    },
                    ty: mptr,
                    span,
                };
                let len = HirExpr {
                    kind: HirExprKind::Int(i128::from(a.len)),
                    ty: TypeId::USIZE,
                    span,
                };
                (ptr, Some(len), Some(a.len), a.child)
            }
            TypeKind::Pointer(p) => match p.size {
                PtrSize::Slice => {
                    let mptr = self
                        .sema
                        .types
                        .intern_many_ptr(p.child, p.is_const, p.sentinel);
                    let ptr = HirExpr {
                        kind: HirExprKind::SlicePtr(Box::new(base.clone())),
                        ty: mptr,
                        span,
                    };
                    let len = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(base)),
                        ty: TypeId::USIZE,
                        span,
                    };
                    (ptr, Some(len), known_len, p.child)
                }
                PtrSize::One => {
                    if let TypeKind::Array(a) = self.sema.types.get(p.child).clone() {
                        let mptr = self
                            .sema
                            .types
                            .intern_many_ptr(a.child, p.is_const, a.sentinel);
                        let ptr = HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::PtrToPtr,
                                operand: Box::new(base),
                            },
                            ty: mptr,
                            span,
                        };
                        let len = HirExpr {
                            kind: HirExprKind::Int(i128::from(a.len)),
                            ty: TypeId::USIZE,
                            span,
                        };
                        (ptr, Some(len), Some(a.len), a.child)
                    } else {
                        (base, None, None, p.child)
                    }
                }
                PtrSize::Many | PtrSize::C => (base, None, None, p.child),
            },
            _ => {
                self.sema.report_slice_base(self.file, span, base_ty);
                return self.void_expr(span);
            }
        };
        // `p[a..]` of a many-item or C pointer is the pointer `a` elements on,
        // of the same kind and sentinel, as Zig's pointer arithmetic gives it.
        if end_expr.is_none()
            && let TypeKind::Pointer(p) = self.sema.types.get(base_ty).clone()
            && matches!(p.size, PtrSize::Many | PtrSize::C)
        {
            if sent.is_some_and(|s| Some(s) != p.sentinel) {
                let msg =
                    "sentinel-terminated slicing of many-item pointer must match existing sentinel";
                self.sema.err(self.file, span, msg);
            }
            let ty = self.sema.types.offset_ptr(base_ty, ct_start);
            // The pointer is read after the start is evaluated.
            let lo = self.held(lo, false, &mut stmts);
            let result = self.advance_ptr(base_ptr, lo, elem_ty, ty, span);
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: Some(Box::new(result)),
                    ty,
                    span,
                }),
                ty,
                span,
            };
        }

        let ct_end = match &hi_raw {
            Some(h) => self
                .known_operand(h)
                .and_then(|v| u64::try_from(v.val.as_int()?).ok()),
            None => base_ct_len,
        };
        let ends_at_len = end_expr.is_none() || (ct_end.is_some() && ct_end == base_ct_len);
        let seq_sentinel = self.sema.types.seq_sentinel(base_ty);
        let result_ty = (self.sema.types).slice_result_ty(
            elem_ty,
            attrs,
            ct_start,
            ct_end,
            ends_at_len,
            seq_sentinel,
            sent,
        );

        let check_len = base_len.clone();
        let hi = match hi_raw {
            Some(raw) => self.coerce_hir(raw, TypeId::USIZE),
            None => base_len.unwrap_or(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            }),
        };

        if let Some(base) = known_base
            && let Some(start) = self.constant_operand(&lo).and_then(|v| v.as_usize())
            && let Some(end) = if end_expr.is_none() {
                ct_end.map(|n| n as usize)
            } else {
                self.constant_operand(&hi).and_then(|v| v.as_usize())
            }
            && let Some(len) = base_ct_len
            && let Some(h) = self.fold_slice(base, (start, end), len, sent, span)
        {
            return h;
        }

        let lo_local = self.alloc_local(String::from("__slo"), TypeId::USIZE, false, None, span);
        let attrs = self.sema.types.elem_place(attrs, elem_ty, ct_start);
        let mptr_ty = (self.sema.types).attrs_ptr(PtrSize::Many, elem_ty, attrs, sent);
        let lo_ref = HirExpr {
            kind: HirExprKind::Local(lo_local),
            ty: TypeId::USIZE,
            span,
        };
        let new_ptr = self.advance_ptr(base_ptr, lo_ref, elem_ty, mptr_ty, span);
        // The pointer and the end, in locals, precede the safe modes' checks:
        // `start <= end`, then `end <= len`, each end and length counting a
        // sentinel.
        let ptr_local = self.alloc_local(String::from("__sptr"), mptr_ty, false, None, span);
        let hi_local = self.alloc_local(String::from("__shi"), TypeId::USIZE, false, None, span);
        let local = |id: LocalId, ty: TypeId| HirExpr {
            kind: HirExprKind::Local(id),
            ty,
            span,
        };
        let plus_one = |e: HirExpr, sentinel: bool| match sentinel {
            false => e,
            true => HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::AddWrap,
                    lhs: Box::new(e),
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::Int(1),
                        ty: TypeId::USIZE,
                        span,
                    }),
                },
                ty: TypeId::USIZE,
                span,
            },
        };
        let mut checks = vec![
            local(lo_local, TypeId::USIZE),
            local(hi_local, TypeId::USIZE),
            plus_one(local(hi_local, TypeId::USIZE), sent.is_some()),
        ];
        checks.extend(check_len.map(|len| plus_one(len, seq_sentinel.is_some())));
        stmts.extend([
            HirStmt::InitLocal {
                local: lo_local,
                value: Some(lo),
                span,
            },
            HirStmt::InitLocal {
                local: hi_local,
                value: Some(hi),
                span,
            },
            HirStmt::InitLocal {
                local: ptr_local,
                value: Some(new_ptr),
                span,
            },
            HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckSlice,
                    args: checks,
                },
                ty: TypeId::VOID,
                span,
            }),
        ]);
        if let Some(value) = sent {
            let len = HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::SubWrap,
                    lhs: Box::new(local(hi_local, TypeId::USIZE)),
                    rhs: Box::new(local(lo_local, TypeId::USIZE)),
                },
                ty: TypeId::USIZE,
                span,
            };
            let at_end = self.elem_hir(local(ptr_local, mptr_ty), len, elem_ty, span);
            let expected = self.sentinel_hir(value, elem_ty, span);
            // `!=` of the element type: `null` is no payload, a NaN differs.
            let differs = match expected.kind {
                HirExprKind::Null => HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(at_end.clone())),
                    ty: TypeId::BOOL,
                    span,
                },
                _ => self.binary_hir(BinaryOp::Ne, at_end.clone(), expected.clone(), span),
            };
            self.sema.generic_panic(PanicFn::SentinelMismatch, elem_ty);
            stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckSentinel,
                    args: vec![differs, expected, at_end],
                },
                ty: TypeId::VOID,
                span,
            }));
        }
        let new_ptr = local(ptr_local, mptr_ty);
        // Slicing with comptime-known start and end gives `*[N]T`.
        let result = match self.sema.types.get(result_ty) {
            TypeKind::Pointer(rp) if rp.size == PtrSize::One => HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand: Box::new(new_ptr),
                },
                ty: result_ty,
                span,
            },
            _ => HirExpr {
                kind: HirExprKind::SliceInit {
                    ptr: Box::new(new_ptr),
                    len: Box::new(HirExpr {
                        kind: HirExprKind::Binary {
                            op: HirBinOp::SubWrap,
                            lhs: Box::new(local(hi_local, TypeId::USIZE)),
                            rhs: Box::new(local(lo_local, TypeId::USIZE)),
                        },
                        ty: TypeId::USIZE,
                        span,
                    }),
                },
                ty: result_ty,
                span,
            },
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty: result_ty,
                span,
            }),
            ty: result_ty,
            span,
        }
    }

    pub(super) fn check_index(
        &mut self,
        base: ExprId,
        index: ExprId,
        span: Span,
        access: Access,
    ) -> Place {
        let mut b = match self.projection_base(base, access) {
            Fixed(v, first)
                if matches!(
                    self.sema.types.get(v.ty),
                    TypeKind::Array(_) | TypeKind::Vector(_)
                ) || matches!(self.sema.types.get(v.ty), TypeKind::Struct(s) if s.is_tuple) =>
            {
                let Some(idx) = self
                    .eval_comptime_checked(index, Some(TypeId::USIZE), span)
                    .and_then(|cv| self.sema.checked_usize(self.file, index, cv))
                    .and_then(|cv| cv.as_usize())
                else {
                    return Runtime(self.void_expr(span));
                };
                if !self
                    .sema
                    .check_array_index(self.file, self.expr_span(index), v.ty, idx)
                {
                    return Runtime(self.void_expr(span));
                }
                if let TypeKind::Struct(s) = self.sema.types.get(v.ty)
                    && idx >= s.fields.len()
                {
                    let len = s.fields.len();
                    self.sema.err(
                        self.file,
                        span,
                        format!("index {idx} outside tuple of length {len}"),
                    );
                    return Runtime(self.void_expr(span));
                }
                return match self.sema.eval_comptime_index(self.file, span, v, idx) {
                    super::super::eval::EvalFlow::Value(value) => Fixed(value, first),
                    _ => Runtime(self.void_expr(span)),
                };
            }
            place => place.read(self, None, self.expr_span(base)),
        };
        // A single-item pointer to a tuple or a vector indexes its pointee.
        let mut through_ptr = false;
        if let TypeKind::Pointer(p) = self.sema.types.get(b.ty).clone()
            && p.size == PtrSize::One
        {
            self.sema.ensure_type_laid_out(p.child);
            if matches!(self.sema.types.get(p.child), TypeKind::Struct(s) if s.is_tuple)
                || matches!(self.sema.types.get(p.child), TypeKind::Vector(_))
            {
                let kind = HirExprKind::Deref(Box::new(b));
                b = HirExpr {
                    kind,
                    ty: p.child,
                    span,
                };
                through_ptr = true;
            }
        }
        self.sema.ensure_fields(b.ty);
        let idx_raw = self.check_expr(index, Some(TypeId::USIZE));
        // A tuple's fields have their own types and comptime fields have no
        // storage, so its index is a comptime-known field number.
        if let TypeKind::Struct(s) = self.sema.types.get(b.ty).clone()
            && s.is_tuple
        {
            let len = s.fields.len();
            let Some(cv) = self.constant_operand(&idx_raw) else {
                self.sema.err(
                    self.file,
                    span,
                    "a tuple index must be a comptime-known integer",
                );
                return Runtime(self.void_expr(span));
            };
            let Some(i) = self
                .sema
                .checked_usize(self.file, index, cv)
                .and_then(|v| v.as_usize())
            else {
                return Runtime(self.void_expr(span));
            };
            if i < len {
                return self.struct_field_place(b, &s, i, span);
            }
            self.sema.err(
                self.file,
                span,
                format!("index {i} outside tuple of length {len}"),
            );
            return Runtime(self.void_expr(span));
        }
        let known = self
            .constant_operand(&idx_raw)
            .and_then(|v| usize::try_from(v.val.as_int()?).ok());
        let mut idx = self.coerce_hir(idx_raw, TypeId::USIZE);
        if let Some(i) = known
            && !self
                .sema
                .check_array_index(self.file, self.expr_span(index), b.ty, i)
        {
            return Runtime(self.void_expr(span));
        }
        // A comptime-known lane index is the constant that addresses
        // the lane as a place.
        if matches!(self.sema.types.get(b.ty), TypeKind::Vector(_))
            && !matches!(idx.kind, HirExprKind::Int(_))
            && let Some(k) = known
        {
            idx.kind = HirExprKind::Int(k as i128);
        }
        // Zig's `elem_ptr_load` reads a lane by its address, unless the vector
        // is a comptime-known value.
        let is_vector = matches!(self.sema.types.get(b.ty), TypeKind::Vector(_));
        if through_ptr || is_vector && known.is_none() && self.constant_operand(&b).is_none() {
            self.check_lane_index(b.ty, &idx);
        }
        let elem_ty = match self.sema.types.get(b.ty).clone() {
            TypeKind::Array(a) => a.child,
            TypeKind::Vector(v) => v.child,
            TypeKind::Pointer(p) => match self.sema.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            _ => {
                if b.ty != TypeId::VOID {
                    let name = self.sema.types.type_name(b.ty);
                    let msg = format!("type `{name}` does not support indexing");
                    self.sema.err(self.file, span, msg);
                }
                return Runtime(self.void_expr(span));
            }
        };
        // A read can project a known value from the checked sequence.
        // Stores and addresses must keep the original place. Volatile
        // pointer reads must still reach the backend.
        let required = self.sema.comptime_only(elem_ty);
        if (required || access == Access::Value)
            && let Some(i) = known
            && !matches!(self.sema.types.get(b.ty), TypeKind::Pointer(p) if p.is_volatile)
            && let Some(v) = self.bound_constant(base).or_else(|| self.known_operand(&b))
            && (required || !v.val.points_to_comptime_var(&self.sema.heap))
            && let super::super::eval::EvalFlow::Value(cv) =
                self.sema.eval_comptime_index(self.file, span, v, i)
            && !cv.val.holds_runtime()
            && (required || !cv.val.refs_comptime_var(&self.sema.heap))
        {
            return Fixed(cv, self.effects_of(b));
        }
        if required {
            let tn = self.sema.types.type_name(b.ty);
            let msg = format!(
                "values of type `{tn}` must be comptime-known, but index value is runtime-known"
            );
            self.sema.err(self.file, span, msg);
            return Runtime(self.void_expr(span));
        }
        Runtime(self.elem_hir(b, idx, elem_ty, span))
    }

    /// A store to a comptime field whose value is `field`: Zig checks it at
    /// comptime (`storeComptimePtr`), and the value stored must equal it.
    pub(super) fn store_comptime_field(
        &mut self,
        op: AssignOp,
        rhs: ExprId,
        field: TypedComptime,
        span: Span,
    ) {
        let target = match op.binary() {
            None => Some(field.ty),
            Some(_) => self.sema.compound_operand_type(op, field.ty),
        };
        let Some(v) = self.eval_comptime_checked(rhs, target, span) else {
            return;
        };
        let (file, cur) = (self.file, field.val.clone());
        let stored = self
            .sema
            .apply_comptime_compound_op(file, span, op, field.ty, cur, v);
        if stored.is_some_and(|s| !self.sema.same_value(field.ty, &s, &field.val)) {
            let msg =
                "value stored in comptime field does not match the default value of the field";
            self.sema.err(self.file, span, msg);
        }
    }

    /// Reports an assignment to `place`, checked from `lhs`, that is not a variable.
    pub(super) fn check_assignable(&mut self, lhs: ExprId, place: &HirExpr, span: Span) {
        self.check_vector_lane_place(place);
        // A place with one possible value is checked as its value, so its
        // constness is its root's.
        self.sema.ensure_type_laid_out(place.ty);
        let is_const = match one_possible_value(&self.sema.types, place.ty) {
            Some(_) => self.root_is_const(lhs),
            None => self.place_is_const(place),
        };
        if is_const {
            self.sema.err(self.file, span, "cannot assign to constant");
        }
    }

    /// Reports a lane of a vector used as a place at an index that is not
    /// comptime-known: Zig's `elemPtrVector` addresses only a known lane.
    pub(super) fn check_vector_lane_place(&mut self, place: &HirExpr) {
        if let HirExprKind::Index { base, index } = &place.kind {
            self.check_lane_index(base.ty, index);
        }
    }

    pub(super) fn check_lane_index(&mut self, base_ty: TypeId, index: &HirExpr) {
        if matches!(self.sema.types.get(base_ty), TypeKind::Vector(_))
            && !matches!(index.kind, HirExprKind::Int(_))
        {
            self.sema
                .err(self.file, index.span, "vector index not comptime known");
        }
    }

    /// Whether the local that `lhs` projects fields, elements or payloads
    /// of is a constant, or the pointer it reaches them through is.
    fn root_is_const(&self, mut lhs: ExprId) -> bool {
        let mut projected = false;
        loop {
            match &self.sema.files[self.file.0 as usize].ast.expr(lhs).kind {
                ExprKind::Field { base, .. }
                | ExprKind::Index { base, .. }
                | ExprKind::UnwrapOptional(base) => (lhs, projected) = (*base, true),
                ExprKind::Ident(n) => {
                    return match self.lookup_local(n) {
                        Some(LocalEntry::Runtime { id, ty, .. }) => match self.sema.types.get(ty) {
                            TypeKind::Pointer(p) if projected => p.is_const,
                            _ => !self.locals[id.0 as usize].is_var,
                        },
                        Some(LocalEntry::Comptime(_)) => true,
                        _ => false,
                    };
                }
                _ => return false,
            }
        }
    }

    /// Whether `place` is a constant: a local not declared `var`, a `const`
    /// global, memory reached through a `*const` pointer, or a comptime-known value.
    pub(super) fn place_is_const(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Int(_)
            | HirExprKind::WideInt(_)
            | HirExprKind::Bool(_)
            | HirExprKind::Float(_)
            | HirExprKind::Null
            | HirExprKind::ErrorCode(_)
            | HirExprKind::EnumLiteral(_)
            | HirExprKind::ConstData { .. }
            | HirExprKind::ConstAggregate { .. } => true,
            _ => self.place_attrs(e).is_const,
        }
    }
}
