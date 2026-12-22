//! Control-flow desugaring for `for` loops (range, slice/array, `Iterator`) and `?` try expressions.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::ast_util::{is_untyped_num_lit, is_var_path};
use super::{BodyChecker, LoopCtx};

mod try_expr;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_for_loop(
        &mut self,
        label: Option<String>,
        pat: &Pat,
        iter: &Expr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Infer const generic `N` in `for &[a, b] in slice.array_windows().rev()` from
        // fixed-length slice/array pattern length when `array_windows()` omits turbofish.
        let array_win_iter_owned: Option<Expr> = {
            let mut cur_p = pat;
            while let PatKind::Ref { inner, .. } = &cur_p.kind {
                cur_p = inner;
            }
            let pat_len = match &cur_p.kind {
                PatKind::Slice(__sl)
                    if let SlicePat {
                        prefix,
                        rest: None,
                        suffix,
                    } = __sl.as_ref()
                        && (!prefix.is_empty() || !suffix.is_empty()) =>
                {
                    Some((prefix.len() + suffix.len()) as u128)
                }
                _ => None,
            };
            fn inject_array_windows_n(e: &Expr, n: u128) -> Option<Expr> {
                if let ExprKind::MethodCall(__mc) = &e.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
                {
                    if method == "array_windows" && ty_args.is_empty() && args.is_empty() {
                        return Some(Expr {
                            kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                                receiver: receiver.clone(),
                                method: method.clone(),
                                ty_args: vec![GenericArg::Const(Expr {
                                    kind: ExprKind::IntLit {
                                        value: IntLitVal::new(n),
                                        suffix: None,
                                    },
                                    span: e.span,
                                })],
                                args: Vec::new(),
                            })),
                            span: e.span,
                        });
                    }
                    if matches!(
                        method.as_str(),
                        "rev" | "copied" | "cloned" | "skip" | "take" | "step_by"
                    ) && let Some(new_recv) = inject_array_windows_n(receiver, n)
                    {
                        return Some(Expr {
                            kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                                receiver: Box::new(new_recv),
                                method: method.clone(),
                                ty_args: ty_args.clone(),
                                args: args.clone(),
                            })),
                            span: e.span,
                        });
                    }
                }
                None
            }
            pat_len.and_then(|n| inject_array_windows_n(iter, n))
        };
        let iter = array_win_iter_owned.as_ref().unwrap_or(iter);

        // Case 1: `for pat in start..end` / `for pat in start..=end` / `for pat in start..`.
        if let ExprKind::Range {
            start: Some(lo_ast),
            end,
            inclusive,
        } = &iter.kind
        {
            if let Some(hi_ast) = end.as_deref() {
                let hi_has_untyped_call_arg = match &hi_ast.kind {
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr { args, ty_args, .. } = __mc.as_ref();
                        ty_args.is_empty()
                            && args.iter().any(super::ast_util::expr_has_untyped_num_lit)
                    }
                    ExprKind::Call { args, .. } => {
                        args.iter().any(super::ast_util::expr_has_untyped_num_lit)
                    }
                    _ => false,
                };
                let hi_needs_hint = super::is_untyped_int_expr(hi_ast)
                    || (hi_has_untyped_call_arg
                        && self
                            .quick_infer_expr_ty_ex(hi_ast, false)
                            .is_none_or(|t| t == TY_I32))
                    || (self.expr_has_unbound_generic_ret(hi_ast)
                        && self.quick_infer_expr_ty_ex(hi_ast, false).is_none());
                let (hlo, hhi, ity) = if super::is_untyped_int_expr(lo_ast) && !hi_needs_hint {
                    let hhi = self.check_expr(hi_ast, None)?;
                    let ity = hhi.ty;
                    let hlo = self.check_expr(lo_ast, Some(ity))?;
                    let hlo = self.coerce_expr(hlo, ity)?;
                    (hlo, hhi, ity)
                } else if super::is_untyped_int_expr(lo_ast)
                    && hi_needs_hint
                    && let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pat.kind
                    && let Some(ht) = self
                        .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                        .filter(|&t| self.sema.types.is_int(t))
                {
                    let hlo = self.check_expr(lo_ast, Some(ht))?;
                    let hhi = self.check_expr(hi_ast, Some(ht))?;
                    let hhi = self.coerce_expr(hhi, ht)?;
                    (hlo, hhi, ht)
                } else {
                    let hlo = self.check_expr(lo_ast, None)?;
                    let ity = hlo.ty;
                    let hhi = self.check_expr(hi_ast, Some(ity))?;
                    let hhi = self.coerce_expr(hhi, ity)?;
                    (hlo, hhi, ity)
                };
                return self.emit_range_for_loop(
                    label,
                    pat,
                    hlo,
                    Some(hhi),
                    ity,
                    *inclusive,
                    body,
                    span,
                );
            } else if !*inclusive {
                let lo_hint = if is_untyped_num_lit(lo_ast)
                    && let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pat.kind
                {
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                        .filter(|&t| self.sema.types.is_int(t))
                } else {
                    None
                };
                let hlo = self.check_expr(lo_ast, lo_hint)?;
                let ity = hlo.ty;
                return self.emit_range_for_loop(label, pat, hlo, None, ity, false, body, span);
            }
        }

        // Case 2: `for pat in range_val` (first-class `Range<T>` / `RangeInclusive<T>` / `RangeFrom<T>`),
        // `array`, or `slice`.
        let tuple_arr_iter_hir = (|| -> Result<Option<HirExpr>, RustError> {
            let mut chain: Vec<(&str, Span)> = Vec::new();
            let mut cur = iter;
            while let ExprKind::MethodCall(__mc) = &cur.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                && ty_args.is_empty()
                && args.is_empty()
                && matches!(
                    method.as_str(),
                    "iter" | "into_iter" | "copied" | "cloned" | "enumerate"
                )
            {
                chain.push((method.as_str(), cur.span));
                cur = receiver.as_ref();
            }
            let ExprKind::Array(es) = &cur.kind else {
                return Ok(None);
            };
            if es.is_empty() {
                return Ok(None);
            }
            let arr_pat = if chain.first().is_some_and(|(m, _)| *m == "enumerate") {
                if let PatKind::Tuple {
                    elems: eps,
                    rest_pos: None,
                } = &pat.kind
                    && eps.len() == 2
                {
                    &eps[1]
                } else {
                    return Ok(None);
                }
            } else {
                pat
            };
            let arr_pat = match &arr_pat.kind {
                PatKind::Ref { inner, .. } => inner.as_ref(),
                _ => arr_pat,
            };
            let is_untyped_range_expr = |e: &Expr| -> bool {
                matches!(
                    &e.kind,
                    ExprKind::Range {
                        start: Some(s),
                        end: Some(en),
                        inclusive: false,
                    } if super::is_untyped_int_expr(s) && super::is_untyped_int_expr(en)
                )
            };
            if es.iter().all(is_untyped_range_expr)
                && let PatKind::Ident {
                    name: rname,
                    subpat: None,
                    ..
                } = &arr_pat.kind
            {
                let cm = self.sema.core_mod_id;
                let rgid_opt = cm
                    .and_then(|c| self.sema.modules[c].submodules.get("ops").copied())
                    .and_then(|om| self.sema.modules[om].generic_types.get("Range").copied());
                let elem_hint = self
                    .scan_stmts_for_named_field_hint(
                        rname,
                        "start",
                        &body.stmts,
                        body.tail.as_deref(),
                    )
                    .or_else(|| {
                        self.scan_stmts_for_named_field_hint(
                            rname,
                            "end",
                            &body.stmts,
                            body.tail.as_deref(),
                        )
                    })
                    .map(|t| self.sema.types.deref_inner(t).unwrap_or(t))
                    .filter(|&t| self.sema.types.is_int(t));
                if let (Some(rgid), Some(et)) = (rgid_opt, elem_hint)
                    && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(et)],
                        cur.span,
                    )
                {
                    let arr_ty = self.sema.types.intern_array(rty, es.len() as u64);
                    let mut hcur = self.check_expr(cur, Some(arr_ty))?;
                    for &(m, mspan) in chain.iter().rev() {
                        let rspan = hcur.span;
                        hcur = self.check_method_call_on_hir(
                            hcur,
                            rspan,
                            m,
                            &[],
                            &[],
                            None,
                            mspan,
                            0,
                        )?;
                    }
                    return Ok(Some(hcur));
                }
            }
            if let PatKind::Ident {
                name: elem_name,
                subpat: None,
                ..
            } = &arr_pat.kind
                && es.iter().any(|e| {
                    super::expr_needs_inference_hint(e) || self.expr_has_unbound_generic_ret(e)
                })
                && let Some(raw_et) =
                    self.infer_local_hint(elem_name, &body.stmts, body.tail.as_deref(), None)
                && let et = if chain.iter().any(|(m, _)| *m == "iter") {
                    self.sema.types.deref_inner(raw_et).unwrap_or(raw_et)
                } else {
                    raw_et
                }
                && !self.sema.types.is_unsized(et)
            {
                let arr_ty = self.sema.types.intern_array(et, es.len() as u64);
                let mut hcur = self.check_expr(cur, Some(arr_ty))?;
                for &(m, mspan) in chain.iter().rev() {
                    let rspan = hcur.span;
                    hcur =
                        self.check_method_call_on_hir(hcur, rspan, m, &[], &[], None, mspan, 0)?;
                }
                return Ok(Some(hcur));
            }
            let PatKind::Tuple {
                elems: ps,
                rest_pos: None,
            } = &arr_pat.kind
            else {
                return Ok(None);
            };
            let first_tup = match &es[0].kind {
                ExprKind::Tuple(ts) if ts.len() == ps.len() => ts,
                _ => return Ok(None),
            };
            if !es
                .iter()
                .all(|e| matches!(&e.kind, ExprKind::Tuple(ts) if ts.len() == ps.len()))
            {
                return Ok(None);
            }
            let mut any_untyped_slot = false;
            let mut slot_tys: Vec<TypeId> = Vec::with_capacity(ps.len());
            for j in 0..ps.len() {
                let all_untyped_int = es.iter().all(|e| {
                    matches!(&e.kind, ExprKind::Tuple(ts) if super::is_untyped_int_expr(&ts[j]))
                });
                if all_untyped_int {
                    let pname = match &ps[j].kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => Some(name.as_str()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(pn) = pname
                        && let Some(raw_ht) =
                            self.infer_local_hint(pn, &body.stmts, body.tail.as_deref(), None)
                        && let ht = self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                        && self.sema.types.is_int(ht)
                    {
                        any_untyped_slot = true;
                        slot_tys.push(ht);
                        continue;
                    }
                    slot_tys.push(TY_I32);
                    continue;
                }
                if let ExprKind::Tuple(sub0) = &first_tup[j].kind
                    && !sub0.is_empty()
                    && es.iter().all(|e| {
                        matches!(
                            &e.kind,
                            ExprKind::Tuple(ts)
                                if matches!(
                                    &ts[j].kind,
                                    ExprKind::Tuple(sub)
                                        if sub.len() == sub0.len()
                                            && sub.iter().all(super::is_untyped_int_expr)
                                )
                        )
                    })
                {
                    let inner_p = match &ps[j].kind {
                        PatKind::Ref { inner, .. } => inner.as_ref(),
                        _ => &ps[j],
                    };
                    let mut sub_tys = Vec::with_capacity(sub0.len());
                    let mut sub_any = false;
                    match &inner_p.kind {
                        PatKind::Ident {
                            name: pn,
                            subpat: None,
                            ..
                        } => {
                            for sub_k in 0..sub0.len() {
                                if let Some(raw_ht) = self.scan_stmts_for_tuple_field_hint(
                                    pn,
                                    sub_k as u32,
                                    &body.stmts,
                                    body.tail.as_deref(),
                                ) && let ht =
                                    self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                                    && self.sema.types.is_int(ht)
                                {
                                    sub_any = true;
                                    sub_tys.push(ht);
                                } else {
                                    sub_tys.push(TY_I32);
                                }
                            }
                        }
                        PatKind::Tuple {
                            elems: sub_ps,
                            rest_pos: None,
                        } if sub_ps.len() == sub0.len() => {
                            for sp in sub_ps {
                                let spn = match &sp.kind {
                                    PatKind::Ident {
                                        name, subpat: None, ..
                                    } => Some(name.as_str()),
                                    PatKind::Ref { inner, .. } => match &inner.kind {
                                        PatKind::Ident {
                                            name, subpat: None, ..
                                        } => Some(name.as_str()),
                                        _ => None,
                                    },
                                    _ => None,
                                };
                                if let Some(pn) = spn
                                    && let Some(raw_ht) = self.infer_local_hint(
                                        pn,
                                        &body.stmts,
                                        body.tail.as_deref(),
                                        None,
                                    )
                                    && let ht =
                                        self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                                    && self.sema.types.is_int(ht)
                                {
                                    sub_any = true;
                                    sub_tys.push(ht);
                                } else {
                                    sub_tys.push(TY_I32);
                                }
                            }
                        }
                        _ => {}
                    }
                    if sub_any {
                        any_untyped_slot = true;
                        slot_tys.push(self.sema.types.intern_tuple(sub_tys));
                        continue;
                    }
                }
                let is_untyped_range = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Range {
                            start: Some(s),
                            end: Some(en),
                            inclusive: false,
                        } if super::is_untyped_int_expr(s) && super::is_untyped_int_expr(en)
                    )
                };
                if es
                    .iter()
                    .all(|e| matches!(&e.kind, ExprKind::Tuple(ts) if is_untyped_range(&ts[j])))
                {
                    let pname = match &ps[j].kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => Some(name.as_str()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(pn) = pname {
                        let range_ty_opt = self
                            .infer_local_hint(pn, &body.stmts, body.tail.as_deref(), None)
                            .map(|t| self.sema.types.deref_inner(t).unwrap_or(t))
                            .or_else(|| {
                                let cm = self.sema.core_mod_id?;
                                let &ops_mod = self.sema.modules[cm].submodules.get("ops")?;
                                let &rgid =
                                    self.sema.modules[ops_mod].generic_types.get("Range")?;
                                let et = self
                                    .scan_stmts_for_named_field_hint(
                                        pn,
                                        "start",
                                        &body.stmts,
                                        body.tail.as_deref(),
                                    )
                                    .or_else(|| {
                                        self.scan_stmts_for_named_field_hint(
                                            pn,
                                            "end",
                                            &body.stmts,
                                            body.tail.as_deref(),
                                        )
                                    })
                                    .map(|t| self.sema.types.deref_inner(t).unwrap_or(t))
                                    .filter(|&t| self.sema.types.is_int(t))?;
                                self.sema
                                    .instantiate_generic_type_mono(
                                        rgid,
                                        vec![MonoArg::Type(et)],
                                        cur.span,
                                    )
                                    .ok()
                            })
                            .or_else(|| {
                                // `for (range, repl) in [(0..0, ...)] { buffer.edit([(range, repl)]); }`
                                let cm = self.sema.core_mod_id?;
                                let &ops_mod = self.sema.modules[cm].submodules.get("ops")?;
                                let &rgid =
                                    self.sema.modules[ops_mod].generic_types.get("Range")?;
                                let elem_t = body.stmts.iter().find_map(|st| {
                                    let StmtKind::Expr { expr: se, .. } = &st.kind else {
                                        return None;
                                    };
                                    let ExprKind::MethodCall(__mc) = &se.kind else {
                                        return None;
                                    };
                                    let MethodCallExpr {
                                        receiver,
                                        method,
                                        args: margs,
                                        ..
                                    } = __mc.as_ref();
                                    let rty = self.quick_infer_expr_ty(receiver)?;
                                    let rinner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                                    let (_, _, fdecl, _, fn_mod, _) =
                                        self.sema.find_generic_impl_method(rinner, method)?;
                                    let arg0 = margs.first()?;
                                    let ExprKind::Array(aes) = &arg0.kind else {
                                        return None;
                                    };
                                    let uses_pn = aes.iter().any(|ae| {
                                        matches!(
                                            &ae.kind,
                                            ExprKind::Tuple(tes)
                                                if tes.len() == 2
                                                    && super::ast_util::is_var_path(&tes[0], pn)
                                        )
                                    });
                                    if !uses_pn {
                                        return None;
                                    }
                                    let iparam = match fdecl.params.get(1)? {
                                        FnParam::Typed { ty, .. } => match &ty.kind {
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1 && args.is_empty() =>
                                            {
                                                segs[0].as_str()
                                            }
                                            _ => return None,
                                        },
                                        _ => return None,
                                    };
                                    let find_assoc =
                                        |param: &str, traits: &[&str], aname_want: &str| {
                                            fdecl
                                                .where_assoc_bounds
                                                .iter()
                                                .find_map(|(lhs, tp, aname, rhs)| {
                                                    (matches!(
                                                        &lhs.kind,
                                                        TypeExprKind::Path { segs, args }
                                                            if segs.len() == 1
                                                                && args.is_empty()
                                                                && segs[0] == param
                                                    ) && tp.last().is_some_and(|t| {
                                                        traits.contains(&t.as_str())
                                                    }) && aname == aname_want)
                                                        .then_some(rhs)
                                                })
                                                .or_else(|| {
                                                    fdecl.generics.iter().find_map(|gp| {
                                                        if let GenericParam::Type(__tp) = gp
                                                            && let TypeGenericParam {
                                                                name,
                                                                assoc_bounds,
                                                                ..
                                                            } = __tp.as_ref()
                                                            && name == param
                                                        {
                                                            assoc_bounds.iter().find_map(
                                                                |(tp, aname, rhs)| {
                                                                    (tp.last().is_some_and(|t| {
                                                                        traits.contains(&t.as_str())
                                                                    }) && aname == aname_want)
                                                                        .then_some(rhs)
                                                                },
                                                            )
                                                        } else {
                                                            None
                                                        }
                                                    })
                                                })
                                        };
                                    let item_te = find_assoc(iparam, &["IntoIterator"], "Item")
                                        .or_else(|| {
                                            let iter_te =
                                                find_assoc(iparam, &["IntoIterator"], "IntoIter")?;
                                            if let TypeExprKind::Path { segs, args } = &iter_te.kind
                                                && segs.len() == 1
                                                && args.is_empty()
                                            {
                                                find_assoc(
                                                    &segs[0],
                                                    &[
                                                        "Iterator",
                                                        "ExactSizeIterator",
                                                        "DoubleEndedIterator",
                                                    ],
                                                    "Item",
                                                )
                                            } else {
                                                None
                                            }
                                        })?;
                                    let TypeExprKind::Tuple(ites) = &item_te.kind else {
                                        return None;
                                    };
                                    let TypeExprKind::Path {
                                        segs: rsegs,
                                        args: rargs,
                                    } = &ites.first()?.kind
                                    else {
                                        return None;
                                    };
                                    if rsegs.last().map(String::as_str) != Some("Range")
                                        || rargs.len() != 1
                                    {
                                        return None;
                                    }
                                    let GenericArg::Type(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: ssegs,
                                                args: sargs,
                                            },
                                        ..
                                    }) = &rargs[0]
                                    else {
                                        return None;
                                    };
                                    if ssegs.len() != 1 || !sargs.is_empty() {
                                        return None;
                                    }
                                    self.unique_int_for_param_bounds_with_where(
                                        &ssegs[0],
                                        &fdecl.generics,
                                        &fdecl.where_trait_bounds,
                                        fn_mod,
                                    )
                                })?;
                                self.sema
                                    .instantiate_generic_type_mono(
                                        rgid,
                                        vec![MonoArg::Type(elem_t)],
                                        cur.span,
                                    )
                                    .ok()
                            });
                        if let Some(rt) = range_ty_opt {
                            any_untyped_slot = true;
                            slot_tys.push(rt);
                            continue;
                        }
                    }
                    return Ok(None);
                }
                let is_some_untyped_int = |e: &Expr| -> bool {
                    matches!(
                        &e.kind,
                        ExprKind::Call { callee, args }
                            if args.len() == 1
                                && super::is_untyped_int_expr(&args[0])
                                && matches!(
                                    &callee.kind,
                                    ExprKind::Path { segs, .. }
                                        if segs.last().map(String::as_str) == Some("Some")
                                )
                    )
                };
                let all_opt_untyped_int = !all_untyped_int
                    && es.iter().all(|e| {
                        matches!(
                            &e.kind,
                            ExprKind::Tuple(ts)
                                if super::ast_util::is_bare_none_path(&ts[j])
                                    || is_some_untyped_int(&ts[j])
                        )
                    })
                    && es.iter().any(
                        |e| matches!(&e.kind, ExprKind::Tuple(ts) if is_some_untyped_int(&ts[j])),
                    );
                if all_opt_untyped_int {
                    let pname = match &ps[j].kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => Some(name.as_str()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(pn) = pname {
                        let mut opt_inner_ty: Option<TypeId> = self
                            .infer_local_hint(pn, &body.stmts, body.tail.as_deref(), None)
                            .and_then(|t| {
                                let t = self.sema.types.deref_inner(t).unwrap_or(t);
                                if let TypeKind::Enum(et) = self.sema.types.get(t)
                                    && let Some(v) = et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Some" && v.fields.len() == 1)
                                {
                                    Some(v.fields[0].ty)
                                } else {
                                    None
                                }
                            })
                            .filter(|&t| self.sema.types.is_int(t));
                        if opt_inner_ty.is_none() {
                            for st in &body.stmts {
                                if let StmtKind::Expr { expr: se, .. } = &st.kind
                                    && let ExprKind::IfLet(__il) = &se.kind
                                    && let IfLetExpr {
                                        pat: ilp,
                                        scrutinee: ile,
                                        then_blk,
                                        ..
                                    } = __il.as_ref()
                                    && super::ast_util::is_var_path(ile, pn)
                                    && let PatKind::TupleStruct(__ts) = &ilp.kind
                                    && let TupleStructPat {
                                        path, elems: pe, ..
                                    } = __ts.as_ref()
                                    && path.last().map(String::as_str) == Some("Some")
                                    && pe.len() == 1
                                    && let PatKind::Ident {
                                        name: iname,
                                        subpat: None,
                                        ..
                                    } = &pe[0].kind
                                    && let Some(raw_ht) = self.infer_local_hint(
                                        iname,
                                        &then_blk.stmts,
                                        then_blk.tail.as_deref(),
                                        None,
                                    )
                                    && let ht =
                                        self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                                    && self.sema.types.is_int(ht)
                                {
                                    opt_inner_ty = Some(ht);
                                    break;
                                }
                            }
                        }
                        if let Some(it) = opt_inner_ty
                            && let Some(ogid) = self.sema.core_option_gid()
                            && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(it)],
                                cur.span,
                            )
                        {
                            any_untyped_slot = true;
                            slot_tys.push(opt_ty);
                            continue;
                        }
                    }
                    return Ok(None);
                }
                let has_bare_none = es.iter().any(|e| {
                    matches!(
                        &e.kind,
                        ExprKind::Tuple(ts) if super::ast_util::is_bare_none_path(&ts[j])
                    )
                });
                if has_bare_none {
                    let pname = match &ps[j].kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => Some(name.as_str()),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(pn) = pname {
                        let prev_tgid = self.hint_target_gid;
                        self.hint_target_gid = self.sema.core_option_gid();
                        let opt_hint =
                            self.infer_local_hint(pn, &body.stmts, body.tail.as_deref(), None);
                        self.hint_target_gid = prev_tgid;
                        if let Some(ot) = opt_hint {
                            let ot = self.sema.types.deref_inner(ot).unwrap_or(ot);
                            if self
                                .sema
                                .mono_type_origin
                                .get(&ot)
                                .is_some_and(|(g, _)| Some(*g) == self.sema.core_option_gid())
                            {
                                any_untyped_slot = true;
                                slot_tys.push(ot);
                                continue;
                            }
                        }
                    }
                }
                let unwrap_untyped_int_slice = |e: &Expr| -> bool {
                    let inner = match &e.kind {
                        ExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr,
                        } => expr.as_ref(),
                        _ => return false,
                    };
                    let base = match &inner.kind {
                        ExprKind::Index { base, index }
                            if matches!(
                                index.kind,
                                ExprKind::Range {
                                    start: None,
                                    end: None,
                                    ..
                                }
                            ) =>
                        {
                            base.as_ref()
                        }
                        _ => inner,
                    };
                    matches!(
                        &base.kind,
                        ExprKind::Array(elems)
                            if elems.iter().all(super::is_untyped_int_expr)
                    )
                };
                let all_untyped_int_slice = es.iter().all(
                    |e| matches!(&e.kind, ExprKind::Tuple(ts) if unwrap_untyped_int_slice(&ts[j])),
                );
                let fixed_untyped_int_arr_len = match &first_tup[j].kind {
                    ExprKind::Array(elems)
                        if !elems.is_empty()
                            && elems.iter().all(super::is_untyped_int_expr)
                            && es.iter().all(|e| {
                                matches!(
                                    &e.kind,
                                    ExprKind::Tuple(ts)
                                        if matches!(
                                            &ts[j].kind,
                                            ExprKind::Array(ae)
                                                if ae.len() == elems.len()
                                                    && ae.iter().all(super::is_untyped_int_expr)
                                        )
                                )
                            }) =>
                    {
                        Some(elems.len() as u64)
                    }
                    _ => None,
                };
                if all_untyped_int_slice || fixed_untyped_int_arr_len.is_some() {
                    let pname = match &ps[j].kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => Some(name.as_str()),
                        PatKind::Ref { inner, .. } => match &inner.kind {
                            PatKind::Ident {
                                name, subpat: None, ..
                            } => Some(name.as_str()),
                            _ => None,
                        },
                        _ => None,
                    };
                    let elem_ty = pname
                        .and_then(|pn| {
                            self.infer_local_hint(pn, &body.stmts, body.tail.as_deref(), None)
                        })
                        .and_then(|raw_ht| {
                            let inner = self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht);
                            self.sema.vec_elem_ty(inner).or_else(|| {
                                match self.sema.types.get(inner) {
                                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                        Some(*e)
                                    }
                                    _ => None,
                                }
                            })
                        })
                        .filter(|&t| self.sema.types.is_int(t));
                    if let Some(et) = elem_ty {
                        let slot_ty = if let Some(alen) = fixed_untyped_int_arr_len {
                            self.sema.types.intern_array(et, alen)
                        } else {
                            let sl = self.sema.types.intern_slice(et);
                            self.sema.types.intern_ref(false, sl)
                        };
                        any_untyped_slot = true;
                        slot_tys.push(slot_ty);
                        continue;
                    }
                }
                let Some(qt) = self.quick_infer_expr_ty(&first_tup[j]) else {
                    return Ok(None);
                };
                slot_tys.push(qt);
            }
            if !any_untyped_slot {
                return Ok(None);
            }
            let tup_ty = self.sema.types.intern_tuple(slot_tys);
            let arr_ty = self.sema.types.intern_array(tup_ty, es.len() as u64);
            let mut hcur = self.check_expr(cur, Some(arr_ty))?;
            for &(m, mspan) in chain.iter().rev() {
                let rspan = hcur.span;
                hcur = self.check_method_call_on_hir(hcur, rspan, m, &[], &[], None, mspan, 0)?;
            }
            Ok(Some(hcur))
        })()?;
        let hiter = if let Some(h) = tuple_arr_iter_hir {
            h
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver: tup_recv,
                method: tup_m,
                ty_args: tup_targs,
                args: tup_args,
            } = __mc.as_ref()
            && matches!(
                tup_m.as_str(),
                "tuples" | "tuple_combinations" | "tuple_windows"
            )
            && tup_targs.is_empty()
            && tup_args.is_empty()
            && let Some(tup_arity) = {
                let mut cur_p = pat;
                while let PatKind::Ref { inner, .. } = &cur_p.kind {
                    cur_p = inner;
                }
                match &cur_p.kind {
                    PatKind::Tuple {
                        elems,
                        rest_pos: None,
                    } if !elems.is_empty() => Some(elems.len()),
                    _ => None,
                }
            }
        {
            let hrecv = self.check_expr(tup_recv, None)?;
            let item_ty = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|it_tid| self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item"))
                .or_else(|| {
                    self.sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|ii_tid| {
                            self.sema.resolve_assoc_type(hrecv.ty, Some(ii_tid), "Item")
                        })
                });
            let ret_exp = item_ty.and_then(|ity| {
                let tup_ty = self.sema.types.intern_tuple(vec![ity; tup_arity]);
                let in_scope_tid = self
                    .sema
                    .resolve_trait_path(&[String::from("Itertools")], self.mod_id);
                let (_, _, fdecl, _, fn_mod, _) = in_scope_tid
                    .and_then(|tid| {
                        self.sema
                            .find_trait_impl_method_ex(hrecv.ty, tup_m, Some(tid), &[], true)
                    })
                    .or_else(|| {
                        self.sema
                            .find_trait_impl_method_ex(hrecv.ty, tup_m, None, &[], true)
                    })?;
                let ret_te = fdecl.ret.as_ref()?;
                let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind else {
                    return None;
                };
                let rgid = self
                    .sema
                    .resolve_generic_type_path(rsegs, fn_mod)
                    .map(|g| self.unwrap_generic_type_alias(g))?;
                self.sema
                    .instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(hrecv.ty), MonoArg::Type(tup_ty)],
                        iter.span,
                    )
                    .ok()
            });
            self.check_method_call_on_hir(
                hrecv,
                tup_recv.span,
                tup_m,
                &[],
                &[],
                ret_exp,
                iter.span,
                0,
            )?
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver: enum_recv,
                method: enum_m,
                ty_args: enum_targs,
                args: enum_args,
            } = __mc.as_ref()
            && enum_m == "enumerate"
            && enum_targs.is_empty()
            && enum_args.is_empty()
            && let PatKind::Tuple { elems, .. } = &pat.kind
            && elems.len() == 2
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &elems[1].kind
            && let Some(ht) = self
                .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                .filter(|&t| self.sema.types.is_int(t))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            && let Some((rng_expr, mid_mc, inclusive)) = match &enum_recv.kind {
                ExprKind::Range {
                    start: Some(lo_ast),
                    end: Some(hi_ast),
                    inclusive,
                } if is_untyped_num_lit(lo_ast) && is_untyped_num_lit(hi_ast) => {
                    Some((enum_recv.as_ref(), None, *inclusive))
                }
                ExprKind::MethodCall(__mc)
                    if let MethodCallExpr {
                        receiver: rng,
                        method: mm,
                        ty_args: mta,
                        args: margs,
                    } = __mc.as_ref()
                        && matches!(mm.as_str(), "rev" | "step_by")
                        && mta.is_empty()
                        && matches!(
                            &rng.kind,
                            ExprKind::Range {
                                start: Some(lo_ast),
                                end: Some(hi_ast),
                                ..
                            } if is_untyped_num_lit(lo_ast) && is_untyped_num_lit(hi_ast)
                        ) =>
                {
                    let inc = matches!(
                        &rng.kind,
                        ExprKind::Range {
                            inclusive: true,
                            ..
                        }
                    );
                    Some((rng.as_ref(), Some((mm.as_str(), mta, margs)), inc))
                }
                _ => None,
            }
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(if inclusive {
                "RangeInclusive"
            } else {
                "Range"
            })
            && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(ht)],
                rng_expr.span,
            )
        {
            let h_rng = self.check_expr(rng_expr, Some(rty))?;
            let h_mid = if let Some((mm, mta, margs)) = mid_mc {
                self.check_method_call_on_hir(
                    h_rng,
                    rng_expr.span,
                    mm,
                    mta,
                    margs,
                    None,
                    enum_recv.span,
                    0,
                )?
            } else {
                h_rng
            };
            self.check_method_call_on_hir(
                h_mid,
                enum_recv.span,
                enum_m,
                enum_targs,
                enum_args,
                None,
                iter.span,
                0,
            )?
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver: enum_recv,
                method: enum_m,
                ty_args: enum_targs,
                args: enum_args,
            } = __mc.as_ref()
            && enum_m == "enumerate"
            && enum_targs.is_empty()
            && enum_args.is_empty()
            && let PatKind::Tuple { elems, .. } = &pat.kind
            && elems.len() == 2
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &elems[1].kind
            && let Some(raw_ht) =
                self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
            && let ht = self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
            && self.sema.types.is_int(ht)
            && let Some((arr_expr, arr_len, mid_chain)) = {
                let mut cur = enum_recv.as_ref();
                let mut chain: Vec<(&str, Span)> = Vec::new();
                while let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
                    && ty_args.is_empty()
                    && args.is_empty()
                    && matches!(method.as_str(), "into_iter" | "iter" | "copied" | "cloned")
                {
                    chain.push((method.as_str(), cur.span));
                    cur = receiver;
                }
                if let ExprKind::Array(es) = &cur.kind
                    && !es.is_empty()
                    && es.iter().all(super::is_untyped_int_expr)
                {
                    Some((cur, es.len() as u64, chain))
                } else {
                    None
                }
            }
        {
            let arr_ty = self.sema.types.intern_array(ht, arr_len);
            let mut hcur = self.check_expr(arr_expr, Some(arr_ty))?;
            for &(m, mspan) in mid_chain.iter().rev() {
                let rspan = hcur.span;
                hcur = self.check_method_call_on_hir(hcur, rspan, m, &[], &[], None, mspan, 0)?;
            }
            self.check_method_call_on_hir(
                hcur,
                enum_recv.span,
                enum_m,
                enum_targs,
                enum_args,
                None,
                iter.span,
                0,
            )?
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver: enum_recv,
                method: enum_m,
                ty_args: enum_targs,
                args: enum_args,
            } = __mc.as_ref()
            && enum_m == "enumerate"
            && enum_targs.is_empty()
            && enum_args.is_empty()
            && let PatKind::Tuple { elems, .. } = &pat.kind
            && elems.len() == 2
            && let PatKind::Tuple {
                elems: telems,
                rest_pos: None,
            } = &elems[1].kind
            && !telems.is_empty()
            && let Some((arr_expr, arr_ty, mid_chain)) = {
                let mut cur = enum_recv.as_ref();
                let mut chain: Vec<(&str, Span)> = Vec::new();
                while let ExprKind::MethodCall(__mc) = &cur.kind
                    && let MethodCallExpr {
                        receiver,
                        method,
                        ty_args,
                        args,
                    } = __mc.as_ref()
                    && ty_args.is_empty()
                    && args.is_empty()
                    && matches!(method.as_str(), "into_iter" | "iter" | "copied" | "cloned")
                {
                    chain.push((method.as_str(), cur.span));
                    cur = receiver;
                }
                if let ExprKind::Array(es) = &cur.kind
                    && !es.is_empty()
                    && let ExprKind::Tuple(first_tup) = &es[0].kind
                    && first_tup.len() == telems.len()
                    && es
                        .iter()
                        .all(|e| matches!(&e.kind, ExprKind::Tuple(ts) if ts.len() == telems.len()))
                    && es.iter().any(|e| match &e.kind {
                        ExprKind::Tuple(ts) => ts.iter().any(super::is_untyped_int_expr),
                        _ => false,
                    })
                {
                    let mut slot_tys = Vec::with_capacity(telems.len());
                    let mut any_int_hint = false;
                    let mut all_ok = true;
                    for (si, pe) in telems.iter().enumerate() {
                        let any_untyped_slot = es.iter().any(|e| match &e.kind {
                            ExprKind::Tuple(ts) => super::is_untyped_int_expr(&ts[si]),
                            _ => false,
                        });
                        if any_untyped_slot
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pe.kind
                            && let Some(raw_ht) =
                                self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                            && let ht = self.sema.types.deref_inner(raw_ht).unwrap_or(raw_ht)
                            && self.sema.types.is_int(ht)
                        {
                            any_int_hint = true;
                            slot_tys.push(ht);
                        } else if let Some(qt) = self.quick_infer_expr_ty(&first_tup[si])
                            && !self.sema.types.is_unsized(qt)
                        {
                            slot_tys.push(qt);
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok && any_int_hint {
                        let tup_ty = self.sema.types.intern_tuple(slot_tys);
                        Some((
                            cur,
                            self.sema.types.intern_array(tup_ty, es.len() as u64),
                            chain,
                        ))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        {
            let mut hcur = self.check_expr(arr_expr, Some(arr_ty))?;
            for &(m, mspan) in mid_chain.iter().rev() {
                let rspan = hcur.span;
                hcur = self.check_method_call_on_hir(hcur, rspan, m, &[], &[], None, mspan, 0)?;
            }
            self.check_method_call_on_hir(
                hcur,
                enum_recv.span,
                enum_m,
                enum_targs,
                enum_args,
                None,
                iter.span,
                0,
            )?
        } else if let Some((rng, inclusive, chain)) = {
            fn is_untyped_int_expr_with_var(e: &Expr, var: &str) -> bool {
                if super::is_untyped_int_expr(e) || super::is_var_path(e, var) {
                    return true;
                }
                match &e.kind {
                    ExprKind::Binary {
                        op:
                            BinOpKind::Add
                            | BinOpKind::Sub
                            | BinOpKind::Mul
                            | BinOpKind::Div
                            | BinOpKind::Rem
                            | BinOpKind::BitAnd
                            | BinOpKind::BitOr
                            | BinOpKind::BitXor
                            | BinOpKind::Shl
                            | BinOpKind::Shr,
                        lhs,
                        rhs,
                    } => {
                        is_untyped_int_expr_with_var(lhs, var)
                            && is_untyped_int_expr_with_var(rhs, var)
                    }
                    ExprKind::Unary {
                        op: UnaryOp::Neg | UnaryOp::Not,
                        expr,
                    } => is_untyped_int_expr_with_var(expr, var),
                    _ => false,
                }
            }
            let mut cur = iter;
            let mut chain: Vec<(&str, &[GenericArg], &[Expr], Span)> = Vec::new();
            while let ExprKind::MethodCall(__mc) = &cur.kind
                && let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = __mc.as_ref()
                && ty_args.is_empty()
                && (matches!(method.as_str(), "rev" | "step_by" | "take" | "skip")
                    || (method == "map"
                        && args.len() == 1
                        && matches!(
                            &args[0].kind,
                            ExprKind::Closure { params, ret: None, body: cbody, .. }
                                if params.len() == 1
                                    && params[0].ty.is_none()
                                    && matches!(
                                        &params[0].pat.kind,
                                        PatKind::Ident { name, subpat: None, .. }
                                            if is_untyped_int_expr_with_var(cbody, name)
                                    )
                        )))
            {
                chain.push((
                    method.as_str(),
                    ty_args.as_slice(),
                    args.as_slice(),
                    cur.span,
                ));
                cur = receiver;
            }
            if !chain.is_empty()
                && let ExprKind::Range {
                    start: Some(lo_ast),
                    end: Some(hi_ast),
                    inclusive,
                } = &cur.kind
                && super::is_untyped_int_expr(lo_ast)
                && super::is_untyped_int_expr(hi_ast)
            {
                Some((cur, *inclusive, chain))
            } else {
                None
            }
        } && let PatKind::Ident {
            name, subpat: None, ..
        } = &pat.kind
            && let Some(ht) = self
                .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                .filter(|&t| self.sema.types.is_int(t))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(if inclusive {
                "RangeInclusive"
            } else {
                "Range"
            })
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(ht)], rng.span)
        {
            let mut hcur = self.check_expr(rng, Some(rty))?;
            for &(m, mta, margs, mspan) in chain.iter().rev() {
                let rspan = hcur.span;
                hcur = self.check_method_call_on_hir(hcur, rspan, m, mta, margs, None, mspan, 0)?;
            }
            hcur
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver: rng,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && method == "zip"
            && ty_args.is_empty()
            && args.len() == 1
            && let ExprKind::Range {
                start: Some(lo_ast),
                end: None,
                inclusive: false,
            } = &rng.kind
            && is_untyped_num_lit(lo_ast)
            && let PatKind::Tuple { elems, .. } = &pat.kind
            && let Some(Pat {
                kind: PatKind::Ident {
                    name, subpat: None, ..
                },
                ..
            }) = elems.first()
            && let Some(ht) = self
                .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                .filter(|&t| self.sema.types.is_int(t))
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
            && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get("RangeFrom")
            && let Ok(rty) =
                self.sema
                    .instantiate_generic_type_mono(rgid, vec![MonoArg::Type(ht)], rng.span)
        {
            let hrecv = self.check_expr(rng, Some(rty))?;
            self.check_method_call_on_hir(
                hrecv, rng.span, method, ty_args, args, None, iter.span, 0,
            )?
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver: zip_recv,
                method: zip_m,
                ty_args: zip_ta,
                args: zip_args,
            } = __mc.as_ref()
            && zip_m == "zip"
            && zip_ta.is_empty()
            && zip_args.len() == 1
            && (matches!(
                &zip_args[0].kind,
                ExprKind::Array(es)
                    if !es.is_empty()
                        && es.iter().any(super::ast_util::expr_needs_inference_hint)
            ) || matches!(
                &zip_args[0].kind,
                ExprKind::Range { start, end, .. }
                    if start.as_deref().is_some_and(is_untyped_num_lit)
                        || end.as_deref().is_some_and(is_untyped_num_lit)
            ))
            && let PatKind::Tuple {
                elems: pelems,
                rest_pos: None,
            } = &pat.kind
            && pelems.len() == 2
        {
            let hrecv = if let ExprKind::MethodCall(__mc) = &zip_recv.kind
                && let MethodCallExpr {
                    receiver: arr_e,
                    method: arr_m,
                    ty_args: arr_ta,
                    args: arr_args,
                } = __mc.as_ref()
                && matches!(arr_m.as_str(), "iter" | "into_iter")
                && arr_ta.is_empty()
                && arr_args.is_empty()
                && let ExprKind::Array(aes) = &arr_e.kind
                && !aes.is_empty()
                && aes.iter().any(super::ast_util::expr_needs_inference_hint)
                && let Some(e0) = self
                    .infer_pat_hint_from_block(&pelems[0], &body.stmts, body.tail.as_deref())
                    .map(|raw| {
                        if arr_m == "iter" {
                            self.sema.types.deref_inner(raw).unwrap_or(raw)
                        } else {
                            raw
                        }
                    })
                    .filter(|&t| !self.sema.types.is_unsized(t))
            {
                let arr_ty = self.sema.types.intern_array(e0, aes.len() as u64);
                let harr = self.check_expr(arr_e, Some(arr_ty))?;
                self.check_method_call_on_hir(
                    harr,
                    arr_e.span,
                    arr_m,
                    arr_ta,
                    arr_args,
                    None,
                    zip_recv.span,
                    0,
                )?
            } else {
                self.check_expr(zip_recv, None)?
            };
            let item0 = self
                .sema
                .core_trait_id("iter", "Iterator")
                .and_then(|it_tid| self.sema.resolve_assoc_type(hrecv.ty, Some(it_tid), "Item"))
                .or_else(|| {
                    self.sema
                        .core_trait_id("iter", "IntoIterator")
                        .and_then(|ii_tid| {
                            self.sema.resolve_assoc_type(hrecv.ty, Some(ii_tid), "Item")
                        })
                });
            let mark = self.hint_env.len();
            if let Some(i0) = item0 {
                self.push_pat_hint_bindings(&pelems[0], i0, "");
            }
            let item1 =
                self.infer_pat_hint_from_block(&pelems[1], &body.stmts, body.tail.as_deref());
            self.hint_env.truncate(mark);
            let prev_arg0 = self.pending_arg0_hint.take();
            if let Some(i1) = item1 {
                if let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = &zip_args[0].kind
                    && self.sema.types.is_int(i1)
                    && let Some(rname) = match (start.is_some(), end.is_some(), *inclusive) {
                        (true, true, true) => Some("RangeInclusive"),
                        (true, true, false) => Some("Range"),
                        (true, false, false) => Some("RangeFrom"),
                        _ => None,
                    }
                    && let Some(cm) = self.sema.core_mod_id
                    && let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops")
                    && let Some(&rgid) = self.sema.modules[ops_mod].generic_types.get(rname)
                    && let Ok(rty) = self.sema.instantiate_generic_type_mono(
                        rgid,
                        vec![MonoArg::Type(i1)],
                        zip_args[0].span,
                    )
                {
                    self.pending_arg0_hint = Some(super::PendingArgHint::Type(rty));
                } else {
                    self.pending_arg0_hint = Some(super::PendingArgHint::IterItem(i1));
                }
            }
            let res = self.check_method_call_on_hir(
                hrecv,
                zip_recv.span,
                zip_m,
                zip_ta,
                zip_args,
                None,
                iter.span,
                0,
            );
            self.pending_arg0_hint = prev_arg0;
            res?
        } else if let ExprKind::Array(es) = &iter.kind
            && !es.is_empty()
            && es.iter().any(super::ast_util::expr_needs_inference_hint)
            && let Some(elem_ty) = {
                let refs: Vec<&Expr> = es.iter().collect();
                self.infer_common_array_elem_ty(&refs, iter.span, false)
                    .or_else(|| {
                        self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref())
                            .and_then(|raw_elem| self.adapt_pat_hint_to_expr(raw_elem, &es[0]))
                    })
                    .or_else(|| self.infer_common_array_elem_ty(&refs, iter.span, true))
            }
        {
            let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
            self.check_expr(iter, Some(arr_ty))
                .or_else(|_| self.check_expr(iter, None))?
        } else if let ExprKind::Unary {
            op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
            expr: inner,
        } = &iter.kind
            && let ExprKind::Array(es) = &inner.kind
            && !es.is_empty()
            && es.iter().any(super::ast_util::expr_needs_inference_hint)
            && let Some(elem_ty) = {
                let refs: Vec<&Expr> = es.iter().collect();
                self.infer_common_array_elem_ty(&refs, inner.span, false)
                    .or_else(|| {
                        self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref())
                            .and_then(|raw| self.sema.types.deref_inner(raw).or(Some(raw)))
                            .and_then(|raw_elem| self.adapt_pat_hint_to_expr(raw_elem, &es[0]))
                    })
                    .or_else(|| self.infer_common_array_elem_ty(&refs, inner.span, true))
            }
        {
            let arr_ty = self.sema.types.intern_array(elem_ty, es.len() as u64);
            let ref_ty = self
                .sema
                .types
                .intern_ref(*op == UnaryOp::AddrOfMut, arr_ty);
            self.check_expr(iter, Some(ref_ty))
                .or_else(|_| self.check_expr(iter, None))?
        } else if (matches!(
            &iter.kind,
            ExprKind::Block { block: vb, .. }
                if vb.tail.as_deref().is_some_and(|t| {
                    is_var_path(t, "__v")
                        || is_var_path(t, "__vec_lit")
                        || is_var_path(t, "__vec_buf")
                })
        ) || matches!(
            &iter.kind,
            ExprKind::Call { callee, args }
                if args.is_empty()
                    && matches!(
                        &callee.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && segs.len() >= 2
                                && segs.last().map(String::as_str) == Some("new")
                                && segs[segs.len() - 2] == "Vec"
                    )
        )) && let Some(elem_ty) = {
            let pushed_common = if let ExprKind::Block { block: vb, .. } = &iter.kind {
                let pushed: Vec<&Expr> = vb
                    .stmts
                    .iter()
                    .filter_map(|st| match &st.kind {
                        StmtKind::Expr {
                            expr:
                                Expr {
                                    kind: ExprKind::MethodCall(__mc),
                                    ..
                                },
                            ..
                        } if let MethodCallExpr { method, args, .. } = __mc.as_ref()
                            && method == "push"
                            && args.len() == 1 =>
                        {
                            Some(&args[0])
                        }
                        _ => None,
                    })
                    .collect();
                if !pushed.is_empty() {
                    self.infer_common_array_elem_ty(&pushed, iter.span, false)
                } else {
                    None
                }
            } else {
                None
            };
            pushed_common
                .or_else(|| self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref()))
        } && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(elem_ty)],
                iter.span,
            )
        {
            self.check_expr(iter, Some(vty))
                .or_else(|_| self.check_expr(iter, None))?
        } else if let ExprKind::MethodCall(__mc) = &iter.kind
            && let MethodCallExpr {
                receiver,
                method,
                ty_args,
                args,
            } = __mc.as_ref()
            && method == "array_windows"
            && ty_args.is_empty()
            && args.is_empty()
            && let Some(win_n) = {
                let mut cur_pat = pat;
                while let PatKind::Ref { inner, .. } = &cur_pat.kind {
                    cur_pat = inner;
                }
                match &cur_pat.kind {
                    PatKind::Slice(__sl)
                        if let SlicePat {
                            prefix,
                            rest: None,
                            suffix,
                        } = __sl.as_ref()
                            && (!prefix.is_empty() || !suffix.is_empty()) =>
                    {
                        Some(prefix.len() + suffix.len())
                    }
                    _ => None,
                }
            }
        {
            let synth_args = vec![GenericArg::Const(Expr {
                kind: ExprKind::IntLit {
                    value: IntLitVal::new(win_n as u128),
                    suffix: Some(crate::rust::token::IntSuffix::Usize),
                },
                span: iter.span,
            })];
            self.check_method_call(receiver, method, &synth_args, args, None, iter.span)?
        } else if let ExprKind::Try(inner) = &iter.kind
            && (super::ast_util::expr_needs_inference_hint(inner)
                || self.expr_has_unbound_generic_ret(inner))
            && let Some(elem_ty) = {
                let prev_tgid = self.hint_target_gid;
                if let ExprKind::Call { callee, .. } = &inner.kind
                    && let ExprKind::Path { segs, .. } = &callee.kind
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    && let Some(ret_te) = self.sema.generic_fns[gfid.0 as usize].decl.ret.clone()
                {
                    let tpl_mod = self.sema.generic_fns[gfid.0 as usize].mod_id;
                    let (exp_mod, exp_rt) = self.expand_type_alias_for_unify(tpl_mod, ret_te);
                    if let TypeExprKind::Path { args: rargs, .. } = &exp_rt.kind
                        && let Some(GenericArg::Type(ok_te)) = rargs.first()
                        && let TypeExprKind::Path { args: cargs, .. } = &ok_te.kind
                        && let Some(GenericArg::Type(elem_te)) = cargs.first()
                        && let TypeExprKind::Path { segs: esegs, .. } = &elem_te.kind
                        && let Some(egid) = self
                            .sema
                            .resolve_generic_type_path(esegs, tpl_mod)
                            .or_else(|| self.sema.resolve_generic_type_path(esegs, exp_mod))
                    {
                        self.hint_target_gid = Some(egid);
                    }
                }
                let res = self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref());
                self.hint_target_gid = prev_tgid;
                res
            }
            && let Some(vgid) = self.sema.core_vec_gid()
            && let Ok(vty) = self.sema.instantiate_generic_type_mono(
                vgid,
                vec![MonoArg::Type(elem_ty)],
                iter.span,
            )
        {
            self.check_expr(iter, Some(vty))
                .or_else(|_| self.check_expr(iter, None))?
        } else if {
            fn iter_has_as_chunks(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::MethodCall(__mc) => {
                        let MethodCallExpr {
                            receiver,
                            method,
                            ty_args,
                            args,
                            ..
                        } = __mc.as_ref();
                        (matches!(method.as_str(), "as_chunks" | "as_chunks_mut")
                            && ty_args.is_empty()
                            && args.is_empty())
                            || iter_has_as_chunks(receiver)
                    }
                    ExprKind::Field { base, .. } => iter_has_as_chunks(base),
                    _ => false,
                }
            }
            iter_has_as_chunks(iter)
        } && let Some(elem_ty) =
            self.infer_pat_hint_from_block(pat, &body.stmts, body.tail.as_deref())
        {
            self.check_iter_expr_with_item_hint(iter, elem_ty)?
        } else {
            self.check_expr(iter, None)?
        };
        let iter_ty = hiter.ty;
        if let Some((gid, margs)) = self.sema.mono_type_origin.get(&iter_ty).cloned()
            && margs.len() == 1
            && self
                .sema
                .core_mod_id
                .and_then(|cm| self.sema.modules[cm].submodules.get("ops"))
                .copied()
                == Some(self.sema.generic_types[gid.0 as usize].mod_id)
            && let gname = self.sema.generic_types[gid.0 as usize].name.as_str()
            && (gname == "Range" || gname == "RangeInclusive" || gname == "RangeFrom")
            && let Some(MonoArg::Type(ity)) = margs.first().cloned()
            && self.sema.types.is_int(ity)
            && let TypeKind::Struct(st) = self.sema.types.get(iter_ty).clone()
            && !st.fields.is_empty()
        {
            let inclusive = gname == "RangeInclusive";
            let has_end = gname != "RangeFrom";
            let rng_lid = self.alloc_local(String::from("__for_rng"), iter_ty, false, false, span);
            let rng_expr = HirExpr {
                kind: HirExprKind::Local(rng_lid),
                ty: iter_ty,
                span,
            };
            let hlo = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(rng_expr.clone()),
                    field_idx: 0,
                    offset: st.fields[0].offset,
                    is_packed: false,
                },
                ty: ity,
                span,
            };
            let hhi = if has_end && st.fields.len() >= 2 {
                Some(HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(rng_expr),
                        field_idx: 1,
                        offset: st.fields[1].offset,
                        is_packed: false,
                    },
                    ty: ity,
                    span,
                })
            } else {
                None
            };
            let loop_expr =
                self.emit_range_for_loop(label, pat, hlo, hhi, ity, inclusive, body, span)?;
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: Box::new(HirPat {
                                    kind: HirPatKind::Binding {
                                        local: rng_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: iter_ty,
                                    span,
                                }),
                                init: Some(Box::new(hiter)),
                                span,
                            },
                            HirStmt::Expr {
                                expr: loop_expr,
                                span,
                            },
                        ],
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    }),
                },
                ty: TY_UNIT,
                span,
            });
        }
        let lid = self.sema.fresh_label_id();
        // `for x in vec_val` (owned `Vec<T>`): pop from reversed copy if `T` needs drop so
        // elements move out cleanly and early `break` drops remaining elements!
        if let Some(elem) = self.sema.vec_elem_ty(iter_ty) {
            if self.sema.type_needs_drop(elem) {
                let v_lid = self.alloc_local(String::from("__for_vec"), iter_ty, true, false, span);
                let vref_ty = self.sema.types.intern_ref(true, iter_ty);
                let vref = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: Box::new(HirExpr {
                            kind: HirExprKind::Local(v_lid),
                            ty: iter_ty,
                            span,
                        }),
                    },
                    ty: vref_ty,
                    span,
                };
                let rev_call = self.call_vec_method_hir(iter_ty, "reverse", vref.clone(), span)?;
                let pop_call = self.call_vec_method_hir(iter_ty, "pop", vref, span)?;
                let opt_ty = pop_call.ty;
                let (some_idx, some_disc, none_idx, none_disc) = match self.sema.types.get(opt_ty) {
                    TypeKind::Enum(et) => {
                        let (si, sv) = et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Some")
                            .unwrap();
                        let (ni, nv) = et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "None")
                            .unwrap();
                        (si, sv.discriminant, ni, nv.discriminant)
                    }
                    _ => unreachable!(),
                };
                self.loops.push(LoopCtx {
                    label,
                    label_id: lid,
                    is_block: false,
                    break_ty: Some(TY_UNIT),
                });
                self.push_scope();
                let hpat = self.check_pat(pat, elem)?;
                let hb = self.check_block_inner(body, Some(TY_UNIT))?;
                self.pop_scope();
                self.loops.pop();
                let match_e = HirExpr {
                    kind: HirExprKind::Match(Box::new(HirMatch {
                        drop_before_else: false,
                        scrutinee: Box::new(pop_call),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                        variant_idx: some_idx,
                                        discriminant: some_disc,
                                        fields: vec![(0, hpat)],
                                    })),
                                    ty: opt_ty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: Box::new(hb),
                                    },
                                    ty: TY_UNIT,
                                    span: body.span,
                                },
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                        variant_idx: none_idx,
                                        discriminant: none_disc,
                                        fields: Vec::new(),
                                    })),
                                    ty: opt_ty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::Break {
                                        label_id: lid,
                                        value: None,
                                    },
                                    ty: TY_NEVER,
                                    span,
                                },
                                span,
                            },
                        ],
                    })),
                    ty: TY_UNIT,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: Box::new(HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: v_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: iter_ty,
                                        span,
                                    }),
                                    init: Some(Box::new(hiter)),
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: rev_call,
                                    span,
                                },
                                HirStmt::Expr {
                                    expr: HirExpr {
                                        kind: HirExprKind::Loop {
                                            label_id: lid,
                                            body: Box::new(HirBlock {
                                                stmts: vec![HirStmt::Expr {
                                                    expr: match_e,
                                                    span,
                                                }],
                                                tail: None,
                                                ty: TY_UNIT,
                                                span: body.span,
                                            }),
                                        },
                                        ty: TY_UNIT,
                                        span,
                                    },
                                    span,
                                },
                            ],
                            tail: None,
                            ty: TY_UNIT,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                });
            }
            let v_lid = self.alloc_local(String::from("__for_vec"), iter_ty, false, false, span);
            let sl = self.make_vec_slice_expr(
                HirExpr {
                    kind: HirExprKind::Local(v_lid),
                    ty: iter_ty,
                    span,
                },
                elem,
                false,
                span,
            );
            let sl_ty = sl.ty;
            let sl_lid = self.alloc_local(String::from("__for_sl"), sl_ty, false, false, span);
            let le = HirExpr {
                kind: HirExprKind::SliceLen(Box::new(HirExpr {
                    kind: HirExprKind::Local(sl_lid),
                    ty: sl_ty,
                    span,
                })),
                ty: TY_USIZE,
                span,
            };
            let loop_inner = self.emit_seq_for_loop(
                label, lid, pat, elem, false, sl, sl_ty, sl_lid, le, body, span,
            )?;
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: Box::new(HirPat {
                                    kind: HirPatKind::Binding {
                                        local: v_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: iter_ty,
                                    span,
                                }),
                                init: Some(Box::new(hiter)),
                                span,
                            },
                            HirStmt::Expr {
                                expr: loop_inner,
                                span,
                            },
                        ],
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    }),
                },
                ty: TY_UNIT,
                span,
            });
        }
        // `for x in &vec_val` / `for x in &mut vec_val` -> iterate over `&[T]` / `&mut [T]`.
        let (hiter, iter_ty) = if let TypeKind::Ref { mutable, inner } =
            self.sema.types.get(iter_ty).clone()
            && let Some(elem) = self.sema.vec_elem_ty(inner)
        {
            let derefed = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(hiter),
                },
                ty: inner,
                span,
            };
            let sl = self.make_vec_slice_expr(derefed, elem, mutable, span);
            let sty = sl.ty;
            (sl, sty)
        } else {
            (hiter, iter_ty)
        };
        let (elem_ty, is_ref_elem, len_expr, seq_lid) = match self.sema.types.get(iter_ty).clone() {
            TypeKind::Array { elem, len } => {
                if self.sema.type_needs_drop(elem) {
                    return self.check_iterator_for_loop(label, lid, pat, hiter, body, span);
                }
                let sl = self.alloc_local(String::from("__for_arr"), iter_ty, false, false, span);
                (
                    elem,
                    false,
                    HirExpr {
                        kind: HirExprKind::IntLit(len as i128),
                        ty: TY_USIZE,
                        span,
                    },
                    sl,
                )
            }
            TypeKind::Ref { mutable, inner } => match self.sema.types.get(inner).clone() {
                TypeKind::Array { elem, len } => {
                    let sl =
                        self.alloc_local(String::from("__for_arr"), iter_ty, false, false, span);
                    let ref_e = self.sema.types.intern_ref(mutable, elem);
                    (
                        ref_e,
                        true,
                        HirExpr {
                            kind: HirExprKind::IntLit(len as i128),
                            ty: TY_USIZE,
                            span,
                        },
                        sl,
                    )
                }
                TypeKind::Slice(elem) => {
                    let sl =
                        self.alloc_local(String::from("__for_sl"), iter_ty, false, false, span);
                    let ref_e = self.sema.types.intern_ref(mutable, elem);
                    let le = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(HirExpr {
                            kind: HirExprKind::Local(sl),
                            ty: iter_ty,
                            span,
                        })),
                        ty: TY_USIZE,
                        span,
                    };
                    (ref_e, true, le, sl)
                }
                _ => {
                    return self.check_iterator_for_loop(label, lid, pat, hiter, body, span);
                }
            },
            _ => {
                return self.check_iterator_for_loop(label, lid, pat, hiter, body, span);
            }
        };

        self.emit_seq_for_loop(
            label,
            lid,
            pat,
            elem_ty,
            is_ref_elem,
            hiter,
            iter_ty,
            seq_lid,
            len_expr,
            body,
            span,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_seq_for_loop(
        &mut self,
        label: Option<String>,
        lid: u32,
        pat: &Pat,
        elem_ty: TypeId,
        is_ref_elem: bool,
        hiter: HirExpr,
        iter_ty: TypeId,
        seq_lid: LocalId,
        len_expr: HirExpr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let idx_lid = self.alloc_local(String::from("__for_idx"), TY_USIZE, true, false, span);
        let len_lid = self.alloc_local(String::from("__for_len"), TY_USIZE, false, false, span);
        let cur_idx_lid = self.alloc_local(String::from("__for_i"), TY_USIZE, false, false, span);

        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        self.push_scope();
        let hpat = self.check_pat(pat, elem_ty)?;
        let hb = self.check_block_inner(body, Some(TY_UNIT))?;
        self.pop_scope();
        self.loops.pop();

        let elem_raw_ty = if is_ref_elem {
            self.sema.types.deref_inner(elem_ty).unwrap_or(elem_ty)
        } else {
            elem_ty
        };
        let indexed = HirExpr {
            kind: HirExprKind::Index {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Local(seq_lid),
                    ty: iter_ty,
                    span,
                }),
                index: Box::new(HirExpr {
                    kind: HirExprKind::Local(cur_idx_lid),
                    ty: TY_USIZE,
                    span,
                }),
            },
            ty: elem_raw_ty,
            span,
        };
        let bound_val = if is_ref_elem {
            let is_mut = matches!(
                self.sema.types.get(elem_ty),
                TypeKind::Ref { mutable: true, .. }
            );
            HirExpr {
                kind: HirExprKind::Unary {
                    op: if is_mut {
                        UnaryOp::AddrOfMut
                    } else {
                        UnaryOp::AddrOf
                    },
                    expr: Box::new(indexed),
                },
                ty: elem_ty,
                span,
            }
        } else {
            indexed
        };

        let mut loop_stmts = vec![
            HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Ge,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(idx_lid),
                                    ty: TY_USIZE,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(len_lid),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                        then_blk: Box::new(HirBlock {
                            stmts: vec![HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::Break {
                                        label_id: lid,
                                        value: None,
                                    },
                                    ty: TY_NEVER,
                                    span,
                                },
                                span,
                            }],
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        }),
                        else_expr: None,
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            },
            HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: cur_idx_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                }),
                init: Some(Box::new(HirExpr {
                    kind: HirExprKind::Local(idx_lid),
                    ty: TY_USIZE,
                    span,
                })),
                span,
            },
            HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::CompoundAssign {
                        op: BinOpKind::Add,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(idx_lid),
                            ty: TY_USIZE,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::IntLit(1),
                            ty: TY_USIZE,
                            span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            },
            HirStmt::Let {
                pat: Box::new(hpat),
                init: Some(Box::new(bound_val)),
                span,
            },
        ];
        loop_stmts.extend(hb.stmts);
        if let Some(t) = hb.tail {
            loop_stmts.push(HirStmt::Expr {
                span: t.span,
                expr: *t,
            });
        }

        let outer_stmts = vec![
            HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: seq_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: iter_ty,
                    span,
                }),
                init: Some(Box::new(hiter)),
                span,
            },
            HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: len_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                }),
                init: Some(Box::new(len_expr)),
                span,
            },
            HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: idx_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                }),
                init: Some(Box::new(HirExpr {
                    kind: HirExprKind::IntLit(0),
                    ty: TY_USIZE,
                    span,
                })),
                span,
            },
            HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Loop {
                        label_id: lid,
                        body: Box::new(HirBlock {
                            stmts: loop_stmts,
                            tail: None,
                            ty: TY_UNIT,
                            span: body.span,
                        }),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            },
        ];

        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: outer_stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                }),
            },
            ty: TY_UNIT,
            span,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_range_for_loop(
        &mut self,
        label: Option<String>,
        pat: &Pat,
        hlo: HirExpr,
        hhi: Option<HirExpr>,
        ity: TypeId,
        inclusive: bool,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let lid = self.sema.fresh_label_id();
        let cur_lid = self.alloc_local(String::from("__for_cur"), ity, true, false, span);
        let end_lid = hhi
            .as_ref()
            .map(|_| self.alloc_local(String::from("__for_end"), ity, false, false, span));
        let done_lid = if hhi.is_some() && inclusive {
            Some(self.alloc_local(String::from("__for_done"), TY_BOOL, true, false, span))
        } else {
            None
        };

        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        self.push_scope();
        let hpat = self.check_pat(pat, ity)?;
        let hb = self.check_block_inner(body, Some(TY_UNIT))?;
        self.pop_scope();
        self.loops.pop();

        let val_lid = self.alloc_local(String::from("__for_val"), ity, false, false, span);
        let mut loop_stmts = Vec::new();
        if let Some(elid) = end_lid {
            let cond_done = if let Some(dlid) = done_lid {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::LogOr,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(dlid),
                            ty: TY_BOOL,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Gt,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(cur_lid),
                                    ty: ity,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(elid),
                                    ty: ity,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                    },
                    ty: TY_BOOL,
                    span,
                }
            } else {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Ge,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(cur_lid),
                            ty: ity,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(elid),
                            ty: ity,
                            span,
                        }),
                    },
                    ty: TY_BOOL,
                    span,
                }
            };
            loop_stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond_done),
                        then_blk: Box::new(HirBlock {
                            stmts: vec![HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::Break {
                                        label_id: lid,
                                        value: None,
                                    },
                                    ty: TY_NEVER,
                                    span,
                                },
                                span,
                            }],
                            tail: None,
                            ty: TY_NEVER,
                            span,
                        }),
                        else_expr: None,
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        }
        loop_stmts.push(HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: val_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ity,
                span,
            }),
            init: Some(Box::new(HirExpr {
                kind: HirExprKind::Local(cur_lid),
                ty: ity,
                span,
            })),
            span,
        });

        let inc_cur = HirExpr {
            kind: HirExprKind::Assign {
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Local(cur_lid),
                    ty: ity,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::BuiltinInt {
                        op: BuiltinIntOp::WrappingAdd,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Local(cur_lid),
                            ty: ity,
                            span,
                        }),
                        rhs: Some(Box::new(HirExpr {
                            kind: HirExprKind::IntLit(1),
                            ty: ity,
                            span,
                        })),
                    },
                    ty: ity,
                    span,
                }),
            },
            ty: TY_UNIT,
            span,
        };
        if let (Some(elid), Some(dlid)) = (end_lid, done_lid) {
            loop_stmts.push(HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Eq,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(cur_lid),
                                    ty: ity,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(elid),
                                    ty: ity,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                        then_blk: Box::new(HirBlock {
                            stmts: vec![HirStmt::Expr {
                                expr: HirExpr {
                                    kind: HirExprKind::Assign {
                                        lhs: Box::new(HirExpr {
                                            kind: HirExprKind::Local(dlid),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::BoolLit(true),
                                            ty: TY_BOOL,
                                            span,
                                        }),
                                    },
                                    ty: TY_UNIT,
                                    span,
                                },
                                span,
                            }],
                            tail: None,
                            ty: TY_UNIT,
                            span,
                        }),
                        else_expr: Some(Box::new(inc_cur)),
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        } else {
            loop_stmts.push(HirStmt::Expr {
                expr: inc_cur,
                span,
            });
        }

        loop_stmts.push(HirStmt::Let {
            pat: Box::new(hpat),
            init: Some(Box::new(HirExpr {
                kind: HirExprKind::Local(val_lid),
                ty: ity,
                span,
            })),
            span,
        });
        loop_stmts.extend(hb.stmts);
        if let Some(t) = hb.tail {
            loop_stmts.push(HirStmt::Expr {
                span: t.span,
                expr: *t,
            });
        }

        let mut outer_stmts = vec![HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: cur_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ity,
                span,
            }),
            init: Some(Box::new(hlo)),
            span,
        }];
        if let (Some(elid), Some(hhi_e)) = (end_lid, hhi) {
            outer_stmts.push(HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: elid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: ity,
                    span,
                }),
                init: Some(Box::new(hhi_e)),
                span,
            });
        }
        if let Some(dlid) = done_lid {
            outer_stmts.push(HirStmt::Let {
                pat: Box::new(HirPat {
                    kind: HirPatKind::Binding {
                        local: dlid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_BOOL,
                    span,
                }),
                init: Some(Box::new(HirExpr {
                    kind: HirExprKind::BoolLit(false),
                    ty: TY_BOOL,
                    span,
                })),
                span,
            });
        }
        outer_stmts.push(HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Loop {
                    label_id: lid,
                    body: Box::new(HirBlock {
                        stmts: loop_stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span: body.span,
                    }),
                },
                ty: TY_UNIT,
                span,
            },
            span,
        });
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: outer_stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                }),
            },
            ty: TY_UNIT,
            span,
        })
    }

    fn check_iterator_for_loop(
        &mut self,
        label: Option<String>,
        lid: u32,
        pat: &Pat,
        hiter: HirExpr,
        body: &Block,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let orig_ty = hiter.ty;
        let iter_tid = self.sema.core_trait_id("iter", "Iterator");
        let into_iter_tid = self.sema.core_trait_id("iter", "IntoIterator");
        let (iter_init, iter_lid, next_call) = {
            let probe_lid =
                self.alloc_local(String::from("__for_iter"), orig_ty, true, false, span);
            let probe_recv = HirExpr {
                kind: HirExprKind::Local(probe_lid),
                ty: orig_ty,
                span,
            };
            let direct_next = if let Some(itid) = iter_tid {
                self.call_iterator_trait_method(probe_recv.clone(), span, itid, "next", span)
            } else {
                None
            };
            if let Some(Ok(nc)) = direct_next {
                (hiter, probe_lid, nc)
            } else {
                let into_res = if let Some(iitid) = into_iter_tid {
                    self.call_iterator_trait_method(hiter.clone(), span, iitid, "into_iter", span)
                } else {
                    None
                };
                let into_it_opt = match into_res {
                    Some(Ok(v)) => Some(v),
                    _ => self
                        .check_method_call_on_hir(hiter, span, "into_iter", &[], &[], None, span, 0)
                        .ok(),
                };
                if let Some(into_it) = into_it_opt {
                    let it_ty = into_it.ty;
                    let it_lid =
                        self.alloc_local(String::from("__for_iter"), it_ty, true, false, span);
                    let it_recv = HirExpr {
                        kind: HirExprKind::Local(it_lid),
                        ty: it_ty,
                        span,
                    };
                    let nc_res = iter_tid
                        .and_then(|itid| {
                            self.call_iterator_trait_method(
                                it_recv.clone(),
                                span,
                                itid,
                                "next",
                                span,
                            )
                        })
                        .unwrap_or_else(|| {
                            self.check_method_call_on_hir(
                                it_recv,
                                span,
                                "next",
                                &[],
                                &[],
                                None,
                                span,
                                0,
                            )
                        });
                    let nc = nc_res.map_err(|_| {
                        RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "cannot iterate over `{}` in `for` loop",
                                self.sema.types.type_name(orig_ty)
                            ),
                        )
                    })?;
                    (into_it, it_lid, nc)
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "cannot iterate over `{}` in `for` loop",
                            self.sema.types.type_name(orig_ty)
                        ),
                    ));
                }
            }
        };

        let iter_ty = iter_init.ty;
        let opt_ty = next_call.ty;
        let (some_idx, some_disc, item_ty) = match self.sema.types.get(opt_ty) {
            TypeKind::Enum(et) => {
                let Some((si, sv)) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "iterator `next` must return `Option`, found `{}`",
                            self.sema.types.type_name(opt_ty)
                        ),
                    ));
                };
                (si, sv.discriminant, sv.fields[0].ty)
            }
            _ => {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "iterator `next` must return `Option`, found `{}`",
                        self.sema.types.type_name(opt_ty)
                    ),
                ));
            }
        };

        self.loops.push(LoopCtx {
            label,
            label_id: lid,
            is_block: false,
            break_ty: Some(TY_UNIT),
        });
        self.push_scope();
        let hpat = self.check_pat(pat, item_ty)?;
        let hb = self.check_block_inner(body, Some(TY_UNIT))?;
        self.pop_scope();
        self.loops.pop();

        let match_stmt = HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Match(Box::new(HirMatch {
                    drop_before_else: false,
                    scrutinee: Box::new(next_call),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                    variant_idx: some_idx,
                                    discriminant: some_disc,
                                    fields: vec![(0, hpat)],
                                })),
                                ty: opt_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(hb),
                                },
                                ty: TY_UNIT,
                                span: body.span,
                            },
                            span: body.span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::Wildcard,
                                ty: opt_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Break {
                                    label_id: lid,
                                    value: None,
                                },
                                ty: TY_NEVER,
                                span,
                            },
                            span,
                        },
                    ],
                })),
                ty: TY_UNIT,
                span,
            },
            span,
        };
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: iter_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: iter_ty,
                                span,
                            }),
                            init: Some(Box::new(iter_init)),
                            span,
                        },
                        HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Loop {
                                    label_id: lid,
                                    body: Box::new(HirBlock {
                                        stmts: vec![match_stmt],
                                        tail: None,
                                        ty: TY_UNIT,
                                        span: body.span,
                                    }),
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        },
                    ],
                    tail: None,
                    ty: TY_UNIT,
                    span,
                }),
            },
            ty: TY_UNIT,
            span,
        })
    }
}
