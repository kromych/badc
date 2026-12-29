//! Operands taken by reference at comptime, as AstGen's result location
//! `ref` takes them: each is evaluated once and gives a place or a value.

use super::super::comptime_val::*;
use super::super::{DeclBinding, EvalSite, InitAddress, Peer, ResultLoc, Sema};
use super::{EvalFlow, EvalFrame, EvalMode, LocalSlot, SlotPlace};
use crate::zig::ast::*;
use crate::zig::hir::GlobalId;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// What an operand is when it is taken by reference.
#[derive(Clone)]
pub(super) enum Referent {
    /// A place in a comptime object.
    Object(SlotPlace),
    /// A place in a global variable, at a byte offset.
    Global(GlobalId, i64, TypeId, PlaceAttrs),
    /// What this pointer points to, where that is in no object: an element
    /// of constant bytes, or memory at a known address.
    Pointee(TypedComptime),
    /// A value: a temporary, or what is known of a run-time place, whose
    /// address has these attributes.
    Value(TypedComptime, Option<PlaceAttrs>),
}

use Referent::{Global, Object, Pointee, Value};

/// The operand of a construct with captures, where these point: its place in
/// a comptime object, if it has one, and the attributes of its address.
#[derive(Clone)]
pub(in crate::zig::sema) struct HeldOperand {
    pub(in crate::zig::sema) place: Option<(u32, Vec<ComptimePathStep>)>,
    pub(in crate::zig::sema) attrs: PlaceAttrs,
}

impl HeldOperand {
    pub(in crate::zig::sema) const TEMPORARY: Self = Self {
        place: None,
        attrs: PlaceAttrs::CONSTANT,
    };
}

impl Sema {
    /// The value of `e`, or the flow that leaves it.
    fn eval_value(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        e: ExprId,
        target: Option<TypeId>,
    ) -> Result<TypedComptime, EvalFlow> {
        match self.eval_expr_flow(file, cid, frame, e, target) {
            EvalFlow::Value(v) => Ok(v),
            flow => Err(flow),
        }
    }

