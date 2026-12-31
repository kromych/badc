//! Decides at compile time whether a value is still there, where all paths through the function
//! agree. Its drop is then unconditional or gone, and a panic skips the cleanup of a value that
//! is gone. A flag is left where paths differ.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::hash::{HashMap, HashSet};
use crate::rust::ast::BinOpKind;
use crate::rust::hir::*;
use crate::rust::sema::lower::{block, hir};
use crate::rust::span::Span;
use crate::rust::types::{TY_NEVER, TY_UNIT};

use super::scopes::{can_only_overflow, is_quiet, only_computes};

/// What the flags can be at a point of the function: two bits for each, by its number.
#[derive(Debug, Clone)]
struct Facts(Vec<u64>);

const IS_FALSE: u64 = 1;
const IS_TRUE: u64 = 2;

impl Facts {
    fn get(&self, flag: u32) -> u64 {
        self.0[flag as usize / 32] >> (flag % 32 * 2) & 3
    }

    fn set(&mut self, flag: u32, bits: u64) {
        let word = &mut self.0[flag as usize / 32];
        let shift = flag % 32 * 2;
        *word = *word & !(3 << shift) | bits << shift;
    }

    /// Adds what holds on another path. True if that is new.
    fn add(&mut self, other: &Facts) -> bool {
        let mut is_new = false;
        for (word, other) in self.0.iter_mut().zip(&other.0) {
            is_new |= *other & !*word != 0;
            *word |= other;
        }
        is_new
    }
}

/// Adds the facts of a path that ends at the same place, if one leads there.
fn meet(at: &mut Option<Facts>, path: Option<&Facts>) -> bool {
    match (at, path) {
        (_, None) => false,
        (Some(at), Some(path)) => at.add(path),
        (at, Some(path)) => {
            *at = Some(path.clone());
            true
        }
    }
}

/// A loop or a block that jumps can leave. Only a loop has another turn.
struct Target<'a> {
    label: LabelId,
    breaks: Ways<'a>,
    continues: Option<Ways<'a>>,
}

/// The ways out to one place.
struct Ways<'a> {
    exits: &'a HirExits,
    /// What holds where each part of them begins.
    begun: Vec<Option<Facts>>,
    /// What holds behind them.
    left: Option<Facts>,
}

impl<'a> Ways<'a> {
    fn new(exits: &'a HirExits) -> Self {
        Ways {
            exits,
            begun: alloc::vec![None; exits.list.len()],
            left: None,
        }
    }

    /// Adds the facts of a path that goes on with the part `at`, or behind the ways.
    fn meet(&mut self, at: Option<ExitId>, path: &Facts) {
        let to = match at {
            Some(id) => &mut self.begun[id.0 as usize],
            None => &mut self.left,
        };
        meet(to, Some(path));
    }
}

/// What a jump leaves.
#[derive(Clone, Copy)]
enum Out {
    Function,
    Block(LabelId),
    Turn(LabelId),
}

/// What a panic runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InForce {
    /// With all values in scope.
    full: Option<CleanupId>,
    /// Without the innermost ones that are gone.
    now: Option<CleanupId>,
}

/// An expression or a block by its address, which stays the same until it is changed.
type At = *const ();

fn at<T>(node: &T) -> At {
    core::ptr::from_ref(node).cast()
}

struct Known<'a> {
    flags: &'a HashMap<LocalId, u32>,
    checks_overflow: bool,
    cleanups: &'a [HirCleanup],
    now: Option<Facts>,
    targets: Vec<Target<'a>>,
    returns: Ways<'a>,
    in_force: InForce,
    /// What the flags can be when a panic runs a cleanup.
    at_panic: Vec<Option<Facts>>,
    found: Found,
}

/// What to change.
#[derive(Default)]
struct Found {
    /// What the tests can find, by their conditions.
    tests: HashMap<At, u64>,
    /// The cleanups to enter before and after expressions, and at the beginning of blocks.
    before: HashMap<At, Option<CleanupId>>,
    after: HashMap<At, Option<CleanupId>>,
    /// The cleanups in place of those that statements enter.
    entered: HashMap<At, Option<CleanupId>>,
    /// Where jumps and the parts of ways out go on instead, and the parts that no path takes.
    exits: HashMap<At, Option<ExitId>>,
    unused: HashSet<At>,
    /// How often something else was in force than the function says.
    count: usize,
}

