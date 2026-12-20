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
                PatKind::Slice {
                    prefix,
                    rest: None,
                    suffix,
                } if !prefix.is_empty() || !suffix.is_empty() => {
                    Some((prefix.len() + suffix.len()) as u128)
                }
                _ => None,
            };
            fn inject_array_windows_n(e: &Expr, n: u128) -> Option<Expr> {
                if let ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = &e.kind
                {
                    if method == "array_windows" && ty_args.is_empty() && args.is_empty() {
                        return Some(Expr {
                            kind: ExprKind::MethodCall {
                                receiver: receiver.clone(),
                                method: method.clone(),
                                ty_args: vec![GenericArg::Const(Expr {
                                    kind: ExprKind::IntLit {
                                        value: n,
                                        suffix: None,
                                    },
                                    span: e.span,
                                })],
                                args: Vec::new(),
                            },
                            span: e.span,
                        });
                    }
                    if matches!(
                        method.as_str(),
                        "rev" | "copied" | "cloned" | "skip" | "take" | "step_by"
                    ) && let Some(new_recv) = inject_array_windows_n(receiver, n)
                    {
                        return Some(Expr {
                            kind: ExprKind::MethodCall {
                                receiver: Box::new(new_recv),
                                method: method.clone(),
                                ty_args: ty_args.clone(),
                                args: args.clone(),
                            },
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
                let (hlo, hhi, ity) =
                    if super::is_untyped_int_expr(lo_ast) && !super::is_untyped_int_expr(hi_ast) {
                        let hhi = self.check_expr(hi_ast, None)?;
                        let ity = hhi.ty;
                        let hlo = self.check_expr(lo_ast, Some(ity))?;
                        let hlo = self.coerce_expr(hlo, ity)?;
                        (hlo, hhi, ity)
                    } else if super::is_untyped_int_expr(lo_ast)
                        && super::is_untyped_int_expr(hi_ast)
                        && let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pat.kind
                        && let Some(ht) = self
                            .infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)
                            .filter(|&t| self.sema.types.is_int(t))
                    {
                        let hlo = self.check_expr(lo_ast, Some(ht))?;
                        let hhi = self.check_expr(hi_ast, Some(ht))?;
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
            while let ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } = &cur.kind
                && ty_args.is_empty()
                && args.is_empty()
                && matches!(method.as_str(), "iter" | "into_iter" | "copied" | "cloned")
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
            let PatKind::Tuple {
                elems: ps,
                rest_pos: None,
            } = &pat.kind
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
                                    && let ExprKind::IfLet {
                                        pat: ilp,
                                        scrutinee: ile,
                                        then_blk,
                                        ..
                                    } = &se.kind
                                    && super::ast_util::is_var_path(ile, pn)
                                    && let PatKind::TupleStruct {
                                        path, elems: pe, ..
                                    } = &ilp.kind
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
        } else if let ExprKind::MethodCall {
            receiver: tup_recv,
            method: tup_m,
            ty_args: tup_targs,
            args: tup_args,
        } = &iter.kind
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
        } else if let ExprKind::MethodCall {
            receiver: enum_recv,
            method: enum_m,
            ty_args: enum_targs,
            args: enum_args,
        } = &iter.kind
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
                ExprKind::MethodCall {
                    receiver: rng,
                    method: mm,
                    ty_args: mta,
                    args: margs,
                } if matches!(mm.as_str(), "rev" | "step_by")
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
        } else if let ExprKind::MethodCall {
            receiver: enum_recv,
            method: enum_m,
            ty_args: enum_targs,
            args: enum_args,
        } = &iter.kind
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
                while let ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = &cur.kind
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
        } else if let ExprKind::MethodCall {
            receiver: enum_recv,
            method: enum_m,
            ty_args: enum_targs,
            args: enum_args,
        } = &iter.kind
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
                while let ExprKind::MethodCall {
                    receiver,
                    method,
                    ty_args,
                    args,
                } = &cur.kind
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
            while let ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } = &cur.kind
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
        } else if let ExprKind::MethodCall {
            receiver: rng,
            method,
            ty_args,
            args,
        } = &iter.kind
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
        } else if let ExprKind::MethodCall {
            receiver: zip_recv,
            method: zip_m,
            ty_args: zip_ta,
            args: zip_args,
        } = &iter.kind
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
            let hrecv = if let ExprKind::MethodCall {
                receiver: arr_e,
                method: arr_m,
                ty_args: arr_ta,
                args: arr_args,
            } = &zip_recv.kind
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
                        ExprKind::Path { segs, parent_ty_args, ty_args }
                            if parent_ty_args.is_empty()
                                && ty_args.is_empty()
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
                                    kind: ExprKind::MethodCall { method, args, .. },
                                    ..
                                },
                            ..
                        } if method == "push" && args.len() == 1 => Some(&args[0]),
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
        } else if let ExprKind::MethodCall {
            receiver,
            method,
            ty_args,
            args,
        } = &iter.kind
            && method == "array_windows"
            && ty_args.is_empty()
            && args.is_empty()
            && let Some(win_n) = {
                let mut cur_pat = pat;
                while let PatKind::Ref { inner, .. } = &cur_pat.kind {
                    cur_pat = inner;
                }
                match &cur_pat.kind {
                    PatKind::Slice {
                        prefix,
                        rest: None,
                        suffix,
                    } if !prefix.is_empty() || !suffix.is_empty() => {
                        Some(prefix.len() + suffix.len())
                    }
                    _ => None,
                }
            }
        {
            let synth_args = vec![GenericArg::Const(Expr {
                kind: ExprKind::IntLit {
                    value: win_n as u128,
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
                    ExprKind::MethodCall {
                        receiver,
                        method,
                        ty_args,
                        args,
                        ..
                    } => {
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
                    block: HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: rng_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: iter_ty,
                                    span,
                                },
                                init: Some(hiter),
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
                    },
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
                    kind: HirExprKind::Match {
                        drop_before_else: false,
                        scrutinee: Box::new(pop_call),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: some_idx,
                                        discriminant: some_disc,
                                        fields: vec![(0, hpat)],
                                    },
                                    ty: opt_ty,
                                    span,
                                },
                                guard: None,
                                body: HirExpr {
                                    kind: HirExprKind::Block {
                                        label_id: None,
                                        block: hb,
                                    },
                                    ty: TY_UNIT,
                                    span: body.span,
                                },
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: none_idx,
                                        discriminant: none_disc,
                                        fields: Vec::new(),
                                    },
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
                    },
                    ty: TY_UNIT,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: v_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: iter_ty,
                                        span,
                                    },
                                    init: Some(hiter),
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
                                            body: HirBlock {
                                                stmts: vec![HirStmt::Expr {
                                                    expr: match_e,
                                                    span,
                                                }],
                                                tail: None,
                                                ty: TY_UNIT,
                                                span: body.span,
                                            },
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
                        },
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
                    block: HirBlock {
                        stmts: vec![
                            HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: v_lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: iter_ty,
                                    span,
                                },
                                init: Some(hiter),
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
                    },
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
                        then_blk: HirBlock {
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
                        },
                        else_expr: None,
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            },
            HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: cur_idx_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                },
                init: Some(HirExpr {
                    kind: HirExprKind::Local(idx_lid),
                    ty: TY_USIZE,
                    span,
                }),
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
                pat: hpat,
                init: Some(bound_val),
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
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: seq_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: iter_ty,
                    span,
                },
                init: Some(hiter),
                span,
            },
            HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: len_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                },
                init: Some(len_expr),
                span,
            },
            HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: idx_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_USIZE,
                    span,
                },
                init: Some(HirExpr {
                    kind: HirExprKind::IntLit(0),
                    ty: TY_USIZE,
                    span,
                }),
                span,
            },
            HirStmt::Expr {
                expr: HirExpr {
                    kind: HirExprKind::Loop {
                        label_id: lid,
                        body: HirBlock {
                            stmts: loop_stmts,
                            tail: None,
                            ty: TY_UNIT,
                            span: body.span,
                        },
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
                block: HirBlock {
                    stmts: outer_stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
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
                        then_blk: HirBlock {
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
                        },
                        else_expr: None,
                    },
                    ty: TY_UNIT,
                    span,
                },
                span,
            });
        }
        loop_stmts.push(HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: val_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ity,
                span,
            },
            init: Some(HirExpr {
                kind: HirExprKind::Local(cur_lid),
                ty: ity,
                span,
            }),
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
                        then_blk: HirBlock {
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
                        },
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
            pat: hpat,
            init: Some(HirExpr {
                kind: HirExprKind::Local(val_lid),
                ty: ity,
                span,
            }),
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
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: cur_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ity,
                span,
            },
            init: Some(hlo),
            span,
        }];
        if let (Some(elid), Some(hhi_e)) = (end_lid, hhi) {
            outer_stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: elid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: ity,
                    span,
                },
                init: Some(hhi_e),
                span,
            });
        }
        if let Some(dlid) = done_lid {
            outer_stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: dlid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: TY_BOOL,
                    span,
                },
                init: Some(HirExpr {
                    kind: HirExprKind::BoolLit(false),
                    ty: TY_BOOL,
                    span,
                }),
                span,
            });
        }
        outer_stmts.push(HirStmt::Expr {
            expr: HirExpr {
                kind: HirExprKind::Loop {
                    label_id: lid,
                    body: HirBlock {
                        stmts: loop_stmts,
                        tail: None,
                        ty: TY_UNIT,
                        span: body.span,
                    },
                },
                ty: TY_UNIT,
                span,
            },
            span,
        });
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: outer_stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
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
                kind: HirExprKind::Match {
                    drop_before_else: false,
                    scrutinee: Box::new(next_call),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: some_idx,
                                    discriminant: some_disc,
                                    fields: vec![(0, hpat)],
                                },
                                ty: opt_ty,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: hb,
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
                },
                ty: TY_UNIT,
                span,
            },
            span,
        };
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: iter_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: iter_ty,
                                span,
                            },
                            init: Some(iter_init),
                            span,
                        },
                        HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::Loop {
                                    label_id: lid,
                                    body: HirBlock {
                                        stmts: vec![match_stmt],
                                        tail: None,
                                        ty: TY_UNIT,
                                        span: body.span,
                                    },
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
                },
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn check_try_block(
        &mut self,
        ty_ann: Option<&TypeExpr>,
        body: &Block,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let ann_ty = match ty_ann {
            Some(te) if !super::ast_util::type_expr_has_infer(te) => {
                Some(self.sema.resolve_type(te, self.mod_id, self.self_ty)?)
            }
            _ => None,
        };
        let eff_expected = ann_ty.or(expected);
        let lbl = self.sema.fresh_label_id();
        let saved_try_lbl = self.try_block_label.replace(lbl);
        let saved_outer = self.outer_fn_ret_ty;
        if self.outer_fn_ret_ty.is_none() {
            self.outer_fn_ret_ty = Some((self.is_inferring_ret, self.ret_ty));
        }
        let saved_ret_ty = self.ret_ty;
        let saved_is_inf = self.is_inferring_ret;
        let saved_inferred_ret = self.inferred_ret;
        let saved_prov_try = self.provisional_try_ret;

        let extract_ok_inner = |sema: &crate::rust::sema::Sema, ty: TypeId| -> Option<TypeId> {
            if let TypeKind::Enum(et) = sema.types.get(ty) {
                et.variants
                    .iter()
                    .find(|v| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
                    .map(|v| v.fields[0].ty)
            } else {
                None
            }
        };

        let run_res = (|| -> Result<(HirBlock, TypeId), RustError> {
            if let Some(exp_ty) = eff_expected {
                self.ret_ty = exp_ty;
                self.is_inferring_ret = false;
                self.inferred_ret = None;
                self.provisional_try_ret = None;
                let ok_exp = extract_ok_inner(self.sema, exp_ty);
                let hblk = self.check_block(body, ok_exp)?;
                Ok((hblk, exp_ty))
            } else {
                self.ret_ty = TY_UNIT;
                self.is_inferring_ret = true;
                self.inferred_ret = None;
                self.provisional_try_ret = None;
                let locals_snap = self.locals.len();
                let wl_snap = self.sema.mono_worklist.len();
                let uninit_snap = self.uninit_locals.clone();
                let hblk = self.check_block(body, None)?;
                let prov = self.provisional_try_ret.or(self.inferred_ret);
                let body_ty = if hblk.ty == TY_NEVER {
                    prov.and_then(|pt| extract_ok_inner(self.sema, pt))
                        .unwrap_or(TY_UNIT)
                } else {
                    hblk.ty
                };
                let final_ty = if let Some(pt) = prov
                    && let TypeKind::Enum(et) = self.sema.types.get(pt).clone()
                {
                    if let Some(err_v) = et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && let Some(rgid) = self.sema.core_result_gid()
                    {
                        self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(body_ty), MonoArg::Type(err_v.fields[0].ty)],
                            span,
                        )?
                    } else if et.variants.iter().any(|v| v.name == "None")
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(body_ty)],
                            span,
                        )?
                    } else {
                        pt
                    }
                } else if let Some(ogid) = self.sema.core_option_gid() {
                    self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(body_ty)],
                        span,
                    )?
                } else {
                    body_ty
                };
                if prov.is_some_and(|pt| pt != final_ty) {
                    self.locals.truncate(locals_snap);
                    self.sema.discard_mono_worklist_from(wl_snap);
                    self.uninit_locals = uninit_snap;
                    self.ret_ty = final_ty;
                    self.is_inferring_ret = false;
                    self.inferred_ret = None;
                    self.provisional_try_ret = None;
                    let ok_exp = extract_ok_inner(self.sema, final_ty);
                    let hblk2 = self.check_block(body, ok_exp)?;
                    self.sema
                        .resurrect_discarded_fns_in_block(&hblk2.stmts, hblk2.tail.as_deref());
                    Ok((hblk2, final_ty))
                } else {
                    Ok((hblk, final_ty))
                }
            }
        })();

        self.try_block_label = saved_try_lbl;
        self.outer_fn_ret_ty = saved_outer;
        self.ret_ty = saved_ret_ty;
        self.is_inferring_ret = saved_is_inf;
        self.inferred_ret = saved_inferred_ret;
        self.provisional_try_ret = saved_prov_try;

        let (mut hblk, out_ty) = run_res?;
        if hblk.ty != TY_NEVER
            && let TypeKind::Enum(et) = self.sema.types.get(out_ty).clone()
            && let Some((ok_idx, ok_v)) = et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| matches!(v.name.as_str(), "Ok" | "Some") && v.fields.len() == 1)
        {
            let tail_expr = hblk.tail.take().map(|b| *b).unwrap_or(HirExpr {
                kind: HirExprKind::Unit,
                ty: TY_UNIT,
                span,
            });
            let coerced = self.coerce_expr(tail_expr, ok_v.fields[0].ty)?;
            hblk.tail = Some(Box::new(HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: ok_idx,
                    discriminant: ok_v.discriminant,
                    fields: vec![(0, coerced)],
                },
                ty: out_ty,
                span,
            }));
        }
        hblk.ty = out_ty;
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: Some(lbl),
                block: hblk,
            },
            ty: out_ty,
            span,
        })
    }

    pub(super) fn check_try_expr(
        &mut self,
        inner: &Expr,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let skip_err_hint = matches!(
            &inner.kind,
            ExprKind::MethodCall { method, ty_args, .. }
                if matches!(
                    method.as_str(),
                    "map_err"
                        | "or"
                        | "or_else"
                        | "ok_or"
                        | "ok_or_else"
                        | "context"
                        | "with_context"
                        | "or_raise"
                        | "or_error"
                        | "optional"
                        | "ok"
                )
                || (matches!(method.as_str(), "collect" | "try_collect")
                    && !ty_args.is_empty()
                    && ty_args.iter().any(|ga| {
                        matches!(
                            ga,
                            GenericArg::Type(te) if super::ast_util::type_expr_has_infer(te)
                        )
                    }))
                || (method == "transpose"
                    && matches!(
                        &inner.kind,
                        ExprKind::MethodCall { receiver, .. }
                            if matches!(
                                &receiver.kind,
                                ExprKind::MethodCall { method: rm, .. }
                                    if matches!(rm.as_str(), "map" | "then")
                            )
                    ))
        ) || matches!(
            &inner.kind,
            ExprKind::Field {
                base,
                field: FieldName::Named(fnm),
            } if fnm == "await"
                && matches!(
                    &base.kind,
                    ExprKind::Call { callee, .. }
                        if matches!(
                            &callee.kind,
                            ExprKind::Path { segs, .. }
                                if segs.last().map(String::as_str) == Some("poll_fn")
                        )
                )
        ) || matches!(&inner.kind, ExprKind::Loop { body, .. } if {
            fn expr_has_err_break(e: &Expr) -> bool {
                match &e.kind {
                    ExprKind::Break { value: Some(v), .. } => matches!(
                        &v.kind,
                        ExprKind::Call { callee, args } if args.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, parent_ty_args, ty_args }
                                    if parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && segs.last().map(String::as_str) == Some("Err")
                            )
                    ),
                    ExprKind::Block { block, .. } => blk_has_err_break(block),
                    ExprKind::If { then_blk, else_expr, .. }
                    | ExprKind::IfLet { then_blk, else_expr, .. } => {
                        blk_has_err_break(then_blk)
                            || else_expr.as_deref().is_some_and(expr_has_err_break)
                    }
                    ExprKind::Match { arms, .. } => {
                        arms.iter().any(|a| expr_has_err_break(&a.body))
                    }
                    _ => false,
                }
            }
            fn blk_has_err_break(b: &Block) -> bool {
                b.stmts.iter().any(|s| match &s.kind {
                    StmtKind::Expr { expr, .. } => expr_has_err_break(expr),
                    StmtKind::Let { init, else_blk, .. } => {
                        init.as_ref().is_some_and(expr_has_err_break)
                            || else_blk.as_ref().is_some_and(blk_has_err_break)
                    }
                    StmtKind::Item(_) => false,
                }) || b.tail.as_deref().is_some_and(expr_has_err_break)
            }
            blk_has_err_break(body)
        }) || matches!(
            &inner.kind,
            ExprKind::Match { arms, .. }
                if (arms.len() == 2
                    && matches!(
                        &arms[0].body.kind,
                        ExprKind::Path { segs, .. }
                            if segs.len() == 1 && segs[0] == "__ready_val"
                    ))
                    || arms.iter().any(|a| {
                        matches!(
                            &a.body.kind,
                            ExprKind::Call { callee, args }
                                if args.len() == 1
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && segs.last().map(String::as_str) == Some("Err")
                                    )
                                    && matches!(
                                        &args[0].kind,
                                        ExprKind::Path { segs, parent_ty_args, ty_args }
                                            if segs.len() == 1
                                                && parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                    )
                        )
                    })
        );
        let prev_try_ok = self.try_ok_hint;
        let prev_try_err = self.try_err_hint;
        let saved_try_csig = self.expected_closure_sig.clone();
        let mut set_try_csig = false;
        let inner_exp = if skip_err_hint {
            self.try_ok_hint = expected;
            // For `.map_err(Spanned::from)?` / `.map_err(From::from)?` / `.map_err(Into::into)?`,
            // pass the enclosing function's `Err` type as the expected closure return type so
            // generic `From::from` doesn't pick the identity `From<T> for T` impl.
            if let ExprKind::MethodCall { method, args, .. } = &inner.kind
                && matches!(method.as_str(), "map_err" | "ok_or_else" | "ok_or")
                && args.len() == 1
                && let Some(enclosing_err_ty) = {
                    let extract_err = |ty: TypeId| -> Option<TypeId> {
                        let TypeKind::Enum(et) = self.sema.types.get(ty) else {
                            return None;
                        };
                        et.variants
                            .iter()
                            .find(|v| v.name == "Err" && v.fields.len() == 1)
                            .map(|v| v.fields[0].ty)
                    };
                    extract_err(self.ret_ty)
                        .or_else(|| {
                            let TypeKind::Enum(et) = self.sema.types.get(self.ret_ty) else {
                                return None;
                            };
                            let ready_ty = et
                                .variants
                                .iter()
                                .find(|v| v.name == "Ready" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty)?;
                            extract_err(ready_ty).or_else(|| {
                                let TypeKind::Enum(opt_et) = self.sema.types.get(ready_ty) else {
                                    return None;
                                };
                                let some_ty = opt_et
                                    .variants
                                    .iter()
                                    .find(|v| v.name == "Some" && v.fields.len() == 1)
                                    .map(|v| v.fields[0].ty)?;
                                extract_err(some_ty)
                            })
                        })
                        .or(self.provisional_result_err)
                }
            {
                if method != "ok_or"
                    || self
                        .quick_infer_expr_ty(&args[0])
                        .is_none_or(|at| at == enclosing_err_ty)
                {
                    self.try_err_hint = Some(enclosing_err_ty);
                }
                let needs_err_ret_hint = method != "ok_or"
                    && match &args[0].kind {
                        ExprKind::Path {
                            segs,
                            parent_ty_args,
                            ty_args,
                        } => {
                            parent_ty_args.is_empty()
                                && ty_args.is_empty()
                                && (matches!(
                                    segs.last().map(String::as_str),
                                    Some("from" | "into")
                                ) || (segs.len() >= 2
                                    && self
                                        .sema
                                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                                        .is_some()))
                        }
                        ExprKind::Closure { body, .. } => {
                            let mut tail = body.as_ref();
                            while let ExprKind::Block { block, .. } = &tail.kind {
                                if let Some(t) = block.tail.as_deref() {
                                    tail = t;
                                } else {
                                    break;
                                }
                            }
                            match &tail.kind {
                                ExprKind::MethodCall {
                                    method: tm,
                                    ty_args: tta,
                                    args: ta,
                                    ..
                                } => {
                                    (tm == "into" && tta.is_empty() && ta.is_empty())
                                        || self.expr_has_unbound_generic_ret(tail)
                                        || ta.iter().any(|a| {
                                            matches!(
                                                &a.kind,
                                                ExprKind::Closure { body: cb, .. }
                                                    if self.expr_has_unbound_generic_ret(cb)
                                            )
                                        })
                                }
                                ExprKind::Call { callee, args } => {
                                    let is_concrete_other_ret = matches!(
                                        &callee.kind,
                                        ExprKind::Path {
                                            segs,
                                            parent_ty_args,
                                            ty_args,
                                        } if parent_ty_args.is_empty()
                                            && ty_args.is_empty()
                                            && (self
                                                .sema
                                                .resolve_enum_variant_path(
                                                    segs,
                                                    self.mod_id,
                                                    self.self_ty,
                                                )
                                                .is_some_and(|(et, _)| et != enclosing_err_ty)
                                                || self
                                                    .sema
                                                    .resolve_fn_path(
                                                        segs,
                                                        self.mod_id,
                                                        self.self_ty,
                                                    )
                                                    .is_some_and(|fid| {
                                                        self.sema.fn_sigs[fid.0 as usize].ret
                                                            != enclosing_err_ty
                                                    }))
                                    );
                                    (!is_concrete_other_ret
                                        && args
                                            .iter()
                                            .any(|a| self.expr_has_unbound_generic_ret(a)))
                                        || matches!(
                                            &callee.kind,
                                            ExprKind::Path {
                                                segs,
                                                parent_ty_args,
                                                ty_args,
                                            } if parent_ty_args.is_empty()
                                                && ty_args.is_empty()
                                                && ((matches!(
                                                    segs.last().map(String::as_str),
                                                    Some("from" | "into")
                                                ) && (segs.len() == 1
                                                    || matches!(
                                                        segs[segs.len() - 2].as_str(),
                                                        "From" | "Into"
                                                    )))
                                                    || (segs.len() >= 2
                                                        && self
                                                            .sema
                                                            .resolve_trait_path(
                                                                &segs[..segs.len() - 1],
                                                                self.mod_id,
                                                            )
                                                            .is_some())
                                                    || (self
                                                        .sema
                                                        .resolve_enum_variant_path(
                                                            segs,
                                                            self.mod_id,
                                                            self.self_ty,
                                                        )
                                                        .is_none()
                                                        && self
                                                            .sema
                                                            .resolve_generic_enum_variant_path(
                                                                segs,
                                                                self.mod_id,
                                                            )
                                                            .is_some_and(|(g, _)| {
                                                                let eg =
                                                                    self.unwrap_generic_type_alias(
                                                                        g,
                                                                    );
                                                                self.sema
                                                                    .mono_type_origin
                                                                    .get(&enclosing_err_ty)
                                                                    .is_some_and(|(tg, _)| {
                                                                        *tg == eg
                                                                    })
                                                            })))
                                        )
                                }
                                ExprKind::Tuple(es) => es.iter().any(|e| {
                                    super::ast_util::is_bare_none_path(e)
                                        || super::expr_needs_inference_hint(e)
                                }),
                                ExprKind::Path {
                                    segs,
                                    parent_ty_args,
                                    ty_args,
                                } => {
                                    parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && self
                                            .sema
                                            .resolve_enum_variant_path(
                                                segs,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                            .is_none()
                                        && self
                                            .sema
                                            .resolve_generic_enum_variant_path(segs, self.mod_id)
                                            .is_some_and(|(g, _)| {
                                                let eg = self.unwrap_generic_type_alias(g);
                                                self.sema
                                                    .mono_type_origin
                                                    .get(&enclosing_err_ty)
                                                    .is_some_and(|(tg, _)| *tg == eg)
                                            })
                                }
                                _ => false,
                            }
                        }
                        _ => false,
                    };
                if needs_err_ret_hint {
                    self.expected_closure_sig = Some((Vec::new(), Some(enclosing_err_ty)));
                    set_try_csig = true;
                } else if method != "ok_or"
                    && let ExprKind::Closure { body, .. } = &args[0].kind
                {
                    let mut tail = body.as_ref();
                    while let ExprKind::Block { block, .. } = &tail.kind {
                        if let Some(t) = block.tail.as_deref() {
                            tail = t;
                        } else {
                            break;
                        }
                    }
                    if let Some(src_err_ty) =
                        self.infer_generic_enum_from_target(tail, enclosing_err_ty)
                    {
                        self.expected_closure_sig = Some((Vec::new(), Some(src_err_ty)));
                        set_try_csig = true;
                    }
                }
            }
            None
        } else {
            if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                && let Some(err_v) = ret_et
                    .variants
                    .iter()
                    .find(|v| v.name == "Err" && v.fields.len() == 1)
            {
                self.try_err_hint = Some(err_v.fields[0].ty);
            }
            let mut err_inner = inner;
            while let ExprKind::Block { block, .. } = &err_inner.kind
                && block.stmts.is_empty()
                && let Some(t) = block.tail.as_deref()
            {
                err_inner = t;
            }
            let eff_expected = expected.or_else(|| {
                matches!(
                    &err_inner.kind,
                    ExprKind::Call { callee, args }
                        if args.len() == 1
                            && matches!(
                                &callee.kind,
                                ExprKind::Path { segs, .. }
                                    if segs.last().map(String::as_str) == Some("Err")
                            )
                )
                .then_some(TY_UNIT)
            });
            eff_expected.and_then(|ok_ty| {
                let mut ret_ty = self.ret_ty;
                if let TypeKind::Enum(poll_et) = self.sema.types.get(ret_ty).clone()
                    && poll_et.variants.iter().any(|v| v.name == "Pending")
                    && let Some(ready_v) = poll_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Ready" && v.fields.len() == 1)
                {
                    ret_ty = ready_v.fields[0].ty;
                }
                if let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() {
                    if let Some(err_v) = ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                        && !self
                            .sema
                            .box_inner_ty(err_v.fields[0].ty)
                            .is_some_and(|bi| {
                                matches!(self.sema.types.get(bi), TypeKind::DynTrait(_))
                            })
                        && let Some(res_gid) = self.sema.core_result_gid()
                    {
                        let err_ty_hint = if let ExprKind::Call { callee, args } = &err_inner.kind
                            && args.len() == 1
                            && let ExprKind::Path { segs, .. } = &callee.kind
                            && segs.last().map(String::as_str) == Some("Err")
                        {
                            self.quick_infer_expr_ty(&args[0])
                                .or_else(|| {
                                    self.infer_generic_enum_from_target(
                                        &args[0],
                                        err_v.fields[0].ty,
                                    )
                                })
                                .unwrap_or(err_v.fields[0].ty)
                        } else {
                            err_v.fields[0].ty
                        };
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty_hint)],
                                span,
                            )
                            .ok();
                    }
                    if ret_et
                        .variants
                        .iter()
                        .any(|v| v.name == "Some" && v.fields.len() == 1)
                        && let Some(opt_gid) = self.sema.core_option_gid()
                    {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                opt_gid,
                                vec![MonoArg::Type(ok_ty)],
                                span,
                            )
                            .ok();
                    }
                }
                if self.is_inferring_ret
                    && self.ret_ty == TY_UNIT
                    && !matches!(
                        &inner.kind,
                        ExprKind::Field {
                            field: FieldName::Named(fnm),
                            ..
                        } if fnm == "await"
                    )
                    && let Some(res_gid) = self.sema.core_result_gid()
                {
                    let err_ty_hint = if let ExprKind::Call { callee, args } = &err_inner.kind
                        && args.len() == 1
                        && let ExprKind::Path { segs, .. } = &callee.kind
                        && segs.last().map(String::as_str) == Some("Err")
                    {
                        self.quick_infer_expr_ty(&args[0])
                            .or(self.provisional_result_err)
                            .unwrap_or(TY_UNIT)
                    } else {
                        self.provisional_result_err.unwrap_or(TY_UNIT)
                    };
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty_hint)],
                            span,
                        )
                        .ok();
                }
                None
            })
        };
        if inner_exp.is_none() {
            let keep_prev_ok = self.nom_parser_ie.is_some()
                || matches!(
                    &inner.kind,
                    ExprKind::MethodCall { method, ty_args, .. }
                        if method == "parse_terminated" && ty_args.is_empty()
                )
                || (prev_try_ok.is_some()
                    && matches!(
                        &inner.kind,
                        ExprKind::MethodCall { method, args, .. }
                            if !matches!(
                                method.as_str(),
                                "or_raise"
                                    | "or_error"
                                    | "map_err"
                                    | "with_context"
                                    | "ok_or_else"
                            ) && args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                    ));
            self.try_ok_hint = expected.or_else(|| keep_prev_ok.then_some(prev_try_ok).flatten());
        } else {
            self.try_ok_hint = None;
        }
        let mut err_yeet_inner = inner;
        while let ExprKind::Block { block, .. } = &err_yeet_inner.kind
            && block.stmts.is_empty()
            && let Some(t) = block.tail.as_deref()
        {
            err_yeet_inner = t;
        }
        if let ExprKind::Call { callee, args } = &err_yeet_inner.kind
            && args.len() == 1
            && matches!(&args[0].kind, ExprKind::Tuple(es) if es.is_empty())
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && segs.len() == 5
            && segs[0].is_empty()
            && segs[1] == "core"
            && segs[2] == "result"
            && segs[3] == "Result"
        {
            let eff_ret_ty = if self.is_inferring_ret && self.ret_ty == TY_UNIT {
                self.provisional_try_ret.or(self.inferred_ret)
            } else {
                Some(self.ret_ty)
            };
            if let Some(rt) = eff_ret_ty
                && let TypeKind::Enum(ret_et) = self.sema.types.get(rt).clone()
                && let Some((r_none_idx, r_none_disc)) = ret_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "None" && v.fields.is_empty())
                    .map(|(i, v)| (i, v.discriminant))
            {
                let ret_val = HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: r_none_idx,
                        discriminant: r_none_disc,
                        fields: Vec::new(),
                    },
                    ty: rt,
                    span,
                };
                let early = if let Some(lbl) = self.try_block_label {
                    HirExpr {
                        kind: HirExprKind::Break {
                            label_id: lbl,
                            value: Some(Box::new(ret_val)),
                        },
                        ty: TY_NEVER,
                        span,
                    }
                } else {
                    HirExpr {
                        kind: HirExprKind::Return {
                            value: Some(Box::new(ret_val)),
                        },
                        ty: TY_NEVER,
                        span,
                    }
                };
                self.try_ok_hint = prev_try_ok;
                self.try_err_hint = prev_try_err;
                if set_try_csig {
                    self.expected_closure_sig = saved_try_csig;
                }
                return Ok(early);
            }
        }
        let inner_exp = if inner_exp.is_none()
            && super::ast_util::is_bare_none_path(inner)
            && let Some(ogid) = self.sema.core_option_gid()
            && let Ok(opt_unit) =
                self.sema
                    .instantiate_generic_type_mono(ogid, vec![MonoArg::Type(TY_UNIT)], span)
        {
            Some(opt_unit)
        } else if inner_exp.is_none()
            && let ExprKind::Call { callee, args } = &err_yeet_inner.kind
            && args.len() == 1
            && let ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } = &callee.kind
            && parent_ty_args.is_empty()
            && ty_args.is_empty()
            && segs.last().map(String::as_str) == Some("Err")
            && segs.len() == 5
            && segs[0].is_empty()
            && segs[1] == "core"
            && segs[2] == "result"
            && segs[3] == "Result"
            && let Some(rgid) = self.sema.core_result_gid()
            && let Some(infallible_ty) = self
                .sema
                .core_mod_id
                .and_then(|cm| self.sema.modules[cm].submodules.get("convert").copied())
                .and_then(|cvm| self.sema.modules[cvm].types.get("Infallible").copied())
            && let Some(err_ty) = self
                .quick_infer_expr_ty(&args[0])
                .or_else(|| self.check_expr(&args[0], None).ok().map(|h| h.ty))
            && let Ok(yeet_res_ty) = self.sema.instantiate_generic_type_mono(
                rgid,
                vec![MonoArg::Type(infallible_ty), MonoArg::Type(err_ty)],
                span,
            )
        {
            Some(yeet_res_ty)
        } else {
            inner_exp
        };
        let he_res = self.check_expr(inner, inner_exp);
        self.try_ok_hint = prev_try_ok;
        self.try_err_hint = prev_try_err;
        if set_try_csig {
            self.expected_closure_sig = saved_try_csig;
        }
        let he = he_res?;
        self.check_try_on_hir(he, span)
    }

    pub(super) fn check_try_on_hir(
        &mut self,
        he: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let ety = he.ty;
        let TypeKind::Enum(et) = self.sema.types.get(ety).clone() else {
            if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
                return Ok(desugared);
            }
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "the `?` operator can only be applied to `Result` or `Option`, found `{}`",
                    self.sema.types.type_name(ety)
                ),
            ));
        };
        let ok_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1);
        let err_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1);
        if let (Some((ok_idx, ok_info)), Some((err_idx, err_info))) = (ok_v, err_v) {
            let ok_ty = ok_info.fields[0].ty;
            let err_ty = err_info.fields[0].ty;
            let ret_ty =
                if self.is_inferring_ret && self.inferred_ret.is_none() && self.ret_ty == TY_UNIT {
                    let base_ret = if (self.provisional_result_ok.is_some()
                        || self.provisional_result_err.is_some())
                        && let Some(rgid) = self.sema.core_result_gid()
                        && let Ok(comb) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![
                                MonoArg::Type(self.provisional_result_ok.unwrap_or(ok_ty)),
                                MonoArg::Type(self.provisional_result_err.unwrap_or(err_ty)),
                            ],
                            span,
                        ) {
                        comb
                    } else {
                        ety
                    };
                    let want_poll = self.partial_rpit_ret.as_ref().is_some_and(|(_, te, _)| {
                    matches!(
                        &te.kind,
                        TypeExprKind::Path { segs, args }
                            if args.len() == 1 && segs.last().map(String::as_str) == Some("Poll")
                    )
                });
                    let eff_ret = if want_poll
                        && let Some(pgid) = self.sema.core_poll_gid()
                        && let Ok(pty) = self.sema.instantiate_generic_type_mono(
                            pgid,
                            vec![MonoArg::Type(base_ret)],
                            span,
                        ) {
                        pty
                    } else {
                        base_ret
                    };
                    if self.provisional_result_ok.is_some()
                        || self.provisional_result_err.is_some()
                        || want_poll
                    {
                        self.provisional_try_ret = Some(eff_ret);
                        eff_ret
                    } else {
                        self.provisional_try_ret.get_or_insert(eff_ret);
                        eff_ret
                    }
                } else {
                    self.inferred_ret.unwrap_or(self.ret_ty)
                };
            let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() else {
                if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
                    return Ok(desugared);
                }
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "the `?` operator can only be used in a function that returns `Result`, found `{}`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            // Support `?` on `Result` inside functions returning `Result<_, E>`,
            // `Poll<Result<_, E>>`, or `Poll<Option<Result<_, E>>>`.
            let (ret_err_ty, wrap_poll_opt) = if let Some((ret_err_idx, ret_err_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            {
                (
                    ret_err_info.fields[0].ty,
                    (None, None, ret_ty, ret_err_idx, ret_err_info.discriminant),
                )
            } else if let Some((ready_idx, ready_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "Ready" && v.fields.len() == 1)
            {
                let ready_ty = ready_info.fields[0].ty;
                let ready_disc = ready_info.discriminant;
                if let TypeKind::Enum(inner_et) = self.sema.types.get(ready_ty).clone()
                    && let Some((ei, ev)) = inner_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                {
                    (
                        ev.fields[0].ty,
                        (
                            Some((ready_idx, ready_disc)),
                            None,
                            ready_ty,
                            ei,
                            ev.discriminant,
                        ),
                    )
                } else if let TypeKind::Enum(opt_et) = self.sema.types.get(ready_ty).clone()
                    && let Some((si, sv)) = opt_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                    && let res_inner_ty = sv.fields[0].ty
                    && let TypeKind::Enum(res_et) = self.sema.types.get(res_inner_ty).clone()
                    && let Some((ei, ev)) = res_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                {
                    (
                        ev.fields[0].ty,
                        (
                            Some((ready_idx, ready_disc)),
                            Some((ready_ty, si, sv.discriminant)),
                            res_inner_ty,
                            ei,
                            ev.discriminant,
                        ),
                    )
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "return type `{}` has no `Err` variant for `?`",
                            self.sema.types.type_name(ret_ty)
                        ),
                    ));
                }
            } else {
                if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
                    return Ok(desugared);
                }
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "return type `{}` has no `Err` variant for `?`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let ok_lid = self.alloc_local(String::from("__try_ok"), ok_ty, false, false, span);
            let err_lid = self.alloc_local(String::from("__try_err"), err_ty, false, false, span);
            let err_local = HirExpr {
                kind: HirExprKind::Local(err_lid),
                ty: err_ty,
                span,
            };
            let err_val = if err_ty == ret_err_ty {
                err_local
            } else if let Some(converted) =
                self.try_emit_into_expr(&err_local, &err_local, Some(ret_err_ty), span)?
            {
                converted
            } else {
                self.coerce_expr(err_local, ret_err_ty)?
            };
            let (poll_wrap, opt_wrap, res_ty, ret_err_idx, ret_err_disc) = wrap_poll_opt;
            let mut ret_expr_val = HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: ret_err_idx,
                    discriminant: ret_err_disc,
                    fields: vec![(0, err_val)],
                },
                ty: res_ty,
                span,
            };
            if let Some((opt_ty, some_idx, some_disc)) = opt_wrap {
                ret_expr_val = HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: some_idx,
                        discriminant: some_disc,
                        fields: vec![(0, ret_expr_val)],
                    },
                    ty: opt_ty,
                    span,
                };
            }
            if let Some((ready_idx, ready_disc)) = poll_wrap {
                ret_expr_val = HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: ready_idx,
                        discriminant: ready_disc,
                        fields: vec![(0, ret_expr_val)],
                    },
                    ty: ret_ty,
                    span,
                };
            }
            let ret_err = HirExpr {
                kind: if let Some(lid) = self.try_block_label {
                    HirExprKind::Break {
                        label_id: lid,
                        value: Some(Box::new(ret_expr_val)),
                    }
                } else {
                    HirExprKind::Return {
                        value: Some(Box::new(ret_expr_val)),
                    }
                },
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match {
                    drop_before_else: false,
                    scrutinee: Box::new(he),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: ok_idx,
                                    discriminant: ok_info.discriminant,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: ok_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: ok_ty,
                                            span,
                                        },
                                    )],
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Local(ok_lid),
                                ty: ok_ty,
                                span,
                            },
                            span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: err_idx,
                                    discriminant: err_info.discriminant,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: err_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: err_ty,
                                            span,
                                        },
                                    )],
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: ret_err,
                            span,
                        },
                    ],
                },
                ty: ok_ty,
                span,
            });
        }

        let some_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Some" && v.fields.len() == 1);
        let none_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "None" && v.fields.is_empty());
        if let (Some((some_idx, some_info)), Some((none_idx, none_info))) = (some_v, none_v) {
            let some_ty = some_info.fields[0].ty;
            let ret_ty =
                if self.is_inferring_ret && self.inferred_ret.is_none() && self.ret_ty == TY_UNIT {
                    self.provisional_try_ret.get_or_insert(ety);
                    ety
                } else {
                    self.inferred_ret.unwrap_or(self.ret_ty)
                };
            let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "the `?` operator can only be used in a function that returns `Option`, found `{}`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let Some((ret_none_idx, ret_none_info)) = ret_et
                .variants
                .iter()
                .enumerate()
                .find(|(_, v)| v.name == "None" && v.fields.is_empty())
            else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "return type `{}` has no `None` variant for `?`",
                        self.sema.types.type_name(ret_ty)
                    ),
                ));
            };
            let some_lid =
                self.alloc_local(String::from("__try_some"), some_ty, false, false, span);
            let none_val = HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: ret_none_idx,
                    discriminant: ret_none_info.discriminant,
                    fields: Vec::new(),
                },
                ty: ret_ty,
                span,
            };
            let ret_none = HirExpr {
                kind: if let Some(lid) = self.try_block_label {
                    HirExprKind::Break {
                        label_id: lid,
                        value: Some(Box::new(none_val)),
                    }
                } else {
                    HirExprKind::Return {
                        value: Some(Box::new(none_val)),
                    }
                },
                ty: TY_NEVER,
                span,
            };
            return Ok(HirExpr {
                kind: HirExprKind::Match {
                    drop_before_else: false,
                    scrutinee: Box::new(he),
                    arms: vec![
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: some_idx,
                                    discriminant: some_info.discriminant,
                                    fields: vec![(
                                        0,
                                        HirPat {
                                            kind: HirPatKind::Binding {
                                                local: some_lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: some_ty,
                                            span,
                                        },
                                    )],
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: HirExpr {
                                kind: HirExprKind::Local(some_lid),
                                ty: some_ty,
                                span,
                            },
                            span,
                        },
                        HirMatchArm {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: none_idx,
                                    discriminant: none_info.discriminant,
                                    fields: Vec::new(),
                                },
                                ty: ety,
                                span,
                            },
                            guard: None,
                            body: ret_none,
                            span,
                        },
                    ],
                },
                ty: some_ty,
                span,
            });
        }

        // Support `?` on `Poll<Result<T, E>>` -> `Poll<T>` and
        // `Poll<Option<Result<T, E>>>` -> `Poll<Option<T>>` (`core::task::Poll` `Try` impls).
        let ready_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Ready" && v.fields.len() == 1);
        let pending_v = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Pending" && v.fields.is_empty());
        if let (Some((ready_idx, ready_info)), Some((pending_idx, pending_info))) =
            (ready_v, pending_v)
            && let Some(poll_gid) = self.sema.core_poll_gid()
        {
            let ready_ty = ready_info.fields[0].ty;
            let poll_inner = if let TypeKind::Enum(res_et) = self.sema.types.get(ready_ty).clone()
                && let Some((ok_idx, ok_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1)
                && let Some((err_idx, err_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            {
                Some((
                    None,
                    ready_ty,
                    ok_idx,
                    ok_v.discriminant,
                    ok_v.fields[0].ty,
                    err_idx,
                    err_v.discriminant,
                    err_v.fields[0].ty,
                ))
            } else if let TypeKind::Enum(opt_et) = self.sema.types.get(ready_ty).clone()
                && let Some((some_idx, some_v)) = opt_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                && let Some((none_idx, none_v)) = opt_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "None" && v.fields.is_empty())
                && let res_ty = some_v.fields[0].ty
                && let TypeKind::Enum(res_et) = self.sema.types.get(res_ty).clone()
                && let Some((ok_idx, ok_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1)
                && let Some((err_idx, err_v)) = res_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
            {
                Some((
                    Some((some_idx, some_v.discriminant, none_idx, none_v.discriminant)),
                    res_ty,
                    ok_idx,
                    ok_v.discriminant,
                    ok_v.fields[0].ty,
                    err_idx,
                    err_v.discriminant,
                    err_v.fields[0].ty,
                ))
            } else {
                None
            };
            if let Some((opt_info, res_ty, ok_idx, ok_disc, ok_ty, err_idx, err_disc, err_ty)) =
                poll_inner
            {
                let ret_ty = if self.is_inferring_ret
                    && self.inferred_ret.is_none()
                    && self.ret_ty == TY_UNIT
                {
                    self.provisional_try_ret.get_or_insert(ety);
                    ety
                } else {
                    self.inferred_ret.unwrap_or(self.ret_ty)
                };
                let TypeKind::Enum(ret_et) = self.sema.types.get(ret_ty).clone() else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "the `?` operator on `Poll` requires returning `Poll<Result<..>>` or `Result<..>`, found `{}`",
                            self.sema.types.type_name(ret_ty)
                        ),
                    ));
                };
                let (ret_err_ty, wrap_poll_opt) = if let Some((ret_err_idx, ret_err_info)) = ret_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                {
                    (
                        ret_err_info.fields[0].ty,
                        (None, None, ret_ty, ret_err_idx, ret_err_info.discriminant),
                    )
                } else if let Some((ret_ready_idx, ret_ready_info)) = ret_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ready" && v.fields.len() == 1)
                {
                    let ret_ready_ty = ret_ready_info.fields[0].ty;
                    let ret_ready_disc = ret_ready_info.discriminant;
                    if let TypeKind::Enum(inner_et) = self.sema.types.get(ret_ready_ty).clone()
                        && let Some((ei, ev)) = inner_et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                    {
                        (
                            ev.fields[0].ty,
                            (
                                Some((ret_ready_idx, ret_ready_disc)),
                                None,
                                ret_ready_ty,
                                ei,
                                ev.discriminant,
                            ),
                        )
                    } else if let TypeKind::Enum(opt_et) = self.sema.types.get(ret_ready_ty).clone()
                        && let Some((si, sv)) = opt_et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Some" && v.fields.len() == 1)
                        && let res_inner_ty = sv.fields[0].ty
                        && let TypeKind::Enum(res_et) = self.sema.types.get(res_inner_ty).clone()
                        && let Some((ei, ev)) = res_et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
                    {
                        (
                            ev.fields[0].ty,
                            (
                                Some((ret_ready_idx, ret_ready_disc)),
                                Some((ret_ready_ty, si, sv.discriminant)),
                                res_inner_ty,
                                ei,
                                ev.discriminant,
                            ),
                        )
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "return type `{}` has no `Err` variant for `?`",
                                self.sema.types.type_name(ret_ty)
                            ),
                        ));
                    }
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "return type `{}` has no `Err` variant for `?`",
                            self.sema.types.type_name(ret_ty)
                        ),
                    ));
                };
                let (out_inner_ty, out_opt_meta) = if opt_info.is_some() {
                    let ogid = self.sema.core_option_gid().ok_or_else(|| {
                        RustError::new(Phase::Sema, span, "missing core::option::Option")
                    })?;
                    let oty = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(ok_ty)],
                        span,
                    )?;
                    let TypeKind::Enum(oet) = self.sema.types.get(oty).clone() else {
                        unreachable!();
                    };
                    let (osi, osd) = oet
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "Some")
                        .map(|(i, v)| (i, v.discriminant))
                        .unwrap();
                    let (oni, ond) = oet
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "None")
                        .map(|(i, v)| (i, v.discriminant))
                        .unwrap();
                    (oty, Some((osi, osd, oni, ond)))
                } else {
                    (ok_ty, None)
                };
                let out_ty = self.sema.instantiate_generic_type_mono(
                    poll_gid,
                    vec![MonoArg::Type(out_inner_ty)],
                    span,
                )?;
                let TypeKind::Enum(out_et) = self.sema.types.get(out_ty).clone() else {
                    unreachable!();
                };
                let (out_ready_idx, out_ready_disc) = out_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Ready")
                    .map(|(i, v)| (i, v.discriminant))
                    .unwrap();
                let (out_pend_idx, out_pend_disc) = out_et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Pending")
                    .map(|(i, v)| (i, v.discriminant))
                    .unwrap();

                let ok_lid = self.alloc_local(String::from("__try_ok"), ok_ty, false, false, span);
                let err_lid =
                    self.alloc_local(String::from("__try_err"), err_ty, false, false, span);
                let err_local = HirExpr {
                    kind: HirExprKind::Local(err_lid),
                    ty: err_ty,
                    span,
                };
                let err_val = if err_ty == ret_err_ty {
                    err_local
                } else if let Some(converted) =
                    self.try_emit_into_expr(&err_local, &err_local, Some(ret_err_ty), span)?
                {
                    converted
                } else {
                    self.coerce_expr(err_local, ret_err_ty)?
                };
                let (poll_wrap, opt_wrap, ret_res_ty, ret_err_idx, ret_err_disc) = wrap_poll_opt;
                let mut ret_expr_val = HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: ret_err_idx,
                        discriminant: ret_err_disc,
                        fields: vec![(0, err_val)],
                    },
                    ty: ret_res_ty,
                    span,
                };
                if let Some((opt_ty, some_idx, some_disc)) = opt_wrap {
                    ret_expr_val = HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: some_idx,
                            discriminant: some_disc,
                            fields: vec![(0, ret_expr_val)],
                        },
                        ty: opt_ty,
                        span,
                    };
                }
                if let Some((r_idx, r_disc)) = poll_wrap {
                    ret_expr_val = HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: r_idx,
                            discriminant: r_disc,
                            fields: vec![(0, ret_expr_val)],
                        },
                        ty: ret_ty,
                        span,
                    };
                }
                let ret_err = HirExpr {
                    kind: HirExprKind::Return {
                        value: Some(Box::new(ret_expr_val)),
                    },
                    ty: TY_NEVER,
                    span,
                };
                let ok_val = HirExpr {
                    kind: HirExprKind::Local(ok_lid),
                    ty: ok_ty,
                    span,
                };
                let ready_ok_payload = if let Some((osi, osd, _, _)) = out_opt_meta {
                    HirExpr {
                        kind: HirExprKind::EnumInit {
                            variant_idx: osi,
                            discriminant: osd,
                            fields: vec![(0, ok_val)],
                        },
                        ty: out_inner_ty,
                        span,
                    }
                } else {
                    ok_val
                };
                let ready_ok_expr = HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: out_ready_idx,
                        discriminant: out_ready_disc,
                        fields: vec![(0, ready_ok_payload)],
                    },
                    ty: out_ty,
                    span,
                };
                let res_lid =
                    self.alloc_local(String::from("__try_poll_res"), res_ty, false, false, span);
                let res_match = HirExpr {
                    kind: HirExprKind::Match {
                        drop_before_else: false,
                        scrutinee: Box::new(HirExpr {
                            kind: HirExprKind::Local(res_lid),
                            ty: res_ty,
                            span,
                        }),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: ok_idx,
                                        discriminant: ok_disc,
                                        fields: vec![(
                                            0,
                                            HirPat {
                                                kind: HirPatKind::Binding {
                                                    local: ok_lid,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                ty: ok_ty,
                                                span,
                                            },
                                        )],
                                    },
                                    ty: res_ty,
                                    span,
                                },
                                guard: None,
                                body: ready_ok_expr,
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: err_idx,
                                        discriminant: err_disc,
                                        fields: vec![(
                                            0,
                                            HirPat {
                                                kind: HirPatKind::Binding {
                                                    local: err_lid,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                ty: err_ty,
                                                span,
                                            },
                                        )],
                                    },
                                    ty: res_ty,
                                    span,
                                },
                                guard: None,
                                body: ret_err,
                                span,
                            },
                        ],
                    },
                    ty: out_ty,
                    span,
                };
                let (ready_bind_lid, ready_arm_body) =
                    if let (Some((si, sd, ni, nd)), Some((_, _, oni, ond))) =
                        (opt_info, out_opt_meta)
                    {
                        let opt_lid = self.alloc_local(
                            String::from("__try_poll_opt"),
                            ready_ty,
                            false,
                            false,
                            span,
                        );
                        let ready_none_expr = HirExpr {
                            kind: HirExprKind::EnumInit {
                                variant_idx: out_ready_idx,
                                discriminant: out_ready_disc,
                                fields: vec![(
                                    0,
                                    HirExpr {
                                        kind: HirExprKind::EnumInit {
                                            variant_idx: oni,
                                            discriminant: ond,
                                            fields: Vec::new(),
                                        },
                                        ty: out_inner_ty,
                                        span,
                                    },
                                )],
                            },
                            ty: out_ty,
                            span,
                        };
                        let opt_match = HirExpr {
                            kind: HirExprKind::Match {
                                drop_before_else: false,
                                scrutinee: Box::new(HirExpr {
                                    kind: HirExprKind::Local(opt_lid),
                                    ty: ready_ty,
                                    span,
                                }),
                                arms: vec![
                                    HirMatchArm {
                                        pat: HirPat {
                                            kind: HirPatKind::EnumVariant {
                                                variant_idx: si,
                                                discriminant: sd,
                                                fields: vec![(
                                                    0,
                                                    HirPat {
                                                        kind: HirPatKind::Binding {
                                                            local: res_lid,
                                                            by_ref: false,
                                                            subpat: None,
                                                        },
                                                        ty: res_ty,
                                                        span,
                                                    },
                                                )],
                                            },
                                            ty: ready_ty,
                                            span,
                                        },
                                        guard: None,
                                        body: res_match,
                                        span,
                                    },
                                    HirMatchArm {
                                        pat: HirPat {
                                            kind: HirPatKind::EnumVariant {
                                                variant_idx: ni,
                                                discriminant: nd,
                                                fields: Vec::new(),
                                            },
                                            ty: ready_ty,
                                            span,
                                        },
                                        guard: None,
                                        body: ready_none_expr,
                                        span,
                                    },
                                ],
                            },
                            ty: out_ty,
                            span,
                        };
                        (opt_lid, opt_match)
                    } else {
                        (res_lid, res_match)
                    };
                let pending_expr = HirExpr {
                    kind: HirExprKind::EnumInit {
                        variant_idx: out_pend_idx,
                        discriminant: out_pend_disc,
                        fields: Vec::new(),
                    },
                    ty: out_ty,
                    span,
                };
                return Ok(HirExpr {
                    kind: HirExprKind::Match {
                        drop_before_else: false,
                        scrutinee: Box::new(he),
                        arms: vec![
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: ready_idx,
                                        discriminant: ready_info.discriminant,
                                        fields: vec![(
                                            0,
                                            HirPat {
                                                kind: HirPatKind::Binding {
                                                    local: ready_bind_lid,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                ty: ready_ty,
                                                span,
                                            },
                                        )],
                                    },
                                    ty: ety,
                                    span,
                                },
                                guard: None,
                                body: ready_arm_body,
                                span,
                            },
                            HirMatchArm {
                                pat: HirPat {
                                    kind: HirPatKind::EnumVariant {
                                        variant_idx: pending_idx,
                                        discriminant: pending_info.discriminant,
                                        fields: Vec::new(),
                                    },
                                    ty: ety,
                                    span,
                                },
                                guard: None,
                                body: pending_expr,
                                span,
                            },
                        ],
                    },
                    ty: out_ty,
                    span,
                });
            }
        }

        if let Some(desugared) = self.try_desugar_ops_try(&he, span)? {
            return Ok(desugared);
        }

        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "cannot apply `?` to enum `{}`",
                self.sema.types.type_name(ety)
            ),
        ))
    }

    fn try_desugar_ops_try(
        &mut self,
        he: &HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let Some(cm) = self.sema.core_mod_id else {
            return Ok(None);
        };
        let Some(&ops_mod) = self.sema.modules[cm].submodules.get("ops") else {
            return Ok(None);
        };
        let Some(&try_tid) = self.sema.modules[ops_mod].traits.get("Try") else {
            return Ok(None);
        };
        let Some(&fr_tid) = self.sema.modules[ops_mod].traits.get("FromResidual") else {
            return Ok(None);
        };
        let ety = he.ty;
        let Some((br_impl_idx, br_subst, br_fdecl, br_fattrs, br_mod, br_file)) = self
            .sema
            .find_trait_impl_method(ety, "branch", Some(try_tid))
        else {
            return Ok(None);
        };
        let br_impl_gens = self.sema.trait_impls[br_impl_idx].block.generics.clone();
        let branch_call = self.call_generic_fn_or_method(
            MonoFnKey::TraitMethod {
                impl_idx: br_impl_idx,
                method_name: String::from("branch"),
            },
            br_mod,
            br_file,
            Some(ety),
            &br_impl_gens,
            Some(&br_subst),
            &br_fdecl,
            &br_fattrs,
            &[],
            Some((he.clone(), span)),
            &[],
            None,
            span,
        )?;
        let cf_ty = branch_call.ty;
        let TypeKind::Enum(cf_et) = self.sema.types.get(cf_ty).clone() else {
            return Ok(None);
        };
        let Some((cont_idx, cont_info)) = cf_et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Continue" && v.fields.len() == 1)
        else {
            return Ok(None);
        };
        let Some((brk_idx, brk_info)) = cf_et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Break" && v.fields.len() == 1)
        else {
            return Ok(None);
        };
        let out_ty = cont_info.fields[0].ty;
        let res_ty = brk_info.fields[0].ty;
        let ret_ty =
            if self.is_inferring_ret && self.inferred_ret.is_none() && self.ret_ty == TY_UNIT {
                self.provisional_try_ret.get_or_insert(ety);
                ety
            } else {
                self.inferred_ret.unwrap_or(self.ret_ty)
            };
        let Some((fr_impl_idx, fr_subst, fr_fdecl, fr_fattrs, fr_mod, fr_file)) = self
            .sema
            .find_trait_impl_method_with_trait_args(
                ret_ty,
                "from_residual",
                Some(fr_tid),
                &[res_ty],
            )
            .or_else(|| {
                self.sema
                    .find_trait_impl_method(ret_ty, "from_residual", Some(fr_tid))
            })
        else {
            return Ok(None);
        };
        let fr_impl_gens = self.sema.trait_impls[fr_impl_idx].block.generics.clone();
        let mut fr_mono_args = Vec::new();
        for gp in &fr_impl_gens {
            match gp {
                GenericParam::Type { name, .. } => {
                    if let Some(&t) = fr_subst.types.get(name) {
                        fr_mono_args.push(MonoArg::Type(t));
                    }
                }
                GenericParam::Const { name, .. } => {
                    if let Some(&(v, _)) = fr_subst.consts.get(name) {
                        fr_mono_args.push(MonoArg::Const(v));
                    }
                }
            }
        }
        let fr_fid = self.sema.instantiate_mono_fn(
            MonoFnKey::TraitMethod {
                impl_idx: fr_impl_idx,
                method_name: String::from("from_residual"),
            },
            fr_mono_args,
            fr_mod,
            fr_file,
            Some(ret_ty),
            &fr_fdecl,
            &fr_fattrs,
            fr_subst,
            span,
        )?;
        let fr_sig = self.sema.fn_sigs[fr_fid.0 as usize].clone();
        if fr_sig.params.len() != 1 {
            return Ok(None);
        }
        let cont_lid = self.alloc_local(String::from("__try_cont"), out_ty, false, false, span);
        let brk_lid = self.alloc_local(String::from("__try_brk"), res_ty, false, false, span);
        let brk_local = HirExpr {
            kind: HirExprKind::Local(brk_lid),
            ty: res_ty,
            span,
        };
        let coerced_res = self.coerce_expr(brk_local, fr_sig.params[0])?;
        let fr_call = HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fr_fid,
                args: vec![coerced_res],
            },
            ty: fr_sig.ret,
            span,
        };
        let ret_brk = HirExpr {
            kind: if let Some(lid) = self.try_block_label {
                HirExprKind::Break {
                    label_id: lid,
                    value: Some(Box::new(fr_call)),
                }
            } else {
                HirExprKind::Return {
                    value: Some(Box::new(fr_call)),
                }
            },
            ty: TY_NEVER,
            span,
        };
        let out_is_uninhabited =
            matches!(self.sema.types.get(out_ty), TypeKind::Enum(e) if e.variants.is_empty());
        let match_ty = if out_is_uninhabited { TY_NEVER } else { out_ty };
        let cont_body = if out_is_uninhabited {
            HirExpr {
                kind: HirExprKind::Match {
                    drop_before_else: false,
                    scrutinee: Box::new(HirExpr {
                        kind: HirExprKind::Local(cont_lid),
                        ty: out_ty,
                        span,
                    }),
                    arms: Vec::new(),
                },
                ty: TY_NEVER,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Local(cont_lid),
                ty: out_ty,
                span,
            }
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::Match {
                drop_before_else: false,
                scrutinee: Box::new(branch_call),
                arms: vec![
                    HirMatchArm {
                        pat: HirPat {
                            kind: HirPatKind::EnumVariant {
                                variant_idx: cont_idx,
                                discriminant: cont_info.discriminant,
                                fields: vec![(
                                    0,
                                    HirPat {
                                        kind: HirPatKind::Binding {
                                            local: cont_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: out_ty,
                                        span,
                                    },
                                )],
                            },
                            ty: cf_ty,
                            span,
                        },
                        guard: None,
                        body: cont_body,
                        span,
                    },
                    HirMatchArm {
                        pat: HirPat {
                            kind: HirPatKind::EnumVariant {
                                variant_idx: brk_idx,
                                discriminant: brk_info.discriminant,
                                fields: vec![(
                                    0,
                                    HirPat {
                                        kind: HirPatKind::Binding {
                                            local: brk_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: res_ty,
                                        span,
                                    },
                                )],
                            },
                            ty: cf_ty,
                            span,
                        },
                        guard: None,
                        body: ret_brk,
                        span,
                    },
                ],
            },
            ty: match_ty,
            span,
        }))
    }

    fn infer_generic_enum_from_target(&mut self, expr: &Expr, target_ty: TypeId) -> Option<TypeId> {
        let arg_gid = match &expr.kind {
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } if parent_ty_args.is_empty() && ty_args.is_empty() => self
                    .sema
                    .resolve_generic_enum_variant_path(segs, self.mod_id)
                    .map(|(g, _)| self.unwrap_generic_type_alias(g)),
                _ => None,
            },
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if parent_ty_args.is_empty() && ty_args.is_empty() => self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
                .map(|(g, _)| self.unwrap_generic_type_alias(g)),
            ExprKind::StructLit { path, ty_args, .. } if ty_args.is_empty() => self
                .sema
                .resolve_generic_enum_variant_path(path, self.mod_id)
                .map(|(g, _)| self.unwrap_generic_type_alias(g)),
            _ => None,
        }?;
        if self
            .sema
            .mono_type_origin
            .get(&target_ty)
            .is_some_and(|(tg, _)| *tg == arg_gid)
        {
            return Some(target_ty);
        }
        let from_tid = self.sema.core_trait_id("convert", "From")?;
        self.sema.sync_trait_impl_index();
        let cand_idxs = self.sema.collect_trait_impl_candidates(from_tid, target_ty);
        for idx in cand_idxs {
            let (imp_mod, imp_gens, imp_target, src_te) = {
                let imp = &self.sema.trait_impls[idx];
                let Some((_, targs)) = &imp.block.trait_path else {
                    continue;
                };
                let Some(GenericArg::Type(ste)) = targs.first() else {
                    continue;
                };
                (
                    imp.mod_id,
                    imp.block.generics.clone(),
                    imp.block.target.clone(),
                    ste.clone(),
                )
            };
            let TypeExprKind::Path { segs: ssegs, .. } = &src_te.kind else {
                continue;
            };
            if self
                .sema
                .resolve_generic_type_path(ssegs, imp_mod)
                .map(|g| self.unwrap_generic_type_alias(g))
                != Some(arg_gid)
            {
                continue;
            }
            let mut inf_t = alloc::collections::BTreeMap::new();
            let mut inf_c = alloc::collections::BTreeMap::new();
            self.sema.unify_type_expr(
                &imp_target,
                target_ty,
                &imp_gens,
                &mut inf_t,
                &mut inf_c,
                imp_mod,
                None,
            );
            if (!inf_t.is_empty() || !inf_c.is_empty())
                && let Some(src_ty) =
                    self.try_resolve_under(&src_te, imp_mod, None, None, &inf_t, &inf_c)
            {
                return Some(src_ty);
            }
        }
        None
    }
}
