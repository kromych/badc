//! Storage and HIR representation of constant values.

use super::super::comptime_val::*;
use super::{FnAnalyzer, literal_val};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// The constant global that holds the aggregate constant `cv` at run
    /// time, for the container-level declaration `decl` of this scope or
    /// for a local: its places are that global's, at comptime too.
    pub(super) fn const_global_expr(
        &mut self,
        cv: &TypedComptime,
        decl: Option<&str>,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<HirExpr> {
        self.sema.ensure_type_laid_out(cv.ty);
        if !self.sema.types.is_aggregate(cv.ty) || target_ty.is_some_and(|t| t != cv.ty) {
            return None;
        }
        let owner = decl.and_then(|n| self.sema.declaring_container(self.cid, n));
        let slot = match (owner, decl) {
            (Some(owner), Some(name)) => self.sema.decl_const_slot(owner, name, cv)?,
            _ => self.sema.const_slot(cv)?,
        };
        let id = self.sema.const_slot_global(slot, self.file, span);
        Some(HirExpr {
            kind: HirExprKind::Global(id),
            ty: cv.ty,
            span,
        })
    }

    /// The constant global that holds the comptime-known value of the
    /// `const` local `id`: the one for its aggregate value, or its own when
    /// it states an alignment.
    pub(super) fn local_const_global(
        &mut self,
        id: LocalId,
        cv: &TypedComptime,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<HirExpr> {
        if self.locals[id.0 as usize].align.is_none() {
            return self.const_global_expr(cv, None, target_ty, span);
        }
        if target_ty.is_some_and(|t| t != cv.ty) {
            return None;
        }
        let slot = self.aligned_const_slot(id, cv)?;
        let gid = self.sema.const_slot_global(slot, self.file, span);
        Some(HirExpr {
            kind: HirExprKind::Global(gid),
            ty: cv.ty,
            span,
        })
    }

    /// The constant slot of the `const` local `id` that states an alignment
    /// and holds the comptime-known `cv`, made on first use.
    pub(super) fn aligned_const_slot(&mut self, id: LocalId, cv: &TypedComptime) -> Option<u32> {
        let align = self.locals[id.0 as usize].align?;
        if let Some(&slot) = self.aligned_const_slots.get(&id.0) {
            return Some(slot);
        }
        if !self.sema.const_representable(cv) {
            return None;
        }
        let slot = self.sema.heap.alloc_const(cv.ty, cv.val.clone());
        self.sema.heap.set_align(slot, align);
        self.aligned_const_slots.insert(id.0, slot);
        Some(slot)
    }

    /// `cv`, a pointer into a constant slot made a pointer into the constant
    /// global that the slot lowers to.
    fn const_ptr_as_global(&mut self, cv: TypedComptime, span: Span) -> TypedComptime {
        let (slot, path, offset, len) = match &cv.val {
            // A pointer to a constant object retains its typed elements,
            // even if erased or if some elements require relocations.
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty })
                if let Some(slot) = self
                    .sema
                    .const_slot(&TypedComptime::new(*ty, (**val).clone())) =>
            {
                (slot, Vec::new(), 0, None)
            }
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                (*slot, path.clone(), *offset, None)
            }
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                len,
            } => (*slot, path.clone(), *offset, Some(*len)),
            _ => return cv,
        };
        let heap = &self.sema.heap;
        let Some(at) = (heap.is_const(slot))
            .then(|| heap.place_offset(&self.sema.types, slot, &path, offset))
            .flatten()
        else {
            return cv;
        };
        let id = self.sema.const_slot_global(slot, self.file, span);
        let ptr = ComptimePtr::Global { id, offset: at };
        let val = match len {
            Some(len) => ComptimeVal::Slice { ptr, len },
            None => ComptimeVal::Ptr(ptr),
        };
        TypedComptime::new(cv.ty, val)
    }

    /// A `*const T` to the first element of `cv`, the comptime-known sequence
    /// `expr` gives with `elem` its element type, sentinel and length: the
    /// address `expr` has at run time, which pointers taken into it share,
    /// none for a sequence in a comptime variable. With it, the comptime
    /// pointer to the sequence when there is one.
    pub(super) fn inline_seq_base(
        &mut self,
        expr: ExprId,
        cv: TypedComptime,
        elem: (TypeId, Option<Sentinel>, usize),
        span: Span,
    ) -> (Option<HirExpr>, Option<TypedComptime>) {
        let (ety, sent, len) = elem;
        let addr = if matches!(self.sema.types.get(cv.ty), TypeKind::Pointer(_)) {
            Some(cv.clone())
        } else {
            let slots = self.current_comptime_slots();
            let cp = self.sema.begin_speculation();
            let a = (self.sema).eval_comptime_addr_of(self.file, self.cid, slots, expr);
            let a = a.filter(|_| !self.sema.reported_since(cp));
            self.sema.end_speculation(cp, a.is_some());
            a.filter(|a| !a.val.refs_comptime_var(&self.sema.heap))
        };
        if addr
            .as_ref()
            .is_some_and(|a| a.val.refs_comptime_var(&self.sema.heap))
        {
            return (None, addr);
        }
        let seq = addr.clone();
        let ptr = match addr {
            Some(a) if self.sema.types.is_slice(a.ty) => {
                let mptr = self.sema.types.intern_many_ptr(ety, true, sent);
                let slice = self.comptime_to_hir(a, None, span);
                HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(slice)),
                    ty: mptr,
                    span,
                }
            }
            Some(a) => self.comptime_to_hir(a, None, span),
            None => self.const_seq_ptr(ety, sent, &cv.val, len, span),
        };
        let base = HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrToPtr,
                operand: Box::new(ptr),
            },
            ty: self.sema.types.intern_one_ptr(ety, true),
            span,
        };
        (Some(base), seq)
    }

    /// A load from a known immutable place. An address in the HIR keeps
    /// its original object, including the slot of a named constant.
    pub(super) fn constant_pointee(&self, ptr: &HirExpr, child: TypeId) -> Option<ComptimeVal> {
        let TypeKind::Pointer(p) = self.sema.types.get(ptr.ty) else {
            return None;
        };
        if p.is_volatile || p.child != child {
            return None;
        }
        match &ptr.kind {
            HirExprKind::AddrOf(h) if h.ty == child => Some(self.constant_operand(h)?.val),
            HirExprKind::ConstData { bytes, relocs, .. }
                if relocs.is_empty() && self.sema.types.int_info(child).is_some() =>
            {
                deserialize_comptime(&self.sema.types, child, bytes)
            }
            _ => {
                let val = self.constant_operand(ptr)?.val;
                match &val {
                    ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. })
                        if self.sema.heap.is_const(*slot) => {}
                    ComptimeVal::Ptr(ComptimePtr::Const { .. }) => {}
                    ComptimeVal::Ptr(ComptimePtr::Bytes { bytes, offset, .. })
                        if matches!(self.sema.types.get(child), TypeKind::Array(a)
                            if a.child == TypeId::U8 && bytes.len().checked_sub(*offset) == Some(a.len as usize)) =>
                        {}
                    _ => return None,
                }
                self.sema.read_comptime_ptr(&val, child)
            }
        }
    }

    /// An operand that can be folded without discarding side effects.
    pub(super) fn constant_operand(&self, e: &HirExpr) -> Option<TypedComptime> {
        let val = match &e.kind {
            HirExprKind::AddrOf(base) => ComptimeVal::Ptr(self.constant_place(base)?),
            HirExprKind::Void if e.ty == TypeId::VOID => ComptimeVal::Void,
            // An aggregate with an undefined field can still be projected
            // through another field, or sliced to its defined elements.
            HirExprKind::Undef => ComptimeVal::Undef,
            HirExprKind::Local(id) if self.locals[id.0 as usize].is_var => {
                one_possible_value(&self.sema.types, e.ty)?
            }
            HirExprKind::Cast {
                kind: HirCastKind::PtrToPtr,
                operand,
            } if matches!(self.sema.types.get(operand.ty), TypeKind::Pointer(_)) => {
                self.constant_operand(operand)?.val
            }
            HirExprKind::Splat { elem, .. } => match self.sema.types.get(e.ty) {
                TypeKind::Vector(v) => {
                    ComptimeVal::Vector(vec![self.constant_operand(elem)?.val; v.len as usize])
                }
                TypeKind::Array(a) => {
                    ComptimeVal::Array(vec![self.constant_operand(elem)?.val; a.len as usize])
                }
                _ => return None,
            },
            // A concrete function body remains a known value through an
            // optional wrap and unwrap. A function pointer is a distinct type.
            HirExprKind::FnAddr(id) if matches!(self.sema.types.get(e.ty), TypeKind::Fn(_)) => {
                ComptimeVal::FnConcrete(*id)
            }
            // In particular the function pointers in a constant vtable
            // have static addresses and can be serialized as relocations.
            HirExprKind::FnAddr(id) => ComptimeVal::Ptr(ComptimePtr::Fn(*id)),
            HirExprKind::ExternFnAddr(id) => ComptimeVal::Ptr(ComptimePtr::ExternFn(*id)),
            HirExprKind::Deref(ptr) => self.constant_pointee(ptr, e.ty)?,
            HirExprKind::Global(id) => self.sema.heap.global_const_value(*id)?.clone(),
            // A string or a folded byte sequence still denotes its own
            // whole object. Leave projected pointers and relocations alone.
            HirExprKind::ConstData { bytes, relocs, .. } if relocs.is_empty() => {
                let TypeKind::Pointer(ptr) = self.sema.types.get(e.ty) else {
                    return None;
                };
                if !ptr.is_const || ptr.is_volatile || ptr.size != PtrSize::One {
                    return None;
                }
                if bytes.is_empty()
                    && matches!(self.sema.types.get(ptr.child), TypeKind::Struct(s) if s.is_tuple && s.fields.is_empty())
                {
                    let ptr = ComptimePtr::Const {
                        ty: ptr.child,
                        val: Box::new(ComptimeVal::Struct(vec![])),
                    };
                    return Some(TypedComptime::new(e.ty, ComptimeVal::Ptr(ptr)));
                }
                let TypeKind::Array(a) = self.sema.types.get(ptr.child) else {
                    return None;
                };
                let nul_terminated = a.sentinel == Some(Sentinel::ZERO);
                let bytes = if nul_terminated {
                    bytes.strip_suffix(&[0])?
                } else if a.sentinel.is_none() {
                    bytes
                } else {
                    return None;
                };
                if a.child != TypeId::U8 || a.len != bytes.len() as u64 {
                    return None;
                }
                ComptimeVal::Ptr(ComptimePtr::Bytes {
                    bytes: bytes.to_vec(),
                    offset: 0,
                    nul_terminated,
                    within: None,
                })
            }
            HirExprKind::EnumLiteral(name) => ComptimeVal::EnumLiteral(name.clone()),
            HirExprKind::Null if matches!(self.sema.types.get(e.ty), TypeKind::Optional(_)) => {
                ComptimeVal::Optional(None)
            }
            HirExprKind::Null => ComptimeVal::Null,
            HirExprKind::OptionalUnwrap { base, .. } => {
                let ComptimeVal::Optional(Some(v)) = self.constant_operand(base)?.val else {
                    return None;
                };
                *v
            }
            HirExprKind::OptionalWrap(inner) => {
                ComptimeVal::Optional(Some(Box::new(self.constant_operand(inner)?.val)))
            }
            HirExprKind::ErrorUnionOk(inner) => {
                ComptimeVal::ErrorUnion(Ok(Box::new(self.constant_operand(inner)?.val)))
            }
            HirExprKind::ErrorUnionErr(inner) => {
                let ComptimeVal::Error(code) = self.constant_operand(inner)?.val else {
                    return None;
                };
                ComptimeVal::ErrorUnion(Err(code))
            }
            HirExprKind::ErrorCode(e) => ComptimeVal::Error(*e),
            HirExprKind::Field { base, field_idx } => {
                let ComptimeVal::Struct(fields) = self.constant_operand(base)?.val else {
                    return None;
                };
                fields.get(*field_idx)?.clone()
            }
            HirExprKind::StructInit(fields) => {
                let TypeKind::Struct(s) = self.sema.types.get(e.ty) else {
                    return None;
                };
                // Initializers run in source order. Field lookup, including
                // through a comptime receiver, uses declaration order.
                let mut values = vec![None; s.fields.len()];
                for (i, f) in s.fields.iter().enumerate() {
                    if let Some(ci) = f.comptime_val_idx.filter(|_| f.is_comptime) {
                        values[i] = Some(self.sema.comptime_defaults[ci].val.clone());
                    }
                }
                for (i, value) in fields {
                    values[*i] = Some(self.constant_operand(value)?.val);
                }
                ComptimeVal::Struct(values.into_iter().collect::<Option<_>>()?)
            }
            HirExprKind::ArrayInit { elems, .. } => {
                let values = elems.iter().map(|h| Some(self.constant_operand(h)?.val));
                ComptimeVal::Array(values.collect::<Option<_>>()?)
            }
            HirExprKind::UnionInit { field_idx, payload } => ComptimeVal::Union {
                field_idx: *field_idx,
                payload: Box::new(match payload {
                    Some(h) => self.constant_operand(h)?.val,
                    None => ComptimeVal::Void,
                }),
            },
            // A whole-array pointer coerces to a slice of its elements.
            HirExprKind::SliceInit { ptr, len }
                if let HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand,
                } = &ptr.kind
                    && let TypeKind::Pointer(p) = self.sema.types.get(operand.ty)
                    && p.size == PtrSize::One
                    && let TypeKind::Array(a) = self.sema.types.get(p.child)
                    && self.sema.list_elem_ty(e.ty) == Some(a.child)
                    && let Some(n) = self.constant_operand(len)?.as_usize()
                    && n as u64 == a.len =>
            {
                let ComptimeVal::Ptr(ptr) = self.constant_operand(operand)?.val else {
                    return None;
                };
                ComptimeVal::Slice { ptr, len: n }
            }
            HirExprKind::SlicePtr(base) => {
                let ComptimeVal::Slice { ptr, .. } = self.constant_operand(base)?.val else {
                    return None;
                };
                ptr.into_val()
            }
            HirExprKind::SliceLen(base) => {
                let len = match self.constant_operand(base)?.val {
                    ComptimeVal::Slice { len, .. } => len,
                    ComptimeVal::Bytes(bytes) => bytes.len(),
                    _ => return None,
                };
                ComptimeVal::Int(len as i128)
            }
            HirExprKind::VectorInit(lanes) => {
                let values = lanes
                    .iter()
                    .map(|lane| Some(self.constant_operand(lane)?.val));
                ComptimeVal::Vector(values.collect::<Option<_>>()?)
            }
            _ => literal_val(&e.kind).or_else(|| self.const_value(e))?,
        };
        (!val.holds_runtime()).then_some(TypedComptime::new(e.ty, val))
    }

    /// Preserve the value of a checked pointer cast for later comptime use.
    /// Its runtime cast still performs any required alignment and null checks.
    pub(super) fn initializer_value(&mut self, h: &HirExpr) -> Option<TypedComptime> {
        match &h.kind {
            // Evaluating the splat operand can have effects even for an empty array.
            HirExprKind::Splat { .. } if matches!(self.sema.types.get(h.ty), TypeKind::Array(a) if a.len == 0) => {
                Some(TypedComptime::new(h.ty, ComptimeVal::Array(vec![])))
            }
            HirExprKind::Block(b) if b.label.is_none() => {
                self.initializer_value(b.result.as_deref()?)
            }
            HirExprKind::Cast {
                kind: HirCastKind::PtrFromInt,
                operand,
            } => {
                let val = self.initializer_value(operand)?;
                Some(self.sema.pointer_from_integer(val, h.ty))
            }
            HirExprKind::Cast {
                kind: HirCastKind::PtrCast,
                operand,
            } => {
                let val = self.initializer_value(operand)?;
                self.sema
                    .cast_known_pointer(self.file, h.span, "ptrCast", val, h.ty)
            }
            HirExprKind::Cast {
                kind: HirCastKind::IntToInt,
                operand,
            } if self.sema.types.is_int(h.ty) && self.sema.types.is_int(operand.ty) => {
                let val = self.initializer_value(operand)?;
                Some(self.sema.coerce_comptime(self.file, h.span, val, h.ty))
            }
            HirExprKind::OptionalUnwrap { base, .. } => {
                let ComptimeVal::Optional(Some(value)) = self.initializer_value(base)?.val else {
                    return None;
                };
                Some(TypedComptime::new(h.ty, *value))
            }
            HirExprKind::SliceInit { ptr, len }
                if let HirExprKind::Cast {
                    kind: HirCastKind::PtrCast,
                    operand,
                } = &ptr.kind =>
            {
                let val = self.initializer_value(operand)?;
                let cast = self
                    .sema
                    .cast_known_pointer(self.file, h.span, "ptrCast", val, h.ty)?;
                let ComptimeVal::Slice { len: n, .. } = &cast.val else {
                    return None;
                };
                (*n == self.constant_operand(len)?.as_usize()?).then_some(cast)
            }
            // The initializer itself remains in HIR. Its lanes can each have
            // effects and still end with a single known value.
            HirExprKind::VectorInit(lanes) => {
                let values = lanes.iter().map(|h| Some(self.initializer_value(h)?.val));
                Some(TypedComptime::new(
                    h.ty,
                    ComptimeVal::Vector(values.collect::<Option<_>>()?),
                ))
            }
            _ => self.constant_operand(h),
        }
    }

    /// A constant, including a value produced after runtime effects. The
    /// folded result must retain those effects through `after_operand`.
    pub(super) fn known_operand(&self, e: &HirExpr) -> Option<TypedComptime> {
        match &e.kind {
            HirExprKind::Block(b) if b.label.is_none() => self.known_operand(b.result.as_deref()?),
            _ => self.constant_operand(e),
        }
    }

    /// Yield `result` after the effects of a known operand. A single-result
    /// block keeps its statements, replacing only the result at its tail.
    pub(super) fn after_operand(operand: HirExpr, result: HirExpr) -> HirExpr {
        let HirExprKind::Block(mut b) = operand.kind else {
            return result;
        };
        debug_assert!(b.label.is_none());
        let (span, ty) = (result.span, result.ty);
        let tail = b.result.take().expect("a known block yields one value");
        b.result = Some(Box::new(Self::after_operand(*tail, result)));
        b.ty = ty;
        HirExpr {
            kind: HirExprKind::Block(b),
            ty,
            span,
        }
    }

    /// A checked operand for a shared evaluator. The runtime marker preserves
    /// the type while leaving evaluation of side effects in the HIR.
    pub(super) fn typed_operand(&self, h: &HirExpr) -> TypedComptime {
        self.constant_operand(h)
            .unwrap_or_else(|| TypedComptime::new(h.ty, ComptimeVal::RuntimeValue))
    }

    /// Keep folded vector lanes available to an enclosing operation. Turning
    /// them into a byte image here would lose undefined lanes and require
    /// decoding the image just to operate on those same values.
    pub(super) fn folded_operand(&mut self, value: TypedComptime, span: Span) -> HirExpr {
        let ty = value.ty;
        if let ComptimeVal::Vector(lanes) = value.val {
            let elem = self.sema.types.scalar_type(ty);
            let elems = lanes
                .into_iter()
                .map(|v| self.comptime_to_hir(TypedComptime::new(elem, v), None, span))
                .collect();
            return HirExpr {
                kind: HirExprKind::VectorInit(elems),
                ty,
                span,
            };
        }
        self.comptime_to_hir(value, None, span)
    }

    pub(super) fn fold_numeric(
        &mut self,
        op: BinaryOp,
        a: &HirExpr,
        b: &HirExpr,
        span: Span,
    ) -> Option<HirExpr> {
        let types = &self.sema.types;
        let compare = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let numeric = |ty| types.is_int(ty) || types.is_float(ty);
        if compare {
            let bools = matches!(op, BinaryOp::Eq | BinaryOp::Ne)
                && a.ty == TypeId::BOOL
                && b.ty == TypeId::BOOL;
            if !(bools || numeric(a.ty) && numeric(b.ty)) {
                return None;
            }
        } else if !numeric(types.scalar_type(a.ty)) {
            return None;
        }
        let (x, y) = (self.known_operand(a)?, self.known_operand(b)?);
        let reports = self.sema.reports;
        match self.sema.eval_binary_values(self.file, span, op, x, y) {
            super::super::eval::EvalFlow::Value(cv) => Some(self.folded_operand(cv, span)),
            _ if self.sema.reports != reports => Some(self.void_expr(span)),
            _ => None,
        }
    }

    /// A division builtin or exact shift of two constants, folded.
    pub(super) fn fold_binary_builtin(
        &mut self,
        name: &str,
        a: &HirExpr,
        b: &HirExpr,
        span: Span,
    ) -> Option<HirExpr> {
        let (x, y) = (self.constant_operand(a)?, self.constant_operand(b)?);
        let reports = self.sema.reports;
        let folded = match name {
            "shlExact" | "shrExact" => self.sema.comptime_exact_shift(self.file, span, name, x, y),
            _ => self.sema.comptime_div_builtin(self.file, span, name, x, y),
        };
        match folded {
            Some(cv) => Some(self.comptime_to_hir(cv, None, span)),
            None if self.sema.reports != reports => Some(self.void_expr(span)),
            None => None,
        }
    }

    /// A pointer to the interned read-only object holding the comptime
    /// sequence `val`. A slice of comptime bytes points into the whole
    /// string, sentinel included: the object a pointer to those bytes
    /// serializes to, so both have one address.
    fn const_seq_ptr(
        &mut self,
        elem_ty: TypeId,
        sentinel: Option<Sentinel>,
        val: &ComptimeVal,
        len: usize,
        span: Span,
    ) -> HirExpr {
        let (gid, offset) = match val {
            ComptimeVal::Slice {
                ptr: ptr @ ComptimePtr::Bytes { .. },
                ..
            } if self.sema.size_of(elem_ty) == 1 => {
                let (data, at) = ptr.byte_object().unwrap_or_default();
                let n = data.len();
                let whole = ComptimeVal::Bytes(data);
                let g =
                    (self.sema).intern_const_seq_global(elem_ty, None, &whole, n, self.file, span);
                (g, at as i64)
            }
            _ => (
                self.sema
                    .intern_const_seq_global(elem_ty, sentinel, val, len, self.file, span),
                0,
            ),
        };
        let gty = self.sema.hir_globals[gid.0 as usize].ty;
        let base = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(HirExpr {
                kind: HirExprKind::Global(gid),
                ty: gty,
                span,
            })),
            ty: self.sema.types.intern_one_ptr(gty, true),
            span,
        };
        match offset {
            0 => base,
            byte_offset => {
                let ty = self.sema.types.intern_many_ptr(elem_ty, true, None);
                let kind = HirExprKind::PtrByteOffset {
                    base: Box::new(base),
                    byte_offset,
                };
                HirExpr { kind, ty, span }
            }
        }
    }

    /// The array `elems` of type `ty`, followed by the sentinel `ty` has.
    pub(super) fn array_init(&mut self, elems: Vec<HirExpr>, ty: TypeId, span: Span) -> HirExpr {
        let sentinel = self.array_sentinel(ty, span);
        HirExpr {
            kind: HirExprKind::ArrayInit { elems, sentinel },
            ty,
            span,
        }
    }

    pub(super) fn array_sentinel(&mut self, ty: TypeId, span: Span) -> Option<Box<HirExpr>> {
        let TypeKind::Array(a) = self.sema.types.get(ty) else {
            return None;
        };
        Some(Box::new(self.sentinel_hir(a.sentinel?, a.child, span)))
    }

    /// The sentinel `s` as a value of `elem`.
    pub(super) fn sentinel_hir(&mut self, s: Sentinel, elem: TypeId, span: Span) -> HirExpr {
        let v = TypedComptime::new(elem, self.sema.types.sentinel_val(s).clone());
        self.comptime_to_hir(v, Some(elem), span)
    }

    pub(super) fn comptime_to_hir(
        &mut self,
        cv: TypedComptime,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let coerced = if let Some(tt) = target_ty {
            if !self.sema.comptime_only(tt) {
                self.sema.coerce_comptime(self.file, span, cv, tt)
            } else {
                cv
            }
        } else {
            cv
        };
        let ty = coerced.ty;
        if !self.sema.comptime_only(ty) && coerced.val.refs_comptime_var(&self.sema.heap) {
            self.sema.err_with_notes(
                self.file,
                span,
                "runtime value contains reference to comptime var",
                vec![(
                    span,
                    "comptime var pointers are not available at runtime".into(),
                )],
            );
        }
        // A slice of comptime-only elements (for example the parameter
        // types in @typeInfo) cannot be read from a serialized byte image.
        if matches!(coerced.val, ComptimeVal::Slice { .. }) && self.points_to_comptime_data(ty) {
            return HirExpr {
                kind: HirExprKind::Comptime(coerced.val),
                ty,
                span,
            };
        }
        // Preserve the values of known aggregates. An immediate projection
        // or a subsequent concatenation may still need their typed elements.
        if matches!(
            coerced.val,
            ComptimeVal::Slice { .. } | ComptimeVal::Union { .. } | ComptimeVal::Struct(_)
        ) && let Some(h) = self.const_global_expr(&coerced, None, None, span)
        {
            return h;
        }
        let coerced = self.const_ptr_as_global(coerced, span);
        match coerced.val {
            ComptimeVal::Void => HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span,
            },
            ComptimeVal::Undef => HirExpr {
                kind: HirExprKind::Undef,
                ty,
                span,
            },
            ComptimeVal::Null => HirExpr {
                kind: HirExprKind::Null,
                ty,
                span,
            },
            ComptimeVal::Bool(b) => HirExpr {
                kind: HirExprKind::Bool(b),
                ty: TypeId::BOOL,
                span,
            },
            ComptimeVal::EnumLiteral(name) => HirExpr {
                kind: HirExprKind::EnumLiteral(name),
                ty,
                span,
            },
            ComptimeVal::Int(i) | ComptimeVal::Ptr(ComptimePtr::Address(i)) => HirExpr {
                kind: HirExprKind::Int(i),
                ty,
                span,
            },
            ComptimeVal::BigInt(v)
                if (self.sema.types.int_info(self.sema.types.tag_int_ty(ty)))
                    .is_some_and(|(_, bits)| bits > 128) =>
            {
                HirExpr {
                    kind: HirExprKind::WideInt(*v),
                    ty,
                    span,
                }
            }
            // A comptime_int has no fixed width. Keep an exact integer until
            // a coercion supplies the runtime representation, even at 2^127.
            ComptimeVal::BigInt(v) if ty == TypeId::COMPTIME_INT => HirExpr {
                kind: HirExprKind::WideInt(*v),
                ty,
                span,
            },
            ComptimeVal::BigInt(v) if v.fits(false, 128) => HirExpr {
                kind: HirExprKind::Int(v.low_u128() as i128),
                ty: TypeId::U128,
                span,
            },
            ComptimeVal::BigInt(v) => {
                let msg = format!("integer value `{v}` does not fit a run-time integer type");
                self.sema.err(self.file, span, msg);
                self.void_expr(span)
            }
            ComptimeVal::Float(f) => self.float_lit(f, ty, span),
            ComptimeVal::Error(e) => HirExpr {
                kind: HirExprKind::ErrorCode(e),
                ty,
                span,
            },
            ComptimeVal::Type(t) => HirExpr {
                kind: HirExprKind::Comptime(ComptimeVal::Type(t)),
                ty: TypeId::TYPE,
                span,
            },
            ComptimeVal::FnTemplate(key) => {
                if let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span)) {
                    HirExpr {
                        kind: HirExprKind::FnAddr(fid),
                        ty,
                        span,
                    }
                } else {
                    HirExpr {
                        kind: HirExprKind::Comptime(ComptimeVal::FnTemplate(key)),
                        ty,
                        span,
                    }
                }
            }
            ComptimeVal::FnConcrete(fid) => HirExpr {
                kind: HirExprKind::FnAddr(fid),
                ty,
                span,
            },
            ComptimeVal::ExternFn(eid) => HirExpr {
                kind: HirExprKind::ExternFnAddr(eid),
                ty,
                span,
            },
            ComptimeVal::Ptr(ComptimePtr::Fn(fid)) => HirExpr {
                kind: HirExprKind::FnAddr(fid),
                ty,
                span,
            },
            ComptimeVal::Ptr(ComptimePtr::ExternFn(eid)) => HirExpr {
                kind: HirExprKind::ExternFnAddr(eid),
                ty,
                span,
            },
            ComptimeVal::Ptr(ptr @ ComptimePtr::Bytes { .. }) => {
                let (bytes, offset) = ptr.byte_object().unwrap_or_default();
                let base = HirExpr {
                    kind: HirExprKind::ConstData {
                        bytes,
                        align: 1,
                        relocs: Vec::new(),
                    },
                    ty,
                    span,
                };
                if offset > 0 {
                    HirExpr {
                        kind: HirExprKind::PtrByteOffset {
                            base: Box::new(base),
                            byte_offset: offset as i64,
                        },
                        ty,
                        span,
                    }
                } else {
                    base
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Global { id, offset }) => {
                let gty = self.sema.hir_globals[id.0 as usize].ty;
                let base = HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(HirExpr {
                        kind: HirExprKind::Global(id),
                        ty: gty,
                        span,
                    })),
                    ty,
                    span,
                };
                if offset != 0 {
                    HirExpr {
                        kind: HirExprKind::PtrByteOffset {
                            base: Box::new(base),
                            byte_offset: offset,
                        },
                        ty,
                        span,
                    }
                } else {
                    base
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty: inner_ty }) => {
                let (bytes, relocs) = self.sema.serialize_value(inner_ty, &val, self.file, span);
                HirExpr {
                    kind: HirExprKind::ConstData {
                        bytes,
                        align: self.sema.align_of(inner_ty).max(1) as usize,
                        relocs,
                    },
                    ty,
                    span,
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Null) => HirExpr {
                kind: HirExprKind::Null,
                ty,
                span,
            },
            ComptimeVal::Slice {
                ptr: ptr @ (ComptimePtr::Global { .. } | ComptimePtr::Address(_)),
                len,
            } if self.sema.types.is_slice(ty) => {
                // A global or numeric address has no elements to copy.
                let TypeKind::Pointer(p) = self.sema.types.get(ty).clone() else {
                    unreachable!()
                };
                let mptr = self
                    .sema
                    .types
                    .intern_many_ptr(p.child, p.is_const, p.sentinel);
                let at = TypedComptime::new(mptr, ptr.into_val());
                let ptr = self.comptime_to_hir(at, None, span);
                let len = HirExpr {
                    kind: HirExprKind::Int(len as i128),
                    ty: TypeId::USIZE,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::SliceInit {
                        ptr: Box::new(ptr),
                        len: Box::new(len),
                    },
                    ty,
                    span,
                }
            }
            ComptimeVal::Slice { ref ptr, len } => {
                if let TypeKind::Pointer(p) = self.sema.types.get(ty).clone()
                    && p.size == PtrSize::Slice
                    && len > 0
                    && self.sema.size_of(p.child) != 0
                {
                    let slice_val = ComptimeVal::Slice {
                        ptr: ptr.clone(),
                        len,
                    };
                    let base = self.const_seq_ptr(p.child, p.sentinel, &slice_val, len, span);
                    let mptr = self
                        .sema
                        .types
                        .intern_many_ptr(p.child, p.is_const, p.sentinel);
                    return HirExpr {
                        kind: HirExprKind::SliceInit {
                            ptr: Box::new(HirExpr {
                                kind: HirExprKind::Cast {
                                    kind: HirCastKind::PtrToPtr,
                                    operand: Box::new(base),
                                },
                                ty: mptr,
                                span,
                            }),
                            len: Box::new(HirExpr {
                                kind: HirExprKind::Int(len as i128),
                                ty: TypeId::USIZE,
                                span,
                            }),
                        },
                        ty,
                        span,
                    };
                }
                let rty = ty;
                let (bytes, relocs) = self.sema.serialize_value(
                    rty,
                    &ComptimeVal::Slice {
                        ptr: ptr.clone(),
                        len,
                    },
                    self.file,
                    span,
                );
                HirExpr {
                    kind: HirExprKind::ConstAggregate {
                        bytes,
                        align: self.sema.align_of(rty).max(1) as usize,
                        relocs,
                    },
                    ty: rty,
                    span,
                }
            }
            // Keep the discriminant and payload visible to the checked
            // operand of if, try, catch and orelse.
            ComptimeVal::Optional(payload)
                if let TypeKind::Optional(child) = *self.sema.types.get(ty) =>
            {
                let kind = match payload {
                    Some(v) => HirExprKind::OptionalWrap(Box::new(self.comptime_to_hir(
                        TypedComptime::new(child, *v),
                        None,
                        span,
                    ))),
                    None => HirExprKind::Null,
                };
                HirExpr { kind, ty, span }
            }
            ComptimeVal::ErrorUnion(value)
                if let TypeKind::ErrorUnion { err, payload } = *self.sema.types.get(ty) =>
            {
                let kind = match value {
                    Ok(v) => HirExprKind::ErrorUnionOk(Box::new(self.comptime_to_hir(
                        TypedComptime::new(payload, *v),
                        None,
                        span,
                    ))),
                    Err(c) => HirExprKind::ErrorUnionErr(Box::new(HirExpr {
                        kind: HirExprKind::ErrorCode(c),
                        ty: err,
                        span,
                    })),
                };
                HirExpr { kind, ty, span }
            }
            // A comptime-only aggregate or one with no runtime bits still
            // carries fields for subsequent projections and method calls.
            v @ (ComptimeVal::Union { .. } | ComptimeVal::Struct(_) | ComptimeVal::Array(_))
                if self.sema.comptime_only(ty) || self.sema.size_of(ty) == 0 =>
            {
                HirExpr {
                    kind: HirExprKind::Comptime(v),
                    ty,
                    span,
                }
            }
            other => {
                // Serialize any aggregate / slice / optional / error union / array / vector / struct constant into static data
                let rty = ty;
                if self.sema.size_of(rty) == 0 {
                    return HirExpr {
                        kind: HirExprKind::Void,
                        ty: rty,
                        span,
                    };
                }
                let (bytes, relocs) = self.sema.serialize_value(rty, &other, self.file, span);
                HirExpr {
                    kind: HirExprKind::ConstAggregate {
                        bytes,
                        align: self.sema.align_of(rty).max(1) as usize,
                        relocs,
                    },
                    ty: rty,
                    span,
                }
            }
        }
    }
}
