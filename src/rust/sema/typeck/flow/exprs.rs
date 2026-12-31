//! The parts of expressions, and what they give.

use alloc::format;
use alloc::vec::Vec;

use super::super::body::*;
use super::super::borrows::Call;
use super::super::defs::Res;
use super::super::expr::takes_apart;
use super::super::extend::FinalBorrows;
use super::super::ty::{Const, TyKind};
use super::constness::Evaluated;
use super::control::{Decided, Dest, To};
use super::scopes::Kind;
use super::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Edition;

impl Builder<'_, '_> {
    /// Whether the module knows that the type has no values.
    fn is_empty(&mut self, ty: Ty) -> Res<bool> {
        let from = self.mod_id;
        self.cx.is_empty(ty, from)
    }

    /// The value of `e`, which is not a place.
    pub(super) fn walk(&mut self, e: &Expr) -> Res<Operand> {
        let value = self.value(e)?;
        let ty = self.ty(e);
        // A function does not return either if there are no values of the type of its result.
        let is_call = matches!(e.kind, ExprKind::Call { .. } | ExprKind::MethodCall(_));
        if ty == self.cx.sema.tys.never || is_call && self.is_empty(ty)? {
            self.stop();
        }
        Ok(value)
    }

    /// The values of `es`. Each one waits for those after it. `to` tells for the number of a
    /// value which type it becomes, if that is another one.
    pub(super) fn operands<'e>(
        &mut self,
        es: impl IntoIterator<Item = &'e Expr>,
        mut to: impl FnMut(&mut Self, (usize, &Expr)) -> Option<Typed>,
    ) -> Res<Vec<Operand>> {
        let first = self.in_flight.len();
        for (i, e) in es.into_iter().enumerate() {
            let to = to(self, (i, e));
            self.hint(e, to.map(Dest::Value), None);
            let value = self.consume(e)?;
            let value = self.passed(value, to, e.span);
            self.in_flight.push(value);
        }
        Ok(self.in_flight.split_off(first))
    }

    /// The values of the arguments `es` for the parameters of `call` from the number `first` on.
    /// The references in them that are reborrowed mutably are taken by the call only after all
    /// are evaluated.
    pub(super) fn arguments<'e>(
        &mut self,
        es: impl IntoIterator<Item = &'e Expr>,
        call: Option<&Call>,
        first: usize,
    ) -> Res<Vec<Operand>> {
        let params = call.and_then(|c| c.params.get(first..)).unwrap_or_default();
        let first = self.in_flight.len();
        for (i, e) in es.into_iter().enumerate() {
            let to = params.get(i).copied().map(Dest::Value);
            self.hint(e, to, call);
            let is_reborrow = self.out.reborrows.get(&expr_key(e)) == Some(&true);
            let value = match is_reborrow && self.out.is_place(e) {
                true => {
                    let place = self.place(e, true)?;
                    let place = self.deref_step(place);
                    self.reserved(place, e.span)
                }
                false => self.consume(e)?,
            };
            let value = self.called_with(value, params.get(i).copied(), e.span);
            self.in_flight.push(value);
        }
        Ok(self.in_flight.split_off(first))
    }

    /// The type of `e` for the values that meet there.
    pub(super) fn result(&mut self, e: &Expr) -> Typed {
        let ty = self.ty(e);
        self.fresh(ty)
    }

    fn unit(&self) -> Operand {
        self.made(self.cx.sema.tys.unit)
    }

    fn boolean(&self) -> Operand {
        self.made(self.cx.sema.tys.bool)
    }

    fn value(&mut self, e: &Expr) -> Res<Operand> {
        match &e.kind {
            ExprKind::IntLit { .. }
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_)
            | ExprKind::InvalidLit(_)
            | ExprKind::OffsetOf { .. } => {
                let ty = self.ty(e);
                let of = self.constant(ty);
                Ok(self.made(of))
            }
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => {
                let ty = self.ty(e);
                self.arise(e.span);
                let of = self.mentioned(e, ty);
                Ok(self.made(of))
            }
            ExprKind::ConstBlock(block) => {
                let out = self.out;
                let mut borrows = FinalBorrows::new(&mut *self.cx, out, Vec::new());
                borrows.block(block)?;
                self.extend_block_forever(block);
                let outer = (self.in_constant, self.evaluated);
                (self.in_constant, self.evaluated) = (true, Some(Evaluated::Constant));
                let value = self.block(block, To::Type(self.ty(e)))?;
                (self.in_constant, self.evaluated) = outer;
                Ok(value)
            }
            ExprKind::Block {
                is_unsafe,
                label,
                block,
                ..
            } => {
                let outer = self.is_unsafe;
                self.is_unsafe |= *is_unsafe;
                let value = match label {
                    Some(l) => {
                        let to = self.dest(e);
                        self.labeled_block(l, block, to)?
                    }
                    None => {
                        let to = self.known_dest(e).map(To::Dest);
                        self.block(block, to.unwrap_or(To::Type(self.ty(e))))?
                    }
                };
                self.is_unsafe = outer;
                Ok(value)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let (to, depth) = (self.dest(e), self.scopes.depth());
                self.enter(Kind::Condition);
                let at = self.condition(cond)?;
                self.branches(at, depth, then_blk, else_expr.as_deref(), to)
            }
            ExprKind::IfLet(i) => {
                let (to, depth) = (self.dest(e), self.scopes.depth());
                // Before the edition of 2024, the temporaries are those of the statement.
                self.enter(match e.span.edition() >= Edition::E2024 {
                    true => Kind::Condition,
                    false => Kind::Block,
                });
                let at = self.let_condition(&i.pat, &i.scrutinee)?;
                self.branches(at, depth, &i.then_blk, i.else_expr.as_deref(), to)
            }
            ExprKind::Let { .. }
            | ExprKind::Binary {
                op: BinOpKind::LogAnd | BinOpKind::LogOr,
                ..
            } => {
                let Decided { yes, no } = self.condition(e)?;
                self.join(&[yes, no]);
                Ok(self.boolean())
            }
            ExprKind::Match {
                scrutinee, arms, ..
            } => {
                let to = self.dest(e);
                self.match_expr(scrutinee, arms, to)
            }
            ExprKind::Loop { label, body } => {
                let to = self.dest(e);
                self.loop_expr(label.as_ref(), body, to)
            }
            ExprKind::While(w) => {
                self.while_expr(w.label.as_ref(), |s| s.condition(&w.cond), &w.body)?;
                Ok(self.unit())
            }
            ExprKind::WhileLet(w) => {
                let condition = |s: &mut Self| s.let_condition(&w.pat, &w.scrutinee);
                self.while_expr(w.label.as_ref(), condition, &w.body)?;
                Ok(self.unit())
            }
            ExprKind::For(f) => {
                self.for_expr(f)?;
                Ok(self.unit())
            }
            ExprKind::Break { label, value } => {
                self.break_expr(label.as_ref(), value.as_deref())?;
                Ok(self.nothing(e))
            }
            ExprKind::Continue { label } => {
                self.continue_expr(label.as_ref());
                Ok(self.nothing(e))
            }
            ExprKind::Return { value } => {
                self.return_expr(value.as_deref())?;
                Ok(self.nothing(e))
            }
            ExprKind::Yeet(value) => {
                let value = match value {
                    Some(e) => self.consume(e)?,
                    None => self.unit(),
                };
                let failure = self.yields_failure(value, e.span);
                self.fail(failure);
                self.stop();
                Ok(self.nothing(e))
            }
            ExprKind::Try(x) => {
                let value = self.consume(x)?;
                self.calls_trait(e.span, |s| {
                    format!("`?` is not allowed on `{}`", s.cx.show(value.of.ty))
                });
                let ty = self.ty(e);
                let (output, residual) = self.branched(value, ty, e.span);
                self.in_flight.push(output);
                let failure = self.fails_with(residual, e.span);
                self.fail(failure);
                self.in_flight.pop();
                Ok(self.as_one_of(ty, output, e.span))
            }
            ExprKind::TryBlock(t) => {
                let to = self.dest(e);
                self.try_block(t, to)
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::AddrOf => self.borrow(expr, false, e.span),
                UnaryOp::AddrOfMut => self.borrow(expr, true, e.span),
                UnaryOp::RawAddrOfConst => self.borrow_raw(expr, false, e.span),
                UnaryOp::RawAddrOfMut => self.borrow_raw(expr, true, e.span),
                _ => {
                    let value = self.consume(expr)?;
                    Ok(self.operated(e, &[value]))
                }
            },
            ExprKind::Binary { op, lhs, rhs } => {
                if op.is_comparison() && self.is_address(self.ty(lhs)) {
                    let message = "pointers cannot be reliably compared during const eval";
                    self.not_evaluated(e.span, |_| message.into());
                }
                if self.is_builtin_op(lhs, rhs) || !op.is_comparison() {
                    let values = self.operands([&**lhs, rhs], |_, _| None)?;
                    return Ok(self.operated(e, &values));
                }
                let left = self.compared(lhs)?;
                self.in_flight.push(left);
                let right = self.compared(rhs)?;
                self.in_flight.pop();
                Ok(self.operated(e, &[left, right]))
            }
            ExprKind::CompoundAssign { lhs, rhs, .. } => {
                self.compound_assign(e, lhs, rhs)?;
                Ok(self.unit())
            }
            // It is a block: a `let` for the parts, and then the assignments (Reference,
            // `expr.assign.destructure`).
            ExprKind::Assign { lhs, rhs } if takes_apart(lhs) => {
                self.enter(Kind::Block);
                self.extend_to_block(rhs);
                self.enter(Kind::Temporaries);
                let place = self.named_place(rhs, false)?;
                self.take_apart(lhs, place, rhs.span)?;
                self.leave();
                self.assign(lhs, None, e.span)?;
                self.leave();
                Ok(self.unit())
            }
            ExprKind::Assign { lhs, rhs } => {
                let value = self.consume(rhs)?;
                // The value is coerced before the place is looked at.
                let to = self.ty(lhs);
                let value = match value.of.ty.is(to) {
                    true => value,
                    false => {
                        let to = self.is_on().then(|| self.fresh(to));
                        self.passed(value, to, rhs.span)
                    }
                };
                self.in_flight.push(value);
                self.assign(lhs, Some(value), e.span)?;
                self.in_flight.pop();
                self.has_value_of(rhs);
                Ok(self.unit())
            }
            ExprKind::Cast { expr, ty } => {
                let value = self.consume(expr)?;
                let of = self.ty(e);
                if self.is_address(value.of.ty) && matches!(self.cx.kind(of), TyKind::Int(_)) {
                    let message = "pointers cannot be cast to integers during const eval";
                    self.not_evaluated(e.span, |_| message.into());
                }
                let to = self.written(ty, of);
                self.cast(value, to, e.span);
                Ok(self.made(to))
            }
            ExprKind::Call { callee, args } => {
                if let Some(what) = self.unsafe_callee(callee) {
                    self.needs_unsafe(&what, e.span);
                }
                self.call(e, callee, args)
            }
            ExprKind::MethodCall(m) => self.method_call(e, m),
            ExprKind::Await { future, pause } => {
                let future = self.consume(future)?;
                if *pause == Pause::Yield {
                    self.can_move(e.span);
                }
                Ok(self.awaited(e, future))
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => Ok(self.nothing(e)),
            ExprKind::Tuple(es) => self.tuple(e, es),
            // Each element is coerced itself (Reference, `coerce.site.array`).
            ExprKind::Array(es) => {
                let to = self.known_dest(e).map(|to| self.type_of(to));
                let result = to.unwrap_or_else(|| self.result(e));
                let elem = self.element(result);
                let values = self.operands(es, |_, _| Some(elem))?;
                values.into_iter().for_each(|v| self.arrives(v));
                Ok(self.made(result))
            }
            ExprKind::ArrayRepeat { value, .. } => {
                let to = self.known_dest(e).map(|to| self.type_of(to));
                let result = to.unwrap_or_else(|| self.result(e));
                let elem = self.element(result);
                let is_empty =
                    matches!(self.cx.kind(self.ty(e)), TyKind::Array(_, Const::Value(0)));
                if is_empty && self.out.is_constant(value) {
                    // The constant is not evaluated.
                    return Ok(self.made(result));
                }
                let one = self.consume(value)?;
                if is_empty {
                    // It is dropped, and no element has it.
                    self.arrives(one);
                    return Ok(self.made(result));
                }
                self.pass(one, elem, value.span);
                if self.is_on() && self.out.copies.contains(&expr_key(e)) {
                    self.arise(value.span);
                    self.is_copied(elem);
                }
                Ok(self.made(result))
            }
            ExprKind::StructLit(s) => self.struct_literal(e, s),
            ExprKind::Closure(c) => self.region(e, c.is_move, false, |s, types| {
                let body = &c.body;
                let is_async = matches!(&body.kind, ExprKind::Async(_));
                let ret = c.ret.as_deref().filter(|_| !is_async);
                s.annotated(ret, s.returns.to);
                for (p, of) in c.params.iter().zip(types) {
                    s.annotated(p.ty.as_ref(), *of);
                    s.bind_param(&p.pat, *of)?;
                }
                s.enter(Kind::Temporaries);
                s.hint(body, Some(Dest::Caller), None);
                let value = s.consume(body)?;
                s.returned(value, body.span);
                s.leave();
                Ok(())
            }),
            ExprKind::Async(a) => {
                let what = match a.of {
                    AsyncOf::Gen { .. } => "gen",
                    _ => "async",
                };
                self.not_constant(e.span, |_| format!("`{what}` blocks are not allowed"));
                let (is_move, owns_params) = match a.of {
                    AsyncOf::Block { is_move } => (is_move, false),
                    AsyncOf::Gen {
                        is_move,
                        owns_params,
                    } => (is_move, owns_params),
                    AsyncOf::Fn => (true, true),
                    AsyncOf::Closure => (false, true),
                };
                self.region(e, is_move, owns_params, |s, _| {
                    s.annotated(a.ret.as_deref(), s.returns.to);
                    s.enter(Kind::Temporaries);
                    s.block(&a.body, To::Dest(Dest::Caller))?;
                    s.leave();
                    Ok(())
                })
            }
            ExprKind::Range { start, end, .. } => {
                let result = self.result(e);
                let index = self.argument(result, 0);
                let ends = [start, end].into_iter().flatten().map(|e| &**e);
                let values = self.operands(ends, |_, _| Some(index))?;
                values.into_iter().for_each(|v| self.arrives(v));
                Ok(self.made(result))
            }
            ExprKind::NakedAsm(_) => {
                Err(RustError::new(Phase::Sema, e.span, NakedAsmExpr::MISPLACED))
            }
            ExprKind::InlineAsm(a) => {
                self.needs_unsafe("use of inline assembly", e.span);
                self.not_constant(e.span, |_| "inline assembly is not allowed".into());
                self.asm(&a.operands)?;
                Ok(self.unit())
            }
        }
    }

    /// What an expression of the type of `e` gives that does not end or that is an error.
    pub(super) fn nothing(&mut self, e: &Expr) -> Operand {
        let result = self.result(e);
        self.made(result)
    }

    /// `value` as one of the type `ty`, which a coercion can have given it.
    pub(super) fn as_one_of(&mut self, ty: Ty, value: Operand, span: Span) -> Operand {
        if !self.is_on() || ty == value.of.ty {
            return value;
        }
        let to = self.fresh(ty);
        self.passed(value, Some(to), span)
    }

    /// Whether an operator with these operands takes their values.
    pub(super) fn is_builtin_op(&mut self, lhs: &Expr, rhs: &Expr) -> bool {
        self.out.are_primitive(&self.cx.sema.tys, [lhs, rhs])
    }

    /// `lhs op= rhs`. If both types are primitive, the value on the right is evaluated first. In
    /// other cases it is the second operand of a method (Reference,
    /// `expr.compound-assign.operand-order`).
    fn compound_assign(&mut self, e: &Expr, lhs: &Expr, rhs: &Expr) -> Res<()> {
        if self.is_builtin_op(lhs, rhs) {
            self.consume(rhs)?;
            let place = self.place_or_value(lhs, true)?;
            self.can_panic();
            self.used(place.clone(), Access::Read, e.span);
            self.used(place, Access::Assign, e.span);
            return Ok(());
        }
        let place = self.place_or_value(lhs, true)?;
        let target = self.reserved(place, lhs.span);
        self.in_flight.push(target);
        let value = self.consume(rhs)?;
        self.in_flight.pop();
        self.operated(e, &[target, value]);
        Ok(())
    }
}
