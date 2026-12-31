//! Patterns, and the places that they take apart.

use super::super::typeck::capture::{binds_mut, binds_ref, positions};
use super::super::value::ConstVal;
use super::place::{Outer, as_value};
use super::*;

/// The pattern of the first and the last elements of an array of `len` elements or of a slice.
pub(super) fn sequence(
    len: Option<usize>,
    prefix: Vec<HirPat>,
    suffix: Vec<HirPat>,
    rest: HirRest,
) -> HirPatKind {
    if let Some(len) = len
        && !matches!(rest, HirRest::Named { .. })
    {
        let first = len - suffix.len();
        let suffix = suffix.into_iter().enumerate();
        let suffix = suffix.map(|(i, p)| (first + i, p));
        let elems = prefix.into_iter().enumerate().chain(suffix).collect();
        return HirPatKind::Array { elems };
    }
    HirPatKind::Slice(Box::new(HirSlicePat {
        prefix,
        rest,
        suffix,
    }))
}

/// What `let`, `match`, and the like take apart.
pub(super) struct Scrutinee {
    pub place: HirExpr,
    /// The variable, if a closure captures parts of it instead of the whole. The place is the
    /// only part then, or the tuple of references to the parts.
    parts: Option<Parts>,
}

struct Parts {
    at: Outer,
    places: Vec<(Vec<Step>, HirExpr)>,
}

/// The patterns for the parts of a place that match when a pattern for the place does.
type Row = Vec<Option<HirPat>>;

impl Parts {
    fn is_tuple(&self) -> bool {
        self.places.len() > 1
    }
}

