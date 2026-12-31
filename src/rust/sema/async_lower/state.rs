//! What a coroutine keeps in its state, and where its body needs each of these places. Two that
//! are never needed at the same time can share memory.
//!
//! The body consists of stretches of text without branches. A place is needed
//!
//! * from where its value can be written first to its last use, on each path between them,
//! * from where something gets its address to the end of its scope, and
//! * where a cleanup is in force that uses it.
//!
//! What is needed while the coroutine waits is in its state. What a panic drops, the coroutine
//! drops as well if it is dropped while it waits.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::hash::HashMap;
use crate::rust::ast::BinOpKind;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::types::{Places, TY_NEVER, TypeKind};

use super::flow::Flow;

/// The numbers of the first and the last place of some parts of the text.
pub(super) type Ranges = Vec<(u32, u32)>;

/// What happens to a variable.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    Use,
    /// It gets a value, or is declared. What it had before is not needed.
    Set,
    /// Something can have its address from here on.
    Lend,
    /// Its scope ends.
    End,
    /// Its flag becomes true. It has a value to drop.
    There,
    /// Its flag becomes false. What drops it later does not run.
    Gone,
}

/// A part of the text that runs as a whole.
pub(super) struct Stretch {
    pub first: u32,
    pub last: u32,
    pub acts: Vec<(u32, LocalId, Act)>,
    /// Those that can follow.
    pub next: Vec<usize>,
}

/// A loop or a block that jumps can leave.
struct Target {
    label: LabelId,
    /// How many scopes are open around it.
    depth: usize,
    /// Where jumps behind it write its value.
    value: Ranges,
    breaks: Ways,
    continues: Ways,
}

/// The ways out to one place, by the stretches that lead there.
#[derive(Default)]
struct Ways {
    /// Those that go on with each part.
    begun: Vec<Vec<usize>>,
    /// Those that go behind all of them.
    left: Vec<usize>,
    /// The variables whose scopes end behind the parts.
    open: BTreeSet<LocalId>,
}

struct Text<'a> {
    sema: &'a Sema,
    stretches: Vec<Stretch>,
    /// The present one, if a path leads here.
    here: Option<usize>,
    /// The number of the present place.
    now: u32,
    /// The place behind the last one where the coroutine waited.
    waited: u32,
    /// The stretches that end where the coroutine waits, with the cleanup in force there.
    waits: Vec<(usize, Option<CleanupId>)>,
    /// The cleanups in force, each from a place on. Branches begin and end with the one in force
    /// before them.
    in_force: Vec<(Option<CleanupId>, u32)>,
    /// The variables that the open scopes declare. The first scope is that of the body.
    scopes: Vec<Vec<LocalId>>,
    is_open: Vec<bool>,
    targets: Vec<Target>,
    returns: Ways,
    /// The variables with flags, by these.
    guards: HashMap<LocalId, LocalId>,
    /// Where values are written to the variables.
    written: Vec<Ranges>,
    awaited: Vec<Places>,
}

/// What a coroutine keeps while it waits, with the parts of the body that need each.
pub(super) struct Kept {
    pub variables: Vec<(LocalId, Places)>,
    /// The futures for which it waits, by the places.
    pub awaited: Vec<Places>,
    /// The captures and the parameters, which the state has anyway.
    pub captures: Vec<Places>,
}

