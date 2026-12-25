//! Makes the drops of a function explicit. What has to be dropped is in a variable or in a
//! temporary, which is dropped at the end of its scope and on each way out of the scope, unless
//! the value was moved away.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::moves::{Moved, Moves, Path, Step, boxed, moved_parts, path};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::sema::lower::{
    binding, block, cast, hir, let_local, local, pat, stmt, unary, unit,
};
use crate::rust::sema::typeck::capture::Step as Part;
use crate::rust::span::Span;
use crate::rust::types::*;

type Res<T> = Result<T, RustError>;

/// A variable that has to be dropped, or a part of it.
#[derive(Debug, Clone)]
struct Value {
    ty: TypeId,
    /// The variable that is true while the value is there. A part without one is there with
    /// the whole, and a variable without one as long as its scope lasts.
    flag: Option<LocalId>,
    /// The parts that are moved separately.
    parts: Vec<(Step, Value)>,
}

impl Value {
    fn at(&self, steps: &[Step]) -> Option<&Value> {
        match steps.split_first() {
            None => Some(self),
            Some((first, rest)) => self.part(*first)?.at(rest),
        }
    }

    fn part(&self, step: Step) -> Option<&Value> {
        let mut parts = self.parts.iter();
        parts.find(|(s, _)| *s == step).map(|(_, v)| v)
    }

    fn flags(&self, out: &mut Vec<LocalId>) {
        out.extend(self.flag);
        self.parts.iter().for_each(|(_, v)| v.flags(out));
    }
}

enum Kind {
    /// The variables of a function or of a block, with the label for jumps out of the block.
    Block(Option<u32>),
    Temporaries,
    /// The operands of an expression that are evaluated so far. The first `bound` have to be
    /// in variables when the last one is evaluated.
    Operands {
        bound: usize,
    },
}

#[derive(Clone, Copy)]
enum Item {
    Variable(LocalId),
    /// The value of an operand, and the variable that holds it if a way out drops it.
    Operand(TypeId, Option<LocalId>),
}

struct Scope {
    kind: Kind,
    /// How many branches and loops are around it.
    depth: u32,
    /// In the order in which they came to life.
    items: Vec<Item>,
    /// The variables to declare at its beginning, and those that are false there.
    declared: Vec<LocalId>,
    flags: Vec<LocalId>,
}

struct Drops<'a> {
    sema: &'a mut Sema,
    locals: Vec<HirLocal>,
    /// The places where a coroutine waits.
    awaits: Option<Vec<HirAwaitPoint>>,
    moved: HashMap<LocalId, Moved>,
    values: HashMap<LocalId, Value>,
    scopes: Vec<Scope>,
    /// The scope for the variables of the `let` around the expression.
    extended: usize,
    depth: u32,
}

impl Sema {
    /// Makes the drops of the function explicit, and lists the places where a coroutine waits.
    pub(crate) fn add_drops(&mut self, f: &mut HirFn) -> Res<()> {
        let body = core::mem::replace(&mut f.body, HirBlock::empty(f.span));
        let moved = Moves::of(self, &body);
        // The captures of a coroutine are dropped in the order of the fields.
        let own: Vec<LocalId> = match &f.async_meta {
            Some(meta) => meta.capture_locals.iter().rev().map(|c| c.0).collect(),
            None => f.params.iter().map(|p| p.0).collect(),
        };
        let mut drops = Drops {
            sema: self,
            locals: core::mem::take(&mut f.locals),
            awaits: f.async_meta.is_some().then(Vec::new),
            moved,
            values: HashMap::default(),
            scopes: Vec::new(),
            extended: 0,
            depth: 0,
        };
        let mut unresumed = Vec::new();
        for &id in own.iter().rev() {
            let place = drops.variable(id);
            unresumed.extend(drops.drop_call(place)?);
        }
        drops.push(Kind::Block(None));
        let mut first = Vec::new();
        for id in own {
            drops.register(id, 0, true, &mut first)?;
        }
        let ty = body.ty;
        let value = drops.ended(block_expr(body, None))?;
        let value = drops.close(first, value)?;
        f.body = into_block(value, ty);
        f.locals = drops.locals;
        if let (Some(meta), Some(awaits)) = (&mut f.async_meta, drops.awaits) {
            meta.await_points = awaits;
            meta.unresumed.stmts = unresumed;
        }
        Ok(())
    }
}

/// What an expression does with a place.
#[derive(Default)]
struct Use {
    moved: Moved,
    /// A reference to it or to a part of it can be left afterwards.
    is_borrowed: bool,
}

impl Use {
    fn by_value(moved: Moved) -> Self {
        let is_borrowed = false;
        Self { moved, is_borrowed }
    }

    fn borrowed() -> Self {
        let (moved, is_borrowed) = (Moved::default(), true);
        Self { moved, is_borrowed }
    }

    /// The use by patterns, which move `moved` out of the place.
    fn of(pats: &[&HirPat], moved: Moved) -> Self {
        let is_borrowed = pats.iter().any(|p| p.borrows());
        Self { moved, is_borrowed }
    }

    /// The use of the value whose part at `step` this is.
    fn within(self, step: Step) -> Self {
        let moved = self.moved.within(step);
        Self { moved, ..self }
    }

    /// The use of a value from whose part nothing moves.
    fn of_part(self) -> Self {
        let moved = Moved::default();
        Self { moved, ..self }
    }
}

/// The value after the statements, or alone if there are none.
fn after(stmts: Vec<HirStmt>, value: HirExpr) -> HirExpr {
    match stmts.is_empty() {
        true => value,
        false => block(stmts, value),
    }
}

/// The value `value`, after which `last` runs.
fn then(value: HirExpr, last: Vec<HirStmt>) -> HirExpr {
    let (ty, span) = (value.ty, value.span);
    let last = HirBlock {
        stmts: last,
        ..HirBlock::empty(span)
    };
    hir(
        HirExprKind::Then(Box::new(HirThen { value, last })),
        ty,
        span,
    )
}

fn block_expr(b: HirBlock, label_id: Option<u32>) -> HirExpr {
    let (ty, span) = (b.ty, b.span);
    let block = Box::new(b);
    hir(HirExprKind::Block { label_id, block }, ty, span)
}

fn into_block(e: HirExpr, ty: TypeId) -> HirBlock {
    let span = e.span;
    match e.kind {
        HirExprKind::Block {
            label_id: None,
            block,
        } => *block,
        kind => HirBlock {
            stmts: Vec::new(),
            tail: Some(Box::new(HirExpr { kind, ..e })),
            ty,
            span,
        },
    }
}

fn truth(b: bool) -> HirExpr {
    hir(HirExprKind::BoolLit(b), TY_BOOL, Span::DUMMY)
}