impl Lowerer<'_> {
    /// The place or the value `e` that `pats` take apart, coerced to the type `to`.
    pub(super) fn scrutinee(
        &mut self,
        e: &Expr,
        pats: &[&Pat],
        to: Option<TypeId>,
    ) -> Res<Scrutinee> {
        let from = self.ty_of(e)?;
        let to = to.unwrap_or(from);
        let is_reborrow = self.types.reborrows.contains_key(&expr_key(e));
        let is_same = self.sema.is_subtype(from, to);
        if !is_same || is_reborrow || !self.is_place(e) {
            let value = as_value(self.expr_to(e, to)?);
            let mut place = self.extended_value(e, value);
            if place.ty == TY_NEVER
                && let Some(pat) = pats.first()
            {
                let ty = self.pat_ty(pat)?;
                place = self.never_there(place, ty);
            }
            if pats.iter().any(|p| binds_ref(p)) {
                place = self.lasting(place, pats.iter().any(|p| binds_mut(p, false)));
            }
            return Ok(Scrutinee { place, parts: None });
        }
        let (mut ty, mut through) = (from, None);
        while let TypeKind::Ref { mutable, inner } = self.sema.types.get(ty) {
            through = Some(*mutable && through.unwrap_or(true));
            ty = *inner;
        }
        let mutable = pats.iter().any(|p| binds_mut(p, through == Some(true)));
        let at = match self.place(e, mutable)? {
            Place::Hir(e) => {
                let mut place = self.sized_place(e, mutable);
                if pats.iter().any(|p| binds_ref(p)) {
                    place = self.lasting(place, mutable);
                }
                return Ok(Scrutinee { place, parts: None });
            }
            Place::Outer(o) => o,
        };
        let is_part = |c: &Captured| c.local == at.var && c.steps.starts_with(&at.steps);
        let found = self.frame().outer.iter().filter(|(c, _)| is_part(c));
        let mut places: Vec<(Vec<Step>, HirExpr)> = found
            .map(|(c, e)| (c.steps.clone(), HirExpr { ..e.clone() }))
            .collect();
        let place = match places.as_mut_slice() {
            [] => unit(e.span),
            [(_, one)] => one.clone(),
            many => {
                let refs: Vec<HirExpr> = many
                    .iter()
                    .map(|(_, p)| self.addr_of(p.clone(), mutable))
                    .collect();
                let ty = refs.iter().map(|r| r.ty).collect();
                let ty = self.sema.types.intern_tuple(ty);
                hir(HirExprKind::TupleInit(refs), ty, e.span)
            }
        };
        let parts = Some(Parts { at, places });
        Ok(Scrutinee { place, parts })
    }

    /// The value of the type `ty` that the code after `never` would have, which does not return.
    fn never_there(&mut self, never: HirExpr, ty: TypeId) -> HirExpr {
        if ty == TY_NEVER {
            return never;
        }
        let span = never.span;
        let id = self.temp("never", ty, span);
        let pat = Box::new(binding(id, false, ty, span));
        let declared = HirStmt::Let {
            pat,
            init: None,
            span,
        };
        let ends = HirStmt::Expr { expr: never, span };
        block(alloc::vec![declared, ends], local(id, ty, span))
    }

    /// An unsized place as the target of a wide pointer.
    fn sized_place(&mut self, e: HirExpr, mutable: bool) -> HirExpr {
        let is_target = matches!(
            &e.kind,
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                ..
            }
        );
        if is_target || !self.sema.types.is_unsized(e.ty) {
            return e;
        }
        let ty = e.ty;
        let ptr = self.addr_of(e, mutable);
        unary(UnaryOp::Deref, ptr, ty)
    }

    /// The pattern `p` for a scrutinee, and the statements that bind the parts that the pattern
    /// does not bind itself. It has to bind them all for a guard.
    pub(super) fn arm(
        &mut self,
        s: &Scrutinee,
        p: &Pat,
        has_guard: bool,
    ) -> Res<(HirPat, Vec<HirStmt>)> {
        let Some(parts) = &s.parts else {
            return Ok((self.pattern(p, s.place.ty)?, Vec::new()));
        };
        let rows = self.rows(p, parts.at.clone(), None, parts)?;
        let (span, ty) = (p.span, s.place.ty);
        let any = || pat(HirPatKind::Wildcard, ty, span);
        if !parts.is_tuple() {
            let alts = rows.into_iter().map(|r| r.into_iter().flatten().next());
            let alts = alts.map(|p| p.unwrap_or_else(any)).collect();
            return Ok((either(alts, ty, span), Vec::new()));
        }
        let (mut alts, mut lets) = (Vec::with_capacity(rows.len()), Vec::new());
        let is_single = rows.len() == 1;
        for row in rows {
            let mut elems = Vec::with_capacity(row.len());
            for (i, p) in row.into_iter().enumerate() {
                let Some(mut p) = p else { continue };
                if self.moves(&p) {
                    if has_guard || !is_single {
                        let msg = "moving a part of a captured variable here is not supported";
                        return self.err(span, msg);
                    }
                    let init = Some(Box::new(parts.places[i].1.clone()));
                    let tested = p.without_names();
                    let pat = Box::new(core::mem::replace(&mut p, tested));
                    lets.push(HirStmt::Let { pat, init, span });
                }
                let of = self.reference(false, p.ty);
                elems.push((i, pat(HirPatKind::Deref(Box::new(p)), of, span)));
            }
            alts.push(pat(HirPatKind::Tuple { elems }, ty, span));
        }
        Ok((either(alts, ty, span), lets))
    }

    /// Declares the variables of `p`, which matches every value, for the parts of `s`.
    pub(super) fn bind(
        &mut self,
        s: Scrutinee,
        p: &Pat,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let mut declare = |p: HirPat, init: HirExpr| {
            let (pat, init) = (Box::new(p), Some(Box::new(init)));
            out.push(HirStmt::Let { pat, init, span });
        };
        let Some(parts) = s.parts else {
            declare(self.pattern(p, s.place.ty)?, s.place);
            return Ok(());
        };
        let mut rows = self.rows(p, parts.at.clone(), None, &parts)?;
        let (Some(row), true) = (rows.pop(), rows.is_empty()) else {
            let msg = "alternatives for parts of a captured variable are not supported here";
            return self.err(span, msg);
        };
        for (p, (_, place)) in row.into_iter().zip(parts.places) {
            if let Some(p) = p {
                declare(p, place);
            }
        }
        Ok(())
    }

    /// Whether `p` moves a value that needs to be dropped into a variable.
    fn moves(&mut self, p: &HirPat) -> bool {
        let mut found = Vec::new();
        p.walk(&mut |p| {
            if let HirPatKind::Binding {
                by: BindBy::Value, ..
            } = p.kind
            {
                found.push(p.ty);
            }
        });
        found.into_iter().any(|t| self.sema.type_needs_drop(t))
    }

    /// The patterns for the captured parts of `at` that `p` consists of, by its alternatives.
    fn rows(&mut self, p: &Pat, at: Outer, mode: Option<bool>, parts: &Parts) -> Res<Vec<Row>> {
        self.rows_through(p, self.pointers(p), at, mode, parts)
    }

    fn rows_through(
        &mut self,
        p: &Pat,
        n: usize,
        at: Outer,
        mode: Option<bool>,
        parts: &Parts,
    ) -> Res<Vec<Row>> {
        let empty: Row = parts.places.iter().map(|_| None).collect();
        if let Some(i) = parts.places.iter().position(|(s, _)| *s == at.steps) {
            let mut row = empty;
            row[i] = Some(self.pat_through(p, n, at.ty, mode)?);
            return Ok(alloc::vec![row]);
        }
        let ty = at.ty;
        if n > 0 {
            let mode = match self.kind(ty) {
                TypeKind::Ref { mutable, .. } => Some(mutable && mode.unwrap_or(true)),
                _ => mode,
            };
            let target = self.outer_step(at, Step::Deref)?;
            return self.rows_through(p, n - 1, target, mode, parts);
        }
        let types = Rc::clone(&self.types);
        let fields: Vec<(usize, &Pat)> = match &p.kind {
            // A closure captures an array or a slice as a whole.
            PatKind::Wildcard | PatKind::Rest | PatKind::Slice(_) => Vec::new(),
            PatKind::Or(alts) => {
                let mut rows = Vec::new();
                for p in alts {
                    rows.extend(self.rows(p, at.clone(), mode, parts)?);
                }
                return Ok(rows);
            }
            PatKind::Ref { inner, .. } => {
                let target = self.outer_step(at, Step::Deref)?;
                return self.rows(inner, target, None, parts);
            }
            PatKind::Tuple { elems, rest_pos } => {
                let rest = rest_pos.map(|r| r as usize);
                positions(elems, rest, self.field_count(ty, 0)).collect()
            }
            PatKind::TupleStruct(t) => {
                positions(&t.elems, t.rest_pos, self.field_count(ty, 0)).collect()
            }
            PatKind::Struct(s) => self.named_fields(&s.fields, ty, 0, p.span)?,
            _ if types.variants.contains_key(&pat_key(p)) => Vec::new(),
            _ => return self.err(p.span, "the captured variable is only captured in part"),
        };
        let mut rows = alloc::vec![empty];
        for (i, p) in fields {
            let field = self.outer_step(at.clone(), Step::Field(i as u32))?;
            let own = self.rows(p, field, mode, parts)?;
            let both = |a: &Row, b: &Row| -> Row {
                let parts = a.iter().zip(b);
                parts
                    .map(|(a, b)| a.as_ref().or(b.as_ref()).cloned())
                    .collect()
            };
            rows = rows
                .iter()
                .flat_map(|a| own.iter().map(|b| both(a, b)))
                .collect();
        }
        Ok(rows)
    }

    fn outer_step(&mut self, at: Outer, step: Step) -> Res<Outer> {
        let span = at.span;
        let mut next = at.clone();
        next.ty = self.hir_step(local(LocalId(0), at.ty, span), step)?.ty;
        next.steps.push(step);
        Ok(next)
    }

    fn field_count(&self, ty: TypeId, variant: usize) -> usize {
        match self.sema.types.get(ty) {
            TypeKind::Tuple(t) => t.elems.len(),
            _ => self.sema.struct_fields(ty, variant).len(),
        }
    }

    /// The indexes of the fields that a struct pattern names.
    fn named_fields<'p>(
        &self,
        fields: &'p [FieldPat],
        ty: TypeId,
        variant: usize,
        span: Span,
    ) -> Res<Vec<(usize, &'p Pat)>> {
        let mut out = Vec::with_capacity(fields.len());
        for f in fields {
            match self.sema.field_named(ty, variant, &f.name) {
                Some(i) => out.push((i, &f.pat)),
                None => return self.err(span, alloc::format!("no field `{}`", f.name)),
            }
        }
        Ok(out)
    }

    /// The pattern `p` for a value of type `ty`.
    pub(super) fn pattern(&mut self, p: &Pat, ty: TypeId) -> Res<HirPat> {
        self.pat(p, ty, None)
    }

    /// The pattern `p` for a place of type `ty`. In a `mode`, names bind references.
    fn pat(&mut self, p: &Pat, ty: TypeId, mode: Option<bool>) -> Res<HirPat> {
        self.pat_through(p, self.pointers(p), ty, mode)
    }

    /// The number of references and smart pointers that `p` looks through.
    fn pointers(&self, p: &Pat) -> usize {
        self.types
            .pointers
            .get(&pat_key(p))
            .map_or(0, |ps| ps.len())
    }

    /// The pattern `p` for the place that `n` pointers from a place of type `ty` lead to.
    fn pat_through(&mut self, p: &Pat, n: usize, ty: TypeId, mode: Option<bool>) -> Res<HirPat> {
        self.sema.demand_parts(ty, p.span)?;
        if n == 0 {
            return self.own_pat(p, ty, mode);
        }
        let span = p.span;
        if let TypeKind::Ref { mutable, inner } = self.kind(ty) {
            let mode = Some(mutable && mode.unwrap_or(true));
            let inner = self.pat_through(p, n - 1, inner, mode)?;
            return Ok(pat(HirPatKind::Deref(Box::new(inner)), ty, span));
        }
        let boxed = self.sema.box_inner_ty(ty);
        let (deref, pointer) = match boxed {
            Some(_) => (None, self.field_tys(ty, 0)[0]),
            None => {
                let method = match binds_mut(p, mode == Some(true)) {
                    true => ("ops", "DerefMut", "deref_mut"),
                    false => ("ops", "Deref", "deref"),
                };
                let (deref, pointer) = self.trait_fn(method, ty)?;
                (Some(deref), pointer)
            }
        };
        let Some(target) = self.sema.types.deref_inner(pointer) else {
            return self.err(span, "the value is not a pointer");
        };
        // A string literal is a pattern for the pointer to the string.
        let inner = match &p.kind {
            PatKind::Lit(l) if n == 1 && matches!(**l, LitPat::Str(_)) => {
                pat(literal(l, pointer, &self.sema.types), pointer, span)
            }
            _ => {
                let inner = Box::new(self.pat_through(p, n - 1, target, mode)?);
                pat(HirPatKind::Deref(inner), pointer, span)
            }
        };
        let kind = match deref {
            None => HirPatKind::Struct {
                fields: alloc::vec![(0, inner)],
            },
            Some(deref) => HirPatKind::Overloaded {
                deref,
                pat: Box::new(inner),
            },
        };
        Ok(pat(kind, ty, span))
    }

    /// The pattern `p` for a place of the type that it matches itself.
    fn own_pat(&mut self, p: &Pat, ty: TypeId, mode: Option<bool>) -> Res<HirPat> {
        let (span, key) = (p.span, pat_key(p));
        let types = Rc::clone(&self.types);
        let kind = match &p.kind {
            PatKind::Wildcard | PatKind::Rest => HirPatKind::Wildcard,
            PatKind::Ident {
                is_mut,
                by_ref,
                subpat,
                ..
            } => match types.bindings.get(&key) {
                Some(&var) => {
                    let subpat = match subpat {
                        Some(s) => Some(Box::new(self.pat(s, ty, mode)?)),
                        None => None,
                    };
                    HirPatKind::Binding {
                        local: self.declare(var, *is_mut && !by_ref)?,
                        by: binds(*by_ref || mode.is_some() && !is_mut),
                        subpat,
                    }
                }
                None => return self.item_pat(key, Vec::new(), ty, span),
            },
            PatKind::Lit(l) => literal(l, ty, &self.sema.types),
            PatKind::Range { lo, hi, inclusive } => {
                self.range_pat(lo.as_deref(), hi.as_deref(), *inclusive, ty, span)?
            }
            PatKind::Path(..) | PatKind::QualifiedPath(_) => {
                return self.item_pat(key, Vec::new(), ty, span);
            }
            PatKind::TupleStruct(t) => {
                let variant = self.variant(key, span)? as usize;
                let count = self.field_count(ty, variant);
                let tys = self.field_tys(ty, variant);
                let mut fields = Vec::with_capacity(t.elems.len());
                for (i, p) in positions(&t.elems, t.rest_pos, count) {
                    fields.push((i, self.pat(p, tys[i], mode)?));
                }
                return self.item_pat(key, fields, ty, span);
            }
            PatKind::Struct(s) => {
                let variant = self.variant(key, span)? as usize;
                let tys = self.field_tys(ty, variant);
                let mut fields = Vec::with_capacity(s.fields.len());
                for (i, p) in self.named_fields(&s.fields, ty, variant, span)? {
                    fields.push((i, self.pat(p, tys[i], mode)?));
                }
                return self.item_pat(key, fields, ty, span);
            }
            PatKind::Tuple { elems, rest_pos } => {
                let tys = self.field_tys(ty, 0);
                let rest = rest_pos.map(|r| r as usize);
                let mut parts = Vec::with_capacity(elems.len());
                for (i, p) in positions(elems, rest, tys.len()) {
                    parts.push((i, self.pat(p, tys[i], mode)?));
                }
                HirPatKind::Tuple { elems: parts }
            }
            PatKind::Slice(s) => self.slice_pat(key, s, ty, mode, span)?,
            PatKind::Ref { inner, .. } => {
                let Some(target) = self.sema.types.deref_inner(ty) else {
                    return self.err(span, "the value is not a reference");
                };
                HirPatKind::Deref(Box::new(self.pat(inner, target, None)?))
            }
            PatKind::Or(alts) => {
                let mut out = Vec::with_capacity(alts.len());
                for p in alts {
                    out.push(self.pat(p, ty, mode)?);
                }
                HirPatKind::Or(out)
            }
        };
        Ok(pat(kind, ty, span))
    }

    /// The types of the elements of a tuple, or of the fields as `Sema::struct_fields` has them.
    pub(super) fn field_tys(&self, ty: TypeId, variant: usize) -> Vec<TypeId> {
        match self.sema.types.get(ty) {
            TypeKind::Tuple(t) => t.elems.clone(),
            _ => {
                let fields = self.sema.struct_fields(ty, variant).iter();
                fields.map(|f| f.ty).collect()
            }
        }
    }

    /// The pattern of a constant, or of the struct or variant at `key` with these fields.
    fn item_pat(
        &mut self,
        key: Key,
        fields: Vec<(usize, HirPat)>,
        ty: TypeId,
        span: Span,
    ) -> Res<HirPat> {
        if let Some((cv, _)) = self.constant(key, span)? {
            return self.sema.const_pat(&cv, ty, span);
        }
        let variant_idx = self.variant(key, span)? as usize;
        let kind = match self.sema.types.get(ty) {
            TypeKind::Enum(_) => HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                variant_idx,
                fields,
            })),
            _ => HirPatKind::Struct { fields },
        };
        Ok(pat(kind, ty, span))
    }

    /// The type of the elements of an array or a slice, and the length of an array.
    pub(super) fn elem_and_len(&self, ty: TypeId, span: Span) -> Res<(TypeId, Option<usize>)> {
        match self.sema.types.get(ty) {
            TypeKind::Array { elem, len } => Ok((*elem, Some(*len as usize))),
            TypeKind::Slice(elem) => Ok((*elem, None)),
            _ => self.err(span, "the value is not an array or a slice"),
        }
    }

    fn slice_pat(
        &mut self,
        key: Key,
        s: &SlicePat,
        ty: TypeId,
        mode: Option<bool>,
        span: Span,
    ) -> Res<HirPatKind> {
        let (elem, len) = self.elem_and_len(ty, span)?;
        let mut all = |ps: &[Pat]| -> Res<Vec<HirPat>> {
            ps.iter().map(|p| self.pat(p, elem, mode)).collect()
        };
        let (prefix, suffix) = (all(&s.prefix)?, all(&s.suffix)?);
        let binding = s.rest.as_ref().map(|rest| rest.binding.as_ref());
        let rest = match (binding, self.types.bindings.get(&key).copied()) {
            (None, _) => HirRest::Absent,
            (Some(Some(b)), Some(var)) => HirRest::Named {
                local: self.declare(var, b.is_mut && !b.by_ref)?,
                by: binds(b.by_ref || mode.is_some() && !b.is_mut),
            },
            (Some(_), _) => HirRest::Unnamed,
        };
        Ok(sequence(len, prefix, suffix, rest))
    }

    fn range_pat(
        &mut self,
        lo: Option<&Expr>,
        hi: Option<&Expr>,
        inclusive: bool,
        ty: TypeId,
        span: Span,
    ) -> Res<HirPatKind> {
        let mut end = |e: Option<&Expr>| -> Res<Option<ConstVal>> {
            let Some(e) = e else { return Ok(None) };
            let value = self.expr_to(e, ty)?;
            self.sema.interpret(&[], &value, e.span).map(Some)
        };
        let (lo, hi) = (end(lo)?, end(hi)?);
        // A range without an end includes the largest value.
        let inclusive = inclusive || hi.is_none();
        let (min, max) = match self.sema.types.get(ty) {
            TypeKind::Float(_) => {
                let of = |cv: Option<ConstVal>, or: f64| match cv {
                    Some(ConstVal::Float(f)) => f,
                    _ => or,
                };
                return Ok(HirPatKind::FloatRange {
                    lo: of(lo, f64::NEG_INFINITY),
                    hi: of(hi, f64::INFINITY),
                    inclusive,
                });
            }
            TypeKind::Int(k) => k.fixed(self.sema.types.word()).limits(),
            TypeKind::Char => (0, i128::from(u32::from(char::MAX))),
            _ => return self.err(span, "the value does not have a range"),
        };
        let of = |cv: Option<ConstVal>, or| cv.and_then(|c| c.as_i128()).unwrap_or(or);
        let (lo, hi) = (of(lo, min), of(hi, max));
        let range = HirIntRangePat { lo, hi, inclusive };
        Ok(HirPatKind::IntRange(Box::new(range)))
    }
}

