//! Built-in slice, array, primitive, and range method/index lowering.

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

use super::BodyChecker;
use super::ast_util::expr_is_closure_like;

pub(super) fn is_mut_slice_or_str_method(method: &str) -> bool {
    matches!(
        method,
        "iter_mut"
            | "reverse"
            | "swap"
            | "copy_from_slice"
            | "clone_from_slice"
            | "write_copy_of_slice"
            | "write_clone_of_slice"
            | "assume_init_drop"
            | "swap_with_slice"
            | "copy_within"
            | "fill"
            | "fill_with"
            | "sort"
            | "sort_by"
            | "sort_by_key"
            | "sort_by_cached_key"
            | "sort_unstable"
            | "sort_unstable_by"
            | "sort_unstable_by_key"
            | "select_nth_unstable"
            | "select_nth_unstable_by"
            | "select_nth_unstable_by_key"
            | "partition_in_place"
            | "partition_dedup"
            | "partition_dedup_by"
            | "partition_dedup_by_key"
            | "rotate_left"
            | "rotate_right"
            | "get_mut"
            | "get_unchecked_mut"
            | "get_disjoint_mut"
            | "get_disjoint_unchecked_mut"
            | "chunk_by_mut"
            | "first_mut"
            | "last_mut"
            | "split_first_mut"
            | "split_last_mut"
            | "split_at_mut"
            | "split_at_mut_checked"
            | "split_at_mut_unchecked"
            | "split_off_mut"
            | "split_off_first_mut"
            | "split_off_last_mut"
            | "split_mut"
            | "splitn_mut"
            | "rsplit_mut"
            | "rsplitn_mut"
            | "split_inclusive_mut"
            | "chunks_mut"
            | "chunks_exact_mut"
            | "rchunks_mut"
            | "rchunks_exact_mut"
            | "as_chunks_mut"
            | "as_rchunks_mut"
            | "first_chunk_mut"
            | "last_chunk_mut"
            | "split_first_chunk_mut"
            | "split_last_chunk_mut"
            | "as_flattened_mut"
            | "as_array_mut"
            | "as_mut_array"
            | "align_to_mut"
            | "as_mut_ptr_range"
            | "as_mut_ptr"
            | "as_mut_slice"
            | "as_bytes_mut"
            | "make_ascii_lowercase"
            | "make_ascii_uppercase"
    )
}

