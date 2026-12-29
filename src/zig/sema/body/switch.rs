//! Switch dispatch, prong coverage, and payload captures.

use super::super::EvalSite;
use super::super::Peer;
use super::super::comptime_val::*;
use super::super::eval::HeldOperand;
use super::super::switch_cover::{CheckedProng, SelectedField};
use super::{FnAnalyzer, LocalEntry, ResultLoc, Scope, SwitchArmOperand, take_sole_constant};
use crate::badc_codegen::bigint::BigInt;
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// The union fields and the values that one arm of a prong stands for.
type SwitchArmItems = (Vec<SelectedField>, Vec<(BigInt, BigInt)>);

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
            let peer = Some(peer).filter(|p| p.ty != TypeId::NORETURN && !discard);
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
        let has_ptr_cap = (prongs.iter()).any(|p| p.capture.as_ref().is_some_and(|c| c.is_ptr));
        let cond = self.check_captured(cond_expr, has_ptr_cap);
        let cond_ty = cond.ty;
        let env = self.current_comptime_env();
        let site = EvalSite {
            file: self.file,
            cid: self.cid,
            span,
        };
        let checked = self.sema.check_switch_items(site, cond_ty, prongs, &env);
        if let Some(cv) = self.known_operand(&cond)
            && let Some((index, taken, cv)) =
                self.known_prong(label, (cond_expr, cv), prongs, &checked)
        {
            let p = &prongs[index];
            let lid = label.map(|_| self.sema.fresh_label());
            let mut sc = Scope::new();
            if let (Some(name), Some(id)) = (label, lid) {
                sc.label = Some((String::from(name), id));
                sc.break_rl = rl.clone();
            }
            self.scopes.push(sc);
            if let Some(ref cap) = p.capture
                && cap.name != "_"
            {
                let mut held = HeldOperand::TEMPORARY;
                if has_ptr_cap && taken == cond_expr {
                    held.attrs = self.place_attrs(&cond);
                }
                let at = (checked.as_slice(), index);
                let cap_v = self.sema.switch_payload(self.file, held, at, p, &cv);
                self.bind_local(cap.name.clone(), LocalEntry::Comptime(cap_v));
            }
            if let Some(tname) = p.tag_capture.as_ref().map(|c| &c.name)
                && tname != "_"
            {
                let tag_v = self.sema.switch_tag(&cv);
                self.bind_local(tname.clone(), LocalEntry::Comptime(tag_v));
            }
            let res = self.check_expr_rl(p.body, rl);
            let popped = self.scopes.pop().unwrap();
            let result = match lid.filter(|_| !popped.breaks.is_empty()) {
                Some(id) if res.ty == TypeId::NORETURN && popped.breaks.len() == 1 => {
                    self.finish_block(popped, Some(id), true, vec![HirStmt::Expr(res)], span)
                }
                Some(id) => {
                    let mut peers = popped.breaks;
                    peers.push(self.peer_of(&res, res.span));
                    let ty = self.merge_peers(rl, span, peers).unwrap_or(TypeId::VOID);
                    self.labeled_value(id, ty, res, span)
                }
                None => res,
            };
            return Self::after_operand(cond, result);
        }

        let tag = match self.sema.types.get(cond_ty) {
            TypeKind::Union(u) => u.tag_ty,
            _ => None,
        };
        let tag_ty = tag.unwrap_or(cond_ty);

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

        let sw_label = label.map(|_| self.sema.fresh_label());
        if let (Some(name), Some(id)) = (label, sw_label) {
            let mut sc = Scope::new();
            sc.label = Some((String::from(name), id));
            sc.is_loop = true;
            sc.break_rl = rl.clone();
            sc.continue_ty = Some(cond_ty);
            sc.switch_operand = Some((operand_loc, has_ptr_cap));
            self.scopes.push(sc);
        }

        let mut cases = Vec::new();
        let mut else_hir = None;
        let arm = SwitchArmOperand {
            cond_ref: &cond_ref,
            disc: &sw_disc,
            cond_ty,
            tag_ty,
            covered: &[],
        };
        let mut else_prong = None;
        for (p, arm_cases) in prongs.iter().zip(checked) {
            if p.is_else {
                else_prong = Some(p);
                continue;
            }
            let fields = self.sema.selected_fields(cond_ty, &arm_cases);
            let arms: Vec<_> = if p.is_inline {
                let site = (self.file, p.span);
                let values = self.sema.inline_prong_values(site, &arm_cases.ranges);
                let arm = |v| self.inline_arm(cond_ty, v, p.span);
                values.into_iter().map(arm).collect()
            } else {
                vec![(fields, arm_cases.ranges)]
            };
            for (fields, ranges) in arms {
                let body = if self.uninhabited_switch_arm(cond_ty, &ranges, false) {
                    self.unreachable_expr(p.span)
                } else {
                    self.check_switch_arm(p, &arm, &fields, &ranges, rl)
                };
                cases.push(HirSwitchCase { ranges, body });
            }
        }
        if let Some(p) = else_prong {
            let expanded = match p.is_inline {
                true => {
                    let covered: Vec<_> = cases.iter().flat_map(|c| c.ranges.clone()).collect();
                    let site = (self.file, p.span);
                    self.sema.inline_else_values(site, tag_ty, &covered)
                }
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
                        let (fields, ranges) = self.inline_arm(cond_ty, v, p.span);
                        let body = if self.uninhabited_switch_arm(cond_ty, &ranges, false) {
                            self.unreachable_expr(p.span)
                        } else {
                            self.check_switch_arm(p, &arm, &fields, &ranges, rl)
                        };
                        cases.push(HirSwitchCase { ranges, body });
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
                        self.check_switch_arm(p, &arm, &[], &[], rl)
                    };
                    else_hir = Some(body);
                }
            }
        }

        // Prongs, labeled breaks and the payload of a handled error all
        // contribute to one merge. In particular, do not collapse two array
        // pointers into a slice before seeing a later many-item pointer.
        let mut peers: Vec<Peer> = cases
            .iter()
            .map(|c| &c.body)
            .chain(else_hir.as_ref())
            .map(|b| self.peer_of(b, b.span))
            .collect();
        let mut breaks = 0;
        if label.is_some() {
            let sc = self.scopes.pop().unwrap();
            breaks = sc.breaks.len();
            peers.extend(sc.breaks);
        }
        let completes = peers.iter().any(|p| p.ty != TypeId::NORETURN);
        let other = other.filter(|_| target_ty.is_none() && completes);
        let merged = other.is_some();
        if let Some(peer) = other {
            peers.insert(0, peer);
        }
        let res_ty = self.merge_peers(rl, span, peers);
        let results = (cases.iter().map(|c| c.body.ty))
            .chain(else_hir.iter().map(|e| e.ty))
            .map(|t| t != TypeId::NORETURN)
            .chain(core::iter::repeat_n(true, breaks))
            .chain(merged.then_some(true));
        if let Some(ty) = res_ty {
            self.check_runtime_merge(ty, results, cond_expr, span);
        }
        // As with a labeled block, a single known break value follows
        // the switch's effects even when the dispatch stays at runtime.
        let bodies_yield = (cases.iter().map(|c| &c.body))
            .chain(else_hir.as_ref())
            .any(|b| b.ty != TypeId::NORETURN);
        let sole = match (res_ty.is_some_and(|t| self.sema.comptime_only(t)), breaks) {
            (true, 0) => take_sole_constant(
                cases
                    .iter_mut()
                    .map(|c| &mut c.body)
                    .chain(else_hir.as_mut()),
            ),
            (_, 1) if !bodies_yield && !merged => sw_label.and_then(|lid| {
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

    /// A known switch operand selects one prong. Direct jumps to a literal
    /// select another without running any code. A cycle or a possible runtime
    /// jump requires normal dispatch, including its operand storage.
    fn known_prong(
        &self,
        label: Option<&str>,
        (mut expr, mut cv): (ExprId, TypedComptime),
        prongs: &[SwitchProng],
        checked: &[CheckedProng],
    ) -> Option<(usize, ExprId, TypedComptime)> {
        // Each direct jump has one fixed destination. Revisiting a prong
        // cannot select a different result.
        for _ in 0..prongs.len() {
            let index = self.sema.chosen_prong(checked, &cv)?;
            let ast = &self.sema.files[self.file.0 as usize].ast;
            let body = prongs[index].body;
            let jumps = label.is_some_and(|name| {
                ast.any_expr(
                    body,
                    |k| matches!(k, ExprKind::Continue { label: Some(c), .. } if c == name),
                )
            });
            if !jumps {
                return Some((index, expr, cv));
            }
            let ExprKind::Continue {
                value: Some(next), ..
            } = ast.expr(body).kind
            else {
                return None;
            };
            // Never analyze an operand speculatively. If the jump may
            // run code, analyze it once in the ordinary switch below.
            let types = &self.sema.types;
            cv.val = match &ast.expr(next).kind {
                ExprKind::IntLit(n) => {
                    let n = BigInt::from_u128(*n);
                    if cv.ty != TypeId::COMPTIME_INT {
                        let (signed, bits) = types.int_info(cv.ty)?;
                        if !n.fits(signed, bits) {
                            return None;
                        }
                    }
                    switch_comptime(types, cv.ty, n)
                }
                ExprKind::EnumLiteral(name) => {
                    let TypeKind::Enum(e) = types.get(cv.ty) else {
                        return None;
                    };
                    e.fields.iter().find(|f| f.name == *name)?.value().clone()
                }
                _ => return None,
            };
            expr = next;
        }
        None
    }

    /// The union field and the values of the arm an `inline` prong has for `v`.
    fn inline_arm(&self, cond_ty: TypeId, v: BigInt, at: Span) -> SwitchArmItems {
        let field = self.sema.selected_field(cond_ty, &v, at);
        (field.into_iter().collect(), vec![(v.clone(), v)])
    }

    /// The payloads of `fields` in the operand, which is one of them, as a
    /// value of the type `ty`.
    fn captured_payload(
        &mut self,
        op: &SwitchArmOperand<'_>,
        fields: &[SelectedField],
        ranges: &[(BigInt, BigInt)],
        (ty, at): (TypeId, Span),
    ) -> HirExpr {
        let same = fields.iter().all(|f| f.ty == ty);
        let mut payloads = fields.iter().map(|f| HirExpr {
            kind: HirExprKind::UnionPayload {
                base: Box::new(op.cond_ref.clone()),
                field_idx: f.index,
                checked: false,
            },
            ty: f.ty,
            span: at,
        });
        if same && let Some(payload) = payloads.next() {
            return payload;
        }
        let cases = (payloads.collect::<Vec<_>>().into_iter().zip(ranges))
            .map(|(payload, range)| HirSwitchCase {
                ranges: vec![range.clone()],
                body: self.coerce_hir(payload, ty),
            })
            .collect();
        HirExpr {
            kind: HirExprKind::Switch {
                label: None,
                cond: Box::new(op.disc.clone()),
                cases,
                else_expr: Some(Box::new(self.unreachable_expr(at))),
            },
            ty,
            span: at,
        }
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
        if !complement && ranges.iter().all(|(lo, hi)| lo == hi) {
            let at = Span::DUMMY;
            let named = |(v, _): &(BigInt, BigInt)| self.sema.selected_field(cond_ty, v, at);
            let mut fields = ranges.iter().filter_map(named).peekable();
            return fields.peek().is_some() && fields.all(|f| no_possible_value(types, f.ty));
        }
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

    /// A prong's body for one arm: `fields` are the union fields the arm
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
        fields: &[SelectedField],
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
                Some(v) if fields.is_empty() && !cap.is_ptr && scalar => {
                    let ty = self.error_capture_ty(op, p, ranges).unwrap_or(op.cond_ty);
                    let val = TypedComptime::new(ty, self.sema.item_value(op.cond_ty, v));
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                }
                _ => {
                    // A capture of several fields has the type of them all.
                    let place = cap.is_ptr.then(|| self.place_attrs(op.cond_ref));
                    let group = (fields.len() > 1).then(|| {
                        let site = (self.file, cap.span);
                        self.sema.capture_type(site, op.cond_ty, fields, place)
                    });
                    let base = match (fields, group.flatten()) {
                        ([], _) => {
                            let mut b = op.cond_ref.clone();
                            b.ty = self.error_capture_ty(op, p, ranges).unwrap_or(b.ty);
                            b
                        }
                        (_, Some(ty)) if !cap.is_ptr => {
                            self.captured_payload(op, fields, ranges, (ty, cap.span))
                        }
                        ([first, ..], _) => {
                            let at = (first.ty, cap.span);
                            self.captured_payload(op, &fields[..1], ranges, at)
                        }
                    };
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let own = self.place_ptr_ty(&base, base.ty, false);
                        let pty = group.flatten().unwrap_or(own);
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
        let b = self.check_branch(b, rl.ty());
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
