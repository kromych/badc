//! Expressions, statements, and blocks.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::borrow::Borrow;

use super::body::*;
use super::coerce::{Derefs, Join};
use super::defs::*;
use super::extend::binds_a_reference;
use super::fields::{FieldUse, OwnField, Rest};
use super::infer::VarKind;
use super::method::first_param;
use super::pat::PatternOf;
use super::select::{Answer, Callable, ClosureSig};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::types::{FloatKind, IntKind};

/// Whether `e` is `..` without parentheses.
pub(crate) fn is_rest(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Range {
            start: None,
            end: None,
            in_parens: false,
            ..
        }
    )
}

/// Whether the left side of an assignment takes a value apart.
pub(crate) fn takes_apart(lhs: &Expr) -> bool {
    match &lhs.kind {
        ExprKind::Tuple(_)
        | ExprKind::Array(_)
        | ExprKind::StructLit(_)
        | ExprKind::Call { .. } => true,
        ExprKind::Path { segs, .. } => segs.len() == 1 && segs[0] == "_",
        ExprKind::Range { in_parens, .. } => *in_parens,
        _ => false,
    }
}

/// Whether every value that the pattern matches is read for that.
fn reads_value(p: &Pat) -> bool {
    match &p.kind {
        PatKind::Wildcard => false,
        PatKind::Or(ps) => ps.iter().all(reads_value),
        _ => true,
    }
}

/// Whether a register has a value before or after the assembly.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    In,
    Out,
}

