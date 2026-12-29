//! Addresses, lvalues, and storage in the compile-time heap.

use super::super::comptime_val::*;
use super::super::{CallSite, DeclBinding, ResultLoc, Sema};
use super::{ComptimeAlloc, EvalFlow, EvalFrame, Referent, SlotPlace, passes_ref};
use crate::zig::ast::*;
use crate::zig::hir::GlobalId;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::vec::Vec;

impl Sema {
    /// The result type of the operand of `&` whose pointer has the result
    /// type `ptr_ty`, as Zig's `ref_coerced_ty`: the pointer's child, as an
    /// array for an anonymous list under a slice or many-item pointer. Under
    /// `*anyopaque` and `*[1]T` only an operand with no type of its own takes
    /// it; `ref_value_ty` decides for the others by their type.
    pub(in crate::zig::sema) fn ref_operand_ty(
        &mut self,
        file: FileId,
        operand: ExprId,
        ptr_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        let mut t = ptr_ty?;
        while let TypeKind::Optional(c) | TypeKind::ErrorUnion { payload: c, .. } =
            self.types.get(t)
        {
            t = *c;
        }
        let TypeKind::Pointer(p) = self.types.get(t).clone() else {
            return None;
        };
        let kind = &self.files[file.0 as usize].ast.expr(operand).kind;
        let untyped = match kind {
            ExprKind::Init { ty: None, .. } | ExprKind::EnumLiteral(_) => true,
            ExprKind::BuiltinCall { name, .. } => {
                super::super::builtins::cast_unwraps(name).is_some()
            }
            _ => false,
        };
        match kind {
            _ if p.size == PtrSize::One => match self.types.get(p.child) {
                TypeKind::AnyOpaque
                    if !untyped || matches!(kind, ExprKind::Init { ty: None, .. }) =>
                {
                    None
                }
                TypeKind::Array(a) if a.len == 1 && !untyped => None,
                _ => Some(p.child),
            },
            ExprKind::Init { ty: None, fields }
                if fields.iter().all(|f| matches!(f, InitField::Positional(_))) =>
            {
                let n = fields.len() as u64;
                Some(self.types.intern_array(n, p.child, p.sentinel))
            }
            _ => None,
        }
    }

    /// The type a value of type `val_ty` under `&` coerces to, as Zig's
    /// `coerce_ptr_elem_ty`: the child of the single-item pointer
    /// `ptr_ty`, unless it is `anyopaque`, or `[1]T` and `val_ty` is `T`,
    /// where the pointer coerces instead.
    pub(in crate::zig::sema) fn ref_value_ty(
        &self,
        ptr_ty: Option<TypeId>,
        val_ty: TypeId,
    ) -> Option<TypeId> {
        let mut t = ptr_ty?;
        while let TypeKind::Optional(c) | TypeKind::ErrorUnion { payload: c, .. } =
            self.types.get(t)
        {
            t = *c;
        }
        let child = match self.types.get(t) {
            TypeKind::Pointer(p) if p.size == PtrSize::One && p.child != val_ty => p.child,
            _ => return None,
        };
        match self.types.get(child) {
            TypeKind::AnyOpaque => None,
            TypeKind::Array(a) if a.len == 1 && a.child == val_ty => None,
            _ => Some(child),
        }
    }

