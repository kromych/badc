//! The flow of control through a body: the uses of its places, in the order in which they happen.
//! It tells what closures capture and whether moves, first values, and writes are in order.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::resolve::has_attr;
use super::super::{CrateInfo, GlobalId};
use super::body::*;
use super::capture::{binds_mut, positions, taken};
use super::defs::*;
use super::expr::{is_rest, takes_apart};
use super::extend::FinalBorrows;
use super::select::Cx;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::{Edition, Origin, Span};

/// What a place is a part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Root {
    Local(LocalId),
    Static(GlobalId),
    /// A value that an expression has made.
    Temp,
    /// The reference that a method of a smart pointer or of a collection has returned.
    Returned(Overloaded),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Overloaded {
    /// `Deref::deref` for this type.
    Deref(Ty),
    /// `Index::index` for this type.
    Index(Ty),
}

/// From a place to a part of it, or to what it points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Step {
    Deref,
    Field(u32),
    /// A field of a union, whose fields share their memory.
    Overlap(u32),
    /// The fields of this variant of an enum.
    Variant(u32),
    /// The element of an array at this position, which a pattern names.
    Element(u64),
    /// An element at a position that is not known.
    Index,
}

#[derive(Debug, Clone)]
pub(super) struct Place {
    pub root: Root,
    /// The type of the root.
    pub of: Ty,
    /// The steps, each with the type that it reaches.
    pub steps: Vec<(Step, Ty)>,
}

impl Place {
    pub fn new(root: Root, of: Ty) -> Self {
        let steps = Vec::new();
        Self { root, of, steps }
    }

    pub fn ty(&self) -> Ty {
        self.steps.last().map_or(self.of, |s| s.1)
    }

    /// The type before the step `i`.
    pub fn before(&self, i: usize) -> Ty {
        i.checked_sub(1).map_or(self.of, |i| self.steps[i].1)
    }

    fn step(mut self, step: Step, ty: Ty) -> Self {
        self.steps.push((step, ty));
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    /// The value is copied or compared.
    Read,
    Borrow,
    BorrowMut,
    /// The value is copied, or it moves if its type is not `Copy`. For a closure of the body
    /// that is known after the analysis of what it captures.
    Take,
    Move,
    /// The value is replaced.
    Assign,
    /// A new variable gets its value.
    Init,
}

#[derive(Debug, Clone)]
pub(super) enum Event {
    None,
    /// A new variable has no value yet.
    Declare(LocalId),
    Use(Place, Access),
    /// The closure or coroutine takes what it captures.
    Capture(u32),
    /// A closure of the body is called.
    Call(ClosureCall),
}

/// The call of a closure of the body. What that captures tells how it is accessed.
#[derive(Debug, Clone)]
pub(super) struct ClosureCall {
    pub callee: Key,
    pub place: Place,
    /// Whether the call takes the closure even if that implements a more general trait than
    /// `FnOnce`: its context demands no other one, and nothing uses the closure later.
    pub is_last: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Point(pub u32);

#[derive(Debug, Clone)]
pub(super) struct Node {
    pub event: Event,
    pub span: Span,
}

/// The body of a closure or coroutine. Its points follow one another.
#[derive(Debug)]
pub(super) struct Region {
    pub id: u32,
    pub is_move: bool,
    /// Since edition 2021 it captures the parts of variables that it uses. Before that, it
    /// captures each variable that it names in its entirety.
    pub is_precise: bool,
    /// The variables that it owns whether it uses them or not: the parameters of the function
    /// or closure whose body it is.
    pub owned: core::ops::Range<u32>,
    pub points: core::ops::Range<u32>,
}

/// The points of a body. The first one starts it.
#[derive(Debug, Default)]
pub(super) struct Flow {
    pub nodes: Vec<Node>,
    pub edges: Vec<(Point, Point)>,
    /// The inner ones come before those around them.
    pub regions: Vec<Region>,
    /// The unsafe operations that are neither in an unsafe function nor in an unsafe block.
    pub unsafe_operations: Vec<RustError>,
}

impl Flow {
    /// The points that directly follow each point.
    pub fn next(&self) -> Vec<Vec<u32>> {
        let mut next = alloc::vec![Vec::new(); self.nodes.len()];
        for (from, to) in &self.edges {
            next[from.0 as usize].push(to.0);
        }
        next
    }
}

struct Exit {
    label: Option<String>,
    /// Where `continue` leads. A labeled block has none.
    head: Option<Point>,
    end: Point,
}

struct Builder<'u, 'a> {
    cx: &'u mut Cx<'a>,
    out: &'u BodyTypes,
    flow: Flow,
    at: Point,
    exits: Vec<Exit>,
    /// The ends of the `try` blocks around the current place.
    tries: Vec<Point>,
    /// The first variable of the innermost closure or coroutine.
    first_local: u32,
    is_unsafe: bool,
    /// The places that `&raw` takes, with the unions that have them. They are not used.
    raw_places: Vec<Key>,
    /// Whether the place is the target of an assignment, which can be a field of a union.
    is_target: bool,
}

/// The flow of the body of `decl`.
pub(super) fn build(cx: &mut Cx<'_>, out: &BodyTypes, decl: &BodyDecl<'_>) -> Res<Flow> {
    let mut b = Builder {
        cx,
        out,
        flow: Flow::default(),
        at: Point(0),
        exits: Vec::new(),
        tries: Vec::new(),
        first_local: 0,
        is_unsafe: decl.sig.call.is_unsafe,
        raw_places: Vec::new(),
        is_target: false,
    };
    b.at = b.point();
    b.params(decl.params)?;
    match decl.body {
        Body::Block(block) => b.block(block)?,
        Body::Value(e) => {
            let is_static_mut = match decl.def.map(|id| b.cx.sema.def(id)) {
                Some(Def::Static(id)) => b.cx.sema.globals[id.0 as usize].is_mut,
                _ => false,
            };
            let cx = &mut *b.cx;
            let mut borrows = FinalBorrows {
                cx,
                out,
                is_static_mut,
            };
            borrows.check(e)?;
            b.consume(e)?;
        }
    }
    b.mark_last_calls();
    Ok(b.flow)
}

impl Builder<'_, '_> {
    /// A new point that nothing leads to yet.
    fn point(&mut self) -> Point {
        self.flow.nodes.push(Node {
            event: Event::None,
            span: Span::DUMMY,
        });
        Point(self.flow.nodes.len() as u32 - 1)
    }

    fn edge(&mut self, from: Point, to: Point) {
        self.flow.edges.push((from, to));
    }

    fn event(&mut self, event: Event, span: Span) {
        let next = Point(self.flow.nodes.len() as u32);
        self.flow.nodes.push(Node { event, span });
        self.edge(self.at, next);
        self.at = next;
    }

    /// A new point after `from`.
    fn after(&mut self, from: Point) -> Point {
        let next = self.point();
        self.edge(from, next);
        next
    }

