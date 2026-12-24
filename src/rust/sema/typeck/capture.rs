//! What closures and `async` blocks capture, and how. The uses of the variables of the
//! enclosing body are collected as places; the captures are the shortest of them.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::body::*;
use super::defs::*;
use super::expr::is_rest;
use super::select::{Answer, Cx, Holds};
use super::ty::*;
use crate::rust::ast::*;

/// How a place is used, from the weakest use to the strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mode {
    Ref,
    Mut,
    Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    Deref,
    Field(u32),
}

/// A variable, or the part of it that dereferences and fields reach.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub local: LocalId,
    pub steps: Vec<Step>,
    /// The type of the variable, and the type after each step.
    pub types: Vec<Ty>,
    /// The type of the expression, which can be a part of the place.
    reached: Ty,
    /// Whether further steps stay inside the place: they index it, or reach a union field.
    is_cut: bool,
    /// Whether a raw pointer was dereferenced, whose target has its own mutability.
    is_raw: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Capture {
    pub place: Place,
    pub mode: Mode,
}

impl Place {
    pub fn new(local: LocalId, ty: Ty) -> Self {
        Self {
            local,
            steps: Vec::new(),
            types: alloc::vec![ty],
            reached: ty,
            is_cut: false,
            is_raw: false,
        }
    }

    pub fn ty(&self) -> Ty {
        self.types[self.types.len() - 1]
    }

    fn step(mut self, step: Step, ty: Ty) -> Self {
        self.reached = ty;
        if !self.is_cut {
            self.steps.push(step);
            self.types.push(ty);
        }
        self
    }

    fn cut(mut self) -> Self {
        self.is_cut = true;
        self
    }

    fn truncate(&mut self, len: usize) {
        self.steps.truncate(len);
        self.types.truncate(len + 1);
    }

    fn first_deref(&self) -> Option<usize> {
        self.steps.iter().position(|s| *s == Step::Deref)
    }
}

impl Capture {
    /// The type of the field that holds the capture.
    pub fn field_ty(&self, tys: &mut TyTable) -> Ty {
        let ty = self.place.ty();
        match self.mode {
            Mode::Value => ty,
            Mode::Ref => tys.reference(false, ty),
            Mode::Mut => tys.reference(true, ty),
        }
    }
}

/// A closure whose body is being walked.
struct Open {
    id: u32,
    is_move: bool,
    uses: Vec<Capture>,
    kind: FnKind,
}

struct Uses<'u, 'a> {
    cx: &'u mut Cx<'a>,
    out: &'u BodyTypes,
    owner: Option<DefId>,
    open: Vec<Open>,
    calls: Vec<(Key, FnKind)>,
}

/// Records the captures of every closure in the body of `owner`. Returns the traits by which
/// callees are called, which depend on what the closures do with their captures.
pub(super) fn analyze(
    cx: &mut Cx<'_>,
    out: &BodyTypes,
    owner: Option<DefId>,
    body: &Body,
) -> Res<Vec<(Key, FnKind)>> {
    if out.closures.is_empty() {
        return Ok(Vec::new());
    }
    // From here on the closures are looked up among the finished ones.
    cx.closures.clear();
    let mut uses = Uses {
        cx,
        out,
        owner,
        open: Vec::new(),
        calls: Vec::new(),
    };
    match body {
        Body::Block(b) => uses.block(b)?,
        Body::Value(e) => uses.consume(e)?,
    }
    Ok(uses.calls)
}

impl Uses<'_, '_> {
    fn ty(&self, e: &Expr) -> Ty {
        let ty = self.out.exprs.get(&expr_key(e)).copied();
        ty.unwrap_or(self.cx.sema.tys.error)
    }

    fn is_copy(&mut self, ty: Ty) -> bool {
        let Some(trait_id) = self.cx.lang.copy else {
            return false;
        };
        let args = Rc::new([Arg::Ty(ty)]);
        self.cx.holds(&Pred::Trait(TraitRef { trait_id, args }), 0) == Holds::Yes
    }