    /// `&operand`, with the result type `target_ty`.
    pub(super) fn eval_addr_of(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        if passes_ref(&self.files[file.0 as usize].ast.expr(operand).kind) {
            let by_ref = ResultLoc::Ref(target_ty);
            return self.eval_flow_in(file, cid, frame, operand, &by_ref, false);
        }
        let inner_target = self.ref_operand_ty(file, operand, target_ty);
        let val = match self.eval_ref((file, cid), frame, operand, true, inner_target) {
            Ok(Referent::Value(v, None)) => v,
            Ok(place) => return EvalFlow::Value(self.ref_address(place)),
            Err(flow) => return flow,
        };
        if let ComptimeVal::ExternFn(id) = val.val {
            let ptr_ty = self.extern_fn_ptr_type(id, val.ty);
            return EvalFlow::Value(TypedComptime::new(
                ptr_ty,
                ComptimeVal::Ptr(ComptimePtr::ExternFn(id)),
            ));
        }
        if let ComptimeVal::FnTemplate(ref key) = val.val {
            let span = self.files[file.0 as usize].ast.expr(operand).span;
            if let Some(fid) = self.instantiate_concrete(key, CallSite::at(file, span)) {
                let ptr_ty = self.fn_ptr_type(fid);
                return EvalFlow::Value(TypedComptime::new(
                    ptr_ty,
                    ComptimeVal::Ptr(ComptimePtr::Fn(fid)),
                ));
            }
        }
        let span = self.files[file.0 as usize].ast.expr(operand).span;
        let val = match self.ref_value_ty(target_ty, val.ty).or(inner_target) {
            Some(it) if !matches!(val.val, ComptimeVal::RuntimeValue) => {
                self.coerce_comptime(file, span, val, it)
            }
            _ => val,
        };
        EvalFlow::Value(self.ref_address(Referent::Value(val, None)))
    }

    /// Reports an optional or error union condition `cv` of `cond` that
    /// only the run time knows; a `bool` one `comptime_cond` reports.
    pub(super) fn runtime_cond(&mut self, file: FileId, cond: ExprId, cv: &TypedComptime) -> bool {
        let unknown = matches!(cv.val, ComptimeVal::RuntimeValue)
            && !matches!(self.types.get(cv.ty), TypeKind::Bool);
        if unknown {
            let span = self.files[file.0 as usize].ast.expr(cond).span;
            self.err(file, span, "unable to resolve comptime value");
        }
        unknown
    }

    /// The address of global `id` at `offset`. A `threadlocal` variable's is
    /// run-time known, as Zig's Sema takes it with a run-time instruction.
    pub(in crate::zig::sema) fn global_addr(&self, id: GlobalId, offset: i64) -> ComptimeVal {
        match self.hir_globals.get(id.0 as usize) {
            Some(g) if g.is_threadlocal => ComptimeVal::RuntimeValue,
            _ => ComptimeVal::Ptr(ComptimePtr::Global { id, offset }),
        }
    }

    /// Field `name` of the `ty` held at `slot`/`path`: its index and type. A
    /// union's field is a place only while it is the active one.
    pub(super) fn field_step(
        &mut self,
        ty: TypeId,
        name: &str,
        slot: u32,
        path: &[ComptimePathStep],
    ) -> Option<(usize, TypeId)> {
        self.ensure_fields(ty);
        match self.types.get(ty) {
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .position(|f| f.name == name)
                .map(|i| (i, s.fields[i].ty)),
            // A slice's `ptr` and `len` are its fields 0 and 1.
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => match name {
                "ptr" => {
                    let many = PtrTypeInfo {
                        size: PtrSize::Many,
                        ..p.clone()
                    };
                    Some((0, self.types.intern_ptr(many)))
                }
                "len" => Some((1, TypeId::USIZE)),
                _ => None,
            },
            TypeKind::Union(u) => {
                let i = u.fields.iter().position(|f| f.name == name)?;
                let (fty, layout) = (u.fields[i].ty, u.layout);
                let cur = self.heap.read_path(&self.types, slot, path)?;
                let ComptimeVal::Union { field_idx, .. } = cur else {
                    return None;
                };
                if field_idx == i {
                    return Some((i, fty));
                }
                // A store through an inactive field of a packed or extern
                // union as wide as the union writes all of its bits.
                let full = match layout {
                    ContainerLayout::Packed => self.bit_size_of(fty) == self.bit_size_of(ty),
                    ContainerLayout::Extern => self.size_of(fty) == self.size_of(ty),
                    ContainerLayout::Auto => false,
                };
                let payload = self.reinterpret_union_field(ty, &cur, i).filter(|_| full)?;
                let as_field = ComptimeVal::Union {
                    field_idx: i,
                    payload: Box::new(payload),
                };
                self.heap
                    .write_path(&self.types, slot, path, as_field)
                    .then_some((i, fty))
            }
            _ => None,
        }
    }

