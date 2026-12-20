//! Symbolic type and shape inference for compile-time constant expressions.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::super::super::ast::*;
use super::super::super::kinds::TypeCategory;
use super::super::super::types::*;
use super::super::intrinsics::{boz_arg_slots, lookup_intrinsic_fn};
use super::super::{
    body, const_base_assignable, expanded_default_const_for_type, is_null_ast_expr,
};
use super::intrinsics::{parse_max_min_kw, validate_const_args};
use super::{
    ConstEnv, MAX_CONST_AC_ELEMS, ac_bases_compatible, binary_result_base, boz_arg,
    eval_const_expr, eval_kind_arg, loop_var_int_kind, promote_ac_base,
    resolve_const_loop_var_kind, resolve_type_spec_in_env, triplet_count,
};

pub(crate) fn substring_char_len(lo_c: Option<i64>, hi_c: Option<i64>) -> CharLen {
    match (lo_c, hi_c) {
        (Some(lo), Some(hi)) => {
            let len = (i128::from(hi) - i128::from(lo) + 1).max(0);
            if len <= crate::fortran::sema::MAX_CONST_CHAR_LEN as i128 {
                CharLen::Const(len as usize)
            } else {
                CharLen::Dynamic
            }
        }
        _ => CharLen::Dynamic,
    }
}

pub(crate) fn triplet_static_dim(
    base_is_empty: bool,
    lo_c: Option<i64>,
    hi_c: Option<i64>,
    st_c: Option<i64>,
) -> StaticDim {
    if base_is_empty {
        StaticDim::Const { lower: 1, upper: 0 }
    } else if let (Some(lo), Some(hi), Some(st)) = (lo_c, hi_c, st_c)
        && let Some(ext) = triplet_count(lo, hi, st)
    {
        StaticDim::Const {
            lower: 1,
            upper: ext,
        }
    } else {
        StaticDim::Dynamic {
            lower_const: Some(1),
        }
    }
}

fn infer_substring_char_len(
    base: BaseType,
    start: Option<&Expr>,
    end: Option<&Expr>,
    env: &ConstEnv<'_>,
) -> Option<CharLen> {
    let s_c = match start {
        None => Some(1i64),
        Some(e) => {
            let t = infer_expr_type(e, env)?;
            if !t.is_scalar() || !t.base.is_integer() {
                return None;
            }
            eval_const_expr(e, env).and_then(|v| v.as_i64())
        }
    };
    let e_c = match end {
        None => match base {
            BaseType::Character(CharLen::Const(n)) => Some(n as i64),
            _ => None,
        },
        Some(e) => {
            let t = infer_expr_type(e, env)?;
            if !t.is_scalar() || !t.base.is_integer() {
                return None;
            }
            eval_const_expr(e, env).and_then(|v| v.as_i64())
        }
    };
    Some(substring_char_len(s_c, e_c))
}

fn infer_triplet_dim(
    base_dim: &StaticDim,
    is_assumed_size_last: bool,
    start: Option<&Expr>,
    end: Option<&Expr>,
    stride: Option<&Expr>,
    env: &ConstEnv<'_>,
) -> Option<StaticDim> {
    if is_assumed_size_last && end.is_none() {
        return None;
    }
    let base_const = match *base_dim {
        StaticDim::Const { lower, upper } => Some((lower, upper)),
        _ => None,
    };
    let base_is_empty = base_const.is_some_and(|(blo, bhi)| blo > bhi);
    let st_c = match stride {
        None => Some(1i64),
        Some(se) => {
            let t = infer_expr_type(se, env)?;
            if !t.is_scalar() || !t.base.is_integer() {
                return None;
            }
            let c = eval_const_expr(se, env).and_then(|v| v.as_i64());
            if c == Some(0) {
                return None;
            }
            c
        }
    };
    let lo_c = match (start, base_const) {
        (Some(se), _) => {
            let t = infer_expr_type(se, env)?;
            if !t.is_scalar() || !t.base.is_integer() {
                return None;
            }
            eval_const_expr(se, env).and_then(|v| v.as_i64())
        }
        (None, Some((blo, _))) => Some(blo),
        _ => None,
    };
    let hi_c = match (end, base_const) {
        (Some(ee), _) => {
            let t = infer_expr_type(ee, env)?;
            if !t.is_scalar() || !t.base.is_integer() {
                return None;
            }
            eval_const_expr(ee, env).and_then(|v| v.as_i64())
        }
        (None, Some((_, bhi))) => Some(bhi),
        _ => None,
    };
    Some(triplet_static_dim(base_is_empty, lo_c, hi_c, st_c))
}

pub(super) fn expr_is_designator_no_paren(e: &Expr, env: &ConstEnv<'_>) -> bool {
    match &e.kind {
        ExprKind::Var(n) => {
            !env.constants.contains_key(n)
                && !env.derived_map.contains_key(n)
                && !env.loop_vars.is_some_and(|lv| lv.contains_key(n))
        }
        ExprKind::Member { base, .. } => expr_is_designator_no_paren(base, env),
        ExprKind::CallOrIndex { base, .. } => {
            expr_is_designator_no_paren(base, env)
                && infer_expr_type(base, env).is_some_and(|t| t.is_array())
        }
        _ => false,
    }
}

pub(super) fn expr_is_const_ptr_or_alloc_mold(e: &Expr, env: &ConstEnv<'_>) -> bool {
    match &e.kind {
        ExprKind::Var(name) => {
            if env.constants.contains_key(name)
                || env.derived_map.contains_key(name)
                || env.loop_vars.is_some_and(|lv| lv.contains_key(name))
            {
                return false;
            }
            if let Some(pa) = env.proc_scope.ptr_vars {
                return pa.contains(name);
            }
            env.proc_scope
                .vars
                .and_then(|m| m.get(name))
                .is_some_and(|mv| mv.is_pointer || mv.is_allocatable)
        }
        ExprKind::Member { base, field } => {
            if !expr_is_designator_no_paren(base, env) {
                return false;
            }
            let Some(bt) = infer_expr_type(base, env) else {
                return false;
            };
            if bt.is_array() {
                return false;
            }
            let BaseType::Derived(did) = bt.base else {
                return false;
            };
            env.types
                .try_get_derived(did)
                .and_then(|dt| dt.find_field(field))
                .is_some_and(|(_, f)| f.is_pointer || f.is_allocatable)
        }
        _ => false,
    }
}

