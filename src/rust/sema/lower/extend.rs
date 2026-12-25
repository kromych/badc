//! The temporaries and the variables that a `let` extends: they live as long as its variables.

use super::super::typeck::body::Value;
use super::super::typeck::defs::Def;
use super::place::is_await;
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
        match &e.kind {
            ExprKind::Unary {
                op:
                    UnaryOp::AddrOf
                    | UnaryOp::AddrOfMut
                    | UnaryOp::RawAddrOfConst
                    | UnaryOp::RawAddrOfMut,
                expr,
            } => {
                self.extend(expr);
                self.extend_place(expr);
            }
            ExprKind::StructLit(s) => s.fields.iter().for_each(|(_, e)| self.extend(e)),
            ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().for_each(|e| self.extend(e)),
            ExprKind::Call { callee, args } if self.is_constructor(callee) => {
                args.iter().for_each(|e| self.extend(e));
            }
            ExprKind::Cast { expr, .. } => self.extend(expr),
            ExprKind::Block { block, .. } => self.extend_block(block),
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self.extend_branches(then_blk, else_expr.as_deref()),
            ExprKind::IfLet(i) => self.extend_branches(&i.then_blk, i.else_expr.as_deref()),
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| self.extend(&a.body)),
            _ => {}
        }
    }

    fn extend_branches(&mut self, then: &Block, otherwise: Option<&Expr>) {
        self.extend_block(then);
        otherwise.into_iter().for_each(|e| self.extend(e));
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
        let mut e = e;
        loop {
            self.extended.insert(expr_key(e));
            e = match &e.kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                    expr,
                } => expr,
                ExprKind::Field { base, field } if !is_await(field) => base,
                ExprKind::Index { base, .. } => base,
                _ => return,
            };
        }
    }

    fn is_constructor(&self, callee: &Expr) -> bool {
        match self.types.values.get(&expr_key(callee)) {
            Some(Value::Fn(def, _)) => {
                matches!(callee.kind, ExprKind::Path { .. })
                    && matches!(self.sema.def(*def), Def::Ctor(..))
            }
            _ => false,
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
