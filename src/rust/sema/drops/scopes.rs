//! Makes the drops of a function explicit. What has to be dropped is in a variable or in a
//! temporary, which is dropped at the end of its scope and on each way out of the scope, unless
//! the value was moved away. For a panic, each value has a cleanup that drops it and then goes
//! on with the values from before it. The jumps out of a function, a block, or the turn of a
//! loop share their drops in the same way.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::hash::{HashMap, HashSet};

use super::Res;
use super::known;
use super::moves::{Gone, Moved, Moves, Of, Path, Step, boxed, gone_parts, is_empty_after, path};
use super::parts::{Cleanups, Value, assign, is_packed, when};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::sema::lower::{binding, block, hir, let_local, local, pat, stmt, unary, unit};
use crate::rust::span::Span;
use crate::rust::types::*;

enum Kind {
    /// The variables of a function or of a block, with the label for jumps out of the block.
    Block(Option<LabelId>),
    Temporaries,
    /// The operands of an expression that are evaluated so far. The first `bound` have to be
    /// in variables when the last one is evaluated.
    Operands {
        bound: usize,
    },
}

#[derive(Clone, Copy)]
enum Held {
    Variable(LocalId),
    /// The value of an operand, and the variable that holds it if a way out drops it.
    Operand(TypeId, Option<LocalId>),
}

struct Item {
    held: Held,
    /// What drops it, and then the items before it, when a panic leaves the code.
    cleanup: Option<CleanupId>,
    /// The same for the jumps so far, by where they go. There is none if there is nothing to
    /// drop.
    exits: Vec<(Way, Option<ExitId>)>,
}

/// Where a jump goes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Way {
    /// The outermost scope that it leaves.
    to: usize,
    /// Another turn of the loop whose body that is begins.
    is_turn: bool,
}

struct Scope {
    kind: Kind,
    /// What a panic runs with the items so far.
    cleanup: Option<CleanupId>,
    /// How many branches and loops are around it.
    depth: u32,
    /// In the order in which they came to life.
    items: Vec<Item>,
    /// The variables to declare at its beginning, and those that are false there.
    declared: Vec<LocalId>,
    flags: Vec<LocalId>,
    /// The ways behind the block that it is, and to the next turn of the loop.
    breaks: HirExits,
    continues: HirExits,
}

pub(super) struct Drops<'a> {
    pub sema: &'a mut Sema,
    pub locals: Vec<HirLocal>,
    /// The places where a coroutine waits.
    awaits: Option<Vec<HirAwaitPoint>>,
    moved: HashMap<LocalId, Moved>,
    /// The variables that a pointer or a mutable reference can change.
    shared: HashSet<LocalId>,
    values: HashMap<LocalId, Value>,
    scopes: Vec<Scope>,
    /// The scope for the variables of the `let` around the expression.
    extended: usize,
    depth: u32,
    pub cleanups: Cleanups,
    /// The variables that say whether a value is there.
    flags: Vec<LocalId>,
    /// Those of whole variables, with these.
    guards: Vec<(LocalId, LocalId)>,
}

/// The drops on a way out of some scopes, and what holds the value that leaves them.
struct Last {
    stmts: Vec<HirStmt>,
    held: Option<HirHeld>,
}

impl Sema {
    /// Makes the drops of the function explicit, and lists the places where a coroutine waits.
    pub(crate) fn add_drops(&mut self, f: &mut HirFn) -> Res<()> {
        let body = core::mem::replace(&mut f.body, HirBlock::empty(f.span));
        let uses = Moves::of(self, &body);
        // The captures of a coroutine are dropped in the order of the fields.
        let own: Vec<LocalId> = match &f.async_meta {
            Some(meta) => meta.capture_locals.iter().rev().map(|c| c.0).collect(),
            None => f.params.iter().map(|p| p.0).collect(),
        };
        let mut drops = Drops::new(self, core::mem::take(&mut f.locals));
        drops.awaits = f.async_meta.is_some().then(Vec::new);
        drops.moved = uses.moved;
        drops.shared = uses.shared;
        let mut unresumed = Vec::new();
        for &id in own.iter().rev() {
            let place = drops.variable(id);
            drops.drop_call(place, &mut unresumed)?;
        }
        drops.push(Kind::Block(None));
        let mut first = Vec::new();
        for id in own {
            drops.register(id, 0, true, &mut first)?;
        }
        let ty = body.ty;
        let value = drops.ended(block_expr(body))?;
        f.returns = core::mem::take(&mut drops.scopes[0].breaks);
        let value = drops.close(first, value)?;
        f.body = into_block(value, ty);
        f.locals = drops.locals;
        f.cleanups = drops.cleanups.list;
        let flags = drops.flags;
        if let (Some(meta), Some(awaits)) = (&mut f.async_meta, drops.awaits) {
            meta.await_points = awaits;
            meta.guards = drops.guards;
            meta.unresumed.stmts = unresumed;
        }
        known::decide(f, &flags, self.checks_overflow(f));
        Ok(())
    }
}

/// The pattern that decides a condition alone.
fn only_pattern(cond: &HirExpr) -> Option<&HirLet> {
    match &cond.kind {
        HirExprKind::Let(l) => Some(l),
        HirExprKind::Block(block) => only_pattern(block.tail.as_ref()?),
        _ => None,
    }
}

/// What an expression does with a place.
#[derive(Default)]
struct Use {
    moved: Moved,
    /// A reference to it or to a part of it can be left afterwards.
    is_borrowed: bool,
    /// Indexes that can change something are evaluated before it is used.
    is_early: bool,
}

impl Use {
    fn by_value(moved: Moved) -> Self {
        Self {
            moved,
            ..Self::default()
        }
    }