/// Decides the tests of `flags` in the function. `checks_overflow` tells whether its arithmetic
/// panics where the result does not fit.
pub(super) fn decide(f: &mut HirFn, flags: &[LocalId], checks_overflow: bool) {
    /// In 64-bit words.
    const MOST_FACTS: usize = 1 << 23;
    let words = flags.len().div_ceil(32);
    if flags.is_empty() || words.saturating_mul(f.cleanups.len()) > MOST_FACTS {
        return;
    }
    let numbers = flags.iter().enumerate().map(|(i, id)| (*id, i as u32));
    let numbers: HashMap<LocalId, u32> = numbers.collect();
    let mut known = Known {
        flags: &numbers,
        checks_overflow,
        cleanups: &f.cleanups,
        now: Some(Facts(alloc::vec![0; words])),
        targets: Vec::new(),
        returns: Ways::new(&f.returns),
        in_force: InForce {
            full: None,
            now: None,
        },
        at_panic: alloc::vec![None; f.cleanups.len()],
        found: Found::default(),
    };
    known.block(&f.body);
    let returns = core::mem::replace(&mut known.returns, Ways::new(&f.returns));
    known.ways_out(returns);
    let outer = known.after_panics();
    let Known {
        at_panic, found, ..
    } = known;
    let mut change = Change {
        flags: &numbers,
        found,
        tested: HashSet::default(),
    };
    change.block(&mut f.body);
    change.exits(&mut f.returns);
    f.returns
        .list
        .iter_mut()
        .for_each(|e| change.block(&mut e.block));
    for ((cleanup, outer), facts) in f.cleanups.iter_mut().zip(outer).zip(&at_panic) {
        cleanup.outer = outer;
        cleanup.is_used = facts.is_some();
        match cleanup.is_used {
            true => change.block(&mut cleanup.block),
            false => cleanup.block.stmts.clear(),
        }
    }
    let unused = |l: &&mut HirLocal| numbers.contains_key(&l.id) && !change.tested.contains(&l.id);
    f.locals
        .iter_mut()
        .filter(unused)
        .for_each(|l| l.ty = TY_UNIT);
    if change.tested.len() < flags.len() {
        let tested = change.tested;
        let is_unused = |id: &LocalId| numbers.contains_key(id) && !tested.contains(id);
        f.each_part_mut(&mut |part| {
            if let HirPartMut::Block(b) = part {
                remove_flags(b, &is_unused);
            }
        });
    }
}

/// The flag that `e` tests or changes.
fn flag_of(flags: &HashMap<LocalId, u32>, e: &HirExpr) -> Option<(LocalId, u32)> {
    match e.kind {
        HirExprKind::Local(id) => flags.get(&id).map(|n| (id, *n)),
        _ => None,
    }
}

impl<'a> Known<'a> {
    fn flag(&self, e: &HirExpr) -> Option<u32> {
        flag_of(self.flags, e).map(|(_, n)| n)
    }

    fn set(&mut self, flag: u32, value: bool) {
        if let Some(now) = &mut self.now {
            now.set(flag, if value { IS_TRUE } else { IS_FALSE });
        }
    }

    /// Whether the statements only drop values that are gone.
    fn is_done(&self, b: &HirBlock, facts: &Facts) -> bool {
        let is_gone = |cond| {
            let flag = self.flag(cond);
            flag.is_some_and(|flag| facts.get(flag) & IS_TRUE == 0)
        };
        b.tail.iter().all(|e| matches!(e.kind, HirExprKind::Unit))
            && b.stmts.iter().all(|s| match (test(s), choice(s)) {
                (Some((cond, _)), _) => is_gone(cond),
                (_, Some(m)) => m.arms.iter().all(|a| match &a.body.kind {
                    HirExprKind::Block(block) => self.is_done(block, facts),
                    kind => matches!(kind, HirExprKind::Unit),
                }),
                _ => matches!(s, HirStmt::Cleanup(_)),
            })
    }

    /// The cleanup, or the first one after it that has something to do.
    fn skip(&self, mut id: Option<CleanupId>, facts: &Facts) -> Option<CleanupId> {
        while let Some(cleanup) = id.map(|id| &self.cleanups[id.0 as usize])
            && self.is_done(&cleanup.block, facts)
        {
            id = cleanup.outer;
        }
        id
    }

