//! Expressions and statements.

use super::super::constant::Now;
use super::super::typeck::body::Value;
use super::super::typeck::expr::{is_rest, takes_apart};
use super::super::typeck::ty::{AdtId, Arg, Const, TyKind};
use super::pat::sequence;
use super::*;
use crate::rust::span::Edition;
use crate::rust::types::MonoArg;

impl Lowerer<'_> {
    pub(super) fn is_place(&self, e: &Expr) -> bool {
        self.types.is_place(e)
    }

    /// The value of `e` before a coercion. A place stands for the value in it.
    pub(super) fn expr(&mut self, e: &Expr) -> Res<HirExpr> {
        let r = match self.is_place(e) {
            // A reborrow takes the access to the place that the new reference gives.
            true => self.hir_place(e, self.types.reborrows.get(&expr_key(e)) == Some(&true)),
            false => self.value(e),
        };
        r.map_err(|err| err.or_at(e.span))
    }

    fn value(&mut self, e: &Expr) -> Res<HirExpr> {
        let (span, ty) = (e.span, self.ty_of(e)?);
        let kind = match &e.kind {
            ExprKind::IntLit { value, .. } => {
                let number = HirExprKind::IntLit(value.get() as i128);
                if matches!(self.sema.types.get(ty), TypeKind::Struct(_))
                    && let TypeKind::Struct(s) = self.with_parts(ty, span)?
                {
                    // The library's type of the numbers in a range.
                    let field = hir(number, s.fields[0].ty, span);
                    HirExprKind::StructInit {
                        fields: alloc::vec![(0, field)],
                    }
                } else {
                    number
                }
            }
            ExprKind::FloatLit(f) => HirExprKind::FloatLit(f.rounded(ty == TY_F32)),
            ExprKind::BoolLit(b) => HirExprKind::BoolLit(*b),
            ExprKind::CharLit(c) => HirExprKind::CharLit(u32::from(*c)),
            ExprKind::ByteLit(b) => HirExprKind::IntLit(i128::from(*b)),
            ExprKind::StrLit(s) => HirExprKind::StrLit(s.clone()),
            ExprKind::ByteStrLit(b) => HirExprKind::ByteStrLit(b.clone()),
            ExprKind::CStrLit(b) => HirExprKind::ByteStrLit([b.as_slice(), &[0]].concat()),
            ExprKind::InvalidLit(reason) => return self.err(span, reason.clone()),
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => return self.path_value(e),
            ExprKind::Block { label, block, .. } => match label {
                None => return self.block_expr(block, ty),
                Some(_) => {
                    let id = self.enter(label.as_ref(), false, ty);
                    let block = Box::new(self.block(block, ty)?);
                    self.leave();
                    let label_id = Some(id);
                    HirExprKind::Block { label_id, block }
                }
            },
            ExprKind::ConstBlock(b) => return self.const_block(b, ty, span),
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let cond = Box::new(self.expr_to(cond, TY_BOOL)?);
                let then_blk = Box::new(self.branch(then_blk, ty)?);
                let else_expr = match else_expr {
                    Some(x) => Some(Box::new(self.expr_to(x, ty)?)),
                    None => None,
                };
                HirExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                }
            }
            ExprKind::IfLet(i) => {
                let s = self.scrutinee(&i.scrutinee, &[&i.pat], None)?;
                let (pat, lets) = self.arm(&s, &i.pat, false)?;
                let then_blk = Box::new(self.branch(&i.then_blk, ty)?);
                let else_expr = match &i.else_expr {
                    Some(x) => Some(Box::new(self.expr_to(x, ty)?)),
                    None => None,
                };
                if span.edition() >= Edition::E2024 {
                    HirExprKind::If {
                        cond: Box::new(matches(s.place, pat, lets, span)),
                        then_blk,
                        else_expr,
                    }
                } else {
                    // The temporaries live as long as those of the statement.
                    let (then_ty, label_id) = (then_blk.ty, None);
                    let block = then_blk;
                    let then = hir(HirExprKind::Block { label_id, block }, then_ty, span);
                    let otherwise = else_expr.map_or_else(|| unit(span), |e| *e);
                    return Ok(either(s.place, pat, after(lets, then), otherwise, ty, span));
                }
            }
            ExprKind::Let { pat, scrutinee } => {
                let s = self.scrutinee(scrutinee, &[pat], None)?;
                let (pat, lets) = self.arm(&s, pat, false)?;
                return Ok(matches(s.place, pat, lets, span));
            }
            ExprKind::Match {
                scrutinee, arms, ..
            } => self.match_expr(scrutinee, arms, ty)?,
            ExprKind::Loop { label, body } => {
                let label_id = self.enter(label.as_ref(), true, ty);
                let body = Box::new(self.branch(body, TY_UNIT)?);
                self.leave();
                HirExprKind::Loop { label_id, body }
            }
            ExprKind::While(w) => {
                let id = self.enter(w.label.as_ref(), true, ty);
                let cond = Box::new(self.expr_to(&w.cond, TY_BOOL)?);
                let then_blk = Box::new(self.branch(&w.body, TY_UNIT)?);
                self.leave();
                let kind = HirExprKind::If {
                    cond,
                    then_blk,
                    else_expr: Some(Box::new(break_to(id, None, span))),
                };
                repeat(id, hir(kind, TY_UNIT, span))
            }
            ExprKind::WhileLet(w) => {
                let id = self.enter(w.label.as_ref(), true, ty);
                let s = self.scrutinee(&w.scrutinee, &[&w.pat], None)?;
                let (pat, lets) = self.arm(&s, &w.pat, false)?;
                let then_blk = Box::new(self.branch(&w.body, TY_UNIT)?);
                self.leave();
                let kind = HirExprKind::If {
                    cond: Box::new(matches(s.place, pat, lets, span)),
                    then_blk,
                    else_expr: Some(Box::new(break_to(id, None, span))),
                };
                repeat(id, hir(kind, TY_UNIT, span))
            }
            ExprKind::For(f) => self.for_loop(f, span)?,
            ExprKind::Break { label, value } => {
                let (label_id, ty) = self.exit(label.as_ref(), false, span)?;
                let value = match value {
                    Some(v) => Some(Box::new(self.expr_to(v, ty)?)),
                    None => None,
                };
                HirExprKind::Break { label_id, value }
            }
            ExprKind::Continue { label } => {
                let (label_id, _) = self.exit(label.as_ref(), true, span)?;
                HirExprKind::Continue { label_id }
            }
            ExprKind::Return { value } => {
                let ret = self.frame().ret;
                let value = match value {
                    Some(v) => Some(Box::new(self.expr_to(v, ret)?)),
                    None => None,
                };
                HirExprKind::Return { value }
            }
            ExprKind::Unary { op, expr } => return self.unary_op(e, *op, expr, ty),
            ExprKind::Binary { op, lhs, rhs } => return self.binary_op(e, *op, lhs, rhs, ty),
            ExprKind::Assign { lhs, rhs } => return self.assign(lhs, rhs, span),
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                return self.compound_assign(e, *op, lhs, rhs);
            }
            ExprKind::Cast { expr, .. } => {
                let v = match self.named_discriminant(expr, ty)? {
                    Some(v) => v,
                    None => self.expr(expr)?,
                };
                return match self.types.through.contains_key(&expr_key(expr)) {
                    true => self.value_to(expr, v, ty),
                    false => self.cast_to(v, ty),
                };
            }
            ExprKind::Call { callee, args } => return self.call(e, callee, args),
            ExprKind::MethodCall(m) => return self.method_call(e, m),
            ExprKind::Await { future, .. } => return self.await_expr(future, ty, span),
            ExprKind::Tuple(es) => {
                let tys = self.field_tys(ty, 0);
                HirExprKind::TupleInit(self.arguments(es, &tys)?)
            }
            ExprKind::Array(es) => {
                let elem = self.elem_ty(ty, span)?;
                let values = es.iter().map(|x| self.expr_to(x, elem));
                HirExprKind::ArrayInit(values.collect::<Res<_>>()?)
            }
            ExprKind::ArrayRepeat { value, .. } => {
                let elem = self.elem_ty(ty, span)?;
                let TypeKind::Array { len, .. } = *self.sema.types.get(ty) else {
                    return self.err(span, "the value is not an array");
                };
                if len == 0 {
                    // The value of anything but a constant is evaluated, and dropped at once. A
                    // constant without a value ends a function that does not know the length.
                    let ends = |s: &mut Self| match s
                        .types
                        .exprs
                        .get(&expr_key(e))
                        .map(|t| s.sema.tys.kind(*t))
                    {
                        Some(TyKind::Array(_, Const::Value(_))) => Ok(false),
                        _ => s.ty_of(value).map(|t| t == TY_NEVER),
                    };
                    // That it is cast to its other type does not evaluate it.
                    let mut operand = &**value;
                    while let ExprKind::Cast { expr, .. } = &operand.kind {
                        operand = expr;
                    }
                    let stmts = match self.types.is_constant(operand) && !ends(self)? {
                        true => Vec::new(),
                        false => alloc::vec![stmt(self.expr_to(value, elem)?)],
                    };
                    let none = hir(HirExprKind::ArrayInit(Vec::new()), ty, span);
                    let block = Box::new(HirBlock {
                        stmts,
                        ty,
                        tail: Some(Box::new(none)),
                        span,
                    });
                    let label_id = None;
                    return Ok(hir(HirExprKind::Block { label_id, block }, ty, span));
                }
                let value = Box::new(self.expr_to(value, elem)?);
                HirExprKind::ArrayRepeat { value, len }
            }
            ExprKind::StructLit(s) => return self.struct_literal(e, s, ty),
            ExprKind::Closure(_) | ExprKind::Async(_) => return self.nested(e),
            ExprKind::Range { start, end, .. } => {
                let tys = self.field_tys(ty, 0);
                let mut fields = Vec::new();
                for (name, x) in [("start", start), ("end", end)] {
                    if let (Some(x), Some(i)) = (x, self.sema.field_named(ty, 0, name)) {
                        fields.push((i, self.expr_to(x, tys[i])?));
                    }
                }
                if let Some(i) = self.sema.field_named(ty, 0, "exhausted") {
                    fields.push((i, hir(HirExprKind::BoolLit(false), TY_BOOL, span)));
                }
                return self.aggregate(ty, 0, fields, span);
            }
            ExprKind::Try(x) => return self.try_expr(x, ty, span),
            ExprKind::Yeet(value) => return self.yeet(value.as_deref(), span),
            ExprKind::TryBlock(t) => {
                let id = self.sema.fresh_label_id();
                let output = self.projected(("ops", "Try"), "Output", ty)?;
                self.frame().tries.push((id, ty));
                let value = self.block_expr(&t.body, output)?;
                self.frame().tries.pop();
                let value = match value.ty {
                    TY_NEVER => value,
                    _ => {
                        self.call_trait(("ops", "Try", "from_output"), &[ty], alloc::vec![value])?
                    }
                };
                let block = Box::new(HirBlock {
                    stmts: Vec::new(),
                    ty: value.ty,
                    tail: Some(Box::new(value)),
                    span,
                });
                let label_id = Some(id);
                HirExprKind::Block { label_id, block }
            }
            ExprKind::OffsetOf { .. } => {
                let types = Rc::clone(&self.types);
                let Some((ty, path)) = types.offsets.get(&expr_key(e)) else {
                    return self.err(span, "the type was not checked");
                };
                let ty = self.id_of(*ty)?;
                HirExprKind::IntLit(i128::from(self.sema.offset_of(ty, path, span)?))
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => {
                return self.err(span, "a field or an element is a place");
            }
            ExprKind::InlineAsm(a) => return self.inline_asm(a, span),
            ExprKind::NakedAsm(_) => return self.err(span, NakedAsmExpr::MISPLACED),
        };
        Ok(hir(kind, ty, span))
    }

    fn elem_ty(&self, ty: TypeId, span: Span) -> Res<TypeId> {
        match self.sema.types.get(ty) {
            TypeKind::Array { elem, .. } => Ok(*elem),
            _ => self.err(span, "the value is not an array"),
        }
    }

    /// The type `<ty as Trait>::name` for a trait of `core`.
    pub(super) fn projected(
        &mut self,
        (module, name): (&str, &str),
        assoc: &str,
        ty: TypeId,
    ) -> Res<TypeId> {
        let ty = self.sema.ty_of(ty);
        let Some(trait_id) = self.sema.core_trait_id(module, name) else {
            return Err(self.sema.type_error("missing a trait of `core` for", ty));
        };
        let assoc = self.sema.tys.symbol(assoc);
        let args = Rc::new([Arg::Ty(ty)]);
        let ty = self.sema.tys.mk(TyKind::Proj(trait_id, assoc, args));
        let ty = self.sema.concrete(ty)?;
        self.sema.type_id_of(ty)
    }

    /// What the path `e`, which does not name a variable or a static, stands for.
    pub(super) fn path_value(&mut self, e: &Expr) -> Res<HirExpr> {
        let types = Rc::clone(&self.types);
        let (span, key) = (e.span, expr_key(e));
        let ty = self.ty_of(e)?;
        if let Some(value) = self.constant_expr(key, ty, span)? {
            return Ok(value);
        }
        let kind = match types.values.get(&key) {
            Some(Value::ConstParam(i)) => {
                // A constant in a type is evaluated once, without arguments.
                let Some(Arg::Const(Const::Value(v))) = self.args.get(*i as usize).copied() else {
                    return self.err(span, "constant expression depends on a generic parameter");
                };
                match self.kind(ty) {
                    TypeKind::Bool => HirExprKind::BoolLit(v != 0),
                    TypeKind::Char => HirExprKind::CharLit(v as u32),
                    _ => HirExprKind::IntLit(v),
                }
            }
            Some(Value::Fn(..)) => HirExprKind::StructInit { fields: Vec::new() },
            Some(Value::Unit(_, i)) => return self.aggregate(ty, *i, Vec::new(), span),
            _ => return self.err(span, "the path was not checked"),
        };
        Ok(hir(kind, ty, span))
    }

    fn enter(&mut self, label: Option<&String>, is_loop: bool, ty: TypeId) -> LabelId {
        let (id, label) = (self.sema.fresh_label_id(), label.cloned());
        self.frame().exits.push(Exit {
            label,
            is_loop,
            id,
            ty,
        });
        id
    }

    fn leave(&mut self) {
        self.frame().exits.pop();
    }

    /// The label and the type of the loop or block that a jump leaves.
    fn exit(
        &mut self,
        label: Option<&String>,
        needs_loop: bool,
        span: Span,
    ) -> Res<(LabelId, TypeId)> {
        let fits = |e: &&Exit| match label {
            Some(l) => e.label.as_ref() == Some(l) && (e.is_loop || !needs_loop),
            None => e.is_loop,
        };
        match self.frame().exits.iter().rev().find(fits) {
            Some(e) => Ok((e.id, e.ty)),
            None => self.err(span, "the jump does not leave a loop"),
        }
    }

    /// The block, whose tail is coerced to the type `to`.
    fn const_block(&mut self, b: &Block, ty: TypeId, span: Span) -> Res<HirExpr> {
        let outer = self.sema.begin_evaluation(Now::Constant, span)?;
        self.frames.push(Frame::new(ty));
        if let Some(tail) = &b.tail {
            self.extends_like_let(tail);
        }
        let around = core::mem::replace(&mut self.in_constant, true);
        let value = self.block_expr(b, ty);
        self.in_constant = around;
        let locals = self.frames.pop().map(|f| f.locals).unwrap_or_default();
        let value = value.and_then(|value| self.sema.interpret(&locals.0, &value, span));
        self.sema.constants.leave(outer);
        match value {
            Ok(value) => Ok(Sema::const_expr(&value, ty, span)),
            // Its operands are known when the program runs.
            Err(_) if self.is_premature() => self.block_expr(b, ty),
            Err(e) => Err(e.or_at(span)),
        }
    }

    /// The discriminant of the variant that the path `e` names, for a cast to `to`. It does not
    /// depend on the layout of the enum, whose other discriminants can depend on it.
    fn named_discriminant(&mut self, e: &Expr, to: TypeId) -> Res<Option<HirExpr>> {
        let key = expr_key(e);
        let (Some(&Value::Unit(_, index)), Some(&ty)) =
            (self.types.values.get(&key), self.types.exprs.get(&key))
        else {
            return Ok(None);
        };
        let ty = self.sema.instance_ty(ty, &self.args)?;
        // The layout can depend on the value.
        let id = self.sema.name_type(ty)?;
        let declared = self.sema.declaration(id).filter(|_| id != to);
        let Some(ty) = declared.map(|d| d.discriminant_ty()) else {
            return Ok(None);
        };
        let value = self.sema.discriminant(id, index as usize)?;
        Ok(Some(HirExpr::int(value, ty, e.span)))
    }

    pub(super) fn block(&mut self, b: &Block, to: TypeId) -> Res<HirBlock> {
        let outer = self.mods.len();
        let mod_id = self.sema.block_scope(self.mod_id(), b);
        self.mods.push(mod_id);
        let mut stmts = Vec::with_capacity(b.stmts.len());
        for s in &b.stmts {
            self.statement(s, &mut stmts)?;
        }
        let tail = match &b.tail {
            Some(t) => {
                let tail = self.expr_to(t, to)?;
                // Before the edition of 2024, its temporaries are those of the statement.
                Some(Box::new(match b.span.edition() {
                    Edition::E2024 => scope(tail),
                    _ => tail,
                }))
            }
            None => None,
        };
        self.mods.truncate(outer);
        // A block without a tail and with another type than `()` does not reach its end.
        let ty = match &tail {
            Some(t) => t.ty,
            None if to == TY_UNIT => TY_UNIT,
            None => TY_NEVER,
        };
        Ok(HirBlock {
            stmts,
            tail,
            ty,
            span: b.span,
        })
    }

    /// The block of a branch or of a loop, whose temporaries end with it.
    fn branch(&mut self, b: &Block, to: TypeId) -> Res<HirBlock> {
        let inner = self.block(b, to)?;
        let is_super = |s: &Stmt| matches!(&s.kind, StmtKind::Let(l) if l.is_super);
        if !b.stmts.iter().any(is_super) && inner.tail.as_ref().is_none_or(|t| ends_itself(t)) {
            return Ok(inner);
        }
        let (ty, span, label_id) = (inner.ty, inner.span, None);
        let block = Box::new(inner);
        let inner = hir(HirExprKind::Block { label_id, block }, ty, span);
        Ok(HirBlock {
            stmts: Vec::new(),
            tail: Some(Box::new(scope(inner))),
            ty,
            span,
        })
    }

    pub(super) fn block_expr(&mut self, b: &Block, to: TypeId) -> Res<HirExpr> {
        let block = Box::new(self.block(b, to)?);
        let ty = block.ty;
        let label_id = None;
        Ok(hir(HirExprKind::Block { label_id, block }, ty, b.span))
    }

    fn statement(&mut self, s: &Stmt, out: &mut Vec<HirStmt>) -> Res<()> {
        let span = s.span;
        let l = match &s.kind {
            StmtKind::Let(l) => l,
            StmtKind::Expr { expr, .. } => {
                let expr = self.expr(expr)?;
                out.push(HirStmt::Expr { expr, span });
                return Ok(());
            }
        };
        let ty = self.pat_ty(&l.pat)?;
        let Some(init) = &l.init else {
            let pat = Box::new(self.pattern(&l.pat, ty)?);
            let init = None;
            out.push(HirStmt::Let { pat, init, span });
            return Ok(());
        };
        let lives = self.extends(l);
        let s = self.scrutinee(init, &[&l.pat], Some(ty))?;
        let Some(b) = &l.else_blk else {
            let first = self.frame().locals.0.len();
            self.bind(s, &l.pat, span, out)?;
            for local in &mut self.frame().locals.0[first..] {
                local.lives = lives;
            }
            return Ok(());
        };
        let otherwise = self.branch(b, TY_NEVER)?;
        let (pat, lets) = self.arm(&s, &l.pat, false)?;
        out.push(HirStmt::LetElse(Box::new(HirLetElse {
            pat,
            init: s.place,
            otherwise,
            span,
        })));
        out.extend(lets);
        Ok(())
    }

    fn match_expr(&mut self, e: &Expr, arms: &[MatchArm], ty: TypeId) -> Res<HirExprKind> {
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        let mut s = self.scrutinee(e, &pats, None)?;
        let mut out = Vec::with_capacity(arms.len());
        let mut is_seen = false;
        for a in arms {
            let (mut pat, lets) = self.arm(&s, &a.pat, a.guard.is_some())?;
            let guard = match &a.guard {
                Some(g) => {
                    let mut guard = self.expr_to(g, TY_BOOL)?;
                    is_seen |= self.see_parts(&mut pat, &mut guard);
                    Some(guard)
                }
                None => None,
            };
            let body = after(lets, self.expr_to(&a.body, ty)?);
            out.push(HirMatchArm {
                pat,
                guard,
                body,
                span: a.span,
            });
        }
        if is_seen {
            s.place = self.lasting(s.place, false);
        }
        Ok(HirExprKind::Match(Box::new(HirMatch {
            scrutinee: Box::new(s.place),
            arms: out,
            drop_before_else: false,
        })))
    }

    fn for_loop(&mut self, f: &ForExpr, span: Span) -> Res<HirExprKind> {
        let v = self.expr(&f.iter)?;
        let ty = v.ty;
        let into = ("iter", "IntoIterator", "into_iter");
        let iter = self.call_trait(into, &[ty], alloc::vec![v])?;
        let ty = iter.ty;
        let id = self.temp("iter", ty, span);
        let label = self.enter(f.label.as_ref(), true, TY_UNIT);
        let next = self.addr_of(local(id, ty, span), true);
        let next = self.call_trait(("iter", "Iterator", "next"), &[ty], alloc::vec![next])?;
        let item = self.pat_ty(&f.pat)?;
        let item = self.pattern(&f.pat, item)?;
        let some = self.variant_pat(next.ty, "Some", alloc::vec![(0, item)], span)?;
        let body = self.block_expr(&f.body, TY_UNIT)?;
        self.leave();
        let stop = break_to(label, None, span);
        let step = HirMatch {
            scrutinee: Box::new(next),
            arms: arms(some, body, stop),
            drop_before_else: false,
        };
        let step = hir(HirExprKind::Match(Box::new(step)), TY_UNIT, span);
        // The temporaries of the iterator expression live as long as the loop.
        let whole = HirMatchArm {
            pat: binding(id, false, ty, span),
            guard: None,
            body: hir(repeat(label, step), TY_UNIT, span),
            span,
        };
        Ok(HirExprKind::Match(Box::new(HirMatch {
            scrutinee: Box::new(iter),
            arms: alloc::vec![whole],
            drop_before_else: false,
        })))
    }

    fn is_scalar(&self, ty: TypeId) -> bool {
        matches!(
            self.sema.types.get(ty),
            TypeKind::Int(_)
                | TypeKind::Float(_)
                | TypeKind::Bool
                | TypeKind::Char
                | TypeKind::Never
        )
    }

    /// Whether comparisons of values of type `ty` are built in.
    fn is_comparable(&self, ty: TypeId) -> bool {
        self.is_scalar(ty)
            || matches!(
                self.sema.types.get(ty),
                TypeKind::Ptr { .. } | TypeKind::FnPtr(_)
            )
    }

    fn call_operator(&mut self, e: &Expr, values: Vec<HirExpr>) -> Res<HirExpr> {
        let types = Rc::clone(&self.types);
        let Some(c) = types.callees.get(&expr_key(e)) else {
            return self.err(e.span, "the operator was not checked");
        };
        let args = self.concrete(&c.args)?;
        self.call_fn(c.def, &args, values, e.span)
    }

    fn unary_op(&mut self, e: &Expr, op: UnaryOp, x: &Expr, ty: TypeId) -> Res<HirExpr> {
        let span = e.span;
        let mutable = matches!(op, UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut);
        match op {
            UnaryOp::AddrOf | UnaryOp::AddrOfMut => {
                let p = self.hir_place(x, mutable)?;
                // There is no value to borrow.
                if p.ty == TY_NEVER && !p.is_place() {
                    return Ok(p);
                }
                return Ok(HirExpr {
                    span,
                    ..self.addr_of(p, mutable)
                });
            }
            UnaryOp::RawAddrOfConst | UnaryOp::RawAddrOfMut => {
                let p = self.hir_place(x, mutable)?;
                return Ok(unary(op, p, ty));
            }
            UnaryOp::Deref | UnaryOp::Neg | UnaryOp::Not => {}
        }
        let v = self.expr(x)?;
        if !self.is_scalar(v.ty) {
            return self.call_operator(e, alloc::vec![v]);
        }
        // `-128i8` is a number. The negation of another expression can overflow.
        let is_literal = matches!(x.kind, ExprKind::IntLit { .. });
        let kind = match (op, v.kind) {
            (UnaryOp::Neg, HirExprKind::IntLit(v)) if is_literal => {
                HirExprKind::IntLit(v.wrapping_neg())
            }
            (UnaryOp::Neg, HirExprKind::FloatLit(v)) => HirExprKind::FloatLit(-v),
            (_, kind) => {
                let expr = Box::new(HirExpr { kind, ..v });
                HirExprKind::Unary { op, expr }
            }
        };
        Ok(hir(kind, ty, span))
    }

    fn binary_op(
        &mut self,
        e: &Expr,
        op: BinOpKind,
        lhs: &Expr,
        rhs: &Expr,
        ty: TypeId,
    ) -> Res<HirExpr> {
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            let lhs = Box::new(self.expr_to(lhs, TY_BOOL)?);
            let rhs = Box::new(self.expr_to(rhs, TY_BOOL)?);
            return Ok(hir(HirExprKind::Binary { op, lhs, rhs }, ty, e.span));
        }
        let tys = self.operator_types(e)?;
        let is_builtin = |s: &Self, t| match op.is_comparison() {
            true => s.is_comparable(t),
            false => s.is_scalar(t),
        };
        if tys.iter().all(|&t| is_builtin(self, t)) {
            let lhs = Box::new(self.expr_to(lhs, tys[0])?);
            let rhs = Box::new(self.expr_to(rhs, tys[1])?);
            return Ok(hir(HirExprKind::Binary { op, lhs, rhs }, ty, e.span));
        }
        let mut values = Vec::with_capacity(2);
        for (x, &t) in [lhs, rhs].into_iter().zip(&tys) {
            let v = self.expr_to(x, t)?;
            values.push(match op.is_comparison() {
                true => self.addr_of(v, false),
                false => v,
            });
        }
        self.call_operator(e, values)
    }

    fn compound_assign(&mut self, e: &Expr, op: BinOpKind, lhs: &Expr, rhs: &Expr) -> Res<HirExpr> {
        let tys = self.operator_types(e)?;
        // Builtin operators evaluate the right side first, the methods of traits the left one.
        let is_builtin = self.types.are_primitive(&self.sema.tys, [lhs, rhs]);
        let lhs = self.hir_place(lhs, true)?;
        let rhs = self.expr_to(rhs, tys[1])?;
        if is_builtin {
            let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
            let kind = HirExprKind::CompoundAssign { op, lhs, rhs };
            return Ok(hir(kind, TY_UNIT, e.span));
        }
        let lhs = self.addr_of(lhs, true);
        self.call_operator(e, alloc::vec![lhs, rhs])
    }

    fn assign(&mut self, lhs: &Expr, rhs: &Expr, span: Span) -> Res<HirExpr> {
        if !takes_apart(lhs) {
            let lhs = Box::new(self.hir_place(lhs, true)?);
            let rhs = Box::new(self.expr_to(rhs, lhs.ty)?);
            return Ok(hir(HirExprKind::Assign { lhs, rhs }, TY_UNIT, span));
        }
        self.extends_like_let(rhs);
        let init = self.expr(rhs)?;
        let mut targets = Vec::new();
        let pat = Box::new(self.targets(lhs, init.ty, &mut targets)?);
        let init = Some(Box::new(init));
        let mut stmts = alloc::vec![HirStmt::Let { pat, init, span }];
        for (target, value) in targets {
            let lhs = Box::new(self.hir_place(target, true)?);
            let rhs = Box::new(self.value_to(target, value, lhs.ty)?);
            stmts.push(stmt(hir(HirExprKind::Assign { lhs, rhs }, TY_UNIT, span)));
        }
        Ok(block(stmts, unit(span)))
    }

    /// The pattern that takes a value of type `ty` apart as the left side `lhs` of an assignment
    /// says, and the places to assign the parts to.
    fn targets<'e>(
        &mut self,
        lhs: &'e Expr,
        ty: TypeId,
        out: &mut Vec<(&'e Expr, HirExpr)>,
    ) -> Res<HirPat> {
        let span = lhs.span;
        if !takes_apart(lhs) {
            let id = self.temp("part", ty, span);
            out.push((lhs, local(id, ty, span)));
            return Ok(binding(id, false, ty, span));
        }
        let variant = match &lhs.kind {
            ExprKind::Call { .. } | ExprKind::StructLit(_) => {
                self.variant(expr_key(lhs), span)? as usize
            }
            _ => 0,
        };
        let fields: Vec<(usize, &'e Expr)> = match &lhs.kind {
            ExprKind::Tuple(es) | ExprKind::Call { args: es, .. } => {
                assigned(es, self.field_tys(ty, variant).len())
            }
            ExprKind::Array(es) => {
                let (elem, len) = self.elem_and_len(ty, span)?;
                let rest = es.iter().position(is_rest);
                let mut elems = Vec::with_capacity(es.len());
                for x in es.iter().filter(|e| !is_rest(e)) {
                    elems.push(self.targets(x, elem, out)?);
                }
                let suffix = elems.split_off(rest.unwrap_or(elems.len()));
                let between = match rest {
                    Some(_) => HirRest::Unnamed,
                    None => HirRest::Absent,
                };
                let kind = sequence(len, elems, suffix, between);
                return Ok(pat(kind, ty, span));
            }
            ExprKind::StructLit(s) => {
                let mut fields = Vec::with_capacity(s.fields.len());
                for (name, x) in &s.fields {
                    match self.sema.field_named(ty, variant, name) {
                        Some(i) => fields.push((i, x)),
                        None => return self.err(span, alloc::format!("no field `{name}`")),
                    }
                }
                fields
            }
            _ => return Ok(pat(HirPatKind::Wildcard, ty, span)),
        };
        let tys = self.field_tys(ty, variant);
        let mut parts = Vec::with_capacity(fields.len());
        for (i, x) in fields {
            parts.push((i, self.targets(x, tys[i], out)?));
        }
        let kind = match self.sema.types.get(ty) {
            TypeKind::Tuple(_) => HirPatKind::Tuple { elems: parts },
            TypeKind::Enum(_) => HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                variant_idx: variant,
                fields: parts,
            })),
            _ => HirPatKind::Struct { fields: parts },
        };
        Ok(pat(kind, ty, span))
    }

    fn struct_literal(&mut self, e: &Expr, s: &StructLitExpr, ty: TypeId) -> Res<HirExpr> {
        let span = e.span;
        let variant = self.variant(expr_key(e), span)?;
        let tys = self.field_tys(ty, variant as usize);
        let mut fields = Vec::with_capacity(tys.len());
        for (name, x) in &s.fields {
            let Some(i) = self.sema.field_named(ty, variant as usize, name) else {
                return self.err(span, alloc::format!("no field `{name}`"));
            };
            fields.push((i, self.expr_to(x, tys[i])?));
        }
        let is_given = |i: &usize| fields.iter().any(|(j, _)| j == i);
        let missing: Vec<usize> = (0..tys.len()).filter(|i| !is_given(i)).collect();
        let Some(base) = &s.base else {
            for i in missing.into_iter().filter(|_| s.has_rest) {
                fields.push((i, self.default_field(ty, variant as usize, i, span)?));
            }
            return self.aggregate(ty, variant, fields, span);
        };
        if self.is_place(base) {
            let base = self.place(base, false)?;
            for i in missing {
                let part = self.step(base.clone(), Step::Field(i as u32))?;
                fields.push((i, self.reached(part)?));
            }
            return self.aggregate(ty, variant, fields, span);
        }
        // The base is evaluated after the given fields. What is left of it is dropped with the
        // temporaries of the statement.
        let id = self.temp("base", ty, span);
        self.frame().locals.0[id.0 as usize].lives = Lives::Statement;
        let base = self.expr_to(base, ty)?;
        let mut first = Some(let_local(id, base));
        for i in missing {
            let part = self.hir_step(local(id, ty, span), Step::Field(i as u32))?;
            fields.push((i, after(first.take().into_iter().collect(), part)));
        }
        let value = self.aggregate(ty, variant, fields, span)?;
        let Some(base) = first else {
            return Ok(value);
        };
        // Nothing comes from the base.
        let id = self.temp("value", ty, span);
        let stmts = alloc::vec![let_local(id, value), base];
        Ok(block(stmts, local(id, ty, span)))
    }

    /// The default value of the field `i` of the struct or variant.
    fn default_field(&mut self, ty: TypeId, variant: usize, i: usize, span: Span) -> Res<HirExpr> {
        let value = self.sema.default_value(ty, variant, i);
        let Some((value, field_ty)) = value.map_err(|e| e.or_at(span))? else {
            let name = &self.sema.struct_fields(ty, variant)[i].name;
            return self.err(span, alloc::format!("missing the field `{name}`"));
        };
        Ok(Sema::const_expr(&value, field_ty, span))
    }

    /// The pattern of the variant `name` of the enum `ty`.
    fn variant_pat(
        &self,
        ty: TypeId,
        name: &str,
        fields: Vec<(usize, HirPat)>,
        span: Span,
    ) -> Res<HirPat> {
        let TypeKind::Enum(e) = self.sema.types.get(ty) else {
            return self.err(span, "the value is not an enum");
        };
        let Some(variant_idx) = e.variants.iter().position(|v| v.name == name) else {
            return self.err(span, alloc::format!("no variant `{name}`"));
        };
        let kind = HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
            variant_idx,
            fields,
        }));
        Ok(pat(kind, ty, span))
    }

    fn variant_value(
        &mut self,
        ty: TypeId,
        name: &str,
        fields: Vec<(usize, HirExpr)>,
        span: Span,
    ) -> Res<HirExpr> {
        let HirPatKind::EnumVariant(v) = self.variant_pat(ty, name, Vec::new(), span)?.kind else {
            return self.err(span, "the value is not an enum");
        };
        self.aggregate(ty, v.variant_idx as u32, fields, span)
    }

    /// Whether `ty` is the enum `core::<module>::<name>`.
    fn is_core_enum(&self, ty: TypeId, module: &str, name: &str) -> bool {
        let origin = self.sema.mono_type_origin.get(&ty).map(|(gid, _)| *gid);
        origin.is_some() && origin == self.sema.core_type(module, name)
    }

    /// `x?`.
    fn try_expr(&mut self, x: &Expr, whole: TypeId, span: Span) -> Res<HirExpr> {
        let v = self.expr(x)?;
        let from = v.ty;
        let (exit, to) = self.failure_target();
        let is = |s: &Self, module, name| {
            s.is_core_enum(from, module, name) && s.is_core_enum(to, module, name)
        };
        // The impls for `Option` and `Result` do this.
        let (v, good, bad, value) = if is(self, "option", "Option") {
            let none = self.variant_value(to, "None", Vec::new(), span)?;
            (v, "Some", ("None", None), none)
        } else if is(self, "result", "Result") {
            let (a, b) = (self.payload(from, "Err")?, self.payload(to, "Err")?);
            let id = self.temp("error", a, span);
            let mut error = local(id, a, span);
            if a != b {
                let from = ("convert", "From", "from");
                error = self.call_trait(from, &[b, a], alloc::vec![error])?;
            }
            let error = self.variant_value(to, "Err", alloc::vec![(0, error)], span)?;
            (v, "Ok", ("Err", Some((id, a))), error)
        } else {
            let flow = self.call_trait(("ops", "Try", "branch"), &[from], alloc::vec![v])?;
            let residual = self.payload(flow.ty, "Break")?;
            let id = self.temp("residual", residual, span);
            let value = self.call_trait(
                ("ops", "FromResidual", "from_residual"),
                &[to, residual],
                alloc::vec![local(id, residual, span)],
            )?;
            (flow, "Continue", ("Break", Some((id, residual))), value)
        };
        let ty = self.payload(v.ty, good)?;
        let id = self.temp("value", ty, span);
        let part = |(id, ty)| alloc::vec![(0, binding(id, false, ty, span))];
        let good = self.variant_pat(v.ty, good, part((id, ty)), span)?;
        let bad = self.variant_pat(v.ty, bad.0, bad.1.map(part).unwrap_or_default(), span)?;
        let of = |pat, body| HirMatchArm {
            pat,
            guard: None,
            body,
            span,
        };
        let found = self.value_to(x, local(id, ty, span), whole)?;
        let kind = HirExprKind::Match(Box::new(HirMatch {
            scrutinee: Box::new(v),
            arms: alloc::vec![of(good, found), of(bad, fail(exit, value))],
            drop_before_else: false,
        }));
        Ok(hir(kind, whole, span))
    }

    /// The label of the innermost `try` block, if there is one, and the type of its value or that
    /// of the function.
    fn failure_target(&mut self) -> (Option<LabelId>, TypeId) {
        let frame = self.frame();
        match frame.tries.last() {
            Some(&(id, ty)) => (Some(id), ty),
            None => (None, frame.ret),
        }
    }

    /// `do yeet value`: `FromResidual::from_residual(Yeet(value))` leaves the function or the
    /// `try` block.
    fn yeet(&mut self, value: Option<&Expr>, span: Span) -> Res<HirExpr> {
        let value = match value {
            Some(v) => self.expr(v)?,
            None => hir(HirExprKind::Unit, TY_UNIT, span),
        };
        let Some(AdtId::Generic(yeet)) = self.sema.core_adt("ops", "Yeet") else {
            return self.err(span, "cannot find `core::ops::Yeet`");
        };
        let args = alloc::vec![MonoArg::Type(value.ty)];
        let ty = self.sema.adt_instance(yeet, args)?;
        let residual = self.aggregate(ty, 0, alloc::vec![(0, value)], span)?;
        let (exit, to) = self.failure_target();
        let path = ("ops", "FromResidual", "from_residual");
        let value = self.call_trait(path, &[to, ty], alloc::vec![residual])?;
        Ok(fail(exit, value))
    }

    /// The type of the only field of the variant `name` of `ty`.
    fn payload(&self, ty: TypeId, name: &str) -> Res<TypeId> {
        let field = match self.sema.types.get(ty) {
            TypeKind::Enum(e) => e.variants.iter().find(|v| v.name == name),
            _ => None,
        };
        match field.and_then(|v| v.fields.first()) {
            Some(f) => Ok(f.ty),
            None => self.err(
                Span::DUMMY,
                alloc::format!("no variant `{name}` with a value"),
            ),
        }
    }

    fn await_expr(&mut self, x: &Expr, ty: TypeId, span: Span) -> Res<HirExpr> {
        let mut fut = self.expr(x)?;
        let into = self.projected(("future", "IntoFuture"), "IntoFuture", fut.ty)?;
        if into != fut.ty {
            let method = ("future", "IntoFuture", "into_future");
            let of = fut.ty;
            fut = self.call_trait(method, &[of], alloc::vec![fut])?;
        }
        let poll = ("future", "Future", "poll");
        let (f, poll_ret_ty) = self.trait_fn(poll, into)?;
        let kind = HirExprKind::Await(Box::new(HirAwait {
            cancel: HirBlock::empty(Span::DUMMY),
            into_fut: Box::new(fut),
            fut_ty: into,
            poll_fn: f,
            poll_ret_ty,
            await_idx: 0,
        }));
        Ok(hir(kind, ty, span))
    }
}

