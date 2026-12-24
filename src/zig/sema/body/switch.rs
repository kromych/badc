//! Switch dispatch, prong coverage, and payload captures.

use super::super::comptime_val::*;
use super::super::eval::EvalEnv;
use super::super::{Peer, Sema};
use super::{
    FnAnalyzer, LocalEntry, MAX_INLINE_PRONG_VALUES, ResultLoc, Scope, SwitchArmOperand,
    take_sole_constant,
};
use crate::badc_codegen::bigint::BigInt;
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// The handler `e` of an error captured as `capture`. As Zig's
    /// `catch |err| switch (err)` and `else |err| switch (err)`, a `switch`
    /// on the capture merges its prongs with `peer`, the other branch's value.
    pub(super) fn check_err_handler(
        &mut self,
        e: ExprId,
        capture: Option<&str>,
        peer: Peer,
        rl: &ResultLoc,
    ) -> HirExpr {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        if let ExprKind::Switch {
            label,
            cond,
            prongs,
        } = ast.expr(e).kind.clone()
            && let ExprKind::Ident(name) = &ast.expr(cond).kind
            && capture == Some(name.as_str())
        {
            let span = ast.expr(e).span;
            let discard = *rl == ResultLoc::Discard;
            let peer = Some(peer).filter(|p| p.0 != TypeId::NORETURN && !discard);
            return self.check_switch(Label::name_of(&label), cond, &prongs, rl, span, peer);
        }
        self.check_expr_rl(e, rl)
    }

    /// `switch`; its prongs' values merge with `other` too when it is given.
    pub(super) fn check_switch(
        &mut self,
        label: Option<&str>,
        cond_expr: ExprId,
        prongs: &[SwitchProng],
        rl: &ResultLoc,
        span: Span,
        other: Option<Peer>,
    ) -> HirExpr {
        let target_ty = rl.ty();
        // A comptime-known operand selects one prong, unless a `continue`
        // to the switch's label can dispatch again on a runtime value.
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let is_loop = label.is_some_and(|l| {
            prongs.iter().any(|p| {
                ast.any_expr(
                    p.body,
                    |k| matches!(k, ExprKind::Continue { label: Some(c), .. } if c == l),
                )
            })
        });
        if !is_loop && let Some(cv) = self.try_eval_comptime(cond_expr, None) {
            let env = self.current_comptime_env();
            self.validate_switch(cv.ty, prongs, &env, span);
            let taken = self.comptime_prong(&cv, prongs);
            if let Some(p) = taken.map(|i| &prongs[i]) {
                let lid = label.map(|_| self.sema.fresh_label());
                let mut sc = Scope::new();
                if let (Some(name), Some(id)) = (label, lid) {
                    sc.label = Some((String::from(name), id));
                    (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
                }
                self.scopes.push(sc);
                if let Some(ref cap) = p.capture
                    && cap.name != "_"
                {
                    let mut frame = super::super::eval::EvalFrame::new(&env);
                    let cap_v = self.sema.switch_payload(
                        (self.file, self.cid),
                        &mut frame,
                        (cond_expr, None),
                        prongs,
                        p,
                        &cv,
                    );
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(cap_v));
                }
                if let Some(tname) = p.tag_capture.as_ref().map(|c| &c.name)
                    && tname != "_"
                {
                    let tag_v = match (&cv.val, self.sema.types.get(cv.ty)) {
                        (ComptimeVal::Union { field_idx, .. }, TypeKind::Union(u)) => {
                            let tag = u.fields.get(*field_idx).map(|f| f.tag().clone());
                            TypedComptime::new(
                                u.tag_ty.unwrap_or(TypeId::COMPTIME_INT),
                                tag.unwrap_or(ComptimeVal::Undef),
                            )
                        }
                        _ => cv.clone(),
                    };
                    self.bind_local(tname.clone(), LocalEntry::Comptime(tag_v));
                }
                let res = self.check_expr_rl(p.body, rl);
                let popped = self.scopes.pop().unwrap();
                return match lid.filter(|_| popped.breaks > 0) {
                    Some(id) => {
                        let brk = (popped.break_ty, popped.break_at);
                        self.labeled_value(id, brk, res, rl.elems(), span)
                    }
                    None => res,
                };
            }
        }

        let cond = self.check_expr(cond_expr, None);
        let cond_ty = cond.ty;
        let tag = match self.sema.types.get(cond_ty) {
            TypeKind::Union(u) => u.tag_ty,
            _ => None,
        };
        let tag_ty = tag.unwrap_or(cond_ty);

        let has_ptr_cap = prongs
            .iter()
            .any(|p| p.capture.as_ref().is_some_and(|c| c.is_ptr));
        let (cond_init_stmt, cond_ref, operand_loc) = if has_ptr_cap {
            let pty = self.place_ptr_ty(&cond, cond_ty, false);
            let ploc = self.alloc_local(String::from("__swp"), pty, false, None, span);
            let init = HirStmt::InitLocal {
                local: ploc,
                value: Some(HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(cond)),
                    ty: pty,
                    span,
                }),
                span,
            };
            let deref = HirExpr {
                kind: HirExprKind::Deref(Box::new(HirExpr {
                    kind: HirExprKind::Local(ploc),
                    ty: pty,
                    span,
                })),
                ty: cond_ty,
                span,
            };
            (init, deref, ploc)
        } else {
            let cond_loc = self.alloc_local(String::from("__sw"), cond_ty, false, None, span);
            let init = HirStmt::InitLocal {
                local: cond_loc,
                value: Some(cond),
                span,
            };
            let lref = HirExpr {
                kind: HirExprKind::Local(cond_loc),
                ty: cond_ty,
                span,
            };
            (init, lref, cond_loc)
        };
        let sw_disc = if tag.is_some() {
            HirExpr {
                kind: HirExprKind::UnionTag(Box::new(cond_ref.clone())),
                ty: tag_ty,
                span,
            }
        } else {
            cond_ref.clone()
        };

        // A destructuring passes on its prongs' and `break`s' values.
        let elems = rl.elems();
        let sw_label = label.map(|_| self.sema.fresh_label());
        if let (Some(name), Some(id)) = (label, sw_label) {
            let mut sc = Scope::new();
            sc.label = Some((String::from(name), id));
            sc.is_loop = true;
            (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
            sc.continue_ty = Some(cond_ty);
            sc.switch_operand = Some((operand_loc, has_ptr_cap));
            self.scopes.push(sc);
        }

        let env = self.current_comptime_env();
        self.validate_switch(cond_ty, prongs, &env, span);
        let mut cases = Vec::new();
        let mut else_hir = None;
        let mut res_ty: Option<TypeId> = target_ty;
        let fixed = self.result_type(target_ty);
        let (file, mut res_at) = (self.file, None);
        let mut peer = |sema: &mut Sema, b: &HirExpr| {
            res_ty = Some(match (fixed, res_ty) {
                (Some(t), _) => t,
                (None, Some(rt)) => {
                    sema.peer_type_in(file, span, (rt, res_at), (b.ty, Some(b.span)), elems)
                }
                (None, None) => b.ty,
            });
            res_at = res_at.or(Some(b.span));
        };

        let arm = SwitchArmOperand {
            cond_ref: &cond_ref,
            disc: &sw_disc,
            cond_ty,
            tag_ty,
            covered: &[],
        };
        let mut else_prong = None;
        for p in prongs {
            if p.is_else {
                else_prong = Some(p);
                continue;
            }
            let ranges = self.switch_prong_ranges(p, tag_ty, &env);
            let arms: Vec<Vec<(BigInt, BigInt)>> = if p.is_inline {
                self.inline_prong_values(&ranges, p.span)
                    .into_iter()
                    .map(|v| vec![(v.clone(), v)])
                    .collect()
            } else {
                vec![ranges]
            };
            for ranges in arms {
                let field = self.union_field_for(cond_ty, &ranges);
                let body = if self.uninhabited_switch_arm(cond_ty, &ranges, false) {
                    self.unreachable_expr(p.span)
                } else {
                    self.check_switch_arm(p, &arm, field, &ranges, rl)
                };
                peer(self.sema, &body);
                cases.push(HirSwitchCase { ranges, body });
            }
        }
        if let Some(p) = else_prong {
            let expanded = match p.is_inline {
                true => self.inline_else_values(tag_ty, &cases, p.span),
                false => None,
            };
            match expanded {
                Some(values) => {
                    for v in values {
                        let covered = cases
                            .iter()
                            .any(|c| c.ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi));
                        if covered {
                            continue;
                        }
                        let ranges = [(v.clone(), v)];
                        let field = self.union_field_for(cond_ty, &ranges);
                        let body = if self.uninhabited_switch_arm(cond_ty, &ranges, false) {
                            self.unreachable_expr(p.span)
                        } else {
                            self.check_switch_arm(p, &arm, field, &ranges, rl)
                        };
                        peer(self.sema, &body);
                        cases.push(HirSwitchCase {
                            ranges: ranges.into(),
                            body,
                        });
                    }
                }
                _ => {
                    let covered: Vec<(BigInt, BigInt)> = cases
                        .iter()
                        .flat_map(|c| c.ranges.iter().cloned())
                        .collect();
                    let body = if self.uninhabited_switch_arm(cond_ty, &covered, true) {
                        self.unreachable_expr(p.span)
                    } else {
                        let arm = SwitchArmOperand {
                            covered: &covered,
                            ..arm
                        };
                        self.check_switch_arm(p, &arm, None, &[], rl)
                    };
                    peer(self.sema, &body);
                    else_hir = Some(body);
                }
            }
        }

        // The values `break`s to the label give are results too, `{}` for a
        // `break` with no operand.
        let mut breaks = 0;
        if label.is_some()
            && let Some(sc) = self.scopes.pop()
            && sc.breaks > 0
        {
            let bt = sc.break_ty.unwrap_or(TypeId::VOID);
            breaks = sc.breaks;
            res_ty = Some(match res_ty {
                Some(rt) => self.merge_in(fixed, span, (rt, res_at), (bt, sc.break_at), elems),
                None => bt,
            });
        }

        // The other branch's value merges with the prongs' when one completes.
        let completes = res_ty.is_some_and(|t| t != TypeId::NORETURN);
        let merged = other.is_some() && target_ty.is_none() && completes;
        if let (Some(o), Some(rt), true) = (other, res_ty, merged) {
            res_ty = Some((self.sema).peer_type_in(file, span, o, (rt, res_at), elems));
        }
        let results = (cases.iter().map(|c| c.body.ty))
            .chain(else_hir.iter().map(|e| e.ty))
            .map(|t| t != TypeId::NORETURN)
            .chain(core::iter::repeat_n(true, breaks as usize))
            .chain(merged.then_some(true));
        if let Some(ty) = res_ty {
            self.check_runtime_merge(ty, results, cond_expr, span);
        }
        // As Zig's block with one result, a run-time switch whose one value
        // is a comptime number literal has that value after its control flow,
        // whether a prong or a `break` gives it.
        let bodies_yield = (cases.iter().map(|c| &c.body))
            .chain(else_hir.as_ref())
            .any(|b| b.ty != TypeId::NORETURN);
        let sole = match (res_ty.is_some_and(|t| self.sema.comptime_only(t)), breaks) {
            (false, _) => None,
            (true, 0) => take_sole_constant(
                cases
                    .iter_mut()
                    .map(|c| &mut c.body)
                    .chain(else_hir.as_mut()),
            ),
            (true, 1) if !bodies_yield => sw_label.and_then(|lid| {
                let bodies = cases.iter_mut().map(|c| &mut c.body);
                self.take_sole_break_in(bodies.chain(else_hir.as_mut()), lid, span)
            }),
            _ => None,
        };
        let final_ty = match sole {
            Some(_) => TypeId::VOID,
            None => res_ty.unwrap_or(TypeId::VOID),
        };
        for c in &mut cases {
            if c.body.ty != TypeId::NORETURN {
                let old = core::mem::replace(&mut c.body, self.void_expr(span));
                c.body = self.coerce_hir(old, final_ty);
            }
        }
        // Each `break` operand is coerced to the peer type of all of them.
        if let Some(lid) = sw_label.filter(|_| breaks > 0)
            && final_ty != TypeId::VOID
            && final_ty != TypeId::NORETURN
        {
            for body in cases
                .iter_mut()
                .map(|c| &mut c.body)
                .chain(else_hir.as_mut())
            {
                self.coerce_breaks_in_expr(body, lid, final_ty);
            }
        }
        let else_c = else_hir.map(|e| {
            Box::new(if e.ty != TypeId::NORETURN {
                self.coerce_hir(e, final_ty)
            } else {
                e
            })
        });

        let switch = HirExpr {
            kind: HirExprKind::Switch {
                label: sw_label,
                cond: Box::new(sw_disc),
                cases,
                else_expr: else_c,
            },
            ty: final_ty,
            span,
        };
        let (stmts, result) = match sole {
            Some(v) => (vec![cond_init_stmt, HirStmt::Expr(switch)], v),
            None => (vec![cond_init_stmt], switch),
        };
        let ty = result.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The operand values a prong's cases name, as inclusive ranges of the
    /// tag type's integer representation.
    fn switch_prong_ranges(
        &mut self,
        p: &SwitchProng,
        tag_ty: TypeId,
        env: &EvalEnv,
    ) -> Vec<(BigInt, BigInt)> {
        (p.cases.iter())
            .flat_map(|c| self.switch_case_ranges(c, p.span, tag_ty, env))
            .collect()
    }

    pub(in crate::zig::sema) fn switch_case_ranges(
        &mut self,
        c: &SwitchCase,
        span: Span,
        tag_ty: TypeId,
        env: &EvalEnv,
    ) -> Vec<(BigInt, BigInt)> {
        match c {
            SwitchCase::Single(ce) => (self.switch_item(*ce, span, tag_ty, env))
                .map(|v| vec![(v.clone(), v)])
                .unwrap_or_default(),
            SwitchCase::Range(lo_e, hi_e) => {
                let lo = self.switch_item(*lo_e, span, tag_ty, env);
                let hi = self.switch_item(*hi_e, span, tag_ty, env);
                lo.zip(hi).into_iter().collect()
            }
            SwitchCase::Unnamed => match unnamed_enum_ranges(&self.sema.types, tag_ty) {
                Some(r) => r,
                None => {
                    let msg = "'_' prong only allowed when switching on non-exhaustive enums";
                    self.sema.err(self.file, span, msg);
                    Vec::new()
                }
            },
        }
    }

    /// The value of the switch item `e`, coerced to the operand type.
    fn switch_item(
        &mut self,
        e: ExprId,
        span: Span,
        tag_ty: TypeId,
        env: &EvalEnv,
    ) -> Option<BigInt> {
        let item_ty = match self.sema.types.get(tag_ty) {
            TypeKind::ErrorSet(_) => TypeId::ANYERROR,
            _ => tag_ty,
        };
        let cv = (self.sema).eval_comptime_expr(self.file, self.cid, env, e, Some(item_ty))?;
        let cv = self.sema.coerce_comptime(self.file, span, cv, item_ty);
        if self.sema.types.is_packed(tag_ty) {
            let backing = self.sema.types.backing_int_of(tag_ty)?;
            let bits = self.sema.comptime_bitcast(cv, backing);
            return switch_value(&self.sema.types, &bits.val, backing);
        }
        switch_value(&self.sema.types, &cv.val, tag_ty)
    }

    /// The values an `inline else` prong is analyzed with, as Zig's
    /// `iterateUnhandledItems`: the named tags of an enum or a tagged union,
    /// and each `bool` or integer value the other prongs leave.
    fn inline_else_values(
        &mut self,
        tag_ty: TypeId,
        cases: &[HirSwitchCase],
        span: Span,
    ) -> Option<Vec<BigInt>> {
        self.sema.ensure_type_laid_out(tag_ty);
        let scalar = self.sema.types.backing_int_of(tag_ty).unwrap_or(tag_ty);
        let types = &self.sema.types;
        if let Some(values) = types.named_tag_values(tag_ty) {
            return Some(
                values
                    .into_iter()
                    .map(|v| tag_value(types, tag_ty, &v))
                    .collect(),
            );
        }
        let (min, max) = match (types.get(tag_ty), types.int_info(scalar)) {
            (TypeKind::Bool, _) => (BigInt::from_i128(0), BigInt::from_i128(1)),
            (_, Some((signed, bits))) => BigInt::int_range(signed, bits),
            (TypeKind::ErrorSet(names), _) => {
                let codes = names.iter().filter_map(|n| self.sema.errors_map.get(n));
                return Some(codes.map(|&c| BigInt::from_i128(i128::from(c))).collect());
            }
            (TypeKind::AnyError, _) => {
                let msg = "cannot enumerate values of type `anyerror` for `inline else`";
                self.sema.err(self.file, span, msg);
                return Some(Vec::new());
            }
            _ => return None,
        };
        let mut covered: Vec<_> = cases
            .iter()
            .flat_map(|c| c.ranges.iter().cloned())
            .collect();
        covered.sort();
        let (one, mut next, mut free) = (BigInt::from_i128(1), min, Vec::new());
        for (lo, hi) in covered {
            if lo > next {
                free.push((next.clone(), lo.sub(&one)));
            }
            if hi >= next {
                next = hi.add(&one);
            }
        }
        if next <= max {
            free.push((next, max));
        }
        Some(self.inline_prong_values(&free, span))
    }

    /// Each value of an `inline` prong's ranges: the prong is analyzed once
    /// per value, as Zig instantiates it.
    fn inline_prong_values(&mut self, ranges: &[(BigInt, BigInt)], span: Span) -> Vec<BigInt> {
        let one = BigInt::from_i128(1);
        let count = (ranges.iter()).fold(BigInt::from_i128(0), |n, (lo, hi)| {
            n.add(&hi.sub(lo)).add(&one)
        });
        if count > BigInt::from_i128(MAX_INLINE_PRONG_VALUES) {
            self.sema.err(
                self.file,
                span,
                format!("an inline prong names {count} values; at most {MAX_INLINE_PRONG_VALUES} are expanded"),
            );
            return Vec::new();
        }
        let mut values = Vec::new();
        for (lo, hi) in ranges {
            let mut v = lo.clone();
            while v <= *hi {
                let next = v.add(&one);
                values.push(core::mem::replace(&mut v, next));
            }
        }
        values
    }

    /// The union field whose tag the last single value of `ranges` names.
    fn union_field_for(
        &self,
        cond_ty: TypeId,
        ranges: &[(BigInt, BigInt)],
    ) -> Option<(usize, TypeId)> {
        let types = &self.sema.types;
        let TypeKind::Union(u) = types.get(cond_ty) else {
            return None;
        };
        let tag_ty = u.tag_ty?;
        let tag = |f: &&UnionFieldInfo| tag_value(types, tag_ty, f.tag());
        ranges
            .iter()
            .filter(|(lo, hi)| lo == hi)
            .filter_map(|(v, _)| u.fields.iter().enumerate().find(|(_, f)| tag(f) == *v))
            .map(|(idx, f)| (idx, f.ty))
            .next_back()
    }

    /// A prong with no possible operand is unreachable.
    fn uninhabited_switch_arm(
        &self,
        cond_ty: TypeId,
        ranges: &[(BigInt, BigInt)],
        complement: bool,
    ) -> bool {
        let types = &self.sema.types;
        if let TypeKind::ErrorSet(names) = types.get(cond_ty)
            && !types.is_inferred_error_set(cond_ty)
        {
            return !names.iter().any(|name| {
                let Some(code) = self.sema.errors_map.get(name) else {
                    return true;
                };
                let v = BigInt::from_i128(i128::from(*code));
                ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi) != complement
            });
        }
        let TypeKind::Union(u) = types.get(cond_ty) else {
            return false;
        };
        let Some(tag_ty) = u.tag_ty else {
            return false;
        };
        let mut fields = u.fields.iter().filter(|f| {
            let v = tag_value(types, tag_ty, f.tag());
            ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi) != complement
        });
        fields.clone().next().is_some() && fields.all(|f| no_possible_value(types, f.ty))
    }

    pub(super) fn unreachable_expr(&self, span: Span) -> HirExpr {
        HirExpr {
            kind: HirExprKind::Unreachable,
            ty: TypeId::NORETURN,
            span,
        }
    }

    /// A prong's body for one arm: `field` is the union field the arm
    /// selects, and `ranges` the values it matches. The value an `inline`
    /// arm stands for is comptime-known to its captures (the payload
    /// capture only for an integer or enum operand); a tag capture is
    /// comptime-known when the arm matches one value, and reads the
    /// operand's tag otherwise.
    /// The type of a prong's capture over the error set `op.cond_ty`: the
    /// errors the prong lists, or for a non-inline `else` those no other
    /// prong lists, as Zig types it. `None` for an operand of another type or
    /// an inferred set not yet resolved.
    fn error_capture_ty(
        &mut self,
        op: &SwitchArmOperand<'_>,
        p: &SwitchProng,
        ranges: &[(BigInt, BigInt)],
    ) -> Option<TypeId> {
        let TypeKind::ErrorSet(names) = self.sema.types.get(op.cond_ty).clone() else {
            return None;
        };
        if names.is_empty() {
            return None;
        }
        let within =
            |rs: &[(BigInt, BigInt)], c: &BigInt| rs.iter().any(|(lo, hi)| lo <= c && c <= hi);
        let rest = p.is_else && ranges.is_empty();
        let keep = (names.into_iter()).filter(|n| {
            let code = self.sema.errors_map.get(n).copied().unwrap_or(0);
            let c = BigInt::from_i128(i128::from(code));
            if rest {
                !within(op.covered, &c)
            } else {
                within(ranges, &c)
            }
        });
        Some(self.sema.types.intern_error_set(keep.collect()))
    }

    fn check_switch_arm(
        &mut self,
        p: &SwitchProng,
        op: &SwitchArmOperand<'_>,
        field: Option<(usize, TypeId)>,
        ranges: &[(BigInt, BigInt)],
        rl: &ResultLoc,
    ) -> HirExpr {
        let single = match ranges {
            [(lo, hi)] if lo == hi => Some(lo.clone()),
            _ => None,
        };
        let tag = single.clone().filter(|_| {
            p.is_inline || matches!(self.sema.types.get(op.cond_ty), TypeKind::Enum(_))
        });
        self.scopes.push(Scope::new());
        let mut stmts = Vec::new();
        if let Some(ref cap) = p.capture
            && cap.name != "_"
        {
            let scalar = matches!(
                self.sema.types.get(op.cond_ty),
                TypeKind::Int { .. } | TypeKind::Enum(_) | TypeKind::Bool | TypeKind::ErrorSet(_)
            );
            match tag {
                Some(v) if field.is_none() && !cap.is_ptr && scalar => {
                    let (ty, v) = match self.sema.types.get(op.cond_ty) {
                        TypeKind::Bool => {
                            (op.cond_ty, ComptimeVal::Bool(v != BigInt::from_i128(0)))
                        }
                        TypeKind::ErrorSet(_) => {
                            let ty = self.error_capture_ty(op, p, ranges).unwrap_or(op.cond_ty);
                            (ty, ComptimeVal::Error(v.low_u128() as u16))
                        }
                        _ => (op.cond_ty, switch_comptime(&self.sema.types, op.cond_ty, v)),
                    };
                    let val = TypedComptime::new(ty, v);
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                }
                _ => {
                    let base = match field {
                        Some((field_idx, fty)) => HirExpr {
                            kind: HirExprKind::UnionPayload {
                                base: Box::new(op.cond_ref.clone()),
                                field_idx,
                                checked: false,
                            },
                            ty: fty,
                            span: cap.span,
                        },
                        None => {
                            let mut b = op.cond_ref.clone();
                            b.ty = self.error_capture_ty(op, p, ranges).unwrap_or(b.ty);
                            b
                        }
                    };
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let mut pty = self.place_ptr_ty(&base, base.ty, false);
                        if field.is_some() && !p.is_inline && ranges.len() > 1 {
                            let attrs = self.place_attrs(op.cond_ref);
                            for range in ranges {
                                if let Some((i, ty)) =
                                    self.union_field_for(op.cond_ty, core::slice::from_ref(range))
                                {
                                    let place = self.sema.types.field_place(attrs, op.cond_ty, i);
                                    let next = self.sema.types.place_ptr(ty, place);
                                    pty = self.sema.peer_type_at(
                                        self.file,
                                        p.span,
                                        (pty, None),
                                        (next, Some(cap.span)),
                                    );
                                }
                            }
                        }
                        let addr = HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(base)),
                            ty: pty,
                            span: cap.span,
                        };
                        (pty, addr)
                    } else {
                        (base.ty, base)
                    };
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    stmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
            }
        }
        if let Some(tname) = p.tag_capture.as_ref().map(|c| &c.name)
            && tname != "_"
        {
            match single {
                Some(v) => {
                    let v = switch_comptime(&self.sema.types, op.tag_ty, v);
                    let val = TypedComptime::new(op.tag_ty, v);
                    self.bind_local(tname.clone(), LocalEntry::Comptime(val));
                }
                None => {
                    let tloc = self.alloc_local(tname.clone(), op.tag_ty, false, None, p.span);
                    self.bind_local(
                        tname.clone(),
                        LocalEntry::Runtime {
                            id: tloc,
                            ty: op.tag_ty,
                            comptime_val: None,
                        },
                    );
                    stmts.push(HirStmt::InitLocal {
                        local: tloc,
                        value: Some(op.disc.clone()),
                        span: p.span,
                    });
                }
            }
        }
        let b = self.check_expr_rl(p.body, rl);
        let b = self.check_branch(p.body, b, rl.ty());
        self.scopes.pop();
        if stmts.is_empty() {
            return b;
        }
        let ty = b.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(b)),
                ty,
                span: p.span,
            }),
            ty,
            span: p.span,
        }
    }
}