    /// The part of the ways out, or the first one after it that has something to do.
    fn skip_parts(
        &self,
        exits: &HirExits,
        mut id: Option<ExitId>,
        facts: &Facts,
    ) -> Option<ExitId> {
        while let Some(exit) = id.map(|id| &exits.list[id.0 as usize])
            && self.is_done(&exit.block, facts)
        {
            id = exit.next;
        }
        id
    }

    /// Finds out what has to be in force here. The result is a cleanup to enter, also if that is
    /// the present one where paths meet of which one has entered another since `count`.
    fn settle(&mut self, count: usize) -> Option<Option<CleanupId>> {
        let wanted = self.skip(self.in_force.full, self.now.as_ref()?);
        let is_other = wanted != self.in_force.now || count != self.found.count;
        self.in_force.now = wanted;
        self.found.count += usize::from(is_other);
        is_other.then_some(wanted)
    }

    fn settle_before(&mut self, place: At, count: usize) {
        let entered = self.settle(count);
        note(&mut self.found.before, place, entered);
    }

    fn settle_after(&mut self, place: At, count: usize) {
        let entered = self.settle(count);
        note(&mut self.found.after, place, entered);
    }

    /// A panic can leave the code here.
    fn can_panic(&mut self) {
        if let (Some(id), Some(now)) = (self.in_force.now, &self.now) {
            meet(&mut self.at_panic[id.0 as usize], Some(now));
        }
    }

    fn block(&mut self, b: &'a HirBlock) {
        b.stmts.iter().for_each(|s| self.statement(s));
        b.tail.iter().for_each(|e| self.expr(e));
    }

    fn statement(&mut self, s: &'a HirStmt) {
        match s {
            HirStmt::Let { pat, init, .. } => {
                if let (HirPatKind::Binding { local, .. }, Some(e)) = (&pat.kind, init)
                    && let (Some(&flag), HirExprKind::BoolLit(value)) =
                        (self.flags.get(local), &e.kind)
                {
                    return self.set(flag, *value);
                }
                init.iter().for_each(|e| self.expr(e));
                self.pattern(pat);
            }
            HirStmt::LetElse(l) => {
                self.expr(&l.init);
                self.pattern(&l.pat);
                self.aside(|s| s.block(&l.otherwise));
            }
            HirStmt::Expr { expr, .. } => self.expr(expr),
            HirStmt::Cleanup(id) => {
                let Some(now) = &self.now else {
                    return;
                };
                let wanted = self.skip(*id, now);
                self.in_force = InForce {
                    full: *id,
                    now: wanted,
                };
                let entered = (wanted != *id).then_some(wanted);
                self.found.count += usize::from(entered.is_some());
                note(&mut self.found.entered, at(s), entered);
            }
        }
    }

    /// The patterns that a value is compared with can call functions.
    fn pattern(&mut self, p: &'a HirPat) {
        let mut calls = false;
        p.walk(&mut |p| calls |= matches!(p.kind, HirPatKind::Overloaded { .. }));
        if calls {
            self.can_panic();
        }
    }

    /// Visits a path that does not come back.
    fn aside(&mut self, f: impl FnOnce(&mut Self)) {
        let (now, in_force) = (self.now.clone(), self.in_force);
        f(self);
        (self.now, self.in_force) = (now, in_force);
    }

    fn expr(&mut self, e: &'a HirExpr) {
        self.parts_of(e);
        // An address of a place with this type can be taken.
        if e.ty == TY_NEVER && !e.is_place() {
            self.now = None;
        }
    }