impl<'a> BodyChecker<'a> {
    pub(super) fn try_builtin_slice_or_array_method(
        &mut self,
        mut recv: HirExpr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        // Auto-ref bare unsized `[T]` or `str` receivers (e.g. `dst.slice.len()`).
        if matches!(
            self.sema.types.get(recv.ty),
            TypeKind::Slice(_) | TypeKind::Str
        ) {
            let is_mut_method = is_mut_slice_or_str_method(method);
            let rref_ty = self.sema.types.intern_ref(is_mut_method, recv.ty);
            recv = HirExpr {
                kind: HirExprKind::Unary {
                    op: if is_mut_method {
                        UnaryOp::AddrOfMut
                    } else {
                        UnaryOp::AddrOf
                    },
                    expr: Box::new(recv),
                },
                ty: rref_ty,
                span,
            };
        }
        let rty = recv.ty;
        // `&mut &[T]` / `&mut &mut [T]` `split_off[_first|_last][_mut]` methods.
        if (matches!(
            method,
            "split_off_first" | "split_off_last" | "split_off_first_mut" | "split_off_last_mut"
        ) && args.is_empty())
            || (matches!(method, "split_off" | "split_off_mut") && args.len() == 1)
        {
            let want_inner_mut = method.ends_with("_mut");
            let is_direct = matches!(
                self.sema.types.get(rty),
                TypeKind::Ref { mutable: true, inner }
                    if matches!(
                        self.sema.types.get(*inner),
                        TypeKind::Ref { mutable: im, inner: sl }
                            if *im == want_inner_mut && matches!(self.sema.types.get(*sl), TypeKind::Slice(_))
                    )
            );
            let is_val_slice_ref = !is_direct
                && matches!(
                    self.sema.types.get(rty),
                    TypeKind::Ref { mutable: im, inner: sl }
                        if *im == want_inner_mut && matches!(self.sema.types.get(*sl), TypeKind::Slice(_))
                );
            if is_direct || is_val_slice_ref {
                let recv_arg = if is_direct {
                    recv
                } else {
                    let mref = self.sema.types.intern_ref(true, rty);
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(recv),
                        },
                        ty: mref,
                        span,
                    }
                };
                return self
                    .call_core_helper("slice", method, ty_args, recv_arg, args, expected, span)
                    .map(Some);
            }
        }
        // Fixed array `[T; N]` or `&[T; N]`.
        let arr_info = match self.sema.types.get(rty) {
            TypeKind::Array { elem, len } => Some((*elem, *len, false, false)),
            TypeKind::Ref { mutable, inner } => match self.sema.types.get(*inner) {
                TypeKind::Array { elem, len } => Some((*elem, *len, true, *mutable)),
                _ => None,
            },
            _ => None,
        };
        if let Some((elem, len, is_ref, is_mut)) = arr_info {
            match method {
                "len" if args.is_empty() => {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::IntLit(len as i128),
                        ty: TY_USIZE,
                        span,
                    }));
                }
                "is_empty" if args.is_empty() => {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::BoolLit(len == 0),
                        ty: TY_BOOL,
                        span,
                    }));
                }
                "map" if args.len() == 1 => {
                    let arr_val = if is_ref {
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(recv),
                            },
                            ty: self.sema.types.intern_array(elem, len),
                            span,
                        }
                    } else {
                        recv
                    };
                    return self
                        .call_core_helper("array", "map", ty_args, arr_val, args, expected, span)
                        .map(Some);
                }
                "try_map" if args.len() == 1 => {
                    let arr_val = if is_ref {
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(recv),
                            },
                            ty: self.sema.types.intern_array(elem, len),
                            span,
                        }
                    } else {
                        recv
                    };
                    let eff_exp = expected.or_else(|| {
                        let r_ty = match &args[0].kind {
                            ExprKind::Closure { params, body, .. } if params.len() == 1 => {
                                let mark = self.hint_env.len();
                                self.push_pat_hint_bindings(&params[0].pat, elem, "");
                                let bt = self.quick_infer_expr_ty(body);
                                self.hint_env.truncate(mark);
                                bt
                            }
                            _ => None,
                        }?;
                        let try_tid = self.sema.core_trait_id("ops", "Try")?;
                        let out_elem =
                            self.sema
                                .resolve_assoc_type(r_ty, Some(try_tid), "Output")?;
                        let (rgid, mut rmargs) = self.sema.mono_type_origin.get(&r_ty)?.clone();
                        let out_arr = self.sema.types.intern_array(out_elem, len);
                        let pos = rmargs
                            .iter()
                            .position(|ma| matches!(ma, MonoArg::Type(t) if *t == out_elem))?;
                        rmargs[pos] = MonoArg::Type(out_arr);
                        self.sema
                            .instantiate_generic_type_mono(rgid, rmargs, span)
                            .ok()
                    });
                    return self
                        .call_core_helper("array", "try_map", ty_args, arr_val, args, eff_exp, span)
                        .map(Some);
                }
                "each_ref" | "each_mut" if args.is_empty() => {
                    let is_mut_each = method == "each_mut";
                    let arr_ref = if is_ref {
                        recv
                    } else {
                        let rt = self.sema.types.intern_ref(is_mut_each, rty);
                        self.make_ref_expr(recv, is_mut_each, rt, span)
                    };
                    return self
                        .call_core_helper("array", method, ty_args, arr_ref, args, expected, span)
                        .map(Some);
                }
                "as_ptr" | "as_mut_ptr" if args.is_empty() => {
                    let mut_ptr = method == "as_mut_ptr";
                    let ptr_ty = self.sema.types.intern_ptr(mut_ptr, elem);
                    let arr_ptr = if is_ref {
                        recv
                    } else {
                        let rt = self.sema.types.intern_ref(mut_ptr || is_mut, rty);
                        self.make_ref_expr(recv, mut_ptr, rt, span)
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(arr_ptr),
                        },
                        ty: ptr_ty,
                        span,
                    }));
                }
                "as_slice" | "as_mut_slice" if args.is_empty() => {
                    let is_mut_slice = method == "as_mut_slice";
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(is_mut_slice, sl);
                    let arr_ptr = if is_ref {
                        recv
                    } else {
                        let rt = self.sema.types.intern_ref(is_mut_slice, rty);
                        self.make_ref_expr(recv, is_mut_slice, rt, span)
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::ArrayToSlice {
                            array_ptr: Box::new(arr_ptr),
                            len,
                        },
                        ty: sl_ref,
                        span,
                    }));
                }
                "iter_mut"
                | "reverse"
                | "swap"
                | "copy_from_slice"
                | "clone_from_slice"
                | "write_copy_of_slice"
                | "write_clone_of_slice"
                | "assume_init_drop"
                | "copy_within"
                | "fill"
                | "fill_with"
                | "sort"
                | "sort_by"
                | "sort_by_key"
                | "sort_by_cached_key"
                | "sort_unstable"
                | "sort_unstable_by"
                | "sort_unstable_by_key"
                | "select_nth_unstable"
                | "select_nth_unstable_by"
                | "select_nth_unstable_by_key"
                | "partition_dedup"
                | "partition_dedup_by"
                | "partition_dedup_by_key"
                | "rotate_left"
                | "rotate_right"
                | "first_mut"
                | "last_mut"
                | "split_first_mut"
                | "split_last_mut"
                | "split_at_mut"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
                | "split_mut"
                | "splitn_mut"
                | "rsplitn_mut"
                | "align_to_mut"
                | "get_mut"
                | "get_unchecked_mut"
                | "get_disjoint_mut"
                | "get_disjoint_unchecked_mut"
                | "chunk_by_mut"
                | "chunks_mut"
                | "chunks_exact_mut"
                | "rchunks_mut"
                | "rchunks_exact_mut"
                | "as_chunks_mut"
                | "as_rchunks_mut"
                | "first_chunk_mut"
                | "last_chunk_mut"
                | "split_first_chunk_mut"
                | "split_last_chunk_mut"
                | "as_flattened_mut"
                | "as_array_mut"
                | "as_mut_array"
                | "as_mut_ptr_range" => {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(true, sl);
                    let arr_ptr = if is_ref {
                        recv
                    } else {
                        let rt = self.sema.types.intern_ref(true, rty);
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr: Box::new(recv),
                            },
                            ty: rt,
                            span,
                        }
                    };
                    let sl_expr = HirExpr {
                        kind: HirExprKind::ArrayToSlice {
                            array_ptr: Box::new(arr_ptr),
                            len,
                        },
                        ty: sl_ref,
                        span,
                    };
                    if matches!(method, "get_mut" | "get_unchecked_mut")
                        && args.len() == 1
                        && let Some(ranged) = self.try_slice_range_get(
                            sl_expr.clone(),
                            elem,
                            &args[0],
                            true,
                            method == "get_unchecked_mut",
                            span,
                        )?
                    {
                        return Ok(Some(ranged));
                    }
                    if matches!(method, "get_disjoint_mut" | "get_disjoint_unchecked_mut")
                        && args.len() == 1
                    {
                        let is_usize_arr = match &args[0].kind {
                            ExprKind::Array(es) if !es.is_empty() => es.iter().all(|e| {
                                !matches!(e.kind, ExprKind::Range { .. })
                                    && self
                                        .quick_infer_expr_ty(e)
                                        .is_none_or(|t| self.sema.types.is_int(t))
                            }),
                            ExprKind::ArrayRepeat { value, .. } => {
                                !matches!(value.kind, ExprKind::Range { .. })
                                    && self
                                        .quick_infer_expr_ty(value)
                                        .is_none_or(|t| self.sema.types.is_int(t))
                            }
                            _ => self.quick_infer_expr_ty(&args[0]).is_some_and(|at| {
                                matches!(
                                    self.sema.types.get(at),
                                    TypeKind::Array { elem: TY_USIZE, .. }
                                )
                            }),
                        };
                        if is_usize_arr {
                            let helper = if method == "get_disjoint_unchecked_mut" {
                                "get_disjoint_unchecked_mut_indices"
                            } else {
                                "get_disjoint_mut_indices"
                            };
                            return self
                                .call_core_helper(
                                    "slice", helper, ty_args, sl_expr, args, expected, span,
                                )
                                .map(Some);
                        }
                    }
                    return self
                        .call_core_helper("slice", method, ty_args, sl_expr, args, expected, span)
                        .map(Some);
                }
                "into_iter" if args.is_empty() && is_ref => {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(is_mut, sl);
                    let sl_expr = HirExpr {
                        kind: HirExprKind::ArrayToSlice {
                            array_ptr: Box::new(recv),
                            len,
                        },
                        ty: sl_ref,
                        span,
                    };
                    let helper = if is_mut { "iter_mut" } else { "iter" };
                    return self
                        .call_core_helper("slice", helper, ty_args, sl_expr, args, expected, span)
                        .map(Some);
                }
                "try_into" if args.is_empty() && !self.sema.types.is_str_ref(rty) => {
                    if let Some(exp_ty) = expected
                        && let Some(res_expr) =
                            self.try_slice_try_into_array(recv.clone(), elem, exp_ty, span)?
                    {
                        return Ok(Some(res_expr));
                    }
                }
                "first"
                | "last"
                | "split_first"
                | "split_last"
                | "get"
                | "get_unchecked"
                | "iter"
                | "windows"
                | "array_windows"
                | "chunks"
                | "chunks_exact"
                | "rchunks"
                | "rchunks_exact"
                | "contains"
                | "starts_with"
                | "ends_with"
                | "strip_prefix"
                | "strip_suffix"
                | "eq_ignore_ascii_case"
                | "as_chunks"
                | "as_rchunks"
                | "as_flattened"
                | "as_array"
                | "as_ptr_range"
                | "trim_ascii"
                | "trim_ascii_start"
                | "trim_ascii_end"
                | "split_at"
                | "split_at_checked"
                | "split_at_unchecked"
                | "is_ascii"
                | "binary_search"
                | "binary_search_by"
                | "binary_search_by_key"
                | "is_sorted"
                | "is_sorted_by"
                | "is_sorted_by_key"
                | "partition_point"
                | "first_chunk"
                | "last_chunk"
                | "split_first_chunk"
                | "split_last_chunk"
                | "split"
                | "rsplit"
                | "splitn"
                | "rsplitn"
                | "align_to"
                | "utf8_chunks"
                | "split_inclusive"
                | "chunk_by"
                | "concat"
                | "repeat"
                | "to_vec"
                | "join" => {
                    if method == "iter" && args.is_empty() && (!is_ref || !is_mut) {
                        let ref_arr_ty = if is_ref {
                            rty
                        } else {
                            self.sema.types.intern_ref(false, rty)
                        };
                        let mut in_scope_iter_trait = false;
                        let mut cur_m = Some(self.mod_id);
                        while let Some(mid) = cur_m {
                            let tids: Vec<_> =
                                self.sema.modules[mid].traits.values().copied().collect();
                            for tid in tids {
                                if self.sema.traits[tid.0 as usize]
                                    .decl
                                    .items
                                    .iter()
                                    .any(|it| {
                                        matches!(
                                            it,
                                            TraitItem::Fn(f)
                                                if f.name == "iter" && f.params.len() == 1
                                        )
                                    })
                                    && self
                                        .sema
                                        .find_trait_impl_method_ex(
                                            ref_arr_ty,
                                            "iter",
                                            Some(tid),
                                            &[],
                                            true,
                                        )
                                        .is_some()
                                {
                                    in_scope_iter_trait = true;
                                    break;
                                }
                            }
                            if in_scope_iter_trait || !self.sema.modules[mid].is_transparent_scope {
                                break;
                            }
                            cur_m = self.sema.modules[mid].parent;
                        }
                        if in_scope_iter_trait {
                            return Ok(None);
                        }
                    }
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(false, sl);
                    let arr_ptr = if is_ref {
                        recv
                    } else {
                        let rt = self.sema.types.intern_ref(false, rty);
                        self.make_ref_expr(recv, false, rt, span)
                    };
                    let sl_expr = HirExpr {
                        kind: HirExprKind::ArrayToSlice {
                            array_ptr: Box::new(arr_ptr),
                            len,
                        },
                        ty: sl_ref,
                        span,
                    };
                    if matches!(method, "get" | "get_unchecked")
                        && args.len() == 1
                        && let Some(ranged) = self.try_slice_range_get(
                            sl_expr.clone(),
                            elem,
                            &args[0],
                            false,
                            method == "get_unchecked",
                            span,
                        )?
                    {
                        return Ok(Some(ranged));
                    }
                    if matches!(method, "get" | "get_unchecked")
                        && args.len() == 1
                        && let Some(arg_ty) = self.quick_infer_expr_ty(&args[0])
                        && !self.sema.types.is_int(arg_ty)
                        && !self
                            .sema
                            .mono_type_origin
                            .get(&arg_ty)
                            .is_some_and(|(gid, _)| {
                                matches!(
                                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                                    "Range"
                                        | "RangeFrom"
                                        | "RangeTo"
                                        | "RangeInclusive"
                                        | "RangeToInclusive"
                                )
                            })
                        && !matches!(
                            self.sema.types.get(arg_ty),
                            TypeKind::Struct(st) if st.name == "RangeFull"
                        )
                        && (self
                            .sema
                            .find_trait_impl_method(rty, method, None)
                            .is_some()
                            || self.sema.types.deref_inner(rty).is_some_and(|d| {
                                self.sema.find_trait_impl_method(d, method, None).is_some()
                            }))
                    {
                        return Ok(None);
                    }
                    let helper_name = if method == "join" && args.len() == 1 && {
                        let arg_ty = self.quick_infer_expr_ty(&args[0]);
                        let is_os = |t: TypeId| {
                            let d = self.sema.types.deref_inner(t).unwrap_or(t);
                            matches!(
                                self.sema.types.get(d),
                                TypeKind::Struct(st)
                                    if st.name == "OsStr" || st.name == "OsString"
                            )
                        };
                        is_os(elem) || arg_ty.is_some_and(is_os)
                    } {
                        "join_os_str"
                    } else {
                        method
                    };
                    return self
                        .call_core_helper(
                            "slice",
                            helper_name,
                            ty_args,
                            sl_expr,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
                _ => {}
            }
        }

        // Auto-ref bare unsized `[T]` / `str` receivers (e.g. `preds[b].to_vec()`).
        let (recv, rty) = match self.sema.types.get(rty).clone() {
            TypeKind::Slice(_) | TypeKind::Str => {
                let want_mut = matches!(
                    method,
                    "iter_mut"
                        | "reverse"
                        | "swap"
                        | "copy_from_slice"
                        | "clone_from_slice"
                        | "write_copy_of_slice"
                        | "write_clone_of_slice"
                        | "assume_init_drop"
                        | "copy_within"
                        | "fill"
                        | "fill_with"
                        | "sort"
                        | "sort_by"
                        | "sort_by_key"
                        | "sort_by_cached_key"
                        | "sort_unstable"
                        | "sort_unstable_by"
                        | "sort_unstable_by_key"
                        | "select_nth_unstable"
                        | "select_nth_unstable_by"
                        | "select_nth_unstable_by_key"
                        | "partition_dedup"
                        | "partition_dedup_by"
                        | "partition_dedup_by_key"
                        | "rotate_left"
                        | "rotate_right"
                        | "first_mut"
                        | "last_mut"
                        | "split_first_mut"
                        | "split_last_mut"
                        | "split_at_mut"
                        | "split_at_mut_checked"
                        | "split_at_mut_unchecked"
                        | "split_mut"
                        | "splitn_mut"
                        | "rsplitn_mut"
                        | "align_to_mut"
                        | "get_mut"
                        | "get_unchecked_mut"
                        | "get_disjoint_mut"
                        | "chunk_by_mut"
                        | "chunks_mut"
                        | "chunks_exact_mut"
                        | "rchunks_mut"
                        | "rchunks_exact_mut"
                        | "as_chunks_mut"
                        | "as_rchunks_mut"
                        | "as_flattened_mut"
                        | "as_array_mut"
                        | "as_mut_array"
                        | "as_mut_ptr_range"
                );
                let ref_ty = self.sema.types.intern_ref(want_mut, rty);
                let r = HirExpr {
                    kind: HirExprKind::Unary {
                        op: if want_mut {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(recv),
                    },
                    ty: ref_ty,
                    span,
                };
                (r, ref_ty)
            }
            _ => (recv, rty),
        };

        // Fat pointer `&[T]`, `&mut [T]`, `&str`.
        if let Some(elem) = self.sema.types.fat_ptr_elem(rty) {
            match method {
                "len" if args.is_empty() => {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(recv)),
                        ty: TY_USIZE,
                        span,
                    }));
                }
                "is_empty" if args.is_empty() => {
                    let len_e = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(recv)),
                        ty: TY_USIZE,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Eq,
                            lhs: Box::new(len_e),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(0),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_BOOL,
                        span,
                    }));
                }
                "as_ptr" | "as_mut_ptr" if args.is_empty() => {
                    let ptr_ty = self.sema.types.intern_ptr(method == "as_mut_ptr", elem);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::SlicePtr(Box::new(recv)),
                        ty: ptr_ty,
                        span,
                    }));
                }
                "as_bytes" if args.is_empty() && self.sema.types.is_str_ref(rty) => {
                    let sl = self.sema.types.intern_slice(TY_U8);
                    let sl_ref = self.sema.types.intern_ref(false, sl);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: sl_ref,
                        span,
                    }));
                }
                "as_bytes_mut"
                    if args.is_empty()
                        && matches!(
                            self.sema.types.get(rty),
                            TypeKind::Ref {
                                mutable: true,
                                inner: TY_STR
                            }
                        ) =>
                {
                    let sl = self.sema.types.intern_slice(TY_U8);
                    let sl_ref = self.sema.types.intern_ref(true, sl);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: sl_ref,
                        span,
                    }));
                }
                "make_ascii_lowercase" | "make_ascii_uppercase"
                    if args.is_empty()
                        && matches!(
                            self.sema.types.get(rty),
                            TypeKind::Ref {
                                mutable: true,
                                inner: TY_STR
                            }
                        ) =>
                {
                    return self
                        .call_core_helper("str", method, ty_args, recv, args, expected, span)
                        .map(Some);
                }
                "split_once"
                | "rsplit_once"
                | "split_inclusive"
                | "split_terminator"
                | "rsplit_terminator"
                | "match_indices"
                | "trim"
                | "trim_start"
                | "trim_end"
                | "trim_ascii"
                | "trim_ascii_start"
                | "trim_ascii_end"
                | "trim_left"
                | "trim_right"
                | "trim_matches"
                | "trim_start_matches"
                | "trim_end_matches"
                | "trim_left_matches"
                | "trim_right_matches"
                | "starts_with"
                | "ends_with"
                | "strip_prefix"
                | "strip_suffix"
                | "strip_circumfix"
                | "trim_prefix"
                | "trim_suffix"
                | "split"
                | "rsplit"
                | "splitn"
                | "rsplitn"
                | "split_at"
                | "split_at_checked"
                | "split_at_unchecked"
                | "split_whitespace"
                | "split_ascii_whitespace"
                | "bytes"
                | "chars"
                | "char_indices"
                | "lines"
                | "encode_utf16"
                | "find"
                | "rfind"
                | "contains"
                | "matches"
                | "is_ascii"
                | "is_char_boundary"
                | "floor_char_boundary"
                | "ceil_char_boundary"
                | "eq_ignore_ascii_case"
                | "repeat"
                | "replace"
                | "replacen"
                | "parse"
                | "to_ascii_lowercase"
                | "to_ascii_uppercase"
                | "to_lowercase"
                | "to_uppercase"
                | "escape_debug"
                | "escape_default"
                    if self.sema.types.is_str_ref(rty)
                        && (method != "parse" || args.is_empty()) =>
                {
                    let norm_method = match method {
                        "trim_left" => "trim_start",
                        "trim_right" => "trim_end",
                        "trim_left_matches" => "trim_start_matches",
                        "trim_right_matches" => "trim_end_matches",
                        other => other,
                    };
                    let arg0_ty = args.first().and_then(|a| self.quick_infer_expr_ty(a));
                    let arg_is_fn = args.len() == 1
                        && (expr_is_closure_like(&args[0])
                            || arg0_ty.is_some_and(|t| {
                                self.sema.closures.contains_key(&t)
                                    || matches!(self.sema.types.get(t), TypeKind::FnPtr(_))
                            }));
                    let arg_is_char_arr = args.len() == 1
                        && arg0_ty.is_some_and(|t| {
                            matches!(
                                self.sema.types.get(t),
                                TypeKind::Array { elem: TY_CHAR, .. }
                            )
                        });
                    let arg_is_char_slice = args.len() == 1
                        && arg0_ty.is_some_and(|t| {
                            self.sema.types.deref_inner(t).is_some_and(|inner| {
                                matches!(
                                    self.sema.types.get(inner),
                                    TypeKind::Slice(TY_CHAR)
                                        | TypeKind::Array { elem: TY_CHAR, .. }
                                )
                            })
                        });
                    let arg_is_str = args.len() == 1
                        && arg0_ty.is_some_and(|t| {
                            self.sema.types.is_str_ref(t)
                                || self.sema.is_string_ty(t)
                                || self.sema.types.deref_inner(t).is_some_and(|i| {
                                    self.sema.types.is_str_ref(i) || self.sema.is_string_ty(i)
                                })
                        });
                    let helper_name = if matches!(
                        norm_method,
                        "find"
                            | "rfind"
                            | "contains"
                            | "matches"
                            | "starts_with"
                            | "ends_with"
                            | "strip_prefix"
                            | "strip_suffix"
                            | "trim_prefix"
                            | "trim_suffix"
                            | "trim_start_matches"
                            | "trim_end_matches"
                            | "trim_matches"
                            | "split"
                            | "rsplit"
                            | "split_inclusive"
                            | "split_terminator"
                            | "match_indices"
                            | "split_once"
                            | "rsplit_once"
                    ) && arg_is_fn
                    {
                        match norm_method {
                            "find" => "find_fn",
                            "rfind" => "rfind_fn",
                            "contains" => "contains_fn",
                            "matches" => "matches_fn",
                            "match_indices" => "match_indices_fn",
                            "starts_with" => "starts_with_fn",
                            "ends_with" => "ends_with_fn",
                            "strip_prefix" => "strip_prefix_fn",
                            "strip_suffix" => "strip_suffix_fn",
                            "trim_prefix" => "trim_prefix_fn",
                            "trim_suffix" => "trim_suffix_fn",
                            "trim_start_matches" => "trim_start_matches_fn",
                            "trim_end_matches" => "trim_end_matches_fn",
                            "trim_matches" => "trim_matches_fn",
                            "split" => "split_fn",
                            "rsplit" => "rsplit_fn",
                            "split_inclusive" => "split_inclusive_fn",
                            "split_terminator" => "split_terminator_fn",
                            "split_once" => "split_once_fn",
                            "rsplit_once" => "rsplit_once_fn",
                            _ => norm_method,
                        }
                    } else if matches!(
                        norm_method,
                        "find"
                            | "rfind"
                            | "contains"
                            | "starts_with"
                            | "ends_with"
                            | "strip_prefix"
                            | "strip_suffix"
                            | "trim_prefix"
                            | "trim_suffix"
                            | "trim_start_matches"
                            | "trim_end_matches"
                            | "trim_matches"
                            | "split"
                            | "rsplit"
                            | "split_inclusive"
                            | "split_terminator"
                            | "split_once"
                            | "rsplit_once"
                            | "match_indices"
                    ) && (arg_is_char_arr || arg_is_char_slice)
                    {
                        match (norm_method, arg_is_char_arr) {
                            ("find", true) => "find_char_arr",
                            ("find", false) => "find_char_slice",
                            ("rfind", true) => "rfind_char_arr",
                            ("rfind", false) => "rfind_char_slice",
                            ("contains", true) => "contains_char_arr",
                            ("contains", false) => "contains_char_slice",
                            ("starts_with", true) => "starts_with_char_arr",
                            ("starts_with", false) => "starts_with_char_slice",
                            ("ends_with", true) => "ends_with_char_arr",
                            ("ends_with", false) => "ends_with_char_slice",
                            ("strip_prefix", true) => "strip_prefix_char_arr",
                            ("strip_prefix", false) => "strip_prefix_char_slice",
                            ("strip_suffix", true) => "strip_suffix_char_arr",
                            ("strip_suffix", false) => "strip_suffix_char_slice",
                            ("trim_prefix", true) => "trim_prefix_char_arr",
                            ("trim_prefix", false) => "trim_prefix_char_slice",
                            ("trim_suffix", true) => "trim_suffix_char_arr",
                            ("trim_suffix", false) => "trim_suffix_char_slice",
                            ("trim_start_matches", true) => "trim_start_matches_char_arr",
                            ("trim_start_matches", false) => "trim_start_matches_char_slice",
                            ("trim_end_matches", true) => "trim_end_matches_char_arr",
                            ("trim_end_matches", false) => "trim_end_matches_char_slice",
                            ("trim_matches", true) => "trim_matches_char_arr",
                            ("trim_matches", false) => "trim_matches_char_slice",
                            ("split", true) => "split_char_arr",
                            ("split", false) => "split_char_slice",
                            ("rsplit", true) => "rsplit_char_arr",
                            ("rsplit", false) => "rsplit_char_slice",
                            ("split_inclusive", true) => "split_inclusive_char_arr",
                            ("split_inclusive", false) => "split_inclusive_char_slice",
                            ("split_terminator", true) => "split_terminator_char_arr",
                            ("split_terminator", false) => "split_terminator_char_slice",
                            ("split_once", true) => "split_once_char_arr",
                            ("split_once", false) => "split_once_char_slice",
                            ("rsplit_once", true) => "rsplit_once_char_arr",
                            ("rsplit_once", false) => "rsplit_once_char_slice",
                            ("match_indices", true) => "match_indices_char_arr",
                            ("match_indices", false) => "match_indices_char_slice",
                            _ => norm_method,
                        }
                    } else if matches!(
                        norm_method,
                        "find"
                            | "rfind"
                            | "contains"
                            | "matches"
                            | "match_indices"
                            | "starts_with"
                            | "ends_with"
                            | "strip_prefix"
                            | "strip_suffix"
                            | "trim_prefix"
                            | "trim_suffix"
                            | "trim_start_matches"
                            | "trim_end_matches"
                            | "trim_matches"
                            | "split_inclusive"
                            | "split_terminator"
                            | "rsplit_terminator"
                    ) && args.len() == 1
                        && arg0_ty == Some(TY_CHAR)
                    {
                        match norm_method {
                            "find" => "find_char",
                            "rfind" => "rfind_char",
                            "contains" => "contains_char",
                            "matches" => "matches_char",
                            "match_indices" => "match_indices_char",
                            "starts_with" => "starts_with_char",
                            "ends_with" => "ends_with_char",
                            "strip_prefix" => "strip_prefix_char",
                            "strip_suffix" => "strip_suffix_char",
                            "trim_prefix" => "trim_prefix_char",
                            "trim_suffix" => "trim_suffix_char",
                            "trim_start_matches" => "trim_start_matches_char",
                            "trim_end_matches" => "trim_end_matches_char",
                            "trim_matches" => "trim_matches_char",
                            "split_inclusive" => "split_inclusive_char",
                            "split_terminator" => "split_terminator_char",
                            "rsplit_terminator" => "rsplit_terminator_char",
                            _ => norm_method,
                        }
                    } else if matches!(
                        norm_method,
                        "split"
                            | "rsplit"
                            | "split_inclusive"
                            | "split_terminator"
                            | "rsplit_terminator"
                            | "split_once"
                            | "rsplit_once"
                    ) && arg_is_str
                    {
                        match norm_method {
                            "split" => "split_str",
                            "rsplit" => "rsplit_str",
                            "split_inclusive" => "split_inclusive_str",
                            "split_terminator" => "split_terminator_str",
                            "rsplit_terminator" => "rsplit_terminator_str",
                            "split_once" => "split_once_str",
                            "rsplit_once" => "rsplit_once_str",
                            _ => norm_method,
                        }
                    } else if matches!(norm_method, "splitn" | "rsplitn") && args.len() == 2 {
                        let a1_ty = self.quick_infer_expr_ty(&args[1]);
                        if expr_is_closure_like(&args[1])
                            || a1_ty.is_some_and(|t| {
                                self.sema.closures.contains_key(&t)
                                    || matches!(self.sema.types.get(t), TypeKind::FnPtr(_))
                            })
                        {
                            if norm_method == "rsplitn" {
                                "rsplitn_fn"
                            } else {
                                "splitn_fn"
                            }
                        } else if a1_ty == Some(TY_CHAR) {
                            if norm_method == "rsplitn" {
                                "rsplitn_char"
                            } else {
                                "splitn_char"
                            }
                        } else if let Some(a1t) = a1_ty
                            && {
                                let inner = self.sema.types.deref_inner(a1t).unwrap_or(a1t);
                                matches!(
                                    self.sema.types.get(inner),
                                    TypeKind::Array { elem: TY_CHAR, .. }
                                        | TypeKind::Slice(TY_CHAR)
                                )
                            }
                        {
                            let is_arr = matches!(
                                self.sema.types.get(a1t),
                                TypeKind::Array { elem: TY_CHAR, .. }
                            );
                            match (norm_method, is_arr) {
                                ("splitn", true) => "splitn_char_arr",
                                ("splitn", false) => "splitn_char_slice",
                                ("rsplitn", true) => "rsplitn_char_arr",
                                ("rsplitn", false) => "rsplitn_char_slice",
                                _ => norm_method,
                            }
                        } else {
                            norm_method
                        }
                    } else if norm_method == "strip_circumfix"
                        && args.len() == 2
                        && arg0_ty == Some(TY_CHAR)
                    {
                        "strip_circumfix_char"
                    } else if norm_method == "replace"
                        && args.len() == 2
                        && arg0_ty == Some(TY_CHAR)
                    {
                        "replace_char"
                    } else if norm_method == "replace"
                        && args.len() == 2
                        && arg0_ty.is_some_and(|t| {
                            let inner = self.sema.types.deref_inner(t).unwrap_or(t);
                            matches!(
                                self.sema.types.get(inner),
                                TypeKind::Array { elem: TY_CHAR, .. } | TypeKind::Slice(TY_CHAR)
                            )
                        })
                    {
                        let mut patched_args;
                        let call_args: &[Expr] = if arg0_ty.is_some_and(|t| {
                            matches!(
                                self.sema.types.get(t),
                                TypeKind::Array { elem: TY_CHAR, .. }
                            )
                        }) {
                            patched_args = args.to_vec();
                            let a0 = patched_args[0].clone();
                            patched_args[0] = Expr {
                                kind: ExprKind::Unary {
                                    op: UnaryOp::AddrOf,
                                    expr: Box::new(a0),
                                },
                                span: args[0].span,
                            };
                            &patched_args
                        } else {
                            args
                        };
                        return self
                            .call_core_helper(
                                "str",
                                "replace_chars",
                                ty_args,
                                recv,
                                call_args,
                                expected,
                                span,
                            )
                            .map(Some);
                    } else if norm_method == "replacen"
                        && args.len() == 3
                        && arg0_ty == Some(TY_CHAR)
                    {
                        "replacen_char"
                    } else if norm_method == "replace"
                        && args.len() == 2
                        && (expr_is_closure_like(&args[0])
                            || arg0_ty.is_some_and(|t| {
                                self.sema.closures.contains_key(&t)
                                    || matches!(self.sema.types.get(t), TypeKind::FnPtr(_))
                            }))
                    {
                        "replace_fn"
                    } else {
                        norm_method
                    };
                    let eff_exp = if helper_name == "parse"
                        && expected.is_none()
                        && ty_args.is_empty()
                        && let Some(ok_t) = self.try_ok_hint
                        && let Some(res_gid) = self.sema.core_result_gid()
                    {
                        self.sema
                            .instantiate_generic_type_mono(
                                res_gid,
                                vec![MonoArg::Type(ok_t), MonoArg::Type(TY_UNIT)],
                                span,
                            )
                            .ok()
                    } else {
                        expected
                    };
                    return self
                        .call_core_helper("str", helper_name, ty_args, recv, args, eff_exp, span)
                        .map(Some);
                }
                "get" | "get_unchecked" | "get_mut" | "get_unchecked_mut"
                    if self.sema.types.is_str_ref(rty)
                        && args.len() == 1
                        && (!matches!(method, "get_mut" | "get_unchecked_mut")
                            || matches!(
                                self.sema.types.get(rty),
                                TypeKind::Ref { mutable: true, .. }
                            )) =>
                {
                    let is_mut = matches!(method, "get_mut" | "get_unchecked_mut");
                    let is_unchecked = matches!(method, "get_unchecked" | "get_unchecked_mut");
                    if let Some(ranged) = self.try_slice_range_get(
                        recv.clone(),
                        TY_U8,
                        &args[0],
                        is_mut,
                        is_unchecked,
                        span,
                    )? {
                        return Ok(Some(ranged));
                    }
                }
                "iter_mut"
                | "reverse"
                | "swap"
                | "copy_from_slice"
                | "clone_from_slice"
                | "write_copy_of_slice"
                | "write_clone_of_slice"
                | "assume_init_drop"
                | "copy_within"
                | "fill"
                | "fill_with"
                | "sort"
                | "sort_by"
                | "sort_by_key"
                | "sort_by_cached_key"
                | "sort_unstable"
                | "sort_unstable_by"
                | "sort_unstable_by_key"
                | "select_nth_unstable"
                | "select_nth_unstable_by"
                | "select_nth_unstable_by_key"
                | "partition_dedup"
                | "partition_dedup_by"
                | "partition_dedup_by_key"
                | "rotate_left"
                | "rotate_right"
                | "first_mut"
                | "last_mut"
                | "split_first_mut"
                | "split_last_mut"
                | "split_at_mut"
                | "split_at_mut_checked"
                | "split_at_mut_unchecked"
                | "split_mut"
                | "splitn_mut"
                | "rsplitn_mut"
                | "align_to_mut"
                | "get_mut"
                | "get_unchecked_mut"
                | "get_disjoint_mut"
                | "get_disjoint_unchecked_mut"
                | "chunk_by_mut"
                | "chunks_mut"
                | "chunks_exact_mut"
                | "rchunks_mut"
                | "rchunks_exact_mut"
                | "as_chunks_mut"
                | "as_rchunks_mut"
                | "first_chunk_mut"
                | "last_chunk_mut"
                | "split_first_chunk_mut"
                | "split_last_chunk_mut"
                | "as_flattened_mut"
                | "as_array_mut"
                | "as_mut_array"
                | "as_mut_ptr_range"
                    if !self.sema.types.is_str_ref(rty) =>
                {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(true, sl);
                    let sl_expr = self.coerce_expr(recv, sl_ref)?;
                    if matches!(method, "get_mut" | "get_unchecked_mut")
                        && args.len() == 1
                        && let Some(ranged) = self.try_slice_range_get(
                            sl_expr.clone(),
                            elem,
                            &args[0],
                            true,
                            method == "get_unchecked_mut",
                            span,
                        )?
                    {
                        return Ok(Some(ranged));
                    }
                    if matches!(method, "get_disjoint_mut" | "get_disjoint_unchecked_mut")
                        && args.len() == 1
                    {
                        let is_usize_arr = match &args[0].kind {
                            ExprKind::Array(es) if !es.is_empty() => es.iter().all(|e| {
                                !matches!(e.kind, ExprKind::Range { .. })
                                    && self
                                        .quick_infer_expr_ty(e)
                                        .is_none_or(|t| self.sema.types.is_int(t))
                            }),
                            ExprKind::ArrayRepeat { value, .. } => {
                                !matches!(value.kind, ExprKind::Range { .. })
                                    && self
                                        .quick_infer_expr_ty(value)
                                        .is_none_or(|t| self.sema.types.is_int(t))
                            }
                            _ => self.quick_infer_expr_ty(&args[0]).is_some_and(|at| {
                                matches!(
                                    self.sema.types.get(at),
                                    TypeKind::Array { elem: TY_USIZE, .. }
                                )
                            }),
                        };
                        if is_usize_arr {
                            let helper = if method == "get_disjoint_unchecked_mut" {
                                "get_disjoint_unchecked_mut_indices"
                            } else {
                                "get_disjoint_mut_indices"
                            };
                            return self
                                .call_core_helper(
                                    "slice", helper, ty_args, sl_expr, args, expected, span,
                                )
                                .map(Some);
                        }
                    }
                    return self
                        .call_core_helper("slice", method, ty_args, sl_expr, args, expected, span)
                        .map(Some);
                }
                "into_iter" if args.is_empty() && !self.sema.types.is_str_ref(rty) => {
                    let is_mut = matches!(
                        self.sema.types.get(rty),
                        TypeKind::Ref { mutable: true, .. }
                    );
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(is_mut, sl);
                    let sl_expr = self.coerce_expr(recv, sl_ref)?;
                    let helper = if is_mut { "iter_mut" } else { "iter" };
                    return self
                        .call_core_helper("slice", helper, ty_args, sl_expr, args, expected, span)
                        .map(Some);
                }
                "try_into" if args.is_empty() && !self.sema.types.is_str_ref(rty) => {
                    if let Some(exp_ty) = expected
                        && let Some(res_expr) =
                            self.try_slice_try_into_array(recv.clone(), elem, exp_ty, span)?
                    {
                        return Ok(Some(res_expr));
                    }
                }
                "first"
                | "last"
                | "split_first"
                | "split_last"
                | "get"
                | "get_unchecked"
                | "iter"
                | "windows"
                | "array_windows"
                | "chunks"
                | "chunks_exact"
                | "rchunks"
                | "rchunks_exact"
                | "contains"
                | "starts_with"
                | "ends_with"
                | "strip_prefix"
                | "strip_suffix"
                | "eq_ignore_ascii_case"
                | "as_chunks"
                | "as_rchunks"
                | "as_flattened"
                | "as_array"
                | "as_ptr_range"
                | "trim_ascii"
                | "trim_ascii_start"
                | "trim_ascii_end"
                | "split_at"
                | "split_at_checked"
                | "split_at_unchecked"
                | "is_ascii"
                | "binary_search"
                | "binary_search_by"
                | "binary_search_by_key"
                | "is_sorted"
                | "is_sorted_by"
                | "is_sorted_by_key"
                | "partition_point"
                | "first_chunk"
                | "last_chunk"
                | "split_first_chunk"
                | "split_last_chunk"
                | "split"
                | "rsplit"
                | "splitn"
                | "rsplitn"
                | "align_to"
                | "utf8_chunks"
                | "split_inclusive"
                | "chunk_by"
                | "concat"
                | "repeat"
                | "to_vec"
                | "join"
                    if !self.sema.types.is_str_ref(rty) =>
                {
                    let sl = self.sema.types.intern_slice(elem);
                    let sl_ref = self.sema.types.intern_ref(false, sl);
                    let sl_expr = self.coerce_expr(recv, sl_ref)?;
                    if matches!(method, "get" | "get_unchecked")
                        && args.len() == 1
                        && let Some(ranged) = self.try_slice_range_get(
                            sl_expr.clone(),
                            elem,
                            &args[0],
                            false,
                            method == "get_unchecked",
                            span,
                        )?
                    {
                        return Ok(Some(ranged));
                    }
                    if matches!(method, "get" | "get_unchecked")
                        && args.len() == 1
                        && let Some(arg_ty) = self.quick_infer_expr_ty(&args[0])
                        && !self.sema.types.is_int(arg_ty)
                        && !self
                            .sema
                            .mono_type_origin
                            .get(&arg_ty)
                            .is_some_and(|(gid, _)| {
                                matches!(
                                    self.sema.generic_types[gid.0 as usize].name.as_str(),
                                    "Range"
                                        | "RangeFrom"
                                        | "RangeTo"
                                        | "RangeInclusive"
                                        | "RangeToInclusive"
                                )
                            })
                        && !matches!(
                            self.sema.types.get(arg_ty),
                            TypeKind::Struct(st) if st.name == "RangeFull"
                        )
                        && (self
                            .sema
                            .find_trait_impl_method(rty, method, None)
                            .is_some()
                            || self.sema.types.deref_inner(rty).is_some_and(|d| {
                                self.sema.find_trait_impl_method(d, method, None).is_some()
                            }))
                    {
                        return Ok(None);
                    }
                    let helper_name = if method == "join" && args.len() == 1 && {
                        let arg_ty = self.quick_infer_expr_ty(&args[0]);
                        let is_os = |t: TypeId| {
                            let d = self.sema.types.deref_inner(t).unwrap_or(t);
                            matches!(
                                self.sema.types.get(d),
                                TypeKind::Struct(st)
                                    if st.name == "OsStr" || st.name == "OsString"
                            )
                        };
                        is_os(elem) || arg_ty.is_some_and(is_os)
                    } {
                        "join_os_str"
                    } else {
                        method
                    };
                    return self
                        .call_core_helper(
                            "slice",
                            helper_name,
                            ty_args,
                            sl_expr,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
                _ => {}
            }
        }

        // Raw pointer methods available on BOTH thin and fat raw pointers (`*const [T]`, `*mut [T]`).
        let mut ptr_recv = recv.clone();
        let mut ptr_rty = rty;
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(ptr_rty).clone() {
            if matches!(
                self.sema.types.get(inner),
                TypeKind::Ptr { .. } | TypeKind::Ref { .. }
            ) {
                ptr_recv = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(ptr_recv),
                    },
                    ty: inner,
                    span,
                };
                ptr_rty = inner;
            } else {
                break;
            }
        }
        if let TypeKind::Ptr { mutable, inner } = self.sema.types.get(ptr_rty).clone() {
            let recv = ptr_recv.clone();
            match method {
                "cast" if args.is_empty() => {
                    let target_inner = if let Some(ga) = ty_args.first() {
                        Some(self.sema.eval_generic_type_arg(
                            ga,
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?)
                    } else {
                        expected
                            .and_then(|e| self.sema.types.deref_inner(e))
                            .or(Some(TY_U8))
                    };
                    if let Some(ti) = target_inner {
                        let pt = self.sema.types.intern_ptr(mutable, ti);
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(recv),
                            },
                            ty: pt,
                            span,
                        }));
                    }
                }
                "cast_const" if args.is_empty() => {
                    let pt = self.sema.types.intern_ptr(false, inner);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: pt,
                        span,
                    }));
                }
                "cast_mut" if args.is_empty() => {
                    let pt = self.sema.types.intern_ptr(true, inner);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: pt,
                        span,
                    }));
                }
                "byte_add"
                | "byte_sub"
                | "byte_offset"
                | "wrapping_byte_add"
                | "wrapping_byte_sub"
                | "wrapping_byte_offset"
                    if args.len() == 1
                        && matches!(self.sema.types.get(inner), TypeKind::Slice(_)) =>
                {
                    let TypeKind::Slice(elem_ty) = *self.sema.types.get(inner) else {
                        unreachable!()
                    };
                    let is_signed_idx = method.ends_with("offset");
                    let idx_ty = if is_signed_idx { TY_ISIZE } else { TY_USIZE };
                    let idx = self.check_expr(&args[0], Some(idx_ty))?;
                    let idx = self.coerce_expr(idx, idx_ty)?;
                    let bin = if method.ends_with("sub") {
                        BinOpKind::Sub
                    } else {
                        BinOpKind::Add
                    };
                    let pid =
                        self.alloc_local(String::from("__fat_ptr"), ptr_rty, false, false, span);
                    let pref = HirExpr {
                        kind: HirExprKind::Local(pid),
                        ty: ptr_rty,
                        span,
                    };
                    let thin_elem_ptr = self.sema.types.intern_ptr(mutable, elem_ty);
                    let raw_ptr = HirExpr {
                        kind: HirExprKind::SlicePtr(Box::new(pref.clone())),
                        ty: thin_elem_ptr,
                        span,
                    };
                    let base_int = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(raw_ptr),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let off_int = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(idx),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let next_int = HirExpr {
                        kind: HirExprKind::Binary {
                            op: bin,
                            lhs: Box::new(base_int),
                            rhs: Box::new(off_int),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let new_thin = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(next_int),
                        },
                        ty: thin_elem_ptr,
                        span,
                    };
                    let len = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(pref)),
                        ty: TY_USIZE,
                        span,
                    };
                    let fat = HirExpr {
                        kind: HirExprKind::MakeSlice {
                            ptr: Box::new(new_thin),
                            len: Box::new(len),
                        },
                        ty: ptr_rty,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts: vec![HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: pid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: ptr_rty,
                                        span,
                                    },
                                    init: Some(recv),
                                    span,
                                }],
                                tail: Some(Box::new(fat)),
                                ty: ptr_rty,
                                span,
                            },
                        },
                        ty: ptr_rty,
                        span,
                    }));
                }
                "is_aligned" if args.is_empty() => {
                    let addr = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    let mask = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Sub,
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::AlignOf(inner),
                                ty: TY_USIZE,
                                span,
                            }),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(1),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    let rem = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::BitAnd,
                            lhs: Box::new(addr),
                            rhs: Box::new(mask),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Eq,
                            lhs: Box::new(rem),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(0),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_BOOL,
                        span,
                    }));
                }
                "is_aligned_to" if args.len() == 1 => {
                    let align_e = self.check_expr(&args[0], Some(TY_USIZE))?;
                    let align_e = self.coerce_expr(align_e, TY_USIZE)?;
                    let thin = if self.sema.types.is_fat_ptr(rty) {
                        let u8p = self.sema.types.intern_ptr(false, TY_U8);
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(recv),
                            },
                            ty: u8p,
                            span,
                        }
                    } else {
                        recv
                    };
                    let addr = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(thin),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    let mask = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Sub,
                            lhs: Box::new(align_e),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(1),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    let rem = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::BitAnd,
                            lhs: Box::new(addr),
                            rhs: Box::new(mask),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Eq,
                            lhs: Box::new(rem),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(0),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_BOOL,
                        span,
                    }));
                }
                "is_null" if args.is_empty() => {
                    let thin = if self.sema.types.is_fat_ptr(rty) {
                        let u8p = self.sema.types.intern_ptr(false, TY_U8);
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(recv),
                            },
                            ty: u8p,
                            span,
                        }
                    } else {
                        recv
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Eq,
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(thin),
                                },
                                ty: TY_USIZE,
                                span,
                            }),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(0),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: TY_BOOL,
                        span,
                    }));
                }
                "as_ref" | "as_mut" if args.is_empty() && (method == "as_ref" || mutable) => {
                    let want_mut = method == "as_mut";
                    let ref_ty = self.sema.types.intern_ref(want_mut, inner);
                    if let Some(opt_gid) = self.sema.core_option_gid()
                        && let Ok(opt_ty) = self.sema.instantiate_generic_type_mono(
                            opt_gid,
                            vec![MonoArg::Type(ref_ty)],
                            span,
                        )
                        && let TypeKind::Enum(et) = self.sema.types.get(opt_ty).clone()
                        && let Some(none_idx) = et.variants.iter().position(|v| v.name == "None")
                        && let Some(some_idx) = et.variants.iter().position(|v| v.name == "Some")
                    {
                        let lid =
                            self.alloc_local(String::from("__ptr_ar"), ptr_rty, false, false, span);
                        let lref = HirExpr {
                            kind: HirExprKind::Local(lid),
                            ty: ptr_rty,
                            span,
                        };
                        let thin = if self.sema.types.is_fat_ptr(ptr_rty) {
                            let u8p = self.sema.types.intern_ptr(false, TY_U8);
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(lref.clone()),
                                },
                                ty: u8p,
                                span,
                            }
                        } else {
                            lref.clone()
                        };
                        let is_null = HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Eq,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(thin),
                                    },
                                    ty: TY_USIZE,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(0),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_BOOL,
                            span,
                        };
                        let deref_ref = HirExpr {
                            kind: HirExprKind::Unary {
                                op: if want_mut {
                                    UnaryOp::AddrOfMut
                                } else {
                                    UnaryOp::AddrOf
                                },
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: Box::new(lref),
                                    },
                                    ty: inner,
                                    span,
                                }),
                            },
                            ty: ref_ty,
                            span,
                        };
                        let none_expr = HirExpr {
                            kind: HirExprKind::EnumInit {
                                variant_idx: none_idx,
                                discriminant: et.variants[none_idx].discriminant,
                                fields: Vec::new(),
                            },
                            ty: opt_ty,
                            span,
                        };
                        let some_expr = HirExpr {
                            kind: HirExprKind::EnumInit {
                                variant_idx: some_idx,
                                discriminant: et.variants[some_idx].discriminant,
                                fields: vec![(0, deref_ref)],
                            },
                            ty: opt_ty,
                            span,
                        };
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts: vec![HirStmt::Let {
                                        pat: HirPat {
                                            kind: HirPatKind::Binding {
                                                local: lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: ptr_rty,
                                            span,
                                        },
                                        init: Some(recv),
                                        span,
                                    }],
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::If {
                                            cond: Box::new(is_null),
                                            then_blk: HirBlock {
                                                stmts: Vec::new(),
                                                tail: Some(Box::new(none_expr)),
                                                ty: opt_ty,
                                                span,
                                            },
                                            else_expr: Some(Box::new(some_expr)),
                                        },
                                        ty: opt_ty,
                                        span,
                                    })),
                                    ty: opt_ty,
                                    span,
                                },
                            },
                            ty: opt_ty,
                            span,
                        }));
                    }
                }
                _ => {}
            }
        }

        // Thin raw pointer methods.
        if let TypeKind::Ptr { mutable, inner } = self.sema.types.get(ptr_rty).clone()
            && !self.sema.types.is_unsized(inner)
        {
            let recv = ptr_recv;
            let rty = ptr_rty;
            match method {
                "addr" | "expose_provenance" | "expose_addr" if args.is_empty() => {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: TY_USIZE,
                        span,
                    }));
                }
                "with_addr" if args.len() == 1 => {
                    let addr = self.check_expr(&args[0], Some(TY_USIZE))?;
                    let addr = self.coerce_expr(addr, TY_USIZE)?;
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(addr),
                        },
                        ty: rty,
                        span,
                    }));
                }
                "map_addr" if args.len() == 1 => {
                    let addr = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: TY_USIZE,
                        span,
                    };
                    let f_exp = self.sema.types.intern_fn_ptr(FnPtrType {
                        params: vec![TY_USIZE],
                        ret: TY_USIZE,
                        is_c_abi: false,
                        is_variadic: false,
                    });
                    let saved = self.expected_closure_sig.take();
                    self.expected_closure_sig = Some((vec![TY_USIZE], Some(TY_USIZE)));
                    let f_res = self.check_expr(&args[0], Some(f_exp));
                    self.expected_closure_sig = saved;
                    let f_hir = f_res?;
                    let new_addr = if let Some(cinfo) = self.sema.closures.get(&f_hir.ty).cloned() {
                        HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: cinfo.call_fn,
                                args: vec![f_hir, addr],
                            },
                            ty: TY_USIZE,
                            span,
                        }
                    } else {
                        HirExpr {
                            kind: HirExprKind::CallIndirect {
                                callee: Box::new(f_hir),
                                args: vec![addr],
                            },
                            ty: TY_USIZE,
                            span,
                        }
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(new_addr),
                        },
                        ty: rty,
                        span,
                    }));
                }
                "as_ref_unchecked" if args.is_empty() => {
                    let ref_ty = self.sema.types.intern_ref(false, inner);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOf,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(recv),
                                },
                                ty: inner,
                                span,
                            }),
                        },
                        ty: ref_ty,
                        span,
                    }));
                }
                "as_mut_unchecked" if mutable && args.is_empty() => {
                    let ref_ty = self.sema.types.intern_ref(true, inner);
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::AddrOfMut,
                            expr: Box::new(HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(recv),
                                },
                                ty: inner,
                                span,
                            }),
                        },
                        ty: ref_ty,
                        span,
                    }));
                }
                "read" | "read_unaligned" | "read_volatile" if args.is_empty() => {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(recv),
                        },
                        ty: inner,
                        span,
                    }));
                }
                "drop_in_place" if args.is_empty() && mutable => {
                    if let Some(dfid) = self.sema.get_or_create_drop_glue(inner, span)? {
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: dfid,
                                args: vec![recv],
                            },
                            ty: TY_UNIT,
                            span,
                        }));
                    }
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts: vec![HirStmt::Expr { expr: recv, span }],
                                tail: None,
                                ty: TY_UNIT,
                                span,
                            },
                        },
                        ty: TY_UNIT,
                        span,
                    }));
                }
                "write" | "write_unaligned" | "write_volatile" if args.len() == 1 => {
                    let v = self.check_expr(&args[0], Some(inner))?;
                    let v = self.coerce_expr(v, inner)?;
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::PtrWrite {
                            dst: Box::new(recv),
                            val: Box::new(v),
                            unaligned: method == "write_unaligned",
                        },
                        ty: TY_UNIT,
                        span,
                    }));
                }
                "replace" if mutable && args.len() == 1 => {
                    return self
                        .call_core_helper("ptr", "replace", ty_args, recv, args, expected, span)
                        .map(Some);
                }
                "swap" if mutable && args.len() == 1 => {
                    return self
                        .call_core_helper("ptr", "swap", ty_args, recv, args, expected, span)
                        .map(Some);
                }
                "add"
                | "sub"
                | "offset"
                | "wrapping_add"
                | "wrapping_sub"
                | "wrapping_offset"
                | "byte_add"
                | "byte_sub"
                | "byte_offset"
                | "wrapping_byte_add"
                | "wrapping_byte_sub"
                | "wrapping_byte_offset"
                    if args.len() == 1 =>
                {
                    let is_signed_idx = method.ends_with("offset");
                    let is_byte = method.contains("byte_");
                    let idx_ty = if is_signed_idx { TY_ISIZE } else { TY_USIZE };
                    let idx = self.check_expr(&args[0], Some(idx_ty))?;
                    let idx = self.coerce_expr(idx, idx_ty)?;
                    let esz_expr = if is_byte {
                        HirExpr {
                            kind: HirExprKind::IntLit(1),
                            ty: TY_ISIZE,
                            span,
                        }
                    } else {
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(HirExpr {
                                    kind: HirExprKind::SizeOf(inner),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_ISIZE,
                            span,
                        }
                    };
                    let byte_off = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Mul,
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(idx),
                                },
                                ty: TY_ISIZE,
                                span,
                            }),
                            rhs: Box::new(esz_expr),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let bin = if method.ends_with("sub") {
                        BinOpKind::Sub
                    } else {
                        BinOpKind::Add
                    };
                    let base_int = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let next_int = HirExpr {
                        kind: HirExprKind::Binary {
                            op: bin,
                            lhs: Box::new(base_int),
                            rhs: Box::new(byte_off),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(next_int),
                        },
                        ty: rty,
                        span,
                    }));
                }
                "offset_from"
                | "offset_from_unsigned"
                | "byte_offset_from"
                | "byte_offset_from_unsigned"
                | "sub_ptr"
                    if args.len() == 1 =>
                {
                    let is_byte = method.starts_with("byte_");
                    let origin_exp = if is_byte { None } else { Some(rty) };
                    let mut origin = self.check_expr(&args[0], origin_exp)?;
                    if let TypeKind::Ref {
                        inner: ref_inner, ..
                    } = self.sema.types.get(origin.ty).clone()
                    {
                        let ptr_ty = self.sema.types.intern_ptr(false, ref_inner);
                        origin = HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(origin),
                            },
                            ty: ptr_ty,
                            span,
                        };
                    }
                    let a_int = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let b_int = HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(origin),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let diff = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::Sub,
                            lhs: Box::new(a_int),
                            rhs: Box::new(b_int),
                        },
                        ty: TY_ISIZE,
                        span,
                    };
                    let scaled = if is_byte {
                        diff
                    } else if !self.sema.async_layouts_finalized
                        && self.sema.type_contains_async_future(inner)
                    {
                        HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Div,
                                lhs: Box::new(diff),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(HirExpr {
                                            kind: HirExprKind::SizeOf(inner),
                                            ty: TY_USIZE,
                                            span,
                                        }),
                                    },
                                    ty: TY_ISIZE,
                                    span,
                                }),
                            },
                            ty: TY_ISIZE,
                            span,
                        }
                    } else {
                        let esz = (self.sema.types.size_of(inner) as i128).max(1);
                        if esz == 1 {
                            diff
                        } else {
                            HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Div,
                                    lhs: Box::new(diff),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(esz),
                                        ty: TY_ISIZE,
                                        span,
                                    }),
                                },
                                ty: TY_ISIZE,
                                span,
                            }
                        }
                    };
                    if matches!(
                        method,
                        "sub_ptr" | "offset_from_unsigned" | "byte_offset_from_unsigned"
                    ) {
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(scaled),
                            },
                            ty: TY_USIZE,
                            span,
                        }));
                    }
                    return Ok(Some(scaled));
                }
                "write_bytes" if mutable && args.len() == 2 => {
                    return self
                        .call_core_helper("ptr", "write_bytes", ty_args, recv, args, expected, span)
                        .map(Some);
                }
                "copy_to" | "copy_to_nonoverlapping" if args.len() == 2 => {
                    let helper = if method == "copy_to_nonoverlapping" {
                        "copy_nonoverlapping"
                    } else {
                        "copy"
                    };
                    let const_ptr = if mutable {
                        let cpt = self.sema.types.intern_ptr(false, inner);
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(recv),
                            },
                            ty: cpt,
                            span,
                        }
                    } else {
                        recv
                    };
                    return self
                        .call_core_helper("ptr", helper, ty_args, const_ptr, args, expected, span)
                        .map(Some);
                }
                "copy_from" | "copy_from_nonoverlapping" if mutable && args.len() == 2 => {
                    let helper = if method == "copy_from_nonoverlapping" {
                        "__copy_from_nonoverlapping"
                    } else {
                        "__copy_from"
                    };
                    return self
                        .call_core_helper("ptr", helper, ty_args, recv, args, expected, span)
                        .map(Some);
                }
                "align_offset" if args.len() == 1 => {
                    let const_ptr = if mutable {
                        let cpt = self.sema.types.intern_ptr(false, inner);
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(recv),
                            },
                            ty: cpt,
                            span,
                        }
                    } else {
                        recv
                    };
                    return self
                        .call_core_helper(
                            "ptr",
                            "__align_offset",
                            ty_args,
                            const_ptr,
                            args,
                            expected,
                            span,
                        )
                        .map(Some);
                }
                _ => {}
            }
        }

        Ok(None)
    }

    pub(super) fn is_builtin_primitive_assoc_method(method: &str) -> bool {
        matches!(
            method,
            "checked_sub"
                | "checked_add"
                | "to_le_bytes"
                | "to_be_bytes"
                | "to_ne_bytes"
                | "escape_ascii"
                | "cast_signed"
                | "cast_unsigned"
                | "bit_width"
                | "strict_div"
                | "strict_rem"
                | "strict_shl"
                | "strict_shr"
                | "unchecked_div"
                | "unchecked_rem"
                | "unchecked_shl"
                | "unchecked_shr"
                | "wrapping_add"
                | "strict_add"
                | "unchecked_add"
                | "wrapping_sub"
                | "strict_sub"
                | "unchecked_sub"
                | "wrapping_mul"
                | "strict_mul"
                | "unchecked_mul"
                | "wrapping_neg"
                | "strict_neg"
                | "unchecked_neg"
                | "saturating_add"
                | "saturating_sub"
                | "abs"
                | "strict_abs"
                | "min"
                | "max"
                | "count_ones"
                | "leading_zeros"
                | "trailing_zeros"
                | "swap_bytes"
                | "rotate_left"
                | "rotate_right"
                | "to_int_unchecked"
                | "is_nan"
                | "classify"
                | "is_sign_negative"
                | "is_sign_positive"
                | "is_infinite"
                | "is_finite"
                | "signum"
                | "clamp"
                | "fract"
                | "round"
                | "round_ties_even"
                | "powf"
                | "powi"
                | "exp"
                | "ln"
                | "log2"
                | "log10"
                | "sin"
                | "cos"
                | "sin_cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
                | "atan2"
                | "sinh"
                | "cosh"
                | "tanh"
                | "asinh"
                | "acosh"
                | "atanh"
                | "cbrt"
                | "hypot"
                | "exp2"
                | "exp_m1"
                | "ln_1p"
                | "rem_euclid"
                | "div_euclid"
                | "sqrt"
                | "floor"
                | "ceil"
                | "trunc"
                | "copysign"
                | "mul_add"
                | "to_bits"
                | "from_bits"
        )
    }

    pub(super) fn try_builtin_primitive_method(
        &mut self,
        recv: &HirExpr,
        method: &str,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        if !ty_args.is_empty() && method != "to_int_unchecked" {
            return Ok(None);
        }
        let rty = recv.ty;
        if self.sema.types.is_int(rty) {
            if method == "into" && args.is_empty() {
                if let Some(exp) = expected
                    && self.sema.types.is_int(exp)
                {
                    return Ok(Some(if exp == rty {
                        recv.clone()
                    } else {
                        HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(recv.clone()),
                            },
                            ty: exp,
                            span,
                        }
                    }));
                }
                if expected.is_none() {
                    return Ok(Some(recv.clone()));
                }
                return Ok(None);
            }
            if (method == "checked_sub" || method == "checked_add") && args.len() == 1 {
                let prefer_trait_over_prim = !self.sema.subst_stack.is_empty()
                    && self.sema.types.is_int(rty)
                    && self.quick_infer_expr_ty(&args[0]).is_some_and(|a0_ty| {
                        a0_ty != rty
                            && self.sema.types.is_int(a0_ty)
                            && self
                                .sema
                                .find_trait_impl_method(rty, method, None)
                                .is_some_and(|(_, impl_subst, fdecl, _, fn_mod, _)| {
                                    let Some(FnParam::Typed { ty: pte, .. }) = fdecl.params.get(1)
                                    else {
                                        return false;
                                    };
                                    self.sema.push_subst(impl_subst);
                                    let pty = self.sema.resolve_type(pte, fn_mod, Some(rty)).ok();
                                    self.sema.pop_subst();
                                    pty == Some(a0_ty)
                                })
                    });
                if !prefer_trait_over_prim {
                    return self
                        .check_checked_int_op(recv, method == "checked_sub", &args[0], span)
                        .map(Some);
                }
            }
            if matches!(method, "to_le_bytes" | "to_be_bytes" | "to_ne_bytes") && args.is_empty() {
                let nbytes = self.sema.types.size_of(rty) as usize;
                let arr_ty = self.sema.types.intern_array(TY_U8, nbytes as u64);
                let lid = self.alloc_local(String::from("__int_b"), rty, false, false, span);
                let is_be = method == "to_be_bytes";
                let mut elems = Vec::with_capacity(nbytes);
                for i in 0..nbytes {
                    let shift = if is_be { (nbytes - 1 - i) * 8 } else { i * 8 };
                    let v_expr = HirExpr {
                        kind: HirExprKind::Local(lid),
                        ty: rty,
                        span,
                    };
                    let shifted = if shift == 0 {
                        v_expr
                    } else {
                        HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Shr,
                                lhs: Box::new(v_expr),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(shift as i128),
                                    ty: TY_U32,
                                    span,
                                }),
                            },
                            ty: rty,
                            span,
                        }
                    };
                    elems.push(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(shifted),
                        },
                        ty: TY_U8,
                        span,
                    });
                }
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: rty,
                                    span,
                                },
                                init: Some(recv.clone()),
                                span,
                            }],
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::ArrayInit(elems),
                                ty: arr_ty,
                                span,
                            })),
                            ty: arr_ty,
                            span,
                        },
                    },
                    ty: arr_ty,
                    span,
                }));
            }
            if method == "escape_ascii" && args.is_empty() && rty == TY_U8 {
                return self
                    .call_core_helper(
                        "ascii",
                        "escape_default",
                        &[],
                        recv.clone(),
                        args,
                        expected,
                        span,
                    )
                    .map(Some);
            }
            if matches!(method, "cast_signed" | "cast_unsigned")
                && args.is_empty()
                && let Some(ik) = self.sema.types.int_kind(rty)
            {
                let dst_ty = match (method, ik) {
                    ("cast_signed", IntKind::U8 | IntKind::I8) => TY_I8,
                    ("cast_signed", IntKind::U16 | IntKind::I16) => TY_I16,
                    ("cast_signed", IntKind::U32 | IntKind::I32) => TY_I32,
                    ("cast_signed", IntKind::U64 | IntKind::I64) => TY_I64,
                    ("cast_signed", IntKind::U128 | IntKind::I128) => TY_I128,
                    ("cast_signed", IntKind::Usize | IntKind::Isize) => TY_ISIZE,
                    ("cast_unsigned", IntKind::U8 | IntKind::I8) => TY_U8,
                    ("cast_unsigned", IntKind::U16 | IntKind::I16) => TY_U16,
                    ("cast_unsigned", IntKind::U32 | IntKind::I32) => TY_U32,
                    ("cast_unsigned", IntKind::U64 | IntKind::I64) => TY_U64,
                    ("cast_unsigned", IntKind::U128 | IntKind::I128) => TY_U128,
                    ("cast_unsigned", IntKind::Usize | IntKind::Isize) => TY_USIZE,
                    _ => rty,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(recv.clone()),
                    },
                    ty: dst_ty,
                    span,
                }));
            }
            if method == "bit_width" && args.is_empty() {
                let bits = (self.sema.types.size_of(rty) * 8) as i128;
                let lz = HirExpr {
                    kind: HirExprKind::BuiltinInt {
                        op: BuiltinIntOp::LeadingZeros,
                        lhs: Box::new(recv.clone()),
                        rhs: None,
                    },
                    ty: TY_U32,
                    span,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Sub,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::IntLit(bits),
                            ty: TY_U32,
                            span,
                        }),
                        rhs: Box::new(lz),
                    },
                    ty: TY_U32,
                    span,
                }));
            }
            if matches!(
                method,
                "strict_div"
                    | "strict_rem"
                    | "strict_shl"
                    | "strict_shr"
                    | "unchecked_div"
                    | "unchecked_rem"
                    | "unchecked_shl"
                    | "unchecked_shr"
            ) && args.len() == 1
            {
                let rhs_ty = if matches!(
                    method,
                    "strict_shl" | "strict_shr" | "unchecked_shl" | "unchecked_shr"
                ) {
                    TY_U32
                } else {
                    rty
                };
                let rhs = self.check_expr(&args[0], Some(rhs_ty))?;
                let rhs = self.coerce_expr(rhs, rhs_ty)?;
                let op = match method {
                    "strict_div" | "unchecked_div" => BinOpKind::Div,
                    "strict_rem" | "unchecked_rem" => BinOpKind::Rem,
                    "strict_shl" | "unchecked_shl" => BinOpKind::Shl,
                    _ => BinOpKind::Shr,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Binary {
                        op,
                        lhs: Box::new(recv.clone()),
                        rhs: Box::new(rhs),
                    },
                    ty: rty,
                    span,
                }));
            }
            let (op, ret_ty, need_arg, arg_ty) = match method {
                "wrapping_add" | "strict_add" | "unchecked_add" => {
                    (BuiltinIntOp::WrappingAdd, rty, true, rty)
                }
                "wrapping_sub" | "strict_sub" | "unchecked_sub" => {
                    (BuiltinIntOp::WrappingSub, rty, true, rty)
                }
                "wrapping_mul" | "strict_mul" | "unchecked_mul" => {
                    (BuiltinIntOp::WrappingMul, rty, true, rty)
                }
                "wrapping_neg" | "strict_neg" | "unchecked_neg" => {
                    (BuiltinIntOp::WrappingNeg, rty, false, rty)
                }
                "saturating_add" => (BuiltinIntOp::SaturatingAdd, rty, true, rty),
                "saturating_sub" => (BuiltinIntOp::SaturatingSub, rty, true, rty),
                "abs" | "strict_abs" => (BuiltinIntOp::Abs, rty, false, rty),
                "min" => (BuiltinIntOp::Min, rty, true, rty),
                "max" => (BuiltinIntOp::Max, rty, true, rty),
                "count_ones" => (BuiltinIntOp::CountOnes, TY_U32, false, rty),
                "leading_zeros" => (BuiltinIntOp::LeadingZeros, TY_U32, false, rty),
                "trailing_zeros" => (BuiltinIntOp::TrailingZeros, TY_U32, false, rty),
                "swap_bytes" => (BuiltinIntOp::SwapBytes, rty, false, rty),
                "rotate_left" => (BuiltinIntOp::RotateLeft, rty, true, TY_U32),
                "rotate_right" => (BuiltinIntOp::RotateRight, rty, true, TY_U32),
                _ => return Ok(None),
            };
            if need_arg
                && args.len() == 1
                && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                && !self.sema.types.is_int(aty)
                && self
                    .sema
                    .find_trait_impl_method(rty, method, None)
                    .is_some()
            {
                return Ok(None);
            }
            let rhs = if need_arg {
                if args.len() != 1 {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("method `{method}` expects 1 argument"),
                    ));
                }
                let a = self.check_expr(&args[0], Some(arg_ty))?;
                Some(Box::new(self.coerce_expr(a, arg_ty)?))
            } else {
                if !args.is_empty() {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("method `{method}` expects 0 arguments"),
                    ));
                }
                None
            };
            return Ok(Some(HirExpr {
                kind: HirExprKind::BuiltinInt {
                    op,
                    lhs: Box::new(recv.clone()),
                    rhs,
                },
                ty: ret_ty,
                span,
            }));
        }

        if let Some(fk) = self.sema.types.float_kind(rty) {
            if method == "to_int_unchecked" && args.is_empty() {
                let target_ty = if let Some(GenericArg::Type(te)) = ty_args.first()
                    && !super::ast_util::type_expr_has_infer(te)
                {
                    Some(self.sema.resolve_type(te, self.mod_id, self.self_ty)?)
                } else {
                    expected
                };
                if let Some(int_ty) = target_ty
                    && self.sema.types.is_int(int_ty)
                {
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Cast {
                            expr: Box::new(recv.clone()),
                        },
                        ty: int_ty,
                        span,
                    }));
                }
            }
            if method == "is_nan" && args.is_empty() {
                let lid = self.alloc_local(String::from("__fnan"), rty, false, false, span);
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: rty,
                                    span,
                                },
                                init: Some(recv.clone()),
                                span,
                            }],
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::Binary {
                                    op: BinOpKind::Ne,
                                    lhs: Box::new(HirExpr {
                                        kind: HirExprKind::Local(lid),
                                        ty: rty,
                                        span,
                                    }),
                                    rhs: Box::new(HirExpr {
                                        kind: HirExprKind::Local(lid),
                                        ty: rty,
                                        span,
                                    }),
                                },
                                ty: TY_BOOL,
                                span,
                            })),
                            ty: TY_BOOL,
                            span,
                        },
                    },
                    ty: TY_BOOL,
                    span,
                }));
            }
            if method == "classify" && args.is_empty() {
                let helper = if fk == FloatKind::F32 {
                    "classify_f32"
                } else {
                    "classify_f64"
                };
                return self
                    .call_core_helper("num", helper, &[], recv.clone(), args, None, span)
                    .map(Some);
            }
            if matches!(
                method,
                "is_sign_negative" | "is_sign_positive" | "signum" | "is_infinite" | "is_finite"
            ) && args.is_empty()
            {
                let bits_ty = if fk == FloatKind::F32 { TY_U32 } else { TY_U64 };
                let sign_mask: i128 = if fk == FloatKind::F32 {
                    0x8000_0000
                } else {
                    0x8000_0000_0000_0000u64 as i128
                };
                let exp_mask: i128 = if fk == FloatKind::F32 {
                    0x7f80_0000
                } else {
                    0x7ff0_0000_0000_0000u64 as i128
                };
                let abs_mask: i128 = if fk == FloatKind::F32 {
                    0x7fff_ffff
                } else {
                    0x7fff_ffff_ffff_ffffu64 as i128
                };
                let bits = HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::ToBits,
                        lhs: Box::new(recv.clone()),
                        rhs: None,
                    },
                    ty: bits_ty,
                    span,
                };
                if method == "is_sign_negative" || method == "is_sign_positive" {
                    let masked = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::BitAnd,
                            lhs: Box::new(bits),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(sign_mask),
                                ty: bits_ty,
                                span,
                            }),
                        },
                        ty: bits_ty,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: if method == "is_sign_negative" {
                                BinOpKind::Ne
                            } else {
                                BinOpKind::Eq
                            },
                            lhs: Box::new(masked),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(0),
                                ty: bits_ty,
                                span,
                            }),
                        },
                        ty: TY_BOOL,
                        span,
                    }));
                }
                if method == "is_infinite" || method == "is_finite" {
                    let abs_bits = HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::BitAnd,
                            lhs: Box::new(bits),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(abs_mask),
                                ty: bits_ty,
                                span,
                            }),
                        },
                        ty: bits_ty,
                        span,
                    };
                    return Ok(Some(HirExpr {
                        kind: HirExprKind::Binary {
                            op: if method == "is_infinite" {
                                BinOpKind::Eq
                            } else {
                                BinOpKind::Lt
                            },
                            lhs: Box::new(abs_bits),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(exp_mask),
                                ty: bits_ty,
                                span,
                            }),
                        },
                        ty: TY_BOOL,
                        span,
                    }));
                }
                let lid = self.alloc_local(String::from("__fsgn"), rty, false, false, span);
                let lref = HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: rty,
                    span,
                };
                let lbits = HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::ToBits,
                        lhs: Box::new(lref.clone()),
                        rhs: None,
                    },
                    ty: bits_ty,
                    span,
                };
                let is_nan = HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Ne,
                        lhs: Box::new(lref.clone()),
                        rhs: Box::new(lref.clone()),
                    },
                    ty: TY_BOOL,
                    span,
                };
                let is_neg = HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Ne,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::BitAnd,
                                lhs: Box::new(lbits),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(sign_mask),
                                    ty: bits_ty,
                                    span,
                                }),
                            },
                            ty: bits_ty,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::IntLit(0),
                            ty: bits_ty,
                            span,
                        }),
                    },
                    ty: TY_BOOL,
                    span,
                };
                let neg_or_pos = HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(is_neg),
                        then_blk: HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::FloatLit(-1.0),
                                ty: rty,
                                span,
                            })),
                            ty: rty,
                            span,
                        },
                        else_expr: Some(Box::new(HirExpr {
                            kind: HirExprKind::FloatLit(1.0),
                            ty: rty,
                            span,
                        })),
                    },
                    ty: rty,
                    span,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: rty,
                                    span,
                                },
                                init: Some(recv.clone()),
                                span,
                            }],
                            tail: Some(Box::new(HirExpr {
                                kind: HirExprKind::If {
                                    cond: Box::new(is_nan),
                                    then_blk: HirBlock {
                                        stmts: Vec::new(),
                                        tail: Some(Box::new(lref)),
                                        ty: rty,
                                        span,
                                    },
                                    else_expr: Some(Box::new(neg_or_pos)),
                                },
                                ty: rty,
                                span,
                            })),
                            ty: rty,
                            span,
                        },
                    },
                    ty: rty,
                    span,
                }));
            }
            if method == "clamp" {
                if args.len() != 2 {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "method `clamp` expects 2 arguments",
                    ));
                }
                let lo = self.check_expr(&args[0], Some(rty))?;
                let lo = self.coerce_expr(lo, rty)?;
                let hi = self.check_expr(&args[1], Some(rty))?;
                let hi = self.coerce_expr(hi, rty)?;
                let lid = self.alloc_local(String::from("__fclamp_x"), rty, false, false, span);
                let llo = self.alloc_local(String::from("__fclamp_lo"), rty, false, false, span);
                let lhi = self.alloc_local(String::from("__fclamp_hi"), rty, false, false, span);
                let rx = HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: rty,
                    span,
                };
                let rlo = HirExpr {
                    kind: HirExprKind::Local(llo),
                    ty: rty,
                    span,
                };
                let rhi = HirExpr {
                    kind: HirExprKind::Local(lhi),
                    ty: rty,
                    span,
                };
                let gt_hi = HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Gt,
                                lhs: Box::new(rx.clone()),
                                rhs: Box::new(rhi.clone()),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                        then_blk: HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(rhi)),
                            ty: rty,
                            span,
                        },
                        else_expr: Some(Box::new(rx.clone())),
                    },
                    ty: rty,
                    span,
                };
                let lt_lo = HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Lt,
                                lhs: Box::new(rx),
                                rhs: Box::new(rlo.clone()),
                            },
                            ty: TY_BOOL,
                            span,
                        }),
                        then_blk: HirBlock {
                            stmts: Vec::new(),
                            tail: Some(Box::new(rlo)),
                            ty: rty,
                            span,
                        },
                        else_expr: Some(Box::new(gt_hi)),
                    },
                    ty: rty,
                    span,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![
                                HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: rty,
                                        span,
                                    },
                                    init: Some(recv.clone()),
                                    span,
                                },
                                HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: llo,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: rty,
                                        span,
                                    },
                                    init: Some(lo),
                                    span,
                                },
                                HirStmt::Let {
                                    pat: HirPat {
                                        kind: HirPatKind::Binding {
                                            local: lhi,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: rty,
                                        span,
                                    },
                                    init: Some(hi),
                                    span,
                                },
                            ],
                            tail: Some(Box::new(lt_lo)),
                            ty: rty,
                            span,
                        },
                    },
                    ty: rty,
                    span,
                }));
            }
            if method == "fract" && args.is_empty() {
                let lid = self.alloc_local(String::from("__ffract_x"), rty, false, false, span);
                let rx = HirExpr {
                    kind: HirExprKind::Local(lid),
                    ty: rty,
                    span,
                };
                let tr = HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::Trunc,
                        lhs: Box::new(rx.clone()),
                        rhs: None,
                    },
                    ty: rty,
                    span,
                };
                let diff = HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Sub,
                        lhs: Box::new(rx),
                        rhs: Box::new(tr),
                    },
                    ty: rty,
                    span,
                };
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: vec![HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: lid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: rty,
                                    span,
                                },
                                init: Some(recv.clone()),
                                span,
                            }],
                            tail: Some(Box::new(diff)),
                            ty: rty,
                            span,
                        },
                    },
                    ty: rty,
                    span,
                }));
            }
            let libm_helper: Option<(&str, usize)> = match (method, fk) {
                ("round", FloatKind::F64) => Some(("round", 0)),
                ("round", FloatKind::F32) => Some(("roundf", 0)),
                ("round_ties_even", FloatKind::F64) => Some(("rint", 0)),
                ("round_ties_even", FloatKind::F32) => Some(("rintf", 0)),
                ("powf", FloatKind::F64) => Some(("pow", 1)),
                ("powf", FloatKind::F32) => Some(("powf", 1)),
                ("powi", FloatKind::F64) => Some(("powi_f64", 1)),
                ("powi", FloatKind::F32) => Some(("powi_f32", 1)),
                ("exp", FloatKind::F64) => Some(("exp", 0)),
                ("exp", FloatKind::F32) => Some(("expf", 0)),
                ("ln", FloatKind::F64) => Some(("log", 0)),
                ("ln", FloatKind::F32) => Some(("logf", 0)),
                ("log2", FloatKind::F64) => Some(("log2", 0)),
                ("log2", FloatKind::F32) => Some(("log2f", 0)),
                ("log10", FloatKind::F64) => Some(("log10", 0)),
                ("log10", FloatKind::F32) => Some(("log10f", 0)),
                ("sin", FloatKind::F64) => Some(("sin", 0)),
                ("sin", FloatKind::F32) => Some(("sinf", 0)),
                ("cos", FloatKind::F64) => Some(("cos", 0)),
                ("cos", FloatKind::F32) => Some(("cosf", 0)),
                ("tan", FloatKind::F64) => Some(("tan", 0)),
                ("tan", FloatKind::F32) => Some(("tanf", 0)),
                ("sin_cos", FloatKind::F64) => Some(("sin_cos_f64", 0)),
                ("sin_cos", FloatKind::F32) => Some(("sin_cos_f32", 0)),
                ("asin", FloatKind::F64) => Some(("asin", 0)),
                ("asin", FloatKind::F32) => Some(("asinf", 0)),
                ("acos", FloatKind::F64) => Some(("acos", 0)),
                ("acos", FloatKind::F32) => Some(("acosf", 0)),
                ("atan", FloatKind::F64) => Some(("atan", 0)),
                ("atan", FloatKind::F32) => Some(("atanf", 0)),
                ("atan2", FloatKind::F64) => Some(("atan2", 1)),
                ("atan2", FloatKind::F32) => Some(("atan2f", 1)),
                ("sinh", FloatKind::F64) => Some(("sinh", 0)),
                ("sinh", FloatKind::F32) => Some(("sinhf", 0)),
                ("cosh", FloatKind::F64) => Some(("cosh", 0)),
                ("cosh", FloatKind::F32) => Some(("coshf", 0)),
                ("tanh", FloatKind::F64) => Some(("tanh", 0)),
                ("tanh", FloatKind::F32) => Some(("tanhf", 0)),
                ("asinh", FloatKind::F64) => Some(("asinh", 0)),
                ("asinh", FloatKind::F32) => Some(("asinhf", 0)),
                ("acosh", FloatKind::F64) => Some(("acosh", 0)),
                ("acosh", FloatKind::F32) => Some(("acoshf", 0)),
                ("atanh", FloatKind::F64) => Some(("atanh", 0)),
                ("atanh", FloatKind::F32) => Some(("atanhf", 0)),
                ("cbrt", FloatKind::F64) => Some(("cbrt", 0)),
                ("cbrt", FloatKind::F32) => Some(("cbrtf", 0)),
                ("hypot", FloatKind::F64) => Some(("hypot", 1)),
                ("hypot", FloatKind::F32) => Some(("hypotf", 1)),
                ("exp2", FloatKind::F64) => Some(("exp2", 0)),
                ("exp2", FloatKind::F32) => Some(("exp2f", 0)),
                ("exp_m1", FloatKind::F64) => Some(("expm1", 0)),
                ("exp_m1", FloatKind::F32) => Some(("expm1f", 0)),
                ("ln_1p", FloatKind::F64) => Some(("log1p", 0)),
                ("ln_1p", FloatKind::F32) => Some(("log1pf", 0)),
                ("mul_add", FloatKind::F64) => Some(("fma", 2)),
                ("mul_add", FloatKind::F32) => Some(("fmaf", 2)),
                ("rem_euclid", FloatKind::F64) => Some(("rem_euclid_f64", 1)),
                ("rem_euclid", FloatKind::F32) => Some(("rem_euclid_f32", 1)),
                ("div_euclid", FloatKind::F64) => Some(("div_euclid_f64", 1)),
                ("div_euclid", FloatKind::F32) => Some(("div_euclid_f32", 1)),
                _ => None,
            };
            if let Some((hname, nargs)) = libm_helper
                && args.len() == nargs
            {
                return self
                    .call_core_helper("__fmath", hname, &[], recv.clone(), args, expected, span)
                    .map(Some);
            }
            if method == "recip" && args.is_empty() {
                return Ok(Some(HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Div,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::FloatLit(1.0),
                            ty: rty,
                            span,
                        }),
                        rhs: Box::new(recv.clone()),
                    },
                    ty: rty,
                    span,
                }));
            }
            let (op, ret_ty, need_arg) = match method {
                "abs" => (BuiltinFloatOp::Abs, rty, false),
                "sqrt" => (BuiltinFloatOp::Sqrt, rty, false),
                "floor" => (BuiltinFloatOp::Floor, rty, false),
                "ceil" => (BuiltinFloatOp::Ceil, rty, false),
                "trunc" => (BuiltinFloatOp::Trunc, rty, false),
                "min" => (BuiltinFloatOp::Min, rty, true),
                "max" => (BuiltinFloatOp::Max, rty, true),
                "to_bits" => (
                    BuiltinFloatOp::ToBits,
                    if fk == FloatKind::F32 { TY_U32 } else { TY_U64 },
                    false,
                ),
                _ => return Ok(None),
            };
            let rhs = if need_arg {
                if args.len() != 1 {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("method `{method}` expects 1 argument"),
                    ));
                }
                let a = self.check_expr(&args[0], Some(rty))?;
                Some(Box::new(self.coerce_expr(a, rty)?))
            } else {
                if !args.is_empty() {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("method `{method}` expects 0 arguments"),
                    ));
                }
                None
            };
            return Ok(Some(HirExpr {
                kind: HirExprKind::BuiltinFloat {
                    op,
                    lhs: Box::new(recv.clone()),
                    rhs,
                },
                ty: ret_ty,
                span,
            }));
        }

        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_slice_expr(
        &mut self,
        base: &Expr,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        mutable: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let base_exp = if let Some(exp_ty) = expected {
            let mut slice_inner = exp_ty;
            while let Some(d) = self.sema.types.deref_inner(slice_inner) {
                if d == slice_inner {
                    break;
                }
                slice_inner = d;
            }
            if let TypeKind::Slice(elem) = self.sema.types.get(slice_inner).clone() {
                match &base.kind {
                    ExprKind::Array(es) => {
                        Some(self.sema.types.intern_array(elem, es.len() as u64))
                    }
                    ExprKind::ArrayRepeat { .. } => Some(slice_inner),
                    ExprKind::Try(_) | ExprKind::MethodCall { .. } | ExprKind::Call { .. } => {
                        Some(self.sema.types.intern_ref(mutable, slice_inner))
                    }
                    _ => None,
                }
            } else {
                None
            }
        } else {
            None
        };
        let mut hb_raw = if mutable && base_exp.is_none() {
            self.check_mut_place_expr(base)?
        } else {
            self.check_expr(base, base_exp)?
        };
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(hb_raw.ty).clone()
            && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
        {
            hb_raw = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(hb_raw),
                },
                ty: inner,
                span: base.span,
            };
        }
        let hb_orig = hb_raw.clone();
        let orig_inner = self
            .sema
            .types
            .deref_inner(hb_orig.ty)
            .unwrap_or(hb_orig.ty);
        if matches!(self.sema.types.get(orig_inner), TypeKind::Struct(_))
            && self.sema.vec_elem_ty(orig_inner).is_none()
            && !self.sema.is_string_ty(orig_inner)
            && self.sema.box_inner_ty(orig_inner).is_none()
            && self.sema.rc_inner_ty(orig_inner).is_none()
            && let Some(idx_tid) = self
                .sema
                .core_trait_id("ops", if mutable { "IndexMut" } else { "Index" })
            && !self
                .sema
                .collect_trait_impl_candidates(idx_tid, orig_inner)
                .is_empty()
        {
            let range_ast = Expr {
                kind: ExprKind::Range {
                    start: start.cloned().map(Box::new),
                    end: end.cloned().map(Box::new),
                    inclusive,
                },
                span,
            };
            if let Some(indexed) =
                self.try_call_index_trait(hb_orig.clone(), &range_ast, mutable, span)?
            {
                let res_ref = if let HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner_ref,
                } = indexed.kind
                {
                    *inner_ref
                } else {
                    let rty = self.sema.types.intern_ref(mutable, indexed.ty);
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: if mutable {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(indexed),
                        },
                        ty: rty,
                        span,
                    }
                };
                return if let Some(exp) = expected {
                    self.coerce_expr(res_ref, exp)
                } else {
                    Ok(res_ref)
                };
            }
        }
        let mut hb = self.unwrap_indexable_container(hb_raw, mutable, span);
        let is_builtin_sliceable = match self.sema.types.get(hb.ty) {
            TypeKind::Array { .. } => true,
            TypeKind::Ref { inner, .. } => matches!(
                self.sema.types.get(*inner),
                TypeKind::Array { .. } | TypeKind::Slice(_) | TypeKind::Str
            ),
            _ => false,
        };
        if !is_builtin_sliceable {
            let range_ast = Expr {
                kind: ExprKind::Range {
                    start: start.cloned().map(Box::new),
                    end: end.cloned().map(Box::new),
                    inclusive,
                },
                span,
            };
            if let Some(indexed) =
                self.try_call_index_trait(hb_orig.clone(), &range_ast, mutable, span)?
            {
                if let HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: inner_ref,
                } = indexed.kind
                {
                    return Ok(*inner_ref);
                }
                let rty = self.sema.types.intern_ref(mutable, indexed.ty);
                return Ok(HirExpr {
                    kind: HirExprKind::Unary {
                        op: if mutable {
                            UnaryOp::AddrOfMut
                        } else {
                            UnaryOp::AddrOf
                        },
                        expr: Box::new(indexed),
                    },
                    ty: rty,
                    span,
                });
            }
            let deref_recv = if let TypeKind::Ref { inner, .. } = self.sema.types.get(hb.ty).clone()
                && !self.sema.types.is_unsized(inner)
            {
                HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hb.clone()),
                    },
                    ty: inner,
                    span,
                }
            } else {
                hb.clone()
            };
            if let Some((dref_call, _)) = self.try_call_deref_trait(deref_recv, mutable, span)? {
                hb = dref_call;
            }
        }
        let hs = match start {
            Some(s) => {
                let e = self.check_expr(s, Some(TY_USIZE))?;
                Some(Box::new(self.coerce_expr(e, TY_USIZE)?))
            }
            None => None,
        };
        let he = match end {
            Some(e) => {
                let ex = self.check_expr(e, Some(TY_USIZE))?;
                Some(Box::new(self.coerce_expr(ex, TY_USIZE)?))
            }
            None => None,
        };
        let res_ty = match self.sema.types.get(hb.ty) {
            TypeKind::Array { elem, .. } => {
                let sl = self.sema.types.intern_slice(*elem);
                self.sema.types.intern_ref(mutable, sl)
            }
            TypeKind::Ref { inner, .. } => match self.sema.types.get(*inner) {
                TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                    let sl = self.sema.types.intern_slice(*elem);
                    self.sema.types.intern_ref(mutable, sl)
                }
                TypeKind::Str => self.sema.types.intern_ref(mutable, TY_STR),
                _ => {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("cannot slice type `{}`", self.sema.types.type_name(hb.ty)),
                    ));
                }
            },
            _ => {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("cannot slice type `{}`", self.sema.types.type_name(hb.ty)),
                ));
            }
        };
        Ok(HirExpr {
            kind: HirExprKind::Slice {
                base: Box::new(hb),
                start: hs,
                end: he,
                inclusive,
            },
            ty: res_ty,
            span,
        })
    }

    pub(super) fn try_slice_range_get(
        &mut self,
        sl_expr: HirExpr,
        elem: TypeId,
        arg: &Expr,
        mutable: bool,
        unchecked: bool,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let is_str = self.sema.types.is_str_ref(sl_expr.ty);
        if !unchecked
            && !super::ast_util::is_untyped_int_expr(arg)
            && let Some(r_ty_hint) = self.quick_infer_expr_ty(arg)
            && let TypeKind::Tuple(tup) = self.sema.types.get(r_ty_hint).clone()
            && tup.elems.len() == 2
            && tup.elems.iter().all(|et| {
                self.sema
                    .mono_type_origin
                    .get(et)
                    .is_some_and(|(gid, margs)| {
                        self.sema.generic_types[gid.0 as usize].name == "Bound"
                            && matches!(margs.as_slice(), [MonoArg::Type(t)] if *t == TY_USIZE)
                    })
            })
        {
            let fname = if mutable {
                "get_bounds_mut"
            } else {
                "get_bounds"
            };
            let (submod, expected_sl) = if is_str {
                ("str", self.sema.types.intern_ref(mutable, TY_STR))
            } else {
                let sl = self.sema.types.intern_slice(elem);
                ("slice", self.sema.types.intern_ref(mutable, sl))
            };
            let sl_arg = self.coerce_expr(sl_expr, expected_sl)?;
            return self
                .call_core_helper(
                    submod,
                    fname,
                    &[],
                    sl_arg,
                    core::slice::from_ref(arg),
                    None,
                    span,
                )
                .map(Some);
        }
        let mut prefix_stmts: Vec<HirStmt> = Vec::new();
        let (hs, he, inclusive) = if let ExprKind::Range {
            start,
            end,
            inclusive,
        } = &arg.kind
        {
            let hs = match start {
                Some(s) => {
                    let e = self.check_expr(s, Some(TY_USIZE))?;
                    Some(Box::new(self.coerce_expr(e, TY_USIZE)?))
                }
                None => None,
            };
            let he = match end {
                Some(e) => {
                    let ex = self.check_expr(e, Some(TY_USIZE))?;
                    Some(Box::new(self.coerce_expr(ex, TY_USIZE)?))
                }
                None => None,
            };
            (hs, he, *inclusive)
        } else if !super::ast_util::is_untyped_int_expr(arg)
            && let Some(r_ty_hint) = self.quick_infer_expr_ty(arg)
            && (self
                .sema
                .mono_type_origin
                .get(&r_ty_hint)
                .is_some_and(|(gid, _)| {
                    matches!(
                        self.sema.generic_types[gid.0 as usize].name.as_str(),
                        "Range" | "RangeInclusive" | "RangeFrom" | "RangeTo" | "RangeToInclusive"
                    )
                })
                || matches!(
                    self.sema.types.get(r_ty_hint),
                    TypeKind::Struct(st) if st.name == "RangeFull"
                ))
        {
            let hr = self.check_expr(arg, None)?;
            let rty = hr.ty;
            let rname = self
                .sema
                .mono_type_origin
                .get(&rty)
                .map(|(gid, _)| self.sema.generic_types[gid.0 as usize].name.clone())
                .unwrap_or_else(|| match self.sema.types.get(rty) {
                    TypeKind::Struct(st) => st.name.clone(),
                    _ => String::new(),
                });
            let r_lid = self.alloc_local(String::from("__sg_rng"), rty, false, false, span);
            prefix_stmts.push(HirStmt::Let {
                pat: HirPat {
                    kind: HirPatKind::Binding {
                        local: r_lid,
                        by_ref: false,
                        subpat: None,
                    },
                    ty: rty,
                    span,
                },
                init: Some(hr),
                span,
            });
            let field_expr = |this: &Self, fname: &str| -> Option<Box<HirExpr>> {
                if let TypeKind::Struct(st) = this.sema.types.get(rty)
                    && let Some((idx, fi)) =
                        st.fields.iter().enumerate().find(|(_, f)| f.name == fname)
                {
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(HirExpr {
                                kind: HirExprKind::Local(r_lid),
                                ty: rty,
                                span,
                            }),
                            field_idx: idx,
                            offset: fi.offset,
                            is_packed: false,
                        },
                        ty: fi.ty,
                        span,
                    }))
                } else {
                    None
                }
            };
            match rname.as_str() {
                "Range" => (field_expr(self, "start"), field_expr(self, "end"), false),
                "RangeInclusive" => (field_expr(self, "start"), field_expr(self, "end"), true),
                "RangeFrom" => (field_expr(self, "start"), None, false),
                "RangeTo" => (None, field_expr(self, "end"), false),
                "RangeToInclusive" => (None, field_expr(self, "end"), true),
                "RangeFull" => (None, None, false),
                _ => return Ok(None),
            }
        } else {
            return Ok(None);
        };
        let res_slice_ty = if is_str {
            self.sema.types.intern_ref(mutable, TY_STR)
        } else {
            let sl = self.sema.types.intern_slice(elem);
            self.sema.types.intern_ref(mutable, sl)
        };
        if unchecked {
            let sl_out = HirExpr {
                kind: HirExprKind::Slice {
                    base: Box::new(sl_expr),
                    start: hs,
                    end: he,
                    inclusive,
                },
                ty: res_slice_ty,
                span,
            };
            return if prefix_stmts.is_empty() {
                Ok(Some(sl_out))
            } else {
                Ok(Some(HirExpr {
                    kind: HirExprKind::Block {
                        label_id: None,
                        block: HirBlock {
                            stmts: prefix_stmts,
                            tail: Some(Box::new(sl_out)),
                            ty: res_slice_ty,
                            span,
                        },
                    },
                    ty: res_slice_ty,
                    span,
                }))
            };
        }
        let Some(opt_gid) = self.sema.core_option_gid() else {
            return Ok(None);
        };
        let opt_ty = self.sema.instantiate_generic_type_mono(
            opt_gid,
            vec![MonoArg::Type(res_slice_ty)],
            span,
        )?;
        let (none_idx, none_disc, some_idx, some_disc) = match self.sema.types.get(opt_ty) {
            TypeKind::Enum(et) => {
                let (ni, nv) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "None")
                    .unwrap();
                let (si, sv) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Some")
                    .unwrap();
                (ni, nv.discriminant, si, sv.discriminant)
            }
            _ => unreachable!(),
        };
        let sl_lid = self.alloc_local(String::from("__sg_sl"), sl_expr.ty, false, false, span);
        let len_lid = self.alloc_local(String::from("__sg_len"), TY_USIZE, false, false, span);
        let st_lid = self.alloc_local(String::from("__sg_s"), TY_USIZE, false, false, span);
        let en_lid = self.alloc_local(String::from("__sg_e"), TY_USIZE, false, false, span);
        let sl_use = |s: Span| HirExpr {
            kind: HirExprKind::Local(sl_lid),
            ty: sl_expr.ty,
            span: s,
        };
        let len_use = |s: Span| HirExpr {
            kind: HirExprKind::Local(len_lid),
            ty: TY_USIZE,
            span: s,
        };
        let st_use = |s: Span| HirExpr {
            kind: HirExprKind::Local(st_lid),
            ty: TY_USIZE,
            span: s,
        };
        let en_use = |s: Span| HirExpr {
            kind: HirExprKind::Local(en_lid),
            ty: TY_USIZE,
            span: s,
        };
        let st_init = hs.map(|b| *b).unwrap_or(HirExpr {
            kind: HirExprKind::IntLit(0),
            ty: TY_USIZE,
            span,
        });
        let en_init = match he {
            Some(e) if inclusive => HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::Add,
                    lhs: e,
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::IntLit(1),
                        ty: TY_USIZE,
                        span,
                    }),
                },
                ty: TY_USIZE,
                span,
            },
            Some(e) => *e,
            None => len_use(span),
        };
        let mut cond = HirExpr {
            kind: HirExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Le,
                        lhs: Box::new(st_use(span)),
                        rhs: Box::new(en_use(span)),
                    },
                    ty: TY_BOOL,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Le,
                        lhs: Box::new(en_use(span)),
                        rhs: Box::new(len_use(span)),
                    },
                    ty: TY_BOOL,
                    span,
                }),
            },
            ty: TY_BOOL,
            span,
        };
        if is_str
            && let Some(cm) = self.sema.core_mod_id
            && let Some(&str_mod) = self.sema.modules[cm].submodules.get("str")
            && let Some(&icb_fid) = self.sema.modules[str_mod].fns.get("is_char_boundary")
        {
            let st_ok = HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: icb_fid,
                    args: vec![sl_use(span), st_use(span)],
                },
                ty: TY_BOOL,
                span,
            };
            let en_ok = HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: icb_fid,
                    args: vec![sl_use(span), en_use(span)],
                },
                ty: TY_BOOL,
                span,
            };
            cond = HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::LogAnd,
                    lhs: Box::new(cond),
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::Binary {
                            op: BinOpKind::LogAnd,
                            lhs: Box::new(st_ok),
                            rhs: Box::new(en_ok),
                        },
                        ty: TY_BOOL,
                        span,
                    }),
                },
                ty: TY_BOOL,
                span,
            };
        }
        let sliced = HirExpr {
            kind: HirExprKind::Slice {
                base: Box::new(sl_use(span)),
                start: Some(Box::new(st_use(span))),
                end: Some(Box::new(en_use(span))),
                inclusive: false,
            },
            ty: res_slice_ty,
            span,
        };
        let some_val = HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: some_idx,
                discriminant: some_disc,
                fields: vec![(0, sliced)],
            },
            ty: opt_ty,
            span,
        };
        let none_val = HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: none_idx,
                discriminant: none_disc,
                fields: Vec::new(),
            },
            ty: opt_ty,
            span,
        };
        let bind_stmt = |lid: LocalId, ty: TypeId, init: HirExpr| HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: lid,
                    by_ref: false,
                    subpat: None,
                },
                ty,
                span,
            },
            init: Some(init),
            span,
        };
        let sl_ty = sl_expr.ty;
        let len_init = HirExpr {
            kind: HirExprKind::SliceLen(Box::new(sl_use(span))),
            ty: TY_USIZE,
            span,
        };
        let mut block_stmts = prefix_stmts;
        block_stmts.push(bind_stmt(sl_lid, sl_ty, sl_expr));
        block_stmts.push(bind_stmt(len_lid, TY_USIZE, len_init));
        block_stmts.push(bind_stmt(st_lid, TY_USIZE, st_init));
        block_stmts.push(bind_stmt(en_lid, TY_USIZE, en_init));
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: block_stmts,
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(cond),
                            then_blk: HirBlock {
                                stmts: Vec::new(),
                                tail: Some(Box::new(some_val)),
                                ty: opt_ty,
                                span,
                            },
                            else_expr: Some(Box::new(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: HirBlock {
                                        stmts: Vec::new(),
                                        tail: Some(Box::new(none_val)),
                                        ty: opt_ty,
                                        span,
                                    },
                                },
                                ty: opt_ty,
                                span,
                            })),
                        },
                        ty: opt_ty,
                        span,
                    })),
                    ty: opt_ty,
                    span,
                },
            },
            ty: opt_ty,
            span,
        }))
    }

    fn try_slice_try_into_array(
        &mut self,
        sl_expr: HirExpr,
        elem: TypeId,
        exp_ty: TypeId,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let TypeKind::Enum(et) = self.sema.types.get(exp_ty).clone() else {
            return Ok(None);
        };
        let Some((ok_idx, ok_v)) = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Ok" && v.fields.len() == 1)
        else {
            return Ok(None);
        };
        let Some((err_idx, err_v)) = et
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.name == "Err" && v.fields.len() == 1)
        else {
            return Ok(None);
        };
        let ok_ty = ok_v.fields[0].ty;
        let err_ty = err_v.fields[0].ty;
        let (is_ref_arr, arr_ty, arr_len) = match self.sema.types.get(ok_ty).clone() {
            TypeKind::Array { elem: ae, len } if ae == elem => (false, ok_ty, len),
            TypeKind::Ref { inner, .. } => match self.sema.types.get(inner).clone() {
                TypeKind::Array { elem: ae, len } if ae == elem => (true, inner, len),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        let err_val = match self.sema.types.get(err_ty).clone() {
            TypeKind::Struct(st) if st.fields.is_empty() => HirExpr {
                kind: HirExprKind::StructInit { fields: Vec::new() },
                ty: err_ty,
                span,
            },
            TypeKind::Unit => HirExpr {
                kind: HirExprKind::Unit,
                ty: TY_UNIT,
                span,
            },
            _ => return Ok(None),
        };
        let sl_ty = sl_expr.ty;
        let sl_lid = self.alloc_local(String::from("__sti_sl"), sl_ty, false, false, span);
        let sl_use = HirExpr {
            kind: HirExprKind::Local(sl_lid),
            ty: sl_ty,
            span,
        };
        let ptr_ty = self.sema.types.intern_ptr(false, elem);
        let arr_ptr_ty = self.sema.types.intern_ptr(false, arr_ty);
        let raw_ptr = HirExpr {
            kind: HirExprKind::SlicePtr(Box::new(sl_use.clone())),
            ty: ptr_ty,
            span,
        };
        let cast_ptr = HirExpr {
            kind: HirExprKind::Cast {
                expr: Box::new(raw_ptr),
            },
            ty: arr_ptr_ty,
            span,
        };
        let loaded = if is_ref_arr {
            HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(cast_ptr),
                },
                ty: ok_ty,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(cast_ptr),
                },
                ty: arr_ty,
                span,
            }
        };
        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: BinOpKind::Eq,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::SliceLen(Box::new(sl_use)),
                    ty: TY_USIZE,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::IntLit(arr_len as i128),
                    ty: TY_USIZE,
                    span,
                }),
            },
            ty: TY_BOOL,
            span,
        };
        let ok_expr = HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: ok_idx,
                discriminant: ok_v.discriminant,
                fields: vec![(0, loaded)],
            },
            ty: exp_ty,
            span,
        };
        let err_expr = HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: err_idx,
                discriminant: err_v.discriminant,
                fields: vec![(0, err_val)],
            },
            ty: exp_ty,
            span,
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: sl_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: sl_ty,
                            span,
                        },
                        init: Some(sl_expr),
                        span,
                    }],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(cond),
                            then_blk: HirBlock {
                                stmts: Vec::new(),
                                tail: Some(Box::new(ok_expr)),
                                ty: exp_ty,
                                span,
                            },
                            else_expr: Some(Box::new(HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: HirBlock {
                                        stmts: Vec::new(),
                                        tail: Some(Box::new(err_expr)),
                                        ty: exp_ty,
                                        span,
                                    },
                                },
                                ty: exp_ty,
                                span,
                            })),
                        },
                        ty: exp_ty,
                        span,
                    })),
                    ty: exp_ty,
                    span,
                },
            },
            ty: exp_ty,
            span,
        }))
    }

    pub(super) fn try_check_slice_by_range_val(
        &mut self,
        base: &Expr,
        hr: &HirExpr,
        mutable: bool,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let range_kind = if let Some((gid, _)) = self.sema.mono_type_origin.get(&hr.ty) {
            match self.sema.generic_types[gid.0 as usize].name.as_str() {
                "Range" => Some("Range"),
                "RangeInclusive" => Some("RangeInclusive"),
                "RangeFrom" => Some("RangeFrom"),
                "RangeTo" => Some("RangeTo"),
                "RangeToInclusive" => Some("RangeToInclusive"),
                _ => None,
            }
        } else if let TypeKind::Struct(st) = self.sema.types.get(hr.ty)
            && st.name == "RangeFull"
        {
            Some("RangeFull")
        } else if let TypeKind::Tuple(tt) = self.sema.types.get(hr.ty)
            && tt.elems.len() == 2
            && tt.elems.iter().all(|et| {
                self.sema
                    .mono_type_origin
                    .get(et)
                    .is_some_and(|(gid, _)| self.sema.generic_types[gid.0 as usize].name == "Bound")
            })
        {
            Some("BoundPair")
        } else {
            None
        };
        let Some(kind_name) = range_kind else {
            return Ok(None);
        };
        let mut hb_raw = self.check_expr(base, None)?;
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(hb_raw.ty).clone()
            && matches!(self.sema.types.get(inner), TypeKind::Ref { .. })
        {
            hb_raw = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(hb_raw),
                },
                ty: inner,
                span: base.span,
            };
        }
        let hb = self.unwrap_indexable_container(hb_raw, mutable, span);
        let res_ty = match self.sema.types.get(hb.ty) {
            TypeKind::Array { elem, .. } => {
                let sl = self.sema.types.intern_slice(*elem);
                self.sema.types.intern_ref(mutable, sl)
            }
            TypeKind::Ref { inner, .. } => match self.sema.types.get(*inner) {
                TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                    let sl = self.sema.types.intern_slice(*elem);
                    self.sema.types.intern_ref(mutable, sl)
                }
                TypeKind::Str => self.sema.types.intern_ref(mutable, TY_STR),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if kind_name == "RangeFull" {
            return Ok(Some(HirExpr {
                kind: HirExprKind::Slice {
                    base: Box::new(hb),
                    start: None,
                    end: None,
                    inclusive: false,
                },
                ty: res_ty,
                span,
            }));
        }
        if kind_name == "BoundPair" {
            let (is_mut_sl, elem_ty) = match self.sema.types.get(res_ty).clone() {
                TypeKind::Ref { mutable: m, inner } => match self.sema.types.get(inner) {
                    TypeKind::Slice(e) => (m, *e),
                    _ => return Ok(None),
                },
                _ => return Ok(None),
            };
            let sl_hb = self.coerce_expr(hb, res_ty)?;
            let helper = if is_mut_sl {
                "__index_bounds_mut"
            } else {
                "__index_bounds"
            };
            let cm = self.sema.core_mod_id.ok_or_else(|| {
                RustError::new(Phase::Sema, span, "built-in `core::slice` is unavailable")
            })?;
            let sm = self.sema.modules[cm].submodules["slice"];
            let gfid = self.sema.modules[sm].generic_fns[helper];
            let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
            let mut subst = SubstEnv::default();
            subst.types.insert(String::from("T"), elem_ty);
            let fid = self.sema.instantiate_mono_fn(
                MonoFnKey::Free(gfid),
                vec![MonoArg::Type(elem_ty)],
                tpl.mod_id,
                tpl.file,
                None,
                &tpl.decl,
                &tpl.attrs,
                subst,
                span,
            )?;
            let ret_ty = self.sema.fn_sigs[fid.0 as usize].ret;
            return Ok(Some(HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: fid,
                    args: vec![sl_hb, hr.clone()],
                },
                ty: ret_ty,
                span,
            }));
        }
        let rng_lid = self.alloc_local(String::from("__slice_rng"), hr.ty, false, false, span);
        let rng_expr = HirExpr {
            kind: HirExprKind::Local(rng_lid),
            ty: hr.ty,
            span,
        };
        let TypeKind::Struct(st) = self.sema.types.get(hr.ty).clone() else {
            return Ok(None);
        };
        let field_usize = |idx: usize| -> Result<Box<HirExpr>, RustError> {
            let fi = &st.fields[idx];
            let fe = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(rng_expr.clone()),
                    field_idx: idx,
                    offset: fi.offset,
                    is_packed: false,
                },
                ty: fi.ty,
                span,
            };
            if fi.ty == TY_USIZE {
                Ok(Box::new(fe))
            } else {
                Ok(Box::new(HirExpr {
                    kind: HirExprKind::Cast { expr: Box::new(fe) },
                    ty: TY_USIZE,
                    span,
                }))
            }
        };
        let (hs, he, inclusive) = match kind_name {
            "Range" => (Some(field_usize(0)?), Some(field_usize(1)?), false),
            "RangeInclusive" => (Some(field_usize(0)?), Some(field_usize(1)?), true),
            "RangeFrom" => (Some(field_usize(0)?), None, false),
            "RangeTo" => (None, Some(field_usize(0)?), false),
            "RangeToInclusive" => (None, Some(field_usize(0)?), true),
            _ => unreachable!(),
        };
        let slice_expr = HirExpr {
            kind: HirExprKind::Slice {
                base: Box::new(hb),
                start: hs,
                end: he,
                inclusive,
            },
            ty: res_ty,
            span,
        };
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: rng_lid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: hr.ty,
                            span,
                        },
                        init: Some(hr.clone()),
                        span,
                    }],
                    tail: Some(Box::new(slice_expr)),
                    ty: res_ty,
                    span,
                },
            },
            ty: res_ty,
            span,
        }))
    }

    fn check_checked_int_op(
        &mut self,
        recv: &HirExpr,
        is_sub: bool,
        rhs_ast: &Expr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let rty = recv.ty;
        let hrhs = self.check_expr(rhs_ast, Some(rty))?;
        let hrhs = self.coerce_expr(hrhs, rty)?;
        let Some(core_mod) = self.sema.core_mod_id else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "built-in `Option` unavailable for checked arithmetic",
            ));
        };
        let opt_mod = self.sema.modules[core_mod].submodules["option"];
        let opt_gid = self.sema.modules[opt_mod].generic_types["Option"];
        let opt_ty =
            self.sema
                .instantiate_generic_type_mono(opt_gid, vec![MonoArg::Type(rty)], span)?;
        let (none_idx, none_disc, some_idx, some_disc) = match self.sema.types.get(opt_ty) {
            TypeKind::Enum(et) => {
                let (ni, nv) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "None")
                    .unwrap();
                let (si, sv) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.name == "Some")
                    .unwrap();
                (ni, nv.discriminant, si, sv.discriminant)
            }
            _ => unreachable!(),
        };

        let a_lid = self.alloc_local(String::from("__chk_a"), rty, false, false, span);
        let b_lid = self.alloc_local(String::from("__chk_b"), rty, false, false, span);
        let r_lid = self.alloc_local(String::from("__chk_r"), rty, false, false, span);
        let signed = self.sema.types.is_signed_int(rty);
        let a_expr = HirExpr {
            kind: HirExprKind::Local(a_lid),
            ty: rty,
            span,
        };
        let b_expr = HirExpr {
            kind: HirExprKind::Local(b_lid),
            ty: rty,
            span,
        };
        let r_expr = HirExpr {
            kind: HirExprKind::Local(r_lid),
            ty: rty,
            span,
        };
        let wrap_res = HirExpr {
            kind: HirExprKind::BuiltinInt {
                op: if is_sub {
                    BuiltinIntOp::WrappingSub
                } else {
                    BuiltinIntOp::WrappingAdd
                },
                lhs: Box::new(a_expr.clone()),
                rhs: Some(Box::new(b_expr.clone())),
            },
            ty: rty,
            span,
        };
        let overflow_cond = if !signed {
            if is_sub {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Lt,
                        lhs: Box::new(a_expr),
                        rhs: Box::new(b_expr),
                    },
                    ty: TY_BOOL,
                    span,
                }
            } else {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::Lt,
                        lhs: Box::new(r_expr.clone()),
                        rhs: Box::new(a_expr),
                    },
                    ty: TY_BOOL,
                    span,
                }
            }
        } else {
            let lhs_xor = if is_sub {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::BitXor,
                        lhs: Box::new(a_expr.clone()),
                        rhs: Box::new(b_expr),
                    },
                    ty: rty,
                    span,
                }
            } else {
                HirExpr {
                    kind: HirExprKind::Binary {
                        op: BinOpKind::BitXor,
                        lhs: Box::new(r_expr.clone()),
                        rhs: Box::new(b_expr),
                    },
                    ty: rty,
                    span,
                }
            };
            let rhs_xor = HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::BitXor,
                    lhs: Box::new(a_expr),
                    rhs: Box::new(r_expr.clone()),
                },
                ty: rty,
                span,
            };
            let both = HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::BitAnd,
                    lhs: Box::new(lhs_xor),
                    rhs: Box::new(rhs_xor),
                },
                ty: rty,
                span,
            };
            HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::Lt,
                    lhs: Box::new(both),
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::IntLit(0),
                        ty: rty,
                        span,
                    }),
                },
                ty: TY_BOOL,
                span,
            }
        };

        let none_expr = HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: none_idx,
                discriminant: none_disc,
                fields: Vec::new(),
            },
            ty: opt_ty,
            span,
        };
        let some_expr = HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: some_idx,
                discriminant: some_disc,
                fields: vec![(0, r_expr)],
            },
            ty: opt_ty,
            span,
        };
        let if_expr = HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(overflow_cond),
                then_blk: HirBlock {
                    stmts: Vec::new(),
                    tail: Some(Box::new(none_expr)),
                    ty: opt_ty,
                    span,
                },
                else_expr: Some(Box::new(some_expr)),
            },
            ty: opt_ty,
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
                                    local: a_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: rty,
                                span,
                            },
                            init: Some(recv.clone()),
                            span,
                        },
                        HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: b_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: rty,
                                span,
                            },
                            init: Some(hrhs),
                            span,
                        },
                        HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Binding {
                                    local: r_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: rty,
                                span,
                            },
                            init: Some(wrap_res),
                            span,
                        },
                    ],
                    tail: Some(Box::new(if_expr)),
                    ty: opt_ty,
                    span,
                },
            },
            ty: opt_ty,
            span,
        })
    }

    pub(super) fn check_range_contains(
        &mut self,
        start: Option<&Expr>,
        end: Option<&Expr>,
        inclusive: bool,
        arg: &Expr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let harg = self.check_expr(arg, None)?;
        let val = self.auto_deref_all(harg);
        let vty = val.ty;
        let vlid = self.alloc_local(String::from("__rng_v"), vty, false, false, span);
        let vref = HirExpr {
            kind: HirExprKind::Local(vlid),
            ty: vty,
            span,
        };

        let lo_cmp = if let Some(s) = start {
            let hs = self.check_expr(s, Some(vty))?;
            let hs = self.coerce_expr(hs, vty)?;
            Some(HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::Ge,
                    lhs: Box::new(vref.clone()),
                    rhs: Box::new(hs),
                },
                ty: TY_BOOL,
                span,
            })
        } else {
            None
        };
        let hi_cmp = if let Some(e) = end {
            let he = self.check_expr(e, Some(vty))?;
            let he = self.coerce_expr(he, vty)?;
            Some(HirExpr {
                kind: HirExprKind::Binary {
                    op: if inclusive {
                        BinOpKind::Le
                    } else {
                        BinOpKind::Lt
                    },
                    lhs: Box::new(vref),
                    rhs: Box::new(he),
                },
                ty: TY_BOOL,
                span,
            })
        } else {
            None
        };
        let cond = match (lo_cmp, hi_cmp) {
            (Some(a), Some(b)) => HirExpr {
                kind: HirExprKind::Binary {
                    op: BinOpKind::LogAnd,
                    lhs: Box::new(a),
                    rhs: Box::new(b),
                },
                ty: TY_BOOL,
                span,
            },
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => HirExpr {
                kind: HirExprKind::BoolLit(true),
                ty: TY_BOOL,
                span,
            },
        };
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts: vec![HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: vlid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty: vty,
                            span,
                        },
                        init: Some(val),
                        span,
                    }],
                    tail: Some(Box::new(cond)),
                    ty: TY_BOOL,
                    span,
                },
            },
            ty: TY_BOOL,
            span,
        })
    }
}