pub(super) fn extract_null_mold_arg<'a>(e: &'a Expr, env: &ConstEnv<'_>) -> Option<&'a Expr> {
    let ExprKind::CallOrIndex { base, args } = &e.kind else {
        return None;
    };
    let ExprKind::Var(fname) = &base.kind else {
        return None;
    };
    if env.derived_map.contains_key(fname)
        || env.constants.contains_key(fname)
        || env.loop_vars.is_some_and(|lv| lv.contains_key(fname))
        || env
            .var_types
            .get(fname)
            .is_some_and(|t| t.is_array() || t.base == BaseType::Procedure)
        || env.is_blocked_non_intr(fname)
        || env.resolve_intr_name(fname) != "null"
        || args.len() != 1
    {
        return None;
    }
    let CallArg::Value {
        keyword,
        expr: mold,
    } = &args[0]
    else {
        return None;
    };
    if !keyword.as_deref().is_none_or(|k| k == "mold")
        || !expr_is_const_ptr_or_alloc_mold(mold, env)
    {
        return None;
    }
    Some(mold)
}

pub(super) fn merge_ac_base(
    elem_base: &mut Option<BaseType>,
    explicit_base: Option<BaseType>,
    b: BaseType,
    types: &TypeTable,
) -> Option<()> {
    if let Some(eb) = explicit_base {
        if !const_base_assignable(b, eb, types) {
            return None;
        }
        *elem_base = Some(eb);
    } else if let Some(prev) = *elem_base {
        if !ac_bases_compatible(prev, b, types) {
            return None;
        }
        *elem_base = Some(promote_ac_base(prev, b));
    } else {
        *elem_base = Some(b);
    }
    Some(())
}

pub(super) fn null_expr_matches_field(
    ae: &Expr,
    f: &crate::fortran::types::DerivedField,
    env: &ConstEnv<'_>,
) -> bool {
    if is_null_ast_expr(ae, env) {
        return true;
    }
    let Some(mold) = extract_null_mold_arg(ae, env) else {
        return false;
    };
    if f.ty.base == BaseType::Procedure {
        match &mold.kind {
            ExprKind::Var(mn) => env
                .var_types
                .get(mn)
                .is_some_and(|t| t.base == BaseType::Procedure),
            ExprKind::Member {
                base: mb,
                field: mf,
            } => infer_expr_type(mb, env).is_some_and(|bt| {
                !bt.is_array()
                    && matches!(
                        bt.base,
                        BaseType::Derived(did)
                            if env
                                .types
                                .try_get_derived(did)
                                .and_then(|dt| dt.find_field(mf))
                                .is_some_and(|(_, fld)| fld.ty.base == BaseType::Procedure)
                    )
            }),
            _ => false,
        }
    } else {
        let Some(mold_ty) = infer_expr_type(mold, env) else {
            return false;
        };
        body::base_types_compatible(f.ty.base, mold_ty.base, env.types)
            && body::char_const_lens_match(f.ty.base, mold_ty.base)
            && mold_ty.rank() == f.ty.rank()
    }
}

pub(super) fn combine_elem_arrays(
    a: Option<&ArrayType>,
    b: Option<&ArrayType>,
) -> Option<Option<ArrayType>> {
    match (a, b) {
        (Some(la), Some(ra)) => {
            if la.dims.len() != ra.dims.len() {
                return None;
            }
            let mut dims = Vec::with_capacity(la.dims.len());
            for (da, db) in la.dims.iter().zip(ra.dims.iter()) {
                match (da.const_extent(), db.const_extent()) {
                    (Some(ea), Some(eb)) if ea != eb => return None,
                    (Some(_), _) => dims.push(da.clone()),
                    _ => dims.push(db.clone()),
                }
            }
            Some(Some(ArrayType {
                kind: ArrayKind::AssumedShape,
                dims,
            }))
        }
        (Some(arr), None) | (None, Some(arr)) => Some(Some(arr.clone())),
        (None, None) => Some(None),
    }
}

pub(super) fn bind_struct_ctor_args<'a>(
    dt: &crate::fortran::types::DerivedType,
    args: &'a [CallArg],
) -> Option<Vec<Option<&'a Expr>>> {
    let mut bound: Vec<Option<&Expr>> = alloc::vec![None; dt.fields.len()];
    let mut pos = 0usize;
    let mut seen_kw = false;
    for arg in args {
        let CallArg::Value { keyword, expr: ae } = arg else {
            return None;
        };
        if let Some(kw) = keyword {
            seen_kw = true;
            let (fi, _) = dt.find_field(kw)?;
            if bound[fi].is_some() {
                return None;
            }
            bound[fi] = Some(ae);
        } else {
            if seen_kw || pos >= bound.len() || bound[pos].is_some() {
                return None;
            }
            bound[pos] = Some(ae);
            pos += 1;
        }
    }
    Some(bound)
}

pub(super) fn get_const_arg_expr<'a>(
    args: &'a [CallArg],
    idx: usize,
    kw: Option<&str>,
) -> Option<&'a Expr> {
    if let Some(k) = kw {
        for a in args {
            if let CallArg::Value {
                keyword: Some(ak),
                expr,
            } = a
                && ak == k
            {
                return Some(expr);
            }
        }
    }
    match args.get(idx) {
        Some(CallArg::Value {
            keyword: None,
            expr,
        }) => Some(expr),
        _ => None,
    }
}

