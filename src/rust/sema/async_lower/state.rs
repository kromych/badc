//! What a coroutine keeps in its state, and which part of its body needs each of these places.
//! Two that are never needed at the same time can share memory.
//!
//! The analysis follows the paths through the body: a variable is kept if a path uses it after
//! the coroutine waited, or waits while something can have its address. What a panic drops, the
//! coroutine drops as well if it is dropped while it waits. Only the flags that say what is
//! still there can have no other use than a cleanup.
//!
//! The part that needs a place is an interval in the order of the text. That of a variable
//! starts where its value can be written first, and ends with its last use, or with its scope if
//! its address was taken. A loop needs all of what it uses from outside in each turn.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::rust::ast::BinOpKind;
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::types::{Extent, TY_NEVER};

/// The time between two waits, as a path through the body sees it.
type Epoch = u32;

/// What a path knows of a variable.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Flow {
    /// When it was used or got its value last.
    seen: Option<Epoch>,
    /// Something can have its address, to the end of its scope.
    is_borrowed: bool,
}

impl Flow {
    /// What is known if both can hold.
    fn or(self, other: Flow) -> Flow {
        Flow {
            // The older one, which is another time than the present one.
            seen: match (self.seen, other.seen) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            },
            is_borrowed: self.is_borrowed || other.is_borrowed,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Declared {
    #[default]
    Never,
    /// In the open scope with this depth.
    Inside(usize),
    /// Another turn of a loop can declare it again.
    Before,
}

#[derive(Clone, Default)]
struct Variable {
    flow: Flow,
    declared: Declared,
    /// No statement declares it, so it belongs to the whole body.
    is_unscoped: bool,
    is_capture: bool,
    /// A cleanup tests it, which can run at any point of its scope.
    is_tested: bool,
    is_kept: bool,
    /// Its address was taken on one path at least.
    was_borrowed: bool,
    needed: Option<Extent>,
}

/// The end of a path that left the main line of the text.
struct End {
    epoch: Epoch,
    /// How many changes the main line had seen when the path left it.
    from: usize,
    /// What the path changed.
    changed: BTreeMap<LocalId, Flow>,
}

/// Paths that meet again.
#[derive(Default)]
struct Paths {
    /// Those that go on.
    ends: Vec<End>,
    /// What the others changed that is declared around the loop or block that they can leave.
    left: Vec<(LocalId, Flow)>,
}

struct Uses<'a> {
    sema: &'a Sema,
    epoch: Epoch,
    last_epoch: Epoch,
    /// Whether a path leads here.
    is_reached: bool,
    /// The present place in the text.
    now: u32,
    /// The place behind the last one where the coroutine waited.
    waited: u32,
    variables: Vec<Variable>,
    /// The variables that the open scopes declare. The first scope is that of the body.
    scopes: Vec<Vec<LocalId>>,
    /// How many scopes are open around the innermost loop or block that a jump can leave.
    around_target: usize,
    /// What the changed variables were before.
    changes: Vec<(LocalId, Flow)>,
    awaited: Vec<Extent>,
}

/// What a coroutine keeps while it waits, with the parts of the body that need each.
pub(super) struct Kept {
    pub variables: Vec<(LocalId, Extent)>,
    /// The futures for which it waits, by the places.
    pub awaited: Vec<Extent>,
    /// The captures and the parameters, which the state has anyway.
    pub captures: Vec<Extent>,
}

pub(super) fn kept(sema: &Sema, f: &HirFn, meta: &HirAsyncMeta) -> Kept {
    let mut uses = Uses {
        sema,
        epoch: 0,
        last_epoch: 0,
        is_reached: true,
        now: 0,
        waited: 0,
        variables: alloc::vec![Variable::default(); f.locals.len()],
        scopes: alloc::vec![Vec::new()],
        around_target: 0,
        changes: Vec::new(),
        awaited: alloc::vec![Extent::default(); meta.await_points.len()],
    };
    for (id, _) in &meta.capture_locals {
        uses.capture(*id);
    }
    for cleanup in &f.cleanups {
        cleanup.block.any(&mut |e| {
            if let HirExprKind::If { cond, .. } = &e.kind
                && let HirExprKind::Local(id) = cond.kind
            {
                uses.variable(id).is_tested = true;
            }
            false
        });
    }
    if !meta.await_points.is_empty() {
        uses.block(&f.body);
    }
    let whole = Extent {
        from: 0,
        to: uses.now,
    };
    let needed = |v: &Variable| {
        let ends = !v.is_unscoped && !(v.is_capture && v.was_borrowed);
        v.needed.filter(|_| ends).unwrap_or(whole)
    };
    let of_state = [meta.self_local, meta.cx_local];
    let kept = f.locals.iter().zip(&uses.variables);
    let kept = kept.filter(|(l, v)| v.is_kept && !v.is_capture && !of_state.contains(&l.id));
    let variables = kept.map(|(l, v)| (l.id, needed(v))).collect();
    let captures = meta.capture_locals.iter();
    let captures = captures.map(|(id, _)| needed(&uses.variables[id.0 as usize]));
    Kept {
        variables,
        captures: captures.collect(),
        awaited: uses.awaited,
    }
}

fn waits(b: &HirBlock) -> bool {
    b.any(&mut |e| matches!(e.kind, HirExprKind::Await(_)))
}

impl Uses<'_> {
    fn variable(&mut self, id: LocalId) -> &mut Variable {
        &mut self.variables[id.0 as usize]
    }