    /// Goes on at a point that nothing leads to.
    fn stop(&mut self) {
        self.at = self.point();
    }

    fn goto(&mut self, to: Point) {
        self.edge(self.at, to);
        self.stop();
    }

    /// Goes on where the flows from `points` meet.
    fn join(&mut self, points: &[Point]) {
        self.at = self.point();
        for &p in points {
            self.edge(p, self.at);
        }
    }

    fn ty(&self, e: &Expr) -> Ty {
        let ty = self.out.exprs.get(&expr_key(e)).copied();
        ty.unwrap_or(self.cx.sema.tys.error)
    }

    fn local(&self, id: LocalId) -> Place {
        Place::new(Root::Local(id), self.out.locals[id.0 as usize].ty)
    }

    fn used(&mut self, place: Place, access: Access, span: Span) {
        self.event(Event::Use(place, access), span);
    }

    fn borrowed(&mut self, place: Place, mutable: bool, span: Span) {
        let access = if mutable {
            Access::BorrowMut
        } else {
            Access::Borrow
        };
        self.used(place, access, span);
    }

    fn consumed(&mut self, place: Place, span: Span) {
        self.used(place, Access::Take, span);
    }

    fn params(&mut self, params: &[FnParam]) -> Res<()> {
        for p in params {
            match p {
                // It is the first variable.
                FnParam::SelfParam { span, .. } => {
                    let place = self.local(LocalId(0));
                    self.used(place, Access::Init, *span);
                }
                FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. } => {
                    self.bind_value(pat)?;
                }
            }
        }
        Ok(())
    }

    /// The variables that `pat` declares. The alternatives of a pattern declare the same ones.
    fn variables(&self, pat: &Pat) -> Vec<(LocalId, Span)> {
        let mut out: Vec<(LocalId, Span)> = Vec::new();
        pat.any(&mut |p| {
            if let Some(&id) = self.out.bindings.get(&pat_key(p))
                && !out.iter().any(|(known, _)| *known == id)
            {
                out.push((id, p.span));
            }
            false
        });
        out
    }

    /// Matches a value that no place holds with `pat`.
    fn bind_value(&mut self, pat: &Pat) -> Res<()> {
        let ty = self.out.pats.get(&pat_key(pat)).copied();
        let ty = ty.unwrap_or(self.cx.sema.tys.error);
        self.bind(pat, &Place::new(Root::Temp, ty), pat.span)
    }

    /// Gives the variables of `pat` their values, which are parts of `place`.
    fn bind(&mut self, pat: &Pat, place: &Place, span: Span) -> Res<()> {
        self.pat(pat, place.clone(), None, span)?;
        self.init(pat);
        Ok(())
    }

    fn init(&mut self, pat: &Pat) {
        for (id, span) in self.variables(pat) {
            let place = self.local(id);
            self.used(place, Access::Init, span);
        }
    }

    fn block(&mut self, b: &Block) -> Res<()> {
        for s in &b.stmts {
            match &s.kind {
                StmtKind::Expr { expr, .. } => self.consume(expr)?,
                StmtKind::Let(l) => self.let_statement(l)?,
            }
        }
        match &b.tail {
            Some(tail) => self.consume(tail),
            None => Ok(()),
        }
    }

    fn let_statement(&mut self, l: &LetStmt) -> Res<()> {
        let Some(init) = &l.init else {
            for (id, span) in self.variables(&l.pat) {
                self.event(Event::Declare(id), span);
            }
            return Ok(());
        };
        let place = self.scrutinee(init, &[&l.pat])?;
        self.tests(&l.pat, &place, init.span)?;
        if let Some(b) = &l.else_blk {
            let tested = self.at;
            self.at = self.after(tested);
            self.block(b)?;
            // The block does not end.
            self.at = self.after(tested);
        }
        self.bind(&l.pat, &place, init.span)
    }

    /// `e` is used by value.
    fn consume(&mut self, e: &Expr) -> Res<()> {
        if !self.out.is_place(e) {
            return self.walk(e);
        }
        if let Some(&mutable) = self.out.reborrows.get(&expr_key(e)) {
            let place = self.place(e, mutable)?;
            let place = self.deref_step(place);
            self.borrowed(place, mutable, e.span);
            return Ok(());
        }
        let place = self.place(e, false)?;
        self.consumed(place, e.span);
        Ok(())
    }

    /// `e` is borrowed at `span`.
    fn borrow(&mut self, e: &Expr, mutable: bool, span: Span) -> Res<()> {
        if self.out.reborrows.contains_key(&expr_key(e)) {
            return self.consume(e);
        }
        let place = self.place_or_value(e, mutable)?;
        if place.root != Root::Temp || !place.steps.is_empty() {
            self.borrowed(place, mutable, span);
        }
        Ok(())
    }

    /// The step from a pointer to its target.
    fn deref_step(&mut self, place: Place) -> Place {
        let ty = place.ty();
        let target = match self.cx.kind(ty) {
            TyKind::Ref(_, t) | TyKind::Ptr(_, t) => t,
            TyKind::Adt(_, args) => args.first().and_then(Arg::ty).unwrap_or(ty),
            _ => ty,
        };
        place.step(Step::Deref, target)
    }

    /// Whether `*x` for an `x` of type `ty` calls `Deref::deref`.
    fn is_overloaded(&self, ty: Ty) -> bool {
        match self.cx.kind(ty) {
            TyKind::Ref(..) | TyKind::Ptr(..) => false,
            TyKind::Adt(AdtId::Generic(g), _) => Some(g) != self.cx.lang.boxed,
            _ => true,
        }
    }

    /// The type of `*x` for an `x` of type `ty`.
    fn target(&mut self, ty: Ty) -> Ty {
        match self.cx.kind(ty) {
            TyKind::Ptr(_, t) => t,
            _ => self.cx.deref(ty).unwrap_or(ty),
        }
    }

    /// `*place`. For a smart pointer it is the target of the reference that `deref` returns.
    fn deref(&mut self, place: Place, mutable: bool, span: Span) -> Place {
        let ty = place.ty();
        if !self.is_overloaded(ty) {
            return self.deref_step(place);
        }
        let target = self.target(ty);
        self.returned(place, mutable, Overloaded::Deref(ty), target, span)
    }

    /// The target of the reference that a method returns for `place`, which it borrows. The
    /// reference is mutable if there is such a method and it is needed.
    fn returned(
        &mut self,
        place: Place,
        mutable: bool,
        by: Overloaded,
        target: Ty,
        span: Span,
    ) -> Place {
        let mutable = mutable && self.has_mutable(by);
        self.borrowed(place, mutable, span);
        let of = self.cx.sema.tys.reference(mutable, target);
        Place::new(Root::Returned(by), of).step(Step::Deref, target)
    }

