//! Expressions with an operand that does not complete, as in `f(x, return)`.
//! Such an operand, of type `noreturn`, is the last thing that the expression
//! does: Zig's Sema gives it in the place of the whole expression, and
//! analyzes no operand after it.

use super::*;
use crate::zig::sema::Checkpoint;

/// The first operand of an expression that does not complete.
pub(super) struct Ended {
    operand: ExprId,
    hir: HirExpr,
    /// Where the reports of the operands before it end, and its own.
    at: Checkpoint,
}

/// The expressions under analysis, as far as an operand needs them.
#[derive(Default)]
pub(super) struct Operands {
    /// The innermost expression under analysis.
    around: Option<(FileId, ExprId)>,
    /// Its first operand that does not complete.
    ended: Option<Box<Ended>>,
}

impl AstFile {
    /// The operands of `id` before `operand`, in the order in which they are
    /// evaluated. `None` when `operand` is no operand of it. An operand of a
    /// literal in `id`, or of the callee `a.b` of a call, is one of `id`, too.
    fn operands_before(&self, id: ExprId, operand: ExprId) -> Option<Vec<ExprId>> {
        let mut before = Vec::new();
        for e in self.operands(id) {
            if e == operand {
                return Some(before);
            }
            let is_part = match (&self.expr(e).kind, &self.expr(id).kind) {
                (ExprKind::Init { .. }, _) => true,
                (ExprKind::Field { .. }, ExprKind::Call { callee, .. }) => *callee == e,
                _ => false,
            };
            if is_part && let Some(inner) = self.operands_before(e, operand) {
                before.extend(inner);
                return Some(before);
            }
            before.push(e);
        }
        None
    }

    /// The operands of `id` in the order in which they are evaluated, those
    /// that its result always depends on: not the body of a branch.
    fn operands(&self, id: ExprId) -> Vec<ExprId> {
        let mut all = Vec::new();
        self.child_exprs(id, &mut all);
        let count = match &self.expr(id).kind {
            ExprKind::Unary { .. }
            | ExprKind::Try(_)
            | ExprKind::NoSuspend(_)
            | ExprKind::Return(_)
            | ExprKind::Break { .. }
            | ExprKind::Continue { .. }
            | ExprKind::Field { .. }
            | ExprKind::Deref(_)
            | ExprKind::UnwrapOptional(_)
            | ExprKind::Index { .. }
            | ExprKind::Slice { .. }
            | ExprKind::Call { .. }
            | ExprKind::Init { .. }
            | ExprKind::Asm(_) => all.len(),
            ExprKind::BuiltinCall { name, .. } if name != "TypeOf" => all.len(),
            ExprKind::Binary { op, .. } => match op {
                BinaryOp::And | BinaryOp::Or | BinaryOp::Orelse => 1,
                _ => all.len(),
            },
            ExprKind::Catch { .. }
            | ExprKind::If { .. }
            | ExprKind::While { .. }
            | ExprKind::Switch { .. } => 1,
            ExprKind::For { body, .. } => all.iter().position(|e| e == body).unwrap_or_default(),
            _ => 0,
        };
        all.truncate(count);
        all
    }
}

impl<'a> FnAnalyzer<'a> {
    /// The result of `check`, the analysis of `id`, or what `id` does until
    /// the first of its operands that does not complete.
    pub(super) fn until_end(
        &mut self,
        id: ExprId,
        check: impl FnOnce(&mut Self) -> HirExpr,
    ) -> HirExpr {
        let parent = self.operands.around.replace((self.file, id));
        let outer = self.operands.ended.take();
        let mut h = check(self);
        if let Some(ended) = core::mem::replace(&mut self.operands.ended, outer) {
            h = self.ended_at(id, *ended, h);
        }
        self.operands.around = parent;
        if h.ty == TypeId::NORETURN
            && self.operands.ended.is_none()
            && let Some((file, parent)) = parent
            && file == self.file
            && self.operands_before(parent, id).is_some()
        {
            self.operands.ended = Some(Box::new(Ended {
                operand: id,
                hir: h.clone(),
                at: self.sema.checkpoint(),
            }));
        }
        h
    }

    /// Whether an operand of the expression under analysis does not complete,
    /// so that those after it are not analyzed.
    pub(super) fn has_ended(&self) -> bool {
        self.operands.ended.is_some()
    }

    fn operands_before(&self, id: ExprId, operand: ExprId) -> Option<Vec<ExprId>> {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        ast.operands_before(id, operand)
    }