fn assign(lhs: HirExpr, rhs: HirExpr) -> HirStmt {
    let span = rhs.span;
    let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
    stmt(hir(HirExprKind::Assign { lhs, rhs }, TY_UNIT, span))
}

/// `if cond { stmts }`.
fn when(cond: HirExpr, stmts: Vec<HirStmt>) -> HirStmt {
    let span = cond.span;
    let then_blk = Box::new(HirBlock {
        stmts,
        ..HirBlock::empty(span)
    });
    let kind = HirExprKind::If {
        cond: Box::new(cond),
        then_blk,
        else_expr: None,
    };
    stmt(hir(kind, TY_UNIT, span))
}

fn declaration(id: LocalId, ty: TypeId) -> HirStmt {
    HirStmt::Let {
        pat: Box::new(binding(id, false, ty, Span::DUMMY)),
        init: None,
        span: Span::DUMMY,
    }
}

/// Whether `&&` and `||` alone make up the outermost part of `e`.
fn is_lazy(e: &HirExpr) -> bool {
    let is = |op: &BinOpKind| matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr);
    matches!(&e.kind, HirExprKind::Binary { op, .. } if is(op))
}

/// Whether the condition `e` has patterns.
fn has_patterns(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Let(_) => true,
        HirExprKind::Binary {
            op: BinOpKind::LogAnd,
            lhs,
            rhs,
        } => has_patterns(lhs) || has_patterns(rhs),
        _ => false,
    }
}

/// Whether the value does not depend on when the expression is evaluated.
fn is_constant(e: &HirExpr) -> bool {
    matches!(
        e.kind,
        HirExprKind::Unit
            | HirExprKind::IntLit(_)
            | HirExprKind::FloatLit(_)
            | HirExprKind::BoolLit(_)
            | HirExprKind::CharLit(_)
            | HirExprKind::SizeOf(_)
            | HirExprKind::AlignOf(_)
            | HirExprKind::StrLit(_)
            | HirExprKind::ByteStrLit(_)
            | HirExprKind::FnRef(_)
            | HirExprKind::ExternFnRef(_)
    )
}

/// The variables that `p` declares.
fn names(p: &HirPat) -> Vec<LocalId> {
    let mut ids: Vec<LocalId> = Vec::new();
    p.walk(&mut |p| {
        let id = match &p.kind {
            HirPatKind::Binding { local, .. } => Some(*local),
            HirPatKind::Slice(s) => s.rest_binding,
            _ => None,
        };
        ids.extend(id.filter(|id| !ids.contains(id)));
    });
    ids
}

/// The values that lead to the place `e`, in the order of their evaluation.
fn place_operands<'e>(sema: &Sema, e: &'e mut HirExpr, out: &mut Vec<&'e mut HirExpr>) {
    let in_box = boxed(sema, e).is_some();
    match &mut e.kind {
        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
            place_operands(sema, base, out);
        }
        HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr,
        } => match (in_box, &mut **expr) {
            (
                true,
                HirExpr {
                    kind: HirExprKind::Field { base, .. },
                    ..
                },
            ) => place_operands(sema, base, out),
            (_, expr) => out.push(expr),
        },
        HirExprKind::Index { base, index } => {
            match is_pointer(sema, base.ty) {
                true => out.push(base),
                false => place_operands(sema, base, out),
            }
            out.push(index);
        }
        _ => {}
    }
}

/// Whether the place can have a lower alignment than its type.
fn is_packed(types: &TypeTable, place: &HirExpr) -> bool {
    match &place.kind {
        HirExprKind::Field { base, .. } => {
            types.packed_align(base.ty).is_some() || is_packed(types, base)
        }
        _ => false,
    }
}

fn is_pointer(sema: &Sema, ty: TypeId) -> bool {
    let kind = sema.types.get(ty);
    matches!(kind, TypeKind::Ref { .. } | TypeKind::Ptr { .. })
}