pub(super) fn kept(sema: &Sema, f: &HirFn, meta: &HirAsyncMeta) -> Kept {
    let count = f.locals.len();
    let mut text = Text {
        sema,
        stretches: Vec::new(),
        here: None,
        now: 0,
        waited: 0,
        waits: Vec::new(),
        in_force: Vec::new(),
        scopes: alloc::vec![Vec::new()],
        is_open: alloc::vec![false; count],
        targets: Vec::new(),
        returns: Ways::default(),
        guards: meta.guards.iter().copied().collect(),
        written: alloc::vec![Vec::new(); count],
        awaited: alloc::vec![Places::default(); meta.await_points.len()],
    };
    text.start();
    for (id, _) in &meta.capture_locals {
        text.is_open[id.0 as usize] = true;
        text.written[id.0 as usize].push((0, 0));
    }
    if !meta.await_points.is_empty() {
        text.block(&f.body, None);
        text.leave();
        let returns = core::mem::take(&mut text.returns);
        text.ways_out(&f.returns, returns);
    }
    text.leave();
    let guarded = meta.guards.iter().map(|g| g.1.0);
    let flow = Flow::of(&text.stretches, &f.cleanups, guarded);
    let mut kept = flow.kept(&text.waits);
    let of_state = [meta.self_local, meta.cx_local];
    let captures = meta.capture_locals.iter().map(|c| c.0);
    of_state
        .into_iter()
        .chain(captures.clone())
        .for_each(|id| kept.remove(id.0));
    let variables: Vec<u32> = kept.iter().collect();
    captures.clone().for_each(|id| _ = kept.insert(id.0));
    let needed = flow.places(text.written, &text.stretches, &text.in_force, &kept);
    let mut needed = needed.into_iter().map(Some).collect::<Vec<_>>();
    let mut of = |id: u32| needed[id as usize].take().unwrap_or_default();
    Kept {
        variables: variables
            .into_iter()
            .map(|id| (LocalId(id), of(id)))
            .collect(),
        captures: captures.map(|id| of(id.0)).collect(),
        awaited: text.awaited,
    }
}

impl Ways {
    /// The stretch `here` begins with the part `exit`, or goes behind all parts if there is none.
    fn begin(&mut self, exit: Option<ExitId>, here: Option<usize>, open: Vec<LocalId>) {
        let Some(ExitId(at)) = exit else {
            return self.left.extend(here);
        };
        let at = at as usize;
        if self.begun.len() <= at {
            self.begun.resize_with(at + 1, Vec::new);
        }
        self.begun[at].extend(here);
        self.open.extend(open);
    }
}