    /// `h`, which was made of `id` with the operand `ended`, up to that.
    fn ended_at(&mut self, id: ExprId, ended: Ended, mut h: HirExpr) -> HirExpr {
        if !self.sema.reported_since(ended.at) && self.cut(&mut h) {
            return h;
        }
        // What was reported is about the type `noreturn` or a later operand.
        self.sema.rollback(ended.at);
        let mut stmts = Vec::new();
        for before in (self.operands_before(id, ended.operand)).unwrap_or_default() {
            let at = self.sema.checkpoint();
            let value = self.check_expr(before, None);
            match self.sema.reported_since(at) {
                true => self.sema.rollback(at),
                false => stmts.extend(self.effects(value, false)),
            }
        }
        in_sequence(stmts, ended.hir)
    }

    /// Leaves out what `e` does after an operand that does not complete.
    /// Whether `e` itself does not complete.
    pub(super) fn cut(&mut self, e: &mut HirExpr) -> bool {
        use HirExprKind as K;
        let ends = match &mut e.kind {
            K::Block(b) => self.cut_block(b),
            K::If {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.cut(cond) {
                    *e = take(cond);
                    return true;
                }
                let then_ends = self.cut(then_expr);
                else_expr.as_mut().is_some_and(|x| self.cut(x)) && then_ends
            }
            K::While {
                cond,
                cont,
                body,
                else_expr,
                ..
            } => {
                if self.cut(cond) {
                    *e = take(cond);
                    return true;
                }
                for part in cont.iter_mut().chain([body]).chain(else_expr) {
                    self.cut(part);
                }
                false
            }
            K::Switch {
                label,
                cond,
                cases,
                else_expr,
            } => {
                if self.cut(cond) {
                    *e = take(cond);
                    return true;
                }
                let mut ends = label.is_none();
                for case in cases {
                    ends &= self.cut(&mut case.body);
                }
                else_expr.as_mut().is_none_or(|x| self.cut(x)) && ends
            }
            K::Binary {
                op: HirBinOp::LogAnd | HirBinOp::LogOr,
                lhs,
                rhs,
            } => {
                if self.cut(lhs) {
                    *e = take(lhs);
                    return true;
                }
                self.cut(rhs);
                false
            }
            _ => {
                let (mut count, mut ended) = (0, false);
                e.for_each_child_mut(&mut |c| {
                    if !ended {
                        ended = self.cut(c);
                        count += 1;
                    }
                });
                if !ended {
                    return e.ty == TypeId::NORETURN;
                }
                *e = self.first_operands(e, count);
                true
            }
        };
        if ends {
            e.ty = TypeId::NORETURN;
        }
        ends || e.ty == TypeId::NORETURN
    }

    /// The effects of the first `count` operands of `e`, the last of which
    /// does not complete.
    fn first_operands(&mut self, e: &mut HirExpr, count: usize) -> HirExpr {
        // The base of an index and the outputs of an `asm` are places.
        let is_place = |i: usize, kind: &HirExprKind| match kind {
            HirExprKind::Index { .. } => i == 0,
            HirExprKind::Asm { outputs, .. } => i < outputs.len(),
            _ => false,
        };
        let places: Vec<bool> = (0..count).map(|i| is_place(i, &e.kind)).collect();
        let mut operands = Vec::with_capacity(count);
        e.for_each_child_mut(&mut |c| {
            if operands.len() < count {
                operands.push(take(c));
            }
        });
        self.effects_until_end(operands.into_iter().zip(places).collect())
    }

    /// The effects of `operands`, the last of which does not complete, and
    /// each with whether it is a place.
    pub(super) fn effects_until_end(&mut self, mut operands: Vec<(HirExpr, bool)>) -> HirExpr {
        let (last, _) = operands.pop().expect("an operand that does not complete");
        let mut stmts = Vec::new();
        for (operand, place) in operands {
            stmts.extend(self.effects(operand, place));
        }
        in_sequence(stmts, last)
    }

    /// Leaves out the statements of `b` after one that does not complete.
    /// Whether `b` does not complete.
    pub(super) fn cut_block(&mut self, b: &mut HirBlock) -> bool {
        let ended = b.stmts.iter_mut().position(|stmt| self.cut_stmt(stmt));
        if let Some(i) = ended {
            b.stmts.truncate(i + 1);
            b.result = None;
        } else if !b.result.as_mut().is_some_and(|result| self.cut(result)) {
            return b.ty == TypeId::NORETURN;
        }
        // A `break` completes a block with a label.
        if let Some(label) = b.label {
            let mut left = false;
            b.for_each_expr(&mut |e| left = left || breaks_to(e, label));
            if left {
                return false;
            }
            b.label = None;
        }
        b.ty = TypeId::NORETURN;
        true
    }