    /// Records a use of a place that the innermost closure does not own.
    fn record(&mut self, place: Option<Place>, mode: Mode) {
        let (Some(mut place), Some(open)) = (place, self.open.last()) else {
            return;
        };
        let own = &self.out.closures[&open.id].locals;
        if own.contains(&place.local.0) {
            return;
        }
        let mut mode = mode;
        if place.is_raw && mode == Mode::Mut {
            mode = Mode::Ref;
        }
        // Behind a shared reference the target is as good as its fields.
        if mode == Mode::Ref
            && let Some(i) = place.steps.iter().rposition(|s| *s == Step::Deref)
            && matches!(self.cx.kind(place.types[i]), TyKind::Ref(false, _))
        {
            place.truncate(i + 1);
        }
        let is_move = open.is_move;
        let kind = match mode {
            Mode::Ref => FnKind::Fn,
            Mode::Mut => FnKind::FnMut,
            Mode::Value => FnKind::FnOnce,
        };
        if is_move || mode == Mode::Value {
            if let Some(i) = place.first_deref() {
                place.truncate(i);
            }
            mode = Mode::Value;
        }
        if mode != Mode::Value {
            self.leave_packed(&mut place);
        } else if !self.is_copy(place.ty()) {
            self.leave_droppable(&mut place);
        }
        place.reached = place.ty();
        place.is_cut = false;
        place.is_raw = false;
        if let Some(open) = self.open.last_mut() {
            open.kind = open.kind.max(kind);
            open.uses.push(Capture { place, mode });
        }
    }

    /// A field does not move out of a value whose type implements `Drop`.
    fn leave_droppable(&mut self, place: &mut Place) {
        let Some(drop) = self.cx.lang.drop else {
            return;
        };
        let whole = (0..place.steps.len()).find(|&i| match self.cx.kind(place.types[i]) {
            TyKind::Adt(id, _) => {
                let impls = self.cx.sema.impls_for(drop, Some(Head::Adt(id)), false);
                !impls.is_empty()
            }
            _ => false,
        });
        if let Some(i) = whole {
            place.truncate(i);
        }
    }

    /// A field of a packed struct has no reference of its own.
    fn leave_packed(&mut self, place: &mut Place) {
        let packed = (0..place.steps.len()).find(|&i| {
            matches!(place.steps[i], Step::Field(_))
                && match self.cx.kind(place.types[i]) {
                    TyKind::Adt(id, _) => self.cx.sema.is_packed_adt(id),
                    _ => false,
                }
        });
        if let Some(i) = packed {
            place.truncate(i);
        }
    }

    fn block(&mut self, b: &Block) -> Res<()> {
        for s in &b.stmts {
            match &s.kind {
                StmtKind::Expr { expr, .. } => self.consume(expr)?,
                StmtKind::Let(l) => {
                    if let Some(init) = &l.init {
                        self.scrutinee(init, &[&l.pat])?;
                    }
                    if let Some(b) = &l.else_blk {
                        self.block(b)?;
                    }
                }
            }
        }
        match &b.tail {
            Some(tail) => self.consume(tail),
            None => Ok(()),
        }
    }

    /// `e` is used by value.
    fn consume(&mut self, e: &Expr) -> Res<()> {
        if !self.out.is_place(e) {
            return self.walk(e);
        }
        if let Some(&mutable) = self.out.reborrows.get(&expr_key(e)) {
            let place = self.place(e, mutable)?;
            let place = place.map(|p| self.deref_step(p));
            self.record(place, if mutable { Mode::Mut } else { Mode::Ref });
            return Ok(());
        }
        let place = self.place(e, false)?;
        self.consume_place(place);
        Ok(())
    }

    fn consume_place(&mut self, place: Option<Place>) {
        let Some(place) = place else {
            return;
        };
        let mode = match self.is_copy(place.reached) {
            true => Mode::Ref,
            false => Mode::Value,
        };
        self.record(Some(place), mode);
    }

    fn borrow(&mut self, e: &Expr, mutable: bool) -> Res<()> {
        if !self.out.is_place(e) {
            return self.walk(e);
        }
        let place = self.place(e, mutable)?;
        self.record(place, if mutable { Mode::Mut } else { Mode::Ref });
        Ok(())
    }

