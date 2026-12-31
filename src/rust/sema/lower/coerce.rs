//! Coercions and casts between concrete types.

use super::super::typeck::ty::{AdtId, Principal, TyKind};
use super::*;
use crate::rust::call_kind::CallKind;
use crate::rust::types::BoundLifetimes;
use crate::rust::types::MonoArg;

/// How a pointer to a sized value becomes a pointer to an unsized one.
enum Unsize {
    /// An array of this length becomes a slice.
    Slice(u64),
    /// A value becomes an object.
    Object { concrete: TypeId, object: TypeId },
    /// An object becomes an object of a supertrait.
    Upcast { from: TypeId, to: TypeId },
}

impl Lowerer<'_> {
    /// `e` where a value of type `to` is expected.
    pub(super) fn expr_to(&mut self, e: &Expr, to: TypeId) -> Res<HirExpr> {
        let v = self.expr(e)?;
        self.value_to(e, v, to)
    }

    /// The value `v` that belongs to `e` where one of type `to` is expected.
    pub(super) fn value_to(&mut self, e: &Expr, v: HirExpr, to: TypeId) -> Res<HirExpr> {
        let Some(derefs) = self.types.through.get(&expr_key(e)) else {
            return self.coerce(v, to);
        };
        let derefs = derefs.get();
        if v.ty == TY_NEVER {
            return Ok(v);
        }
        let TypeKind::Ref { mutable, inner } = self.kind(to) else {
            return self.mismatch(v.ty, to, v.span);
        };
        let mut p = self.deref(Place::Hir(v), mutable)?;
        for _ in 0..derefs {
            p = self.deref(p, mutable)?;
        }
        let e = self.reached(p)?;
        if !self.sema.is_subtype(e.ty, inner) {
            return self.mismatch(e.ty, inner, e.span);
        }
        Ok(self.addr_of(HirExpr { ty: inner, ..e }, mutable))
    }

    /// `v` as a value of type `to`, as the two types tell.
    pub(super) fn coerce(&mut self, v: HirExpr, to: TypeId) -> Res<HirExpr> {
        let from = v.ty;
        if from == to || from == TY_NEVER {
            return Ok(v);
        }
        if self.sema.is_subtype(from, to) {
            return Ok(HirExpr { ty: to, ..v });
        }
        match (self.kind(from), self.kind(to)) {
            (TypeKind::Ref { inner: a, .. }, TypeKind::Ref { inner: b, .. })
            | (
                TypeKind::Ref { inner: a, .. } | TypeKind::Ptr { inner: a, .. },
                TypeKind::Ptr { inner: b, .. },
            ) => match self.unsizing(a, b)? {
                Some(u) => self.unsize(v, u, to),
                None if self.sema.is_subtype(a, b) => Ok(cast(v, to)),
                None => self.mismatch(from, to, v.span),
            },
            (TypeKind::Struct(_), TypeKind::FnPtr(_)) => self.fn_pointer(v, to),
            // A pointer to a safe function becomes one to an unsafe one.
            (TypeKind::FnPtr(_), TypeKind::FnPtr(_)) => Ok(cast(v, to)),
            (TypeKind::Struct(_), TypeKind::Struct(_)) => self.coerce_struct(v, to),
            // Only a diverging expression before `v` lets the checker expect `!`.
            (_, TypeKind::Never) => {
                let end = hir(HirExprKind::Unit, TY_NEVER, v.span);
                Ok(block(alloc::vec![stmt(v)], end))
            }
            _ => self.mismatch(from, to, v.span),
        }
    }

    fn mismatch<T>(&self, from: TypeId, to: TypeId, span: Span) -> Res<T> {
        let name = |t| self.sema.types.type_name(t);
        let (from, to) = (name(from), name(to));
        self.err(
            span,
            alloc::format!("mismatched types: expected `{to}`, found `{from}`"),
        )
    }

    /// How a pointer to `a` coerces to a pointer to the unsized `b`.
    fn unsizing(&mut self, a: TypeId, b: TypeId) -> Res<Option<Unsize>> {
        if self.sema.is_subtype(a, b) {
            return Ok(None);
        }
        self.sema.demand_parts(a, Span::DUMMY)?;
        self.sema.demand_parts(b, Span::DUMMY)?;
        if let (&TypeKind::Array { elem, len }, &TypeKind::Slice(e)) =
            (self.sema.types.get(a), self.sema.types.get(b))
            && self.sema.is_subtype(elem, e)
        {
            return Ok(Some(Unsize::Slice(len)));
        }
        Ok(match (self.sema.types.get(a), self.sema.types.get(b)) {
            (TypeKind::DynTrait(_), TypeKind::DynTrait(_)) => {
                Some(Unsize::Upcast { from: a, to: b })
            }
            (_, TypeKind::DynTrait(_)) if !self.sema.types.is_unsized(a) => {
                let (concrete, object) = (a, b);
                Some(Unsize::Object { concrete, object })
            }
            (TypeKind::Struct(s), TypeKind::Struct(t)) => {
                let origin = |id| self.sema.mono_type_origin.get(&id).map(|(gid, _)| *gid);
                let is_same = origin(a).is_some() && origin(a) == origin(b);
                match (s.fields.last(), t.fields.last()) {
                    (Some(x), Some(y)) if is_same => return self.unsizing(x.ty, y.ty),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    fn unsize(&mut self, v: HirExpr, how: Unsize, to: TypeId) -> Res<HirExpr> {
        let span = v.span;
        let v = Box::new(v);
        let kind = match how {
            Unsize::Slice(len) => HirExprKind::ArrayToSlice { array_ptr: v, len },
            Unsize::Object { concrete, object } => {
                let vtable = self.sema.vtable_instance(concrete, object)?;
                HirExprKind::UnsizeToDyn { expr: v, vtable }
            }
            Unsize::Upcast { from, to: object } => match self.sema.upcast_slot(from, object)? {
                Some(vtable_slot) => HirExprKind::DynUpcast {
                    expr: v,
                    vtable_slot,
                },
                None => HirExprKind::Cast { expr: v },
            },
        };
        Ok(hir(kind, to, span))
    }

    /// The pointer to the function that `v`, a function item or a closure, is.
    fn fn_pointer(&mut self, v: HirExpr, to: TypeId) -> Res<HirExpr> {
        let ty = self.sema.ty_of(v.ty);
        let (span, writes) = (v.span, v.may_write());
        let f = match self.sema.tys.kind(ty).clone() {
            TyKind::FnDef(def, args) => self.fn_ref(def, &args, to, span)?,
            TyKind::Closure(..) => {
                let id = self.sema.closure_pointer(ty)?;
                hir(HirExprKind::FnRef(id), to, span)
            }
            _ => return self.mismatch(v.ty, to, span),
        };
        Ok(match writes {
            true => block(alloc::vec![stmt(v)], f),
            false => f,
        })
    }

    /// A struct of which one field is a pointer that becomes a pointer to an unsized type.
    fn coerce_struct(&mut self, v: HirExpr, to: TypeId) -> Res<HirExpr> {
        let (from, span) = (v.ty, v.span);
        let origin = |id| self.sema.mono_type_origin.get(&id).map(|(gid, _)| *gid);
        if origin(from).is_none() || origin(from) != origin(to) {
            return self.mismatch(from, to, span);
        }
        let f = self.sema.struct_coercion(from, to)?;
        let args = alloc::vec![v];
        Ok(hir(HirExprKind::CallDirect { callee: f, args }, to, span))
    }

    fn is_cast_as_f64(&mut self, ty: TypeId) -> bool {
        let Some(AdtId::Plain(id)) = self.sema.f16_type() else {
            return false;
        };
        id == ty
    }

    /// `v as to`.
    pub(super) fn cast_to(&mut self, v: HirExpr, to: TypeId) -> Res<HirExpr> {
        let from = v.ty;
        if from == to || from == TY_NEVER {
            return Ok(v);
        }
        if self.sema.is_subtype(from, to) {
            return Ok(HirExpr { ty: to, ..v });
        }
        if self.is_cast_as_f64(from) {
            let method = ("$float", "CastFloat", "to_f64");
            let v = self.call_trait(method, &[from], alloc::vec![v])?;
            return self.cast_to(v, to);
        }
        if self.is_cast_as_f64(to) {
            let v = self.cast_to(v, TY_F64)?;
            return self.call_trait(("$float", "CastFloat", "from_f64"), &[to], alloc::vec![v]);
        }
        let v = match self.kind(from) {
            // A function item or a closure is cast through its pointer.
            TypeKind::Struct(_) if !matches!(self.kind(to), TypeKind::Struct(_)) => {
                let ty = self.sema.ty_of(from);
                let ptr = self.sema.fn_pointer_type(ty)?;
                self.fn_pointer(v, ptr)?
            }
            _ => v,
        };
        if v.ty == to {
            return Ok(v);
        }
        let types = &self.sema.types;
        let widens = types.is_fat_ptr(to) && !types.is_fat_ptr(v.ty);
        let is_array_ptr = match (types.get(v.ty), types.get(to)) {
            // `&[T; N] as *const T`
            (TypeKind::Ref { inner, .. }, TypeKind::Ptr { inner: elem, .. }) => {
                matches!(types.get(*inner), TypeKind::Array { elem: e, .. } if e == elem)
            }
            _ => false,
        };
        if is_array_ptr || !widens && types.is_primitive_cast(v.ty, to) {
            return Ok(cast(v, to));
        }
        self.coerce(v, to)
    }
}

impl Sema {
    /// The function pointer type to which a function item or a closure coerces.
    pub(super) fn fn_pointer_type(&mut self, ty: Ty) -> Res<TypeId> {
        let (params, ret, call) = match self.tys.kind(ty).clone() {
            TyKind::FnDef(def, args) => {
                let info = self.def_info(def)?;
                let (params, ret) = self.fn_types(def, &args)?;
                (params, ret, info.sig.call)
            }
            TyKind::Closure(id, args) => {
                let (params, ret) = self.closure_types(id, &args)?;
                (params, ret, CallKind::default())
            }
            _ => return Err(self.type_error("the type is not a function", ty)),
        };
        Ok(self.types.intern_fn_ptr(FnPtrType {
            params,
            ret,
            call,
            binds: BoundLifetimes::None,
        }))
    }

    /// The function that does the coercion of the struct `from` to `to`. The coerced value is an
    /// operand of the call, so that its temporaries live as long as those of other operands.
    fn struct_coercion(&mut self, from: TypeId, to: TypeId) -> Res<FnId> {
        if let Some(&id) = self.defs.instances.coercions.get(&(from, to)) {
            return Ok(id);
        }
        let (Some(gid), TypeKind::Struct(s), TypeKind::Struct(t)) = (
            self.core_type("mem", "ManuallyDrop"),
            self.types.get(from).clone(),
            self.types.get(to).clone(),
        ) else {
            return Err(self.type_error("missing `core::mem::ManuallyDrop`", self.tys.error));
        };
        // The fields move out of a copy that is not dropped.
        let kept = self.adt_instance(gid, alloc::vec![MonoArg::Type(from)])?;
        let id = self.shim("coerce", alloc::vec![from], to, |l, mut values| {
            let v = values.remove(0);
            let span = v.span;
            let copy = l.temp("source", kept, span);
            let init = hir(HirExprKind::Transmute(Box::new(v)), kept, span);
            let mut fields = Vec::with_capacity(s.fields.len());
            for (i, (x, y)) in s.fields.iter().zip(&t.fields).enumerate() {
                let value = l.hir_step(local(copy, kept, span), Step::Field(0))?;
                let mut value = l.hir_step(value, Step::Field(i as u32))?;
                if x.ty != y.ty {
                    l.sema.demand_layout(x.ty, span)?;
                    value = match l.sema.types.size_of(x.ty) {
                        0 => hir(HirExprKind::Transmute(Box::new(value)), y.ty, span),
                        _ => l.coerce(value, y.ty)?,
                    };
                }
                fields.push((i, value));
            }
            let value = hir(HirExprKind::StructInit { fields }, to, span);
            Ok(block(alloc::vec![let_local(copy, init)], value))
        })?;
        self.defs.instances.coercions.insert((from, to), id);
        Ok(id)
    }

    /// The word of the vtable of `from` that holds the vtable of the supertrait object `to`,
    /// unless the vtable itself serves for `to`.
    fn upcast_slot(&mut self, from: TypeId, to: TypeId) -> Res<Option<usize>> {
        let principal = |s: &mut Self, id| {
            let ty = s.ty_of(id);
            match s.tys.kind(ty) {
                TyKind::Dyn(d) => match &d.principal {
                    Principal::Trait(t, args) => Some(Exact((Args::from(args.clone()), *t))),
                    _ => None,
                },
                _ => None,
            }
        };
        let (a, b) = (principal(self, from), principal(self, to));
        if a == b || self.object_layout(to)?.slots.is_empty() {
            return Ok(None);
        }
        let layout = self.object_layout(from)?;
        for (i, &s) in layout.supers.iter().enumerate() {
            if principal(self, s) == b {
                return Ok(Some(3 + layout.slots.len() + i));
            }
        }
        let name = |t| self.types.type_name(t);
        let msg = alloc::format!("`{}` is not a supertrait of `{}`", name(to), name(from));
        Err(RustError::new(Phase::Sema, Span::DUMMY, msg))
    }
}