    fn borrowed() -> Self {
        Self {
            is_borrowed: true,
            ..Self::default()
        }
    }

    /// The use by patterns, which move `moved` out of the place.
    fn of(pats: &[&HirPat], moved: Moved) -> Self {
        Self {
            is_borrowed: pats.iter().any(|p| p.borrows()),
            ..Self::by_value(moved)
        }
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
fn then(value: HirExpr, last: Last) -> HirExpr {
    let (ty, span, held) = (value.ty, value.span, last.held);
    let last = HirBlock {
        stmts: last.stmts,
        ..HirBlock::empty(span)
    };
    let kind = HirExprKind::Then(Box::new(HirThen { value, last, held }));
    hir(kind, ty, span)
}

fn block_expr(b: HirBlock) -> HirExpr {
    let (ty, span) = (b.ty, b.span);
    hir(HirExprKind::Block(Box::new(b)), ty, span)
}

fn into_block(e: HirExpr, ty: TypeId) -> HirBlock {
    let span = e.span;
    match e.kind {
        HirExprKind::Block(block) => *block,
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

/// Whether `e` only puts the values of its parts together, so that nothing can leave it but one of
/// these.
pub(super) fn only_computes(e: &HirExpr) -> bool {
    use HirExprKind as K;
    match &e.kind {
        K::Local(_)
        | K::Global(_)
        | K::Move(_)
        | K::Field { .. }
        | K::UnionField { .. }
        | K::Value(_)
        | K::CallerLocation
        | K::Cast { .. }
        | K::Transmute(_)
        | K::UnsizeToDyn { .. }
        | K::StructInit { .. }
        | K::UnionInit(_)
        | K::EnumInit(_)
        | K::TupleInit(_)
        | K::ArrayInit(_)
        | K::ArrayRepeat { .. }
        | K::ArrayToSlice { .. }
        | K::MakeSlice { .. }
        | K::SliceLen(_)
        | K::SlicePtr(_)
        | K::Discriminant(_)
        | K::BuiltinInt { .. }
        | K::BuiltinFloat { .. }
        | K::Scope(_)
        | K::Extended(_) => true,
        K::Unary { op, expr } => *op != UnaryOp::Neg || is_float(expr),
        K::Binary { op, lhs, .. } => !op.is_arithmetic() || is_float(lhs),
        _ => is_constant(e),
    }
}

fn is_float(e: &HirExpr) -> bool {
    matches!(e.ty, TY_F32 | TY_F64)
}

/// Whether a panic can only leave the expression, apart from its parts, because the result does
/// not fit the type of the integers.
pub(super) fn can_only_overflow(e: &HirExpr) -> bool {
    match e.kind {
        HirExprKind::Unary { .. } => true,
        HirExprKind::Binary { op, .. } => !matches!(op, BinOpKind::Div | BinOpKind::Rem),
        _ => false,
    }
}

/// The same for the expression with all its parts.
pub(super) fn is_quiet(e: &HirExpr) -> bool {
    let mut is_quiet = only_computes(e);
    e.each_part(&mut |part| is_quiet &= matches!(part, HirPart::Expr(e) if self::is_quiet(e)));
    is_quiet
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

/// The values that lead to the place `e`, in the order of their evaluation. A pointer that is in a
/// place itself is not one of them: it is read when the place is used.
fn place_operands<'e>(e: &'e mut HirExpr, out: &mut Vec<&'e mut HirExpr>) {
    match &mut e.kind {
        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
            place_operands(base, out);
        }
        HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr,
        } => match expr.is_place() {
            true => place_operands(expr, out),
            false => out.push(expr),
        },
        HirExprKind::Index { base, index } => {
            place_operands(base, out);
            out.push(index);
        }
        _ => {}
    }
}

/// Whether nothing has to happen before the expression that uses the place `e`: it is no part of
/// a value, and no index in it can change something or be left.
fn is_ready(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => is_ready(base),
        HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr,
        } => !expr.is_place() || is_ready(expr),
        HirExprKind::Index { base, index } => !index.may_write() && is_ready(base),
        _ => false,
    }
}

/// What the place `e` is a part of, or the place of the pointer that leads to it.
fn place_before(e: &mut HirExpr) -> Option<&mut HirExpr> {
    match &mut e.kind {
        HirExprKind::Field { base, .. }
        | HirExprKind::UnionField { base, .. }
        | HirExprKind::Index { base, .. }
        | HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr: base,
        } => Some(base),
        _ => None,
    }
}

/// The part of the place `e` up to the last index that can change something or be left.
fn last_effect(e: &mut HirExpr) -> Option<&mut HirExpr> {
    match &e.kind {
        HirExprKind::Index { index, .. } if index.may_write() => Some(e),
        _ => last_effect(place_before(e)?),
    }
}

/// Whether the place `e` has an index.
fn has_index(e: &mut HirExpr) -> bool {
    matches!(e.kind, HirExprKind::Index { .. }) || place_before(e).is_some_and(has_index)
}

impl<'a> Drops<'a> {
    pub fn new(sema: &'a mut Sema, locals: Vec<HirLocal>) -> Self {
        let cleanups = Cleanups {
            list: Vec::new(),
            is_on: sema.unwind.is_some(),
        };
        Self {
            sema,
            locals,
            awaits: None,
            moved: HashMap::default(),
            shared: HashSet::default(),
            values: HashMap::default(),
            scopes: Vec::new(),
            extended: 0,
            depth: 0,
            cleanups,
            flags: Vec::new(),
            guards: Vec::new(),
        }
    }

    pub fn needs_drop(&mut self, ty: TypeId) -> bool {
        self.sema.type_needs_drop(ty)
    }