fn infer_struct_ctor_type(did: DerivedId, args: &[CallArg], env: &ConstEnv<'_>) -> Option<FType> {
    let dt = env.types.try_get_derived(did)?;
    let bound = bind_struct_ctor_args(dt, args)?;
    for (opt, f) in bound.into_iter().zip(dt.fields.iter()) {
        if let Some(ae) = opt {
            if f.is_allocatable || f.is_pointer {
                if !null_expr_matches_field(ae, f, &env.with_require_const(false)) {
                    if f.is_pointer || env.require_const {
                        return None;
                    }
                    let aty = infer_expr_type(ae, env)?;
                    if aty.is_assumed_size()
                        || !const_base_assignable(aty.base, f.ty.base, env.types)
                        || (f.ty.is_array() && aty.rank() != f.ty.rank())
                        || (!f.ty.is_array() && aty.is_array())
                    {
                        return None;
                    }
                }
            } else {
                let aty = infer_expr_type(ae, env)?;
                if aty.is_assumed_size()
                    || !const_base_assignable(aty.base, f.ty.base, env.types)
                    || (aty.is_array() && aty.rank() != f.ty.rank())
                {
                    return None;
                }
                if let (Some(farr), Some(aarr)) = (&f.ty.array, &aty.array) {
                    for (fd, ad) in farr.dims.iter().zip(aarr.dims.iter()) {
                        if let (Some(fe), Some(ae_ext)) = (fd.const_extent(), ad.const_extent())
                            && fe != ae_ext
                        {
                            return None;
                        }
                    }
                }
            }
        } else if f.default_init.is_none()
            && !f.is_allocatable
            && (f.is_pointer || expanded_default_const_for_type(&f.ty, env.types).is_none())
        {
            return None;
        }
    }
    Some(FType::scalar(BaseType::Derived(did)))
}