/// The only one of `alts`, or a pattern that matches what one of them matches.
fn either(mut alts: Vec<HirPat>, ty: TypeId, span: Span) -> HirPat {
    match alts.len() {
        1 => alts.remove(0),
        _ => pat(HirPatKind::Or(alts), ty, span),
    }
}

fn literal(l: &LitPat, ty: TypeId, types: &TypeTable) -> HirPatKind {
    match l {
        LitPat::Int { neg, value, .. } => {
            let v = *value as i128;
            let v = if *neg { v.wrapping_neg() } else { v };
            // What does not fit is cut off (Reference, `expr.literal.int.cast`).
            HirPatKind::IntLit(match types.get(ty) {
                TypeKind::Int(kind) => kind.fixed(types.word()).wrap(v),
                _ => v,
            })
        }
        LitPat::Float { neg, lit } => {
            let v = lit.rounded(ty == TY_F32);
            HirPatKind::FloatLit(if *neg { -v } else { v })
        }
        LitPat::Bool(b) => HirPatKind::BoolLit(*b),
        LitPat::Char(c) => HirPatKind::IntLit(i128::from(u32::from(*c))),
        LitPat::Byte(b) => HirPatKind::IntLit(i128::from(*b)),
        LitPat::Str(s) => HirPatKind::StrLit(s.clone()),
        LitPat::ByteStr(b) => HirPatKind::ByteStrLit(b.clone()),
        // The checker has rejected it.
        LitPat::Invalid(_) => HirPatKind::Wildcard,
    }
}

