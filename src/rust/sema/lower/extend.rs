//! The temporaries and the variables that a `let` extends: they live as long as its variables.

use super::super::typeck::extend::{Part, extended_with};
use super::*;

impl Lowerer<'_> {
    /// Notes what the declaration `l` extends, and returns how long its variables live.
    pub(super) fn extends(&mut self, l: &LetStmt) -> Lives {
        let lives = match (l.is_super, self.extended.contains(&pat_key(&l.pat))) {
            (false, _) => Lives::Block,
            (true, true) => Lives::Extended,
            // Its initializer extends nothing.
            (true, false) => return Lives::Statement,
        };
        if let Some(init) = &l.init {
            self.extend(init);
            if binds_a_reference(&l.pat) {
                self.extend_place(init);
            }
        }
        lives
    }

    /// Notes the temporaries that `e` extends as the initializer of a `let`.
    fn extend(&mut self, e: &Expr) {
        let types = Rc::clone(&self.types);
        let mut parts = Vec::new();
        types.extending_parts(self.sema, e, &mut |p| parts.push(p));
        for part in parts {
            match part {
                Part::Expr(e) => self.extend(e),
                Part::Block(b) => self.extend_block(b),
            }
        }
        if let ExprKind::Unary { op, expr } = &e.kind
            && op.is_borrow()
        {
            self.extend_place(expr);
        }
    }

    fn extend_block(&mut self, b: &Block) {
        if let Some(tail) = &b.tail {
            self.extend(tail);
        }
        for s in &b.stmts {
            if let StmtKind::Let(l) = &s.kind
                && l.is_super
            {
                self.extended.insert(pat_key(&l.pat));
            }
        }
    }

    /// Notes that the temporary is extended whose place, or a part of it, `e` is.
    fn extend_place(&mut self, e: &Expr) {
        let mut next = Some(e);
        while let Some(e) = next {
            self.extended.insert(expr_key(e));
            next = extended_with(e);
        }
    }
}

/// Whether a name in `p` is declared with `ref`.
fn binds_a_reference(p: &Pat) -> bool {
    match &p.kind {
        PatKind::Ident { by_ref, .. } => *by_ref,
        PatKind::TupleStruct(t) => t.elems.iter().any(binds_a_reference),
        PatKind::Struct(s) => s.fields.iter().any(|f| binds_a_reference(&f.pat)),
        PatKind::Tuple { elems: ps, .. } | PatKind::Or(ps) => ps.iter().any(binds_a_reference),
        PatKind::Slice(s) => {
            let rest = s.rest.iter().filter_map(|rest| rest.binding.as_ref());
            rest.into_iter().any(|b| b.by_ref)
                || s.prefix.iter().chain(&s.suffix).any(binds_a_reference)
        }
        PatKind::Ref { .. }
        | PatKind::Wildcard
        | PatKind::Lit(_)
        | PatKind::Range { .. }
        | PatKind::Path(..)
        | PatKind::QualifiedPath(_) => false,
    }
}