    fn step(&mut self) -> u32 {
        self.now += 1;
        self.now
    }

    /// Where the part of the text begins that comes next.
    fn next(&self) -> u32 {
        self.now + 1
    }

    fn new_epoch(&mut self) {
        self.last_epoch += 1;
        self.epoch = self.last_epoch;
    }

    fn change(&mut self, id: LocalId, flow: Flow) {
        if !self.is_reached {
            return;
        }
        let before = core::mem::replace(&mut self.variable(id).flow, flow);
        if before != flow {
            self.changes.push((id, before));
        }
    }

    /// The variable has its value from the beginning.
    fn capture(&mut self, id: LocalId) {
        *self.variable(id) = Variable {
            flow: Flow {
                seen: Some(self.epoch),
                is_borrowed: false,
            },
            declared: Declared::Inside(0),
            is_capture: true,
            needed: Some(Extent::default()),
            ..Variable::default()
        };
        self.scopes[0].push(id);
    }

    /// The variable is needed from `from` to here.
    fn needs(&mut self, id: LocalId, from: u32) {
        let to = self.now;
        let v = self.variable(id);
        let n = v.needed.unwrap_or(Extent { from, to });
        v.needed = Some(Extent {
            from: n.from.min(from),
            to: n.to.max(to),
        });
        if v.declared == Declared::Never {
            (v.declared, v.is_unscoped) = (Declared::Inside(0), true);
            self.scopes[0].push(id);
        }
    }

    fn used(&mut self, id: LocalId) {
        let (now, epoch) = (self.step(), self.epoch);
        self.needs(id, now);
        let v = self.variable(id);
        v.is_kept |= v.flow.seen.is_some_and(|seen| seen != epoch);
        let mut flow = v.flow;
        flow.seen = Some(epoch);
        self.change(id, flow);
    }

    /// The variable gets a value here, whatever it had before. It can be written from `from` on.
    fn set(&mut self, id: LocalId, from: u32) {
        self.needs(id, from);
        let mut flow = self.variable(id).flow;
        flow.seen = Some(self.epoch);
        self.change(id, flow);
    }

    /// The variables of `p` are declared here. If they get values, these can be written from
    /// `from` on.
    fn declared(&mut self, p: &HirPat, from: Option<u32>) {
        self.step();
        let depth = self.scopes.len() - 1;
        for id in p.variables() {
            // It is declared where its scope begins, and again where it gets a value.
            if !matches!(self.variable(id).declared, Declared::Inside(_)) {
                self.variable(id).declared = Declared::Inside(depth);
                self.scopes[depth].push(id);
                let is_borrowed = self.variable(id).is_tested;
                self.variable(id).was_borrowed |= is_borrowed;
                let seen = None;
                self.change(id, Flow { seen, is_borrowed });
            }
            from.into_iter().for_each(|from| self.set(id, from));
        }
    }