fn binds(by_ref: bool) -> BindBy {
    match by_ref {
        true => BindBy::Ref,
        false => BindBy::Value,
    }
}

/// The variable of which the place `e` is a part.
fn root_of(e: &HirExpr) -> Option<LocalId> {
    match &e.kind {
        HirExprKind::Local(id) => Some(*id),
        HirExprKind::Field { base, .. }
        | HirExprKind::UnionField { base, .. }
        | HirExprKind::Index { base, .. } => root_of(base),
        _ => None,
    }
}

/// Adds the variables of which something in `e` has a reference to a part.
fn add_borrowed(e: &HirExpr, out: &mut Vec<LocalId>) {
    match &e.kind {
        HirExprKind::Unary {
            op:
                UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::RawAddrOfConst | UnaryOp::RawAddrOfMut,
            expr,
        } => out.extend(root_of(expr)),
        HirExprKind::Match(m) if m.arms.iter().any(|a| a.pat.borrows()) => {
            out.extend(root_of(&m.scrutinee));
        }
        HirExprKind::Let(l) if l.pat.borrows() => out.extend(root_of(&l.scrutinee)),
        _ => {}
    }
    e.each_part(&mut |part| match part {
        HirPart::Expr(e) => add_borrowed(e, out),
        HirPart::Block(b) => add_borrowed_in(b, out),
        HirPart::Pat(_) | HirPart::Held(_) => {}
    });
}

