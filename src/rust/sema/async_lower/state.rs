//! Which variables of a coroutine live in its state.

use alloc::vec::Vec;

use crate::rust::ast::UnaryOp;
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

/// Whether the coroutine keeps each of its variables while it waits.
pub(super) fn kept_locals(sema: &Sema, f: &HirFn, meta: &HirAsyncMeta) -> Vec<bool> {
    let mut uses = Uses {
        sema,
        waits: 0,
        seen: alloc::vec![Seen::Nowhere; f.locals.len()],
    };
    if !meta.await_points.is_empty() {
        uses.block(&f.body);
    }
    for (id, _) in &meta.capture_locals {
        uses.seen[id.0 as usize] = Seen::Across;
    }
    uses.seen.iter().map(|&s| s == Seen::Across).collect()
}

fn waits(b: &HirBlock) -> bool {
    b.any(&mut |e| matches!(e.kind, HirExprKind::Await(_)))
}

fn binds_a_reference(p: &HirPat) -> bool {
    p.any(&mut |p| match &p.kind {
        HirPatKind::Binding { by_ref, .. } => *by_ref,
        HirPatKind::Slice(s) => s.rest_binding.is_some(),
        HirPatKind::Overloaded { .. } => true,
        _ => false,
    })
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
        p.walk(&mut |p| {
            let id = match &p.kind {
                HirPatKind::Binding { local, .. } => Some(*local),
                HirPatKind::Slice(s) => s.rest_binding,
                _ => None,
            };
            if let Some(id) = id
                && self.seen[id.0 as usize] != Seen::Across
            {
                self.seen[id.0 as usize] = Seen::Between(self.waits);
            }
        });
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
                | HirExprKind::Index { base, .. }
                | HirExprKind::Slice { base, .. } => base,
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
                HirStmt::StorageDead { .. } => {}
            }
        }
        b.tail.iter().for_each(|e| self.expr(e));
    }

    fn matched(&mut self, e: &HirExpr, p: &HirPat) {
        if binds_a_reference(p) {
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
            HirExprKind::Unary {
                op:
                    UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut,
                expr,
            } => self.borrowed(expr),
            HirExprKind::Slice { base, .. } => self.borrowed(base),
            HirExprKind::Let(l) if binds_a_reference(&l.pat) => self.borrowed(&l.scrutinee),
            HirExprKind::Match(m) if m.arms.iter().any(|a| binds_a_reference(&a.pat)) => {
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