    /// Whether the type implements `DerefMut` or `IndexMut`.
    fn has_mutable(&mut self, by: Overloaded) -> bool {
        let (ty, name) = match by {
            Overloaded::Deref(ty) => (ty, "DerefMut"),
            Overloaded::Index(ty) => (ty, "IndexMut"),
        };
        let Some(trait_id) = self.cx.sema.core_trait_id("ops", name) else {
            return false;
        };
        let impls = self.cx.sema.head_of(ty);
        match impls {
            Some(head) => !self
                .cx
                .sema
                .impls_for(trait_id, Some(head), false)
                .is_empty(),
            // A bound tells it, which the type check has seen.
            None => true,
        }
    }

    fn derefs(&mut self, place: Place, n: u32, mutable: bool, span: Span) -> Place {
        (0..n).fold(place, |p, _| self.deref(p, mutable, span))
    }

    /// The place that `e` names; `mutable` if it is written or borrowed mutably. What else `e`
    /// evaluates happens before.
    fn place(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
        let key = expr_key(e);
        match &e.kind {
            ExprKind::Path { .. } => Ok(match self.out.values.get(&key) {
                Some(Value::Local(id)) => self.local(*id),
                Some(&Value::Static(id)) => {
                    self.use_static(id, e);
                    Place::new(Root::Static(id), self.ty(e))
                }
                _ => Place::new(Root::Temp, self.ty(e)),
            }),
            ExprKind::Field { base, .. } => {
                let place = self.place_or_value(base, mutable)?;
                let Some(&(index, derefs)) = self.out.fields.get(&key) else {
                    return Ok(Place::new(Root::Temp, self.ty(e)));
                };
                let place = self.derefs(place, derefs, mutable, base.span);
                let field = self.ty(e);
                let place = self.field(place, index, field)?;
                let is_overlap = matches!(place.steps.last(), Some((Step::Overlap(_), _)));
                if is_overlap && !self.is_target && !self.raw_places.contains(&key) {
                    self.needs_unsafe("access to union field", e.span);
                }
                Ok(place)
            }
            ExprKind::Index { base, index, .. } => {
                let place = self.place_or_value(base, mutable)?;
                let known = self.out.fields.get(&key).copied();
                let (is_overloaded, derefs) = known.unwrap_or_default();
                let place = self.derefs(place, derefs, mutable, base.span);
                self.consume(index)?;
                let elem = self.ty(e);
                if is_overloaded == 0 {
                    // The index is compared with the length, for which the whole has to be there.
                    match self.cx.kind(place.ty()) {
                        TyKind::Slice(_) => self.borrowed(place.clone(), false, e.span),
                        _ => self.used(place.clone(), Access::Read, e.span),
                    }
                    return Ok(place.step(Step::Index, elem));
                }
                let by = Overloaded::Index(place.ty());
                Ok(self.returned(place, mutable, by, elem, base.span))
            }
            ExprKind::Unary { expr, .. } => {
                let place = self.place_or_value(expr, mutable)?;
                let is_raw = matches!(self.cx.kind(place.ty()), TyKind::Ptr(..));
                if is_raw && !self.raw_places.contains(&key) {
                    self.needs_unsafe("dereference of raw pointer", e.span);
                }
                Ok(self.deref(place, mutable, expr.span))
            }
            _ => Ok(Place::new(Root::Temp, self.ty(e))),
        }
    }

    /// A field of a struct, a union, or a tuple.
    fn field(&mut self, place: Place, index: u32, ty: Ty) -> Res<Place> {
        if let TyKind::Adt(id, _) = self.cx.kind(place.ty())
            && self.cx.sema.adt_info(id)?.kind == AdtKind::Union
        {
            return Ok(place.step(Step::Overlap(index), ty));
        }
        Ok(place.step(Step::Field(index), ty))
    }

    fn place_or_value(&mut self, e: &Expr, mutable: bool) -> Res<Place> {
        if self.out.is_place(e) {
            return self.place(e, mutable);
        }
        self.walk(e)?;
        Ok(Place::new(Root::Temp, self.ty(e)))
    }

    /// The value that patterns take apart.
    fn scrutinee(&mut self, e: &Expr, pats: &[&Pat]) -> Res<Place> {
        if self.out.reborrows.contains_key(&expr_key(e)) {
            self.consume(e)?;
            return Ok(Place::new(Root::Temp, self.ty(e)));
        }
        let (mut ty, mut through) = (self.ty(e), None);
        while let TyKind::Ref(m, t) = self.cx.kind(ty) {
            through = Some(m && through.unwrap_or(true));
            ty = t;
        }
        let mutable = pats.iter().any(|p| binds_mut(p, through == Some(true)));
        self.place_or_value(e, mutable)
    }

    /// Follows the pointers that `pat` looks through. The mode is that of the references that
    /// names bind.
    fn look_through(
        &mut self,
        pat: &Pat,
        mut place: Place,
        mut mode: Option<bool>,
        span: Span,
    ) -> (Place, Option<bool>) {
        let count = self.out.pointers.get(&pat_key(pat)).map_or(0, |p| p.len());
        for _ in 0..count {
            if let TyKind::Ref(m, _) = self.cx.kind(place.ty()) {
                mode = Some(m && mode.unwrap_or(true));
                place = self.deref_step(place);
            } else {
                let mutable = binds_mut(pat, mode == Some(true));
                place = self.deref(place, mutable, span);
            }
        }
        (place, mode)
    }

