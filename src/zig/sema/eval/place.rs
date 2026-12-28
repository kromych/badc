//! Addresses, lvalues, and storage in the compile-time heap.

use super::super::comptime_val::*;
use super::super::{CallSite, DeclBinding, ResultLoc, Sema};
use super::{ComptimeAlloc, EvalFlow, EvalFrame, LocalSlot, SlotPlace};
use crate::zig::ast::*;
use crate::zig::hir::GlobalId;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl Sema {
    /// `&base[i]` with `base` a pointer into constant bytes: a pointer into
    /// the same bytes, which keeps its distance to the others into them.
    fn eval_addr_of_byte(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
    ) -> Option<EvalFlow> {
        let ExprKind::Index { base, index } = self.files[file.0 as usize].ast.expr(operand).kind
        else {
            return None;
        };
        let EvalFlow::Value(b) = self.eval_expr_flow(file, cid, frame, base, None) else {
            return None;
        };
        if !matches!(b.val, ComptimeVal::Ptr(ComptimePtr::Bytes { .. })) {
            return None;
        }
        let (b, i) = (self.eval_index((file, cid), frame, (base, b), index)).ok()?;
        let ComptimeVal::Ptr(ComptimePtr::Bytes {
            bytes,
            offset,
            nul_terminated,
            within,
        }) = b.val
        else {
            return None;
        };
        let TypeKind::Pointer(p) = self.types.get(b.ty).clone() else {
            return None;
        };
        let i = i.as_usize()?;
        let elem = match self.types.get(p.child) {
            TypeKind::Array(a) => a.child,
            _ => p.child,
        };
        let ty = self.types.intern_one_ptr(elem, true);
        let ptr = ComptimePtr::Bytes {
            bytes,
            offset: offset.checked_add(i)?,
            nul_terminated,
            within,
        };
        Some(EvalFlow::Value(TypedComptime::new(
            ty,
            ComptimeVal::Ptr(ptr),
        )))
    }

    /// `&(place catch |e| rhs)` or `&(place orelse rhs)` with `place` in a
    /// comptime variable: a pointer to the payload there while it holds one,
    /// else to the handler's value, as Zig takes the operand by reference.
    fn eval_addr_of_unwrap(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
    ) -> Option<EvalFlow> {
        let (lhs, capture, rhs) = match self.files[file.0 as usize].ast.expr(operand).kind.clone() {
            ExprKind::Catch { lhs, capture, rhs } => (lhs, capture.map(|c| c.name), rhs),
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs,
                rhs,
                ..
            } => (lhs, None, rhs),
            _ => return None,
        };
        let (slot, path, holder) = self.resolve_comptime_lvalue(file, cid, frame, lhs)?;
        let held = self.heap.read_path(&self.types, slot, &path)?;
        let (payload_ty, err_ty) = match self.types.get(holder) {
            TypeKind::ErrorUnion { payload, err } => (*payload, *err),
            TypeKind::Optional(c) => (*c, TypeId::ANYERROR),
            _ => return None,
        };
        let code = match held {
            ComptimeVal::ErrorUnion(Ok(_)) | ComptimeVal::Optional(Some(_)) => {
                let mut path = path;
                path.push(ComptimePathStep::Payload);
                let ptr = ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                };
                let ty = self.types.intern_one_ptr(payload_ty, false);
                return Some(EvalFlow::Value(TypedComptime::new(
                    ty,
                    ComptimeVal::Ptr(ptr),
                )));
            }
            ComptimeVal::ErrorUnion(Err(code)) => Some(code),
            ComptimeVal::Optional(None) => None,
            _ => return None,
        };
        frame.push_scope();
        if let (Some(name), Some(code)) = (capture, code) {
            let e = TypedComptime::new(err_ty, ComptimeVal::Error(code));
            frame.insert(name, LocalSlot::Const(e));
        }
        let flow = self.eval_expr_flow(file, cid, frame, rhs, None);
        frame.pop_scope();
        Some(match flow {
            EvalFlow::Value(v) => {
                let ty = self.types.intern_one_ptr(v.ty, true);
                let ptr = ComptimePtr::Const {
                    val: Box::new(v.val),
                    ty: v.ty,
                };
                EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Ptr(ptr)))
            }
            other => other,
        })
    }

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

    /// Taking an address within the current initializer must not first
    /// evaluate the base as a value.
    fn initializing_root(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &EvalFrame,
        mut expr: ExprId,
    ) -> Option<super::super::InitAddress> {
        if self.initializing.is_empty() {
            return None;
        }
        loop {
            match &self.files[file.0 as usize].ast.expr(expr).kind {
                ExprKind::Index { base, .. } | ExprKind::Field { base, .. } => expr = *base,
                ExprKind::Ident(name) if frame.lookup(name).is_none() => {
                    let name = name.clone();
                    let owner = self.declaring_container(cid, &name)?;
                    return self.initializing.get(&(owner, name)).copied();
                }
                _ => return None,
            }
        }
    }

    pub(super) fn eval_addr_of(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        operand: ExprId,
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        if let ExprKind::If {
            cond,
            capture,
            then_expr,
            else_capture,
            else_expr: Some(ee),
        } = self.files[file.0 as usize].ast.expr(operand).kind.clone()
        {
            return self.eval_comptime_if(
                file,
                cid,
                frame,
                cond,
                capture.as_ref(),
                then_expr,
                else_capture.as_ref(),
                Some(ee),
                &ResultLoc::of(target_ty),
                true,
            );
        }
        if let Some(flow) = self.eval_addr_of_unwrap(file, cid, frame, operand) {
            return flow;
        }
        let pending = self.initializing_root(file, cid, frame, operand);
        if pending.is_none()
            && let Some(flow) = self.eval_addr_of_byte(file, cid, frame, operand)
        {
            return flow;
        }
        if !matches!(pending, Some(super::super::InitAddress::Variable { .. }))
            && let Some((slot, path, elem_ty, attrs)) =
                self.resolve_place(file, cid, frame, operand, true)
        {
            let ptr_ty = self.types.place_ptr(elem_ty, attrs);
            return EvalFlow::Value(TypedComptime::new(
                ptr_ty,
                ComptimeVal::Ptr(ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                }),
            ));
        }
        if let Some((id, offset, ty, attrs)) =
            self.resolve_comptime_global_lvalue(file, cid, frame, operand)
        {
            let gptr_ty = self.types.place_ptr(ty, attrs);
            return EvalFlow::Value(TypedComptime::new(gptr_ty, self.global_addr(id, offset)));
        }
        let inner_target = self.ref_operand_ty(file, operand, target_ty);
        // Immutable value address: `&const_expr`.
        let val = match self.eval_expr_flow(file, cid, frame, operand, inner_target) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        // A place in a run-time local is at a run-time address, whatever is
        // known of its value.
        if self.in_runtime_local(file, frame, operand) {
            let attrs = self.runtime_place_attrs(file, cid, frame, operand);
            let ptr_ty = self.types.place_ptr(val.ty, attrs);
            return EvalFlow::Value(TypedComptime::new(ptr_ty, ComptimeVal::RuntimeValue));
        }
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
        if matches!(val.val, ComptimeVal::RuntimeValue) {
            let attrs = self.runtime_place_attrs(file, cid, frame, operand);
            let ptr_ty = self.types.place_ptr(val.ty, attrs);
            return EvalFlow::Value(TypedComptime::new(ptr_ty, ComptimeVal::RuntimeValue));
        }
        let attrs = self.runtime_place_attrs(file, cid, frame, operand);
        let ptr_ty = (self.types).place_ptr(
            val.ty,
            PlaceAttrs {
                is_const: true,
                ..attrs
            },
        );
        EvalFlow::Value(TypedComptime::new(
            ptr_ty,
            ComptimeVal::Ptr(ComptimePtr::Const {
                val: Box::new(val.val),
                ty: val.ty,
            }),
        ))
    }

    /// Whether the place `e` is a run-time local or a field, element or
    /// payload of one: a local the env binds `&name` for.
    pub(super) fn in_runtime_local(&self, file: FileId, frame: &EvalFrame, mut e: ExprId) -> bool {
        loop {
            let kind = &self.files[file.0 as usize].ast.expr(e).kind;
            match kind {
                ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => e = *base,
                ExprKind::Ident(n) => return frame.lookup(&format!("&{n}")).is_some(),
                _ => match kind.unwrapped() {
                    Some(operand) => e = operand,
                    None => return false,
                },
            }
        }
    }

    /// What `&place` takes from the run-time place `e`: a run-time local
    /// `x` from the type the env binds to `&x`, anything else as the
    /// checker's `place_attrs` does. A temporary gives a constant.
    pub(super) fn runtime_place_attrs(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        e: ExprId,
    ) -> PlaceAttrs {
        let temp = PlaceAttrs {
            is_const: true,
            ..Default::default()
        };
        let ty_of = |s: &mut Self, frame: &mut EvalFrame, x: ExprId| match s
            .eval_expr_flow(file, cid, frame, x, None)
        {
            EvalFlow::Value(v) => Some(v.ty),
            _ => None,
        };
        match self.files[file.0 as usize].ast.expr(e).kind.clone() {
            ExprKind::Ident(n) => match frame.lookup(&format!("&{n}")) {
                Some(LocalSlot::Const(p)) => self.types.pointee_place(p.ty).unwrap_or(temp),
                _ => temp,
            },
            ExprKind::Deref(p) => (ty_of(self, frame, p))
                .and_then(|t| self.types.pointee_place(t))
                .unwrap_or_default(),
            ExprKind::Field { base, name, .. } => {
                let Some(bt) = ty_of(self, frame, base) else {
                    return temp;
                };
                let (holder, b) = match self.types.get(bt) {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => {
                        (p.child, self.types.pointee_place(bt).unwrap_or_default())
                    }
                    _ => (bt, self.runtime_place_attrs(file, cid, frame, base)),
                };
                self.ensure_fields(holder);
                let idx = match self.types.get(holder) {
                    TypeKind::Struct(s) => s.fields.iter().position(|f| f.name == name),
                    TypeKind::Union(u) => u.fields.iter().position(|f| f.name == name),
                    _ => None,
                };
                idx.map_or(b, |i| self.types.field_place(b, holder, i))
            }
            ExprKind::Index { base, index } => {
                let Some(bt) = ty_of(self, frame, base) else {
                    return temp;
                };
                // A tuple's index names a field, through a pointer to it too.
                let holder = match self.types.get(bt) {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                    _ => bt,
                };
                if matches!(self.types.get(holder), TypeKind::Struct(s) if s.is_tuple) {
                    let b = match self.types.pointee_place(bt) {
                        Some(b) => b,
                        None => self.runtime_place_attrs(file, cid, frame, base),
                    };
                    let i = match self.eval_usize_operand(file, cid, frame, index) {
                        EvalFlow::Value(v) => v.as_usize(),
                        _ => None,
                    };
                    return i.map_or(b, |i| self.types.field_place(b, holder, i));
                }
                let elem = match self.types.get(bt).clone() {
                    TypeKind::Array(a) => a.child,
                    TypeKind::Vector(v) => v.child,
                    TypeKind::Pointer(p) => match self.types.get(p.child) {
                        TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                        _ => p.child,
                    },
                    _ => return temp,
                };
                let index = match self.eval_usize_operand(file, cid, frame, index) {
                    EvalFlow::Value(v) => v.as_usize().map(|i| i as u64),
                    _ => None,
                };
                let b = match self.types.pointee_place(bt) {
                    Some(b) => b,
                    None => self.runtime_place_attrs(file, cid, frame, base),
                };
                self.types.elem_place(b, elem, index)
            }
            kind => match kind.unwrapped() {
                Some(b) => self.runtime_place_attrs(file, cid, frame, b),
                None => temp,
            },
        }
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
    pub(super) fn global_addr(&self, id: GlobalId, offset: i64) -> ComptimeVal {
        match self.hir_globals.get(id.0 as usize) {
            Some(g) if g.is_threadlocal => ComptimeVal::RuntimeValue,
            _ => ComptimeVal::Ptr(ComptimePtr::Global { id, offset }),
        }
    }

    pub(super) fn resolve_comptime_global_lvalue(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
    ) -> Option<(GlobalId, i64, TypeId, PlaceAttrs)> {
        let expr = self.files[file.0 as usize].ast.expr(expr_id).clone();
        let global = |s: &Self, id: GlobalId, is_const| PlaceAttrs {
            is_const,
            align: s.hir_globals.get(id.0 as usize).and_then(|g| g.align),
            ..Default::default()
        };
        match expr.kind {
            ExprKind::Ident(name) => {
                if frame.lookup(&name).is_some()
                    || self.bare_primitive(file, expr_id, &name).is_some()
                {
                    return None;
                }
                let owner = self.declaring_container(cid, &name)?;
                if let Some(DeclBinding::Global { id, ty, is_const }) =
                    self.global_place(owner, &name)
                {
                    return Some((id, 0, ty, global(self, id, is_const)));
                }
                None
            }
            ExprKind::Field { base, name, .. } => {
                if let Some((id, off, base_ty, attrs)) =
                    self.resolve_comptime_global_lvalue(file, cid, frame, base)
                {
                    if let TypeKind::Struct(s) = self.types.get(base_ty).clone()
                        && let Some(i) = s.fields.iter().position(|f| f.name == name)
                    {
                        let (f_off, f_ty) = (s.fields[i].offset, s.fields[i].ty);
                        let attrs = self.types.field_place(attrs, base_ty, i);
                        return Some((id, off + f_off as i64, f_ty, attrs));
                    }
                    return None;
                }
                if let EvalFlow::Value(bv) = self.eval_expr_flow(file, cid, frame, base, None)
                    && bv.ty == TypeId::TYPE
                    && let Some(target_t) = bv.val.as_type()
                    && let Some(tcid) = self.types.container_id_of(target_t)
                {
                    self.ensure_container_fields(tcid);
                    if let Some(DeclBinding::Global { id, ty, is_const }) =
                        self.global_place(tcid, &name)
                    {
                        return Some((id, 0, ty, global(self, id, is_const)));
                    }
                }
                None
            }
            ExprKind::Index { base, index } => {
                let (id, off, base_ty, attrs) =
                    self.resolve_comptime_global_lvalue(file, cid, frame, base)?;
                let elem_ty = match self.types.get(base_ty) {
                    TypeKind::Array(a) => a.child,
                    _ => return None,
                };
                let EvalFlow::Value(iv) = self.eval_usize_operand(file, cid, frame, index) else {
                    return None;
                };
                let idx = iv.as_usize()? as u64;
                let delta = i64::try_from(idx.checked_mul(self.size_of(elem_ty))?).ok()?;
                let attrs = self.types.elem_place(attrs, elem_ty, Some(idx));
                Some((id, off.checked_add(delta)?, elem_ty, attrs))
            }
            _ => None,
        }
    }

    /// Field `name` of the `ty` held at `slot`/`path`: its index and type. A
    /// union's field is a place only while it is the active one.
    fn field_step(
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
    fn tuple_field_place(&mut self, ty: TypeId, idx: usize) -> Option<TypeId> {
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
    fn elem_of_slot_ptr(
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

    /// The value of `&seq[idx]` for `seq`, a comptime pointer or slice into a
    /// slot or a global, typed `ptr_ty`.
    pub(crate) fn seq_elem_ptr(
        &mut self,
        seq: &TypedComptime,
        idx: usize,
        ptr_ty: TypeId,
    ) -> Option<TypedComptime> {
        let TypeKind::Pointer(p) = self.types.get(seq.ty).clone() else {
            return None;
        };
        let ptr = match &seq.val {
            ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. } => ptr,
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
                let elem = match self.types.get(p.child) {
                    TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                    _ => p.child,
                };
                let at = offset + (idx as i64) * self.size_of(elem) as i64;
                ComptimePtr::Global {
                    id: *id,
                    offset: at,
                }
            }
            _ => return None,
        };
        Some(TypedComptime::new(ptr_ty, ComptimeVal::Ptr(val)))
    }

    /// The comptime variable place `expr_id` names that a store may write: a
    /// slot, a path in it and the place's type.
    pub(super) fn resolve_comptime_lvalue(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
    ) -> Option<(u32, Vec<ComptimePathStep>, TypeId)> {
        let (slot, path, ty, attrs) = self.resolve_var_place(file, cid, frame, expr_id)?;
        (!attrs.is_const).then_some((slot, path, ty))
    }

    /// The place `expr_id` names in a comptime variable, whatever the
    /// qualifiers the pointers it is reached through give it.
    pub(super) fn resolve_var_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
    ) -> Option<SlotPlace> {
        let place = self.resolve_place(file, cid, frame, expr_id, false)?;
        (!self.heap.is_const(place.0)).then_some(place)
    }

    /// The place a store to `lhs` writes, or the error that it has none: a
    /// constant, or a place in no comptime variable.
    pub(super) fn comptime_store_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        lhs: ExprId,
    ) -> Option<(u32, Vec<ComptimePathStep>, TypeId)> {
        if let Some(place) = self.resolve_comptime_lvalue(file, cid, frame, lhs) {
            return Some(place);
        }
        let span = self.files[file.0 as usize].ast.expr(lhs).span;
        let msg = match self.resolve_place(file, cid, frame, lhs, true) {
            Some((.., attrs)) if attrs.is_const => "cannot assign to constant",
            _ => "unable to evaluate comptime expression: store to a runtime value",
        };
        self.err(file, span, msg);
        None
    }

    /// The place of the container-level constant `name` of `owner`.
    fn decl_const_place(&mut self, owner: ContainerId, name: &str) -> Option<SlotPlace> {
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

    /// The comptime place of the field `name` of the place or pointer `base`.
    pub(super) fn field_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        base: ExprId,
        name: &str,
        consts: bool,
    ) -> Option<SlotPlace> {
        if let Some((slot, mut path, mut bty, attrs)) =
            self.resolve_place(file, cid, frame, base, consts)
        {
            if let TypeKind::Pointer(p) = self.types.get(bty).clone()
                && p.size == PtrSize::One
            {
                if let Some(ComptimeVal::Ptr(ComptimePtr::Slot {
                    slot: pslot,
                    path: mut npath,
                    offset,
                })) = self.heap.read_path(&self.types, slot, &path)
                {
                    if offset > 0 {
                        npath.push(ComptimePathStep::Index(offset));
                    }
                    bty = p.child;
                    let (idx, fty) = self.field_step(bty, name, pslot, &npath)?;
                    npath.push(ComptimePathStep::Field(idx));
                    let attrs = self.types.field_place(p.pointee(), bty, idx);
                    return Some((pslot, npath, fty, attrs));
                }
                return None;
            }
            let (idx, fty) = self.field_step(bty, name, slot, &path)?;
            path.push(ComptimePathStep::Field(idx));
            let attrs = self.types.field_place(attrs, bty, idx);
            return Some((slot, path, fty, attrs));
        }
        // Field write through a const pointer pointing to a mutable slot (e.g. `self: *Self`).
        let base_v = match self.eval_expr_flow(file, cid, frame, base, None) {
            EvalFlow::Value(v) => v,
            _ => return None,
        };
        if consts
            && let Some(t) = base_v.val.as_type()
            && let Some(owner) = self.types.container_id_of(t)
        {
            return self.decl_const_place(owner, name);
        }
        if consts
            && matches!(
                self.types.get(base_v.ty),
                TypeKind::Struct(_) | TypeKind::Union(_)
            )
            && let Some(slot) = self.value_slot(file, frame, base, &base_v)
        {
            let (idx, fty) = self.field_step(base_v.ty, name, slot, &[])?;
            let attrs = (self.types).field_place(self.slot_attrs(slot), base_v.ty, idx);
            return Some((slot, vec![ComptimePathStep::Field(idx)], fty, attrs));
        }
        if let TypeKind::Pointer(p) = self.types.get(base_v.ty).clone()
            && p.size == PtrSize::One
            && let ComptimeVal::Ptr(ComptimePtr::Slot {
                slot: pslot,
                path: mut npath,
                offset,
            }) = base_v.val
        {
            if offset > 0 {
                npath.push(ComptimePathStep::Index(offset));
            }
            let (idx, fty) = self.field_step(p.child, name, pslot, &npath)?;
            npath.push(ComptimePathStep::Field(idx));
            let attrs = self.types.field_place(p.pointee(), p.child, idx);
            return Some((pslot, npath, fty, attrs));
        }
        None
    }

    /// The comptime place `expr_id` names, in a comptime variable or, with
    /// `consts`, in a constant, whose slot holds it for its address.
    pub(super) fn resolve_place(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        expr_id: ExprId,
        consts: bool,
    ) -> Option<SlotPlace> {
        let expr = self.files[file.0 as usize].ast.expr(expr_id).clone();
        let root =
            |s: &Self, slot: u32, ty: TypeId| Some((slot, Vec::new(), ty, s.slot_attrs(slot)));
        match expr.kind {
            ExprKind::Ident(name) if self.bare_primitive(file, expr_id, &name).is_some() => None,
            ExprKind::Ident(name) => match frame.lookup(&name) {
                Some(LocalSlot::Var { slot, ty }) => root(self, slot, ty),
                _ if !consts => None,
                // A run-time local's address is a run-time value.
                Some(LocalSlot::Const(_)) if frame.lookup(&format!("&{name}")).is_some() => None,
                Some(LocalSlot::Const(v)) => {
                    let slot = self.const_slot(&v)?;
                    root(self, slot, v.ty)
                }
                None => match self.declaring_container(cid, &name) {
                    Some(owner) => self.decl_const_place(owner, &name),
                    None => match self.lookup_lexical(cid, &name)? {
                        DeclBinding::Comptime(v) => {
                            let slot = self.const_slot(&v)?;
                            root(self, slot, v.ty)
                        }
                        _ => None,
                    },
                },
            },
            ExprKind::Deref(inner) => {
                let v = match self.eval_expr_flow(file, cid, frame, inner, None) {
                    EvalFlow::Value(v) => v,
                    _ => return None,
                };
                self.deref_slot(v)
            }
            // An unwrap of a place that holds a payload is the payload's place.
            ref kind if let Some(inner) = kind.unwrapped() => {
                let (slot, mut path, ty, attrs) =
                    self.resolve_place(file, cid, frame, inner, consts)?;
                let payload = match self.types.get(ty) {
                    TypeKind::Optional(c) => *c,
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => return None,
                };
                match self.heap.read_path(&self.types, slot, &path)? {
                    ComptimeVal::Optional(Some(_)) | ComptimeVal::ErrorUnion(Ok(_)) => {}
                    _ => return None,
                }
                path.push(ComptimePathStep::Payload);
                let attrs = PlaceAttrs {
                    align: None,
                    ..attrs
                };
                Some((slot, path, payload, attrs))
            }
            ExprKind::Field { base, name, .. } => {
                self.field_place(file, cid, frame, base, &name, consts)
            }
            ExprKind::BuiltinCall { name, args } if name == "field" && args.len() == 2 => {
                let fname = self.arg_val(file, cid, frame, args[1], None)?;
                let fname = String::from_utf8(fname.val.as_bytes(&self.heap, &self.types)?).ok()?;
                self.field_place(file, cid, frame, args[0], &fname, consts)
            }
            ExprKind::Index { base, index } => {
                let idx_val = match self.eval_usize_operand(file, cid, frame, index) {
                    EvalFlow::Value(v) => v.as_usize()?,
                    _ => return None,
                };
                let at = self.files[file.0 as usize].ast.expr(index).span;
                if let Some((slot, mut path, bty, attrs)) =
                    self.resolve_place(file, cid, frame, base, consts)
                {
                    if !self.check_array_index(file, at, bty, idx_val) {
                        return None;
                    }
                    if let Some(fty) = self.tuple_field_place(bty, idx_val) {
                        path.push(ComptimePathStep::Field(idx_val));
                        let attrs = self.types.field_place(attrs, bty, idx_val);
                        return Some((slot, path, fty, attrs));
                    }
                    match self.types.get(bty).clone() {
                        TypeKind::Array(a) => {
                            // An element of a range is an element of the array holding it.
                            let idx = match path.last() {
                                Some(&ComptimePathStep::Range { start, .. }) => {
                                    path.pop();
                                    start.checked_add(idx_val)?
                                }
                                _ => idx_val,
                            };
                            path.push(ComptimePathStep::Index(idx));
                            let attrs =
                                (self.types).elem_place(attrs, a.child, Some(idx_val as u64));
                            return Some((slot, path, a.child, attrs));
                        }
                        TypeKind::Vector(v) => {
                            path.push(ComptimePathStep::Index(idx_val));
                            let attrs =
                                (self.types).elem_place(attrs, v.child, Some(idx_val as u64));
                            return Some((slot, path, v.child, attrs));
                        }
                        TypeKind::Pointer(p) => {
                            let held = self.heap.read_path(&self.types, slot, &path);
                            if let Some((pslot, ppath, offset)) =
                                held.and_then(|v| self.pointee_slot(&v))
                            {
                                return self.elem_of_slot_ptr(&p, pslot, ppath, offset, idx_val);
                            }
                        }
                        _ => {}
                    }
                }
                // Indexing through a const slice/pointer pointing to a mutable slot (e.g. `slice_param[i] = x`).
                let base_v = match self.eval_expr_flow(file, cid, frame, base, None) {
                    EvalFlow::Value(v) => v,
                    _ => return None,
                };
                if !self.check_array_index(file, at, base_v.ty, idx_val) {
                    return None;
                }
                if let TypeKind::Pointer(p) = self.types.get(base_v.ty).clone()
                    && let Some((slot, path, offset)) = self.pointee_slot(&base_v.val)
                {
                    return self.elem_of_slot_ptr(&p, slot, path, offset, idx_val);
                }
                if consts
                    && let TypeKind::Array(a) = self.types.get(base_v.ty).clone()
                    && let Some(slot) = self.value_slot(file, frame, base, &base_v)
                {
                    let attrs = self.slot_attrs(slot);
                    let attrs = (self.types).elem_place(attrs, a.child, Some(idx_val as u64));
                    return Some((slot, vec![ComptimePathStep::Index(idx_val)], a.child, attrs));
                }
                None
            }
            _ => None,
        }
    }

    /// The constant slot of the comptime-known value `v` of `e`, interned
    /// for the whole value so the address of a part of it keeps the layout
    /// around that part. A run-time local's value has no such slot.
    fn value_slot(
        &mut self,
        file: FileId,
        frame: &EvalFrame,
        e: ExprId,
        v: &TypedComptime,
    ) -> Option<u32> {
        if self.in_runtime_local(file, frame, e) {
            return None;
        }
        self.const_slot(v)
    }

    /// The slot place the pointer or slice `v` points to. A constant it
    /// points to is in the slot interned for that value, the one object it
    /// has, as Zig interns an anonymous value.
    fn pointee_slot(&mut self, v: &ComptimeVal) -> Option<(u32, Vec<ComptimePathStep>, usize)> {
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
    fn slot_attrs(&self, slot: u32) -> PlaceAttrs {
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