    /// The type of field `idx` of `ty` when `ty` is a tuple and the field
    /// has storage.
    pub(super) fn tuple_field_place(&mut self, ty: TypeId, idx: usize) -> Option<TypeId> {
        self.ensure_type_laid_out(ty);
        match self.types.get(ty) {
            TypeKind::Struct(s) if s.is_tuple => {
                let f = s.fields.get(idx)?;
                (!f.is_comptime).then_some(f.ty)
            }
            _ => None,
        }
    }

    /// The place selected by a checked pointer or slice. A dereference
    /// and a store through the same pointer must project the same range.
    pub(in crate::zig::sema) fn deref_slot(&mut self, v: TypedComptime) -> Option<SlotPlace> {
        let child = match self.types.get(v.ty).clone() {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => match &v.val {
                ComptimeVal::Slice { len, .. } => {
                    self.types.intern_array(*len as u64, p.child, p.sentinel)
                }
                _ => return None,
            },
            TypeKind::Pointer(p) => p.child,
            _ => return None,
        };
        match v.val {
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset })
            | ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                ..
            } => {
                let mut path = path;
                // A pointer to an array within a larger array names a range of it.
                let held = self.heap.read_path(&self.types, slot, &path);
                let held_len = held.as_ref().and_then(|h| match h {
                    ComptimeVal::Array(v) => Some(v.len()),
                    ComptimeVal::Bytes(b) => Some(b.len()),
                    _ => None,
                });
                match self.types.get(child) {
                    TypeKind::Array(a) if offset > 0 || held_len != Some(a.len as usize) => {
                        let len = a.len as usize;
                        path.push(ComptimePathStep::Range { start: offset, len });
                    }
                    _ if offset > 0 => path.push(ComptimePathStep::Index(offset)),
                    _ => {}
                }
                Some((slot, path, child, self.types.pointee_place(v.ty)?))
            }
            _ => None,
        }
    }

    /// Element `idx` of what the pointer `p` at `slot`/`path`/`offset`
    /// points to: a field of a tuple it points to, else an element.
    pub(super) fn elem_of_slot_ptr(
        &mut self,
        p: &PtrTypeInfo,
        slot: u32,
        mut path: Vec<ComptimePathStep>,
        offset: usize,
        idx: usize,
    ) -> Option<SlotPlace> {
        if p.size == PtrSize::One
            && let Some(fty) = self.tuple_field_place(p.child, idx)
        {
            if offset > 0 {
                path.push(ComptimePathStep::Index(offset));
            }
            path.push(ComptimePathStep::Field(idx));
            let attrs = self.types.field_place(p.pointee(), p.child, idx);
            return Some((slot, path, fty, attrs));
        }
        let child = match self.types.get(p.child) {
            TypeKind::Array(a) if p.size == PtrSize::One => a.child,
            TypeKind::Vector(v) if p.size == PtrSize::One => v.child,
            _ => p.child,
        };
        path.push(ComptimePathStep::Index(offset.checked_add(idx)?));
        let attrs = self.types.elem_place(p.pointee(), child, Some(idx as u64));
        Some((slot, path, child, attrs))
    }

    /// The value of `&seq[idx]` for `seq`, a pointer or slice, typed `ptr_ty`.
    /// `None` for a pointer to a copy of a constant.
    pub(crate) fn seq_elem_ptr(
        &mut self,
        seq: &TypedComptime,
        idx: usize,
        ptr_ty: TypeId,
    ) -> Option<TypedComptime> {
        let TypeKind::Pointer(p) = self.types.get(seq.ty).clone() else {
            return None;
        };
        let elem = match self.types.get(p.child) {
            TypeKind::Array(a) if p.size == PtrSize::One => a.child,
            _ => p.child,
        };
        let ptr = match &seq.val {
            ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. } => ptr,
            ComptimeVal::Undef | ComptimeVal::RuntimeValue => {
                return Some(TypedComptime::new(ptr_ty, seq.val.clone()));
            }
            ComptimeVal::Int(at) => &ComptimePtr::Address(*at),
            ComptimeVal::Null => &ComptimePtr::Address(0),
            _ => return None,
        };
        let val = match ptr {
            ComptimePtr::Slot { slot, path, offset } => {
                let (slot, path, ..) =
                    self.elem_of_slot_ptr(&p, *slot, path.clone(), *offset, idx)?;
                ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                }
            }
            ComptimePtr::Global { id, offset } => {
                let at = offset + (idx as i64) * self.size_of(elem) as i64;
                ComptimePtr::Global {
                    id: *id,
                    offset: at,
                }
            }
            ComptimePtr::Bytes {
                bytes,
                offset,
                nul_terminated,
                within,
            } if self.size_of(elem) == 1 => ComptimePtr::Bytes {
                bytes: bytes.clone(),
                offset: offset.checked_add(idx)?,
                nul_terminated: *nul_terminated,
                within: within.clone(),
            },
            ComptimePtr::Address(at) => {
                let at = at.checked_add(idx as i128 * i128::from(self.size_of(elem)))?;
                return Some(TypedComptime::new(ptr_ty, ComptimeVal::Int(at)));
            }
            _ => return None,
        };
        Some(TypedComptime::new(ptr_ty, ComptimeVal::Ptr(val)))
    }

    /// The place of the container-level constant `name` of `owner`.
    pub(super) fn decl_const_place(&mut self, owner: ContainerId, name: &str) -> Option<SlotPlace> {
        if self.containers[owner.0 as usize].resolving.contains(name) {
            let key = (owner, name.into());
            match self.initializing.get(&key).copied() {
                Some(super::super::InitAddress::Variable { .. }) => return None,
                Some(super::super::InitAddress::Constant { ty, align }) => {
                    let slot = *self
                        .decl_const_slots
                        .entry(key)
                        .or_insert_with(|| self.heap.alloc_const(ty, ComptimeVal::RuntimeValue));
                    if let Some(a) = align {
                        self.heap.set_align(slot, a);
                    }
                    return Some((slot, Vec::new(), ty, self.slot_attrs(slot)));
                }
                None => {}
            }
        }
        match self.resolve_container_decl(owner, name)? {
            DeclBinding::Comptime(v) => {
                let slot = self.decl_const_slot(owner, name, &v)?;
                Some((slot, Vec::new(), v.ty, self.slot_attrs(slot)))
            }
            _ => None,
        }
    }

    /// The slot place the pointer or slice `v` points to. A constant it
    /// points to is in the slot interned for that value, the one object it
    /// has, as Zig interns an anonymous value.
    pub(super) fn pointee_slot(
        &mut self,
        v: &ComptimeVal,
    ) -> Option<(u32, Vec<ComptimePathStep>, usize)> {
        let (ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. }) = v else {
            return None;
        };
        match ptr {
            ComptimePtr::Slot { slot, path, offset } => Some((*slot, path.clone(), *offset)),
            ComptimePtr::Const { val, ty } => {
                let held = TypedComptime::new(*ty, (**val).clone());
                Some((self.const_slot(&held)?, Vec::new(), 0))
            }
            _ => None,
        }
    }

    /// The sentinel of the array a comptime pointer `p` reaches, which
    /// follows its elements in memory whatever the pointer's own type.
    pub(super) fn pointee_sentinel(&self, p: &ComptimeVal) -> Option<Sentinel> {
        let ty = match p {
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, .. }) => {
                self.slot_place(*slot, path)?.0
            }
            ComptimeVal::Ptr(ComptimePtr::Const { ty, .. }) => *ty,
            ComptimeVal::Ptr(ComptimePtr::Bytes {
                nul_terminated: true,
                ..
            }) => {
                return Some(Sentinel::ZERO);
            }
            _ => return None,
        };
        match self.types.get(ty) {
            TypeKind::Array(a) => a.sentinel,
            _ => None,
        }
    }

    /// The type of the place `path` reaches in comptime variable `slot`, and
    /// its byte offset there; a packed struct's field is at its host's.
    pub(super) fn slot_place(&self, slot: u32, path: &[ComptimePathStep]) -> Option<(TypeId, u64)> {
        let (mut ty, mut off) = (self.heap.slot_ty(slot)?, 0);
        for step in path {
            let t = &self.types;
            (ty, off) = match (step, t.get(ty)) {
                (ComptimePathStep::Field(i), TypeKind::Struct(s)) => {
                    let f = s.fields.get(*i)?;
                    let packed = s.layout == ContainerLayout::Packed;
                    (f.ty, off + if packed { 0 } else { f.offset })
                }
                (ComptimePathStep::Field(i), TypeKind::Union(u)) => {
                    (u.fields.get(*i)?.ty, off + u.payload_offset)
                }
                (ComptimePathStep::Index(i), TypeKind::Array(ArrayTypeInfo { child, .. }))
                | (ComptimePathStep::Index(i), TypeKind::Vector(VectorTypeInfo { child, .. })) => {
                    (*child, off + *i as u64 * t.size_of(*child))
                }
                (ComptimePathStep::Range { start, .. }, TypeKind::Array(a)) => {
                    (ty, off + *start as u64 * t.size_of(a.child))
                }
                (ComptimePathStep::Payload, TypeKind::Optional(c)) => (*c, off),
                (ComptimePathStep::Payload, TypeKind::ErrorUnion { payload, .. }) => {
                    (*payload, off + t.error_union_payload_offset(*payload))
                }
                (ComptimePathStep::View { byte_offset, ty }, _) => {
                    (*ty, off.checked_add(*byte_offset as u64)?)
                }
                (ComptimePathStep::Single | ComptimePathStep::Index(0), _) => (ty, off),
                _ => return None,
            };
        }
        Some((ty, off))
    }

    /// The place of slot `slot` as a whole.
    pub(super) fn slot_attrs(&self, slot: u32) -> PlaceAttrs {
        PlaceAttrs {
            is_const: self.heap.is_const(slot),
            align: self.heap.slot_align(slot),
            ..Default::default()
        }
    }

    /// The allocation a comptime pointer `p` points into and its byte offset
    /// there.
    pub(super) fn comptime_addr(&mut self, p: &ComptimeVal) -> Option<(ComptimeAlloc, u64)> {
        let p = match p {
            ComptimeVal::Ptr(p) => p,
            ComptimeVal::Int(a) => return Some((ComptimeAlloc::Address, u64::try_from(*a).ok()?)),
            _ => return None,
        };
        match p {
            ComptimePtr::Slot { slot, path, offset } => {
                let (ty, off) = self.slot_place(*slot, path)?;
                let elem = match self.types.get(ty) {
                    TypeKind::Array(a) => a.child,
                    _ => ty,
                };
                let off = off + *offset as u64 * self.size_of(elem);
                Some((ComptimeAlloc::Slot(*slot), off))
            }
            ComptimePtr::Global { id, offset } => {
                Some((ComptimeAlloc::Global(*id), u64::try_from(*offset).ok()?))
            }
            ComptimePtr::Bytes { bytes, offset, .. } => {
                Some((ComptimeAlloc::Bytes(bytes.clone()), *offset as u64))
            }
            _ => None,
        }
    }
}