    /// The parts of `place` that the parts of `pat` match.
    fn parts<'p>(&mut self, pat: &'p Pat, place: &Place) -> Res<Vec<(&'p Pat, Place)>> {
        let mut out = Vec::new();
        match &pat.kind {
            PatKind::TupleStruct(_) | PatKind::Struct(_) => {
                let Some(variant) = self.out.variants.get(&pat_key(pat)).copied() else {
                    return Ok(out);
                };
                let TyKind::Adt(_, args) = self.cx.kind(place.ty()) else {
                    return Ok(out);
                };
                let info = self.cx.sema.adt_info(variant.adt)?;
                let fields = &info.variants[variant.index as usize].fields;
                let mut at: Vec<(usize, &Pat)> = Vec::new();
                match &pat.kind {
                    PatKind::TupleStruct(t) => {
                        at.extend(positions(&t.elems, t.rest_pos, fields.len()));
                    }
                    PatKind::Struct(t) => {
                        for f in &t.fields {
                            let name = self.cx.sema.tys.symbol(&f.name);
                            let i = fields.iter().position(|x| x.name == name);
                            at.extend(i.map(|i| (i, &f.pat)));
                        }
                    }
                    _ => {}
                }
                let base = match info.kind {
                    AdtKind::Enum => {
                        let ty = place.ty();
                        place.clone().step(Step::Variant(variant.index), ty)
                    }
                    _ => place.clone(),
                };
                for (i, p) in at {
                    let ty = self.cx.sema.tys.subst(fields[i].ty, &args);
                    let ty = self.cx.normalize(ty);
                    let step = match info.kind {
                        AdtKind::Union => {
                            if !matches!(p.kind, PatKind::Wildcard) {
                                self.needs_unsafe("access to union field", p.span);
                            }
                            Step::Overlap(i as u32)
                        }
                        _ => Step::Field(i as u32),
                    };
                    let part = base.clone().step(step, ty);
                    out.push((p, part));
                }
            }
            PatKind::Tuple { elems, rest_pos } => {
                let TyKind::Tuple(ts) = self.cx.kind(place.ty()) else {
                    return Ok(out);
                };
                for (i, p) in positions(elems, rest_pos.map(|r| r as usize), ts.len()) {
                    out.push((p, place.clone().step(Step::Field(i as u32), ts[i])));
                }
            }
            PatKind::Slice(s) => {
                let (elem, len) = match self.cx.kind(place.ty()) {
                    TyKind::Slice(t) => (t, None),
                    TyKind::Array(t, Const::Value(n)) => (t, u64::try_from(n).ok()),
                    TyKind::Array(t, _) => (t, None),
                    _ => return Ok(out),
                };
                let last = s.suffix.len() as u64;
                let from_end = |i: usize| len.map(|n| (n + i as u64).wrapping_sub(last));
                let prefix = s.prefix.iter().enumerate();
                let prefix = prefix.map(|(i, p)| (p, len.map(|_| i as u64)));
                let suffix = s.suffix.iter().enumerate().map(|(i, p)| (p, from_end(i)));
                for (p, at) in prefix.chain(suffix) {
                    let step = at.map_or(Step::Index, Step::Element);
                    out.push((p, place.clone().step(step, elem)));
                }
            }
            PatKind::Ref { inner, .. } => {
                let place = self.deref_step(place.clone());
                out.push((inner, place));
            }
            PatKind::Ident {
                subpat: Some(p), ..
            } => out.push((p, place.clone())),
            _ => {}
        }
        Ok(out)
    }

    /// The elements that the name for the rest of `pat` binds. If none of them can move, that
    /// is the whole of `place`.
    fn rest_of(&mut self, pat: &SlicePat, place: &Place) -> Vec<Place> {
        let TyKind::Array(elem, Const::Value(len)) = self.cx.kind(place.ty()) else {
            return alloc::vec![place.clone()];
        };
        if taken(self.cx, Access::Take, elem) == Access::Read {
            return alloc::vec![place.clone()];
        }
        let end = len as u64 - pat.suffix.len() as u64;
        let elements = pat.prefix.len() as u64..end;
        let element = |i| place.clone().step(Step::Element(i), elem);
        elements.map(element).collect()
    }

    /// The reads that tell whether `place` matches `pat`.
    fn tests(&mut self, pat: &Pat, place: &Place, span: Span) -> Res<()> {
        let (place, _) = self.look_through(pat, place.clone(), None, span);
        let key = pat_key(pat);
        // What reads the place by itself, by the rules for capturing discriminants and lengths.
        let is_test = match &pat.kind {
            PatKind::Wildcard | PatKind::Or(_) | PatKind::Tuple { .. } | PatKind::Ref { .. } => {
                false
            }
            PatKind::Ident { .. } => !self.out.bindings.contains_key(&key),
            PatKind::Lit(_) | PatKind::Range { .. } => true,
            PatKind::Path(..)
            | PatKind::QualifiedPath(_)
            | PatKind::TupleStruct(_)
            | PatKind::Struct(_) => match self.out.variants.get(&key).copied() {
                Some(v) => {
                    let info = self.cx.sema.adt_info(v.adt)?;
                    info.kind == AdtKind::Enum && (info.variants.len() > 1 || info.is_open)
                }
                None => true,
            },
            PatKind::Slice(s) => {
                let is_whole = s.prefix.is_empty() && s.suffix.is_empty() && s.rest.is_some();
                !is_whole && matches!(self.cx.kind(place.ty()), TyKind::Slice(_))
            }
        };
        if is_test {
            self.used(place.clone(), Access::Read, span);
        }
        if let PatKind::Or(alts) = &pat.kind {
            return alts.iter().try_for_each(|p| self.tests(p, &place, span));
        }
        for (p, part) in self.parts(pat, &place)? {
            self.tests(p, &part, span)?;
        }
        Ok(())
    }

    /// The uses of the parts of `place` that the variables of `pat` get. In a `mode`, names
    /// bind references.
    fn pat(&mut self, pat: &Pat, place: Place, mode: Option<bool>, span: Span) -> Res<()> {
        let (place, mode) = self.look_through(pat, place, mode, span);
        let is_variable = self.out.bindings.contains_key(&pat_key(pat));
        let mut inner = mode;
        // Whether a name is written with `ref` and with `mut`.
        let written = match &pat.kind {
            PatKind::Ident { is_mut, by_ref, .. } if is_variable => Some((*by_ref, *is_mut)),
            PatKind::Slice(s) => {
                let binding = s.rest.as_ref().and_then(|rest| rest.binding.as_ref());
                binding.map(|b| (b.by_ref, b.is_mut))
            }
            _ => None,
        };
        if let Some((by_ref, is_mut)) = written {
            let places = match &pat.kind {
                PatKind::Slice(s) => self.rest_of(s, &place),
                _ => alloc::vec![place.clone()],
            };
            for place in places {
                match (by_ref, mode) {
                    (true, _) => self.borrowed(place, is_mut, pat.span),
                    (false, Some(m)) if !is_mut => self.borrowed(place, m, pat.span),
                    _ => self.consumed(place, span),
                };
            }
        }
        match &pat.kind {
            PatKind::Ref { .. } => inner = None,
            // The variables are the same ones in all alternatives.
            PatKind::Or(alts) => {
                let start = self.at;
                let mut ends = Vec::with_capacity(alts.len());
                for p in alts {
                    self.at = self.after(start);
                    self.pat(p, place.clone(), mode, span)?;
                    ends.push(self.at);
                }
                self.join(&ends);
                return Ok(());
            }
            _ => {}
        }
        for (p, part) in self.parts(pat, &place)? {
            self.pat(p, part, inner, span)?;
        }
        Ok(())
    }