fn infer_symbolic_intrinsic_type(
    name: &str,
    args: &[CallArg],
    env: &ConstEnv<'_>,
) -> Option<FType> {
    let get_arg_expr = |idx: usize, kw: Option<&str>| get_const_arg_expr(args, idx, kw);
    let eval_opt_kind = |pos: usize, kw: Option<&str>, default: u8, category: TypeCategory| {
        eval_kind_arg(get_arg_expr(pos, kw), default, category, env)
    };
    // The result type the intrinsic table gives a specific name.
    let spec_ret = lookup_intrinsic_fn(name, env.kinds).and_then(|s| s.specific_ret);
    // INTEGER stands for a BOZ argument where one converts by its context.
    let boz_ok = boz_arg_slots(name) > 0;
    let infer_non_as = |e: &Expr| -> Option<FType> {
        if boz_ok && boz_arg(e).is_some() {
            return Some(FType::scalar(BaseType::INT8));
        }
        let t = infer_expr_type(e, env)?;
        (!t.is_assumed_size()).then_some(t)
    };
    match name {
        "abs" | "iabs" | "dabs" | "cabs" | "cdabs" | "zabs" => {
            validate_const_args(args, &["a"])?;
            if args.len() != 1 {
                return None;
            }
            let a = infer_non_as(get_arg_expr(0, Some("a"))?)?;
            let base = match name {
                "iabs" if a.base.is_integer() => spec_ret?,
                "dabs" if a.base.is_real() => spec_ret?,
                "cabs" | "cdabs" | "zabs" if a.base.is_complex() => spec_ret?,
                "abs" => match a.base {
                    BaseType::Complex(k) => BaseType::Real(k),
                    b if b.is_numeric() => b,
                    _ => return None,
                },
                _ => return None,
            };
            Some(FType {
                base,
                array: a.array,
            })
        }
        "int" | "ifix" | "idint" | "nint" | "idnint" | "floor" | "ceiling" => {
            let has_kind = matches!(name, "int" | "nint" | "floor" | "ceiling");
            if has_kind {
                validate_const_args(args, &["a", "kind"])?;
            } else {
                validate_const_args(args, &["a"])?;
            }
            let a = infer_non_as(get_arg_expr(0, Some("a"))?)?;
            let ok = if name == "int" {
                a.base.is_numeric()
            } else {
                a.base.is_real()
            };
            if !ok {
                return None;
            }
            let k = match spec_ret {
                Some(t) => t.kind_value() as u8,
                None => eval_opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?,
            };
            Some(FType {
                base: BaseType::Integer(k),
                array: a.array,
            })
        }
        "real" | "float" | "sngl" | "dble" | "dfloat" => {
            if name == "real" {
                validate_const_args(args, &["a", "kind"])?;
            } else {
                validate_const_args(args, &["a"])?;
            }
            let a = infer_non_as(get_arg_expr(0, Some("a"))?)?;
            let base = match name {
                "real" if a.base.is_numeric() => {
                    let def_k = match a.base {
                        BaseType::Complex(k) => k,
                        _ => env.kinds.real,
                    };
                    BaseType::Real(eval_opt_kind(1, Some("kind"), def_k, TypeCategory::Real)?)
                }
                "float" | "dfloat" if a.base.is_integer() => spec_ret?,
                "sngl" if a.base.is_real() => spec_ret?,
                "dble" if a.base.is_numeric() => spec_ret?,
                _ => return None,
            };
            Some(FType {
                base,
                array: a.array,
            })
        }
        "cmplx" | "dcmplx" => {
            if name == "cmplx" {
                validate_const_args(args, &["x", "y", "kind"])?;
            } else {
                validate_const_args(args, &["x", "y"])?;
            }
            let x = infer_non_as(get_arg_expr(0, Some("x"))?)?;
            if !x.base.is_numeric() {
                return None;
            }
            let y_opt = match get_arg_expr(1, Some("y")) {
                Some(ye) => {
                    if x.base.is_complex() {
                        return None;
                    }
                    let y = infer_non_as(ye)?;
                    if !(y.base.is_integer() || y.base.is_real()) {
                        return None;
                    }
                    Some(y)
                }
                None => None,
            };
            let k = match spec_ret {
                Some(t) => t.kind_value() as u8,
                None => eval_opt_kind(2, Some("kind"), env.kinds.real, TypeCategory::Complex)?,
            };
            let array = combine_elem_arrays(
                x.array.as_ref(),
                y_opt.as_ref().and_then(|y| y.array.as_ref()),
            )?;
            Some(FType {
                base: BaseType::Complex(k),
                array,
            })
        }
        "conjg" | "dconjg" | "aimag" | "dimag" => {
            validate_const_args(args, &["z"])?;
            if args.len() != 1 {
                return None;
            }
            let z = infer_non_as(get_arg_expr(0, Some("z"))?)?;
            let BaseType::Complex(k) = z.base else {
                return None;
            };
            let base = match (spec_ret, name) {
                (Some(t), _) => t,
                (None, "conjg") => BaseType::Complex(k),
                (None, _) => BaseType::Real(k),
            };
            Some(FType {
                base,
                array: z.array,
            })
        }
        "logical" => {
            validate_const_args(args, &["l", "kind"])?;
            let l = infer_non_as(get_arg_expr(0, Some("l"))?)?;
            if !l.base.is_logical() {
                return None;
            }
            let k = eval_opt_kind(1, Some("kind"), env.kinds.logical(), TypeCategory::Logical)?;
            Some(FType {
                base: BaseType::Logical(k),
                array: l.array,
            })
        }
        "char" | "achar" => {
            validate_const_args(args, &["i", "kind"])?;
            let a = infer_non_as(get_arg_expr(0, Some("i"))?)?;
            if !a.base.is_integer() {
                return None;
            }
            eval_opt_kind(1, Some("kind"), 1, TypeCategory::Character)?;
            Some(FType {
                base: BaseType::Character(CharLen::Const(1)),
                array: a.array,
            })
        }
        "ichar" | "iachar" => {
            validate_const_args(args, &["c", "kind"])?;
            let c = infer_non_as(get_arg_expr(0, Some("c"))?)?;
            if !c.base.is_character()
                || matches!(c.base, BaseType::Character(CharLen::Const(n)) if n != 1)
            {
                return None;
            }
            let k = eval_opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
            Some(FType {
                base: BaseType::Integer(k),
                array: c.array,
            })
        }
        "mod" | "modulo" | "sign" | "dim" | "amod" | "dmod" | "isign" | "dsign" | "idim"
        | "ddim" | "atan2" | "datan2" | "hypot" => {
            let kws: &[&str] = match name {
                "mod" | "modulo" | "amod" | "dmod" => &["a", "p"],
                "atan2" | "datan2" => &["y", "x"],
                "hypot" | "dim" | "idim" | "ddim" => &["x", "y"],
                _ => &["a", "b"],
            };
            validate_const_args(args, kws)?;
            if args.len() != 2 {
                return None;
            }
            let a = infer_non_as(get_arg_expr(0, Some(kws[0]))?)?;
            let b = infer_non_as(get_arg_expr(1, Some(kws[1]))?)?;
            let base = match name {
                "isign" | "idim" if a.base.is_integer() && b.base.is_integer() => spec_ret?,
                "amod" | "dmod" | "dsign" | "ddim" | "datan2"
                    if a.base.is_real() && b.base.is_real() =>
                {
                    spec_ret?
                }
                "atan2" | "hypot" if a.base.is_real() && b.base.is_real() => {
                    BaseType::promote_numeric(a.base, b.base)
                }
                "mod" | "modulo" | "sign" | "dim"
                    if (a.base.is_integer() && b.base.is_integer())
                        || (a.base.is_real() && b.base.is_real()) =>
                {
                    BaseType::promote_numeric(a.base, b.base)
                }
                _ => return None,
            };
            let array = combine_elem_arrays(a.array.as_ref(), b.array.as_ref())?;
            Some(FType { base, array })
        }
        "max" | "min" | "max0" | "min0" | "amax0" | "amin0" | "max1" | "min1" | "amax1"
        | "amin1" | "dmax1" | "dmin1" => {
            if args.len() < 2 {
                return None;
            }
            let mut seen_kw = false;
            let mut pos = 1usize;
            let mut seen_idx: BTreeSet<usize> = BTreeSet::new();
            let mut acc_base: Option<BaseType> = None;
            let mut acc_arr: Option<ArrayType> = None;
            for arg in args {
                let CallArg::Value { keyword, expr } = arg else {
                    return None;
                };
                if let Some(kw) = keyword {
                    seen_kw = true;
                    let idx = parse_max_min_kw(kw)?;
                    if !seen_idx.insert(idx) {
                        return None;
                    }
                } else if seen_kw || !seen_idx.insert(pos) {
                    return None;
                } else {
                    pos += 1;
                }
                let ty = infer_non_as(expr)?;
                acc_arr = combine_elem_arrays(acc_arr.as_ref(), ty.array.as_ref())?;
                acc_base = Some(match acc_base {
                    None => ty.base,
                    Some(prev) => match (prev, ty.base) {
                        (BaseType::Integer(_), BaseType::Integer(_))
                        | (BaseType::Real(_), BaseType::Real(_)) => {
                            BaseType::promote_numeric(prev, ty.base)
                        }
                        (BaseType::Character(_), BaseType::Character(_)) => {
                            promote_ac_base(prev, ty.base)
                        }
                        _ => return None,
                    },
                });
            }
            if !seen_idx.contains(&1) || !seen_idx.contains(&2) {
                return None;
            }
            let ab = acc_base?;
            let base = match name {
                "max0" | "min0" | "amax0" | "amin0" if ab.is_integer() => spec_ret?,
                "max1" | "min1" | "amax1" | "amin1" | "dmax1" | "dmin1" if ab.is_real() => {
                    spec_ret?
                }
                "max" | "min" if ab.is_integer() || ab.is_real() || ab.is_character() => ab,
                _ => return None,
            };
            Some(FType {
                base,
                array: acc_arr,
            })
        }
        "sqrt" | "dsqrt" | "csqrt" | "exp" | "dexp" | "cexp" | "log" | "alog" | "dlog" | "clog"
        | "log10" | "alog10" | "dlog10" | "sin" | "dsin" | "csin" | "cos" | "dcos" | "ccos"
        | "tan" | "dtan" | "asin" | "dasin" | "acos" | "dacos" | "atan" | "datan" | "sinh"
        | "dsinh" | "cosh" | "dcosh" | "tanh" | "dtanh" | "aint" | "dint" | "anint" | "dnint" => {
            let is_kind_round = matches!(name, "aint" | "anint");
            if is_kind_round {
                validate_const_args(args, &["a", "kind"])?;
            } else {
                let kw = if matches!(name, "dint" | "dnint") {
                    "a"
                } else {
                    "x"
                };
                validate_const_args(args, &[kw])?;
                if args.len() != 1 {
                    return None;
                }
            }
            let kw0 = if matches!(name, "aint" | "dint" | "anint" | "dnint") {
                "a"
            } else {
                "x"
            };
            let a = infer_non_as(get_arg_expr(0, Some(kw0))?)?;
            let base = match name {
                "csqrt" | "cexp" | "clog" | "csin" | "ccos" if a.base.is_complex() => spec_ret?,
                "dsqrt" | "dexp" | "dlog" | "dlog10" | "dsin" | "dcos" | "dtan" | "dasin"
                | "dacos" | "datan" | "dsinh" | "dcosh" | "dtanh" | "dint" | "dnint" | "alog"
                | "alog10"
                    if a.base.is_real() =>
                {
                    spec_ret?
                }
                "aint" | "anint" if a.base.is_real() => {
                    let def_k = match a.base {
                        BaseType::Real(k) => k,
                        _ => env.kinds.real,
                    };
                    BaseType::Real(eval_opt_kind(1, Some("kind"), def_k, TypeCategory::Real)?)
                }
                "sqrt" | "exp" | "log" | "sin" | "cos"
                    if a.base.is_real() || a.base.is_complex() =>
                {
                    a.base
                }
                "log10" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh"
                    if a.base.is_real() =>
                {
                    a.base
                }
                _ => return None,
            };
            Some(FType {
                base,
                array: a.array,
            })
        }
        "iand" | "ior" | "ieor" | "ishft" | "ibset" | "ibclr" | "btest" | "not" => {
            if name == "not" {
                validate_const_args(args, &["i"])?;
                if args.len() != 1 {
                    return None;
                }
                let i = infer_non_as(get_arg_expr(0, Some("i"))?)?;
                return i.base.is_integer().then_some(i);
            }
            let kws: &[&str] = match name {
                "ishft" => &["i", "shift"],
                "ibset" | "ibclr" | "btest" => &["i", "pos"],
                _ => &["i", "j"],
            };
            validate_const_args(args, kws)?;
            if args.len() != 2 {
                return None;
            }
            let (ae, be) = (
                get_arg_expr(0, Some(kws[0]))?,
                get_arg_expr(1, Some(kws[1]))?,
            );
            let a = infer_non_as(ae)?;
            let b = infer_non_as(be)?;
            if !a.base.is_integer() || !b.base.is_integer() {
                return None;
            }
            let array = combine_elem_arrays(a.array.as_ref(), b.array.as_ref())?;
            let base = if name == "btest" {
                spec_ret?
            } else if matches!(name, "iand" | "ior" | "ieor") {
                // A BOZ argument takes the other argument's kind (F2018 16.9, IAND).
                match (boz_arg(ae), boz_arg(be)) {
                    (Some(_), Some(_)) => return None,
                    (Some(_), None) => b.base,
                    (None, Some(_)) => a.base,
                    (None, None) => BaseType::promote_numeric(a.base, b.base),
                }
            } else {
                a.base
            };
            Some(FType { base, array })
        }
        "merge" => {
            validate_const_args(args, &["tsource", "fsource", "mask"])?;
            if args.len() != 3 {
                return None;
            }
            let t = infer_non_as(get_arg_expr(0, Some("tsource"))?)?;
            let f = infer_non_as(get_arg_expr(1, Some("fsource"))?)?;
            let m = infer_non_as(get_arg_expr(2, Some("mask"))?)?;
            if !m.base.is_logical()
                || !body::base_types_compatible(t.base, f.base, env.types)
                || !body::char_const_lens_match(t.base, f.base)
            {
                return None;
            }
            let arr = combine_elem_arrays(t.array.as_ref(), f.array.as_ref())?;
            let arr = combine_elem_arrays(arr.as_ref(), m.array.as_ref())?;
            Some(FType {
                base: t.base,
                array: arr,
            })
        }
        "trim" | "adjustl" | "adjustr" | "repeat" => {
            if name == "repeat" {
                validate_const_args(args, &["string", "ncopies"])?;
                if args.len() != 2 {
                    return None;
                }
                let s = infer_non_as(get_arg_expr(0, Some("string"))?)?;
                let n = infer_non_as(get_arg_expr(1, Some("ncopies"))?)?;
                if !s.is_scalar()
                    || !s.base.is_character()
                    || !n.is_scalar()
                    || !n.base.is_integer()
                {
                    return None;
                }
                return Some(FType::scalar(BaseType::Character(CharLen::Dynamic)));
            }
            validate_const_args(args, &["string"])?;
            if args.len() != 1 {
                return None;
            }
            let s = infer_non_as(get_arg_expr(0, Some("string"))?)?;
            if !s.base.is_character() || (name == "trim" && !s.is_scalar()) {
                return None;
            }
            let base = if name == "trim" {
                BaseType::Character(CharLen::Dynamic)
            } else {
                s.base
            };
            Some(FType {
                base,
                array: s.array,
            })
        }
        "len_trim" => {
            validate_const_args(args, &["string", "kind"])?;
            let s = infer_non_as(get_arg_expr(0, Some("string"))?)?;
            if !s.base.is_character() {
                return None;
            }
            let k = eval_opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
            Some(FType {
                base: BaseType::Integer(k),
                array: s.array,
            })
        }
        _ => None,
    }
}

