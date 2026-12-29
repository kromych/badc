//! Places: variables, their parts, and what pointers point to.

use super::super::typeck::body::{Autoref, Value};
use super::super::typeck::select::Holds;
use super::super::typeck::ty::{Arg, Pred, TraitRef};
use super::*;

/// What a place expression lowers to.
#[derive(Clone)]
pub(super) enum Place {
    /// A place of the function, or the value of another expression.
    Hir(HirExpr),
    /// A variable of an enclosing function, or a part of it, that is not captured as a whole.
    Outer(Outer),
}

#[derive(Clone)]
pub(super) struct Outer {
    pub var: Var,
    pub steps: Vec<Step>,
    pub ty: TypeId,
    pub span: Span,
}

impl Place {
    fn ty(&self) -> TypeId {
        match self {
            Place::Hir(e) => e.ty,
            Place::Outer(o) => o.ty,
        }
    }
}

/// `e` as a value, which is not the place from which it is read.
pub(super) fn as_value(e: HirExpr) -> HirExpr {
    match e.is_place() {
        true => block(Vec::new(), e),
        false => e,
    }
}

impl Sema {
    /// The offset of the place to which the indices `path` of fields lead.
    pub(super) fn offset_of(&mut self, mut ty: TypeId, path: &[u32], span: Span) -> Res<u64> {
        let mut offset = 0;
        for &i in path {
            self.demand_layout(ty, span)?;
            let i = i as usize;
            let (at, inner) = match self.types.get(ty) {
                TypeKind::Struct(s) => (s.fields[i].offset, s.fields[i].ty),
                TypeKind::Union(u) => (0, u.fields[i].ty),
                TypeKind::Tuple(t) => (t.offsets[i], t.elems[i]),
                _ => unreachable!("only structs, unions, and tuples have such fields"),
            };
            (offset, ty) = (offset + at, inner);
        }
        Ok(offset)
    }

    /// The target of the pointer `base`, or its field.
    pub(crate) fn part_of(&mut self, base: HirExpr, step: Step) -> Res<HirExpr> {
        let span = base.span;
        let index = match step {
            Step::Deref => {
                if let Some(inner) = self.types.deref_inner(base.ty) {
                    self.demand_parts(inner, span)?;
                    return Ok(unary(UnaryOp::Deref, base, inner));
                }
                if let Some(inner) = self.box_inner_ty(base.ty) {
                    self.demand_parts(inner, span)?;
                    let ty = self.types.intern_ptr(true, inner);
                    let ptr = field(base, 0, ty);
                    return Ok(unary(UnaryOp::Deref, ptr, inner));
                }
                let ty = self.types.type_name(base.ty);
                let message = alloc::format!("`{ty}` cannot be dereferenced");
                return Err(RustError::new(Phase::Sema, span, message));
            }
            Step::Field(i) => i as usize,
        };
        self.demand_parts(base.ty, span)?;
        match self.types.get(base.ty).clone() {
            TypeKind::Struct(s) if index < s.fields.len() => {
                let f = &s.fields[index];
                Ok(field(base, index, f.ty))
            }
            TypeKind::Tuple(t) if index < t.elems.len() => Ok(field(base, index, t.elems[index])),
            TypeKind::Enum(e) if e.variants.len() == 1 && index < e.variants[0].fields.len() => {
                let f = &e.variants[0].fields[index];
                Ok(field(base, index, f.ty))
            }
            TypeKind::Union(u) if index < u.fields.len() => {
                let kind = HirExprKind::UnionField {
                    base: Box::new(base),
                    field_idx: index,
                };
                Ok(hir(kind, u.fields[index].ty, span))
            }
            _ => {
                let ty = self.types.type_name(base.ty);
                let message = alloc::format!("`{ty}` has no field {index}");
                Err(RustError::new(Phase::Sema, span, message))
            }
        }
    }
}