    /// The step from a pointer to its target.
    fn deref_step(&mut self, place: Place) -> Place {
        let ty = place.reached;
        match self.cx.kind(ty) {
            TyKind::Ref(_, t) => place.step(Step::Deref, t),
            TyKind::Ptr(_, t) => Place {
                is_raw: true,
                ..place.cut().step(Step::Deref, t)
            },
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.cx.lang.boxed => {
                let target = args[0].ty().unwrap_or(ty);
                place.step(Step::Deref, target)
            }
            _ => place.cut(),
        }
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

    /// Dereferences a place of type `ty` `n` times. A call of `deref` borrows the place.
    fn derefs(
        &mut self,
        mut place: Option<Place>,
        ty: Ty,
        n: u32,
        mutable: bool,
    ) -> (Option<Place>, Ty) {
        let mut ty = ty;
        for _ in 0..n {
            if self.is_overloaded(ty) {
                self.record(place.take(), if mutable { Mode::Mut } else { Mode::Ref });
            } else {
                place = place.map(|p| self.deref_step(p));
            }
            ty = self.target(ty);
        }
        (place, ty)
    }

    /// The place that `e` names, if it is part of a variable; `mutable` if it is written or
    /// borrowed mutably. Walks what else `e` evaluates.
    fn place(&mut self, e: &Expr, mutable: bool) -> Res<Option<Place>> {
        match &e.kind {
            ExprKind::Path { .. } => Ok(match self.out.values.get(&expr_key(e)) {
                Some(Value::Local(id)) => Some(Place::new(*id, self.out.locals[id.0 as usize].ty)),
                _ => None,
            }),
            ExprKind::Field { base, .. } => {
                let Some(&(index, derefs)) = self.out.fields.get(&expr_key(e)) else {
                    self.walk(e)?;
                    return Ok(None);
                };
                let place = self.place_or_walk(base, mutable)?;
                let ty = self.ty(base);
                let (place, ty) = self.derefs(place, ty, derefs, mutable);
                let is_union = match self.cx.kind(ty) {
                    TyKind::Adt(id, _) => self.cx.sema.adt_info(id)?.kind == AdtKind::Union,
                    _ => false,
                };
                let field = self.ty(e);
                Ok(place.map(|p| match is_union {
                    true => p.cut().step(Step::Field(index), field),
                    false => p.step(Step::Field(index), field),
                }))
            }
            ExprKind::Index { base, index } => {
                let place = self.place_or_walk(base, mutable)?;
                let ty = self.ty(base);
                let (overloaded, derefs) = self
                    .out
                    .fields
                    .get(&expr_key(e))
                    .copied()
                    .unwrap_or_default();
                let (place, _) = self.derefs(place, ty, derefs, mutable);
                self.consume(index)?;
                if overloaded == 0 {
                    // The step is not recorded in a place that ends here.
                    let elem = self.ty(e);
                    return Ok(place.map(|p| p.cut().step(Step::Deref, elem)));
                }
                self.record(place, if mutable { Mode::Mut } else { Mode::Ref });
                Ok(None)
            }
            ExprKind::Unary { expr, .. } => {
                let place = self.place_or_walk(expr, mutable)?;
                let ty = self.ty(expr);
                Ok(self.derefs(place, ty, 1, mutable).0)
            }
            _ => Ok(None),
        }
    }

    fn place_or_walk(&mut self, e: &Expr, mutable: bool) -> Res<Option<Place>> {
        if self.out.is_place(e) {
            return self.place(e, mutable);
        }
        self.walk(e)?;
        Ok(None)
    }

    /// The value that patterns take apart.
    fn scrutinee(&mut self, e: &Expr, pats: &[&Pat]) -> Res<()> {
        if !self.out.is_place(e) || self.out.reborrows.contains_key(&expr_key(e)) {
            return self.consume(e);
        }
        let (mut ty, mut through) = (self.ty(e), None);
        while let TyKind::Ref(m, t) = self.cx.kind(ty) {
            through = Some(m && through.unwrap_or(true));
            ty = t;
        }
        let mutable = pats.iter().any(|p| binds_mut(p, through == Some(true)));
        let Some(place) = self.place(e, mutable)? else {
            return Ok(());
        };
        for p in pats {
            self.pat(p, place.clone(), None)?;
        }
        Ok(())
    }

    /// The uses that matching `place` with `pat` makes. In a `mode`, names bind references.
    fn pat(&mut self, pat: &Pat, place: Place, mode: Option<bool>) -> Res<()> {
        let key = pat_key(pat);
        let (mut place, mut mode) = (place, mode);
        for _ in 0..self.out.pointers.get(&key).map_or(0, |ps| ps.len()) {
            if let TyKind::Ref(m, _) = self.cx.kind(place.reached) {
                mode = Some(m && mode.unwrap_or(true));
            } else if self.is_overloaded(place.reached) {
                let is_mut = binds_mut(pat, mode == Some(true));
                self.record(Some(place), if is_mut { Mode::Mut } else { Mode::Ref });
                return Ok(());
            }
            place = self.deref_step(place);
        }
        match &pat.kind {
            PatKind::Wildcard => {}
            PatKind::Ident {
                is_mut,
                by_ref,
                subpat,
                ..
            } => {
                if !self.out.bindings.contains_key(&key) {
                    self.record(Some(place), Mode::Ref);
                    return Ok(());
                }
                match (by_ref, mode) {
                    (true, _) => {
                        let m = if *is_mut { Mode::Mut } else { Mode::Ref };
                        self.record(Some(place.clone()), m);
                    }
                    (false, Some(m)) if !is_mut => {
                        self.record(Some(place.clone()), if m { Mode::Mut } else { Mode::Ref });
                    }
                    _ => self.consume_place(Some(place.clone())),
                }
                if let Some(p) = subpat {
                    self.pat(p, place, mode)?;
                }
            }
            PatKind::Lit(_) | PatKind::Range { .. } => self.record(Some(place), Mode::Ref),
            PatKind::Path(..)
            | PatKind::QualifiedPath(_)
            | PatKind::TupleStruct(_)
            | PatKind::Struct(_) => {
                let Some(variant) = self.out.variants.get(&key).cloned() else {
                    self.record(Some(place), Mode::Ref);
                    return Ok(());
                };
                let info = self.cx.sema.adt_info(variant.adt)?;
                let place = match info.kind {
                    AdtKind::Struct => place,
                    AdtKind::Union => place.cut(),
                    AdtKind::Enum => {
                        if info.variants.len() > 1 {
                            self.record(Some(place.clone()), Mode::Ref);
                        }
                        place.cut()
                    }
                };
                let fields = &info.variants[variant.index as usize].fields;
                let TyKind::Adt(_, args) = self.cx.kind(place.reached) else {
                    return Ok(());
                };
                let field = |s: &mut Self, i: usize, p: &Pat| {
                    let ty = s.cx.sema.tys.subst(fields[i].ty, &args);
                    let ty = s.cx.normalize(ty);
                    s.pat(p, place.clone().step(Step::Field(i as u32), ty), mode)
                };
                match &pat.kind {
                    PatKind::TupleStruct(t) => {
                        for (i, p) in positions(&t.elems, t.rest_pos, fields.len()) {
                            field(self, i, p)?;
                        }
                    }
                    PatKind::Struct(t) => {
                        for f in &t.fields {
                            let name = self.cx.sema.tys.symbol(&f.name);
                            if let Some(i) = fields.iter().position(|x| x.name == name) {
                                field(self, i, &f.pat)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            PatKind::Tuple { elems, rest_pos } => {
                let TyKind::Tuple(ts) = self.cx.kind(place.reached) else {
                    return Ok(());
                };
                for (i, p) in positions(elems, rest_pos.map(|r| r as usize), ts.len()) {
                    let part = place.clone().step(Step::Field(i as u32), ts[i]);
                    self.pat(p, part, mode)?;
                }
            }
            PatKind::Slice(s) => {
                let elem = match self.cx.kind(place.reached) {
                    TyKind::Slice(t) => {
                        self.record(Some(place.clone()), Mode::Ref);
                        t
                    }
                    TyKind::Array(t, _) => t,
                    _ => return Ok(()),
                };
                for p in s.prefix.iter().chain(&s.suffix) {
                    self.pat(p, place.clone().cut().step(Step::Deref, elem), mode)?;
                }
                if let Some(Some(_)) = &s.rest {
                    match s.rest_ref.or(mode) {
                        Some(m) => {
                            self.record(Some(place), if m { Mode::Mut } else { Mode::Ref });
                        }
                        None => self.consume_place(Some(place)),
                    }
                }
            }
            PatKind::Ref { inner, .. } => {
                let place = self.deref_step(place);
                self.pat(inner, place, None)?;
            }
            PatKind::Or(alts) => {
                for p in alts {
                    self.pat(p, place.clone(), mode)?;
                }
            }
        }
        Ok(())
    }

    fn all(&mut self, es: &[Expr]) -> Res<()> {
        es.iter().try_for_each(|e| self.consume(e))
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
            | ExprKind::Path { .. }
            | ExprKind::QualifiedPath(_)
            | ExprKind::ConstBlock(_)
            | ExprKind::Continue { .. }
            | ExprKind::OffsetOf { .. } => Ok(()),
            ExprKind::Block { block, .. } => self.block(block),
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                self.consume(cond)?;
                self.block(then_blk)?;
                else_expr.iter().try_for_each(|e| self.consume(e))
            }
            ExprKind::IfLet(i) => {
                self.scrutinee(&i.scrutinee, &[&i.pat])?;
                self.block(&i.then_blk)?;
                i.else_expr.iter().try_for_each(|e| self.consume(e))
            }
            ExprKind::Let { pat, scrutinee } => self.scrutinee(scrutinee, &[pat]),
            ExprKind::Match { scrutinee, arms } => {
                let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
                self.scrutinee(scrutinee, &pats)?;
                for a in arms {
                    if let Some(g) = &a.guard {
                        self.consume(g)?;
                    }
                    self.consume(&a.body)?;
                }
                Ok(())
            }
            ExprKind::Loop { body, .. } => self.block(body),
            ExprKind::While(w) => {
                self.consume(&w.cond)?;
                self.block(&w.body)
            }
            ExprKind::WhileLet(w) => {
                self.scrutinee(&w.scrutinee, &[&w.pat])?;
                self.block(&w.body)
            }
            ExprKind::For(f) => {
                self.consume(&f.iter)?;
                self.block(&f.body)
            }
            ExprKind::Break { value, .. } | ExprKind::Return { value } | ExprKind::Yeet(value) => {
                value.iter().try_for_each(|e| self.consume(e))
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::AddrOf | UnaryOp::RawAddrOfConst => self.borrow(expr, false),
                UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut => self.borrow(expr, true),
                _ => self.consume(expr),
            },
            ExprKind::Binary { op, lhs, rhs } => {
                if self.is_builtin_op(lhs, rhs) || !op.is_comparison() {
                    self.consume(lhs)?;
                    return self.consume(rhs);
                }
                self.borrow(lhs, false)?;
                self.borrow(rhs, false)
            }
            ExprKind::CompoundAssign { lhs, rhs, .. } => {
                self.consume(rhs)?;
                self.borrow(lhs, true)
            }
            ExprKind::Assign { lhs, rhs } => {
                self.consume(rhs)?;
                self.assign(lhs)
            }
            ExprKind::Cast { expr, .. } | ExprKind::Try(expr) => self.consume(expr),
            ExprKind::Call { callee, args } => {
                self.callee(callee)?;
                let values = self.out.values_of(callee, args);
                values.into_iter().try_for_each(|e| self.consume(e))
            }
            ExprKind::MethodCall(m) => {
                self.receiver(key, &m.receiver)?;
                self.all(&m.args)
            }
            // `fut.await`; the other fields are places.
            ExprKind::Field { base, .. } => self.consume(base),
            ExprKind::Index { .. } => Ok(()),
            ExprKind::Tuple(es) | ExprKind::Array(es) => self.all(es),
            ExprKind::ArrayRepeat { value, .. } => self.consume(value),
            ExprKind::StructLit(s) => self.struct_literal(e, s),
            ExprKind::Closure { is_move, body, .. } => {
                self.closure(key, *is_move, |s| s.consume(body))
            }
            ExprKind::Async(a) => self.closure(key, a.is_move, |s| {
                if a.capture_all_locals {
                    s.capture_params();
                }
                s.block(&a.body)
            }),
            ExprKind::Range { start, end, .. } => {
                let mut ends = [start, end].into_iter().flatten();
                ends.try_for_each(|e| self.consume(e))
            }
            ExprKind::TryBlock(t) => self.block(&t.body),
            ExprKind::FormatPrint(f) => self.borrow_all(&f.args),
            ExprKind::FormatWrite(f) => {
                match self.out.callees.contains_key(&key) {
                    true => self.receiver(key, &f.target)?,
                    false => self.borrow(&f.target, true)?,
                }
                self.borrow_all(&f.args)
            }
            ExprKind::Panic(p) => self.borrow_all(&p.args),
            ExprKind::AssertEq(a) => {
                self.borrow(&a.lhs, false)?;
                self.borrow(&a.rhs, false)
            }
            ExprKind::NakedAsm(a) => self.asm(&a.operands),
            ExprKind::InlineAsm(a) => self.asm(&a.operands),
        }
    }

    fn borrow_all(&mut self, es: &[Expr]) -> Res<()> {
        es.iter().try_for_each(|e| self.borrow(e, false))
    }

    /// Whether an operator with these operands takes their values.
    fn is_builtin_op(&mut self, lhs: &Expr, rhs: &Expr) -> bool {
        let is_scalar = |s: &Self, e: &Expr| {
            matches!(
                s.cx.kind(s.ty(e)),
                TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Float(_) | TyKind::Never
            )
        };
        is_scalar(self, lhs) && is_scalar(self, rhs)
    }

    fn assign(&mut self, lhs: &Expr) -> Res<()> {
        match &lhs.kind {
            ExprKind::Tuple(es) | ExprKind::Array(es) => es
                .iter()
                .filter(|e| !is_rest(e))
                .try_for_each(|e| self.assign(e)),
            ExprKind::Call { args, .. } => {
                let mut args = args.iter().filter(|e| !is_rest(e));
                args.try_for_each(|e| self.assign(e))
            }
            ExprKind::StructLit(s) => s.fields.iter().try_for_each(|(_, e)| self.assign(e)),
            _ => self.borrow(lhs, true),
        }
    }

    /// The callee, which the call takes by the kind of its function trait.
    fn callee(&mut self, callee: &Expr) -> Res<()> {
        let Some(&(derefs, _)) = self.out.calls.get(&expr_key(callee)) else {
            return self.consume(callee);
        };
        let ty = self.ty(callee);
        let called = (0..derefs).fold(ty, |t, _| self.target(t));
        let Answer::Yes(c) = self.cx.callable(called, None, 0) else {
            return self.consume(callee);
        };
        self.calls.push((expr_key(callee), c.kind));
        // A reference to a callable value is used as the value is.
        let (mut target, mut inner) = (called, 0);
        while let TyKind::Ref(_, t) = self.cx.kind(target) {
            (target, inner) = (t, inner + 1);
        }
        let mutable = c.kind == FnKind::FnMut;
        let place = self.place_or_walk(callee, mutable)?;
        let (place, _) = self.derefs(place, ty, derefs + inner, mutable);
        match c.kind {
            FnKind::Fn => self.record(place, Mode::Ref),
            FnKind::FnMut => self.record(place, Mode::Mut),
            FnKind::FnOnce => self.consume_place(place),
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
            // A mutable reference behind other pointers is borrowed from them.
            _ => {
                let target = (0..adjust.derefs).fold(ty, |t, _| self.target(t));
                adjust.derefs > 0 && matches!(self.cx.kind(target), TyKind::Ref(true, _))
            }
        };
        let place = self.place_or_walk(recv, mutable)?;
        let (place, ty) = self.derefs(place, ty, adjust.derefs, mutable);
        match adjust.autoref {
            Autoref::Ref(m) => self.record(place, if m { Mode::Mut } else { Mode::Ref }),
            // A reference that is the receiver itself is reborrowed.
            Autoref::None | Autoref::ConstPtr => match self.cx.kind(ty) {
                TyKind::Ref(m, _) => {
                    let place = place.map(|p| self.deref_step(p));
                    self.record(place, if m { Mode::Mut } else { Mode::Ref });
                }
                _ => self.consume_place(place),
            },
        }
        Ok(())
    }

    fn struct_literal(&mut self, e: &Expr, s: &StructLitExpr) -> Res<()> {
        s.fields.iter().try_for_each(|(_, v)| self.consume(v))?;
        let Some(base) = &s.base else {
            return Ok(());
        };
        let Some(place) = self.place_or_walk(base, false)? else {
            return Ok(());
        };
        let Some(variant) = self.out.variants.get(&expr_key(e)).cloned() else {
            return Ok(());
        };
        let TyKind::Adt(id, args) = self.cx.kind(place.reached) else {
            return Ok(());
        };
        let info = self.cx.sema.adt_info(id)?;
        for (i, f) in info.variants[variant.index as usize]
            .fields
            .iter()
            .enumerate()
        {
            let is_given = |(n, _): &(alloc::string::String, Expr)| {
                self.cx.sema.tys.name(f.name) == n.as_str()
            };
            if s.fields.iter().any(is_given) {
                continue;
            }
            let ty = self.cx.sema.tys.subst(f.ty, &args);
            let ty = self.cx.normalize(ty);
            let part = place.clone().step(Step::Field(i as u32), ty);
            self.consume_place(Some(part));
        }
        Ok(())
    }

    fn asm(&mut self, operands: &[AsmOperandSpec]) -> Res<()> {
        for o in operands {
            match &o.kind {
                AsmOperandKind::In { expr, .. } => self.consume(expr)?,
                AsmOperandKind::Out { expr, .. } => {
                    expr.iter().try_for_each(|e| self.borrow(e, true))?;
                }
                AsmOperandKind::InOut {
                    in_expr, out_expr, ..
                } => {
                    self.consume(in_expr)?;
                    self.borrow(out_expr.as_ref().unwrap_or(in_expr), true)?;
                }
                AsmOperandKind::Label(b) => self.block(b)?,
                AsmOperandKind::Const(_) | AsmOperandKind::Sym(_) => {}
            }
        }
        Ok(())
    }

    /// The body of an `async fn` owns all parameters of the function.
    fn capture_params(&mut self) {
        let Some(open) = self.open.last() else {
            return;
        };
        let first = self.out.closures[&open.id].locals.start;
        for i in 0..first {
            let place = Place::new(LocalId(i), self.out.locals[i as usize].ty);
            self.record(Some(place), Mode::Value);
        }
    }

    fn closure(
        &mut self,
        key: Key,
        is_move: bool,
        body: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<()> {
        let Some(&id) = self.out.nested.get(&key) else {
            return Ok(());
        };
        self.open.push(Open {
            id,
            is_move,
            uses: Vec::new(),
            kind: FnKind::Fn,
        });
        body(self)?;
        let Some(open) = self.open.pop() else {
            return Ok(());
        };
        let info = &self.out.closures[&id];
        let captures: Rc<[Capture]> = shortest(open.uses).into();
        let def = ClosureDef {
            params: info.params.clone(),
            ret: info.ret,
            kind: info.kind.unwrap_or(open.kind),
            captures: Rc::clone(&captures),
            owner: self.owner,
        };
        self.cx.sema.defs.closures.insert(id, Rc::new(def));
        // Making the closure uses the captured places in the enclosing body.
        for c in captures.iter() {
            match c.mode {
                Mode::Value => self.consume_place(Some(c.place.clone())),
                mode => self.record(Some(c.place.clone()), mode),
            }
        }
        Ok(())
    }
}

/// Whether `pat` borrows mutably from a value, which it reaches through mutable references if
/// `through_mut` is set.
pub(crate) fn binds_mut(pat: &Pat, through_mut: bool) -> bool {
    pat.any(&mut |p| match &p.kind {
        PatKind::Ident { is_mut, by_ref, .. } => *by_ref && *is_mut || through_mut,
        _ => false,
    })
}

/// The fields that the patterns of a tuple or tuple struct with `len` fields match.
pub(crate) fn positions(
    pats: &[Pat],
    rest: Option<usize>,
    len: usize,
) -> impl Iterator<Item = (usize, &Pat)> {
    let skipped = len.saturating_sub(pats.len());
    pats.iter().enumerate().map(move |(i, p)| match rest {
        Some(r) if i >= r => (i + skipped, p),
        _ => (i, p),
    })
}

/// The places among `uses` that are not part of another one, each with the strongest use of it
/// and its parts. The captures of a variable are in the order of its fields.
fn shortest(uses: Vec<Capture>) -> Vec<Capture> {
    let mut out: Vec<Capture> = Vec::new();
    for mut new in uses {
        let is_prefix = |a: &Place, b: &Place| {
            a.local == b.local && b.steps.starts_with(&a.steps) && a.steps.len() <= b.steps.len()
        };
        if let Some(c) = out.iter_mut().find(|c| is_prefix(&c.place, &new.place)) {
            c.mode = c.mode.max(new.mode);
            continue;
        }
        let mut at = None;
        let mut i = 0;
        while i < out.len() {
            if is_prefix(&new.place, &out[i].place) {
                new.mode = new.mode.max(out[i].mode);
                at.get_or_insert(i);
                out.remove(i);
            } else {
                i += 1;
            }
        }
        let of_local = |c: &Capture| c.place.local == new.place.local;
        let at = at
            .or_else(|| out.iter().rposition(of_local).map(|i| i + 1))
            .unwrap_or(out.len());
        out.insert(at, new);
    }
    let mut i = 0;
    while i < out.len() {
        let local = out[i].place.local;
        let end = i + out[i..]
            .iter()
            .take_while(|c| c.place.local == local)
            .count();
        out[i..end].sort_by(|a, b| a.place.steps.cmp(&b.place.steps));
        i = end;
    }
    out
}