pub(super) fn infer_ac_items(
    items: &[ArrayCtorItem],
    explicit_base: Option<BaseType>,
    env: &ConstEnv<'_>,
    elem_base: &mut Option<BaseType>,
    count: &mut Option<i64>,
) -> Option<()> {
    for it in items {
        match it {
            ArrayCtorItem::Expr(ie) => {
                let it_ty = infer_expr_type(ie, env)?;
                if it_ty.is_assumed_size() || it_ty.base == BaseType::Procedure {
                    return None;
                }
                merge_ac_base(elem_base, explicit_base, it_ty.base, env.types)?;
                let item_n = match &it_ty.array {
                    Some(arr) => arr.const_len().and_then(|n| i64::try_from(n).ok()),
                    None => Some(1),
                };
                *count = match (*count, item_n) {
                    (Some(a), Some(b)) => a.checked_add(b),
                    _ => None,
                };
            }
            ArrayCtorItem::ImpliedDo {
                items: sub_items,
                var,
                start,
                end,
                step,
            } => {
                resolve_const_loop_var_kind(var, env)?;
                let st_ty = infer_expr_type(start, env)?;
                let en_ty = infer_expr_type(end, env)?;
                if !st_ty.is_scalar()
                    || !st_ty.base.is_integer()
                    || !en_ty.is_scalar()
                    || !en_ty.base.is_integer()
                {
                    return None;
                }
                let lo_c = eval_const_expr(start, env).and_then(|v| v.as_i64());
                let hi_c = eval_const_expr(end, env).and_then(|v| v.as_i64());
                let step_c = match step {
                    Some(se) => {
                        let s_ty = infer_expr_type(se, env)?;
                        if !s_ty.is_scalar() || !s_ty.base.is_integer() {
                            return None;
                        }
                        let c = eval_const_expr(se, env).and_then(|v| v.as_i64());
                        if c == Some(0) {
                            return None;
                        }
                        c
                    }
                    None => Some(1),
                };
                let trips = match (lo_c, hi_c, step_c) {
                    (Some(lo), Some(hi), Some(st)) => triplet_count(lo, hi, st),
                    _ => None,
                };
                let mut lv = env.loop_vars.cloned().unwrap_or_default();
                lv.insert(var.clone(), None);
                let dyn_env = env.with_loop_vars(&lv);
                let mut dyn_base = explicit_base;
                let mut dyn_count = Some(0i64);
                let dyn_ok = infer_ac_items(
                    sub_items,
                    explicit_base,
                    &dyn_env,
                    &mut dyn_base,
                    &mut dyn_count,
                )
                .is_some();
                match (trips, lo_c, step_c) {
                    (Some(0), _, _) => {
                        if !dyn_ok {
                            return None;
                        }
                        if let Some(b) = dyn_base {
                            merge_ac_base(elem_base, explicit_base, b, env.types)?;
                        }
                    }
                    (Some(t), Some(lo), Some(st)) => {
                        let fixed_char_or_non_char = !matches!(
                            dyn_base,
                            Some(BaseType::Character(
                                CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred
                            ))
                        );
                        if dyn_ok
                            && let Some(sc) = dyn_count
                            && fixed_char_or_non_char
                        {
                            if let Some(b) = dyn_base {
                                merge_ac_base(elem_base, explicit_base, b, env.types)?;
                            }
                            *count = match *count {
                                Some(a) => t.checked_mul(sc).and_then(|m| a.checked_add(m)),
                                None => None,
                            };
                        } else if t <= MAX_CONST_AC_ELEMS as i64 {
                            let mut cur = lo;
                            for _ in 0..t {
                                if !env.tick_step() {
                                    if !dyn_ok {
                                        return None;
                                    }
                                    if let Some(b) = dyn_base {
                                        merge_ac_base(elem_base, explicit_base, b, env.types)?;
                                    }
                                    *count = None;
                                    break;
                                }
                                lv.insert(var.clone(), Some(cur));
                                let trip_env = env.with_loop_vars(&lv);
                                infer_ac_items(
                                    sub_items,
                                    explicit_base,
                                    &trip_env,
                                    elem_base,
                                    count,
                                )?;
                                cur = cur.wrapping_add(st);
                            }
                        } else {
                            if !dyn_ok {
                                return None;
                            }
                            if let Some(b) = dyn_base {
                                merge_ac_base(elem_base, explicit_base, b, env.types)?;
                            }
                            *count = None;
                        }
                    }
                    _ => {
                        if !dyn_ok {
                            return None;
                        }
                        if let Some(b) = dyn_base {
                            merge_ac_base(elem_base, explicit_base, b, env.types)?;
                        }
                        *count = None;
                    }
                }
            }
        }
    }
    Some(())
}

