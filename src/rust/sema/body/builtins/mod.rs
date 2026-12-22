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

mod primitives;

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
                | "as_mut_ptr_range"
                | "make_ascii_lowercase"
                | "make_ascii_uppercase" => {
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
                        | "make_ascii_lowercase"
                        | "make_ascii_uppercase"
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
                | "rmatch_indices"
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
                            | "rmatch_indices"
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
                            "rmatch_indices" => "rmatch_indices_fn",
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
                            | "rmatch_indices"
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
                            ("rmatch_indices", true) => "rmatch_indices_char_arr",
                            ("rmatch_indices", false) => "rmatch_indices_char_slice",
                            _ => norm_method,
                        }
                    } else if matches!(
                        norm_method,
                        "find"
                            | "rfind"
                            | "contains"
                            | "matches"
                            | "match_indices"
                            | "rmatch_indices"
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
                            "rmatch_indices" => "rmatch_indices_char",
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
                | "make_ascii_lowercase"
                | "make_ascii_uppercase"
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
                            block: Box::new(HirBlock {
                                stmts: vec![HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: pid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: ptr_rty,
                                        span,
                                    }),
                                    init: Some(Box::new(recv)),
                                    span,
                                }],
                                tail: Some(Box::new(fat)),
                                ty: ptr_rty,
                                span,
                            }),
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
                            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                variant_idx: none_idx,
                                discriminant: et.variants[none_idx].discriminant,
                                fields: Vec::new(),
                            })),
                            ty: opt_ty,
                            span,
                        };
                        let some_expr = HirExpr {
                            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                variant_idx: some_idx,
                                discriminant: et.variants[some_idx].discriminant,
                                fields: vec![(0, deref_ref)],
                            })),
                            ty: opt_ty,
                            span,
                        };
                        return Ok(Some(HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: Box::new(HirBlock {
                                    stmts: vec![HirStmt::Let {
                                        pat: Box::new(HirPat {
                                            kind: HirPatKind::Binding {
                                                local: lid,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            ty: ptr_rty,
                                            span,
                                        }),
                                        init: Some(Box::new(recv)),
                                        span,
                                    }],
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::If {
                                            cond: Box::new(is_null),
                                            then_blk: Box::new(HirBlock {
                                                stmts: Vec::new(),
                                                tail: Some(Box::new(none_expr)),
                                                ty: opt_ty,
                                                span,
                                            }),
                                            else_expr: Some(Box::new(some_expr)),
                                        },
                                        ty: opt_ty,
                                        span,
                                    })),
                                    ty: opt_ty,
                                    span,
                                }),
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
                    let (f_inner_ty, f_already_ref) = match self.sema.types.get(f_hir.ty) {
                        TypeKind::Ref { inner, .. } => (*inner, true),
                        _ => (f_hir.ty, false),
                    };
                    let new_addr = if let Some(cinfo) = self.sema.closures.get(&f_inner_ty).cloned()
                    {
                        let env_ptr_ty = self.sema.types.intern_ref(true, cinfo.env_ty);
                        if cinfo.consumes_env {
                            let env_arg = if f_already_ref {
                                HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: Box::new(f_hir),
                                    },
                                    ty: cinfo.env_ty,
                                    span,
                                }
                            } else {
                                f_hir
                            };
                            HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: cinfo.call_fn,
                                    args: vec![env_arg, addr],
                                },
                                ty: TY_USIZE,
                                span,
                            }
                        } else if f_already_ref {
                            let env_arg = if f_hir.ty == env_ptr_ty {
                                f_hir
                            } else {
                                HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(f_hir),
                                    },
                                    ty: env_ptr_ty,
                                    span,
                                }
                            };
                            HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: cinfo.call_fn,
                                    args: vec![env_arg, addr],
                                },
                                ty: TY_USIZE,
                                span,
                            }
                        } else {
                            let tmp_lid = self.alloc_local(
                                String::from("__closure_tmp"),
                                cinfo.env_ty,
                                true,
                                false,
                                span,
                            );
                            let env_arg = HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::AddrOfMut,
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Local(tmp_lid),
                                        ty: cinfo.env_ty,
                                        span,
                                    }),
                                },
                                ty: env_ptr_ty,
                                span,
                            };
                            let call = HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: cinfo.call_fn,
                                    args: vec![env_arg, addr],
                                },
                                ty: TY_USIZE,
                                span,
                            };
                            HirExpr {
                                kind: HirExprKind::Block {
                                    label_id: None,
                                    block: Box::new(HirBlock {
                                        stmts: vec![HirStmt::Let {
                                            pat: Box::new(HirPat {
                                                kind: HirPatKind::Binding {
                                                    local: tmp_lid,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                ty: cinfo.env_ty,
                                                span,
                                            }),
                                            init: Some(Box::new(f_hir)),
                                            span,
                                        }],
                                        tail: Some(Box::new(call)),
                                        ty: TY_USIZE,
                                        span,
                                    }),
                                },
                                ty: TY_USIZE,
                                span,
                            }
                        }
                    } else {
                        HirExpr {
                            kind: HirExprKind::CallIndirect(Box::new(HirCallIndirect {
                                callee: Box::new(f_hir),
                                args: vec![addr],
                            })),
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
                            block: Box::new(HirBlock {
                                stmts: vec![HirStmt::Expr { expr: recv, span }],
                                tail: None,
                                ty: TY_UNIT,
                                span,
                            }),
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
}