impl Text<'_> {
    /// Begins a stretch that no other one leads to.
    fn start(&mut self) {
        let (first, last) = (self.now + 1, self.now);
        let (acts, next) = (Vec::new(), Vec::new());
        self.here = Some(self.stretches.len());
        self.stretches.push(Stretch {
            first,
            last,
            acts,
            next,
        });
    }

    /// Ends the present stretch.
    fn leave(&mut self) -> Option<usize> {
        let here = self.here.take()?;
        self.stretches[here].last = self.now;
        Some(here)
    }

    /// Goes on behind the stretches `from`. No path leads here if there are none.
    fn after(&mut self, from: &[usize]) {
        self.leave();
        if !from.is_empty() {
            self.start();
        }
        for &i in from {
            self.stretches[i].next.extend(self.here);
        }
    }

    /// Paths leave here, to go on behind the stretches in `to`.
    fn fork(&mut self, to: &mut Vec<usize>) {
        if let Some(here) = self.leave() {
            to.push(here);
            self.after(&[here]);
        }
    }

    fn step(&mut self) -> u32 {
        self.now += 1;
        self.now
    }

    /// Where the part of the text begins that comes next.
    fn next(&self) -> u32 {
        self.now + 1
    }

    fn act(&mut self, id: LocalId, act: Act) {
        let at = self.step();
        if let Some(here) = self.here {
            self.stretches[here].acts.push((at, id, act));
        }
    }

    /// The variable gets a value that was written at `written`.
    fn set(&mut self, id: LocalId, written: &[(u32, u32)]) {
        self.act(id, Act::Set);
        let Some(here) = self.here else {
            return;
        };
        let since = written.last().map_or(self.now, |range| range.1);
        let since = since.max(self.stretches[here].first);
        let of_variable = &mut self.written[id.0 as usize];
        of_variable.extend(written);
        of_variable.push((since, self.now));
    }

    /// Notes that a value can be written from `from` to here.
    fn note(&self, to: Option<&mut Ranges>, from: u32) {
        if let Some(to) = to
            && self.here.is_some()
        {
            to.push((from, self.now.max(from)));
        }
    }

    fn lend(&mut self, place: &HirExpr) {
        if let Some(id) = variable_of(place) {
            self.act(id, Act::Lend);
        }
    }

    /// The variable `id` gets the value `e`, which matters if it is the flag of another one.
    fn flag(&mut self, id: LocalId, e: &HirExpr) {
        if let (Some(&of), HirExprKind::BoolLit(is_there)) = (self.guards.get(&id), &e.kind) {
            self.act(of, if *is_there { Act::There } else { Act::Gone });
        }
    }

    /// The variables of `p` are declared here, and get values that were written at `written`.
    fn declared(&mut self, p: &HirPat, written: Option<&[(u32, u32)]>) {
        for id in p.variables() {
            // It is declared where its scope begins, and again where it gets a value.
            let is_open = core::mem::replace(&mut self.is_open[id.0 as usize], true);
            if !is_open && let Some(scope) = self.scopes.last_mut() {
                scope.push(id);
            }
            match written {
                Some(written) => self.set(id, written),
                None if is_open => {}
                None => self.act(id, Act::Set),
            }
        }
    }

    /// Visits a scope, and returns the variables that it declares.
    fn scope(&mut self, f: impl FnOnce(&mut Self)) -> Vec<LocalId> {
        self.scopes.push(Vec::new());
        f(self);
        let ids = self.scopes.pop().unwrap_or_default();
        self.end(&ids);
        for id in &ids {
            self.is_open[id.0 as usize] = false;
        }
        ids
    }

    fn end(&mut self, ids: &[LocalId]) {
        ids.iter().for_each(|id| self.act(*id, Act::End));
    }

    fn target(&mut self, label: LabelId) {
        self.targets.push(Target {
            label,
            depth: self.scopes.len(),
            value: Vec::new(),
            breaks: Ways::default(),
            continues: Ways::default(),
        });
    }

    /// Goes on behind the innermost target, which `exits` leave. Its value can be written at `to`.
    fn behind(&mut self, exits: &HirExits, to: Option<&mut Ranges>) {
        let here = self.leave();
        let Some(mut target) = self.targets.pop() else {
            return;
        };
        let mut left = self.ways_out(exits, target.breaks);
        left.extend(here);
        self.after(&left);
        if let Some(to) = to {
            to.append(&mut target.value);
        }
    }

    /// Leaves the scopes in the target `label`, by the part `exit` of the ways out if there is
    /// one. Returns the target.
    fn jump(&mut self, label: LabelId, is_turn: bool, exit: Option<ExitId>) -> &mut Target {
        let at = self.targets.iter().rposition(|t| t.label == label);
        let at = at.expect("a jump names a block around it");
        let open = self.scopes[self.targets[at].depth..].concat();
        if exit.is_none() {
            self.end(&open);
        }
        let here = self.leave();
        let target = &mut self.targets[at];
        let ways = match is_turn {
            true => &mut target.continues,
            false => &mut target.breaks,
        };
        ways.begin(exit, here, open);
        target
    }

    /// Visits the ways out. Returns the stretches behind them.
    fn ways_out(&mut self, exits: &HirExits, mut ways: Ways) -> Vec<usize> {
        ways.begun.resize_with(exits.list.len(), Vec::new);
        let mut last = Vec::new();
        for (i, exit) in exits.list.iter().enumerate().rev() {
            let from = core::mem::take(&mut ways.begun[i]);
            if from.is_empty() {
                continue;
            }
            self.after(&from);
            self.block(&exit.block, None);
            let here = self.leave();
            match exit.next {
                Some(id) => ways.begun[id.0 as usize].extend(here),
                None => last.extend(here),
            }
        }
        if !last.is_empty() {
            self.after(&last);
            ways.open.iter().for_each(|id| self.act(*id, Act::End));
            ways.left.extend(self.leave());
        }
        ways.left
    }

    /// Visits a block, and notes in `to` where its value can be written.
    fn block(&mut self, b: &HirBlock, to: Option<&mut Ranges>) {
        self.scope(|s| {
            b.stmts.iter().for_each(|stmt| s.statement(stmt));
            if let Some(e) = &b.tail {
                s.expr(e, to);
            }
        });
    }

    fn statement(&mut self, stmt: &HirStmt) {
        let mut written = Vec::new();
        match stmt {
            HirStmt::Let { pat, init, .. } => {
                if let Some(e) = init {
                    self.expr(e, Some(&mut written));
                    if pat.borrows() {
                        self.lend(e);
                    }
                }
                self.declared(pat, init.is_some().then_some(&written));
                if let (HirPatKind::Binding { local, .. }, Some(e)) = (&pat.kind, init) {
                    self.flag(*local, e);
                }
            }
            HirStmt::LetElse(l) => {
                self.expr(&l.init, Some(&mut written));
                let here = Vec::from_iter(self.leave());
                self.after(&here);
                self.block(&l.otherwise, None);
                self.after(&here);
                if l.pat.borrows() {
                    self.lend(&l.init);
                }
                self.declared(&l.pat, Some(&written));
            }
            HirStmt::Expr { expr, .. } => self.expr(expr, None),
            HirStmt::Cleanup(id) => self.enter(*id),
        }
    }

    fn cleanup(&self) -> Option<CleanupId> {
        self.in_force.last().and_then(|f| f.0)
    }

    fn enter(&mut self, id: Option<CleanupId>) {
        if self.cleanup() != id {
            self.in_force.push((id, self.next()));
        }
    }

    /// Visits an expression, and notes in `to` where its value can be written. While the
    /// coroutine waits, a value that is not complete is in variables.
    fn expr(&mut self, e: &HirExpr, to: Option<&mut Ranges>) {
        self.parts_of(e, to.filter(|_| e.ty != TY_NEVER));
        // An address of a place with this type can be taken.
        if e.ty == TY_NEVER && !e.is_place() {
            self.leave();
        }
    }

    fn parts_of(&mut self, e: &HirExpr, mut to: Option<&mut Ranges>) {
        use HirExprKind as K;
        let (from, waited) = (self.next(), self.waited);
        match &e.kind {
            K::Local(id) => self.act(*id, Act::Use),
            K::Assign { lhs, rhs } if let K::Local(id) = lhs.kind => {
                let mut written = Vec::new();
                self.expr(rhs, Some(&mut written));
                self.set(id, &written);
                return self.flag(id, rhs);
            }
            K::Await(a) => {
                let mut place = Vec::new();
                self.expr(&a.into_fut, Some(&mut place));
                let (at, around) = (self.step(), self.cleanup());
                let here = Vec::from_iter(self.leave());
                self.waits.extend(here.iter().map(|&i| (i, around)));
                // Nothing follows this.
                self.after(&here);
                self.block(&a.cancel, None);
                self.after(&here);
                self.enter(around);
                place.push((at, self.step()));
                self.awaited[a.await_idx as usize] = place.into();
                self.waited = self.step();
                return self.note(to, self.waited);
            }
            K::Block(block) => return self.block(block, to),
            K::Labeled(l) => {
                let around = self.cleanup();
                self.target(l.label);
                self.block(&l.block, to.as_deref_mut());
                self.behind(&l.breaks, to);
                return self.enter(around);
            }
            K::Loop(l) => {
                let (before, around) = (Vec::from_iter(self.leave()), self.cleanup());
                self.after(&before);
                let head = self.here;
                self.target(l.label);
                self.block(&l.body, None);
                let mut again = Vec::from_iter(self.leave());
                if let Some(target) = self.targets.last_mut() {
                    let ways = core::mem::take(&mut target.continues);
                    again.extend(self.ways_out(&l.continues, ways));
                }
                for i in again {
                    self.stretches[i].next.extend(head);
                }
                self.behind(&l.breaks, to);
                return self.enter(around);
            }
            K::Break { label, value, exit } => {
                let mut written = Vec::new();
                if let Some(e) = value {
                    self.expr(e, Some(&mut written));
                }
                let target = self.jump(*label, false, *exit);
                target.value.append(&mut written);
                return;
            }
            K::Continue { label, exit } => {
                self.jump(*label, true, *exit);
                return;
            }
            K::Return { value, exit } => {
                if let Some(e) = value {
                    self.expr(e, None);
                    self.is_read(e);
                }
                let here = self.leave();
                return self.returns.begin(*exit, here, Vec::new());
            }
            K::Then(t) => {
                self.expr(&t.value, to.as_deref_mut());
                let last = self.next();
                self.block(&t.last, None);
                self.is_read(&t.value);
                return self.note(to, last);
            }
            K::Scope(e) | K::Extended(e) => return self.expr(e, to),
            K::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let (mut fails, around) = (Vec::new(), self.cleanup());
                let ids = self.scope(|s| {
                    s.condition(cond, &mut fails);
                    s.block(then_blk, to.as_deref_mut());
                });
                let mut done = Vec::from_iter(self.leave());
                self.after(&fails);
                self.enter(around);
                self.end(&ids);
                if let Some(e) = else_expr {
                    self.expr(e, to);
                }
                done.extend(self.leave());
                self.after(&done);
                return self.enter(around);
            }
            K::Let(_) => {
                let mut done = Vec::new();
                self.condition(e, &mut done);
                done.extend(self.leave());
                self.after(&done);
            }
            K::Binary {
                op: BinOpKind::LogAnd | BinOpKind::LogOr,
                lhs,
                rhs,
            } => {
                let mut done = Vec::new();
                self.expr(lhs, None);
                self.fork(&mut done);
                self.expr(rhs, None);
                done.extend(self.leave());
                self.after(&done);
            }
            K::Match(m) => return self.match_expr(m, to),
            // A destructor does not keep the address.
            K::CallDirect { callee, args } if self.sema.drop_glue_fn_ids.contains(callee) => {
                args.iter().for_each(|a| self.dropped(a));
            }
            K::InlineAsm(a) => {
                e.each_part(&mut |part| {
                    if let HirPart::Expr(e) = part {
                        self.expr(e, None);
                    }
                });
                let (here, around) = (Vec::from_iter(self.leave()), self.cleanup());
                let mut done = here.clone();
                for label in &a.labels {
                    self.after(&here);
                    self.block(label, None);
                    done.extend(self.leave());
                    self.enter(around);
                }
                self.after(&done);
            }
            _ => {
                if let K::Unary { op, expr } = &e.kind
                    && op.is_borrow()
                {
                    self.lend(expr);
                }
                let mut parts = Vec::new();
                e.each_part(&mut |part| match part {
                    HirPart::Expr(e) => {
                        self.expr(e, None);
                        parts.push(e);
                    }
                    HirPart::Block(_) | HirPart::Pat(_) | HirPart::Held(_) => {
                        unreachable!("only what is above has branches and names")
                    }
                });
                // An operand can be read when all of them are evaluated.
                if parts.len() > 1 {
                    parts.into_iter().for_each(|e| self.is_read(e));
                }
            }
        }
        // A function writes its result when all arguments are known.
        let is_later = self.waited != waited && e.is_call();
        self.note(to, if is_later { self.waited } else { from });
    }

    /// The value of `e`, which was evaluated before, is read here.
    fn is_read(&mut self, e: &HirExpr) {
        let is_scalar = matches!(
            self.sema.types.get(e.ty),
            TypeKind::Unit
                | TypeKind::Bool
                | TypeKind::Char
                | TypeKind::Int(_)
                | TypeKind::Float(_)
        );
        if let Some(id) = source_of(e).filter(|_| !is_scalar) {
            self.act(id, Act::Use);
        }
    }

    /// Visits a condition, and adds the stretches after which it does not hold to `fails`.
    fn condition(&mut self, e: &HirExpr, fails: &mut Vec<usize>) {
        match &e.kind {
            HirExprKind::Binary { op, lhs, rhs } if *op == BinOpKind::LogAnd => {
                self.condition(lhs, fails);
                self.condition(rhs, fails);
            }
            HirExprKind::Let(l) => {
                let mut written = Vec::new();
                self.expr(&l.scrutinee, Some(&mut written));
                self.fork(fails);
                if l.pat.borrows() {
                    self.lend(&l.scrutinee);
                }
                self.declared(&l.pat, Some(&written));
                self.block(&l.then, None);
            }
            HirExprKind::Scope(e) | HirExprKind::Extended(e) => self.condition(e, fails),
            HirExprKind::Block(block) if let Some(e) = &block.tail => {
                block.stmts.iter().for_each(|s| self.statement(s));
                self.condition(e, fails);
            }
            _ => {
                self.expr(e, None);
                self.fork(fails);
            }
        }
    }

    fn match_expr(&mut self, m: &HirMatch, mut to: Option<&mut Ranges>) {
        self.expr(&m.scrutinee, None);
        let (of, around) = (variable_of(&m.scrutinee), self.cleanup());
        let (mut next, mut done) = (Vec::from_iter(self.leave()), Vec::new());
        let mut before = Vec::new();
        for arm in &m.arms {
            self.after(&next);
            self.end(&before);
            next.clear();
            self.fork(&mut next);
            before = self.scope(|s| {
                let from = s.next();
                if arm.pat.borrows() {
                    s.lend(&m.scrutinee);
                }
                s.declared(&arm.pat, Some(&[(from, from)]));
                // The names of the arm get the parts of the value one by one.
                of.into_iter().for_each(|id| s.act(id, Act::Use));
                // The next arms can follow the guard.
                if let Some(guard) = &arm.guard {
                    s.condition(guard, &mut next);
                }
                s.enter(around);
                s.expr(&arm.body, to.as_deref_mut());
                let is_dropped = |p: &HirPat| {
                    let by_drop = BindBy::Dropped;
                    matches!(p.kind, HirPatKind::Binding { by, .. } if by == by_drop)
                };
                let of = of.filter(|_| arm.pat.any(&mut |p| is_dropped(p)));
                of.into_iter().for_each(|id| s.act(id, Act::Use));
            });
            done.extend(self.leave());
            self.enter(around);
        }
        self.after(&done);
    }

    fn dropped(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Cast { expr } | HirExprKind::Unary { expr, .. } => self.dropped(expr),
            _ => self.expr(e, None),
        }
    }
}

/// The variable that the place `e` is in.
fn variable_of(e: &HirExpr) -> Option<LocalId> {
    match &e.kind {
        HirExprKind::Local(id) => Some(*id),
        HirExprKind::Field { base, .. }
        | HirExprKind::UnionField { base, .. }
        | HirExprKind::Index { base, .. } => variable_of(base),
        _ => None,
    }
}

/// The variable that can still have the value of `e` after its evaluation.
fn source_of(e: &HirExpr) -> Option<LocalId> {
    match &e.kind {
        HirExprKind::Move(e)
        | HirExprKind::Transmute(e)
        | HirExprKind::Scope(e)
        | HirExprKind::Extended(e)
        | HirExprKind::Cast { expr: e } => source_of(e),
        HirExprKind::Then(t) => source_of(&t.value),
        HirExprKind::Block(block) => source_of(block.tail.as_ref()?),
        HirExprKind::Labeled(l) => source_of(l.block.tail.as_ref()?),
        _ => variable_of(e),
    }
}