pub(super) fn infer_expr_type(e: &Expr, env: &ConstEnv<'_>) -> Option<FType> {
    match &e.kind {
        ExprKind::Paren(inner) => {
            let it = infer_expr_type(inner, env)?;
            if it.is_assumed_size() {
                return None;
            }
            return Some(it);
        }
        ExprKind::ComplexLit { re, im } => {
            let rt = infer_expr_type(re, env)?;
            let it = infer_expr_type(im, env)?;
            if !rt.is_scalar()
                || !it.is_scalar()
                || !(rt.base.is_integer() || rt.base.is_real())
                || !(it.base.is_integer() || it.base.is_real())
            {
                return None;
            }
            let rk = match (rt.base, it.base) {
                (BaseType::Real(a), BaseType::Real(b)) => a.max(b),
                (BaseType::Real(a), _) | (_, BaseType::Real(a)) => a,
                _ => env.kinds.real,
            };
            return Some(FType::scalar(BaseType::Complex(rk)));
        }
        ExprKind::Unary { op, expr: inner } => {
            let it = infer_expr_type(inner, env)?;
            if it.is_assumed_size() {
                return None;
            }
            return match op {
                UnaryOp::Plus | UnaryOp::Minus if it.base.is_numeric() => Some(it),
                UnaryOp::Not if it.base.is_logical() => Some(it),
                _ => None,
            };
        }
        ExprKind::Binary { op, lhs, rhs } => {
            let lt = infer_expr_type(lhs, env)?;
            let rt = infer_expr_type(rhs, env)?;
            if lt.is_assumed_size() || rt.is_assumed_size() {
                return None;
            }
            let array = match (&lt.array, &rt.array) {
                (Some(la), Some(ra)) => {
                    if la.dims.len() != ra.dims.len() {
                        return None;
                    }
                    let mut dims = Vec::with_capacity(la.dims.len());
                    for (a, b) in la.dims.iter().zip(ra.dims.iter()) {
                        match (a.const_extent(), b.const_extent()) {
                            (Some(ea), Some(eb)) if ea != eb => return None,
                            (Some(_), _) => dims.push(a.clone()),
                            _ => dims.push(b.clone()),
                        }
                    }
                    Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims,
                    })
                }
                (Some(a), None) | (None, Some(a)) => Some(a.clone()),
                (None, None) => None,
            };
            let base = if matches!(op, BinaryOp::Concat) {
                if !lt.base.is_character() || !rt.base.is_character() {
                    return None;
                }
                let cl = match (lt.base, rt.base) {
                    (
                        BaseType::Character(CharLen::Const(a)),
                        BaseType::Character(CharLen::Const(b)),
                    ) => a
                        .checked_add(b)
                        .filter(|&n| n <= crate::fortran::sema::MAX_CONST_CHAR_LEN)
                        .map_or(CharLen::Dynamic, CharLen::Const),
                    _ => CharLen::Dynamic,
                };
                BaseType::Character(cl)
            } else {
                binary_result_base(op, lt.base, rt.base, env.kinds)?
            };
            return Some(FType { base, array });
        }
        ExprKind::Member { base, field } => {
            let bt = infer_expr_type(base, env)?;
            let BaseType::Derived(did) = bt.base else {
                return None;
            };
            let (_, f) = env.types.try_get_derived(did)?.find_field(field)?;
            if f.ty.base == BaseType::Procedure
                || (env.require_const && (f.is_pointer || f.is_allocatable))
            {
                return None;
            }
            if let Some(outer_arr) = bt.array {
                if outer_arr.kind == ArrayKind::AssumedSize
                    || f.is_pointer
                    || f.is_allocatable
                    || f.ty.is_array()
                {
                    return None;
                }
                return Some(FType {
                    base: f.ty.base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: outer_arr.dims,
                    }),
                });
            }
            return Some(f.ty.clone());
        }
        ExprKind::Substring { base, start, end } => {
            if is_substring_ast_expr(base, env) {
                return None;
            }
            let bt = infer_expr_type(base, env)?;
            if !bt.base.is_character() {
                if let Some(arr) = &bt.array
                    && arr.dims.len() == 1
                {
                    let dim = infer_triplet_dim(
                        &arr.dims[0],
                        arr.kind == ArrayKind::AssumedSize,
                        start.as_deref(),
                        end.as_deref(),
                        None,
                        env,
                    )?;
                    return Some(FType {
                        base: bt.base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: alloc::vec![dim],
                        }),
                    });
                }
                return None;
            }
            let cl = infer_substring_char_len(bt.base, start.as_deref(), end.as_deref(), env)?;
            return Some(FType {
                base: BaseType::Character(cl),
                array: bt.array,
            });
        }
        ExprKind::ArrayCtor { type_spec, items } => {
            let explicit_base = match type_spec {
                Some(ts) => {
                    if let TypeSpec::Character {
                        len: Some(CharLenSpec::Expr(le)),
                        ..
                    } = ts
                    {
                        let lt = infer_expr_type(le, env)?;
                        if !lt.is_scalar() || !lt.base.is_integer() {
                            return None;
                        }
                    }
                    let eb =
                        resolve_type_spec_in_env(ts, env, false, crate::fortran::span::Span::DUMMY)
                            .ok()?;
                    if matches!(
                        eb,
                        BaseType::Void
                            | BaseType::Procedure
                            | BaseType::Character(CharLen::Assumed | CharLen::Deferred)
                    ) {
                        return None;
                    }
                    Some(eb)
                }
                None => None,
            };
            let mut elem_base = explicit_base;
            let mut count: Option<i64> = Some(0);
            infer_ac_items(items, explicit_base, env, &mut elem_base, &mut count)?;
            let eb = elem_base?;
            let dim = match count {
                Some(n) => StaticDim::Const { lower: 1, upper: n },
                None => StaticDim::Dynamic {
                    lower_const: Some(1),
                },
            };
            return Some(FType {
                base: eb,
                array: Some(ArrayType {
                    kind: ArrayKind::Explicit,
                    dims: alloc::vec![dim],
                }),
            });
        }
        ExprKind::CallOrIndex { base, args } => {
            if is_substring_ast_expr(base, env) {
                return None;
            }
            let ft = if let ExprKind::Var(fname) = &base.kind {
                if env.loop_vars.is_some_and(|lv| lv.contains_key(fname)) {
                    None
                } else if env.require_const {
                    env.constants.get(fname).map(ConstVal::ftype)
                } else {
                    (!env
                        .proc_scope
                        .non_var_names
                        .is_some_and(|s| s.contains(fname)))
                    .then(|| env.var_types.get(fname).cloned())
                    .flatten()
                    .or_else(|| env.constants.get(fname).map(ConstVal::ftype))
                }
            } else {
                infer_expr_type(base, env)
            };
            if let Some(ft) = ft {
                if is_scalar_member_of_array(base, env) {
                    if ft.base.is_character()
                        && args.len() == 1
                        && let CallArg::Triplet {
                            start,
                            end,
                            stride: None,
                        } = &args[0]
                    {
                        let cl = infer_substring_char_len(
                            ft.base,
                            start.as_deref(),
                            end.as_deref(),
                            env,
                        )?;
                        return Some(FType {
                            base: BaseType::Character(cl),
                            array: ft.array,
                        });
                    }
                    return None;
                }
                if let Some(arr) = &ft.array {
                    if args.len() != arr.dims.len() {
                        return None;
                    }
                    let mut result_dims = Vec::new();
                    for (dim_idx, arg) in args.iter().enumerate() {
                        let base_is_empty = matches!(
                            arr.dims[dim_idx],
                            StaticDim::Const { lower, upper } if lower > upper
                        );
                        match arg {
                            CallArg::Triplet { start, end, stride } => {
                                let dim = infer_triplet_dim(
                                    &arr.dims[dim_idx],
                                    arr.kind == ArrayKind::AssumedSize
                                        && dim_idx + 1 == arr.dims.len(),
                                    start.as_deref(),
                                    end.as_deref(),
                                    stride.as_deref(),
                                    env,
                                )?;
                                result_dims.push(dim);
                            }
                            CallArg::Value {
                                keyword: None,
                                expr,
                            } => {
                                let sub_ty = infer_expr_type(expr, env)?;
                                if sub_ty.is_assumed_size() || !sub_ty.base.is_integer() {
                                    return None;
                                }
                                if let Some(sub_arr) = &sub_ty.array {
                                    if sub_arr.dims.len() != 1 {
                                        return None;
                                    }
                                    let dim = if base_is_empty {
                                        StaticDim::Const { lower: 1, upper: 0 }
                                    } else {
                                        sub_arr.dims[0].const_extent().map_or(
                                            StaticDim::Dynamic {
                                                lower_const: Some(1),
                                            },
                                            |ext| StaticDim::Const {
                                                lower: 1,
                                                upper: ext,
                                            },
                                        )
                                    };
                                    result_dims.push(dim);
                                }
                            }
                            _ => return None,
                        }
                    }
                    return Some(if result_dims.is_empty() {
                        FType::scalar(ft.base)
                    } else {
                        FType {
                            base: ft.base,
                            array: Some(ArrayType {
                                kind: ArrayKind::AssumedShape,
                                dims: result_dims,
                            }),
                        }
                    });
                }
                if ft.base.is_character()
                    && args.len() == 1
                    && let CallArg::Triplet {
                        start,
                        end,
                        stride: None,
                    } = &args[0]
                {
                    let cl =
                        infer_substring_char_len(ft.base, start.as_deref(), end.as_deref(), env)?;
                    return Some(FType::scalar(BaseType::Character(cl)));
                }
            }
            if !env.require_const
                && let Some(mold) = extract_null_mold_arg(e, env)
            {
                return infer_expr_type(mold, env);
            }
        }
        _ => {}
    }
    if let ExprKind::Var(vn) = &e.kind
        && env.loop_vars.is_some_and(|lv| lv.contains_key(vn))
    {
        return Some(FType::scalar(BaseType::Integer(loop_var_int_kind(vn, env))));
    }
    if let Some(cv) = eval_const_expr(e, env) {
        return Some(cv.ftype());
    }
    if let ExprKind::CallOrIndex { base, args } = &e.kind
        && let ExprKind::Var(fname) = &base.kind
        && !env.loop_vars.is_some_and(|lv| lv.contains_key(fname))
    {
        if let Some(&did) = env.derived_map.get(fname) {
            return infer_struct_ctor_type(did, args, env);
        }
        if !env.constants.contains_key(fname)
            && !env
                .var_types
                .get(fname)
                .is_some_and(|t| t.is_array() || t.base == BaseType::Procedure)
            && !env.is_blocked_non_intr(fname)
        {
            let iname = env.resolve_intr_name(fname);
            if let Some(ty) = infer_symbolic_intrinsic_type(iname, args, env) {
                return Some(ty);
            }
        }
    }
    if let ExprKind::Var(vn) = &e.kind {
        if env.require_const
            || env.derived_map.contains_key(vn)
            || env
                .proc_scope
                .external_names
                .is_some_and(|m| m.contains_key(vn))
            || env
                .proc_scope
                .intrinsic_names
                .is_some_and(|m| m.contains_key(vn))
            || env.proc_scope.extra_intr.is_some_and(|s| s.contains(vn))
            || env
                .proc_scope
                .extra_non_intr
                .is_some_and(|s| s.contains(vn))
            || env
                .proc_scope
                .stmt_funcs
                .is_some_and(|m| m.contains_key(vn))
            || env.proc_scope.non_var_names.is_some_and(|s| s.contains(vn))
        {
            return None;
        }
        if let Some(ft) = env.var_types.get(vn) {
            return (ft.base != BaseType::Procedure).then(|| ft.clone());
        }
        if env.proc_scope.procs.is_some_and(|m| m.contains_key(vn))
            || env.proc_scope.generics.is_some_and(|m| m.contains_key(vn))
        {
            return None;
        }
        if let Some(imp) = env.implicit
            && let Some(first) = vn.as_bytes().first()
            && let Some(&bt) = imp.get(&first.to_ascii_lowercase())
        {
            return Some(FType::scalar(bt));
        }
    }
    None
}

pub(super) fn is_substring_ast_expr(e: &Expr, env: &ConstEnv<'_>) -> bool {
    match &e.kind {
        ExprKind::Paren(inner) => is_substring_ast_expr(inner, env),
        ExprKind::Substring { base, .. } => {
            infer_expr_type(base, env).is_some_and(|t| t.base.is_character())
        }
        ExprKind::CallOrIndex { base, args } => {
            args.len() == 1
                && matches!(&args[0], CallArg::Triplet { stride: None, .. })
                && infer_expr_type(base, env).is_some_and(|t| {
                    t.base.is_character() && (t.is_scalar() || is_scalar_member_of_array(base, env))
                })
        }
        _ => false,
    }
}

pub(super) fn is_scalar_member_of_array(base: &Expr, env: &ConstEnv<'_>) -> bool {
    let ExprKind::Member { base: mb, field } = &base.kind else {
        return false;
    };
    let Some(mt) = infer_expr_type(mb, env) else {
        return false;
    };
    if mt.array.is_none() {
        return false;
    }
    let BaseType::Derived(did) = mt.base else {
        return false;
    };
    env.types
        .try_get_derived(did)
        .and_then(|dt| dt.find_field(field))
        .is_some_and(|(_, f)| f.ty.is_scalar())
}