impl Lowerer<'_> {
    /// The place that `e` names, or else its value; `mutable` if the place is written or
    /// borrowed mutably.
    pub(super) fn place(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
        match &e.kind {
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => {
                match self.types.values.get(&expr_key(e)) {
                    Some(&Value::Local(var)) => self.variable(var, e.span),
                    Some(&Value::Static(id)) => {
                        self.sema.use_static(id).map_err(|e2| e2.or_at(e.span))?;
                        let ty = self.ty_of(e)?;
                        Ok(Place::Hir(hir(HirExprKind::Global(id), ty, e.span)))
                    }
                    _ => {
                        let value = self.path_value(e)?;
                        Ok(Place::Hir(self.extended_value(e, value)))
                    }
                }
            }
            ExprKind::Field { base, .. } => {
                let Some(&(index, derefs)) = self.types.fields.get(&expr_key(e)) else {
                    return self.err(e.span, "the field was not checked");
                };
                let base = self.derefs(base, derefs, mutable)?;
                self.step(base, Step::Field(index))
            }
            ExprKind::Index {
                base,
                index,
                brackets,
            } => self.index(e, base, index, *brackets, mutable),
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => Ok(match self.derefs(expr, 1, mutable)? {
                Place::Hir(p) => Place::Hir(HirExpr { span: e.span, ..p }),
                p => p,
            }),
            _ => {
                let value = as_value(self.expr(e)?);
                Ok(Place::Hir(self.extended_value(e, value)))
            }
        }
    }

    /// The value of `e` for a place, which can live like the variables of a `let`.
    pub(super) fn extended_value(&self, e: &Expr, value: HirExpr) -> HirExpr {
        if value.ty == TY_NEVER || !self.extended.contains(&expr_key(e)) {
            return value;
        }
        let (ty, span) = (value.ty, value.span);
        hir(HirExprKind::Extended(Box::new(value)), ty, span)
    }

    pub(super) fn derefs(&mut self, e: &Expr, n: u32, mutable: bool) -> Res<Place> {
        let mut p = self.place(e, mutable)?;
        for _ in 0..n {
            p = self.deref(p, mutable)?;
        }
        Ok(p)
    }

    /// The place as HIR. A pointer whose target is captured is the address of the target.
    pub(super) fn reached(&mut self, p: Place) -> Res<HirExpr> {
        let o = match p {
            Place::Hir(e) => return Ok(e),
            Place::Outer(o) => o,
        };
        let TypeKind::Ref { mutable, .. } = self.kind(o.ty) else {
            return self.err(o.span, "the captured variable is only captured in part");
        };
        let target = self.step(Place::Outer(o), Step::Deref)?;
        let target = self.reached(target)?;
        Ok(self.addr_of(target, mutable))
    }

    pub(super) fn hir_place(&mut self, e: &Expr, mutable: bool) -> Res<HirExpr> {
        let p = self.place(e, mutable)?;
        self.reached(p)
    }

    pub(super) fn variable(&mut self, var: Var, span: Span) -> Res<Place> {
        if let Some(&id) = self.frame().vars.get(&var) {
            let ty = self.frame().locals.0[id.0 as usize].ty;
            return Ok(Place::Hir(local(id, ty, span)));
        }
        let types = Rc::clone(&self.types);
        let ty = self.id_of(types.locals[var.0 as usize].ty)?;
        let steps = Vec::new();
        Ok(self.captured(Outer {
            var,
            steps,
            ty,
            span,
        }))
    }

    /// The field of the environment that holds the place, if the closure captures it.
    fn captured(&mut self, o: Outer) -> Place {
        let found = self.frame().outer.iter();
        let mut found = found.filter(|(c, _)| c.local == o.var && c.steps == o.steps);
        match found.next() {
            Some((_, e)) => Place::Hir(HirExpr {
                span: o.span,
                ..e.clone()
            }),
            None => Place::Outer(o),
        }
    }

    pub(super) fn step(&mut self, p: Place, step: Step) -> Res<Place> {
        match p {
            Place::Hir(base) => Ok(Place::Hir(self.hir_step(base, step)?)),
            Place::Outer(mut o) => {
                let base = local(LocalId(0), o.ty, o.span);
                o.ty = self.hir_step(base, step)?.ty;
                o.steps.push(step);
                Ok(self.captured(o))
            }
        }
    }

    /// The target of the pointer `base`, or its field.
    pub(super) fn hir_step(&mut self, base: HirExpr, step: Step) -> Res<HirExpr> {
        self.sema.part_of(base, step)
    }

    /// `*p`, by `Deref::deref` if the type is not a pointer.
    pub(super) fn deref(&mut self, p: Place, mutable: bool) -> Res<Place> {
        let ty = p.ty();
        let is_builtin =
            self.sema.types.deref_inner(ty).is_some() || self.sema.box_inner_ty(ty).is_some();
        if is_builtin {
            return self.step(p, Step::Deref);
        }
        let place = self.reached(p)?;
        let mutable = mutable && self.has_operator("DerefMut", &[ty]);
        let (name, method) = match mutable {
            true => ("DerefMut", "deref_mut"),
            false => ("Deref", "deref"),
        };
        let recv = self.addr_of(place, mutable);
        let target = self.call_trait(("ops", name, method), &[ty], alloc::vec![recv])?;
        Ok(Place::Hir(self.hir_step(target, Step::Deref)?))
    }

    /// `&e` or `&mut e`.
    pub(super) fn addr_of(&mut self, e: HirExpr, mutable: bool) -> HirExpr {
        let ty = self.reference(mutable, e.ty);
        let e = match e.kind {
            // The address of the target of a reference is the reference.
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } if self.is_reborrow(expr.ty, mutable) => {
                return match expr.ty == ty {
                    true => *expr,
                    false => cast(*expr, ty),
                };
            }
            // `[x; 0]` with an `x` that is evaluated. The array itself is a constant.
            HirExprKind::Block {
                label_id: None,
                mut block,
            } if !block.stmts.is_empty() && is_empty_array(block.tail.as_deref()) => {
                block.tail = block.tail.map(|e| Box::new(self.addr_of(*e, mutable)));
                block.ty = ty;
                let kind = HirExprKind::Block {
                    label_id: None,
                    block,
                };
                return HirExpr { kind, ty, ..e };
            }
            kind => HirExpr { kind, ..e },
        };
        let e = self.lasting(e, mutable);
        let op = match mutable {
            true => UnaryOp::AddrOfMut,
            false => UnaryOp::AddrOf,
        };
        unary(op, e, ty)
    }

    /// The place for a reference to `e`: a static if the place is in a temporary whose value is a
    /// constant. The check of borrows relies on that.
    pub(super) fn lasting(&mut self, e: HirExpr, mutable: bool) -> HirExpr {
        // Nothing can be written through a reference to an empty array.
        let is_empty = matches!(self.sema.types.get(e.ty), TypeKind::Array { len: 0, .. });
        let promoted = match !mutable || is_empty {
            true => self.sema.promoted(&e, self.in_constant),
            false => None,
        };
        promoted.unwrap_or(e)
    }

    fn is_reborrow(&self, ty: TypeId, mutable: bool) -> bool {
        matches!(self.sema.types.get(ty), TypeKind::Ref { mutable: m, .. } if *m || !mutable)
    }

    fn index(
        &mut self,
        e: &Expr,
        base: &Expr,
        index: &Expr,
        brackets: Span,
        mutable: bool,
    ) -> Res<Place> {
        let Some(&(overloaded, derefs)) = self.types.fields.get(&expr_key(e)) else {
            return self.err(e.span, "the index was not checked");
        };
        let base = self.derefs(base, derefs, mutable)?;
        let base = self.reached(base)?;
        if overloaded == 0 {
            let index = Box::new(self.expr_to(index, TY_USIZE)?);
            let ty = self.ty_of(e)?;
            let base = Box::new(base);
            let kind = HirExprKind::Index { base, index };
            return Ok(Place::Hir(hir(kind, ty, e.span)));
        }
        let tys = self.operator_types(e)?;
        let mutable = mutable && self.has_operator("IndexMut", &tys);
        let recv = self.addr_of(base, mutable);
        let recv_ty = self.reference(mutable, tys[0]);
        let recv = self.coerce(recv, recv_ty)?;
        let index = self.expr_to(index, tys[1])?;
        let (name, method) = match mutable {
            true => ("IndexMut", "index_mut"),
            false => ("Index", "index"),
        };
        let method = ("ops", name, method);
        let elem = self.call_trait_at(method, &tys, alloc::vec![recv, index], brackets)?;
        Ok(Place::Hir(self.hir_step(elem, Step::Deref)?))
    }

    /// Whether the trait `name` of `core::ops` holds for the types. A place that is reached
    /// through a raw pointer or a shared reference needs no mutable access to what holds that.
    fn has_operator(&mut self, name: &str, tys: &[TypeId]) -> bool {
        let Some(trait_id) = self.sema.core_trait_id("ops", name) else {
            return false;
        };
        let args = tys.iter().map(|&t| Arg::Ty(self.sema.ty_of(t))).collect();
        let goal = Pred::Trait(TraitRef { trait_id, args });
        let holds = self.sema.in_instance(|cx| Ok(cx.holds(&goal, 0)));
        matches!(holds, Ok(Holds::Yes | Holds::Maybe))
    }

    /// The types for which the trait of an overloaded operator is used.
    pub(super) fn operator_types(&mut self, e: &Expr) -> Res<Vec<TypeId>> {
        let types = Rc::clone(&self.types);
        let Some(c) = types.callees.get(&expr_key(e)) else {
            return self.err(e.span, "the operator was not checked");
        };
        let tys = c.args.iter().filter_map(|a| a.ty());
        tys.map(|t| self.id_of(t)).collect()
    }

    /// The `self` argument that the receiver `e` of a method call becomes.
    pub(super) fn receiver(
        &mut self,
        e: &Expr,
        adjust: super::super::typeck::body::Adjust,
    ) -> Res<HirExpr> {
        let mutable = match adjust.autoref {
            Autoref::Ref(m) => m,
            // A mutable reference is reborrowed, which takes mutable access to its place.
            _ => self.is_mut_ref(e, adjust.derefs)?,
        };
        let p = self.derefs(e, adjust.derefs, mutable)?;
        let p = self.reached(p)?;
        match adjust.autoref {
            Autoref::None => Ok(p),
            Autoref::Ref(m) => {
                let elem = match self.kind(p.ty) {
                    TypeKind::Array { elem, .. } if adjust.unsize => Some(elem),
                    _ => None,
                };
                let recv = self.addr_of(p, m);
                let Some(elem) = elem else {
                    return Ok(recv);
                };
                let slice = self.sema.types.intern_slice(elem);
                let ty = self.reference(m, slice);
                self.coerce(recv, ty)
            }
            Autoref::ConstPtr => match self.sema.types.deref_inner(p.ty) {
                Some(inner) => {
                    let ty = self.sema.types.intern_ptr(false, inner);
                    Ok(cast(p, ty))
                }
                None => self.err(e.span, "the receiver is not a pointer"),
            },
        }
    }

    fn is_mut_ref(&mut self, e: &Expr, derefs: u32) -> Res<bool> {
        let mut ty = self.ty_of(e)?;
        for _ in 0..derefs {
            ty = self.deref_ty(ty)?;
        }
        Ok(matches!(
            self.sema.types.get(ty),
            TypeKind::Ref { mutable: true, .. }
        ))
    }

    /// The type of `*x` for an `x` of type `ty`.
    fn deref_ty(&mut self, ty: TypeId) -> Res<TypeId> {
        let inner = self.sema.types.deref_inner(ty);
        if let Some(inner) = inner.or_else(|| self.sema.box_inner_ty(ty)) {
            self.sema.demand_parts(inner, Span::DUMMY)?;
            return Ok(inner);
        }
        let from = self.sema.ty_of(ty);
        let target = self.sema.in_instance(|cx| match cx.deref(from) {
            Some(t) => Ok(cx.resolve(t)),
            None => Err(cx.sema.type_error("the type cannot be dereferenced", from)),
        })?;
        let target = self.sema.concrete(target)?;
        self.sema.type_id_of(target)
    }
}

pub(super) fn field(base: HirExpr, field_idx: usize, ty: TypeId) -> HirExpr {
    let span = base.span;
    let base = Box::new(base);
    hir(HirExprKind::Field { base, field_idx }, ty, span)
}

/// Whether `e` is there, and is an array of no elements.
fn is_empty_array(e: Option<&HirExpr>) -> bool {
    e.is_some_and(|e| matches!(&e.kind, HirExprKind::ArrayInit(es) if es.is_empty()))
}