impl Checker<'_> {
    pub(super) fn expr(&mut self, e: &Expr, exp: Expect) -> Res<Ty> {
        let outer = core::mem::replace(&mut self.diverges, false);
        let span = core::mem::replace(&mut self.cx.span, e.span);
        let open = self.open();
        let ty = match self.expr_kind(e, exp) {
            Ok(ty) => ty,
            Err(error) => {
                self.close(&open);
                // The error is the reason if something that it needs itself does not hold.
                self.cx.pending.retain(|goal| goal.span != e.span);
                self.note(error)?;
                self.other_operands(e)?;
                match e.kind {
                    // It leaves the code in any case.
                    ExprKind::Break { .. }
                    | ExprKind::Continue { .. }
                    | ExprKind::Return { .. } => self.sema.tys.never,
                    _ => self.sema.tys.error,
                }
            }
        };
        let ty = self.shallow(ty);
        let is_never = ty == self.sema.tys.never;
        if is_never {
            let is_first = !outer && !self.diverges && self.out.is_place(e);
            self.never_place = is_first.then(|| expr_key(e));
        }
        self.diverges |= outer || is_never;
        self.out.exprs.insert(expr_key(e), ty);
        self.cx.span = span;
        Ok(ty)
    }

    /// Nothing reads the value in the place `e`, so its type does not end the code.
    pub(super) fn is_not_read(&mut self, e: &Expr) {
        if self.never_place == Some(expr_key(e)) {
            self.diverges = false;
        }
    }

    /// The same if one of the patterns that `e` is for does not look at the value.
    fn is_read_by<'p>(&mut self, e: &Expr, mut pats: impl Iterator<Item = &'p Pat>) {
        if !pats.all(reads_value) {
            self.is_not_read(e);
        }
    }

    /// Checks the operands of `e` that its check has not come to because of an error.
    fn other_operands(&mut self, e: &Expr) -> Res<()> {
        let operands: Vec<&Expr> = match &e.kind {
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                alloc::vec![&**lhs, &**rhs]
            }
            ExprKind::Index { base, index, .. } => alloc::vec![&**base, &**index],
            ExprKind::Call { args, .. } => args.iter().collect(),
            ExprKind::MethodCall(m) => m.args.iter().collect(),
            ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().collect(),
            ExprKind::StructLit(s) => s.fields.iter().map(|(_, e)| e).collect(),
            _ => return Ok(()),
        };
        for operand in operands {
            if !self.out.exprs.contains_key(&expr_key(operand)) {
                self.expr(operand, Expect::None)?;
            }
        }
        Ok(())
    }

    /// Checks `e` where a value of type `ty` is expected.
    pub(super) fn expr_to(&mut self, e: &Expr, ty: Ty) -> Res<Ty> {
        let t = self.expr(e, Expect::Has(ty))?;
        let fits = self.coerce_expr(e, t, ty);
        self.or_note(fits)?;
        Ok(t)
    }

    pub(super) fn condition(&mut self, e: &Expr) -> Res<()> {
        let bool_ty = self.sema.tys.bool;
        self.expr_to(e, bool_ty)?;
        Ok(())
    }

    fn expr_kind(&mut self, e: &Expr, exp: Expect) -> Res<Ty> {
        let key = expr_key(e);
        match &e.kind {
            ExprKind::IntLit { value, suffix } => {
                let ty = self.int_literal(value.get(), suffix.as_ref(), exp)?;
                self.doubts.int(value.get(), false, ty, e.span);
                Ok(ty)
            }
            ExprKind::FloatLit(f) => {
                let ty = self.float_literal(f, exp)?;
                self.doubts.float(f, ty, e.span);
                Ok(ty)
            }
            ExprKind::BoolLit(_) => Ok(self.sema.tys.bool),
            ExprKind::CharLit(_) => Ok(self.sema.tys.char),
            ExprKind::ByteLit(_) => Ok(self.sema.tys.int(IntKind::U8)),
            ExprKind::StrLit(_) => {
                let t = self.sema.tys.str;
                Ok(self.sema.tys.reference(false, t))
            }
            ExprKind::ByteStrLit(b) => {
                let u8_ty = self.sema.tys.int(IntKind::U8);
                let len = Const::Value(b.len() as i128);
                let array = self.sema.tys.mk(TyKind::Array(u8_ty, len));
                Ok(self.sema.tys.reference(false, array))
            }
            ExprKind::InvalidLit(reason) => self.err(reason.clone()),
            ExprKind::CStrLit(_) => {
                let id = self.core_adt("ffi", "CStr")?;
                let t = self.sema.tys.adt(id, Vec::new());
                Ok(self.sema.tys.reference(false, t))
            }
            ExprKind::Path { segs, args } => {
                let (value, ty) = self.value_path(segs, args, e.span)?;
                self.require_sized_params(&value)?;
                self.out.values.insert(key, value);
                Ok(ty)
            }
            ExprKind::QualifiedPath(q) => {
                let (value, ty) = self.qualified_path(q, e.span)?;
                self.require_sized_params(&value)?;
                self.out.values.insert(key, value);
                Ok(ty)
            }
            ExprKind::Block { label, block, .. } => match label {
                Some(l) => self.labeled_block(l, block, exp),
                None => self.block(block, exp),
            },
            ExprKind::ConstBlock(b) => {
                let ret = self.target_of(exp);
                self.names.push(InScope::Barrier);
                let ty = self.nested_body(BodyOf::Constant, ret, |s| s.block(b, exp), None);
                self.names.pop();
                ty?;
                Ok(ret)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let names = self.names.len();
                self.condition(cond)?;
                self.if_arms(
                    names,
                    exp,
                    (|s, x| s.block(then_blk, x), then_blk.tail.as_deref()),
                    else_expr.as_deref(),
                )
            }
            ExprKind::IfLet(i) => {
                let names = self.names.len();
                self.let_condition(&i.pat, &i.scrutinee)?;
                let then = |s: &mut Self, x| s.block(&i.then_blk, x);
                let then = (then, i.then_blk.tail.as_deref());
                self.if_arms(names, exp, then, i.else_expr.as_deref())
            }
            ExprKind::Let { pat, scrutinee } => {
                self.let_condition(pat, scrutinee)?;
                Ok(self.sema.tys.bool)
            }
            ExprKind::Match {
                scrutinee, arms, ..
            } => self.match_expr(scrutinee, arms, exp),
            ExprKind::Loop { label, body } => {
                let join = Join::new(self.target_of(exp));
                self.enter_loop(label.as_ref(), Some(join));
                self.unit_block(body)?;
                let exit = self.leave_exit()?;
                self.diverges = !exit.is_used;
                let never = self.sema.tys.never;
                Ok(exit.join.map_or(never, |j| j.ty(never)))
            }
            ExprKind::While(w) => {
                let names = self.names.len();
                self.enter_loop(w.label.as_ref(), None);
                self.loop_condition(|s| s.condition(&w.cond))?;
                self.unit_block(&w.body)?;
                self.leave_exit()?;
                self.names.truncate(names);
                self.diverges = false;
                Ok(self.sema.tys.unit)
            }
            ExprKind::WhileLet(w) => {
                let names = self.names.len();
                self.enter_loop(w.label.as_ref(), None);
                self.loop_condition(|s| s.let_condition(&w.pat, &w.scrutinee))?;
                self.unit_block(&w.body)?;
                self.leave_exit()?;
                self.names.truncate(names);
                self.diverges = false;
                Ok(self.sema.tys.unit)
            }
            ExprKind::For(f) => self.for_loop(f),
            ExprKind::Break { label, value } => self.break_expr(label.as_ref(), value.as_deref()),
            ExprKind::Continue { label } => {
                self.find_exit(label.as_ref(), true)?;
                Ok(self.sema.tys.never)
            }
            ExprKind::Return { value } => {
                let outside = |f: &&Frame| f.of != BodyOf::Constant;
                let Some(f) = self.frames.last().filter(outside) else {
                    return self.err("return statement outside of function body");
                };
                let ret = f.ret.target;
                let ty = match value {
                    Some(v) => {
                        let ty = self.expr(v, Expect::Has(ret))?;
                        self.reborrow(v, ty, ret);
                        ty
                    }
                    None => self.sema.tys.unit,
                };
                self.returns(ty, value.as_deref())?;
                Ok(self.sema.tys.never)
            }
            ExprKind::Unary { op, expr } => self.unary(key, *op, expr, exp),
            ExprKind::Binary { op, lhs, rhs } => self.binary(key, *op, lhs, rhs, false),
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                self.binary(key, *op, lhs, rhs, true)?;
                self.check_target(lhs, false)?;
                Ok(self.sema.tys.unit)
            }
            ExprKind::Assign { lhs, rhs } => {
                if takes_apart(lhs) {
                    let ty = self.expr(rhs, Expect::None)?;
                    if let ExprKind::Path { .. } = lhs.kind {
                        self.is_not_read(rhs);
                    }
                    self.assign_to(lhs, ty)?;
                } else {
                    let ty = self.expr(lhs, Expect::None)?;
                    self.is_not_read(lhs);
                    self.check_target(lhs, true)?;
                    self.cx.sized.push((ty, lhs.span));
                    self.expr_to(rhs, ty)?;
                }
                Ok(self.sema.tys.unit)
            }
            ExprKind::Cast { expr, ty } => {
                let to = self.lower_ty(ty)?;
                let from = self.expr(expr, Expect::Cast(to))?;
                self.reborrow(expr, from, to);
                self.casts.push(Cast {
                    of: expr_key(expr),
                    from,
                    to,
                    span: e.span,
                    target: ty.span,
                });
                Ok(to)
            }
            ExprKind::Call { callee, args } => self.call(callee, args, exp),
            ExprKind::MethodCall(m) => self.method_call(key, m, exp),
            ExprKind::Field { base, field } => self.field(e, base, field),
            ExprKind::Await { future, pause } => self.awaited(e, future, *pause),
            ExprKind::Index { base, index, .. } => self.index(e, base, index),
            ExprKind::Tuple(es) => {
                let wanted = match exp.only_has() {
                    Some(t) => {
                        let t = self.structural(t)?;
                        match self.kind(t) {
                            TyKind::Tuple(ts) => Some(ts),
                            _ => None,
                        }
                    }
                    None => None,
                };
                let mut ts = Vec::with_capacity(es.len());
                for (i, x) in es.iter().enumerate() {
                    ts.push(match wanted.as_ref().and_then(|w| w.get(i)) {
                        Some(&t) => {
                            self.expr_to(x, t)?;
                            t
                        }
                        None => {
                            let t = self.expr(x, Expect::None)?;
                            self.value_ty(t)
                        }
                    });
                }
                self.cx
                    .sized
                    .extend(ts.iter().zip(es).map(|(&t, x)| (t, x.span)));
                Ok(self.sema.tys.tuple(ts))
            }
            ExprKind::Array(es) => {
                let target = match self.expected_elem(exp)? {
                    Some(t) => t,
                    None => self.fresh(),
                };
                let mut join = Join::new(target);
                for x in es {
                    let t = self.expr(x, Expect::Has(target))?;
                    self.span = x.span;
                    self.join_expr(&mut join, x, t)?;
                }
                let elem = join.ty(target);
                self.cx.sized.push((elem, e.span));
                let len = Const::Value(es.len() as i128);
                Ok(self.sema.tys.mk(TyKind::Array(elem, len)))
            }
            ExprKind::ArrayRepeat { value, count } => {
                let elem = match self.expected_elem(exp)? {
                    Some(t) => t,
                    None => self.fresh(),
                };
                let before = self.diverges;
                self.expr_to(value, elem)?;
                self.cx.sized.push((elem, value.span));
                let len = self.lower_with(|l| l.konst(count, crate::rust::types::TY_USIZE))?;
                if self.out.is_constant(value) {
                    // No repetition does not evaluate it (Reference,
                    // `expr.array.repeat-evaluation-zero`).
                    if let Const::Value(0) | Const::Var(_) = len {
                        self.diverges = before;
                    }
                } else {
                    let (array, span) = (expr_key(e), value.span);
                    self.repeats.push(Repeat {
                        array,
                        elem,
                        len,
                        span,
                    });
                }
                Ok(self.sema.tys.mk(TyKind::Array(elem, len)))
            }
            ExprKind::StructLit(s) => self.struct_literal(e, s, exp),
            ExprKind::Closure(c) => self.closure(e, c, exp),
            ExprKind::Async(a) => self.coroutine(e, a, exp),
            ExprKind::Range {
                start,
                end,
                inclusive,
                ..
            } => self.range(start.as_deref(), end.as_deref(), *inclusive, exp),
            ExprKind::Try(x) => self.try_expr(x, exp),
            ExprKind::Yeet(value) => {
                let ty = match value {
                    Some(v) => {
                        let ty = self.expr(v, Expect::None)?;
                        self.value_ty(ty)
                    }
                    None => self.sema.tys.unit,
                };
                let yeet = self.core_adt("ops", "Yeet")?;
                let residual = self.sema.tys.adt(yeet, alloc::vec![Arg::Ty(ty)]);
                let to = self.failure_target()?;
                self.span = value.as_ref().map_or(self.span, |v| v.span);
                self.require_from_residual(to.target, residual)?;
                Ok(self.sema.tys.never)
            }
            ExprKind::TryBlock(t) => {
                let target = match &t.ty {
                    Some(te) => self.lower_ty(te)?,
                    None => self.target_of(exp),
                };
                let last = self.frames.len() - 1;
                let has_type = t.ty.is_some();
                self.frames[last].tries.push(TryBlock { target, has_type });
                let trait_id = self.core_trait("ops", "Try")?;
                let output = self.assoc_type(trait_id, "Output", alloc::vec![target]);
                self.block(&t.body, Expect::Has(output))?;
                self.frames[last].tries.pop();
                let goal = self.trait_goal(trait_id, alloc::vec![target]);
                self.require(goal, 0);
                self.diverges = false;
                Ok(target)
            }
            ExprKind::OffsetOf { ty, fields } => {
                let of = self.lower_ty(ty)?;
                let path = self.field_path(of, fields)?;
                self.out.offsets.insert(expr_key(e), (of, path));
                Ok(self.sema.tys.usize())
            }
            ExprKind::NakedAsm(_) => self.err(NakedAsmExpr::MISPLACED),
            ExprKind::InlineAsm(a) => {
                let reaches_end = self.asm_operands(&a.operands)?;
                Ok(match a.options.noreturn && !reaches_end {
                    true => self.sema.tys.never,
                    false => self.sema.tys.unit,
                })
            }
        }
    }

    /// The type of the variable that would hold a value of type `ty`: a diverging expression
    /// has a value of any type.
    pub(super) fn value_ty(&mut self, ty: Ty) -> Ty {
        match ty == self.sema.tys.never {
            true => self.var(VarKind::Diverging),
            false => ty,
        }
    }

    /// The type for which patterns match `e`, which has the type `ty`. A place is not coerced.
    fn matched_ty(&mut self, e: &Expr, ty: Ty) -> Ty {
        match self.out.is_place(e) {
            true => ty,
            false => self.value_ty(ty),
        }
    }

    fn float_literal(&mut self, literal: &FloatLitExpr, exp: Expect) -> Res<Ty> {
        if let (None, Some(t)) = (&literal.suffix, exp.any()) {
            let t = self.structural(t)?;
            if let TyKind::Float(_) = self.kind(t) {
                return Ok(t);
            }
        }
        Ok(self.float_ty(literal.suffix.as_ref()))
    }

    fn int_literal(
        &mut self,
        value: u128,
        suffix: Option<&crate::rust::token::IntSuffix>,
        exp: Expect,
    ) -> Res<Ty> {
        if let Some(s) = suffix {
            let t = self.sema.int_suffix_to_type(*s);
            return Ok(self.sema.ty_of(t));
        }
        if let Some(t) = exp.any() {
            let t = self.structural(t)?;
            match self.kind(t) {
                TyKind::Int(_) => return Ok(t),
                TyKind::Char => return Ok(self.sema.tys.int(IntKind::U8)),
                TyKind::Ptr(..) | TyKind::FnDef(..) | TyKind::FnPtr(_) => {
                    return Ok(self.sema.tys.usize());
                }
                TyKind::Adt(id, args) if Some(id) == self.cx.lang.ranged => {
                    if let [
                        Arg::Ty(of),
                        Arg::Const(Const::Value(first)),
                        Arg::Const(Const::Value(last)),
                    ] = args[..]
                        && let TyKind::Int(_) = self.kind(of)
                    {
                        let (first, last) = (first as u128, last as u128);
                        let (above, below) = (value >= first, value <= last);
                        let is_in = if first <= last {
                            above && below
                        } else {
                            above || below
                        };
                        if is_in {
                            return Ok(t);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(self.var(VarKind::Int))
    }

    /// The element type of the array or slice that is expected.
    fn expected_elem(&mut self, exp: Expect) -> Res<Option<Ty>> {
        let Some(t) = exp.any() else {
            return Ok(None);
        };
        let t = self.structural(t)?;
        Ok(match self.kind(t) {
            TyKind::Array(t, _) | TyKind::Slice(t) => {
                let t = self.structural(t)?;
                (!self.is_var(t)).then_some(t)
            }
            _ => None,
        })
    }

    pub(super) fn block(&mut self, b: &Block, exp: Expect) -> Res<Ty> {
        self.in_block(b, |s| {
            s.stmts(b)?;
            match &b.tail {
                Some(tail) => {
                    let ty = s.expr(tail, exp)?;
                    let Some(target) = exp.only_has() else {
                        return Ok(ty);
                    };
                    s.coerce_expr(tail, ty, target)?;
                    Ok(match ty == s.sema.tys.never {
                        true => ty,
                        false => target,
                    })
                }
                None if s.diverges => Ok(s.sema.tys.never),
                None => {
                    if let Some(target) = exp.only_has() {
                        s.span = b.span;
                        s.coerce_unit(target)?;
                    }
                    Ok(s.sema.tys.unit)
                }
            }
        })
    }

    fn labeled_block(&mut self, label: &str, b: &Block, exp: Expect) -> Res<Ty> {
        let target = self.target_of(exp);
        self.push_exit(
            Some(String::from(label)),
            ExitOf::Block,
            Some(Join::new(target)),
        );
        self.in_block(b, |s| {
            s.stmts(b)?;
            let ty = match &b.tail {
                Some(tail) => Some(s.expr(tail, Expect::Has(target))?),
                None if s.diverges => None,
                None => Some(s.sema.tys.unit),
            };
            if let Some(ty) = ty {
                let innermost = s.frames.last().map_or(0, |f| f.exits.len() - 1);
                s.join_exit(innermost, b.tail.as_deref(), ty)?;
            }
            Ok(())
        })?;
        let exit = self.leave_exit()?;
        if exit.is_used {
            self.diverges = false;
        }
        let never = self.sema.tys.never;
        Ok(exit.join.map_or(never, |j| j.ty(never)))
    }

    /// A block whose value is `()`.
    fn unit_block(&mut self, b: &Block) -> Res<()> {
        let unit = self.sema.tys.unit;
        self.block(b, Expect::Has(unit))?;
        Ok(())
    }

    fn stmts(&mut self, b: &Block) -> Res<()> {
        for s in &b.stmts {
            let diverges = self.diverges;
            match &s.kind {
                StmtKind::Expr { expr, has_semi } => {
                    let ty = self.expr(expr, Expect::None)?;
                    if !has_semi {
                        let unit = self.sema.tys.unit;
                        self.span = expr.span;
                        let fits = self.coerce(expr, ty, unit);
                        self.or_note(fits)?;
                    }
                }
                StmtKind::Let(l) => self.let_stmt(l)?,
            }
            self.diverges |= diverges;
        }
        Ok(())
    }

    fn let_stmt(&mut self, l: &LetStmt) -> Res<()> {
        let ty = match l.ty.as_ref().map(|te| self.lower_ty(te)) {
            Some(Ok(ty)) => ty,
            Some(Err(error)) => {
                self.note(error)?;
                self.sema.tys.error
            }
            None => self.fresh(),
        };
        if let Some(init) = &l.init {
            if binds_a_reference(&l.pat) {
                // The name refers to the value itself, not to what it becomes.
                let t = self.expr(init, Expect::Has(ty))?;
                let fits = match t == self.sema.tys.never {
                    true => self.coerce_expr(init, t, ty),
                    false => self.equate(ty, t),
                };
                self.or_note(fits)?;
            } else {
                self.expr_to(init, ty)?;
            }
            self.is_read_by(init, [&l.pat].into_iter());
        }
        if let Some(b) = &l.else_blk {
            let diverges = self.diverges;
            let t = self.block(b, Expect::None)?;
            let never = self.sema.tys.never;
            if !self.unify(t, never) {
                self.span = b.span;
                let error = self.err("`else` clause of `let...else` does not diverge");
                self.or_note(error)?;
            }
            self.diverges = diverges;
        }
        let of = match l.else_blk {
            Some(_) => PatternOf::Condition,
            None => PatternOf::Let,
        };
        let bindings = self.pattern(&l.pat, ty, of)?;
        self.bind(bindings);
        Ok(())
    }

    /// `let pat = scrutinee` in a condition. Its variables stay in scope.
    fn let_condition(&mut self, pat: &Pat, scrutinee: &Expr) -> Res<()> {
        let ty = self.expr(scrutinee, Expect::None)?;
        self.is_read_by(scrutinee, [pat].into_iter());
        let ty = self.matched_ty(scrutinee, ty);
        let bindings = self.pattern(pat, ty, PatternOf::Condition)?;
        self.bind(bindings);
        Ok(())
    }

    /// The arms of an `if` whose condition declared the names after `names`.
    fn if_arms(
        &mut self,
        names: usize,
        exp: Expect,
        (then, tail): (impl FnOnce(&mut Self, Expect) -> Res<Ty>, Option<&Expr>),
        otherwise: Option<&Expr>,
    ) -> Res<Ty> {
        let cond_diverges = core::mem::replace(&mut self.diverges, false);
        let hint = self.branch(exp)?;
        let ty = then(self, hint)?;
        self.names.truncate(names);
        let then_diverges = core::mem::replace(&mut self.diverges, false);
        let mut join = Join::new(self.target_of(hint));
        let Some(otherwise) = otherwise else {
            self.join_unit(&mut join)?;
            self.join(&mut join, ty, None)?;
            self.diverges = cond_diverges;
            return Ok(self.sema.tys.unit);
        };
        self.join(&mut join, ty, tail)?;
        let ty = self.expr(otherwise, hint)?;
        self.join_expr(&mut join, otherwise, ty)?;
        self.diverges = cond_diverges || then_diverges && self.diverges;
        self.joined(join, self.diverges)
    }

    /// The type of an expression whose branches met at `join`.
    fn joined(&mut self, join: Join, diverges: bool) -> Res<Ty> {
        let never = self.sema.tys.never;
        Ok(match diverges {
            true => never,
            false => join.ty(never),
        })
    }

    /// The expectation for the arms of a `match`, and the type that their values are coerced to.
    fn arm_target(&mut self, exp: Expect) -> Res<(Expect, Ty)> {
        let hint = self.branch(exp)?;
        let unit = self.sema.tys.unit;
        let target = match hint.only_has() {
            Some(t) if t != unit => t,
            _ => self.fresh(),
        };
        Ok((hint, target))
    }

    fn match_expr(&mut self, scrutinee: &Expr, arms: &[MatchArm], exp: Expect) -> Res<Ty> {
        let ty = self.expr(scrutinee, Expect::None)?;
        if arms.is_empty() {
            return Ok(self.sema.tys.never);
        }
        self.is_read_by(scrutinee, arms.iter().map(|a| &a.pat));
        let ty = self.matched_ty(scrutinee, ty);
        let outer = core::mem::replace(&mut self.diverges, false);
        let mut bindings = Vec::with_capacity(arms.len());
        for arm in arms {
            bindings.push(self.pattern(&arm.pat, ty, PatternOf::Match)?);
        }
        let (hint, target) = self.arm_target(exp)?;
        let mut join = Join::new(target);
        let mut all_diverge = true;
        for (arm, bindings) in arms.iter().zip(bindings) {
            let names = self.names.len();
            self.bind(bindings);
            if let Some(g) = &arm.guard {
                self.condition(g)?;
            }
            self.diverges = false;
            let ty = self.expr(&arm.body, hint)?;
            all_diverge &= self.diverges;
            self.span = arm.body.span;
            self.join_expr(&mut join, &arm.body, ty)?;
            self.names.truncate(names);
        }
        self.diverges = outer || all_diverge;
        self.joined(join, all_diverge)
    }

    pub(super) fn push_exit(&mut self, label: Option<String>, of: ExitOf, join: Option<Join>) {
        let last = self.frames.len() - 1;
        self.frames[last].exits.push(Exit {
            label,
            of,
            join,
            is_used: false,
        });
    }

    fn enter_loop(&mut self, label: Option<&String>, join: Option<Join>) {
        self.push_exit(label.cloned(), ExitOf::Loop, join);
    }

    /// Checks the condition of the loop that was entered last.
    fn loop_condition(&mut self, check: impl FnOnce(&mut Self) -> Res<()>) -> Res<()> {
        self.exit_is(ExitOf::Condition);
        let result = check(self);
        self.exit_is(ExitOf::Loop);
        result
    }

    fn exit_is(&mut self, of: ExitOf) {
        let last = self.frames.last_mut();
        if let Some(exit) = last.and_then(|f| f.exits.last_mut()) {
            exit.of = of;
        }
    }

    fn leave_exit(&mut self) -> Res<Exit> {
        let last = self.frames.len() - 1;
        match self.frames[last].exits.pop() {
            Some(e) => Ok(e),
            None => self.err("unbalanced loops"),
        }
    }

    /// The loop, or the labeled block, that a jump leaves.
    fn find_exit(&self, label: Option<&String>, needs_loop: bool) -> Res<usize> {
        let exits = self.frames.last().map_or(&[][..], |f| &f.exits);
        let fits = |e: &Exit| match label {
            Some(l) => e.label.as_ref() == Some(l) && (e.of != ExitOf::Block || !needs_loop),
            None => e.of != ExitOf::Block,
        };
        match exits.iter().rposition(fits) {
            Some(i) if label.is_none() && exits[i].of == ExitOf::Condition => {
                self.err("`break` or `continue` with no label in the condition of a `while` loop")
            }
            Some(i) => Ok(i),
            None => self.err("`break` or `continue` outside of a loop, or an undeclared label"),
        }
    }

    /// Adds the value of `e`, or `()`, to those of the loop or block at `at`.
    fn join_exit(&mut self, at: usize, e: Option<&Expr>, ty: Ty) -> Res<()> {
        let last = self.frames.len() - 1;
        if let Some(mut join) = self.frames[last].exits[at].join.take() {
            match e {
                Some(e) => self.join_expr(&mut join, e, ty)?,
                None => self.join(&mut join, ty, None)?,
            }
            self.frames[last].exits[at].join = Some(join);
        }
        Ok(())
    }

    fn break_expr(&mut self, label: Option<&String>, value: Option<&Expr>) -> Res<Ty> {
        let at = self.find_exit(label, false)?;
        let last = self.frames.len() - 1;
        let target = self.frames[last].exits[at].join.as_ref().map(|j| j.target);
        let ty = match value {
            Some(v) => match target {
                Some(t) => self.expr(v, Expect::Has(t))?,
                None => return self.err("`break` with a value from a loop that has none"),
            },
            None => self.sema.tys.unit,
        };
        self.frames[last].exits[at].is_used |= !self.diverges;
        self.join_exit(at, value, ty)?;
        Ok(self.sema.tys.never)
    }

    fn for_loop(&mut self, f: &ForExpr) -> Res<Ty> {
        let ty = self.expr(&f.iter, Expect::None)?;
        let ty = self.value_ty(ty);
        self.span = f.iter.span;
        let into = self.core_trait("iter", "IntoIterator")?;
        let goal = self.trait_goal(into, alloc::vec![ty]);
        self.require(goal, 0);
        let iter = self.assoc_type(into, "IntoIter", alloc::vec![ty]);
        let next = self.core_trait("iter", "Iterator")?;
        let item = self.assoc_type(next, "Item", alloc::vec![iter]);
        let names = self.names.len();
        self.enter_loop(f.label.as_ref(), None);
        let bindings = self.pattern(&f.pat, item, PatternOf::For)?;
        self.bind(bindings);
        self.unit_block(&f.body)?;
        self.leave_exit()?;
        self.names.truncate(names);
        self.diverges = false;
        Ok(self.sema.tys.unit)
    }

    fn call(&mut self, callee: &Expr, args: &[Expr], exp: Expect) -> Res<Ty> {
        let is_path = matches!(callee.kind, ExprKind::Path { .. });
        self.call = is_path.then(|| args.iter().map(|a| a.span).collect());
        let ty = self.expr(callee, Expect::None)?;
        self.call = None;
        let ty = self.known(ty)?;
        let mut steps = Derefs::new(ty);
        while let Some((n, t)) = steps.next(self) {
            let t = self.shallow(t);
            let (is_variadic, found) = match self.function(t) {
                Some((call, sig)) => {
                    let by = CallBy::Trait(Family::Plain);
                    (call.is_variadic, Answer::Yes((by, sig)))
                }
                None => (false, self.called(t)),
            };
            match found {
                Answer::Yes((by, c)) => {
                    let call = ValueCall {
                        derefs: n,
                        by,
                        kind: c.kind,
                    };
                    self.out.calls.insert(expr_key(callee), call);
                    self.const_args(callee, t, args)?;
                    let values = self.out.values_of(callee, args);
                    let is_checked = match self.kind(t) {
                        TyKind::FnDef(id, _) => !matches!(self.sema.def(id), Def::Trait(..)),
                        _ => false,
                    };
                    if !is_checked {
                        // Nor does the declaration of a trait demand it of its functions.
                        self.cx
                            .sized
                            .extend(c.params.iter().map(|&p| (p, callee.span)));
                        self.cx.sized.push((c.ret, callee.span));
                    }
                    self.args("function", (&c.params, c.ret), &values, is_variadic, exp)?;
                    return Ok(c.ret);
                }
                Answer::Maybe => {
                    return Err(self.not_known("type annotations needed for the callee"));
                }
                Answer::No => {}
            }
        }
        let ty = self.show(ty);
        self.err(alloc::format!("expected function, found `{ty}`"))
    }

    /// How `f(..)` calls a value of type `ty`, and the type of the result.
    fn called(&mut self, ty: Ty) -> Answer<(CallBy, Callable)> {
        // A reference to an async closure, or a box, is dereferenced.
        let mut target = ty;
        loop {
            target = match self.kind(target) {
                TyKind::Ref(_, t) => self.shallow(t),
                TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.lang.boxed => {
                    match args[0].ty() {
                        Some(t) => self.shallow(t),
                        None => break,
                    }
                }
                _ => break,
            };
        }
        if let TyKind::Closure(id, args) = self.kind(target)
            && let Some(c) = self.async_closure(id, &args)
        {
            if target != ty {
                return Answer::No;
            }
            // The call takes the closure if its context demands no more.
            let info = self.out.closures.get(&id);
            let is_once = info.is_some_and(|c| c.demanded == Some(FnKind::FnOnce));
            let (by, ret) = match is_once {
                true => (CallBy::Trait(Family::Plain), c.owned),
                false => (CallBy::Closure, c.lent),
            };
            let (kind, params) = (c.kind, c.params);
            return Answer::Yes((by, Callable { kind, params, ret }));
        }
        match self.callable(ty, None, 0) {
            Answer::No => {}
            found => return found.map(|c| (CallBy::Trait(Family::Plain), c)),
        }
        self.async_callable(ty, None, 0).map(|c| {
            let ret = match c.kind {
                FnKind::Fn | FnKind::FnMut => c.lent,
                FnKind::FnOnce => c.owned,
            };
            let (kind, params) = (c.kind, c.params);
            (CallBy::Trait(Family::Async), Callable { kind, params, ret })
        })
    }

    /// `rustc_legacy_const_generics`: a call can give the const arguments of the function `ty`
    /// among the others, at the positions that the attribute states.
    fn const_args(&mut self, callee: &Expr, ty: Ty, args: &[Expr]) -> Res<()> {
        let ExprKind::Path { args: given, .. } = &callee.kind else {
            return Ok(());
        };
        let TyKind::FnDef(def, list) = self.kind(ty) else {
            return Ok(());
        };
        let attrs = self.sema.attrs_of(self.sema.def(def));
        let positions = legacy_const_positions(attrs);
        if positions.is_empty() || !given.ty_args().is_empty() {
            return Ok(());
        }
        let consts = positions.iter().filter_map(|&i| args.get(i));
        let consts: Vec<GenericArg> = consts.cloned().map(GenericArg::Const).collect();
        self.complete_args(def, &list, &consts)?;
        self.out.const_args.insert(expr_key(callee), positions);
        Ok(())
    }

    fn method_call(&mut self, key: Key, m: &MethodCallExpr, exp: Expect) -> Res<Ty> {
        let recv = self.expr(&m.receiver, Expect::None)?;
        self.span = m.span;
        let Some((found, adjust, _)) = self.find_method(recv, &m.method)? else {
            return self.not_found("method", &m.method, recv);
        };
        let def = found.def;
        self.check_feature(def)?;
        self.check_destructor(def)?;
        let args = m.args.iter().map(|a| a.span);
        self.call = Some([m.receiver.span].into_iter().chain(args).collect());
        self.complete_assoc(def, &found.args, &m.ty_args)?;
        self.call = None;
        let info = self.sema.def_info(def)?;
        let (params, ret) = self.instantiate_sig(&info.sig, &found.args);
        let args = found.args.into();
        self.out.callees.insert(key, Callee { def, args, adjust });
        let is_variadic = info.sig.call.is_variadic;
        self.args("method", (&params[1..], ret), &m.args, is_variadic, exp)?;
        if let Def::Trait(..) = self.sema.def(found.def) {
            self.cx.sized.push((ret, m.span));
        }
        Ok(ret)
    }

    /// Whether nothing shows that the type is not well-formed.
    fn can_be_formed(&mut self, ty: Ty) -> bool {
        let sized = core::mem::take(&mut self.cx.sized);
        let can_be = self.probe(|s| {
            let result = s.well_formed(ty).and_then(|()| s.solve());
            result.and_then(|()| s.check_sized()).is_ok()
        });
        self.cx.sized = sized;
        can_be
    }

    /// Checks the arguments of a call of a `callee` with these parameters and this result.
    fn args(
        &mut self,
        callee: &str,
        (formal, ret): (&[Ty], Ty),
        args: &[impl Borrow<Expr>],
        is_variadic: bool,
        exp: Expect,
    ) -> Res<()> {
        if args.len() < formal.len() || args.len() > formal.len() && !is_variadic {
            let count = |n: usize| match n {
                1 => String::from("1 argument"),
                n => alloc::format!("{n} arguments"),
            };
            let least = if is_variadic { "at least " } else { "" };
            let (takes, given) = (count(formal.len()), count(args.len()));
            let verb = if args.len() == 1 { "was" } else { "were" };
            return self.err(alloc::format!(
                "this {callee} takes {least}{takes} but {given} {verb} supplied"
            ));
        }
        // What the expected result says about the parameters.
        let mut expected = None;
        if let Some(t) = exp.only_has() {
            let (t, ret) = (self.structural(t)?, self.structural(ret)?);
            if !self.is_var(t) {
                // The result of a function pointer can be an associated type of what the expected
                // result tells.
                let is_open = |s: &mut Self, f: &Ty| {
                    let f = s.resolve(*f);
                    s.sema.tys.has(f, HAS_BINDER) && s.sema.tys.has(f, HAS_VAR)
                };
                let known = match formal.iter().any(|f| is_open(self, f)) {
                    true => self.pending.clone(),
                    false => Vec::new(),
                };
                expected = self.probe(|s| {
                    let mut fits = s.unify(t, ret);
                    if fits && !known.is_empty() {
                        s.pending.extend(known);
                        fits = s.solve().is_ok();
                    }
                    let wanted = formal.iter().map(|&f| s.resolve(f));
                    let wanted = fits.then(|| wanted.collect::<Vec<Ty>>())?;
                    wanted.iter().all(|&t| s.can_be_formed(t)).then_some(wanted)
                });
            }
        }
        let is_closure = |e: &Expr| matches!(e.kind, ExprKind::Closure(_));
        for closures in [false, true] {
            if closures {
                if !args.iter().any(|a| is_closure(a.borrow())) {
                    break;
                }
                self.meet_goals()?;
            }
            for (i, a) in args.iter().map(Borrow::borrow).enumerate() {
                if is_closure(a) != closures {
                    continue;
                }
                let Some(&f) = formal.get(i) else {
                    let ty = self.expr(a, Expect::None)?;
                    self.variable_args.push((ty, a.span));
                    continue;
                };
                let want = expected.as_ref().map_or(f, |e| e[i]);
                let want = self.structural(want)?;
                let hint = self.rvalue_hint(want);
                let ty = self.expr(a, hint)?;
                let to = hint.only_has().unwrap_or(f);
                self.coerce_expr(a, ty, to)?;
                self.equate(f, to)?;
            }
        }
        Ok(())
    }

    /// Checks that the variable arguments have types that C passes as they are. It promotes the
    /// others, which the callee relies on.
    pub(super) fn check_variable_args(&mut self) -> Res<()> {
        for (ty, span) in core::mem::take(&mut self.variable_args) {
            let ty = self.resolve(ty);
            self.span = span;
            let promoted = match self.kind(ty) {
                TyKind::Float(FloatKind::F32) => "c_double",
                TyKind::Bool | TyKind::Int(IntKind::I8 | IntKind::I16) => "c_int",
                TyKind::Int(IntKind::U8 | IntKind::U16) => "c_uint",
                TyKind::FnDef(..) => {
                    return self.err("can't pass a function item to a variadic function");
                }
                _ => continue,
            };
            let ty = self.show(ty);
            return self.err(alloc::format!(
                "can't pass `{ty}` to variadic function, cast to `{promoted}`"
            ));
        }
        Ok(())
    }

    /// The expression `e`, which waits for `future`.
    fn awaited(&mut self, e: &Expr, future: &Expr, pause: Pause) -> Res<Ty> {
        let ty = self.expr(future, Expect::None)?;
        let around = match self.frames.last().map(|f| &f.of) {
            Some(BodyOf::Coroutine(id)) => Some(self.sema.defs.unnamed[*id as usize].kind),
            _ => None,
        };
        if pause == Pause::Await && matches!(around, None | Some(UnnamedKind::GenBlock)) {
            let at = e.span.end_of("await".len());
            let message = "`await` is only allowed inside `async` functions and blocks";
            return Err(RustError::new(Phase::Sema, at, message));
        }
        if let Some(id) = self.frames.last().and_then(|f| f.of.unnamed())
            && let Some(info) = self.out.closures.get_mut(&id)
        {
            info.waits += 1;
        }
        let into = self.core_trait("future", "IntoFuture")?;
        let goal = self.trait_goal(into, alloc::vec![ty]);
        self.require(goal, 0);
        Ok(self.assoc_type(into, "Output", alloc::vec![ty]))
    }

    /// The field `field` of `base`, which the expression `e` names at its end.
    fn field(&mut self, e: &Expr, base: &Expr, field: &FieldName) -> Res<Ty> {
        let ty = self.expr(base, Expect::None)?;
        let ty = self.known(ty)?;
        let mut private = None;
        let mut steps = Derefs::new(ty);
        while let Some((n, t)) = steps.next(self) {
            match self.own_field(t, field)? {
                OwnField::Yes(i, t) => {
                    self.out.fields.insert(expr_key(e), (i, n));
                    return Ok(t);
                }
                OwnField::Private(message) => private = private.or(Some(message)),
                OwnField::No => {}
            }
        }
        let at = e.span.end_of(field.to_string().len());
        match private {
            Some(message) => Err(RustError::new(Phase::Sema, at, message)),
            None => self.no_field(ty, field, at),
        }
    }

    fn struct_literal(&mut self, e: &Expr, s: &StructLitExpr, exp: Expect) -> Res<Ty> {
        let (variant, args) = self.find_variant(&s.path, &s.args, e.span)?;
        let ty = self.sema.tys.adt(variant.adt, args.clone());
        self.cx.sized.push((ty, e.span));
        self.bounds_of_literal(e, s, &variant, &args)?;
        if let Some(t) = exp.only_has() {
            self.unify(t, ty);
        }
        let fields = self.variant_fields(&variant, &args)?;
        self.out.variants.insert(expr_key(e), variant);
        let names = s.fields.iter().map(|(n, e)| FieldUse::new(n, e.span));
        let names: Vec<FieldUse> = names.collect();
        let rest = match &s.base {
            Some(_) => Rest::Base,
            None if s.has_rest => Rest::Defaults,
            None => Rest::None,
        };
        let given = self.literal_fields(&variant, ty, &names, rest);
        let given = self.or_known_fields(given, &variant, &names)?;
        for ((_, value), i) in s.fields.iter().zip(given) {
            let ty = i.map_or(self.sema.tys.error, |i| fields[i].1);
            self.expr_to(value, ty)?;
        }
        if let Some(b) = &s.base {
            self.expr_to(b, ty)?;
        }
        Ok(ty)
    }

    /// Requires the bounds of the type of a struct literal, each at the field to which it
    /// belongs.
    fn bounds_of_literal(
        &mut self,
        e: &Expr,
        s: &StructLitExpr,
        variant: &Variant,
        args: &[Arg],
    ) -> Res<()> {
        let info = self.sema.adt_info(variant.adt)?;
        let declared = &info.variants[variant.index as usize].fields;
        let preds = self.sema.adt_preds(variant.adt)?;
        for p in preds.iter() {
            let given = s.fields.iter().filter_map(|(name, value)| {
                let is_it = |f: &&FieldInfo| self.sema.tys.name(f.name) == name;
                Some((declared.iter().find(is_it)?.ty, value.span))
            });
            let about = first_param(&self.sema.tys, p);
            let field = about.and_then(|about| self.only_about(about, given));
            self.span = field.unwrap_or(e.span);
            let p = p.subst(&mut self.cx.sema.tys, args);
            let p = self.normalize_goal(&p);
            self.require(p, 0);
        }
        self.span = e.span;
        let mut types = args.iter().filter_map(Arg::ty);
        types.try_for_each(|ty| self.well_formed(ty))
    }

    fn range(
        &mut self,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        exp: Expect,
    ) -> Res<Ty> {
        let name = match (start, end, inclusive) {
            (Some(_), Some(_), false) => "Range",
            (Some(_), Some(_), true) => "RangeInclusive",
            (Some(_), None, _) => "RangeFrom",
            (None, Some(_), false) => "RangeTo",
            (None, Some(_), true) => "RangeToInclusive",
            (None, None, _) => "RangeFull",
        };
        let id = self.core_adt("ops", name)?;
        let info = self.sema.adt_info(id)?;
        let args = self.fresh_args(&info.generics);
        let ty = self.sema.tys.adt(id, args.clone());
        if let Some(t) = exp.only_has() {
            self.unify(t, ty);
        }
        if let Some(Arg::Ty(idx)) = args.first() {
            for e in [start, end].into_iter().flatten() {
                self.expr_to(e, *idx)?;
            }
        }
        Ok(ty)
    }

    /// `x?`, a `match` with one arm that has a value and one that diverges.
    fn try_expr(&mut self, x: &Expr, exp: Expect) -> Res<Ty> {
        let ty = self.expr(x, Expect::None)?;
        let ty = self.value_ty(ty);
        let trait_id = self.core_trait("ops", "Try")?;
        let goal = self.trait_goal(trait_id, alloc::vec![ty]);
        self.require(goal, 0);
        let output = self.assoc_type(trait_id, "Output", alloc::vec![ty]);
        let residual = self.assoc_type(trait_id, "Residual", alloc::vec![ty]);
        let to = self.failure_target()?;
        if to.has_type {
            self.require_from_residual(to.target, residual)?;
        } else {
            let of = self.core_trait("ops", "Residual")?;
            let args = alloc::vec![residual, self.fresh()];
            let ty = self.assoc_type(of, "TryType", args);
            self.equate(to.target, ty)?;
        }
        let output = self.structural(output)?;
        let never = self.sema.tys.never;
        if output == never {
            return Ok(output);
        }
        let mut join = Join::new(self.arm_target(exp)?.1);
        self.join(&mut join, output, Some(x))?;
        self.join(&mut join, never, None)?;
        self.joined(join, false)
    }

    /// What `?` and `do yeet` leave: the innermost `try` block or the function.
    fn failure_target(&self) -> Res<TryBlock> {
        let Some(frame) = self.frames.last() else {
            return self.err("`?` outside of a function");
        };
        let outer = TryBlock {
            target: frame.ret.target,
            has_type: true,
        };
        Ok(frame.tries.last().unwrap_or(&outer).clone())
    }

    fn require_from_residual(&mut self, target: Ty, residual: Ty) -> Res<()> {
        let from = self.core_trait("ops", "FromResidual")?;
        let goal = self.trait_goal(from, alloc::vec![target, residual]);
        self.require(goal, 0);
        Ok(())
    }

    /// Checks a body inside the current one, with the result type `ret`. `e` is the body if it is
    /// no block.
    pub(super) fn nested_body(
        &mut self,
        of: BodyOf,
        ret: Ty,
        f: impl FnOnce(&mut Self) -> Res<Ty>,
        e: Option<&Expr>,
    ) -> Res<()> {
        let first_local = self.out.locals.len() as u32;
        self.frames.push(Frame {
            ret: Join::new(ret),
            exits: Vec::new(),
            tries: Vec::new(),
            of,
            first_local,
        });
        let diverges = core::mem::replace(&mut self.diverges, false);
        let ty = f(self)?;
        self.returns(ty, e)?;
        let never = self.sema.tys.never;
        if let Some(f) = self.frames.pop() {
            let joined = f.ret.ty(never);
            self.equate(ret, joined)?;
        }
        let unnamed = of.unnamed();
        if let Some(c) = unnamed.and_then(|id| self.out.closures.get_mut(&id)) {
            c.locals = first_local..self.out.locals.len() as u32;
        }
        self.diverges = diverges;
        Ok(())
    }

    fn closure(&mut self, e: &Expr, c: &Rc<ClosureExpr>, exp: Expect) -> Res<Ty> {
        let (params, body) = (&c.params[..], &c.body);
        let mut demand = None;
        if let Some(t) = exp.any() {
            let t = self.structural(t)?;
            demand = self.demanded(t);
        }
        let demand = demand.filter(|d| d.params.len() == params.len());
        let future = match &body.kind {
            ExprKind::Async(a) if a.of == AsyncOf::Closure => Some(a),
            _ => None,
        };
        let kind = match future {
            Some(_) => UnnamedKind::AsyncClosure,
            None => UnnamedKind::Closure,
        };
        let id = self.new_unnamed(kind, e.span);
        let mut types = Vec::with_capacity(params.len());
        for (i, p) in params.iter().enumerate() {
            let want = demand.as_ref().map(|d| d.params[i]);
            let given = match &p.ty {
                Some(te) => Some(self.lower_ty(te)?),
                None => None,
            };
            if let (Some(w), Some(g)) = (want, given) {
                self.equate(w, g)?;
            }
            types.push(match given.or(want) {
                Some(t) => t,
                None => self.fresh(),
            });
        }
        // The result, or the output of the future.
        let declared = future.map_or(&c.ret, |a| &a.ret).as_deref();
        let want = match (&demand, future) {
            (Some(d), None) if d.family == Family::Plain => Some(d.ret),
            (Some(d), Some(_)) if d.family == Family::Async => Some(d.ret),
            (Some(d), Some(_)) => {
                let t = self.structural(d.ret)?;
                self.expected_output(t)
            }
            _ => None,
        };
        let ret = match (declared, want) {
            (Some(te), want) => {
                let ret = self.lower_ty(te)?;
                if let Some(w) = want {
                    // If they differ, the bound that has the expected type reports it.
                    self.unify(w, ret);
                }
                ret
            }
            (None, Some(w)) => w,
            (None, None) => self.fresh(),
        };
        let futures = future.map(|_| Futures {
            lent: self.new_unnamed(
                UnnamedKind::AsyncBody {
                    of: id,
                    is_owned: false,
                },
                body.span,
            ),
            owned: self.new_unnamed(
                UnnamedKind::AsyncBody {
                    of: id,
                    is_owned: true,
                },
                body.span,
            ),
        });
        self.out.nested.insert(expr_key(e), id);
        let args = self.own_args();
        let ty = TyKind::Closure(id, Rc::clone(&args));
        let ty = self.sema.tys.mk(ty);
        let sig = ClosureSig {
            params: types.clone(),
            ret,
            futures,
            binds: match &demand {
                Some(d) => d.binds.clone(),
                None => self.bound_by_params(params)?,
            },
        };
        self.cx.closures.insert(id, sig);
        self.out.closures.insert(
            id,
            ClosureInfo {
                params: types.clone(),
                ret,
                futures,
                demanded: demand.map(|d| d.kind),
                names: Vec::new(),
                locals: 0..0,
                waits: 0,
                source: (self.scope.mod_id, Nested::Closure(Rc::clone(c))),
            },
        );
        let names = self.names.len();
        self.cx.sized.push((ret, body.span));
        let given = match futures {
            Some(f) => {
                let sig = ClosureSig {
                    params: Vec::new(),
                    ret,
                    futures: None,
                    binds: OwnLifetimes::default(),
                };
                self.cx.closures.insert(f.owned, sig);
                self.sema.tys.mk(TyKind::Coroutine(f.lent, args))
            }
            None => ret,
        };
        self.nested_body(
            BodyOf::Closure(id),
            given,
            |s| {
                let first = s.names.len();
                for (p, t) in params.iter().zip(types) {
                    s.param(&p.pat, t, first)?;
                }
                match (future, futures) {
                    (Some(a), Some(f)) => s.future(body, a, f.lent, ret),
                    _ => {
                        // The result is a coercion site as that of a function is.
                        let ty = s.expr(body, Expect::Has(ret))?;
                        s.reborrow(body, ty, ret);
                        Ok(ty)
                    }
                }
            },
            Some(body),
        )?;
        self.names.truncate(names);
        Ok(ty)
    }

    /// The signature that the expected type demands of a closure, and the family of the trait.
    fn demanded(&mut self, ty: Ty) -> Option<FnPred> {
        let preds: Vec<Pred> = match self.kind(ty) {
            TyKind::Var(_) => self.pending_bounds(ty),
            TyKind::Dyn(_) | TyKind::Opaque(..) => self.bounds_of(ty).to_vec(),
            TyKind::FnPtr(f) => {
                return Some(FnPred {
                    family: Family::Plain,
                    kind: FnKind::Fn,
                    callee: ty,
                    params: f.params.clone(),
                    ret: f.ret,
                    binds: f.binds.clone(),
                });
            }
            _ => return None,
        };
        let own = match self.kind(ty) {
            TyKind::Var(v) => Some(v),
            _ => None,
        };
        let mut found: Option<FnPred> = None;
        for p in preds.iter().filter(|p| matches!(p, Pred::Fn(_))) {
            // The supertrait of an object can have associated types of its arguments.
            let Pred::Fn(f) = self.normalize_goal(p) else {
                continue;
            };
            // A signature in terms of the closure's own type tells nothing.
            let names_own = |t: &Ty| own.is_some_and(|v| self.infer.occurs(&self.sema.tys, v, *t));
            if f.params.iter().chain([&f.ret]).any(names_own) {
                continue;
            }
            let Some(d) = &mut found else {
                found = Some(*f);
                continue;
            };
            // The closure has one signature for all of them.
            d.kind = d.kind.min(f.kind);
            let pairs = d.params.iter().zip(&f.params).chain([(&d.ret, &f.ret)]);
            let pairs: Vec<(Ty, Ty)> = pairs.map(|(&a, &b)| (a, b)).collect();
            for (a, b) in pairs {
                self.unify(a, b);
            }
        }
        found
    }

    /// What a pointer to a closure with these parameters binds, if its context does not tell its
    /// signature.
    fn bound_by_params(&mut self, params: &[ClosureParam]) -> Res<OwnLifetimes> {
        if params.iter().all(|p| p.ty.is_none()) {
            return Ok(OwnLifetimes::default());
        }
        let pointer = self.lower_with(|l| l.pointer_to_closure(params))?;
        let pointer = self.normalize(pointer);
        Ok(OwnLifetimes(self.sema.tys.kind(pointer).binds().clone()))
    }

    /// What the open obligations say about the variable `ty`, with the supertraits.
    fn pending_bounds(&mut self, ty: Ty) -> Vec<Pred> {
        let mut out = Vec::new();
        for o in self.pending.clone() {
            let of = o.pred.self_ty(&self.sema.tys);
            if self.shallow(of) == ty {
                out.push(o.pred);
            }
        }
        self.elaborate(&mut out);
        out
    }

    /// The arguments of the closure types of this body: the parameters of its function.
    fn own_args(&mut self) -> Args {
        let generics = Rc::clone(&self.scope.generics);
        generics.identity(&mut self.cx.sema.tys).into()
    }

    fn coroutine(&mut self, e: &Expr, a: &Rc<AsyncExpr>, exp: Expect) -> Res<Ty> {
        let output = match (&a.ret, exp.any()) {
            (Some(te), _) => self.lower_ty(te)?,
            (None, Some(t)) => {
                let t = self.structural(t)?;
                match self.expected_output(t) {
                    Some(t) => t,
                    None => self.fresh(),
                }
            }
            (None, None) => self.fresh(),
        };
        let kind = match a.of {
            // The body of an async closure is checked with the closure.
            AsyncOf::Block { .. } | AsyncOf::Closure => UnnamedKind::AsyncBlock,
            AsyncOf::Gen { .. } => UnnamedKind::GenBlock,
            AsyncOf::Fn => UnnamedKind::AsyncFn(self.def),
        };
        let id = self.new_unnamed(kind, e.span);
        self.future(e, a, id, output)
    }

    /// Checks the body of the future `e`, whose type is the coroutine `id`.
    fn future(&mut self, e: &Expr, a: &Rc<AsyncExpr>, id: u32, output: Ty) -> Res<Ty> {
        let sig = ClosureSig {
            params: Vec::new(),
            ret: output,
            futures: None,
            binds: OwnLifetimes::default(),
        };
        self.cx.closures.insert(id, sig);
        self.out.nested.insert(expr_key(e), id);
        self.out.closures.insert(
            id,
            ClosureInfo {
                params: Vec::new(),
                ret: output,
                futures: None,
                demanded: None,
                names: Vec::new(),
                locals: 0..0,
                waits: 0,
                source: (self.scope.mod_id, Nested::Async(Rc::clone(a))),
            },
        );
        let of = BodyOf::Coroutine(id);
        self.nested_body(of, output, |s| s.block(&a.body, Expect::Has(output)), None)?;
        let args = self.own_args();
        let ty = self.sema.tys.mk(TyKind::Coroutine(id, args));
        self.out.exprs.insert(expr_key(e), ty);
        Ok(ty)
    }

    /// The output that the expected type demands of an `async` block.
    fn expected_output(&mut self, ty: Ty) -> Option<Ty> {
        let preds = match self.kind(ty) {
            TyKind::Var(_) => self.pending_bounds(ty),
            _ => self.bounds_of(ty).to_vec(),
        };
        let future = self.lang.future?;
        preds.into_iter().find_map(|p| match p {
            Pred::Proj(p, t)
                if matches!(self.sema.tys.kind(p), TyKind::Proj(f, ..) if *f == future) =>
            {
                Some(t)
            }
            _ => None,
        })
    }

    /// Checks that a value can be assigned to `lhs`, whose type is known: to a place, or to a
    /// struct or variant without fields if the assignment is one that `takes_apart` the value.
    fn check_target(&mut self, lhs: &Expr, takes_apart: bool) -> Res<()> {
        let is_place = match &lhs.kind {
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => {
                match self.out.values.get(&expr_key(lhs)) {
                    Some(Value::Local(_) | Value::Static(_)) => true,
                    Some(Value::Unit(..)) => takes_apart,
                    _ => false,
                }
            }
            _ => lhs.is_place(),
        };
        if is_place {
            return Ok(());
        }
        self.cx.span = lhs.span;
        self.err("invalid left-hand side of assignment")
    }

    /// Checks the assignment of a value of type `ty` to the places in `lhs`.
    fn assign_to(&mut self, lhs: &Expr, ty: Ty) -> Res<()> {
        self.span = lhs.span;
        self.out.exprs.insert(expr_key(lhs), ty);
        match &lhs.kind {
            _ if !takes_apart(lhs) => {
                let to = self.expr(lhs, Expect::None)?;
                self.check_target(lhs, true)?;
                self.coerce(lhs, ty, to)
            }
            ExprKind::Tuple(es) => {
                let rest = self.rest_among(es, "tuple")?;
                let ty = self.structural(ty)?;
                let types: Vec<Ty> = match self.kind(ty) {
                    TyKind::Tuple(ts) => ts.to_vec(),
                    _ => {
                        let ts: Vec<Ty> = es.iter().map(|_| self.fresh()).collect();
                        let tuple = self.sema.tys.tuple(ts.clone());
                        self.equate(ty, tuple)?;
                        ts
                    }
                };
                self.assign_elems(es, rest, &types)
            }
            ExprKind::Array(es) => {
                let rest = self.rest_among(es, "slice")?;
                let named = rest.map_or((es.len(), 0), |r| (r, es.len() - r - 1));
                let (elem, _) = self.elements(ty, named, rest.is_some(), true)?;
                for e in es.iter().filter(|e| !is_rest(e)) {
                    self.assign_to(e, elem)?;
                }
                Ok(())
            }
            ExprKind::StructLit(s) => {
                let (variant, args) = self.variant_path(&s.path, &s.args, lhs.span)?;
                let own = self.sema.tys.adt(variant.adt, args.clone());
                self.equate(ty, own)?;
                if s.base.is_some() {
                    return self.err(
                        "functional record updates are not allowed in destructuring assignments",
                    );
                }
                let fields = self.variant_fields(&variant, &args)?;
                self.out.variants.insert(expr_key(lhs), variant);
                let names = s.fields.iter().map(|(n, e)| FieldUse::new(n, e.span));
                let names: Vec<FieldUse> = names.collect();
                let given = self.pattern_fields(&variant, &names, s.has_rest)?;
                for ((_, e), i) in s.fields.iter().zip(given) {
                    self.assign_to(e, fields[i].1)?;
                }
                Ok(())
            }
            ExprKind::Call { callee, args } => {
                let ExprKind::Path { segs, args: given } = &callee.kind else {
                    return self.err("invalid left-hand side of assignment");
                };
                let (variant, own) = self.tuple_path(segs, given, callee.span)?;
                let adt = self.sema.tys.adt(variant.adt, own.clone());
                self.equate(ty, adt)?;
                let fields = self.variant_fields(&variant, &own)?;
                self.out.variants.insert(expr_key(lhs), variant);
                let types: Vec<Ty> = fields.iter().map(|(_, t)| *t).collect();
                let rest = self.rest_among(args, "tuple struct")?;
                self.assign_elems(args, rest, &types)
            }
            ExprKind::Range { .. } => match self.known(ty).map(|t| self.kind(t))? {
                TyKind::Tuple(_) => Ok(()),
                _ => self.err("mismatched types: expected a tuple"),
            },
            _ => Ok(()),
        }
    }

    /// The position of the `..` in the list `es` of an assignment.
    fn rest_among(&mut self, es: &[Expr], list: &str) -> Res<Option<usize>> {
        let mut found = (0..es.len()).filter(|&i| is_rest(&es[i]));
        let first = found.next();
        match found.next() {
            Some(second) => self.second_rest(es[second].span, list),
            None => Ok(first),
        }
    }

    fn assign_elems(&mut self, es: &[Expr], rest: Option<usize>, types: &[Ty]) -> Res<()> {
        let count = es.len() - usize::from(rest.is_some());
        if count > types.len() || rest.is_none() && count != types.len() {
            return self.err("the number of elements differs");
        }
        let skipped = types.len() - count;
        for (i, e) in es.iter().enumerate() {
            match rest {
                Some(r) if i == r => {}
                Some(r) if i > r => self.assign_to(e, types[i - 1 + skipped])?,
                _ => self.assign_to(e, types[i])?,
            }
        }
        Ok(())
    }

    /// Checks the operands of an `asm!`. The result says whether the end of a label is reached.
    pub(super) fn asm_operands(&mut self, operands: &[AsmOperandSpec]) -> Res<bool> {
        let mut reaches_end = false;
        for o in operands {
            match &o.kind {
                AsmOperandKind::In { expr, .. } => self.asm_input(expr)?,
                AsmOperandKind::Out { expr, .. } => {
                    if let Some(e) = expr {
                        self.asm_place(e)?;
                    }
                }
                AsmOperandKind::InOut {
                    in_expr, output, ..
                } => match output {
                    AsmOutput::Same => self.asm_place(in_expr)?,
                    AsmOutput::Discarded => self.asm_input(in_expr)?,
                    AsmOutput::Place(e) => {
                        self.asm_input(in_expr)?;
                        self.asm_place(e)?;
                    }
                },
                AsmOperandKind::Const(e) => {
                    self.names.push(InScope::Barrier);
                    self.expr(e, Expect::None)?;
                    self.names.pop();
                }
                AsmOperandKind::Sym(e) => {
                    self.expr(e, Expect::None)?;
                    let value = self.out.values.get(&expr_key(e));
                    if !matches!(value, Some(Value::Fn(..) | Value::Static(_))) {
                        return self.err("a `sym` operand must be a function or a static");
                    }
                }
                AsmOperandKind::Label(b) => {
                    let diverges = self.diverges;
                    let ty = self.block(b, Expect::Has(self.sema.tys.unit))?;
                    reaches_end |= ty != self.sema.tys.never;
                    self.diverges = diverges;
                }
            }
        }
        Ok(reaches_end)
    }

    /// The place that a register is for.
    fn asm_place(&mut self, e: &Expr) -> Res<()> {
        let ty = self.expr(e, Expect::None)?;
        self.registers.push((ty, e.span, Direction::Out));
        Ok(())
    }

    /// Whether the values of registers have types that fit there. Later statements can determine
    /// the types.
    pub(super) fn check_registers(&mut self) -> Res<()> {
        for (ty, span, direction) in core::mem::take(&mut self.registers) {
            self.span = span;
            let ty = self.known(ty)?;
            // An input without a value ends the code before the assembly.
            if direction == Direction::Out || ty != self.sema.tys.never {
                self.fits_register(ty)?;
            }
        }
        Ok(())
    }

    fn fits_register(&mut self, ty: Ty) -> Res<()> {
        let fits = match self.kind(ty) {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::FnPtr(_) | TyKind::Error => true,
            TyKind::Ptr(_, t) if self.cx.is_unsized(t) => {
                let ty = self.show(ty);
                let message = "cannot use value of unsized pointer type";
                return self.err(format!("{message} `{ty}` for inline assembly"));
            }
            TyKind::Ptr(..) => true,
            TyKind::Adt(id, args) if Some(id) == self.cx.lang.maybe_uninit => {
                return args[0].ty().map_or(Ok(()), |t| self.fits_register(t));
            }
            TyKind::Adt(id, _) => self.sema.adt_decl(id)?.repr.is_simd,
            _ => false,
        };
        if fits {
            return Ok(());
        }
        let ty = self.show(ty);
        self.err(format!(
            "cannot use value of type `{ty}` for inline assembly"
        ))
    }

    /// References and function items are passed as pointers.
    fn asm_input(&mut self, e: &Expr) -> Res<()> {
        let ty = self.expr(e, Expect::None)?;
        self.span = e.span;
        let ty = self.known(ty)?;
        let to = match self.kind(ty) {
            TyKind::Ref(mutable, t) => Some(self.sema.tys.mk(TyKind::Ptr(mutable, t))),
            _ => self.fn_ptr_of(ty),
        };
        if let Some(to) = to {
            self.coerce_expr(e, ty, to)?;
        }
        self.registers
            .push((to.unwrap_or(ty), e.span, Direction::In));
        Ok(())
    }
}
