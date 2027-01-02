//! Coercion of values and branch results to their destination types.

use super::super::comptime_val::*;
use super::super::enum_union::EnumToUnion;
use super::{FnAnalyzer, LocalEntry, followed_by};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::{Span, literal_name_span};
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// `operand` as the pointer type `ty`, by a cast that the safe modes check:
    /// the check compares the alignments of both pointees.
    pub(super) fn checked_ptr_cast(
        &mut self,
        kind: HirCastKind,
        operand: HirExpr,
        ty: TypeId,
        span: Span,
    ) -> HirExpr {
        self.sema.ensure_pointee_layout(operand.ty);
        self.sema.ensure_pointee_layout(ty);
        HirExpr {
            kind: HirExprKind::Cast {
                kind,
                operand: Box::new(operand),
            },
            ty,
            span,
        }
    }

    /// The tuple type `src` and the element type of `dst`, an array or vector
    /// of as many elements as `src` has fields.
    fn tuple_to_array(&self, src: TypeId, dst: TypeId) -> Option<(Rc<StructInfo>, TypeId, bool)> {
        let TypeKind::Struct(s) = self.sema.types.get(src) else {
            return None;
        };
        let (len, elem, vector) = match self.sema.types.get(dst) {
            TypeKind::Array(a) => (a.len, a.child, false),
            TypeKind::Vector(v) => (u64::from(v.len), v.child, true),
            _ => return None,
        };
        (s.is_tuple && len == s.fields.len() as u64).then(|| (s.clone(), elem, vector))
    }

    /// The array `expr` as the array type `dst_ty` of `len` elements of
    /// `child`, each element coerced.
    fn coerce_array_elems(
        &mut self,
        expr: HirExpr,
        dst_ty: TypeId,
        len: u64,
        child: TypeId,
    ) -> HirExpr {
        let (span, src_ty) = (expr.span, expr.ty);
        let tmp = self.alloc_local(String::from("__array"), src_ty, false, None, span);
        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(expr),
            span,
        };
        let mut elems = Vec::with_capacity(len as usize);
        for i in 0..len {
            let base = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: src_ty,
                span,
            };
            let e = self.extract_destructure_elem(base, src_ty, i as usize, span);
            elems.push(self.coerce_hir(e, child));
        }
        let result = self.array_init(elems, dst_ty, span);
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(result)),
                ty: dst_ty,
                span,
            }),
            ty: dst_ty,
            span,
        }
    }

    /// A pointer to a tuple coerced to a slice, as Zig's
    /// `coerceTupleToSlicePtrs`: the tuple loaded, coerced to an array and
    /// referenced. A tuple of `comptime` fields is a constant array; another
    /// is copied to a temporary. `None` for any other pointer coercion.
    fn coerce_tuple_ptr(
        &mut self,
        expr: HirExpr,
        (sp, dp): (&PtrTypeInfo, &PtrTypeInfo),
        dst_ty: TypeId,
    ) -> Option<HirExpr> {
        let span = expr.span;
        let TypeKind::Struct(st) = self.sema.types.get(sp.child).clone() else {
            return None;
        };
        let n = st.fields.len() as u64;
        if !(st.is_tuple && sp.size == PtrSize::One && dp.size == PtrSize::Slice) {
            return None;
        }
        let arr = (self.sema.types).intern_array(n, dp.child, dp.sentinel);
        if !dp.is_const && n > 0 {
            let name = self.sema.types.type_name(dst_ty);
            let msg = format!("cannot cast pointer to tuple to `{name}`");
            let note = (
                span,
                String::from("pointers to tuples can only coerce to constant pointers"),
            );
            self.sema.err_with_notes(self.file, span, &msg, vec![note]);
            return Some(self.void_expr(span));
        }
        let aptr = self.sema.types.intern_one_ptr(arr, true);
        let known: Option<Vec<ComptimeVal>> = (st.fields.iter())
            .map(|f| {
                f.comptime_val_idx
                    .filter(|_| f.is_comptime)
                    .map(|ci| self.sema.comptime_defaults[ci].val.clone())
            })
            .collect();
        let ptr = match known {
            Some(vals) => {
                let tuple = TypedComptime::new(sp.child, ComptimeVal::Struct(vals.into()));
                let a = self.sema.coerce_comptime(self.file, span, tuple, arr);
                let ptr = ComptimePtr::Const {
                    val: Box::new(a.val),
                    ty: arr,
                };
                // Keep the element values and length on the checked slice.
                // Even an empty tuple can coerce to several element types.
                let value = ComptimeVal::Slice {
                    ptr,
                    len: n as usize,
                };
                let slice = self.comptime_to_hir(TypedComptime::new(dst_ty, value), None, span);
                return Some(followed_by(expr, slice, span));
            }
            None => {
                let loaded = HirExpr {
                    kind: HirExprKind::Deref(Box::new(expr)),
                    ty: sp.child,
                    span,
                };
                let value = self.coerce_hir(loaded, arr);
                let tmp = self.alloc_local(String::from("__tuple_array"), arr, false, None, span);
                let init = HirStmt::InitLocal {
                    local: tmp,
                    value: Some(value),
                    span,
                };
                let local = HirExpr {
                    kind: HirExprKind::Local(tmp),
                    ty: arr,
                    span,
                };
                let addr = HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(local)),
                    ty: aptr,
                    span,
                };
                let block = HirBlock {
                    label: None,
                    stmts: vec![init],
                    result: Some(Box::new(addr)),
                    ty: aptr,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::Block(block),
                    ty: aptr,
                    span,
                }
            }
        };
        Some(self.coerce_hir(ptr, dst_ty))
    }

    /// A tuple coerced to an array or vector of as many elements: each its
    /// field coerced to the element type, a `comptime` field's value taken
    /// from the tuple type, which gives it no storage.
    fn coerce_tuple_to_array(
        &mut self,
        expr: HirExpr,
        dst_ty: TypeId,
        (s, elem, vector): (Rc<StructInfo>, TypeId, bool),
    ) -> HirExpr {
        let (span, src_ty) = (expr.span, expr.ty);
        let tmp = self.alloc_local(String::from("__tuple"), src_ty, false, None, span);
        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(expr),
            span,
        };
        let mut elems = Vec::with_capacity(s.fields.len());
        for (field_idx, f) in s.fields.iter().enumerate() {
            let v = match f.comptime_val_idx.filter(|_| f.is_comptime) {
                Some(ci) => {
                    let cv = self.sema.comptime_defaults[ci].clone();
                    self.comptime_to_hir(cv, Some(elem), span)
                }
                None => {
                    let base = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: src_ty,
                        span,
                    };
                    let base = Box::new(base);
                    let kind = HirExprKind::Field { base, field_idx };
                    HirExpr {
                        kind,
                        ty: f.ty,
                        span,
                    }
                }
            };
            elems.push(self.coerce_hir(v, elem));
        }
        let result = match vector {
            true => HirExpr {
                kind: HirExprKind::VectorInit(elems),
                ty: dst_ty,
                span,
            },
            false => self.array_init(elems, dst_ty, span),
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(result)),
                ty: dst_ty,
                span,
            }),
            ty: dst_ty,
            span,
        }
    }

    /// Coerce a branch, handler or break result while its captures are still in scope.
    pub(super) fn check_branch(&mut self, value: HirExpr, result: Option<TypeId>) -> HirExpr {
        match self.result_type(result) {
            Some(t) => self.coerce_hir(value, t),
            None => value,
        }
    }

    /// Resolve a coercion from the checked operand alone, including values
    /// known only after the operand's effects.
    pub(super) fn coerce_hir(&mut self, mut value: HirExpr, dst: TypeId) -> HirExpr {
        if self.sema.types.is_array_ptr(dst) {
            value = self.slice_array_pointer(value);
        }
        if value.ty == dst || value.ty == TypeId::NORETURN {
            return value;
        }
        self.sema.note_error_flow(value.ty, dst);
        if matches!(value.kind, HirExprKind::EnumLiteral(_)) {
            value = self.coerce_enum_literal(value, dst);
            if value.ty == dst {
                return value;
            }
        }
        if self.coerce_block_result(&mut value, dst) {
            return value;
        }
        let span = value.span;
        let notes = self.sema.ptr_coercion_notes(value.ty, dst);
        if !notes.is_empty() {
            let (d, s) = (
                self.sema.types.type_name(dst),
                self.sema.types.type_name(value.ty),
            );
            let msg = format!("expected type `{d}`, found `{s}`");
            let notes = notes.into_iter().map(|n| (span, n)).collect();
            self.sema.err_with_notes(self.file, span, &msg, notes);
            return value;
        }
        let (mut num_src, mut num_dst) = (value.ty, dst);
        let t = &self.sema.types;
        let wraps = |k: &TypeKind| matches!(k, TypeKind::ErrorUnion { .. } | TypeKind::Optional(_));
        while !wraps(t.get(value.ty)) {
            match t.get(num_dst) {
                TypeKind::ErrorUnion { payload, .. } => num_dst = *payload,
                TypeKind::Optional(child) => num_dst = *child,
                _ => break,
            }
        }
        let target = num_dst;
        // Arrays coerce by their elements' types; a vector coerces element
        // by element, as Zig's `coerceArrayLike`, which reports the elements.
        let elem = |k: &TypeKind| match k {
            TypeKind::Array(a) => Some((a.child, false)),
            TypeKind::Vector(v) => Some((v.child, true)),
            _ => None,
        };
        let mut elementwise = false;
        while let (Some((a, av)), Some((b, bv))) = (elem(t.get(num_src)), elem(t.get(num_dst))) {
            (num_src, num_dst) = (a, b);
            elementwise |= av || bv;
        }
        let enum_union = matches!(t.get(value.ty), TypeKind::Enum(_))
            && matches!(t.get(target), TypeKind::Union(_));
        // A widening is exact but for a signaling NaN, which Zig's round trip rejects.
        let widening =
            t.float_bits(value.ty).is_some() && t.float_bits(value.ty) < t.float_bits(target);
        let literal = matches!(
            value.kind,
            HirExprKind::Int(_)
                | HirExprKind::Float(_)
                | HirExprKind::WideInt(_)
                | HirExprKind::Undef
        );
        // A tuple with only comptime fields already holds each element
        // evaluated in its own result location. Re-evaluating its syntax
        // without that context would lose the types of declaration and
        // container literals.
        let tuple = matches!(t.get(value.ty), TypeKind::Struct(s)
            if s.is_tuple && s.fields.iter().any(|f| !f.is_comptime))
            && matches!(
                t.get(target),
                TypeKind::Struct(_) | TypeKind::Array(_) | TypeKind::Vector(_)
            );
        let accepted = self.sema.coercion_ok(value.ty, dst, literal);
        if accepted && !tuple {
            if widening
                && !literal
                && let Some(v) = self.const_value(&value)
            {
                let cv = TypedComptime::new(value.ty, v);
                self.sema.coerce_comptime(self.file, span, cv, target);
            }
            return self.lower_coercion(value, dst);
        }
        if self.sema.coercion_ok(value.ty, dst, true)
            && let Some(cv) = self.known_operand(&value)
        {
            let c = match target == dst {
                true => self.sema.coerce_comptime(self.file, span, cv, target),
                false => self
                    .sema
                    .coerce_comptime_payload(self.file, span, cv, (target, dst)),
            };
            let result = Self::after_operand(value, self.folded_operand(c, span));
            return if target == dst {
                result
            } else {
                // The folded value already has the payload type. Lower the
                // enclosing optional or error union directly. Checking the
                // same known payload against the wrapper again can repeat
                // the identical coercion without consuming a layer.
                self.lower_coercion(result, dst)
            };
        }
        if accepted || enum_union {
            // enum_to_union reports the fields which require an operand.
            return self.lower_coercion(value, dst);
        }
        let (s, d) = if elementwise && self.sema.number_coercion(num_src, num_dst) == Some(false) {
            (num_src, num_dst)
        } else {
            (value.ty, dst)
        };
        self.sema.err_coercion(self.file, span, s, d);
        HirExpr {
            kind: HirExprKind::Undef,
            ty: dst,
            span,
        }
    }

    /// A slice with a known length can be dereferenced as a pointer to
    /// an array. Retain the slice expression to evaluate its pointer once.
    pub(super) fn slice_array_pointer(&mut self, value: HirExpr) -> HirExpr {
        if self.sema.types.is_slice(value.ty)
            && let Some(len) = self.known_slice_len(&value)
            && let Some(ty) = self.sema.types.slice_array_ptr(value.ty, len)
        {
            return HirExpr {
                span: value.span,
                kind: HirExprKind::SlicePtr(Box::new(value)),
                ty,
            };
        }
        value
    }

    pub(super) fn known_slice_len(&self, value: &HirExpr) -> Option<usize> {
        match &value.kind {
            HirExprKind::SliceInit { len, .. } => self.known_operand(len)?.as_usize(),
            // Empty slices and slices of zero-sized elements can retain
            // their static representation. The length word is independent
            // of any relocation on the address.
            HirExprKind::ConstAggregate { bytes, .. } if self.sema.types.is_slice(value.ty) => {
                let types = &self.sema.types;
                let word = types.target.ptr_width_bytes();
                let len = deserialize_comptime(types, TypeId::USIZE, bytes.get(word..)?)?;
                usize::try_from(len.as_int()?).ok()
            }
            HirExprKind::Block(b) if b.label.is_none() => {
                self.known_slice_len(b.result.as_deref()?)
            }
            _ => match self.constant_operand(value)?.val {
                ComptimeVal::Slice { len, .. } => Some(len),
                ComptimeVal::Bytes(data) => Some(data.len()),
                _ => None,
            },
        }
    }

    /// Coerces what `expr` yields to `dst_ty`, its result and the operands
    /// of the `break`s to it, when `expr` is a block yielding a comptime
    /// number, `null`, `undefined` or an enum literal, or `dst_ty` is a
    /// comptime-only type; whether it was one. The block's statements stay.
    fn coerce_block_result(&mut self, expr: &mut HirExpr, dst_ty: TypeId) -> bool {
        let HirExprKind::Block(b) = &mut expr.kind else {
            return false;
        };
        let literal_ty = matches!(
            expr.ty,
            TypeId::COMPTIME_INT
                | TypeId::COMPTIME_FLOAT
                | TypeId::NULL
                | TypeId::UNDEFINED
                | TypeId::ENUM_LITERAL
        );
        if !(literal_ty || b.label.is_none() && self.sema.comptime_only(dst_ty))
            || (b.result.is_none() && b.label.is_none())
        {
            return false;
        }
        if let Some(r) = b.result.take() {
            b.result = Some(Box::new(self.coerce_hir(*r, dst_ty)));
        }
        if let Some(lid) = b.label {
            self.coerce_breaks_in_stmts(&mut b.stmts, lid, dst_ty);
        }
        (b.ty, expr.ty) = (dst_ty, dst_ty);
        true
    }

    /// An enum literal under `tt`: a field of an enum, a void field of a
    /// union, a declaration of a container (a decl literal), or one of
    /// these wrapped in an optional or error union. Any other `tt` keeps it.
    /// The comptime-known value of `e`: a constant, or a `const` local
    /// initialized with one.
    pub(super) fn const_value(&self, e: &HirExpr) -> Option<ComptimeVal> {
        match &e.kind {
            HirExprKind::Int(v) => Some(ComptimeVal::Int(*v)),
            HirExprKind::Float(v) => Some(ComptimeVal::Float(*v)),
            HirExprKind::Comptime(v) => Some(v.clone()),
            HirExprKind::Local(id) if !self.locals[id.0 as usize].is_var => {
                match self.lookup_local(&self.locals[id.0 as usize].name)? {
                    LocalEntry::Runtime {
                        id: bound,
                        comptime_val: Some(cv),
                        ..
                    } if bound == *id && !matches!(cv.val, ComptimeVal::RuntimeValue) => {
                        Some(cv.val)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The enum value `expr` as the union `dst_ty`, by [`Sema::enum_to_union`](super::super::Sema::enum_to_union).
    fn coerce_enum_to_union(&mut self, expr: HirExpr, dst_ty: TypeId) -> HirExpr {
        let span = expr.span;
        let val = self.const_value(&expr);
        let kind = match (self.sema).enum_to_union(self.file, span, (expr.ty, val.as_ref()), dst_ty)
        {
            EnumToUnion::Field(field_idx) => HirExprKind::UnionInit {
                field_idx,
                payload: None,
            },
            EnumToUnion::Runtime => HirExprKind::Cast {
                kind: HirCastKind::BitCast,
                operand: Box::new(expr),
            },
            EnumToUnion::Invalid => HirExprKind::Undef,
        };
        HirExpr {
            kind,
            ty: dst_ty,
            span,
        }
    }

    pub(super) fn coerce_enum_literal(&mut self, lit: HirExpr, tt: TypeId) -> HirExpr {
        let (HirExprKind::EnumLiteral(name), span) = (&lit.kind, lit.span) else {
            return lit;
        };
        let name = name.clone();
        let scope = self.sema.types.decl_literal_scope(tt);
        if let Some(tcid) = self.sema.types.container_id_of(scope) {
            self.sema.ensure_container_fields(tcid);
            let at = (self.file, literal_name_span(span));
            if let Some(binding) = self.sema.resolve_member(tcid, &name, at) {
                return self.binding_to_hir(binding, Some(tt), span);
            }
        }
        let (kind, wrap) = match self.sema.types.get(tt).clone() {
            TypeKind::Enum(e) => match e.fields.iter().find(|f| f.name == name) {
                Some(f) => {
                    let cv = TypedComptime::new(tt, f.value().clone());
                    return self.comptime_to_hir(cv, None, span);
                }
                None => ("enum", None),
            },
            TypeKind::Union(u) => {
                match u.tag_ty.filter(|_| u.fields.iter().any(|f| f.name == name)) {
                    Some(tag_ty) => {
                        let lit = HirExpr {
                            kind: lit.kind,
                            ty: tag_ty,
                            span,
                        };
                        let lit = self.coerce_enum_literal(lit, tag_ty);
                        return self.coerce_enum_to_union(lit, tt);
                    }
                    None => ("union", None),
                }
            }
            TypeKind::Struct(_) => ("struct", None),
            TypeKind::Optional(inner) => ("", Some((inner, true))),
            TypeKind::ErrorUnion { payload, .. } => ("", Some((payload, false))),
            _ => return lit,
        };
        if let Some((inner, optional)) = wrap {
            let inner = Box::new(self.coerce_enum_literal(lit, inner));
            let kind = match optional {
                true => HirExprKind::OptionalWrap(inner),
                false => HirExprKind::ErrorUnionOk(inner),
            };
            return HirExpr { kind, ty: tt, span };
        }
        let tn = self.sema.types.type_name(tt);
        let msg = format!("{kind} `{tn}` has no member named `{name}`");
        let note = (tt, None, format!("{kind} declared here"));
        (self.sema).err_with_decl_notes(self.file, span, &msg, [note]);
        HirExpr {
            kind: HirExprKind::Undef,
            ty: tt,
            span,
        }
    }

    /// `expr` coerced to `payload`, the payload of the optional or error
    /// union `dst_ty`. A failure is a mismatch with `dst_ty`, as Zig's
    /// `coerceExtra` tries the payload without reporting; the pointer notes
    /// of one `coerce_hir` reported for `dst_ty` already.
    fn coerce_payload(&mut self, expr: HirExpr, payload: TypeId, dst_ty: TypeId) -> HirExpr {
        let (src_ty, span) = (expr.ty, expr.span);
        let cp = self.sema.checkpoint();
        let c = self.coerce_hir(expr, payload);
        if self.sema.reported_since(cp) {
            self.sema.rollback(cp);
            if self.sema.ptr_coercion_notes(src_ty, dst_ty).is_empty() {
                self.sema.err_coercion(self.file, span, src_ty, dst_ty);
            }
        }
        c
    }

    /// Lower an admitted coercion. Elements and payloads are themselves
    /// coerced, with their own result locations.
    fn lower_coercion(&mut self, expr: HirExpr, dst_ty: TypeId) -> HirExpr {
        let span = expr.span;
        if expr.ty == TypeId::UNDEFINED {
            return HirExpr {
                kind: HirExprKind::Undef,
                ty: dst_ty,
                span,
            };
        }
        if matches!(expr.kind, HirExprKind::Undef) && !self.sema.wraps_payload(expr.ty, dst_ty) {
            return HirExpr {
                kind: HirExprKind::Undef,
                ty: dst_ty,
                span,
            };
        }

        // Keep the operand's load width when an integer becomes a C pointer.
        if self.sema.types.is_c_ptr(dst_ty)
            && matches!(self.sema.types.get(expr.ty), TypeKind::Int { .. })
        {
            return self.checked_ptr_cast(HirCastKind::PtrFromInt, expr, dst_ty, span);
        }

        // `null` -> `?T`
        if expr.ty == TypeId::NULL && matches!(self.sema.types.get(dst_ty), TypeKind::Optional(_)) {
            return HirExpr {
                kind: HirExprKind::Null,
                ty: dst_ty,
                span,
            };
        }

        // `T` -> `?T`, `?T` -> `??T`; a C pointer's null is the optional's.
        if let TypeKind::Optional(inner) = self.sema.types.get(dst_ty).clone()
            && (!matches!(self.sema.types.get(expr.ty), TypeKind::Optional(_))
                || self.sema.optional_wraps_optional(dst_ty, expr.ty))
        {
            let c = match self.sema.types.get(expr.ty) {
                TypeKind::Pointer(p) if p.size == PtrSize::C => HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToPtr,
                        operand: Box::new(expr),
                    },
                    ty: inner,
                    span,
                },
                _ => self.coerce_payload(expr, inner, dst_ty),
            };
            return HirExpr {
                kind: HirExprKind::OptionalWrap(Box::new(c)),
                ty: dst_ty,
                span,
            };
        }

        // `Error` -> `E!T` or `T` -> `E!T`
        if let TypeKind::ErrorUnion { payload, .. } = self.sema.types.get(dst_ty).clone() {
            if matches!(
                self.sema.types.get(expr.ty),
                TypeKind::ErrorSet(_) | TypeKind::AnyError
            ) {
                return HirExpr {
                    kind: HirExprKind::ErrorUnionErr(Box::new(expr)),
                    ty: dst_ty,
                    span,
                };
            }
            if !matches!(self.sema.types.get(expr.ty), TypeKind::ErrorUnion { .. }) {
                let c = self.coerce_payload(expr, payload, dst_ty);
                return HirExpr {
                    kind: HirExprKind::ErrorUnionOk(Box::new(c)),
                    ty: dst_ty,
                    span,
                };
            }
            // `E1!T1` to `E2!T2` keeps its bits when `T1` is `T2` in memory; an
            // error union the payload takes is the payload, as Zig's `T` to `E!T`.
            if let TypeKind::ErrorUnion { payload: sp, .. } = self.sema.types.get(expr.ty).clone()
                && !self.sema.in_memory(payload, sp, false)
                && self.sema.in_memory(payload, expr.ty, false)
            {
                let c = self.coerce_hir(expr, payload);
                return HirExpr {
                    kind: HirExprKind::ErrorUnionOk(Box::new(c)),
                    ty: dst_ty,
                    span,
                };
            }
            if !self.sema.in_memory(dst_ty, expr.ty, false) {
                self.sema.err_coercion(self.file, span, expr.ty, dst_ty);
            }
            return HirExpr {
                kind: expr.kind,
                ty: dst_ty,
                span,
            };
        }

        // A known union contributes its declared tag, including a
        // non-sequential discriminant, without materializing its payload.
        if let TypeKind::Union(u) = self.sema.types.get(expr.ty)
            && u.tag_ty == Some(dst_ty)
        {
            if let Some(known) = self.known_operand(&expr)
                && matches!(known.val, ComptimeVal::Union { .. })
            {
                let tag = self.sema.switch_tag(&known);
                return Self::after_operand(expr, self.folded_operand(tag, span));
            }
            return HirExpr {
                kind: HirExprKind::UnionTag(Box::new(expr)),
                ty: dst_ty,
                span,
            };
        }

        if matches!(self.sema.types.get(expr.ty), TypeKind::Enum(_))
            && matches!(self.sema.types.get(dst_ty), TypeKind::Union(_))
        {
            return self.coerce_enum_to_union(expr, dst_ty);
        }

        // `*[N]T` -> `[]T` or `[*]T` or `[*c]T`
        if let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) {
            if let Some(c) = self.coerce_tuple_ptr(expr.clone(), (&sp, &dp), dst_ty) {
                return c;
            }
            if sp.size == PtrSize::One
                && dp.size == PtrSize::Slice
                && let TypeKind::Array(a) = self.sema.types.get(sp.child).clone()
            {
                let mptr = self
                    .sema
                    .types
                    .intern_many_ptr(dp.child, dp.is_const, dp.sentinel);
                return HirExpr {
                    kind: HirExprKind::SliceInit {
                        ptr: Box::new(HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::PtrToPtr,
                                operand: Box::new(expr),
                            },
                            ty: mptr,
                            span,
                        }),
                        len: Box::new(HirExpr {
                            kind: HirExprKind::Int(i128::from(a.len)),
                            ty: TypeId::USIZE,
                            span,
                        }),
                    },
                    ty: dst_ty,
                    span,
                };
            }
            // `[:s]T` -> `[*:s]T` and `[:0]T` -> `[*c]T`: the slice's pointer.
            let to_ptr = match dp.size {
                PtrSize::Many => sp.sentinel.is_some() && sp.sentinel == dp.sentinel,
                PtrSize::C => sp.sentinel == Some(Sentinel::ZERO),
                _ => false,
            };
            if sp.size == PtrSize::Slice && to_ptr {
                let many = PtrTypeInfo {
                    size: PtrSize::Many,
                    ..sp
                };
                let ptr = HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(expr)),
                    ty: self.sema.types.intern_ptr(many),
                    span,
                };
                return self.coerce_hir(ptr, dst_ty);
            }
            if sp.size == PtrSize::Slice && dp.size == PtrSize::Slice {
                // `[]T` -> `[]const T` or `[:0]T` -> `[]T`: identical layout
                return HirExpr {
                    kind: expr.kind,
                    ty: dst_ty,
                    span,
                };
            }
            if sp.size != PtrSize::Slice && dp.size != PtrSize::Slice {
                // The safe modes check a C pointer for null, as Zig's
                // `coerceCompatiblePtrs`.
                if sp.size == PtrSize::C && !dp.is_allowzero {
                    return self.checked_ptr_cast(HirCastKind::PtrCast, expr, dst_ty, span);
                }
                return HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToPtr,
                        operand: Box::new(expr),
                    },
                    ty: dst_ty,
                    span,
                };
            }
        }

        if let Some(shape) = self.tuple_to_array(expr.ty, dst_ty) {
            return self.coerce_tuple_to_array(expr, dst_ty, shape);
        }
        if let (TypeKind::Struct(src), TypeKind::Struct(dst)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) && src.is_tuple
            && dst.is_tuple
        {
            return self.coerce_tuple_to_tuple(expr, &src, &dst, dst_ty);
        }

        // `[N]A` -> `[N]B` coerces each element, as Zig's `coerceArrayLike`.
        if let (TypeKind::Array(sa), TypeKind::Array(da)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) {
            if sa.len != da.len || da.sentinel.is_some_and(|d| sa.sentinel != Some(d)) {
                self.sema.err_coercion(self.file, span, expr.ty, dst_ty);
            } else if sa.child != da.child {
                return self.coerce_array_elems(expr, dst_ty, sa.len, da.child);
            }
        }

        // `[N]A` <-> `@Vector(N, B)`, as Zig's `coerceArrayLike`: the lengths
        // match, and an element that is not `B` in memory is coerced.
        let array_like = |t: &TypeKind| match t {
            TypeKind::Array(a) => Some((a.len, a.child, false)),
            TypeKind::Vector(v) => Some((u64::from(v.len), v.child, true)),
            _ => None,
        };
        if let (Some((sl, sc, sv)), Some((dl, dc, dv))) = (
            array_like(self.sema.types.get(expr.ty)),
            array_like(self.sema.types.get(dst_ty)),
        ) && sv != dv
        {
            if sl != dl {
                self.sema.err_coercion(self.file, span, expr.ty, dst_ty);
            }
            let bitcast = |e: HirExpr, ty| HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::BitCast,
                    operand: Box::new(e),
                },
                ty,
                span,
            };
            // A vector has no lane for an array's trailing sentinel.
            if self.sema.in_memory(dc, sc, false)
                && !matches!(self.sema.types.get(expr.ty), TypeKind::Array(a) if a.sentinel.is_some())
            {
                return bitcast(expr, dst_ty);
            }
            let array = self.sema.types.intern_array(sl, dc, None);
            return match dv {
                true => {
                    let elems = self.coerce_array_elems(expr, array, sl, dc);
                    bitcast(elems, dst_ty)
                }
                false => {
                    let src = self.sema.types.intern_array(sl, sc, None);
                    self.coerce_array_elems(bitcast(expr, src), dst_ty, sl, dc)
                }
            };
        }

        // `@Vector(N, A)` -> `@Vector(N, B)`: each element widens, or an
        // integer converts to a float holding its precision.
        if let (TypeKind::Vector(sv), TypeKind::Vector(dv)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) && sv.len == dv.len
        {
            let t = &self.sema.types;
            let kind = if t.is_int(sv.child) && t.is_int(dv.child) {
                Some(HirCastKind::IntToInt)
            } else if t.is_float(sv.child) && t.is_float(dv.child) {
                Some(HirCastKind::FloatToFloat)
            } else if t.is_int(sv.child) && t.is_float(dv.child) {
                Some(HirCastKind::IntToFloat)
            } else {
                None
            };
            if let Some(kind) = kind {
                return HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(expr),
                    },
                    ty: dst_ty,
                    span,
                };
            }
        }

        // A numeric literal takes the same precision and range checks
        // as an operand evaluated wholly at comptime.
        let t = &self.sema.types;
        if (t.is_int(expr.ty) || t.is_float(expr.ty)) && (t.is_int(dst_ty) || t.is_float(dst_ty)) {
            let literal = match &expr.kind {
                HirExprKind::Int(i) => Some(ComptimeVal::Int(*i)),
                HirExprKind::WideInt(i) => Some(ComptimeVal::from_big(i.clone())),
                HirExprKind::Float(f) => Some(ComptimeVal::Float(*f)),
                _ => None,
            };
            if let Some(v) = literal {
                let cv = TypedComptime::new(expr.ty, v);
                let c = self.sema.coerce_comptime(self.file, span, cv, dst_ty);
                return self.comptime_to_hir(c, None, span);
            }
            let kind = if t.is_int(dst_ty) {
                HirCastKind::IntToInt
            } else if t.is_int(expr.ty) {
                HirCastKind::IntToFloat
            } else {
                HirCastKind::FloatToFloat
            };
            return HirExpr {
                kind: HirExprKind::Cast {
                    kind,
                    operand: Box::new(expr),
                },
                ty: dst_ty,
                span,
            };
        }
        if matches!(self.sema.types.get(expr.ty), TypeKind::ErrorSet(_))
            && dst_ty == TypeId::ANYERROR
        {
            return HirExpr {
                kind: expr.kind,
                ty: dst_ty,
                span,
            };
        }
        HirExpr { ty: dst_ty, ..expr }
    }
}