    /// The operand `e` taken by reference, or the flow that leaves it. A
    /// constant is a place in the object interned for it with `consts`, else
    /// a value. An operand that is no place takes the result type `target`.
    pub(super) fn eval_ref(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        e: ExprId,
        consts: bool,
        target: Option<TypeId>,
    ) -> Result<Referent, EvalFlow> {
        let expr = self.files[file.0 as usize].ast.expr(e).clone();
        let at = (file, cid);
        let site = EvalSite {
            file,
            cid,
            span: expr.diagnostic_span(),
        };
        match expr.kind {
            ExprKind::Ident(name) => {
                if let Some(r) = self.named_ref(at, frame, (e, &name), consts) {
                    return Ok(r);
                }
            }
            ExprKind::Deref(inner) => {
                let p = self.eval_value(at, frame, inner, None)?;
                return Ok(self.pointee_ref(&p).unwrap_or(Pointee(p)));
            }
            ExprKind::Field {
                base,
                name,
                name_at,
            } => {
                let base = self.eval_ref(at, frame, base, consts, None)?;
                return self.field_ref(site, frame, base, (&name, name_at), consts);
            }
            ExprKind::BuiltinCall { name, args } if name == "field" && args.len() == 2 => {
                let base = self.eval_ref(at, frame, args[0], consts, None)?;
                let name = self.arg_val(file, cid, frame, args[1], None);
                let name = name.and_then(|n| n.val.as_bytes(&self.heap, &self.types));
                let Some(name) = name.and_then(|n| String::from_utf8(n).ok()) else {
                    return Err(frame.arg_flow.take().unwrap_or(EvalFlow::Err));
                };
                let name_at = self.expr_span(file, args[1]);
                return self.field_ref(site, frame, base, (&name, name_at), consts);
            }
            ExprKind::Index { base, index } => {
                let base = self.eval_ref(at, frame, base, consts, None)?;
                let i = match self.eval_usize_operand(file, cid, frame, index) {
                    EvalFlow::Value(v) => v,
                    flow => return Err(flow),
                };
                let index_at = self.expr_span(file, index);
                return self.elem_ref(site, frame, base, (i, index_at), consts);
            }
            ExprKind::UnwrapOptional(operand)
            | ExprKind::Try(operand)
            | ExprKind::Catch { lhs: operand, .. }
            | ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs: operand,
                ..
            } => {
                let held = self.eval_ref(at, frame, operand, consts, None)?;
                return self.payload_ref(site, frame, (e, operand), held, consts);
            }
            kind if passes_ref(&kind) => {
                let by_ref = ResultLoc::Ref(None);
                let p = match self.eval_flow_in(file, cid, frame, e, &by_ref, false) {
                    EvalFlow::Value(p) => p,
                    flow => return Err(flow),
                };
                return Ok(self.pointee_ref(&p).unwrap_or(Pointee(p)));
            }
            _ => {}
        }
        Ok(Value(self.eval_value(at, frame, e, target)?, None))
    }

    /// The type of what `r` is.
    pub(super) fn referent_ty(&self, r: &Referent) -> TypeId {
        match r {
            Object((_, _, ty, _)) | Global(_, _, ty, _) => *ty,
            Value(v, _) => v.ty,
            Pointee(p) => match self.types.get(p.ty) {
                TypeKind::Pointer(info) => info.child,
                _ => p.ty,
            },
        }
    }

    /// The value in the place `r` now.
    pub(super) fn read_ref(
        &mut self,
        mode: EvalMode,
        r: Referent,
    ) -> Result<TypedComptime, EvalFlow> {
        let ty = self.referent_ty(&r);
        let val = match r {
            Object((slot, path, ..)) => {
                let held = self.heap.read_path(&self.types, slot, &path);
                let held = held.or_else(|| self.sentinel_at(slot, &path));
                held.unwrap_or(ComptimeVal::Undef)
            }
            Global(..) => ComptimeVal::RuntimeValue,
            Pointee(p) => {
                return match self.deref_value(mode, p) {
                    EvalFlow::Value(v) => Ok(v),
                    flow => Err(flow),
                };
            }
            Value(v, _) => return Ok(v),
        };
        Ok(TypedComptime::new(ty, val))
    }

    /// The value at `path` when it is the sentinel after an array's elements,
    /// which the object does not hold.
    fn sentinel_at(&self, slot: u32, path: &[ComptimePathStep]) -> Option<ComptimeVal> {
        let (&ComptimePathStep::Index(i), array) = path.split_last()? else {
            return None;
        };
        let TypeKind::Array(a) = self.types.get(self.slot_place(slot, array)?.0) else {
            return None;
        };
        let sentinel = a.sentinel.filter(|_| i as u64 == a.len)?;
        Some(self.types.sentinel_val(sentinel).clone())
    }

    /// The value of the operand `e` of a construct with captures, and with
    /// `by_ref` where a pointer to it points.
    pub(super) fn eval_operand(
        &mut self,
        at: (FileId, ContainerId),
        frame: &mut EvalFrame,
        e: ExprId,
        by_ref: bool,
        target: Option<TypeId>,
    ) -> Result<(TypedComptime, HeldOperand), EvalFlow> {
        if !by_ref {
            let v = self.eval_value(at, frame, e, target)?;
            return Ok((v, HeldOperand::TEMPORARY));
        }
        let r = self.eval_ref(at, frame, e, true, target)?;
        let held = match &r {
            Object((slot, path, _, attrs)) => HeldOperand {
                place: Some((*slot, path.clone())),
                attrs: *attrs,
            },
            r => HeldOperand {
                place: None,
                attrs: self.run_time_attrs(r).unwrap_or(PlaceAttrs::CONSTANT),
            },
        };
        Ok((self.read_ref(frame.mode, r)?, held))
    }

    /// The address of `r`: a run-time place has a run-time one, and a value
    /// that of a constant.
    pub(super) fn ref_address(&mut self, r: Referent) -> TypedComptime {
        match r {
            Object((slot, path, ty, attrs)) => {
                let ptr = ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                };
                TypedComptime::new(self.types.place_ptr(ty, attrs), ComptimeVal::Ptr(ptr))
            }
            Global(id, offset, ty, attrs) => {
                let ptr_ty = self.types.place_ptr(ty, attrs);
                TypedComptime::new(ptr_ty, self.global_addr(id, offset))
            }
            Pointee(p) => {
                let ty = self.referent_ty(&Pointee(p.clone()));
                let attrs = self.types.pointee_place(p.ty).unwrap_or_default();
                TypedComptime::new(self.types.place_ptr(ty, attrs), p.val)
            }
            Value(v, Some(attrs)) => {
                let ptr_ty = self.types.place_ptr(v.ty, attrs);
                TypedComptime::new(ptr_ty, ComptimeVal::RuntimeValue)
            }
            Value(v, None) => {
                let ptr_ty = self.types.place_ptr(v.ty, PlaceAttrs::CONSTANT);
                let val = match v.val {
                    ComptimeVal::RuntimeValue => ComptimeVal::RuntimeValue,
                    val => ComptimeVal::Ptr(ComptimePtr::Const {
                        val: Box::new(val),
                        ty: v.ty,
                    }),
                };
                TypedComptime::new(ptr_ty, val)
            }
        }
    }

    /// What the pointer `p` points to. `None` for a pointer whose pointee
    /// only a read through it knows.
    pub(super) fn pointee_ref(&mut self, p: &TypedComptime) -> Option<Referent> {
        let attrs = self.types.pointee_place(p.ty)?;
        let child = match self.types.get(p.ty) {
            TypeKind::Pointer(info) if info.size != PtrSize::Slice => Some(info.child),
            _ => None,
        };
        match &p.val {
            ComptimeVal::Ptr(ComptimePtr::Slot { .. })
            | ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { .. },
                ..
            } => self.deref_slot(p.clone()).map(Object),
            ComptimeVal::Ptr(ComptimePtr::Global { id, offset }) => {
                Some(Global(*id, *offset, child?, attrs))
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty }) if child == Some(*ty) => {
                let held = TypedComptime::new(*ty, (**val).clone());
                Some(match self.const_slot(&held) {
                    Some(slot) => Object((slot, Vec::new(), held.ty, attrs)),
                    None => Value(held, None),
                })
            }
            ComptimeVal::RuntimeValue => {
                let held = TypedComptime::new(child?, ComptimeVal::RuntimeValue);
                Some(Value(held, Some(attrs)))
            }
            _ => None,
        }
    }

    /// The constant `v` as the object interned for it.
    fn constant_ref(&mut self, v: TypedComptime) -> Referent {
        match self.const_slot(&v) {
            Some(slot) => Object((slot, Vec::new(), v.ty, self.slot_attrs(slot))),
            None => Value(v, None),
        }
    }

    fn named_ref(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &EvalFrame,
        (e, name): (ExprId, &str),
        consts: bool,
    ) -> Option<Referent> {
        if self.bare_primitive(file, e, name).is_some() {
            return None;
        }
        let constant = |s: &mut Self, v| match consts {
            true => s.constant_ref(v),
            false => Value(v, None),
        };
        match frame.lookup(name) {
            Some(LocalSlot::Var { slot, ty }) => {
                Some(Object((slot, Vec::new(), ty, self.slot_attrs(slot))))
            }
            // The scope of a run-time local has the type of its address, too.
            Some(LocalSlot::Const(v)) => match frame.lookup(&format!("&{name}")) {
                Some(LocalSlot::Const(p)) => {
                    let attrs = self
                        .types
                        .pointee_place(p.ty)
                        .unwrap_or(PlaceAttrs::CONSTANT);
                    Some(Value(v, Some(attrs)))
                }
                _ => Some(constant(self, v)),
            },
            None => match self.declaring_container(cid, name) {
                Some(owner) => self.declared_ref(owner, name, consts),
                None => match self.lookup_lexical(cid, name)? {
                    DeclBinding::Comptime(v) => Some(constant(self, v)),
                    _ => None,
                },
            },
        }
    }

    /// The declaration `name` of `owner`: a global, or with `consts` the
    /// object of a constant.
    fn declared_ref(&mut self, owner: ContainerId, name: &str, consts: bool) -> Option<Referent> {
        let pending = self.initializing.get(&(owner, name.into()));
        let is_variable = matches!(pending, Some(InitAddress::Variable { .. }));
        if consts
            && !is_variable
            && let Some(place) = self.decl_const_place(owner, name)
        {
            return Some(Object(place));
        }
        let DeclBinding::Global { id, ty, is_const } = self.global_place(owner, name)? else {
            return None;
        };
        let attrs = PlaceAttrs {
            is_const,
            align: self.hir_globals.get(id.0 as usize).and_then(|g| g.align),
            ..Default::default()
        };
        Some(Global(id, 0, ty, attrs))
    }

    /// What has the fields of `r`: a single-item pointer has those of what it
    /// points to. A pointer to an array has its own `ptr` and `len`.
    fn with_fields(&mut self, mode: EvalMode, r: Referent) -> Result<Referent, EvalFlow> {
        let ty = self.referent_ty(&r);
        let points = match self.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => return Ok(r),
        };
        let p = self.read_ref(mode, r)?;
        Ok(match self.types.get(points) {
            TypeKind::Array(_) => Value(p, None),
            _ => self.pointee_ref(&p).unwrap_or(Pointee(p)),
        })
    }

    /// The field `name` of `base`, or of what it points to.
    fn field_ref(
        &mut self,
        site: EvalSite,
        frame: &EvalFrame,
        base: Referent,
        (name, name_at): (&str, Span),
        consts: bool,
    ) -> Result<Referent, EvalFlow> {
        // The address of a part of a constant keeps the layout around it.
        let base = match self.with_fields(frame.mode, base)? {
            Value(v, None)
                if consts
                    && matches!(
                        self.types.get(v.ty),
                        TypeKind::Struct(_) | TypeKind::Union(_)
                    ) =>
            {
                self.constant_ref(v)
            }
            base => base,
        };
        let ty = self.referent_ty(&base);
        match &base {
            Object((slot, path, _, attrs)) => {
                if let Some((i, field_ty)) = self.field_step(ty, name, *slot, path) {
                    let mut path = path.clone();
                    path.push(ComptimePathStep::Field(i));
                    let attrs = self.types.field_place(*attrs, ty, i);
                    return Ok(Object((*slot, path, field_ty, attrs)));
                }
            }
            Global(id, offset, _, attrs) => {
                self.ensure_fields(ty);
                if let TypeKind::Struct(s) = self.types.get(ty)
                    && let Some(i) = s.fields.iter().position(|f| f.name == name)
                {
                    let (at, field_ty) = (s.fields[i].offset as i64, s.fields[i].ty);
                    let attrs = self.types.field_place(*attrs, ty, i);
                    return Ok(Global(*id, offset + at, field_ty, attrs));
                }
            }
            Pointee(_) | Value(..) => {}
        }
        let attrs = self.run_time_attrs(&base).map(|attrs| {
            self.ensure_fields(ty);
            let index = match self.types.get(ty) {
                TypeKind::Struct(s) => s.fields.iter().position(|f| f.name == name),
                TypeKind::Union(u) => u.fields.iter().position(|f| f.name == name),
                _ => None,
            };
            index.map_or(attrs, |i| self.types.field_place(attrs, ty, i))
        });
        let held = match (base, self.types.get(ty)) {
            // The type of an array has its length.
            (Object(_), TypeKind::Array(_)) => TypedComptime::new(ty, ComptimeVal::RuntimeValue),
            (base, _) => self.read_ref(frame.mode, base)?,
        };
        if let Some(owner) = held
            .val
            .as_type()
            .and_then(|t| self.types.container_id_of(t))
        {
            if consts {
                self.ensure_container_fields(owner);
            }
            if let Some(r) = self.declared_ref(owner, name, consts) {
                return Ok(r);
            }
        }
        match self.eval_field_in(site.file, held, name, site.span, frame.mode) {
            Some(v) => Ok(Value(v, attrs)),
            None => {
                self.report_missing_field(site.file, name_at, ty, name);
                Err(EvalFlow::Err)
            }
        }
    }

    /// The attributes of the address of a place that only the run time has.
    pub(super) fn run_time_attrs(&self, r: &Referent) -> Option<PlaceAttrs> {
        match r {
            Value(_, attrs) => *attrs,
            Global(.., attrs) => Some(*attrs),
            Pointee(p) => self.types.pointee_place(p.ty),
            Object(_) => None,
        }
    }

    /// The element of `base` at `index`. The pointer that a place holds is
    /// read here, after the index was evaluated.
    fn elem_ref(
        &mut self,
        site: EvalSite,
        frame: &EvalFrame,
        base: Referent,
        (index, index_at): (TypedComptime, Span),
        consts: bool,
    ) -> Result<Referent, EvalFlow> {
        let (file, span) = (site.file, site.span);
        let base = match base {
            Value(v, None) if consts && matches!(self.types.get(v.ty), TypeKind::Array(_)) => {
                self.constant_ref(v)
            }
            base => base,
        };
        let ty = self.referent_ty(&base);
        // A run-time index selects an element that only the run time knows.
        if matches!(index.val, ComptimeVal::RuntimeValue) {
            let unknown = TypedComptime::new(ty, ComptimeVal::RuntimeValue);
            let v = match self.eval_comptime_index(file, span, unknown, 0) {
                EvalFlow::Value(v) => TypedComptime::new(v.ty, ComptimeVal::RuntimeValue),
                flow => return Err(flow),
            };
            let own = match &base {
                Object((.., attrs)) => Some(*attrs),
                base => self.run_time_attrs(base),
            };
            let place = self.types.pointee_place(ty).or(own);
            let place = place.unwrap_or(PlaceAttrs::CONSTANT);
            let attrs = self.types.elem_place(place, v.ty, None);
            return Ok(Value(v, Some(attrs)));
        }
        let Some(i) = index.as_usize() else {
            return Err(EvalFlow::Err);
        };
        if !self.check_array_index(file, index_at, ty, i) {
            return Err(EvalFlow::Err);
        }
        match &base {
            Object((slot, path, _, attrs)) => {
                if let Some(place) = self.object_elem((*slot, path.clone(), ty, *attrs), i) {
                    return Ok(Object(place));
                }
            }
            Global(id, offset, _, attrs) => {
                if let TypeKind::Array(a) = self.types.get(ty) {
                    let elem = a.child;
                    let delta = (i as u64).checked_mul(self.size_of(elem));
                    let delta = delta.and_then(|d| i64::try_from(d).ok());
                    if let Some(at) = delta.and_then(|d| offset.checked_add(d)) {
                        let attrs = self.types.elem_place(*attrs, elem, Some(i as u64));
                        return Ok(Global(*id, at, elem, attrs));
                    }
                }
            }
            Pointee(_) | Value(..) => {}
        }
        if matches!(self.types.get(ty), TypeKind::Pointer(_)) {
            let p = self.read_ref(frame.mode, base)?;
            return self.pointed_elem(site, frame.mode, p, (i, index_at));
        }
        if matches!(&base, Pointee(_)) {
            let p = self.ref_address(base);
            return self.pointed_elem(site, frame.mode, p, (i, index_at));
        }
        let attrs = self.run_time_attrs(&base);
        let mut held = self.read_ref(frame.mode, base)?;
        // An element of an undefined value is undefined.
        let is_undefined = matches!(held.val, ComptimeVal::Undef);
        if is_undefined {
            held.val = ComptimeVal::RuntimeValue;
        }
        let v = match self.eval_comptime_index(file, span, held, i) {
            EvalFlow::Value(v) if is_undefined && v.val.holds_runtime() => {
                TypedComptime::new(v.ty, ComptimeVal::Undef)
            }
            EvalFlow::Value(v) => v,
            flow => return Err(flow),
        };
        let attrs = attrs.map(|a| self.part_place(a, ty, v.ty, i));
        Ok(Value(v, attrs))
    }

    /// The attributes of element or tuple field `i`, of type `elem`, of a
    /// `holder` in a place with the attributes `attrs`.
    fn part_place(&self, attrs: PlaceAttrs, holder: TypeId, elem: TypeId, i: usize) -> PlaceAttrs {
        match self.types.get(holder) {
            TypeKind::Struct(_) => self.types.field_place(attrs, holder, i),
            _ => self.types.elem_place(attrs, elem, Some(i as u64)),
        }
    }

    /// Element `i` of what the pointer or slice `p` points to: a place in an
    /// object, or what `&p[i]` points to. A pointer to a copy of a constant has
    /// elements that are values.
    fn pointed_elem(
        &mut self,
        site: EvalSite,
        mode: EvalMode,
        mut p: TypedComptime,
        (i, index_at): (usize, Span),
    ) -> Result<Referent, EvalFlow> {
        let TypeKind::Pointer(info) = self.types.get(p.ty).clone() else {
            return Err(EvalFlow::Err);
        };
        if !self.check_slice_index((site.file, index_at), &p, i) {
            return Err(EvalFlow::Err);
        }
        if let Some((slot, path, offset)) = self.pointee_slot(&p.val)
            && let Some(place) = self.elem_of_slot_ptr(&info, slot, path, offset, i)
        {
            return Ok(Object(place));
        }
        if matches!(p.val, ComptimeVal::Undef) {
            // An element of an undefined slice or array pointer has an
            // undefined address. A many-item pointer has to be defined.
            if matches!(info.size, PtrSize::Many | PtrSize::C) {
                let msg = "use of undefined value here causes illegal behavior";
                self.err(site.file, site.span, msg);
                return Err(EvalFlow::Err);
            }
            // The operand of `@TypeOf` reads through no pointer.
            if mode.type_only {
                p.val = ComptimeVal::RuntimeValue;
            }
        }
        let elem = match self.types.get(info.child) {
            TypeKind::Array(a) if info.size == PtrSize::One => Some(a.child),
            _ if info.size == PtrSize::One => None,
            _ => Some(info.child),
        };
        if let Some(elem) = elem {
            let attrs = self.types.elem_place(info.pointee(), elem, Some(i as u64));
            let ty = self.types.place_ptr(elem, attrs);
            if let Some(p) = self.seq_elem_ptr(&p, i, ty) {
                return Ok(self.pointee_ref(&p).unwrap_or(Pointee(p)));
            }
        }
        let attrs = (p.val.holds_runtime()).then(|| info.pointee());
        match self.eval_comptime_index(site.file, site.span, p, i) {
            EvalFlow::Value(v) => {
                let attrs = attrs.map(|a| self.part_place(a, info.child, v.ty, i));
                Ok(Value(v, attrs))
            }
            flow => Err(flow),
        }
    }

    /// Element `i` of the array, vector, tuple, or pointer at a place in a
    /// comptime object.
    fn object_elem(&mut self, place: SlotPlace, i: usize) -> Option<SlotPlace> {
        let (slot, mut path, ty, attrs) = place;
        if let Some(field_ty) = self.tuple_field_place(ty, i) {
            path.push(ComptimePathStep::Field(i));
            return Some((slot, path, field_ty, self.types.field_place(attrs, ty, i)));
        }
        let (elem, at) = match self.types.get(ty) {
            TypeKind::Array(a) => {
                let elem = a.child;
                // An element of a range is an element of the array holding it.
                match path.last() {
                    Some(&ComptimePathStep::Range { start, .. }) => {
                        path.pop();
                        (elem, start.checked_add(i)?)
                    }
                    _ => (elem, i),
                }
            }
            TypeKind::Vector(v) => (v.child, i),
            _ => return None,
        };
        path.push(ComptimePathStep::Index(at));
        let attrs = self.types.elem_place(attrs, elem, Some(i as u64));
        Some((slot, path, elem, attrs))
    }

    /// The payload of `held`, the operand `operand` of the unwrap `e`, or what
    /// the unwrap gives in its place.
    fn payload_ref(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        (e, operand): (ExprId, ExprId),
        held: Referent,
        consts: bool,
    ) -> Result<Referent, EvalFlow> {
        let EvalSite { file, cid, span } = site;
        let v = self.read_ref(frame.mode, held.clone())?;
        let v = match &self.files[file.0 as usize].ast.expr(e).kind {
            ExprKind::UnwrapOptional(_) => self.null_tested(v),
            ExprKind::Binary { .. } => {
                let v = self.null_tested(v);
                self.c_pointer_optional(v)
            }
            _ => v,
        };
        let (payload, err) = match self.types.get(v.ty) {
            TypeKind::Optional(c) => (*c, TypeId::ANYERROR),
            TypeKind::ErrorUnion { payload, err } => (*payload, *err),
            _ => (v.ty, v.ty),
        };
        let code = match v.val {
            ComptimeVal::Optional(Some(inner)) | ComptimeVal::ErrorUnion(Ok(inner)) => {
                return Ok(match held {
                    Object((slot, mut path, ty, attrs)) if ty == v.ty => {
                        path.push(ComptimePathStep::Payload);
                        let attrs = self.types.payload_place(attrs, ty);
                        Object((slot, path, payload, attrs))
                    }
                    held => {
                        let attrs = self.run_time_attrs(&held);
                        let attrs = attrs.map(|a| self.types.payload_place(a, v.ty));
                        Value(TypedComptime::new(payload, *inner), attrs)
                    }
                });
            }
            ComptimeVal::Optional(None) | ComptimeVal::Null => None,
            ComptimeVal::ErrorUnion(Err(code)) | ComptimeVal::Error(code) => Some(code),
            ComptimeVal::RuntimeValue => {
                let is_try = matches!(
                    self.files[file.0 as usize].ast.expr(e).kind,
                    ExprKind::Try(_)
                );
                // The address that a run-time `try` gives keeps all.
                let attrs = self.run_time_attrs(&held).map(|a| match is_try {
                    true => a,
                    false => self.types.payload_place(a, v.ty),
                });
                let found = Value(TypedComptime::new(payload, v.val), attrs);
                return self.handled_ref(site, frame, e, (found, err), consts);
            }
            val => return Ok(Value(TypedComptime::new(v.ty, val), None)),
        };
        let handler = match self.files[file.0 as usize].ast.expr(e).kind.clone() {
            ExprKind::Catch { capture, rhs, .. } => {
                let e = code.map(|c| TypedComptime::new(err, ComptimeVal::Error(c)));
                (capture.map(|c| c.name).zip(e), rhs)
            }
            ExprKind::Binary { rhs, .. } => (None, rhs),
            ExprKind::Try(_) if let Some(code) = code => {
                let set = self.error_set_of(v.ty).unwrap_or(v.ty);
                let e = TypedComptime::new(set, ComptimeVal::Error(code));
                let at = self.expr_span(file, operand);
                return Err(EvalFlow::Return(self.returned(file, at, frame, e)));
            }
            _ => {
                self.err(file, span, "unwrapped null optional at comptime");
                return Err(EvalFlow::Err);
            }
        };
        let (captured, rhs) = handler;
        frame.push_scope();
        if let Some((name, value)) = captured {
            frame.insert(name, LocalSlot::Const(value));
        }
        let r = self.eval_ref((file, cid), frame, rhs, consts, None);
        frame.pop_scope();
        r
    }

    /// What `e`, a `catch` or an `orelse` on an operand that only the run time
    /// knows, gives in an `@TypeOf` operand: the payload `found`, or what the
    /// handler gives, by a pointer of the peer type of both addresses.
    fn handled_ref(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        e: ExprId,
        (found, err): (Referent, TypeId),
        consts: bool,
    ) -> Result<Referent, EvalFlow> {
        let EvalSite { file, cid, span } = site;
        let (captured, rhs) = match self.files[file.0 as usize].ast.expr(e).kind.clone() {
            ExprKind::Catch { capture, rhs, .. } => (capture.map(|c| c.name), rhs),
            ExprKind::Binary { rhs, .. } => (None, rhs),
            _ => return Ok(found),
        };
        if !frame.mode.type_only {
            return Ok(found);
        }
        frame.push_scope();
        if let Some(name) = captured {
            let e = TypedComptime::new(err, ComptimeVal::RuntimeValue);
            frame.insert(name, LocalSlot::Const(e));
        }
        let handler = self.eval_ref((file, cid), frame, rhs, consts, None);
        frame.pop_scope();
        let handler = match handler {
            Ok(r) if self.referent_ty(&r) != TypeId::NORETURN => r,
            Err(EvalFlow::Err) => return Err(EvalFlow::Err),
            _ => return Ok(found),
        };
        let [a, b] = [found, handler].map(|r| self.ref_address(r).ty);
        let ty = match a == b {
            true => a,
            false => self.peer_type_at(file, span, Peer::typed(a, None), Peer::typed(b, None)),
        };
        let p = TypedComptime::new(ty, ComptimeVal::RuntimeValue);
        Ok(self.pointee_ref(&p).unwrap_or(Pointee(p)))
    }

    /// The place in a comptime variable that a store to `lhs` writes.
    pub(super) fn store_place(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        lhs: ExprId,
    ) -> Result<(u32, Vec<ComptimePathStep>, TypeId), EvalFlow> {
        let place = self.eval_ref((file, cid), frame, lhs, true, None)?;
        self.writable((file, lhs), place).ok_or(EvalFlow::Err)
    }

    /// `place`, which `lhs` names, in the comptime variable that holds it. An
    /// error for a constant and for a place that only the run time has.
    pub(super) fn writable(
        &mut self,
        (file, lhs): (FileId, ExprId),
        place: Referent,
    ) -> Option<(u32, Vec<ComptimePathStep>, TypeId)> {
        let is_const = match place {
            Object((slot, path, ty, attrs)) if !attrs.is_const => return Some((slot, path, ty)),
            Object(_) | Value(_, None) => true,
            r => self.run_time_attrs(&r).is_none_or(|a| a.is_const),
        };
        let span = self.files[file.0 as usize].ast.expr(lhs).span;
        let msg = match is_const {
            true => "cannot assign to constant",
            false => "unable to evaluate comptime expression: store to a runtime value",
        };
        self.err(file, span, msg);
        None
    }
}

/// Whether AstGen passes the result location `ref` on to the branches of an
/// expression: an `if` with an `else`, a `switch`, a labeled block, and what
/// `comptime` and `nosuspend` precede.
pub(super) fn passes_ref(kind: &ExprKind) -> bool {
    match kind {
        ExprKind::If { else_expr, .. } => else_expr.is_some(),
        ExprKind::Switch { .. } | ExprKind::Comptime(_) | ExprKind::NoSuspend(_) => true,
        ExprKind::Block { label, .. } => label.is_some(),
        _ => false,
    }
}