/// `value` after the statements `stmts`.
fn after(stmts: Vec<HirStmt>, value: HirExpr) -> HirExpr {
    match stmts.is_empty() {
        true => value,
        false => block(stmts, value),
    }
}

/// Leaves the `try` block with the label `exit`, or the function.
fn fail(exit: Option<LabelId>, value: HirExpr) -> HirExpr {
    let span = value.span;
    match exit {
        Some(id) => break_to(id, Some(value), span),
        None => {
            let value = Some(Box::new(value));
            hir(HirExprKind::Return { value }, TY_NEVER, span)
        }
    }
}

fn break_to(label_id: LabelId, value: Option<HirExpr>, span: Span) -> HirExpr {
    let value = value.map(Box::new);
    hir(HirExprKind::Break { label_id, value }, TY_NEVER, span)
}

/// `loop { step; }`.
fn repeat(label_id: LabelId, step: HirExpr) -> HirExprKind {
    let span = step.span;
    let body = Box::new(HirBlock {
        stmts: alloc::vec![stmt(step)],
        tail: None,
        ty: TY_UNIT,
        span,
    });
    HirExprKind::Loop { label_id, body }
}

/// The arms `pat => then, _ => otherwise`.
fn arms(p: HirPat, then: HirExpr, otherwise: HirExpr) -> Vec<HirMatchArm> {
    let any = pat(HirPatKind::Wildcard, p.ty, p.span);
    let of = |(pat, body): (HirPat, HirExpr)| HirMatchArm {
        span: body.span,
        pat,
        guard: None,
        body,
    };
    [(p, then), (any, otherwise)].map(of).into()
}