    fn parts_of(&mut self, e: &'a HirExpr) {
        use HirExprKind as K;
        match &e.kind {
            K::Assign { lhs, rhs } if let Some(flag) = self.flag(lhs) => match rhs.kind {
                K::BoolLit(value) => {
                    self.set(flag, value);
                    self.settle_after(at(e), self.found.count);
                }
                _ => unreachable!("a flag gets a known value"),
            },
            K::Block(block) => self.block(block),
            K::Labeled(l) => {
                let around = self.around();
                self.targets.push(Target {
                    label: l.label,
                    breaks: Ways::new(&l.breaks),
                    continues: None,
                });
                self.block(&l.block);
                let end = self.now.take();
                let target = self.targets.pop().expect("the target of the block");
                self.now = self.ways_out(target.breaks);
                meet(&mut self.now, end.as_ref());
                self.go_on(e, around);
            }
            K::Loop(l) => self.turns(e, l),
            K::Break { label, value, exit } => {
                value.iter().for_each(|v| self.expr(v));
                self.jump(e, Out::Block(*label), *exit);
            }
            K::Continue { label, exit } => self.jump(e, Out::Turn(*label), *exit),
            K::Return { value, exit } => {
                value.iter().for_each(|v| self.expr(v));
                self.jump(e, Out::Function, *exit);
            }
            K::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let around = self.around();
                let mut fails = None;
                self.condition(cond, &mut fails);
                self.block(then_blk);
                let then = core::mem::replace(&mut self.now, fails);
                self.in_force = around.0;
                if let Some(other) = else_expr {
                    self.settle_before(at(&**other), around.1);
                    self.expr(other);
                }
                meet(&mut self.now, then.as_ref());
                self.go_on(e, around);
            }
            K::Match(m) => self.match_expr(e, m),
            K::Let(_) => {
                let mut fails = None;
                self.condition(e, &mut fails);
                meet(&mut self.now, fails.as_ref());
            }
            K::Binary {
                op: BinOpKind::LogAnd | BinOpKind::LogOr,
                lhs,
                rhs,
            } => {
                self.expr(lhs);
                let (before, (mut in_force, count)) = (self.now.clone(), self.around());
                self.expr(rhs);
                // The values of the patterns in it are there now.
                if self.now.is_some() {
                    in_force = self.in_force;
                }
                meet(&mut self.now, before.as_ref());
                self.go_on(e, (in_force, count));
            }
            K::Await(a) => {
                self.expr(&a.into_fut);
                self.aside(|s| s.block(&a.cancel));
                self.can_panic();
            }
            K::InlineAsm(a) => {
                e.each_part(&mut |part| {
                    if let HirPart::Expr(e) = part {
                        self.expr(e);
                    }
                });
                let (before, around) = (self.now.clone(), self.around());
                for label in &a.labels {
                    let done = core::mem::replace(&mut self.now, before.clone());
                    self.in_force = around.0;
                    self.settle_before(at(label), around.1);
                    self.block(label);
                    meet(&mut self.now, done.as_ref());
                }
                self.go_on(e, around);
            }
            _ => {
                if self.flag(e).is_some() {
                    unreachable!("a flag is only tested by conditions");
                }
                e.each_part(&mut |part| match part {
                    HirPart::Expr(e) => self.expr(e),
                    HirPart::Block(b) => self.block(b),
                    HirPart::Pat(p) => self.pattern(p),
                    HirPart::Held(_) => {}
                });
                let is_silent =
                    matches!(e.kind, K::Assign { .. } | K::PtrWrite { .. } | K::Then(_));
                let is_silent =
                    is_silent || only_computes(e) || !self.checks_overflow && can_only_overflow(e);
                if !is_silent {
                    self.can_panic();
                }
            }
        }
    }

    fn ways(&mut self, out: Out) -> &mut Ways<'a> {
        let (label, is_turn) = match out {
            Out::Function => return &mut self.returns,
            Out::Block(label) => (label, false),
            Out::Turn(label) => (label, true),
        };
        let target = self.targets.iter_mut().rev().find(|t| t.label == label);
        let target = target.expect("a jump names a block around it");
        match (is_turn, &mut target.continues) {
            (false, _) => &mut target.breaks,
            (true, Some(continues)) => continues,
            (true, None) => unreachable!("`continue` names a loop"),
        }
    }

    /// The jump `e` begins a way out with the part `exit`, or behind the parts that have nothing
    /// to drop on this path.
    fn jump(&mut self, e: &HirExpr, out: Out, exit: Option<ExitId>) {
        let Some(now) = self.now.take() else {
            return;
        };
        let exits = self.ways(out).exits;
        let first = self.skip_parts(exits, exit, &now);
        note(
            &mut self.found.exits,
            at(e),
            (first != exit).then_some(first),
        );
        self.ways(out).meet(first, &now);
    }

    /// Visits the parts of ways out. Returns what holds behind them.
    fn ways_out(&mut self, mut ways: Ways<'a>) -> Option<Facts> {
        for (i, exit) in ways.exits.list.iter().enumerate().rev() {
            self.now = ways.begun[i].take();
            if self.now.is_none() {
                self.found.unused.insert(at(exit));
                continue;
            }
            self.found.unused.remove(&at(exit));
            self.in_force = InForce {
                full: None,
                now: None,
            };
            self.block(&exit.block);
            if let Some(now) = self.now.take() {
                let next = self.skip_parts(ways.exits, exit.next, &now);
                let other = (next != exit.next).then_some(next);
                note(&mut self.found.exits, at(exit), other);
                ways.meet(next, &now);
            }
        }
        ways.left
    }

    /// What is in force before branches, and the count of the changes so far.
    fn around(&self) -> (InForce, usize) {
        (self.in_force, self.found.count)
    }

    /// After the branches or the turns `e`, the same is in force as before, without what is gone
    /// by then.
    fn go_on(&mut self, e: &HirExpr, (in_force, count): (InForce, usize)) {
        self.in_force = in_force;
        self.settle_after(at(e), count);
    }

    /// The body of a loop, until another turn adds nothing.
    fn turns(&mut self, e: &HirExpr, l: &'a HirLoop) {
        let around = self.around();
        let (mut head, mut left) = (self.now.take(), None);
        loop {
            self.targets.push(Target {
                label: l.label,
                breaks: Ways::new(&l.breaks),
                continues: Some(Ways::new(&l.continues)),
            });
            self.now.clone_from(&head);
            self.in_force = around.0;
            self.settle_before(at(&l.body), around.1);
            self.block(&l.body);
            let end = self.now.take();
            let target = self.targets.pop().expect("the target of the loop");
            meet(&mut left, self.ways_out(target.breaks).as_ref());
            let again = target.continues.and_then(|ways| self.ways_out(ways));
            let is_new = meet(&mut head, again.as_ref());
            if !(meet(&mut head, end.as_ref()) || is_new) {
                break;
            }
        }
        self.now = left;
        self.go_on(e, around);
    }

    fn match_expr(&mut self, e: &'a HirExpr, m: &'a HirMatch) {
        self.expr(&m.scrutinee);
        let around = self.around();
        let in_guards = self.in_force;
        let (mut next, mut done) = (self.now.take(), None);
        for arm in &m.arms {
            self.now.clone_from(&next);
            self.in_force = in_guards;
            self.pattern(&arm.pat);
            if let Some(guard) = &arm.guard {
                let mut fails = None;
                self.condition(guard, &mut fails);
                // The next arms can follow it.
                meet(&mut next, fails.as_ref());
            }
            self.in_force = around.0;
            self.settle_before(at(&arm.body), around.1);
            self.expr(&arm.body);
            meet(&mut done, self.now.as_ref());
        }
        self.now = done;
        self.go_on(e, around);
    }

    /// Visits a condition, and adds the facts of the paths on which it does not hold to `fails`.
    fn condition(&mut self, e: &'a HirExpr, fails: &mut Option<Facts>) {
        match &e.kind {
            HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs,
                rhs,
            } => {
                self.condition(lhs, fails);
                self.condition(rhs, fails);
            }
            HirExprKind::Let(l) => {
                self.expr(&l.scrutinee);
                self.pattern(&l.pat);
                meet(fails, self.now.as_ref());
                self.block(&l.then);
            }
            HirExprKind::Block(block) if let Some(e) = &block.tail => {
                block.stmts.iter().for_each(|s| self.statement(s));
                self.condition(e, fails);
            }
            _ => match self.flag(e) {
                Some(flag) => self.test(e, flag, fails),
                None => {
                    self.expr(e);
                    meet(fails, self.now.as_ref());
                }
            },
        }
    }

    fn test(&mut self, cond: &HirExpr, flag: u32, fails: &mut Option<Facts>) {
        let Some(mut now) = self.now.take() else {
            return;
        };
        let bits = now.get(flag);
        *self.found.tests.entry(at(cond)).or_default() |= bits;
        if bits & IS_FALSE != 0 {
            now.set(flag, IS_FALSE);
            meet(fails, Some(&now));
        }
        if bits & IS_TRUE != 0 {
            now.set(flag, IS_TRUE);
            self.now = Some(now);
        }
    }

    /// Visits the cleanups with what holds when a panic runs them. Returns what follows each.
    fn after_panics(&mut self) -> Vec<Option<CleanupId>> {
        let cleanups = self.cleanups;
        let mut outer: Vec<Option<CleanupId>> = cleanups.iter().map(|c| c.outer).collect();
        // One that follows another one was made before it.
        for i in (0..cleanups.len()).rev() {
            self.now.clone_from(&self.at_panic[i]);
            self.in_force = InForce {
                full: None,
                now: None,
            };
            self.block(&cleanups[i].block);
            if let Some(now) = self.now.take() {
                outer[i] = self.skip(outer[i], &now);
                if let Some(id) = outer[i] {
                    meet(&mut self.at_panic[id.0 as usize], Some(&now));
                }
            }
        }
        outer
    }
}