    /// As [`Self::cut`], for a statement, whose target is evaluated before
    /// its value.
    pub(super) fn cut_stmt(&mut self, stmt: &mut HirStmt) -> bool {
        let ended = match stmt {
            HirStmt::Expr(e) => return self.cut(e),
            HirStmt::SourceFile(_) | HirStmt::InitLocal { value: None, .. } => return false,
            HirStmt::InitLocal { value: Some(e), .. } | HirStmt::Activate { holder: e, .. } => {
                match self.cut(e) {
                    true => take(e),
                    false => return false,
                }
            }
            HirStmt::Assign { lhs, rhs, .. } => {
                if self.cut(lhs) {
                    take(lhs)
                } else if self.cut(rhs) {
                    let stmts = self.effects(take(lhs), true);
                    in_sequence(Vec::from_iter(stmts), take(rhs))
                } else {
                    return false;
                }
            }
        };
        *stmt = HirStmt::Expr(ended);
        true
    }

    /// What `operand` does, for an expression whose value is known without
    /// it: `f().len` of an array calls `f`. A place is found, and not read.
    pub(super) fn effects_of(&mut self, operand: HirExpr) -> Option<HirExpr> {
        use HirExprKind as K;
        if !acts(&operand) {
            return None;
        }
        let is_place = matches!(
            operand.kind,
            K::Index { .. } | K::Field { .. } | K::Deref(_) | K::OptionalUnwrap { .. }
        );
        let span = operand.span;
        let operand = match is_place {
            true => self.addr_of(operand, span),
            false => operand,
        };
        Some(self.discard_value(operand))
    }

    /// The statement that has the effects of the operand `e`; a `place` is
    /// not read.
    fn effects(&mut self, e: HirExpr, place: bool) -> Option<HirStmt> {
        use HirExprKind as K;
        match e.kind {
            K::Void | K::Comptime(_) | K::Undef | K::Null | K::Bool(_) | K::Int(_) => None,
            K::WideInt(_) | K::Float(_) | K::ErrorCode(_) | K::EnumLiteral(_) => None,
            K::ConstData { .. } | K::ConstAggregate { .. } | K::FnAddr(_) => None,
            K::ExternFnAddr(_) | K::Local(_) | K::Global(_) => None,
            _ if place => {
                let span = e.span;
                Some(HirStmt::Expr(self.addr_of(e, span)))
            }
            _ => Some(HirStmt::Expr(e)),
        }
    }
}

/// Whether `e` does more than to give a value or to name a place.
fn acts(e: &HirExpr) -> bool {
    use HirExprKind as K;
    let mut found = match &e.kind {
        K::Void | K::Comptime(_) | K::Undef | K::Null | K::Bool(_) | K::Int(_) => false,
        K::WideInt(_) | K::Float(_) | K::ErrorCode(_) | K::EnumLiteral(_) => false,
        K::ConstData { .. } | K::ConstAggregate { .. } | K::FnAddr(_) => false,
        K::ExternFnAddr(_) | K::Local(_) | K::Global(_) | K::AddrOf(_) | K::Deref(_) => false,
        K::Field { .. } | K::SlicePtr(_) | K::SliceLen(_) | K::SliceInit { .. } => false,
        K::StructInit(_) | K::ArrayInit { .. } | K::VectorInit(_) | K::Splat { .. } => false,
        K::UnionInit { .. } | K::OptionalWrap(_) | K::ErrorUnionOk(_) => false,
        K::Index { index, .. } => !matches!(index.kind, K::Int(_)),
        _ => true,
    };
    if !found {
        e.for_each_child(&mut |c| found = found || acts(c));
    }
    found
}

/// Moves an expression out of the tree that is taken apart.
pub(super) fn take(e: &mut HirExpr) -> HirExpr {
    let left = HirExpr {
        kind: HirExprKind::Void,
        ty: TypeId::VOID,
        span: e.span,
    };
    core::mem::replace(e, left)
}

/// `last`, which does not complete, after `stmts`.
fn in_sequence(stmts: Vec<HirStmt>, last: HirExpr) -> HirExpr {
    if stmts.is_empty() {
        return last;
    }
    let (ty, span) = (TypeId::NORETURN, last.span);
    let block = HirBlock {
        label: None,
        stmts,
        result: Some(Box::new(last)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

/// Whether `e` holds a `break` to `label`.
fn breaks_to(e: &HirExpr, label: u32) -> bool {
    let mut found = matches!(e.kind, HirExprKind::Break { label: to, .. } if to == label);
    if !found {
        e.for_each_child(&mut |c| found = found || breaks_to(c, label));
    }
    found
}