    /// Evaluates the condition `e`. The result is where it goes on if `e` holds, and if not.
    fn condition(&mut self, e: &Expr) -> Res<(Point, Point)> {
        match &e.kind {
            ExprKind::Binary { op, lhs, rhs }
                if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) =>
            {
                let is_and = *op == BinOpKind::LogAnd;
                let (yes, no) = self.condition(lhs)?;
                self.at = if is_and { yes } else { no };
                let (yes2, no2) = self.condition(rhs)?;
                let (both, ends) = match is_and {
                    true => (yes2, [no, no2]),
                    false => (no2, [yes, yes2]),
                };
                self.join(&ends);
                Ok(if is_and {
                    (both, self.at)
                } else {
                    (self.at, both)
                })
            }
            ExprKind::Unary { op, expr } if *op == UnaryOp::Not && !self.out.is_place(e) => {
                let (yes, no) = self.condition(expr)?;
                Ok((no, yes))
            }
            ExprKind::Let { pat, scrutinee } => {
                let place = self.scrutinee(scrutinee, &[pat])?;
                self.tests(pat, &place, scrutinee.span)?;
                let no = self.after(self.at);
                self.at = self.after(self.at);
                self.bind(pat, &place, scrutinee.span)?;
                Ok((self.at, no))
            }
            _ => {
                self.consume(e)?;
                Ok((self.after(self.at), self.after(self.at)))
            }
        }
    }

    /// Runs `then` if the condition was met, and the other expression if not.
    fn branches(
        &mut self,
        (yes, no): (Point, Point),
        then: &Block,
        other: Option<&Expr>,
    ) -> Res<()> {
        self.at = yes;
        self.block(then)?;
        let end = self.at;
        self.at = no;
        other.into_iter().try_for_each(|e| self.consume(e))?;
        self.join(&[end, self.at]);
        Ok(())
    }

    fn match_expr(&mut self, scrutinee: &Expr, arms: &[MatchArm]) -> Res<()> {
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        let place = self.scrutinee(scrutinee, &pats)?;
        let mut ends = Vec::with_capacity(arms.len());
        for a in arms {
            self.tests(&a.pat, &place, scrutinee.span)?;
            let tested = self.at;
            self.at = self.after(tested);
            let mut next = alloc::vec![tested];
            match &a.guard {
                // The guard sees the variables as references. The values move after it.
                Some(g) => {
                    self.init(&a.pat);
                    let (yes, no) = self.condition(g)?;
                    next.push(no);
                    self.at = yes;
                    self.pat(&a.pat, place.clone(), None, scrutinee.span)?;
                }
                None => self.bind(&a.pat, &place, scrutinee.span)?,
            }
            self.consume(&a.body)?;
            ends.push(self.at);
            self.join(&next);
        }
        // Some arm matches.
        self.join(&ends);
        Ok(())
    }

    /// Runs `body` as a loop with the head at the current point and the end `end`.
    fn repeat(&mut self, label: Option<&String>, head: Point, end: Point, body: &Block) -> Res<()> {
        self.exits.push(Exit {
            label: label.cloned(),
            head: Some(head),
            end,
        });
        self.block(body)?;
        self.exits.pop();
        self.edge(self.at, head);
        self.at = end;
        Ok(())
    }

    fn head(&mut self) -> Point {
        self.at = self.after(self.at);
        self.at
    }

    /// What `break` or `continue` leaves.
    fn exit(&self, label: Option<&String>) -> Option<&Exit> {
        let mut exits = self.exits.iter().rev();
        match label {
            Some(l) => exits.find(|x| x.label.as_ref() == Some(l)),
            None => exits.find(|x| x.head.is_some()),
        }
    }

    /// The parts of `e`, which is not a place.
    fn walk(&mut self, e: &Expr) -> Res<()> {
        let key = expr_key(e);
        match &e.kind {
            ExprKind::IntLit { .. }
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_)
            | ExprKind::InvalidLit(_)
            | ExprKind::Path { .. }
            | ExprKind::QualifiedPath(_)
            | ExprKind::OffsetOf { .. } => {}
            ExprKind::ConstBlock(block) => {
                let (cx, out) = (&mut *self.cx, self.out);
                let mut borrows = FinalBorrows {
                    cx,
                    out,
                    is_static_mut: false,
                };
                borrows.block(block)?;
                self.block(block)?;
            }
            ExprKind::Block {
                is_unsafe: true,
                block,
                ..
            } => {
                let outer = core::mem::replace(&mut self.is_unsafe, true);
                self.block(block)?;
                self.is_unsafe = outer;
            }
            ExprKind::Block { label, block, .. } => match label {
                Some(l) => {
                    let end = self.point();
                    self.exits.push(Exit {
                        label: Some(l.clone()),
                        head: None,
                        end,
                    });
                    self.block(block)?;
                    self.exits.pop();
                    self.edge(self.at, end);
                    self.at = end;
                }
                None => self.block(block)?,
            },
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let at = self.condition(cond)?;
                self.branches(at, then_blk, else_expr.as_deref())?;
            }
            ExprKind::IfLet(i) => {
                let place = self.scrutinee(&i.scrutinee, &[&i.pat])?;
                self.tests(&i.pat, &place, i.scrutinee.span)?;
                let no = self.after(self.at);
                self.at = self.after(self.at);
                self.bind(&i.pat, &place, i.scrutinee.span)?;
                self.branches((self.at, no), &i.then_blk, i.else_expr.as_deref())?;
            }
            ExprKind::Let { .. } => {
                let (yes, no) = self.condition(e)?;
                self.join(&[yes, no]);
            }
            ExprKind::Binary {
                op: BinOpKind::LogAnd | BinOpKind::LogOr,
                ..
            } => {
                let (yes, no) = self.condition(e)?;
                self.join(&[yes, no]);
            }
            ExprKind::Match { scrutinee, arms } => self.match_expr(scrutinee, arms)?,
            ExprKind::Loop { label, body } => {
                let (head, end) = (self.head(), self.point());
                self.repeat(label.as_ref(), head, end, body)?;
            }
            ExprKind::While(w) => {
                let head = self.head();
                let (yes, no) = self.condition(&w.cond)?;
                self.at = yes;
                let end = self.after(no);
                self.repeat(w.label.as_ref(), head, end, &w.body)?;
            }
            ExprKind::WhileLet(w) => {
                let head = self.head();
                let place = self.scrutinee(&w.scrutinee, &[&w.pat])?;
                self.tests(&w.pat, &place, w.scrutinee.span)?;
                let end = self.after(self.at);
                self.at = self.after(self.at);
                self.bind(&w.pat, &place, w.scrutinee.span)?;
                self.repeat(w.label.as_ref(), head, end, &w.body)?;
            }
            ExprKind::For(f) => {
                self.consume(&f.iter)?;
                let head = self.head();
                let end = self.after(head);
                self.at = self.after(head);
                self.bind_value(&f.pat)?;
                self.repeat(f.label.as_ref(), head, end, &f.body)?;
            }
            ExprKind::Break { label, value } => {
                value.iter().try_for_each(|e| self.consume(e))?;
                match self.exit(label.as_ref()).map(|x| x.end) {
                    Some(end) => self.goto(end),
                    None => self.stop(),
                }
            }
            ExprKind::Continue { label } => match self.exit(label.as_ref()).and_then(|x| x.head) {
                Some(head) => self.goto(head),
                None => self.stop(),
            },
            ExprKind::Return { value } => {
                value.iter().try_for_each(|e| self.consume(e))?;
                self.stop();
            }
            ExprKind::Yeet(value) => {
                value.iter().try_for_each(|e| self.consume(e))?;
                self.fail();
                self.stop();
            }
            ExprKind::Try(x) => {
                self.consume(x)?;
                self.fail();
            }
            ExprKind::TryBlock(t) => {
                let end = self.point();
                self.tries.push(end);
                self.block(&t.body)?;
                self.tries.pop();
                self.edge(self.at, end);
                self.at = end;
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::AddrOf => self.borrow(expr, false, e.span)?,
                UnaryOp::AddrOfMut => self.borrow(expr, true, e.span)?,
                UnaryOp::RawAddrOfConst => self.borrow_raw(expr, false, e.span)?,
                UnaryOp::RawAddrOfMut => self.borrow_raw(expr, true, e.span)?,
                _ => self.consume(expr)?,
            },
            ExprKind::Binary { op, lhs, rhs } => {
                if self.is_builtin_op(lhs, rhs) || !op.is_comparison() {
                    self.consume(lhs)?;
                    self.consume(rhs)?;
                } else {
                    self.borrow(lhs, false, lhs.span)?;
                    self.borrow(rhs, false, rhs.span)?;
                }
            }
            ExprKind::CompoundAssign { lhs, rhs, .. } => {
                let is_builtin = self.is_builtin_op(lhs, rhs);
                self.consume(rhs)?;
                let place = self.place_or_value(lhs, true)?;
                match is_builtin {
                    true => {
                        self.used(place.clone(), Access::Read, e.span);
                        self.used(place, Access::Assign, e.span);
                    }
                    false => self.borrowed(place, true, lhs.span),
                }
            }
            ExprKind::Assign { lhs, rhs } if takes_apart(lhs) && self.out.is_place(rhs) => {
                let place = self.place(rhs, false)?;
                self.take_apart(lhs, place, rhs.span)?;
                self.assign(lhs, e.span)?;
            }
            ExprKind::Assign { lhs, rhs } => {
                self.consume(rhs)?;
                self.assign(lhs, e.span)?;
            }
            ExprKind::Cast { expr, .. } => self.consume(expr)?,
            ExprKind::Call { callee, args } => {
                if let Some(name) = self.unsafe_callee(callee) {
                    self.needs_unsafe(&format!("call to unsafe function{name}"), e.span);
                }
                self.callee(callee)?;
                let values = self.out.values_of(callee, args);
                values.into_iter().try_for_each(|e| self.consume(e))?;
            }
            ExprKind::MethodCall(m) => {
                if let Some(def) = self.out.callees.get(&key).map(|c| c.def)
                    && self.cx.sema.def_info(def)?.sig.call.is_unsafe
                    && !self.was_safe(def, e.span)
                {
                    let name = self.cx.sema.path_of(def);
                    self.needs_unsafe(&format!("call to unsafe function `{name}`"), e.span);
                }
                self.receiver(key, &m.receiver)?;
                self.all(&m.args)?;
            }
            // `fut.await`; the other fields are places.
            ExprKind::Field { base, .. } => self.consume(base)?,
            ExprKind::Index { .. } => {}
            ExprKind::Tuple(es) | ExprKind::Array(es) => self.all(es)?,
            ExprKind::ArrayRepeat { value, .. } => self.consume(value)?,
            ExprKind::StructLit(s) => self.struct_literal(e, s)?,
            ExprKind::Closure {
                is_move,
                params,
                body,
                ..
            } => self.region(e, *is_move, false, |s| {
                params.iter().try_for_each(|p| s.bind_value(&p.pat))?;
                s.consume(body)
            })?,
            ExprKind::Async(a) => {
                let (is_move, owns_params) = match a.of {
                    AsyncOf::Block { is_move } => (is_move, false),
                    AsyncOf::Fn => (true, true),
                    AsyncOf::Closure => (false, true),
                };
                self.region(e, is_move, owns_params, |s| s.block(&a.body))?;
            }
            ExprKind::Range { start, end, .. } => {
                let mut ends = [start, end].into_iter().flatten();
                ends.try_for_each(|e| self.consume(e))?;
            }
            ExprKind::NakedAsm(a) => self.asm(&a.operands)?,
            ExprKind::InlineAsm(a) => {
                self.needs_unsafe("use of inline assembly", e.span);
                self.asm(&a.operands)?;
            }
        }
        if self.ty(e) == self.cx.sema.tys.never {
            self.stop();
        }
        Ok(())
    }

    /// A failure leaves the innermost `try` block or the function.
    fn fail(&mut self) {
        if let Some(&end) = self.tries.last() {
            self.edge(self.at, end);
        }
        self.at = self.after(self.at);
    }

    fn all(&mut self, es: &[Expr]) -> Res<()> {
        es.iter().try_for_each(|e| self.consume(e))
    }

    /// Whether an operator with these operands takes their values.
    fn is_builtin_op(&mut self, lhs: &Expr, rhs: &Expr) -> bool {
        self.out.are_primitive(&self.cx.sema.tys, [lhs, rhs])
    }

    /// Uses the parts of `place` that a destructuring assignment to `lhs` stores.
    fn take_apart(&mut self, lhs: &Expr, place: Place, span: Span) -> Res<()> {
        let (es, len) = match (&lhs.kind, self.cx.kind(place.ty())) {
            (ExprKind::Path { segs, .. }, _) if segs.len() == 1 && segs[0] == "_" => return Ok(()),
            (ExprKind::Tuple(es), TyKind::Tuple(ts)) => (es, ts.len()),
            (ExprKind::Array(es), TyKind::Array(_, Const::Value(n))) => (es, n as usize),
            (ExprKind::Call { args, .. }, TyKind::Adt(id, _)) => {
                let info = self.cx.sema.adt_info(id)?;
                (args, info.variants.first().map_or(0, |v| v.fields.len()))
            }
            (ExprKind::StructLit(s), TyKind::Adt(id, args)) => {
                let info = self.cx.sema.adt_info(id)?;
                let fields = info.variants.first().map_or(&[][..], |v| &v.fields);
                for (name, e) in &s.fields {
                    let symbol = self.cx.sema.tys.symbol(name);
                    let Some(i) = fields.iter().position(|f| f.name == symbol) else {
                        continue;
                    };
                    let part = self.field_of(&place, i, fields[i].ty, &args);
                    self.take_apart(e, part, span)?;
                }
                return Ok(());
            }
            _ => {
                self.consumed(place, span);
                return Ok(());
            }
        };
        let rest = es.iter().position(is_rest).unwrap_or(es.len());
        for (i, e) in es.iter().enumerate().filter(|(i, _)| *i != rest) {
            let at = if i < rest { i } else { len + i - es.len() };
            let part = match self.cx.kind(place.ty()) {
                TyKind::Tuple(ts) => place.clone().step(Step::Field(at as u32), ts[at]),
                TyKind::Array(t, _) => place.clone().step(Step::Element(at as u64), t),
                TyKind::Adt(id, args) => {
                    let ty = self.cx.sema.adt_info(id)?.variants[0].fields[at].ty;
                    self.field_of(&place, at, ty, &args)
                }
                _ => continue,
            };
            self.take_apart(e, part, span)?;
        }
        Ok(())
    }

    /// The field `i` of the struct in `place`, whose declaration gives it the type `ty`.
    fn field_of(&mut self, place: &Place, i: usize, ty: Ty, args: &[Arg]) -> Place {
        let ty = self.cx.sema.tys.subst(ty, args);
        let ty = self.cx.normalize(ty);
        place.clone().step(Step::Field(i as u32), ty)
    }

    fn assign(&mut self, lhs: &Expr, span: Span) -> Res<()> {
        match &lhs.kind {
            ExprKind::Tuple(es) | ExprKind::Array(es) | ExprKind::Call { args: es, .. } => {
                let mut es = es.iter().filter(|e| !is_rest(e));
                es.try_for_each(|e| self.assign(e, e.span))
            }
            ExprKind::StructLit(s) => {
                let mut fields = s.fields.iter();
                fields.try_for_each(|(_, e)| self.assign(e, e.span))
            }
            ExprKind::Path { segs, .. } if segs.len() == 1 && segs[0] == "_" => Ok(()),
            _ => {
                self.is_target = true;
                let place = self.place_or_value(lhs, true)?;
                self.is_target = false;
                self.used(place, Access::Assign, span);
                Ok(())
            }
        }
    }

    /// Notes an operation that must be in an unsafe function or block. The macros of the
    /// library need none.
    fn needs_unsafe(&mut self, what: &str, span: Span) {
        let sema = &self.cx.sema;
        let is_library = |k: &Rc<CrateInfo>| sema.is_library(k);
        let of_macro = sema.sources.origin(span) == Origin::Library
            && !self.cx.krate.as_ref().is_some_and(is_library);
        if self.is_unsafe || of_macro {
            return;
        }
        let message = format!("{what} is unsafe and requires unsafe function or block");
        let error = RustError::new(Phase::Sema, span, message);
        self.flow.unsafe_operations.push(error);
    }

    fn use_static(&mut self, id: GlobalId, e: &Expr) {
        if self.raw_places.contains(&expr_key(e)) {
            return;
        }
        let decl = self.cx.sema.constants.static_decl(id);
        let what = match decl.map(|d| (d.is_mut, d.is_unsafe)) {
            Some((true, _)) => "use of mutable static",
            Some((_, true)) => "use of extern static",
            _ => return,
        };
        self.needs_unsafe(what, e.span);
    }

    /// `&raw` reads neither the place nor the unions that it is in.
    fn borrow_raw(&mut self, e: &Expr, mutable: bool, span: Span) -> Res<()> {
        let known = self.raw_places.len();
        let mut inner = e;
        loop {
            self.raw_places.push(expr_key(inner));
            let ExprKind::Field { base, .. } = &inner.kind else {
                break;
            };
            match self.cx.kind(self.ty(base)) {
                TyKind::Adt(id, _) if self.cx.sema.adt_info(id)?.kind == AdtKind::Union => {
                    inner = base;
                }
                _ => break,
            }
        }
        self.borrow(e, mutable, span)?;
        self.raw_places.truncate(known);
        Ok(())
    }

    /// If the callee is an unsafe function, its name for messages.
    fn unsafe_callee(&mut self, callee: &Expr) -> Option<String> {
        let calls = self.out.calls.get(&expr_key(callee));
        let derefs = calls.map_or(0, |c| c.derefs);
        let ty = self.ty(callee);
        let called = (0..derefs).fold(ty, |t, _| self.target(t));
        let (call, _) = self.cx.function(called)?;
        if !call.is_unsafe {
            return None;
        }
        match self.cx.kind(called) {
            TyKind::FnDef(def, _) if self.was_safe(def, callee.span) => None,
            TyKind::FnDef(def, _) => Some(format!(" `{}`", self.cx.sema.path_of(def))),
            _ => Some(String::new()),
        }
    }

    /// Whether the function is safe in the edition of the code at `at`.
    fn was_safe(&self, def: DefId, at: Span) -> bool {
        let sema = &*self.cx.sema;
        at.edition() < Edition::E2024
            && has_attr(sema.attrs_of(sema.def(def)), "rustc_deprecated_safe_2024")
    }

    /// The callee, which the call takes by the kind of its function trait.
    fn callee(&mut self, callee: &Expr) -> Res<()> {
        let Some(&ValueCall { derefs, kind, .. }) = self.out.calls.get(&expr_key(callee)) else {
            return self.consume(callee);
        };
        let ty = self.ty(callee);
        let called = (0..derefs).fold(ty, |t, _| self.target(t));
        // A reference to a callable value is used as the value is.
        let (mut target, mut inner) = (called, 0);
        while let TyKind::Ref(_, t) = self.cx.kind(target) {
            (target, inner) = (t, inner + 1);
        }
        if let TyKind::Closure(id, _) = self.cx.kind(target)
            && self.out.closures.contains_key(&id)
        {
            let place = self.place_or_value(callee, false)?;
            let place = self.derefs(place, derefs + inner, false, callee.span);
            let call = ClosureCall {
                callee: expr_key(callee),
                place,
                is_last: false,
            };
            self.event(Event::Call(call), callee.span);
            return Ok(());
        }
        let mutable = kind == FnKind::FnMut;
        let place = self.place_or_value(callee, mutable)?;
        let is_value = place.root == Root::Temp && place.steps.is_empty();
        let place = self.derefs(place, derefs + inner, mutable, callee.span);
        match kind {
            _ if is_value && derefs + inner == 0 => {}
            FnKind::Fn => self.borrowed(place, false, callee.span),
            FnKind::FnMut => self.borrowed(place, true, callee.span),
            FnKind::FnOnce => self.consumed(place, callee.span),
        }
        Ok(())
    }

    /// The receiver of the method call with the results at `key`.
    fn receiver(&mut self, key: Key, recv: &Expr) -> Res<()> {
        let Some(adjust) = self.out.callees.get(&key).map(|c| c.adjust) else {
            return self.consume(recv);
        };
        let ty = self.ty(recv);
        let mutable = match adjust.autoref {
            Autoref::Ref(m) => m,
            // A mutable reference is reborrowed, which takes mutable access to its place.
            _ => {
                let target = (0..adjust.derefs).fold(ty, |t, _| self.target(t));
                matches!(self.cx.kind(target), TyKind::Ref(true, _))
            }
        };
        let place = self.place_or_value(recv, mutable)?;
        let is_value = place.root == Root::Temp && place.steps.is_empty();
        if is_value && adjust.derefs == 0 {
            return Ok(());
        }
        let place = self.derefs(place, adjust.derefs, mutable, recv.span);
        match adjust.autoref {
            Autoref::Ref(m) => self.borrowed(place, m, recv.span),
            // A reference that is the receiver itself is reborrowed.
            Autoref::None | Autoref::ConstPtr => match self.cx.kind(place.ty()) {
                TyKind::Ref(m, _) => {
                    let place = self.deref_step(place);
                    self.borrowed(place, m, recv.span);
                }
                _ => self.consumed(place, recv.span),
            },
        }
        Ok(())
    }

    fn struct_literal(&mut self, e: &Expr, s: &StructLitExpr) -> Res<()> {
        s.fields.iter().try_for_each(|(_, v)| self.consume(v))?;
        let Some(base) = &s.base else {
            return Ok(());
        };
        let place = self.place_or_value(base, false)?;
        let Some(variant) = self.out.variants.get(&expr_key(e)).cloned() else {
            return Ok(());
        };
        let TyKind::Adt(id, args) = self.cx.kind(place.ty()) else {
            return Ok(());
        };
        let info = self.cx.sema.adt_info(id)?;
        let fields = &info.variants[variant.index as usize].fields;
        for (i, f) in fields.iter().enumerate() {
            let name = self.cx.sema.tys.name(f.name);
            if s.fields.iter().any(|(n, _)| name == n.as_str()) {
                continue;
            }
            let ty = self.cx.sema.tys.subst(f.ty, &args);
            let ty = self.cx.normalize(ty);
            let part = place.clone().step(Step::Field(i as u32), ty);
            self.consumed(part, base.span);
        }
        Ok(())
    }

    fn asm(&mut self, operands: &[AsmOperandSpec]) -> Res<()> {
        let mut written = Vec::new();
        for o in operands {
            match &o.kind {
                AsmOperandKind::In { expr, .. } => self.consume(expr)?,
                AsmOperandKind::Out { expr, .. } => written.extend(expr.iter()),
                AsmOperandKind::InOut {
                    in_expr, output, ..
                } => {
                    self.consume(in_expr)?;
                    match output {
                        AsmOutput::Same => written.push(in_expr),
                        AsmOutput::Place(e) => written.push(e),
                        AsmOutput::Discarded => {}
                    }
                }
                AsmOperandKind::Label(b) => {
                    let start = self.at;
                    self.at = self.after(start);
                    self.block(b)?;
                    self.join(&[start, self.at]);
                }
                AsmOperandKind::Const(_) | AsmOperandKind::Sym(_) => {}
            }
        }
        written.into_iter().try_for_each(|e| self.assign(e, e.span))
    }

    /// Finds the calls that take the closure.
    fn mark_last_calls(&mut self) {
        let mut next = None;
        for at in 0..self.flow.nodes.len() {
            let Event::Call(call) = &self.flow.nodes[at].event else {
                continue;
            };
            let place = call.place.clone();
            if !self.can_take(&place, at as u32) {
                continue;
            }
            let next = next.get_or_insert_with(|| self.flow.next());
            let is_last = !self.is_used_after(&place, at, next);
            if let Event::Call(call) = &mut self.flow.nodes[at].event {
                call.is_last = is_last;
            }
        }
    }

    /// Whether a call at the point `at` can take the closure in `place` that its context
    /// demands as `FnOnce`.
    fn can_take(&mut self, place: &Place, at: u32) -> bool {
        let TyKind::Closure(id, _) = self.cx.kind(place.ty()) else {
            return false;
        };
        let is_own = |i: usize| match place.steps[i].0 {
            Step::Deref => matches!(self.cx.kind(place.before(i)), TyKind::Adt(..)),
            Step::Field(_) | Step::Variant(_) | Step::Element(_) => true,
            Step::Overlap(_) | Step::Index => false,
        };
        let once = Some(FnKind::FnOnce);
        if self.out.closures[&id].demanded != once || !(0..place.steps.len()).all(is_own) {
            return false;
        }
        let local = match place.root {
            Root::Local(local) => local,
            root => return root == Root::Temp,
        };
        // A closure around the call that others can call again keeps what it calls.
        let mut around = self.flow.regions.iter().filter(|r| r.points.contains(&at));
        around.all(|r| {
            let of = &self.out.closures[&r.id];
            of.locals.contains(&local.0) || matches!(of.demanded, None | Some(FnKind::FnOnce))
        })
    }

    /// Whether something after the point `at` can use the value that is in `place` there.
    fn is_used_after(&self, place: &Place, at: usize, next: &[Vec<u32>]) -> bool {
        let Root::Local(local) = place.root else {
            return false;
        };
        let is_part = |a: &Place, b: &Place| {
            let steps = b.steps.iter().zip(&a.steps);
            a.root == b.root && a.steps.len() <= b.steps.len() && steps.clone().all(|(x, y)| x == y)
        };
        let mut seen = alloc::vec![false; next.len()];
        let mut open = next[at].clone();
        while let Some(i) = open.pop() {
            if core::mem::replace(&mut seen[i as usize], true) {
                continue;
            }
            let used = match &self.flow.nodes[i as usize].event {
                Event::Declare(id) if *id == local => continue,
                Event::Use(p, Access::Assign | Access::Init) if is_part(p, place) => continue,
                Event::Use(p, _) => p,
                Event::Call(call) => &call.place,
                Event::Capture(id) if self.out.closures[id].names.contains(&local) => return true,
                Event::Capture(_) | Event::Declare(_) | Event::None => {
                    open.extend(&next[i as usize]);
                    continue;
                }
            };
            if is_part(used, place) || is_part(place, used) {
                return true;
            }
            open.extend(&next[i as usize]);
        }
        false
    }

    /// The body of the closure or coroutine `e`, and then the captures that it takes.
    fn region(
        &mut self,
        e: &Expr,
        is_move: bool,
        owns_params: bool,
        body: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<()> {
        let Some(&id) = self.out.nested.get(&expr_key(e)) else {
            return Ok(());
        };
        let outer = self.at;
        let exits = core::mem::take(&mut self.exits);
        let tries = core::mem::take(&mut self.tries);
        let own = self.out.closures[&id].locals.start;
        let first = core::mem::replace(&mut self.first_local, own);
        let owned = if owns_params { first..own } else { own..own };
        self.at = self.point();
        let start = self.at.0;
        body(self)?;
        let points = start..self.flow.nodes.len() as u32;
        let is_precise = e.span.edition() >= Edition::E2021;
        self.flow.regions.push(Region {
            id,
            is_move,
            is_precise,
            owned,
            points,
        });
        (self.at, self.exits, self.tries) = (outer, exits, tries);
        self.first_local = first;
        self.event(Event::Capture(id), e.span);
        Ok(())
    }
}