fn note<T>(all: &mut HashMap<At, T>, place: At, what: Option<T>) {
    match what {
        Some(id) => all.insert(place, id),
        None => all.remove(&place),
    };
}

/// The condition and the block of a statement that does something only if the condition holds.
fn test(s: &HirStmt) -> Option<(&HirExpr, &HirBlock)> {
    match s {
        HirStmt::Expr { expr, .. } => match &expr.kind {
            HirExprKind::If {
                cond,
                then_blk,
                else_expr: None,
            } => Some((&**cond, &**then_blk)),
            _ => None,
        },
        _ => None,
    }
}

/// The match of a statement that only looks at a place.
fn choice(s: &HirStmt) -> Option<&HirMatch> {
    let HirStmt::Expr { expr, .. } = s else {
        return None;
    };
    let HirExprKind::Match(m) = &expr.kind else {
        return None;
    };
    let mut calls = false;
    for arm in &m.arms {
        let is_call = |p: &HirPat| matches!(p.kind, HirPatKind::Overloaded { .. });
        arm.pat.walk(&mut |p| calls |= is_call(p));
        calls |= arm.guard.is_some();
    }
    (m.scrutinee.is_place() && !calls).then_some(m)
}

/// Whether the statement is a match that only looks at a place and has nothing to do. `last` is
/// the cleanup that it enters last, which is in force from there on.
fn is_idle_match(s: &HirStmt, last: &mut Option<Option<CleanupId>>) -> bool {
    fn is_idle(e: &HirExpr, last: &mut Option<Option<CleanupId>>) -> bool {
        match &e.kind {
            HirExprKind::Unit => true,
            HirExprKind::Block(block) => {
                for s in &block.stmts {
                    let HirStmt::Cleanup(id) = s else {
                        return false;
                    };
                    *last = Some(*id);
                }
                block.tail.iter().all(|e| is_idle(e, last))
            }
            _ => false,
        }
    }
    let m = choice(s).filter(|m| is_quiet(&m.scrutinee));
    m.is_some_and(|m| m.arms.iter().all(|a| is_idle(&a.body, last)))
}