fn add_borrowed_in(b: &HirBlock, out: &mut Vec<LocalId>) {
    for s in &b.stmts {
        match s {
            HirStmt::Let {
                pat,
                init: Some(init),
                ..
            } if pat.borrows() => out.extend(root_of(init)),
            HirStmt::LetElse(l) if l.pat.borrows() => out.extend(root_of(&l.init)),
            _ => {}
        }
    }
    b.each_part(&mut |part| match part {
        HirPart::Expr(e) => add_borrowed(e, out),
        HirPart::Block(b) => add_borrowed_in(b, out),
        HirPart::Pat(_) | HirPart::Held(_) => {}
    });
}

/// Calls `f` for the expression and for all inside it.
fn each_mut(part: HirPartMut<'_>, f: &mut dyn FnMut(&mut HirExpr)) {
    match part {
        HirPartMut::Expr(e) => {
            f(e);
            e.each_part_mut(&mut |part| each_mut(part, f));
        }
        HirPartMut::Block(b) => b.each_part_mut(&mut |part| each_mut(part, f)),
        HirPartMut::Pat(_) | HirPartMut::Held(_) => {}
    }
}

impl Lowerer<'_> {
    /// In a guard, a name that gets a value stands for the part that it matches (Reference,
    /// `expr.match.guard.shared-ref`). The pattern first binds a reference for those names of
    /// which `guard` borrows something. The result is whether there are some.
    pub(super) fn see_parts(&mut self, pat: &mut HirPat, guard: &mut HirExpr) -> bool {
        let mut borrowed = Vec::new();
        add_borrowed(guard, &mut borrowed);
        let mut names: Vec<(LocalId, Span)> = Vec::new();
        pat.walk(&mut |p| {
            let local = match &p.kind {
                HirPatKind::Binding {
                    local,
                    by: BindBy::Value,
                    ..
                } => *local,
                HirPatKind::Slice(s) => match s.rest {
                    HirRest::Named {
                        local,
                        by: BindBy::Value,
                    } => local,
                    _ => return,
                },
                _ => return,
            };
            if borrowed.contains(&local) && names.iter().all(|n| n.0 != local) {
                names.push((local, p.span));
            }
        });
        for &(name, span) in &names {
            let ty = self.frame().locals.0[name.0 as usize].ty;
            let of = self.reference(false, ty);
            let seen = self.temp("seen", of, span);
            each_mut(HirPartMut::Expr(guard), &mut |e| {
                if matches!(e.kind, HirExprKind::Local(id) if id == name) {
                    *e = unary(UnaryOp::Deref, local(seen, of, e.span), ty);
                }
            });
            let bind = |local: &mut LocalId, by: &mut BindBy| {
                if *local == name {
                    (*local, *by) = (seen, BindBy::Guarded(name));
                }
            };
            pat.walk_mut(&mut |p| match &mut p.kind {
                HirPatKind::Binding { local, by, .. } => bind(local, by),
                HirPatKind::Slice(s) => {
                    if let HirRest::Named { local, by } = &mut s.rest {
                        bind(local, by);
                    }
                }
                _ => {}
            });
        }
        !names.is_empty()
    }
}