impl Drops<'_> {
    fn needs_drop(&mut self, ty: TypeId) -> bool {
        self.sema.type_needs_drop(ty)
    }

    fn temp(&mut self, name: &'static str, ty: TypeId, span: Span) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name: LocalName::temp(name),
            ty,
            is_mut: true,
            is_param: false,
            lives: Lives::Block,
            span,
        });
        id
    }

    fn variable(&self, id: LocalId) -> HirExpr {
        local(id, self.locals[id.0 as usize].ty, Span::DUMMY)
    }

    // Scopes

    fn push(&mut self, kind: Kind) -> usize {
        self.scopes.push(Scope {
            kind,
            depth: self.depth,
            items: Vec::new(),
            declared: Vec::new(),
            flags: Vec::new(),
        });
        self.scopes.len() - 1
    }

    /// The innermost scope of temporaries.
    fn temporaries(&self) -> usize {
        let is_it = |s: &Scope| matches!(s.kind, Kind::Temporaries);
        self.scopes.iter().rposition(is_it).unwrap_or(0)
    }

    /// The declarations at the beginning of the scope `at`.
    fn declarations(&mut self, at: usize) -> Vec<HirStmt> {
        let scope = &mut self.scopes[at];
        let declared = core::mem::take(&mut scope.declared);
        let flags = core::mem::take(&mut scope.flags);
        let mut out = Vec::with_capacity(declared.len() + flags.len());
        for id in declared {
            out.push(declaration(id, self.locals[id.0 as usize].ty));
        }
        out.extend(flags.into_iter().map(|id| let_local(id, truth(false))));
        out
    }

    /// Ends the innermost scope, in which `first` and then `value` are evaluated.
    fn close(&mut self, first: Vec<HirStmt>, value: HirExpr) -> Res<HirExpr> {
        let at = self.scopes.len() - 1;
        let mut last = Vec::new();
        self.drop_items(at, &mut last)?;
        let mut stmts = self.declarations(at);
        stmts.extend(first);
        self.scopes.pop();
        Ok(self.between(stmts, value, last))
    }

    /// Ends the innermost scope after `out`, a statement that gives values to `ids`. What it
    /// declares for itself ends with it.
    fn close_after(&mut self, ids: &[LocalId], out: &mut Vec<HirStmt>) -> Res<()> {
        let at = self.scopes.len() - 1;
        let is_left = |s: &HirStmt| matches!(s, HirStmt::Expr { expr, .. } if expr.ty == TY_NEVER);
        let is_left = out.last().is_some_and(is_left);
        if !is_left {
            self.drop_items(at, out)?;
        }
        let mut stmts = self.declarations(at);
        self.scopes.pop();
        if stmts.is_empty() {
            return Ok(());
        }
        stmts.append(out);
        let ty = if is_left { TY_NEVER } else { TY_UNIT };
        let (tail, span) = (None, Span::DUMMY);
        let names = ids
            .iter()
            .map(|id| declaration(*id, self.locals[id.0 as usize].ty));
        out.extend(names);
        out.push(stmt(block_expr(
            HirBlock {
                stmts,
                tail,
                ty,
                span,
            },
            None,
        )));
        Ok(())
    }

    fn between(&mut self, first: Vec<HirStmt>, value: HirExpr, last: Vec<HirStmt>) -> HirExpr {
        if last.is_empty() {
            return after(first, value);
        }
        let (ty, span) = (value.ty, value.span);
        block_expr(self.block_of(first, Some(value), last, ty, span), None)
    }

    /// The block of `stmts` and `tail` with the drops `last` at the end.
    fn block_of(
        &self,
        mut stmts: Vec<HirStmt>,
        tail: Option<HirExpr>,
        last: Vec<HirStmt>,
        ty: TypeId,
        span: Span,
    ) -> HirBlock {
        let tail = match tail {
            Some(e) if last.is_empty() || e.ty == TY_NEVER => Some(e),
            Some(e) if e.ty == TY_UNIT => {
                stmts.push(stmt(e));
                stmts.extend(last);
                None
            }
            Some(e) => Some(then(e, last)),
            None if ty == TY_NEVER => None,
            None => {
                stmts.extend(last);
                None
            }
        };
        HirBlock {
            stmts,
            tail: tail.map(Box::new),
            ty,
            span,
        }
    }

    // Variables

    /// Puts the variable `id` into a scope, at whose end it is dropped. `is_there` if it has a
    /// value from here on.
    fn register(
        &mut self,
        id: LocalId,
        scope: usize,
        is_there: bool,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let ty = self.locals[id.0 as usize].ty;
        let mut moved = self.moved.remove(&id).unwrap_or_default();
        if !self.needs_drop(ty) {
            return Ok(());
        }
        moved.whole |= self.depth > self.scopes[scope].depth;
        let value = self.tracked(ty, moved, scope)?;
        self.values.insert(id, value);
        if is_there {
            self.mark(&(id, Vec::new()), true, out);
        }
        self.scopes[scope].items.push(Item::Variable(id));
        Ok(())
    }

    fn tracked(&mut self, ty: TypeId, moved: Moved, scope: usize) -> Res<Value> {
        let flag = moved.whole.then(|| {
            let id = self.temp("live", TY_BOOL, Span::DUMMY);
            self.scopes[scope].flags.push(id);
            id
        });
        let mut parts = Vec::with_capacity(moved.parts.len());
        for (step, moved) in moved.parts {
            if let Some(ty) = self.part_ty(ty, step) {
                parts.push((step, self.tracked(ty, moved, scope)?));
            }
        }
        Ok(Value { ty, flag, parts })
    }

    fn part_ty(&self, ty: TypeId, step: Step) -> Option<TypeId> {
        if step == Step::Boxed {
            return self.sema.box_inner_ty(ty);
        }
        match (self.sema.types.get(ty), step) {
            (TypeKind::Struct(s), Step::Field(i)) => s.fields.get(i).map(|f| f.ty),
            (TypeKind::Tuple(t), Step::Field(i)) => t.elems.get(i).copied(),
            (TypeKind::Enum(e), Step::Payload(v, i)) => {
                let fields = e.variants.get(v).map(|v| &v.fields)?;
                fields.get(i).map(|f| f.ty)
            }
            (TypeKind::Array { elem, .. }, Step::Element(_)) => Some(*elem),
            _ => None,
        }
    }

    /// Notes that a part of a variable is there from here on, or that it is moved away.
    fn mark(&self, (id, steps): &Path, is_there: bool, out: &mut Vec<HirStmt>) {
        let Some(part) = self.values.get(id).and_then(|v| v.at(steps)) else {
            return;
        };
        let mut flags = Vec::new();
        part.flags(&mut flags);
        for flag in flags {
            out.push(assign(self.variable(flag), truth(is_there)));
        }
    }

    /// Puts `v` into a temporary of a scope and returns the place.
    fn temporary(
        &mut self,
        v: HirExpr,
        scope: usize,
        moved: Moved,
        out: &mut Vec<HirStmt>,
    ) -> Res<HirExpr> {
        let (ty, span) = (v.ty, v.span);
        let id = self.temp("temporary", ty, span);
        self.scopes[scope].declared.push(id);
        out.push(let_local(id, v));
        self.moved.insert(id, moved);
        self.register(id, scope, true, out)?;
        Ok(local(id, ty, span))
    }

    /// Puts the variables of `p` into a scope.
    fn register_names(&mut self, p: &HirPat, scope: usize, out: &mut Vec<HirStmt>) -> Res<()> {
        let mut ids = names(p).into_iter();
        ids.try_for_each(|id| self.register(id, scope, true, out))
    }

    /// What `pats` move out of a value that they take apart.
    fn moves_of(&mut self, pats: &[&HirPat]) -> Moved {
        let mut moved = Moved::default();
        for p in pats {
            moved_parts(self.sema, p, &mut Vec::new(), &mut |steps| {
                moved.at(steps).whole = true;
            });
        }
        moved
    }

    /// Notes what `p`, which has matched, moved out of `place`, a part `of` a variable.
    fn take_parts(
        &mut self,
        p: &HirPat,
        place: &HirExpr,
        of: &Option<Path>,
        out: &mut Vec<HirStmt>,
    ) {
        let Some((id, steps)) = of.as_ref().filter(|(id, _)| self.values.contains_key(id)) else {
            return;
        };
        let mut ways: Vec<(HirPat, Vec<HirStmt>)> = Vec::new();
        for p in p.alternatives() {
            let (mut found, mut steps) = (Vec::new(), steps.clone());
            moved_parts(self.sema, &p, &mut steps, &mut |s| found.push(s.to_vec()));
            let mut marks = Vec::new();
            for steps in found {
                self.mark(&(*id, steps), false, &mut marks);
            }
            ways.push((p, marks));
        }
        let first = ways[0].1.len();
        if ways.len() == 1 || ways.iter().all(|(_, marks)| marks.is_empty() && first == 0) {
            out.extend(ways.into_iter().flat_map(|(_, marks)| marks));
            return;
        }
        // The value itself tells which alternative it was.
        let of = |(p, stmts): (HirPat, Vec<HirStmt>)| HirMatchArm {
            pat: p.without_names(),
            guard: None,
            body: block(stmts, unit(Span::DUMMY)),
            span: Span::DUMMY,
        };
        let kind = HirExprKind::Match(Box::new(HirMatch {
            scrutinee: Box::new(place.clone()),
            arms: ways.into_iter().map(of).collect(),
            drop_before_else: false,
        }));
        out.push(stmt(hir(kind, TY_UNIT, Span::DUMMY)));
    }

    // Drops

    fn drop_items(&mut self, scope: usize, out: &mut Vec<HirStmt>) -> Res<()> {
        for i in (0..self.scopes[scope].items.len()).rev() {
            let item = self.scopes[scope].items[i];
            match item {
                Item::Variable(id) => {
                    let value = self.values[&id].clone();
                    let place = self.variable(id);
                    self.drop_value(&value, place, out)?;
                }
                Item::Operand(ty, held) if self.needs_drop(ty) => {
                    let id = held.unwrap_or_else(|| self.temp("operand", ty, Span::DUMMY));
                    self.scopes[scope].items[i] = Item::Operand(ty, Some(id));
                    let place = self.variable(id);
                    out.extend(self.drop_call(place)?);
                }
                Item::Operand(..) => {}
            }
        }
        Ok(())
    }

    /// The drops on a way out of the scopes from `to` on. A coroutine that `waits` comes back.
    fn leave(&mut self, to: usize, waits: bool) -> Res<Vec<HirStmt>> {
        let mut out = Vec::new();
        for at in (to..self.scopes.len()).rev() {
            self.drop_items(at, &mut out)?;
            let scope = &mut self.scopes[at];
            let holds = |i: &Item| matches!(i, Item::Operand(_, Some(_)));
            let needed = match waits {
                true => scope.items.len() + 1,
                false if scope.items.iter().any(holds) => scope.items.len(),
                false => 0,
            };
            if let Kind::Operands { bound } = &mut scope.kind {
                *bound = needed.max(*bound);
            }
        }
        Ok(out)
    }

    /// The call that drops the value in `place`, if its type needs it.
    fn drop_call(&mut self, place: HirExpr) -> Res<Option<HirStmt>> {
        let Some(callee) = self.sema.get_or_create_drop_glue(place.ty, place.span)? else {
            return Ok(None);
        };
        let ptr = self.pointer_to(place);
        let args = alloc::vec![ptr];
        let kind = HirExprKind::CallDirect { callee, args };
        Ok(Some(stmt(hir(kind, TY_UNIT, Span::DUMMY))))
    }

    fn pointer_to(&mut self, place: HirExpr) -> HirExpr {
        let ty = self.sema.types.intern_ptr(true, place.ty);
        match place.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => match expr.ty == ty {
                true => *expr,
                false => cast(*expr, ty),
            },
            kind => unary(UnaryOp::RawAddrOfMut, HirExpr { kind, ..place }, ty),
        }
    }

    /// Drops what is left of the value `v` in `place`.
    fn drop_value(&mut self, v: &Value, place: HirExpr, out: &mut Vec<HirStmt>) -> Res<()> {
        let mut own = Vec::new();
        if v.parts.is_empty() {
            own.extend(self.drop_call(place)?);
        } else {
            self.drop_parts(v, place, &mut own)?;
        }
        match v.flag {
            Some(flag) if !own.is_empty() => out.push(when(self.variable(flag), own)),
            _ => out.append(&mut own),
        }
        Ok(())
    }

    fn drop_part(
        &mut self,
        v: &Value,
        step: Step,
        place: HirExpr,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        match v.part(step) {
            Some(part) => self.drop_value(part, place, out),
            None => {
                out.extend(self.drop_call(place)?);
                Ok(())
            }
        }
    }

    fn drop_parts(&mut self, v: &Value, place: HirExpr, out: &mut Vec<HirStmt>) -> Res<()> {
        let span = place.span;
        if self.sema.box_inner_ty(v.ty).is_some() {
            let step = Part::Deref;
            let target = self.sema.part_of(place.clone(), step)?;
            self.drop_part(v, Step::Boxed, target, out)?;
            out.extend(self.free(place));
            return Ok(());
        }
        let kind = self.sema.types.get(v.ty).clone();
        match kind {
            TypeKind::Struct(_) | TypeKind::Tuple(_) => {
                for i in 0.. {
                    let Some(ty) = self.part_ty(v.ty, Step::Field(i)) else {
                        break;
                    };
                    if self.needs_drop(ty) {
                        let step = Part::Field(i as u32);
                        let field = self.sema.part_of(place.clone(), step)?;
                        self.drop_part(v, Step::Field(i), field, out)?;
                    }
                }
            }
            TypeKind::Enum(e) => {
                let mut arms = Vec::new();
                for (index, variant) in e.variants.iter().enumerate() {
                    let is_split =
                        |(s, _): &(Step, Value)| matches!(s, Step::Payload(of, _) if *of == index);
                    if !v.parts.iter().any(is_split) {
                        continue;
                    }
                    let (mut fields, mut stmts) = (Vec::new(), Vec::new());
                    for (i, f) in variant.fields.iter().enumerate() {
                        if !self.needs_drop(f.ty) {
                            continue;
                        }
                        let ty = self.sema.types.intern_ref(true, f.ty);
                        let id = self.temp("part", ty, span);
                        fields.push((i, binding(id, true, f.ty, span)));
                        let field = unary(UnaryOp::Deref, local(id, ty, span), f.ty);
                        self.drop_part(v, Step::Payload(index, i), field, &mut stmts)?;
                    }
                    let kind = HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                        variant_idx: index,
                        fields,
                    }));
                    arms.push((pat(kind, v.ty, span), stmts));
                }
                if arms.len() < e.variants.len() {
                    let rest = self.drop_call(place.clone())?;
                    let any = pat(HirPatKind::Wildcard, v.ty, span);
                    arms.push((any, rest.into_iter().collect()));
                }
                let arm = |(pat, stmts)| HirMatchArm {
                    pat,
                    guard: None,
                    body: block(stmts, unit(span)),
                    span,
                };
                let kind = HirExprKind::Match(Box::new(HirMatch {
                    scrutinee: Box::new(place),
                    arms: arms.into_iter().map(arm).collect(),
                    drop_before_else: false,
                }));
                out.push(stmt(hir(kind, TY_UNIT, span)));
            }
            TypeKind::Array { elem, len } => {
                for i in 0..len {
                    let kind = HirExprKind::Index {
                        base: Box::new(place.clone()),
                        index: Box::new(HirExpr::int(i128::from(i), TY_USIZE, span)),
                    };
                    let at = Step::Element(i as usize);
                    self.drop_part(v, at, hir(kind, elem, span), out)?;
                }
            }
            _ => out.extend(self.drop_call(place)?),
        }
        Ok(())
    }

    /// Frees the memory of the box in `place`, whose value is gone.
    fn free(&mut self, place: HirExpr) -> Option<HirStmt> {
        let inner = self.sema.box_inner_ty(place.ty)?;
        if self.sema.types.size_of(inner) == 0 {
            return None;
        }
        let callee = self.sema.resolve_core_alloc_free()?;
        let bytes = self.sema.types.intern_ptr(true, TY_U8);
        let target = self.sema.part_of(place, Part::Deref);
        let ptr = cast(self.pointer_to(target.ok()?), bytes);
        let ptr = self.sema.adjust_free_ptr_expr(ptr, inner, Span::DUMMY);
        let args = alloc::vec![ptr];
        let kind = HirExprKind::CallExtern { callee, args };
        Some(stmt(hir(kind, TY_UNIT, Span::DUMMY)))
    }

    // Statements

    fn block(&mut self, b: HirBlock, label: Option<u32>) -> Res<HirBlock> {
        let HirBlock {
            stmts,
            tail,
            ty,
            span,
        } = b;
        let at = self.push(Kind::Block(label));
        let mut out = Vec::with_capacity(stmts.len());
        for s in stmts {
            self.statement(s, &mut out)?;
        }
        let tail = match tail {
            Some(e) => Some(self.value(*e)?),
            None => None,
        };
        out.append(&mut self.declarations(at));
        let mut last = Vec::new();
        self.drop_items(at, &mut last)?;
        self.scopes.pop();
        Ok(self.block_of(out, tail, last, ty, span))
    }

    /// A statement of a block, before which the block declares what the statement needs.
    fn statement(&mut self, s: HirStmt, out: &mut Vec<HirStmt>) -> Res<()> {
        let at = self.scopes.len() - 1;
        let mut own = Vec::new();
        self.statement_in(s, &mut own)?;
        out.append(&mut self.declarations(at));
        out.append(&mut own);
        Ok(())
    }

    fn statement_in(&mut self, s: HirStmt, out: &mut Vec<HirStmt>) -> Res<()> {
        let at = self.scopes.len() - 1;
        let mut own = Vec::new();
        match s {
            HirStmt::Expr { expr, .. } => {
                let scope = self.push(Kind::Temporaries);
                let v = self.value(expr)?;
                match self.needs_drop(v.ty) {
                    true => {
                        self.temporary(v, scope, Moved::default(), &mut own)?;
                    }
                    false => own.push(stmt(v)),
                }
                self.close_after(&[], &mut own)?;
            }
            HirStmt::Let {
                pat,
                init: None,
                span,
            } => {
                let ids = names(&pat);
                let init = None;
                own.push(HirStmt::Let { pat, init, span });
                for id in ids {
                    self.register(id, at, false, &mut own)?;
                }
            }
            HirStmt::Let {
                pat,
                init: Some(e),
                span,
            } => self.declare(*pat, *e, None, span, &mut own)?,
            HirStmt::LetElse(l) => {
                let HirLetElse {
                    pat,
                    init,
                    otherwise,
                    span,
                } = *l;
                self.declare(pat, init, Some(otherwise), span, &mut own)?;
            }
        }
        out.append(&mut own);
        Ok(())
    }

    /// `let p = init;`, or with `otherwise` after `else`.
    fn declare(
        &mut self,
        p: HirPat,
        init: HirExpr,
        otherwise: Option<HirBlock>,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        let here = self.scopes.len() - 1;
        let ids = names(&p);
        let lives = ids.first().map(|id| self.locals[id.0 as usize].lives);
        let scope = match lives.unwrap_or_default() {
            Lives::Block => here,
            Lives::Statement => self.temporaries(),
            Lives::Extended => self.extended,
        };
        let is_ordinary = matches!(lives.unwrap_or_default(), Lives::Block);
        if is_ordinary {
            self.push(Kind::Temporaries);
        }
        if scope != here {
            self.scopes[scope].declared.extend(&ids);
        }
        let outer = core::mem::replace(&mut self.extended, scope);
        let is_name = matches!(
            p.kind,
            HirPatKind::Binding {
                by_ref: false,
                subpat: None,
                ..
            }
        );
        if is_name && otherwise.is_none() {
            let v = self.value(init)?;
            out.push(let_local(ids[0], v));
            self.extended = outer;
        } else {
            let use_ = Use::of(&[&p], self.moves_of(&[&p]));
            let place = self.place(init, use_, out)?;
            self.extended = outer;
            let mut after = Vec::new();
            let of = path(self.sema, &place);
            self.take_parts(&p, &place, &of, &mut after);
            out.push(match otherwise {
                None => HirStmt::Let {
                    pat: Box::new(p.clone()),
                    init: Some(Box::new(place)),
                    span,
                },
                Some(b) => HirStmt::LetElse(Box::new(HirLetElse {
                    pat: p.clone(),
                    init: place,
                    otherwise: self.otherwise(b)?,
                    span,
                })),
            });
            out.append(&mut after);
        }
        self.register_names(&p, scope, out)?;
        if is_ordinary {
            self.close_after(&ids, out)?;
        }
        Ok(())
    }

    /// The block after `else`, before which the temporaries of the statement are dropped.
    fn otherwise(&mut self, b: HirBlock) -> Res<HirBlock> {
        let mut stmts = Vec::new();
        let at = self.scopes.len() - 1;
        self.drop_items(at, &mut stmts)?;
        let temporaries = self.scopes.pop();
        let span = b.span;
        self.depth += 1;
        let left = self.ended(block_expr(b, None))?;
        self.depth -= 1;
        self.scopes.extend(temporaries);
        stmts.push(stmt(left));
        Ok(HirBlock {
            stmts,
            tail: None,
            ty: TY_NEVER,
            span,
        })
    }

    // Expressions

    /// The value of `e`, with which its temporaries end.
    fn ended(&mut self, e: HirExpr) -> Res<HirExpr> {
        self.push(Kind::Temporaries);
        let v = self.value(e)?;
        self.close(Vec::new(), v)
    }

    /// Evaluates operands one after the other. What was evaluated before one that leaves the
    /// expression or waits is in variables by then.
    fn operands(&mut self, slots: Vec<&mut HirExpr>, out: &mut Vec<HirStmt>) -> Res<()> {
        let at = self.push(Kind::Operands { bound: 0 });
        let mut done = Vec::with_capacity(slots.len());
        for slot in slots {
            let span = slot.span;
            let v = self.value(core::mem::replace(slot, unit(span)))?;
            self.scopes[at].items.push(Item::Operand(v.ty, None));
            *slot = v;
            done.push(slot);
        }
        let Some(scope) = self.scopes.pop() else {
            return Ok(());
        };
        let Kind::Operands { bound } = scope.kind else {
            return Ok(());
        };
        for (slot, item) in done.into_iter().zip(scope.items).take(bound) {
            let Item::Operand(ty, held) = item else {
                continue;
            };
            if is_constant(slot) {
                continue;
            }
            let span = slot.span;
            let id = held.unwrap_or_else(|| self.temp("operand", ty, span));
            let operand = self.used_up(local(id, ty, span));
            let v = core::mem::replace(slot, operand);
            out.push(let_local(id, v));
        }
        Ok(())
    }

    /// The place `e`, in which a value becomes a temporary.
    fn place(&mut self, mut e: HirExpr, use_: Use, out: &mut Vec<HirStmt>) -> Res<HirExpr> {
        self.root(&mut e, use_, out)?;
        let mut slots = Vec::new();
        place_operands(self.sema, &mut e, &mut slots);
        self.operands(slots, out)?;
        Ok(e)
    }

    /// Puts the value into a temporary of which the place `e` is a part.
    fn root(&mut self, e: &mut HirExpr, use_: Use, out: &mut Vec<HirStmt>) -> Res<()> {
        let in_box = boxed(self.sema, e).is_some();
        match &mut e.kind {
            HirExprKind::Local(_) | HirExprKind::Global(_) => Ok(()),
            HirExprKind::Field { base, field_idx } => {
                let step = Step::field(&self.sema.types, base.ty, *field_idx);
                self.root(base, use_.within(step), out)
            }
            HirExprKind::UnionField { base, .. } => self.root(base, use_.of_part(), out),
            HirExprKind::Index { base, .. } => match is_pointer(self.sema, base.ty) {
                true => Ok(()),
                false => self.root(base, use_.of_part(), out),
            },
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => match &mut expr.kind {
                HirExprKind::Field { base, .. } if in_box => {
                    self.root(base, use_.within(Step::Boxed), out)
                }
                _ => Ok(()),
            },
            _ => {
                let v = core::mem::replace(e, unit(Span::DUMMY));
                *e = self.materialized(v, use_, out)?;
                Ok(())
            }
        }
    }

    fn materialized(&mut self, e: HirExpr, use_: Use, out: &mut Vec<HirStmt>) -> Res<HirExpr> {
        let (e, scope) = match e.kind {
            HirExprKind::Extended(e) => (*e, Some(self.extended)),
            kind => (HirExpr { kind, ..e }, None),
        };
        let v = self.value(e)?;
        let is_kept = use_.is_borrowed || scope.is_some() || self.awaits.is_some();
        if !is_kept && !self.needs_drop(v.ty) {
            // The value only passes through the expression.
            return Ok(match v.is_place() {
                true => block(Vec::new(), v),
                false => v,
            });
        }
        let scope = scope.unwrap_or_else(|| self.temporaries());
        self.temporary(v, scope, use_.moved, out)
    }

    /// The value in the place `e`, which moves out of it unless it is copied.
    fn read(&mut self, e: HirExpr) -> Res<HirExpr> {
        let mut out = Vec::new();
        let is_dropped = self.needs_drop(e.ty);
        let moved = match is_dropped {
            true => Moved::whole(),
            false => Moved::default(),
        };
        let place = self.place(e, Use::by_value(moved), &mut out)?;
        let Some(path) = path(self.sema, &place) else {
            return Ok(after(out, place));
        };
        if is_dropped {
            self.mark(&path, false, &mut out);
        }
        Ok(after(out, self.used_up(place)))
    }

    /// The value in the place, which is marked if that ends the use of its memory. That matters
    /// for values that functions can get by address.
    fn used_up(&mut self, place: HirExpr) -> HirExpr {
        let (ty, span) = (place.ty, place.span);
        let types = &self.sema.types;
        let is_large = types.is_aggregate(ty) && types.size_of(ty) > 8;
        match is_large && !is_packed(types, &place) && !self.sema.is_copy(ty) {
            true => hir(HirExprKind::Move(Box::new(place)), ty, span),
            false => place,
        }
    }

    fn value(&mut self, e: HirExpr) -> Res<HirExpr> {
        use HirExprKind as K;
        if e.is_place() {
            return self.read(e);
        }
        let (ty, span) = (e.ty, e.span);
        let mut out = Vec::new();
        let kind = match e.kind {
            K::Scope(e) => return self.ended(*e),
            K::Extended(e) => return self.value(*e),
            K::Block { label_id, block } => {
                let block = Box::new(self.block(*block, label_id)?);
                K::Block { label_id, block }
            }
            K::Loop { label_id, body } => {
                self.depth += 1;
                let body = Box::new(self.block(*body, Some(label_id))?);
                self.depth -= 1;
                K::Loop { label_id, body }
            }
            K::If {
                cond,
                then_blk,
                else_expr,
            } => return self.if_expr(*cond, *then_blk, else_expr.map(|e| *e), (ty, span)),
            K::Match(m) => return self.match_expr(*m, ty, span),
            K::Let(_) => {
                return self.condition(HirExpr {
                    kind: e.kind,
                    ty,
                    span,
                });
            }
            K::Binary {
                op: op @ (BinOpKind::LogAnd | BinOpKind::LogOr),
                lhs,
                rhs,
            } => {
                let lhs = Box::new(self.lazy_operand(*lhs)?);
                self.depth += 1;
                let rhs = Box::new(self.lazy_operand(*rhs)?);
                self.depth -= 1;
                K::Binary { op, lhs, rhs }
            }
            K::Return { value } => {
                return self.jump(value, 0, |value| K::Return { value }, span);
            }
            K::Break { label_id, value } => {
                let to = self.labeled(label_id);
                return self.jump(value, to, |value| K::Break { label_id, value }, span);
            }
            K::Continue { label_id } => {
                let to = self.labeled(label_id);
                return self.jump(None, to, |_| K::Continue { label_id }, span);
            }
            K::Unary {
                op:
                    op @ (UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut),
                expr,
            } => {
                let expr = Box::new(self.place(*expr, Use::borrowed(), &mut out)?);
                K::Unary { op, expr }
            }
            K::Assign { lhs, rhs } => return self.assign(*lhs, *rhs, span),
            K::CompoundAssign {
                op,
                mut lhs,
                mut rhs,
            } => {
                let mut slots = alloc::vec![&mut *rhs];
                self.root(&mut lhs, Use::default(), &mut out)?;
                place_operands(self.sema, &mut lhs, &mut slots);
                self.operands(slots, &mut out)?;
                K::CompoundAssign { op, lhs, rhs }
            }
            K::Await(a) => return self.wait(*a, ty, span),
            K::InlineAsm(a) => K::InlineAsm(Box::new(self.asm(*a, &mut out)?)),
            kind => {
                let mut e = HirExpr { kind, ty, span };
                let mut slots = Vec::new();
                e.each_part_mut(&mut |part| {
                    if let HirPartMut::Expr(e) = part {
                        slots.push(e);
                    }
                });
                if !slots.is_empty() {
                    self.operands(slots, &mut out)?;
                }
                return Ok(after(out, e));
            }
        };
        Ok(after(out, hir(kind, ty, span)))
    }

    fn lazy_operand(&mut self, e: HirExpr) -> Res<HirExpr> {
        match is_lazy(&e) {
            true => self.value(e),
            false => self.ended(e),
        }
    }

    fn asm(&mut self, mut a: HirInlineAsm, out: &mut Vec<HirStmt>) -> Res<HirInlineAsm> {
        for operand in &mut a.operands {
            if let HirAsmOperand::Out { place: Some(p), .. }
            | HirAsmOperand::InOut {
                out_place: Some(p), ..
            } = operand
            {
                self.root(p, Use::default(), out)?;
            }
        }
        let mut slots = Vec::new();
        for operand in &mut a.operands {
            match operand {
                HirAsmOperand::In { expr, .. } => slots.push(expr),
                HirAsmOperand::Out { place, .. } => {
                    if let Some(p) = place {
                        place_operands(self.sema, p, &mut slots);
                    }
                }
                HirAsmOperand::InOut {
                    in_expr, out_place, ..
                } => {
                    slots.push(in_expr);
                    if let Some(p) = out_place {
                        place_operands(self.sema, p, &mut slots);
                    }
                }
            }
        }
        self.operands(slots, out)?;
        self.depth += 1;
        for label in &mut a.labels {
            let b = core::mem::replace(label, HirBlock::empty(Span::DUMMY));
            let ty = b.ty;
            *label = into_block(self.ended(block_expr(b, None))?, ty);
        }
        self.depth -= 1;
        Ok(a)
    }

    /// The scope of the block or of the body of the loop with the label.
    fn labeled(&self, label: u32) -> usize {
        let is_it = |s: &Scope| matches!(s.kind, Kind::Block(Some(l)) if l == label);
        self.scopes.iter().rposition(is_it).unwrap_or(0)
    }

    /// Leaves the scopes from `to` on with a value.
    fn jump(
        &mut self,
        value: Option<Box<HirExpr>>,
        to: usize,
        kind: impl FnOnce(Option<Box<HirExpr>>) -> HirExprKind,
        span: Span,
    ) -> Res<HirExpr> {
        let value = match value {
            Some(v) => Some(self.value(*v)?),
            None => None,
        };
        if let Some(v) = value.as_ref().filter(|v| v.ty == TY_NEVER) {
            return Ok(v.clone());
        }
        let drops = self.leave(to, false)?;
        if drops.is_empty() {
            return Ok(hir(kind(value.map(Box::new)), TY_NEVER, span));
        }
        let Some(value) = value else {
            return Ok(block(drops, hir(kind(None), TY_NEVER, span)));
        };
        let value = Box::new(then(value, drops));
        Ok(hir(kind(Some(value)), TY_NEVER, span))
    }

    fn wait(&mut self, mut a: HirAwait, ty: TypeId, span: Span) -> Res<HirExpr> {
        a.into_fut = Box::new(self.value(*a.into_fut)?);
        a.cancel = HirBlock {
            stmts: self.leave(0, true)?,
            ..HirBlock::empty(span)
        };
        let (fut_ty, drop_fn) = (a.fut_ty, self.sema.get_or_create_drop_glue(a.fut_ty, span)?);
        if let Some(awaits) = &mut self.awaits {
            a.await_idx = awaits.len() as u32;
            awaits.push(HirAwaitPoint { fut_ty, drop_fn });
        }
        Ok(hir(HirExprKind::Await(Box::new(a)), ty, span))
    }

    /// `lhs = rhs`. The value comes before the place, whose old value is dropped then.
    fn assign(&mut self, mut lhs: HirExpr, mut rhs: HirExpr, span: Span) -> Res<HirExpr> {
        let mut out = Vec::new();
        let mut root = &lhs;
        while let HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } =
            &root.kind
        {
            root = base;
        }
        if !self.needs_drop(lhs.ty) && root.is_place() {
            let mut slots = alloc::vec![&mut rhs];
            place_operands(self.sema, &mut lhs, &mut slots);
            self.operands(slots, &mut out)?;
            let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
            let kind = HirExprKind::Assign { lhs, rhs };
            return Ok(after(out, hir(kind, TY_UNIT, span)));
        }
        let v = self.value(rhs)?;
        let (ty, at) = (v.ty, v.span);
        let id = self.temp("assigned", ty, at);
        out.push(let_local(id, v));
        let mut place = self.place(lhs, Use::default(), &mut out)?;
        let of = path(self.sema, &place);
        let old = of.as_ref().and_then(|(id, steps)| {
            let value = self.values.get(id)?;
            Some(value.at(steps).cloned())
        });
        match old {
            Some(Some(value)) => self.drop_value(&value, place.clone(), &mut out)?,
            // A part that is never moved, or a value behind a pointer.
            _ => {
                if of.is_none() {
                    let ptr = self.pointer_to(place);
                    let (target, ptr_ty) = (ty, ptr.ty);
                    let to = self.temp("target", ptr_ty, span);
                    out.push(let_local(to, ptr));
                    place = unary(UnaryOp::Deref, local(to, ptr_ty, span), target);
                }
                out.extend(self.drop_call(place.clone())?);
            }
        }
        out.push(assign(place, local(id, ty, at)));
        if let Some(path) = of {
            self.mark(&path, true, &mut out);
        }
        Ok(block(out, unit(span)))
    }

    // Branches

    /// A condition with patterns. What it declares is in the innermost scope, that of the
    /// branch.
    fn condition(&mut self, e: HirExpr) -> Res<HirExpr> {
        let (ty, span) = (e.ty, e.span);
        let l = match e.kind {
            HirExprKind::Let(l) => *l,
            HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                let op = BinOpKind::LogAnd;
                let lhs = Box::new(self.condition(*lhs)?);
                let rhs = Box::new(self.condition(*rhs)?);
                return Ok(hir(HirExprKind::Binary { op, lhs, rhs }, ty, span));
            }
            kind => return self.lazy_operand(HirExpr { kind, ty, span }),
        };
        let HirLet {
            pat,
            scrutinee,
            then: others,
        } = l;
        let at = self.scopes.len() - 1;
        let mut out = Vec::new();
        let use_ = Use::of(&[&pat], self.moves_of(&[&pat]));
        let scrutinee = self.place(scrutinee, use_, &mut out)?;
        let of = path(self.sema, &scrutinee);
        let mut then = Vec::new();
        self.take_parts(&pat, &scrutinee, &of, &mut then);
        self.scopes[at].declared.extend(names(&pat));
        self.register_names(&pat, at, &mut then)?;
        for s in others.stmts {
            if let HirStmt::Let { pat, .. } = &s {
                self.scopes[at].declared.extend(names(pat));
            }
            self.statement_in(s, &mut then)?;
        }
        let kind = HirExprKind::Let(Box::new(HirLet {
            pat,
            scrutinee,
            then: HirBlock {
                stmts: then,
                ..HirBlock::empty(span)
            },
        }));
        Ok(after(out, hir(kind, ty, span)))
    }

    fn if_expr(
        &mut self,
        cond: HirExpr,
        then_blk: HirBlock,
        else_expr: Option<HirExpr>,
        (ty, span): (TypeId, Span),
    ) -> Res<HirExpr> {
        let mut first = Vec::new();
        let (mut last, mut failed) = (Vec::new(), Vec::new());
        let (cond, then_blk) = if has_patterns(&cond) {
            let at = self.push(Kind::Temporaries);
            self.depth += 1;
            let cond = self.condition(cond)?;
            let then_blk = self.block(then_blk, None)?;
            self.drop_items(at, &mut last)?;
            self.drop_items(at, &mut failed)?;
            first = self.declarations(at);
            self.scopes.pop();
            (cond, then_blk)
        } else {
            let cond = self.lazy_operand(cond)?;
            self.depth += 1;
            (cond, self.block(then_blk, None)?)
        };
        let mut else_expr = match else_expr {
            Some(e) => Some(self.ended(e)?),
            None => None,
        };
        self.depth -= 1;
        let then_blk = match last.is_empty() {
            true => then_blk,
            false => {
                let (ty, span) = (then_blk.ty, then_blk.span);
                self.block_of(Vec::new(), Some(block_expr(then_blk, None)), last, ty, span)
            }
        };
        if !failed.is_empty() {
            let otherwise = else_expr.unwrap_or_else(|| unit(span));
            else_expr = Some(block(failed, otherwise));
        }
        let kind = HirExprKind::If {
            cond: Box::new(cond),
            then_blk: Box::new(then_blk),
            else_expr: else_expr.map(Box::new),
        };
        Ok(after(first, hir(kind, ty, span)))
    }

    fn match_expr(&mut self, m: HirMatch, ty: TypeId, span: Span) -> Res<HirExpr> {
        let mut out = Vec::new();
        let pats: Vec<&HirPat> = m.arms.iter().map(|a| &a.pat).collect();
        let use_ = Use::of(&pats, self.moves_of(&pats));
        let place = self.place(*m.scrutinee, use_, &mut out)?;
        let of = path(self.sema, &place);
        self.depth += 1;
        let mut arms = Vec::with_capacity(m.arms.len());
        for a in m.arms {
            let before = self.awaits.as_ref().map(Vec::len);
            let at = self.push(Kind::Block(None));
            let has_guard = a.guard.is_some();
            let guard = match a.guard {
                Some(g) => Some(self.guard(g)?),
                None => None,
            };
            let waits = before != self.awaits.as_ref().map(Vec::len);
            let mut own = Vec::new();
            self.take_parts(&a.pat, &place, &of, &mut own);
            self.register_names(&a.pat, at, &mut own)?;
            let mut body = self.ended(a.body)?;
            if has_guard {
                body = self.close(Vec::new(), body)?;
            }
            let body = self.close(own, body)?;
            let arm = HirMatchArm {
                pat: a.pat,
                guard,
                body,
                span: a.span,
            };
            arms.push((arm, waits));
        }
        self.depth -= 1;
        let value = self.choose(place, arms, (ty, span), &mut out);
        Ok(after(out, value))
    }

    /// A guard, whose temporaries and variables live to the end of the arm. The innermost scope
    /// is for them.
    fn guard(&mut self, g: HirExpr) -> Res<HirExpr> {
        let at = self.push(Kind::Temporaries);
        // What the guard makes is not there if an earlier part of it is false.
        self.depth += 1;
        let g = match has_patterns(&g) {
            true => self.condition(g)?,
            false => self.lazy_operand(g)?,
        };
        self.depth -= 1;
        let mut failed = Vec::new();
        self.drop_items(at, &mut failed)?;
        // They are declared where the arm sees them, too.
        let declared = core::mem::take(&mut self.scopes[at].declared);
        let flags = core::mem::take(&mut self.scopes[at].flags);
        let mut first = Vec::new();
        for &id in &flags {
            first.push(assign(self.variable(id), truth(false)));
        }
        let around = self.scopes[..at]
            .iter()
            .rposition(|s| matches!(s.kind, Kind::Temporaries));
        let around = &mut self.scopes[around.unwrap_or(0)].declared;
        around.extend(declared);
        around.extend(flags);
        if failed.is_empty() {
            return Ok(after(first, g));
        }
        let span = g.span;
        let id = self.temp("holds", TY_BOOL, span);
        first.push(let_local(id, g));
        let holds = || Box::new(local(id, TY_BOOL, span));
        let kind = HirExprKind::Unary {
            op: UnaryOp::Not,
            expr: holds(),
        };
        first.push(when(hir(kind, TY_BOOL, span), failed));
        Ok(block(first, *holds()))
    }

    /// The match on `place`. After a guard that waits, the next arms look at the place again.
    fn choose(
        &mut self,
        place: HirExpr,
        arms: Vec<(HirMatchArm, bool)>,
        (ty, span): (TypeId, Span),
        out: &mut Vec<HirStmt>,
    ) -> HirExpr {
        let on = |place: HirExpr, arms: Vec<HirMatchArm>, ty: TypeId| {
            let kind = HirExprKind::Match(Box::new(HirMatch {
                scrutinee: Box::new(place),
                arms,
                drop_before_else: false,
            }));
            hir(kind, ty, span)
        };
        if arms.iter().all(|(_, waits)| !waits) {
            return on(place, arms.into_iter().map(|a| a.0).collect(), ty);
        }
        let (of, label_id) = (place.ty, self.sema.fresh_label_id());
        let ptr = self.pointer_to(place);
        let (ptr_ty, id) = (ptr.ty, self.temp("scrutinee", ptr.ty, span));
        out.push(let_local(id, ptr));
        let place = || unary(UnaryOp::Deref, local(id, ptr_ty, span), of);
        let done = |value: HirExpr| match value.ty {
            TY_NEVER => value,
            _ => {
                let value = Some(Box::new(value));
                hir(HirExprKind::Break { label_id, value }, TY_NEVER, span)
            }
        };
        let (mut stmts, mut group) = (Vec::new(), Vec::new());
        for (mut arm, waits) in arms {
            if !waits {
                group.push(arm);
                continue;
            }
            let mut tests: Vec<HirMatchArm> = core::mem::take(&mut group);
            for a in &mut tests {
                let body = core::mem::replace(&mut a.body, unit(span));
                a.body = done(body);
            }
            let body = done(core::mem::replace(&mut arm.body, unit(span)));
            if let Some(guard) = arm.guard.take() {
                let test = when(guard, alloc::vec![stmt(body)]);
                arm.body = block(alloc::vec![test], unit(span));
            }
            tests.push(arm);
            tests.push(HirMatchArm {
                pat: pat(HirPatKind::Wildcard, of, span),
                guard: None,
                body: unit(span),
                span,
            });
            stmts.push(stmt(on(place(), tests, TY_UNIT)));
        }
        let rest = on(place(), group, ty);
        let choice = HirBlock {
            stmts,
            tail: Some(Box::new(rest)),
            ty,
            span,
        };
        block_expr(choice, Some(label_id))
    }
}