struct Change<'a> {
    flags: &'a HashMap<LocalId, u32>,
    found: Found,
    /// The flags with a test that is left.
    tested: HashSet<LocalId>,
}

impl Change<'_> {
    /// Changes where the parts of ways out go on, but not what they drop.
    fn exits(&mut self, exits: &mut HirExits) {
        for exit in &mut exits.list {
            if let Some(next) = self.found.exits.remove(&at(exit)) {
                exit.next = next;
            }
            if self.found.unused.contains(&at(exit)) {
                exit.block.stmts.clear();
            }
        }
    }

    fn block(&mut self, b: &mut HirBlock) {
        let first = self.found.before.remove(&at(b));
        let mut left = Vec::with_capacity(b.stmts.len());
        for s in &mut b.stmts {
            let decided = self.decided(s);
            if decided != Some(false) {
                self.statement(s, decided == Some(true));
            }
            let mut last = None;
            let is_idle = is_idle_match(s, &mut last);
            if let Some(id) = last.filter(|_| is_idle) {
                *s = HirStmt::Cleanup(id);
            }
            left.push(decided != Some(false) && (!is_idle || last.is_some()));
        }
        if left.contains(&false) {
            let mut left = left.into_iter();
            b.stmts.retain(|_| left.next() == Some(true));
        }
        b.tail.iter_mut().for_each(|e| self.expr(e));
        if let Some(id) = first {
            b.stmts.insert(0, HirStmt::Cleanup(id));
        }
    }

    /// What the test of a flag always finds.
    fn decided(&self, s: &HirStmt) -> Option<bool> {
        let (cond, _) = test(s)?;
        flag_of(self.flags, cond)?;
        match self.found.tests.get(&at(cond)).copied().unwrap_or(0) {
            // No path leads to a test without an entry.
            0 | IS_FALSE => Some(false),
            IS_TRUE => Some(true),
            _ => None,
        }
    }

    fn statement(&mut self, s: &mut HirStmt, holds: bool) {
        let entered = self.found.entered.remove(&at(s));
        match s {
            HirStmt::Cleanup(id) => {
                if let Some(entered) = entered {
                    *id = entered;
                }
            }
            HirStmt::Expr { expr, .. } if holds => {
                let kind = core::mem::replace(&mut expr.kind, HirExprKind::Unit);
                if let HirExprKind::If { mut then_blk, .. } = kind {
                    self.block(&mut then_blk);
                    expr.kind = HirExprKind::Block(then_blk);
                }
            }
            _ => s.each_part_mut(&mut |part| self.part(part)),
        }
    }

    fn part(&mut self, part: HirPartMut<'_>) {
        match part {
            HirPartMut::Expr(e) => self.expr(e),
            HirPartMut::Block(b) => self.block(b),
            HirPartMut::Pat(_) | HirPartMut::Held(_) => {}
        }
    }

    fn expr(&mut self, e: &mut HirExpr) {
        let (before, after) = (
            self.found.before.remove(&at(e)),
            self.found.after.remove(&at(e)),
        );
        let other = self.found.exits.remove(&at(e));
        match &mut e.kind {
            HirExprKind::Break { exit, .. }
            | HirExprKind::Continue { exit, .. }
            | HirExprKind::Return { exit, .. } => *exit = other.unwrap_or(*exit),
            HirExprKind::Labeled(l) => self.exits(&mut l.breaks),
            HirExprKind::Loop(l) => {
                self.exits(&mut l.breaks);
                self.exits(&mut l.continues);
            }
            _ => {}
        }
        match (&e.kind, flag_of(self.flags, e)) {
            (_, Some((id, _))) => {
                self.tested.insert(id);
            }
            (HirExprKind::Assign { lhs, .. }, _) if flag_of(self.flags, lhs).is_some() => {}
            _ => e.each_part_mut(&mut |part| self.part(part)),
        }
        if let Some(id) = after {
            enter_after(e, id);
        }
        if let Some(id) = before {
            let own = core::mem::replace(e, hir(HirExprKind::Unit, TY_UNIT, Span::DUMMY));
            *e = block(alloc::vec![HirStmt::Cleanup(id)], own);
        }
    }
}