/// The condition `let p = scrutinee`, after which the statements `lets` bind other names.
fn matches(scrutinee: HirExpr, p: HirPat, stmts: Vec<HirStmt>, span: Span) -> HirExpr {
    let then = HirBlock {
        stmts,
        ..HirBlock::empty(span)
    };
    let (pat, then) = (p, then);
    let kind = HirExprKind::Let(Box::new(HirLet {
        pat,
        scrutinee,
        then,
    }));
    hir(kind, TY_BOOL, span)
}

/// Whether `e` leaves no temporaries behind.
fn ends_itself(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Scope(_)
        | HirExprKind::Unit
        | HirExprKind::IntLit(_)
        | HirExprKind::FloatLit(_)
        | HirExprKind::BoolLit(_)
        | HirExprKind::CharLit(_)
        | HirExprKind::StrLit(_)
        | HirExprKind::ByteStrLit(_)
        | HirExprKind::FnRef(_)
        | HirExprKind::Local(_)
        | HirExprKind::Global(_) => true,
        HirExprKind::Block { block, .. } => block.tail.as_ref().is_none_or(|t| ends_itself(t)),
        _ => false,
    }
}

/// `e`, with which its temporaries end.
fn scope(e: HirExpr) -> HirExpr {
    if ends_itself(&e) {
        return e;
    }
    let (ty, span) = (e.ty, e.span);
    hir(HirExprKind::Scope(Box::new(e)), ty, span)
}

/// `then` if `place` matches `p`, or else `otherwise`.
fn either(
    place: HirExpr,
    p: HirPat,
    then: HirExpr,
    otherwise: HirExpr,
    ty: TypeId,
    span: Span,
) -> HirExpr {
    let kind = HirExprKind::Match(Box::new(HirMatch {
        scrutinee: Box::new(place),
        arms: arms(p, then, otherwise),
        drop_before_else: false,
    }));
    hir(kind, ty, span)
}

/// The elements of the left side of an assignment of `len` values, without `..`, and what they
/// are assigned.
fn assigned(es: &[Expr], len: usize) -> Vec<(usize, &Expr)> {
    let rest = es.iter().position(is_rest);
    let skipped = (len + 1).saturating_sub(es.len());
    let at = |(i, e): (usize, _)| match rest {
        Some(r) if i > r => (i - 1 + skipped, e),
        _ => (i, e),
    };
    let elems = es.iter().enumerate().filter(|(i, _)| Some(*i) != rest);
    elems.map(at).collect()
}