    /// Visits what `f` does as a scope.
    fn scope<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.scopes.push(Vec::new());
        let r = f(self);
        let now = self.step();
        for id in self.scopes.pop().unwrap_or_default() {
            if self.variable(id).was_borrowed {
                self.needs(id, now);
            }
            self.variable(id).declared = Declared::Before;
        }
        r
    }

    /// Something keeps the address of the place `e`.
    fn borrowed(&mut self, e: &HirExpr) {
        if let Some(id) = variable_of(e) {
            self.variable(id).was_borrowed = true;
            let mut flow = self.variable(id).flow;
            flow.is_borrowed = true;
            self.change(id, flow);
        }
    }

    fn wait(&mut self) {
        for id in self.scopes.iter().flatten() {
            let v = &mut self.variables[id.0 as usize];
            v.is_kept |= v.flow.is_borrowed;
        }
        self.new_epoch();
    }

    /// A path leaves the main line here and changes nothing.
    fn leaves(&self, paths: &mut Paths) {
        if self.is_reached {
            paths.ends.push(End {
                epoch: self.epoch,
                from: self.changes.len(),
                changed: BTreeMap::new(),
            });
        }
    }

    /// Visits a path that leaves the main line here, and goes back to it.
    fn path<R>(&mut self, paths: &mut Paths, f: impl FnOnce(&mut Self) -> R) -> R {
        let (from, start, is_reached) = (self.changes.len(), self.epoch, self.is_reached);
        let r = f(self);
        let mut changed = BTreeMap::new();
        for (id, before) in self.changes.split_off(from).into_iter().rev() {
            let v = &mut self.variables[id.0 as usize];
            changed.entry(id).or_insert(v.flow);
            v.flow = before;
        }
        if self.is_reached {
            let epoch = self.epoch;
            paths.ends.push(End {
                epoch,
                from,
                changed,
            });
        } else {
            let (variables, target) = (&self.variables, self.around_target);
            let is_around = |id: LocalId| {
                let declared = variables[id.0 as usize].declared;
                matches!(declared, Declared::Inside(depth) if depth < target)
            };
            paths
                .left
                .extend(changed.into_iter().filter(|(id, _)| is_around(*id)));
        }
        (self.epoch, self.is_reached) = (start, is_reached);
        r
    }

    /// Goes on where the paths meet, and not on the main line.
    fn join(&mut self, paths: Paths) {
        let Paths { ends, left } = paths;
        let first = ends.iter().map(|end| end.from).min();
        let first = first.unwrap_or(self.changes.len());
        // What the main line changed since a path left it.
        let main = self.changes[first..].to_vec();
        self.is_reached = !ends.is_empty();
        if ends.iter().any(|end| end.epoch != self.epoch) {
            self.new_epoch();
        }
        let present = self.epoch;
        let of_ends = ends.iter().flat_map(|end| end.changed.keys());
        let ids: BTreeSet<LocalId> = of_ends.chain(main.iter().map(|c| &c.0)).copied().collect();
        for id in ids {
            let now = self.variable(id).flow;
            let at_end = |end: &End| {
                let mut flow = end.changed.get(&id).copied().unwrap_or_else(|| {
                    let mut later = main[end.from - first..].iter();
                    later.find(|c| c.0 == id).map_or(now, |c| c.1)
                });
                if flow.seen == Some(end.epoch) {
                    flow.seen = Some(present);
                }
                flow
            };
            if let Some(flow) = ends.iter().map(at_end).reduce(Flow::or) {
                self.change(id, flow);
            }
        }
        self.can_have_changed(left);
    }

    fn can_have_changed(&mut self, variables: Vec<(LocalId, Flow)>) {
        for (id, flow) in variables {
            let flow = self.variable(id).flow.or(flow);
            self.change(id, flow);
        }
    }

    /// Visits something that only some paths evaluate.
    fn perhaps(&mut self, f: impl FnOnce(&mut Self)) {
        let mut paths = Paths::default();
        self.leaves(&mut paths);
        self.path(&mut paths, f);
        self.join(paths);
    }

    /// Visits a loop or a block that a jump can leave.
    fn target(&mut self, f: impl FnOnce(&mut Self)) {
        let (before, is_reached) = (self.last_epoch, self.is_reached);
        let open = self.scopes.len();
        let around = core::mem::replace(&mut self.around_target, open);
        f(self);
        (self.around_target, self.is_reached) = (around, is_reached);
        if self.last_epoch != before {
            self.new_epoch();
        }
    }

    fn block(&mut self, b: &HirBlock) {
        self.block_into(b);
    }

    /// Visits a block, and returns where its value can be written first.
    fn block_into(&mut self, b: &HirBlock) -> u32 {
        self.scope(|s| {
            b.stmts.iter().for_each(|stmt| s.statement(stmt));
            match &b.tail {
                Some(e) => s.expr_into(e),
                None => s.next(),
            }
        })
    }

    fn statement(&mut self, stmt: &HirStmt) {
        match stmt {
            HirStmt::Let { pat, init, .. } => {
                let from = init.as_ref().map(|e| self.matched(e, pat));
                self.declared(pat, from);
            }
            HirStmt::LetElse(l) => {
                let from = self.matched(&l.init, &l.pat);
                let mut paths = Paths::default();
                self.path(&mut paths, |s| s.block(&l.otherwise));
                self.can_have_changed(paths.left);
                self.declared(&l.pat, Some(from));
            }
            HirStmt::Expr { expr, .. } => self.expr(expr),
            HirStmt::Cleanup(_) => {}
        }
    }

    /// Visits the value `e` that `p` takes apart, and returns where its parts can be written
    /// first.
    fn matched(&mut self, e: &HirExpr, p: &HirPat) -> u32 {
        if p.borrows() {
            self.borrowed(e);
        }
        self.expr_into(e)
    }

    fn expr(&mut self, e: &HirExpr) {
        self.expr_into(e);
    }

    /// Visits an expression, and returns where its value can be written first to the place that
    /// is its destination. While the coroutine waits, a value that is not complete is in
    /// variables.
    fn expr_into(&mut self, e: &HirExpr) -> u32 {
        let from = self.value(e);
        self.is_reached &= e.ty != TY_NEVER;
        from
    }

    fn value(&mut self, e: &HirExpr) -> u32 {
        let (start, waited) = (self.next(), self.waited);
        match &e.kind {
            HirExprKind::Local(id) => {
                self.used(*id);
                return start;
            }
            HirExprKind::Assign { lhs, rhs } if let HirExprKind::Local(id) = lhs.kind => {
                let from = self.expr_into(rhs);
                self.step();
                self.set(id, from);
                return start;
            }
            HirExprKind::Await(a) => {
                let from = self.expr_into(&a.into_fut);
                self.wait();
                // Nothing follows this.
                self.path(&mut Paths::default(), |s| s.block(&a.cancel));
                let to = self.step();
                self.awaited[a.await_idx as usize] = Extent { from, to };
                self.waited = self.step();
                return self.waited;
            }
            HirExprKind::Block {
                label_id: None,
                block,
            } => return self.block_into(block),
            HirExprKind::Block { block, .. } => {
                self.target(|s| s.block(block));
                return start;
            }
            HirExprKind::Loop { body, .. } => {
                self.target(|s| s.turns(body));
                return start;
            }
            HirExprKind::Then(t) => {
                let from = self.expr_into(&t.value);
                self.block(&t.last);
                return from;
            }
            HirExprKind::Scope(e) | HirExprKind::Extended(e) => return self.expr_into(e),
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let (mut paths, mut fails) = (Paths::default(), Paths::default());
                let from = self.scope(|s| {
                    s.condition(cond, &mut fails);
                    s.path(&mut paths, |s| s.block_into(then_blk))
                });
                self.join(fails);
                let other = self.path(&mut paths, |s| Some(s.expr_into(else_expr.as_ref()?)));
                self.join(paths);
                return other.map_or(from, |other| from.min(other));
            }
            HirExprKind::Let(l) => {
                let from = self.matched(&l.scrutinee, &l.pat);
                self.perhaps(|s| {
                    s.declared(&l.pat, Some(from));
                    s.block(&l.then);
                });
                return start;
            }
            HirExprKind::Binary {
                op: BinOpKind::LogAnd | BinOpKind::LogOr,
                lhs,
                rhs,
            } => {
                self.expr(lhs);
                self.perhaps(|s| s.expr(rhs));
                return start;
            }
            HirExprKind::Match(m) => return self.match_expr(m).unwrap_or(start),
            HirExprKind::Unary { op, expr } if op.is_borrow() => self.borrowed(expr),
            // A destructor does not keep the address.
            HirExprKind::CallDirect { callee, args }
                if self.sema.drop_glue_fn_ids.contains(callee) =>
            {
                args.iter().for_each(|a| self.dropped(a));
                return start;
            }
            _ => {}
        }
        e.each_part(&mut |part| match part {
            HirPart::Expr(e) => self.expr(e),
            HirPart::Block(b) => self.block(b),
            HirPart::Pat(p) => self.declared(p, Some(start)),
        });
        // A function writes its result when all arguments are known.
        match self.waited != waited && e.is_call() {
            true => self.waited,
            false => start,
        }
    }

    /// Visits a condition, and notes the paths on which it does not hold.
    fn condition(&mut self, e: &HirExpr, fails: &mut Paths) {
        match &e.kind {
            HirExprKind::Binary { op, lhs, rhs } if *op == BinOpKind::LogAnd => {
                self.condition(lhs, fails);
                self.condition(rhs, fails);
            }
            HirExprKind::Let(l) => {
                let from = self.matched(&l.scrutinee, &l.pat);
                self.leaves(fails);
                self.declared(&l.pat, Some(from));
                self.block(&l.then);
            }
            HirExprKind::Scope(e) | HirExprKind::Extended(e) => self.condition(e, fails),
            _ => {
                self.expr(e);
                self.leaves(fails);
            }
        }
    }

    /// The body of a loop. What one turn leaves, the next one can use.
    fn turns(&mut self, body: &HirBlock) {
        let (start, waited, is_reached) = (self.step(), self.waited, self.is_reached);
        if waits(body) {
            self.block(body);
            (self.now, self.waited, self.is_reached) = (start, waited, is_reached);
            // The turn can have ended at several places.
            self.new_epoch();
        }
        self.block(body);
        let end = self.step();
        for id in self.scopes.iter().flatten() {
            let needed = &mut self.variables[id.0 as usize].needed;
            if let Some(needed) = needed.as_mut().filter(|n| n.to >= start) {
                (needed.from, needed.to) = (needed.from.min(start), end);
            }
        }
    }

    fn match_expr(&mut self, m: &HirMatch) -> Option<u32> {
        if m.arms.iter().any(|a| a.pat.borrows()) {
            self.borrowed(&m.scrutinee);
        }
        self.expr(&m.scrutinee);
        let of = variable_of(&m.scrutinee);
        let (mut paths, mut first) = (Paths::default(), None);
        for arm in &m.arms {
            let from = self.scope(|s| {
                let start = s.next();
                s.declared(&arm.pat, Some(start));
                // The names of the arm get the parts of the value one by one.
                of.iter().for_each(|&id| s.needs(id, start));
                // The next arms can follow the guard.
                arm.guard.iter().for_each(|e| s.expr(e));
                s.path(&mut paths, |s| s.expr_into(&arm.body))
            });
            first = Some(first.map_or(from, |first: u32| first.min(from)));
        }
        self.join(paths);
        first
    }

    fn dropped(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Cast { expr } | HirExprKind::Unary { expr, .. } => self.dropped(expr),
            _ => self.expr(e),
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