fn enter_after(e: &mut HirExpr, id: Option<CleanupId>) {
    let value = core::mem::replace(e, hir(HirExprKind::Unit, TY_UNIT, Span::DUMMY));
    let (ty, span) = (value.ty, value.span);
    let last = HirBlock {
        stmts: alloc::vec![HirStmt::Cleanup(id)],
        ..HirBlock::empty(span)
    };
    let held = None;
    let kind = HirExprKind::Then(Box::new(HirThen { value, last, held }));
    *e = hir(kind, ty, span);
}

/// Removes the declarations of flags that nothing tests, and what changes them.
fn remove_flags(b: &mut HirBlock, is_unused: &dyn Fn(&LocalId) -> bool) {
    let is_change = |e: &HirExpr| {
        matches!(&e.kind, HirExprKind::Assign { lhs, .. }
            if matches!(&lhs.kind, HirExprKind::Local(id) if is_unused(id)))
    };
    b.stmts.retain(|s| match s {
        HirStmt::Let { pat, .. } => {
            !matches!(&pat.kind, HirPatKind::Binding { local, .. } if is_unused(local))
        }
        HirStmt::Expr { expr, .. } => !is_change(expr),
        _ => true,
    });
    b.each_part_mut(&mut |part| remove_in(part, is_unused, &is_change));
}

fn remove_in(
    part: HirPartMut<'_>,
    is_unused: &dyn Fn(&LocalId) -> bool,
    is_change: &dyn Fn(&HirExpr) -> bool,
) {
    match part {
        HirPartMut::Block(b) => remove_flags(b, is_unused),
        HirPartMut::Pat(_) | HirPartMut::Held(_) => {}
        // A change of a flag that enters another cleanup.
        HirPartMut::Expr(e) if is_change(e) => e.kind = HirExprKind::Unit,
        HirPartMut::Expr(e) => {
            e.each_part_mut(&mut |part| remove_in(part, is_unused, is_change));
        }
    }
}