    pub fn temp(&mut self, name: &'static str, ty: TypeId, span: Span) -> LocalId {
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

    pub fn variable(&self, id: LocalId) -> HirExpr {
        local(id, self.locals[id.0 as usize].ty, Span::DUMMY)
    }

    // Scopes

    fn push(&mut self, kind: Kind) -> usize {
        self.scopes.push(Scope {
            kind,
            cleanup: self.cleanup(),
            depth: self.depth,
            items: Vec::new(),
            declared: Vec::new(),
            flags: Vec::new(),
            breaks: HirExits::default(),
            continues: HirExits::default(),
        });
        self.scopes.len() - 1
    }

    /// What a panic runs with all the items so far.
    fn cleanup(&self) -> Option<CleanupId> {
        self.scopes.last().and_then(|s| s.cleanup)
    }

    /// Adds an item to the scope `at`, which can be around others.
    fn hold(&mut self, at: usize, held: Held) -> Res<()> {
        let stmts = match self.cleanups.is_on {
            true => self.cleanup_of(|s, out| s.drop_held(held, None, out))?,
            false => Vec::new(),
        };
        let scope = &mut self.scopes[at];
        let outer = scope.cleanup;
        scope.cleanup = self.cleanups.add(stmts, outer);
        let cleanup = scope.cleanup.filter(|_| scope.cleanup != outer);
        let exits = Vec::new();
        scope.items.push(Item {
            held,
            cleanup,
            exits,
        });
        // From now on the jumps that drop later items drop this one, too.
        let later = self.scopes[at + 1..].iter_mut();
        later
            .flat_map(|s| &mut s.items)
            .for_each(|i| i.exits.clear());
        if cleanup.is_some() {
            self.renew_cleanups(at + 1);
        }
        Ok(())
    }

    /// Makes the cleanups of the scopes from `at` on again, as those of the scope around them
    /// have changed.
    fn renew_cleanups(&mut self, at: usize) {
        let (around, scopes) = self.scopes.split_at_mut(at);
        let mut outer = around.last().and_then(|s| s.cleanup);
        for scope in scopes {
            for item in &mut scope.items {
                if let Some(id) = item.cleanup {
                    let stmts = self.cleanups.list[id.0 as usize].block.stmts.clone();
                    outer = self.cleanups.add(stmts, outer);
                    item.cleanup = outer;
                }
            }
            scope.cleanup = outer;
        }
    }

    /// The statement after which a panic runs `cleanup`.
    pub fn enter(&self, cleanup: Option<CleanupId>, out: &mut Vec<HirStmt>) {
        if self.cleanups.is_on {
            out.push(HirStmt::Cleanup(cleanup));
        }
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
        let last = self.end_of(at, value.ty)?;
        let mut stmts = self.declarations(at);
        stmts.extend(first);
        self.scopes.pop();
        Ok(self.between(stmts, value, last))
    }

    /// The drops at the end of the scope `at`, which a value of the type `ty` leaves.
    fn end_of(&mut self, at: usize, ty: TypeId) -> Res<Last> {
        let mut stmts = Vec::new();
        self.drop_items(at, 0, &mut stmts)?;
        self.last(at, ty, stmts)
    }

    /// The drops `stmts` on the way out of the scopes from `at` on. A panic in one of them also
    /// drops the value of the type `ty` that leaves the scopes.
    fn last(&mut self, at: usize, ty: TypeId, stmts: Vec<HirStmt>) -> Res<Last> {
        let held = match stmts.is_empty() {
            true => None,
            false => self.held(at, ty)?,
        };
        Ok(Last { stmts, held })
    }

    /// How a panic drops the value of the type `ty` while it leaves the scopes from `at` on.
    fn held(&mut self, at: usize, ty: TypeId) -> Res<Option<HirHeld>> {
        if !self.cleanups.is_on {
            return Ok(None);
        }
        let drop_fn = self.sema.get_or_create_drop_glue(ty, Span::DUMMY)?;
        let around = at.checked_sub(1).map(|i| &self.scopes[i]);
        let until = around.and_then(|s| s.cleanup);
        Ok(drop_fn.map(|drop_fn| HirHeld { drop_fn, until }))
    }

    /// Ends the innermost scope after `out`, a statement that gives values to `ids`. What it
    /// declares for itself ends with it.
    fn close_after(&mut self, ids: &[LocalId], out: &mut Vec<HirStmt>) -> Res<()> {
        let at = self.scopes.len() - 1;
        let is_left = |s: &HirStmt| matches!(s, HirStmt::Expr { expr, .. } if expr.ty == TY_NEVER);
        let is_left = out.last().is_some_and(is_left);
        if !is_left {
            self.drop_items(at, 0, out)?;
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
        out.push(stmt(block_expr(HirBlock {
            stmts,
            tail,
            ty,
            span,
        })));
        Ok(())
    }

    fn between(&mut self, first: Vec<HirStmt>, value: HirExpr, last: Last) -> HirExpr {
        if last.stmts.is_empty() {
            return after(first, value);
        }
        let (ty, span) = (value.ty, value.span);
        block_expr(self.block_of(first, Some(value), last, ty, span))
    }

    /// The block of `stmts` and `tail` with the drops `last` at the end.
    fn block_of(
        &self,
        mut stmts: Vec<HirStmt>,
        tail: Option<HirExpr>,
        last: Last,
        ty: TypeId,
        span: Span,
    ) -> HirBlock {
        let tail = match tail {
            Some(e) if last.stmts.is_empty() || e.ty == TY_NEVER => Some(e),
            Some(e) if e.ty == TY_UNIT => {
                stmts.push(stmt(e));
                stmts.extend(last.stmts);
                None
            }
            Some(e) => Some(then(e, last)),
            None if ty == TY_NEVER => None,
            None => {
                stmts.extend(last.stmts);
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
        self.guards.extend(value.flag.map(|flag| (flag, id)));
        self.values.insert(id, value);
        if is_there {
            self.mark(&(id, Vec::new()), true, out);
        }
        self.hold(scope, Held::Variable(id))?;
        self.enter(self.cleanup(), out);
        Ok(())
    }

    fn tracked(&mut self, ty: TypeId, moved: Moved, scope: usize) -> Res<Value> {
        let flag = moved.whole.then(|| {
            let id = self.temp("live", TY_BOOL, Span::DUMMY);
            self.scopes[scope].flags.push(id);
            self.flags.push(id);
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

    /// Notes that a part of a variable is there from here on, or that it is moved away.
    fn mark(&self, (id, steps): &Path, is_there: bool, out: &mut Vec<HirStmt>) {
        let mut flags = Vec::new();
        if let Some(value) = self.values.get(id) {
            value.each_at(steps, &mut |part| part.flags(&mut flags));
        }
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
        let mut ids = p.variables().into_iter();
        ids.try_for_each(|id| self.register(id, scope, true, out))
    }

    /// What `pats` move out of a value that they take apart.
    fn moves_of(&mut self, pats: &[&HirPat]) -> Moved {
        let mut moved = Moved::default();
        for p in pats {
            gone_parts(
                self.sema,
                p,
                Of::Shared,
                &mut Vec::new(),
                &mut |steps, gone| {
                    if gone == Gone::Moved {
                        moved.note(steps);
                    }
                },
            );
        }
        moved
    }

    fn origin(&self, id: LocalId) -> Of {
        match self.shared.contains(&id) {
            true => Of::Shared,
            false => Of::Own,
        }
    }

    /// If the part `of` a variable, which has the type `ty`, has nothing to drop where it is no
    /// match for `others`, notes that in `out`.
    fn note_empty(
        &mut self,
        of: &Option<Path>,
        ty: TypeId,
        others: &[&HirPat],
        out: &mut Vec<HirStmt>,
    ) {
        if let Some(of @ (id, _)) = of
            && self.origin(*id) == Of::Own
            && is_empty_after(self.sema, ty, others)
        {
            self.mark(of, false, out);
        }
    }

    /// Notes which parts of `place`, a part `of` a variable, are gone when `p` has matched.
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
        let from = self.origin(*id);
        let mut ways: Vec<(HirPat, Vec<HirStmt>)> = Vec::new();
        let alternatives = p.alternatives();
        let is_one = alternatives.len() == 1;
        for p in alternatives {
            let (mut found, mut steps) = (Vec::new(), steps.clone());
            gone_parts(self.sema, &p, from, &mut steps, &mut |s, gone| {
                // That alone is not worth a test.
                if gone == Gone::Moved || is_one {
                    found.retain(|part: &Vec<Step>| !part.starts_with(s));
                    found.push(s.to_vec());
                }
            });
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

    /// Drops the items of `scope` from the number `first` on, the last one first.
    fn drop_items(&mut self, scope: usize, first: usize, out: &mut Vec<HirStmt>) -> Res<()> {
        for i in (first..self.scopes[scope].items.len()).rev() {
            self.drop_item(scope, i, out)?;
        }
        Ok(())
    }

    fn drop_item(&mut self, scope: usize, i: usize, out: &mut Vec<HirStmt>) -> Res<()> {
        let item = &self.scopes[scope].items[i];
        let (mut held, cleanup) = (item.held, item.cleanup);
        if let Held::Operand(ty, None) = held
            && self.needs_drop(ty)
        {
            held = Held::Operand(ty, Some(self.temp("operand", ty, Span::DUMMY)));
            self.scopes[scope].items[i].held = held;
        }
        let outer = cleanup.and_then(|id| self.cleanups.list[id.0 as usize].outer);
        if cleanup.is_some() {
            self.enter(outer, out);
        }
        self.drop_held(held, outer, out)
    }

    fn drop_held(
        &mut self,
        held: Held,
        outer: Option<CleanupId>,
        out: &mut Vec<HirStmt>,
    ) -> Res<()> {
        match held {
            Held::Variable(id) => {
                let value = self.values[&id].clone();
                let place = self.variable(id);
                self.drop_value(&value, place, outer, out)?;
            }
            Held::Operand(ty, Some(id)) if self.needs_drop(ty) => {
                let place = self.variable(id);
                self.drop_call(place, out)?;
            }
            Held::Operand(..) => {}
        }
        Ok(())
    }

    /// The drops of a coroutine that waits here and is dropped instead of resumed.
    fn cancel(&mut self) -> Res<Vec<HirStmt>> {
        let mut out = Vec::new();
        for at in (0..self.scopes.len()).rev() {
            self.drop_items(at, 0, &mut out)?;
        }
        self.bind_operands(0, true);
        Ok(out)
    }

    /// The operands so far that a way out of the scopes from `to` on drops have to be in
    /// variables, and all of them if the coroutine waits and comes back.
    fn bind_operands(&mut self, to: usize, waits: bool) {
        for scope in &mut self.scopes[to..] {
            let holds = |i: &Item| matches!(i.held, Held::Operand(_, Some(_)));
            let needed = match waits {
                true => scope.items.len() + 1,
                false if scope.items.iter().any(holds) => scope.items.len(),
                false => 0,
            };
            if let Kind::Operands { bound } = &mut scope.kind {
                *bound = needed.max(*bound);
            }
        }
    }

    /// The part of the ways out with which a jump from here begins, if it drops something. A
    /// panic in it also drops the value of the type `ty` that leaves the scopes.
    fn exit(&mut self, way: Way, ty: TypeId) -> Res<Option<ExitId>> {
        let (mut items, mut next) = (Vec::new(), None);
        // The items that no jump with this way has dropped yet are the last ones.
        'known: for at in (way.to..self.scopes.len()).rev() {
            for (i, item) in self.scopes[at].items.iter().enumerate().rev() {
                if let Some((_, id)) = item.exits.iter().find(|(w, _)| *w == way) {
                    next = *id;
                    break 'known;
                }
                items.push((at, i));
            }
        }
        let mut held = None;
        for (at, i) in items.into_iter().rev() {
            let mut stmts = Vec::new();
            self.drop_item(at, i, &mut stmts)?;
            if !stmts.iter().all(|s| matches!(s, HirStmt::Cleanup(_))) {
                let held = match held {
                    Some(held) => held,
                    None => *held.insert(self.held(way.to, ty)?),
                };
                let block = HirBlock {
                    stmts,
                    ..HirBlock::empty(Span::DUMMY)
                };
                let left = &mut self.scopes[way.to];
                let exits = match way.is_turn {
                    true => &mut left.continues.list,
                    false => &mut left.breaks.list,
                };
                exits.push(HirExit { block, held, next });
                next = Some(ExitId(exits.len() as u32 - 1));
            }
            self.scopes[at].items[i].exits.push((way, next));
        }
        self.bind_operands(way.to, false);
        Ok(next)
    }

    // Statements

    fn block(&mut self, b: HirBlock) -> Res<HirBlock> {
        Ok(self.block_with(b, None)?.0)
    }

    /// The block, and its scope with the jumps to `label` that leave it.
    fn block_with(&mut self, b: HirBlock, label: Option<LabelId>) -> Res<(HirBlock, Scope)> {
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
        let last = self.end_of(at, tail.as_ref().map_or(TY_UNIT, |e| e.ty))?;
        let scope = self.scopes.pop().expect("the scope of the block");
        Ok((self.block_of(out, tail, last, ty, span), scope))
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
                let ids = pat.variables();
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
            HirStmt::Cleanup(_) => {}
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
        let ids = p.variables();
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
        let first = self.scopes[scope].items.len();
        let is_name = matches!(
            p.kind,
            HirPatKind::Binding {
                by: BindBy::Value,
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
            let (mut after, mut failed) = (Vec::new(), Vec::new());
            let of = path(self.sema, &place);
            self.note_empty(&of, place.ty, &[&p], &mut failed);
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
                    otherwise: self.otherwise(b, (scope, first), failed)?,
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

    /// The block after `else`, before which the temporaries of the statement are dropped. They
    /// are in a scope of their own, and in `scope` from the number `first` on if they live longer
    /// where the pattern matches.
    fn otherwise(
        &mut self,
        b: HirBlock,
        (scope, first): (usize, usize),
        mut stmts: Vec<HirStmt>,
    ) -> Res<HirBlock> {
        let at = self.scopes.len() - 1;
        self.drop_items(at, 0, &mut stmts)?;
        let temporaries = self.scopes.pop();
        self.drop_items(scope, first, &mut stmts)?;
        let extended = self.scopes[scope].items.split_off(first);
        let cleanup = self.scopes[scope].cleanup;
        if let Some(id) = extended.first().and_then(|item| item.cleanup) {
            self.scopes[scope].cleanup = self.cleanups.list[id.0 as usize].outer;
        }
        let span = b.span;
        self.depth += 1;
        let left = self.ended(block_expr(b))?;
        self.depth -= 1;
        self.scopes[scope].items.extend(extended);
        self.scopes[scope].cleanup = cleanup;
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
        let last = self.last_way_out(&slots);
        // Each with what a panic runs behind it: a later one can add temporaries.
        let mut done = Vec::with_capacity(slots.len());
        for (i, slot) in slots.into_iter().enumerate() {
            let span = slot.span;
            let v = self.value(core::mem::replace(slot, unit(span)))?;
            let is_held = i < last && self.needs_drop(v.ty);
            let held = is_held.then(|| self.temp("operand", v.ty, span));
            self.hold(at, Held::Operand(v.ty, held))?;
            *slot = v;
            done.push((slot, self.cleanup()));
        }
        let Some(scope) = self.scopes.pop() else {
            return Ok(());
        };
        let Kind::Operands { bound } = scope.kind else {
            return Ok(());
        };
        let bound = match scope.items.iter().any(|i| i.cleanup.is_some()) {
            true => bound.max(last + 1),
            false => bound,
        };
        for ((slot, cleanup), item) in done.into_iter().zip(scope.items).take(bound) {
            let Held::Operand(ty, held) = item.held else {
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
            if item.cleanup.is_some() {
                self.enter(cleanup, out);
            }
        }
        // What the operands go to owns them.
        if bound > 0 && scope.cleanup != self.cleanup() {
            self.enter(self.cleanup(), out);
        }
        Ok(())
    }

    /// The index of the last operand whose evaluation a panic can leave, if one with a
    /// destructor comes before it, or else 0.
    fn last_way_out(&mut self, slots: &[&mut HirExpr]) -> usize {
        if !self.cleanups.is_on {
            return 0;
        }
        let last = slots.iter().rposition(|e| !is_quiet(e)).unwrap_or(0);
        let mut before = slots[..last].iter();
        match before.any(|e| self.needs_drop(e.ty)) {
            true => last,
            false => 0,
        }
    }

    /// The place `e`, in which a value becomes a temporary.
    fn place(&mut self, mut e: HirExpr, use_: Use, out: &mut Vec<HirStmt>) -> Res<HirExpr> {
        let is_early = last_effect(&mut e).is_some();
        self.root(&mut e, Use { is_early, ..use_ }, out)?;
        if let Some(part) = last_effect(&mut e) {
            self.indexes(part, out)?;
        }
        let mut slots = Vec::new();
        place_operands(&mut e, &mut slots);
        self.operands(slots, out)?;
        Ok(e)
    }

    /// Puts the indexes in the place `e` into variables. What an index does can change the
    /// pointers that lead to the place, and comes after the checks of the indexes before it.
    fn indexes(&mut self, e: &mut HirExpr, out: &mut Vec<HirStmt>) -> Res<()> {
        match &mut e.kind {
            HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
                self.indexes(base, out)
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => match expr.is_place() {
                true => self.indexes(expr, out),
                false => self.kept(expr, out),
            },
            HirExprKind::Index { base, index } => {
                self.indexes(base, out)?;
                if has_index(base) {
                    out.push(stmt(self.pointer_to((**base).clone())));
                }
                self.kept(index, out)
            }
            _ => Ok(()),
        }
    }

    /// Puts the value of the operand `slot`, which has no destructor, into a variable.
    fn kept(&mut self, slot: &mut HirExpr, out: &mut Vec<HirStmt>) -> Res<()> {
        let span = slot.span;
        let v = self.value(core::mem::replace(slot, unit(span)))?;
        let (id, ty) = (self.temp("operand", v.ty, span), v.ty);
        out.push(let_local(id, v));
        *slot = local(id, ty, span);
        Ok(())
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
            HirExprKind::UnionField { base, .. } | HirExprKind::Index { base, .. } => {
                self.root(base, use_.of_part(), out)
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => match (expr.is_place(), &mut expr.kind) {
                (_, HirExprKind::Field { base, .. }) if in_box => {
                    self.root(base, use_.within(Step::Boxed), out)
                }
                (true, _) => {
                    let is_early = use_.is_early;
                    let pointer = Use {
                        is_early,
                        ..Use::default()
                    };
                    self.root(expr, pointer, out)
                }
                (false, _) => Ok(()),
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
        let is_kept = use_.is_borrowed || use_.is_early || scope.is_some() || self.awaits.is_some();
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
    /// for values that functions can get by address. A reborrow reads a mutable reference that
    /// stays in use.
    fn used_up(&mut self, place: HirExpr) -> HirExpr {
        let (ty, span) = (place.ty, place.span);
        let types = &self.sema.types;
        let is_large = types.holds_state(ty) || types.is_aggregate(ty) && types.size_of(ty) > 8;
        let is_ref = matches!(types.get(ty), TypeKind::Ref { .. });
        match is_large && !is_ref && !is_packed(types, &place) && !self.sema.is_copy(ty) {
            true => hir(HirExprKind::Move(Box::new(place)), ty, span),
            false => place,
        }
    }

    fn is_object(&self, ty: TypeId) -> bool {
        matches!(self.sema.types.get(ty), TypeKind::DynTrait(_))
    }

    fn value(&mut self, e: HirExpr) -> Res<HirExpr> {
        use HirExprKind as K;
        if e.is_place() {
            return self.read(e);
        }
        let (ty, span) = (e.ty, e.span);
        let around = self.cleanup();
        let mut out = Vec::new();
        let kind = match e.kind {
            K::Scope(e) => return self.ended(*e),
            K::Extended(e) => return self.value(*e),
            K::Block(b) => {
                let block = Box::new(self.block(*b)?);
                return Ok(hir(K::Block(block), ty, span));
            }
            K::Labeled(l) => {
                let HirLabeled { label, block, .. } = *l;
                let (block, Scope { breaks, .. }) = self.block_with(block, Some(label))?;
                let kind = K::Labeled(Box::new(HirLabeled {
                    label,
                    block,
                    breaks,
                }));
                return Ok(self.merged(around, hir(kind, ty, span)));
            }
            K::Loop(l) => {
                let HirLoop { label, body, .. } = *l;
                self.depth += 1;
                let (body, scope) = self.block_with(body, Some(label))?;
                self.depth -= 1;
                let Scope {
                    breaks, continues, ..
                } = scope;
                let kind = K::Loop(Box::new(HirLoop {
                    label,
                    body,
                    breaks,
                    continues,
                }));
                return Ok(self.merged(around, hir(kind, ty, span)));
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
            K::Return { value, .. } => {
                let (to, is_turn) = (0, false);
                let kind = |value, exit| K::Return { value, exit };
                return self.jump(value, Way { to, is_turn }, kind, span);
            }
            K::Break { label, value, .. } => {
                let (to, is_turn) = (self.labeled(label), false);
                let kind = |value, exit| K::Break { label, value, exit };
                return self.jump(value, Way { to, is_turn }, kind, span);
            }
            K::Continue { label, .. } => {
                let (to, is_turn) = (self.labeled(label), true);
                let kind = |_, exit| K::Continue { label, exit };
                return self.jump(None, Way { to, is_turn }, kind, span);
            }
            K::Unary { op, expr } if op.is_borrow() => {
                let expr = Box::new(self.place(*expr, Use::borrowed(), &mut out)?);
                K::Unary { op, expr }
            }
            K::Assign { lhs, rhs } => return self.assign(*lhs, *rhs, span),
            K::CompoundAssign {
                op,
                mut lhs,
                mut rhs,
            } => {
                if is_ready(&lhs) {
                    let mut slots = alloc::vec![&mut *rhs];
                    place_operands(&mut lhs, &mut slots);
                    self.operands(slots, &mut out)?;
                } else {
                    self.kept(&mut rhs, &mut out)?;
                    *lhs = self.place(*lhs, Use::default(), &mut out)?;
                }
                K::CompoundAssign { op, lhs, rhs }
            }
            K::Await(a) => return self.wait(*a, ty, span),
            K::InlineAsm(a) => K::InlineAsm(Box::new(self.asm(*a, &mut out)?)),
            K::DynMethodCall(mut c) if self.is_object(c.receiver.ty) => {
                self.operands(c.args.iter_mut().collect(), &mut out)?;
                let object = core::mem::replace(&mut *c.receiver, unit(span));
                let place = self.place(object, Use::by_value(Moved::whole()), &mut out)?;
                if let Some(path) = path(self.sema, &place) {
                    self.mark(&path, false, &mut out);
                }
                *c.receiver = self.pointer_to(place);
                K::DynMethodCall(c)
            }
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
        let is_ready = a.operands.iter().all(|operand| match operand {
            HirAsmOperand::Out { place: Some(p), .. }
            | HirAsmOperand::InOut {
                out_place: Some(p), ..
            } => is_ready(p),
            _ => true,
        });
        let mut slots = Vec::new();
        for operand in &mut a.operands {
            let (value, place) = match operand {
                HirAsmOperand::In { expr, .. } => (Some(expr), None),
                HirAsmOperand::Out { place, .. } => (None, place.as_mut()),
                HirAsmOperand::InOut {
                    in_expr, out_place, ..
                } => (Some(in_expr), out_place.as_mut()),
            };
            if is_ready {
                slots.extend(value);
                if let Some(p) = place {
                    place_operands(p, &mut slots);
                }
                continue;
            }
            if let Some(v) = value {
                self.kept(v, out)?;
            }
            if let Some(p) = place {
                let e = core::mem::replace(p, unit(Span::DUMMY));
                *p = self.place(e, Use::default(), out)?;
            }
        }
        self.operands(slots, out)?;
        self.depth += 1;
        for label in &mut a.labels {
            let b = core::mem::replace(label, HirBlock::empty(Span::DUMMY));
            let ty = b.ty;
            *label = into_block(self.ended(block_expr(b))?, ty);
        }
        self.depth -= 1;
        Ok(a)
    }

    /// The scope of the block or of the body of the loop with the label.
    fn labeled(&self, label: LabelId) -> usize {
        let is_it = |s: &Scope| matches!(s.kind, Kind::Block(Some(l)) if l == label);
        let scope = self.scopes.iter().rposition(is_it);
        scope.expect("a jump names a block around it")
    }

    /// Leaves scopes with a value.
    fn jump(
        &mut self,
        value: Option<Box<HirExpr>>,
        way: Way,
        kind: impl FnOnce(Option<Box<HirExpr>>, Option<ExitId>) -> HirExprKind,
        span: Span,
    ) -> Res<HirExpr> {
        let value = match value {
            Some(v) => Some(self.value(*v)?),
            None => None,
        };
        if let Some(v) = value.as_ref().filter(|v| v.ty == TY_NEVER) {
            return Ok(v.clone());
        }
        let ty = value.as_ref().map_or(TY_UNIT, |v| v.ty);
        let exit = self.exit(way, ty)?;
        Ok(hir(kind(value.map(Box::new), exit), TY_NEVER, span))
    }

    fn wait(&mut self, mut a: HirAwait, ty: TypeId, span: Span) -> Res<HirExpr> {
        a.into_fut = Box::new(self.value(*a.into_fut)?);
        a.cancel = HirBlock {
            stmts: self.cancel()?,
            ..HirBlock::empty(span)
        };
        let (fut_ty, drop_fn) = (a.fut_ty, self.sema.get_or_create_drop_glue(a.fut_ty, span)?);
        if let Some(awaits) = &mut self.awaits {
            a.await_idx = awaits.len() as u32;
            awaits.push(HirAwaitPoint {
                fut_ty,
                needed: Places::default(),
                drop_fn,
            });
        }
        Ok(hir(HirExprKind::Await(Box::new(a)), ty, span))
    }

    /// `lhs = rhs`. The value comes before the place, whose old value is dropped then.
    fn assign(&mut self, mut lhs: HirExpr, mut rhs: HirExpr, span: Span) -> Res<HirExpr> {
        let mut out = Vec::new();
        let is_plain = !self.needs_drop(lhs.ty);
        if is_plain && is_ready(&lhs) {
            let mut slots = alloc::vec![&mut rhs];
            place_operands(&mut lhs, &mut slots);
            self.operands(slots, &mut out)?;
            let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
            let kind = HirExprKind::Assign { lhs, rhs };
            return Ok(after(out, hir(kind, TY_UNIT, span)));
        }
        let v = self.value(rhs)?;
        let (ty, at) = (v.ty, v.span);
        let id = self.temp("assigned", ty, at);
        out.push(let_local(id, v));
        let scope = self.push(Kind::Operands { bound: 0 });
        self.hold(scope, Held::Operand(ty, Some(id)))?;
        self.enter(self.cleanup(), &mut out);
        let place = self.place(lhs, Use::default(), &mut out);
        self.scopes.pop();
        let mut place = place?;
        if is_plain {
            out.push(assign(place, local(id, ty, at)));
            return Ok(block(out, unit(span)));
        }
        let of = path(self.sema, &place);
        let old = of.as_ref().and_then(|(id, steps)| {
            let mut old = None;
            let value = self.values.get(id)?;
            value.each_at(steps, &mut |part| old = Some(part.clone()));
            Some(old)
        });
        if old.is_none() && of.is_none() {
            let ptr = self.pointer_to(place);
            let (target, ptr_ty) = (ty, ptr.ty);
            let to = self.temp("target", ptr_ty, span);
            out.push(let_local(to, ptr));
            place = unary(UnaryOp::Deref, local(to, ptr_ty, span), target);
        }
        // The new value takes its place also if the destructor of the old one panics.
        let mut last = alloc::vec![assign(place.clone(), local(id, ty, at))];
        if let Some(path) = &of {
            self.mark(path, true, &mut last);
        }
        let outer = self.cleanups.add(last, self.cleanup());
        self.enter(outer, &mut out);
        match old {
            Some(Some(value)) => self.drop_value(&value, place.clone(), outer, &mut out)?,
            // A part that is never moved, or a value behind a pointer.
            _ => self.drop_call(place.clone(), &mut out)?,
        }
        self.enter(self.cleanup(), &mut out);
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
        self.scopes[at].declared.extend(pat.variables());
        self.register_names(&pat, at, &mut then)?;
        for s in others.stmts {
            if let HirStmt::Let { pat, .. } = &s {
                self.scopes[at].declared.extend(pat.variables());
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
        let around = self.cleanup();
        let (mut first, mut failed) = (Vec::new(), Vec::new());
        let (cond, then_blk) = if has_patterns(&cond) {
            let at = self.push(Kind::Temporaries);
            self.depth += 1;
            let cond = self.condition(cond)?;
            if let Some(l) = only_pattern(&cond) {
                let of = path(self.sema, &l.scrutinee);
                self.note_empty(&of, l.scrutinee.ty, &[&l.pat], &mut failed);
            }
            let then_blk = self.block(then_blk)?;
            let last = self.end_of(at, then_blk.ty)?;
            self.drop_items(at, 0, &mut failed)?;
            first = self.declarations(at);
            self.scopes.pop();
            (cond, self.after_block(then_blk, last))
        } else {
            let cond = self.lazy_operand(cond)?;
            self.depth += 1;
            (cond, self.block(then_blk)?)
        };
        let mut else_expr = match else_expr {
            Some(e) => Some(self.ended(e)?),
            None => None,
        };
        self.depth -= 1;
        if !failed.is_empty() {
            let otherwise = else_expr.unwrap_or_else(|| unit(span));
            else_expr = Some(block(failed, otherwise));
        }
        let kind = HirExprKind::If {
            cond: Box::new(cond),
            then_blk: Box::new(then_blk),
            else_expr: else_expr.map(Box::new),
        };
        let value = self.merged(around, hir(kind, ty, span));
        Ok(after(first, value))
    }

    /// The block `b` with the drops `last` at the end.
    fn after_block(&self, b: HirBlock, last: Last) -> HirBlock {
        if last.stmts.is_empty() {
            return b;
        }
        let (ty, span) = (b.ty, b.span);
        self.block_of(Vec::new(), Some(block_expr(b)), last, ty, span)
    }

    /// The value `e` of branches or of a loop. After them the same is in force as `before`, so
    /// this adds what they put into the scopes around them.
    fn merged(&self, before: Option<CleanupId>, e: HirExpr) -> HirExpr {
        let now = self.cleanup();
        if now == before || e.ty == TY_NEVER || !self.cleanups.is_on {
            return e;
        }
        let (stmts, held) = (alloc::vec![HirStmt::Cleanup(now)], None);
        then(e, Last { stmts, held })
    }

    fn match_expr(&mut self, m: HirMatch, ty: TypeId, span: Span) -> Res<HirExpr> {
        let mut out = Vec::new();
        let pats: Vec<&HirPat> = m.arms.iter().map(|a| &a.pat).collect();
        let use_ = Use::of(&pats, self.moves_of(&pats));
        let place = self.place(*m.scrutinee, use_, &mut out)?;
        let around = self.cleanup();
        let of = path(self.sema, &place);
        self.depth += 1;
        let mut arms: Vec<(HirMatchArm, bool)> = Vec::with_capacity(m.arms.len());
        for mut a in m.arms {
            let before = self.awaits.as_ref().map(Vec::len);
            let at = self.push(Kind::Block(None));
            let has_guard = a.guard.is_some();
            let guard = match a.guard {
                Some(g) => Some(self.guard(g)?),
                None => None,
            };
            let waits = before != self.awaits.as_ref().map(Vec::len);
            let mut own = Vec::new();
            if has_guard {
                self.enter(self.cleanup(), &mut own);
            }
            if matches!(a.pat.kind, HirPatKind::Wildcard) {
                let others = arms.iter().filter(|(a, _)| a.guard.is_none());
                let others: Vec<&HirPat> = others.map(|(a, _)| &a.pat).collect();
                self.note_empty(&of, place.ty, &others, &mut own);
            }
            self.take_parts(&a.pat, &place, &of, &mut own);
            let names = a.pat.variables();
            // What the guard has seen by reference moves now.
            for (seen, value) in a.pat.take_guarded() {
                let ty = self.locals[value.0 as usize].ty;
                let part = unary(UnaryOp::Deref, self.variable(seen), ty);
                own.push(let_local(value, part));
            }
            let mut names = names.into_iter();
            names.try_for_each(|id| self.register(id, at, true, &mut own))?;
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
        Ok(after(out, self.merged(around, value)))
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
        self.drop_items(at, 0, &mut failed)?;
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
        self.enter(self.cleanup(), &mut first);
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
        let (of, label) = (place.ty, self.sema.fresh_label_id());
        let ptr = self.pointer_to(place);
        let (ptr_ty, id) = (ptr.ty, self.temp("scrutinee", ptr.ty, span));
        out.push(let_local(id, ptr));
        let place = || unary(UnaryOp::Deref, local(id, ptr_ty, span), of);
        let done = |value: HirExpr| match value.ty {
            TY_NEVER => value,
            _ => {
                let (value, exit) = (Some(Box::new(value)), None);
                hir(HirExprKind::Break { label, value, exit }, TY_NEVER, span)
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
        hir(HirExprKind::labeled(label, choice), ty, span)
    }
}
