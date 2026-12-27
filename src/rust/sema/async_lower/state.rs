//! Which variables of a coroutine live in its state.

use alloc::vec::Vec;

use crate::rust::hir::*;
use crate::rust::sema::Sema;

/// Where the uses of a variable are, by the number of times that the coroutine waited before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Nowhere,
    Between(u32),
    /// On both sides of a place where the coroutine waits, or its address is taken.
    Across,
}

struct Uses<'a> {
    sema: &'a Sema,
    /// How often the coroutine waited so far.
    waits: u32,
    seen: Vec<Seen>,
}

/// The variables that the coroutine keeps while it waits. The state has the captures and the
/// parameters anyway.
pub(super) fn kept_locals(sema: &Sema, f: &HirFn, meta: &HirAsyncMeta) -> Vec<LocalId> {
    let mut uses = Uses {
        sema,
        waits: 0,
        seen: alloc::vec![Seen::Nowhere; f.locals.len()],
    };
    if !meta.await_points.is_empty() {
        uses.block(&f.body);
    }
    let of_state = [meta.self_local, meta.cx_local].into_iter();
    for id in of_state.chain(meta.capture_locals.iter().map(|c| c.0)) {
        uses.seen[id.0 as usize] = Seen::Nowhere;
    }
    let kept = uses.seen.iter().zip(&f.locals);
    let kept = kept.filter(|(seen, _)| **seen == Seen::Across);
    kept.map(|(_, l)| l.id).collect()
}

fn waits(b: &HirBlock) -> bool {
    b.any(&mut |e| matches!(e.kind, HirExprKind::Await(_)))
}

impl Uses<'_> {
    fn used(&mut self, id: LocalId) {
        let seen = &mut self.seen[id.0 as usize];
        *seen = match *seen {
            Seen::Nowhere => Seen::Between(self.waits),
            Seen::Between(n) if n == self.waits => return,
            _ => Seen::Across,
        };
    }

    /// The variables of `p` get values here, whatever they had before.
    fn declared(&mut self, p: &HirPat) {
        for id in p.variables() {
            if self.seen[id.0 as usize] != Seen::Across {
                self.seen[id.0 as usize] = Seen::Between(self.waits);
            }
        }
    }

    /// Something keeps the address of the place `e`.
    fn borrowed(&mut self, e: &HirExpr) {
        let mut e = e;
        loop {
            e = match &e.kind {
                HirExprKind::Local(id) => {
                    self.seen[id.0 as usize] = Seen::Across;
                    return;
                }
                HirExprKind::Field { base, .. }
                | HirExprKind::UnionField { base, .. }
                | HirExprKind::Index { base, .. } => base,
                _ => return,
            };
        }
    }

    fn block(&mut self, b: &HirBlock) {
        for s in &b.stmts {
            match s {
                HirStmt::Let { pat, init, .. } => {
                    if let Some(e) = init {
                        self.matched(e, pat);
                    }
                    self.declared(pat);
                }
                HirStmt::LetElse(l) => {
                    self.matched(&l.init, &l.pat);
                    self.declared(&l.pat);
                    self.block(&l.otherwise);
                }
                HirStmt::Expr { expr, .. } => self.expr(expr),
                HirStmt::Cleanup(_) => {}
            }
        }
        b.tail.iter().for_each(|e| self.expr(e));
    }

    fn matched(&mut self, e: &HirExpr, p: &HirPat) {
        if p.borrows() {
            self.borrowed(e);
        }
        self.expr(e);
    }

    fn expr(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Local(id) => return self.used(*id),
            HirExprKind::Await(a) => {
                self.expr(&a.into_fut);
                self.waits += 1;
                return self.block(&a.cancel);
            }
            // What one turn leaves, the next one can use.
            HirExprKind::Loop { body, .. } if waits(body) => self.block(body),
            HirExprKind::Unary { op, expr } if op.is_borrow() => self.borrowed(expr),
            HirExprKind::Let(l) if l.pat.borrows() => self.borrowed(&l.scrutinee),
            HirExprKind::Match(m) if m.arms.iter().any(|a| a.pat.borrows()) => {
                self.borrowed(&m.scrutinee);
            }
            // A destructor does not keep the address.
            HirExprKind::CallDirect { callee, args }
                if self.sema.drop_glue_fn_ids.contains(callee) =>
            {
                for a in args {
                    self.dropped(a);
                }
                return;
            }
            _ => {}
        }
        e.each_part(&mut |part| match part {
            HirPart::Expr(e) => self.expr(e),
            HirPart::Block(b) => self.block(b),
            HirPart::Pat(p) => self.declared(p),
        });
    }

    fn dropped(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Cast { expr } | HirExprKind::Unary { expr, .. } => self.dropped(expr),
            _ => self.expr(e),
        }
    }
}
