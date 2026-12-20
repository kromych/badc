//! Constant-expression intrinsic folding, inquiry parameters, and raw byte layout.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::super::super::ast::*;
use super::super::super::kinds::TypeCategory;
use super::super::super::types::*;
use super::super::intrinsics::lookup_intrinsic_fn;
use super::super::{body, try_coerce_scalar_const};
use super::infer::{get_const_arg_expr, infer_expr_type};
use super::{
    ConstEnv, MAX_CONST_AC_ELEMS, MAX_CONST_BYTES, boz_arg, boz_to_const, const_as_complex,
    const_val_mem_cost, dim_extent, dims_conform, eval_const_expr, eval_kind_arg, fortran_str_cmp,
    map_const_elem, max_real_kind, normalize_int_kind, one_based_dims, round_real_kind,
    trim_end_spaces, trunc_int_kind,
};

pub(crate) fn parse_max_min_kw(kw: &str) -> Option<usize> {
    kw.strip_prefix('a')
        .filter(|rest| {
            !rest.is_empty() && !rest.starts_with('0') && rest.bytes().all(|b| b.is_ascii_digit())
        })
        .and_then(|rest| rest.parse::<usize>().ok())
}

pub(super) fn validate_const_args(args: &[CallArg], param_kws: &[&str]) -> Option<()> {
    let mut seen_kw = false;
    let mut pos = 0usize;
    let mut seen_mask = 0u32;
    for a in args {
        let CallArg::Value { keyword, .. } = a else {
            return None;
        };
        let slot = if let Some(kw) = keyword {
            seen_kw = true;
            param_kws.iter().position(|&k| k == kw.as_str())?
        } else {
            if seen_kw || pos >= param_kws.len() {
                return None;
            }
            let p = pos;
            pos += 1;
            p
        };
        let bit = 1u32 << slot;
        if (seen_mask & bit) != 0 {
            return None;
        }
        seen_mask |= bit;
    }
    Some(())
}

/// Evaluate compile-time Fortran inquiry and elemental intrinsics.
pub(crate) fn eval_const_intrinsic(
    name: &str,
    args: &[CallArg],
    env: &ConstEnv<'_>,
) -> Option<ConstVal> {
    let local_steps;
    let budgeted;
    let env = if env.step_budget.is_some() && !env.require_const {
        env
    } else {
        local_steps = core::cell::Cell::new(0usize);
        budgeted = ConstEnv {
            step_budget: env.step_budget.or(Some(&local_steps)),
            require_const: false,
            ..*env
        };
        &budgeted
    };
    ConstCall { name, args, env }.eval_inquiry()
}

/// An intrinsic reference being folded and the environment its arguments evaluate in.
struct ConstCall<'a> {
    name: &'a str,
    args: &'a [CallArg],
    env: &'a ConstEnv<'a>,
}

impl<'a> ConstCall<'a> {
    fn arg(&self, idx: usize, kw: Option<&str>) -> Option<&'a Expr> {
        get_const_arg_expr(self.args, idx, kw)
    }

    fn opt_i64(&self, idx: usize, kw: Option<&str>, default: i64) -> Option<i64> {
        match self.arg(idx, kw) {
            None => Some(default),
            Some(e) => eval_const_expr(e, self.env)?.as_i64(),
        }
    }

    fn opt_kind(
        &self,
        pos: usize,
        kw: Option<&str>,
        default: u8,
        category: TypeCategory,
    ) -> Option<u8> {
        eval_kind_arg(self.arg(pos, kw), default, category, self.env)
    }

    /// The result type the intrinsic table gives this name, as for a specific name.
    fn specific_ret(&self) -> Option<BaseType> {
        lookup_intrinsic_fn(self.name, self.env.kinds).and_then(|s| s.specific_ret)
    }

    fn arg_type(&self, e: &Expr) -> Option<FType> {
        infer_expr_type(e, self.env)
    }

    /// The only argument, positional or keyword `kw`.
    fn single_arg(&self, kw: &str) -> Option<&'a Expr> {
        validate_const_args(self.args, &[kw])?;
        if self.args.len() != 1 {
            return None;
        }
        self.arg(0, Some(kw))
    }

    fn single_arg_type(&self, kw: &str) -> Option<FType> {
        self.arg_type(self.single_arg(kw)?)
    }

    /// Inquiry, kind-selection, IEEE support, and I/O status functions.
    fn eval_inquiry(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        match name {
            "kind" | "bit_size" | "huge" | "tiny" | "epsilon" | "radix" | "digits"
            | "minexponent" | "maxexponent" | "precision" | "range" => {
                let kw = if name == "bit_size" { "i" } else { "x" };
                eval_type_inquiry(name, self.single_arg_type(kw)?.base, env.kinds.int)
            }
            "storage_size" => {
                validate_const_args(args, &["a", "kind"])?;
                let a = self.arg(0, Some("a"))?;
                let k = self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                let ty = self.arg_type(a)?;
                if matches!(
                    ty.base,
                    BaseType::Void
                        | BaseType::Procedure
                        | BaseType::Character(
                            CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic
                        )
                ) {
                    return None;
                }
                let bits = (env.types.base_size_of(ty.base) as i64).saturating_mul(8);
                Some(ConstVal::Int(trunc_int_kind(bits, k), k))
            }
            "rank" => {
                validate_const_args(args, &["a"])?;
                let a = self.arg(0, Some("a"))?;
                let ty = self.arg_type(a)?;
                if ty.is_assumed_rank() {
                    return None;
                }
                Some(ConstVal::Int(ty.rank() as i64, env.kinds.int))
            }
            "new_line" => {
                validate_const_args(args, &["a"])?;
                let a = self.arg(0, Some("a"))?;
                let ty = self.arg_type(a)?;
                if !ty.base.is_character() {
                    return None;
                }
                Some(ConstVal::Char(alloc::vec![b'\n']))
            }
            "compiler_version" => {
                validate_const_args(args, &[])?;
                Some(ConstVal::Char(b"badc Fortran 90".to_vec()))
            }
            "compiler_options" => {
                validate_const_args(args, &[])?;
                Some(ConstVal::Char(Vec::new()))
            }
            "is_iostat_end" => {
                let v = eval_const_expr(self.single_arg("i")?, env)?.as_i64()?;
                Some(ConstVal::Logical(v == -1, env.kinds.logical()))
            }
            "is_iostat_eor" => {
                let v = eval_const_expr(self.single_arg("i")?, env)?.as_i64()?;
                Some(ConstVal::Logical(v == -2, env.kinds.logical()))
            }
            "selected_int_kind" => {
                let r = eval_const_expr(self.single_arg("r")?, env)?.as_i64()?;
                Some(ConstVal::Int(selected_int_kind(r), env.kinds.int))
            }
            "selected_real_kind" => {
                validate_const_args(args, &["p", "r", "radix"])?;
                if args.is_empty() {
                    return None;
                }
                let p = self.opt_i64(0, Some("p"), 0)?;
                let r = self.opt_i64(1, Some("r"), 0)?;
                let radix = self.opt_i64(2, Some("radix"), 2)?;
                Some(ConstVal::Int(
                    selected_real_kind(p, r, radix),
                    env.kinds.int,
                ))
            }
            "ieee_support_datatype"
            | "ieee_support_denormal"
            | "ieee_support_divide"
            | "ieee_support_inf"
            | "ieee_support_io"
            | "ieee_support_nan"
            | "ieee_support_sqrt"
            | "ieee_support_standard"
            | "ieee_support_underflow_control" => {
                validate_const_args(args, &["x"])?;
                if let Some(xe) = self.arg(0, Some("x")) {
                    let ty = self.arg_type(xe)?;
                    if !ty.base.is_real() {
                        return None;
                    }
                }
                Some(ConstVal::Logical(true, env.kinds.logical()))
            }
            "size" => {
                validate_const_args(args, &["array", "dim", "kind"])?;
                let e = self.arg(0, Some("array"))?;
                let dim = match self.arg(1, Some("dim")) {
                    None => None,
                    Some(de) => Some(eval_const_expr(de, env)?.as_i64()?),
                };
                let k = self.opt_kind(2, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                if let Some(ConstVal::Array { dims, elems, .. }) = eval_const_expr(e, env) {
                    if let Some(d) = dim {
                        let idx = usize::try_from(d.checked_sub(1)?).ok()?;
                        let (lo, hi) = *dims.get(idx)?;
                        return Some(ConstVal::Int(trunc_int_kind(dim_extent(lo, hi), k), k));
                    }
                    return Some(ConstVal::Int(trunc_int_kind(elems.len() as i64, k), k));
                }
                if let Some(ty) = self.arg_type(e)
                    && let Some(arr) = &ty.array
                {
                    if let Some(d) = dim {
                        let idx = usize::try_from(d.checked_sub(1)?).ok()?;
                        return arr
                            .dims
                            .get(idx)
                            .and_then(|dd| dd.const_extent())
                            .map(|n| ConstVal::Int(trunc_int_kind(n, k), k));
                    }
                    return arr
                        .const_len()
                        .map(|n| ConstVal::Int(trunc_int_kind(n as i64, k), k));
                }
                None
            }
            _ => self.eval_character(),
        }
    }

    /// Character length, trimming, repetition, and code conversion.
    fn eval_character(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        match name {
            "len" => {
                validate_const_args(args, &["string", "kind"])?;
                let e = self.arg(0, Some("string"))?;
                let k = self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                if let Some(ConstVal::Char(s)) = eval_const_expr(e, env) {
                    return Some(ConstVal::Int(trunc_int_kind(s.len() as i64, k), k));
                }
                if let Some(ty) = self.arg_type(e)
                    && let BaseType::Character(CharLen::Const(n)) = ty.base
                {
                    return Some(ConstVal::Int(trunc_int_kind(n as i64, k), k));
                }
                None
            }
            "len_trim" => {
                validate_const_args(args, &["string", "kind"])?;
                let s = eval_const_expr(self.arg(0, Some("string"))?, env)?;
                let k = self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                let ConstVal::Char(st) = s else { return None };
                Some(ConstVal::Int(
                    trunc_int_kind(trim_end_spaces(&st).len() as i64, k),
                    k,
                ))
            }
            "trim" => {
                validate_const_args(args, &["string"])?;
                let ConstVal::Char(st) = eval_const_expr(self.arg(0, Some("string"))?, env)? else {
                    return None;
                };
                Some(ConstVal::Char(trim_end_spaces(&st).to_vec()))
            }
            "repeat" => {
                validate_const_args(args, &["string", "ncopies"])?;
                if args.len() != 2 {
                    return None;
                }
                let ConstVal::Char(st) = eval_const_expr(self.arg(0, Some("string"))?, env)? else {
                    return None;
                };
                let n =
                    usize::try_from(eval_const_expr(self.arg(1, Some("ncopies"))?, env)?.as_i64()?)
                        .ok()?;
                let total = st.len().checked_mul(n)?;
                if total > crate::fortran::sema::MAX_CONST_CHAR_LEN {
                    return None;
                }
                if total == 0 {
                    return Some(ConstVal::Char(Vec::new()));
                }
                let mut out = Vec::with_capacity(total);
                for _ in 0..n {
                    out.extend_from_slice(&st);
                }
                Some(ConstVal::Char(out))
            }
            "ichar" | "iachar" => {
                validate_const_args(args, &["c", "kind"])?;
                let ConstVal::Char(bytes) = eval_const_expr(self.arg(0, Some("c"))?, env)? else {
                    return None;
                };
                if bytes.len() != 1 {
                    return None;
                }
                let k = self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                Some(ConstVal::Int(trunc_int_kind(i64::from(bytes[0]), k), k))
            }
            "char" | "achar" => {
                validate_const_args(args, &["i", "kind"])?;
                let n = eval_const_expr(self.arg(0, Some("i"))?, env)?.as_i64()?;
                self.opt_kind(1, Some("kind"), 1, TypeCategory::Character)?;
                Some(ConstVal::Char(alloc::vec![n as u8]))
            }
            _ => self.eval_conversion(),
        }
    }

    /// Conversions to INTEGER and REAL.
    fn eval_conversion(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        if matches!(name, "int" | "real" | "dble")
            && let Some(bits) = self.arg(0, Some("a")).and_then(boz_arg)
        {
            validate_const_args(
                args,
                if name == "dble" {
                    &["a"]
                } else {
                    &["a", "kind"]
                },
            )?;
            let target = match name {
                "int" => BaseType::Integer(self.opt_kind(
                    1,
                    Some("kind"),
                    env.kinds.int,
                    TypeCategory::Integer,
                )?),
                "real" => BaseType::Real(self.opt_kind(
                    1,
                    Some("kind"),
                    env.kinds.real,
                    TypeCategory::Real,
                )?),
                _ => self.specific_ret()?,
            };
            return boz_to_const(bits, target);
        }
        match name {
            "int" | "ifix" | "idint" => {
                if name == "int" {
                    validate_const_args(args, &["a", "kind"])?;
                } else {
                    validate_const_args(args, &["a"])?;
                }
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                let k = match self.specific_ret() {
                    Some(t) => t.kind_value() as u8,
                    None => self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?,
                };
                if name != "int" && !v.base_type().is_real() {
                    return None;
                }
                map_const_elem(
                    v,
                    |eb| {
                        if name == "int" {
                            eb.is_numeric().then_some(BaseType::Integer(k))
                        } else {
                            eb.is_real().then_some(BaseType::Integer(k))
                        }
                    },
                    |elem| {
                        let n = match elem {
                            ConstVal::Int(i, _) if name == "int" => *i,
                            ConstVal::Real(r, _) => *r as i64,
                            ConstVal::Complex(r, _, _) if name == "int" => *r as i64,
                            _ => return None,
                        };
                        Some(ConstVal::Int(trunc_int_kind(n, k), k))
                    },
                )
            }
            "nint" | "idnint" => {
                if name == "nint" {
                    validate_const_args(args, &["a", "kind"])?;
                } else {
                    validate_const_args(args, &["a"])?;
                }
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                if !v.base_type().is_real() {
                    return None;
                }
                let k = match self.specific_ret() {
                    Some(t) => t.kind_value() as u8,
                    None => self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?,
                };
                map_const_elem(
                    v,
                    |eb| eb.is_real().then_some(BaseType::Integer(k)),
                    |elem| {
                        let ConstVal::Real(r, _) = elem else {
                            return None;
                        };
                        Some(ConstVal::Int(
                            trunc_int_kind(crate::math::round(*r) as i64, k),
                            k,
                        ))
                    },
                )
            }
            "floor" => {
                validate_const_args(args, &["a", "kind"])?;
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                if !v.base_type().is_real() {
                    return None;
                }
                let k = self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                map_const_elem(
                    v,
                    |eb| eb.is_real().then_some(BaseType::Integer(k)),
                    |elem| {
                        let ConstVal::Real(r, _) = elem else {
                            return None;
                        };
                        Some(ConstVal::Int(
                            trunc_int_kind(crate::math::floor(*r) as i64, k),
                            k,
                        ))
                    },
                )
            }
            "ceiling" => {
                validate_const_args(args, &["a", "kind"])?;
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                if !v.base_type().is_real() {
                    return None;
                }
                let k = self.opt_kind(1, Some("kind"), env.kinds.int, TypeCategory::Integer)?;
                map_const_elem(
                    v,
                    |eb| eb.is_real().then_some(BaseType::Integer(k)),
                    |elem| {
                        let ConstVal::Real(r, _) = elem else {
                            return None;
                        };
                        Some(ConstVal::Int(
                            trunc_int_kind(crate::math::ceil(*r) as i64, k),
                            k,
                        ))
                    },
                )
            }
            "real" | "float" | "sngl" => {
                if name == "real" {
                    validate_const_args(args, &["a", "kind"])?;
                } else {
                    validate_const_args(args, &["a"])?;
                }
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                if name == "float" && !v.base_type().is_integer() {
                    return None;
                }
                if name == "sngl" && !v.base_type().is_real() {
                    return None;
                }
                let k = match (self.specific_ret(), v.base_type()) {
                    (Some(t), _) => t.kind_value() as u8,
                    (None, BaseType::Complex(ck)) => {
                        self.opt_kind(1, Some("kind"), ck, TypeCategory::Real)?
                    }
                    (None, _) => {
                        self.opt_kind(1, Some("kind"), env.kinds.real, TypeCategory::Real)?
                    }
                };
                map_const_elem(
                    v,
                    |eb| eb.is_numeric().then_some(BaseType::Real(k)),
                    |elem| {
                        let r = match elem {
                            ConstVal::Complex(re, _, _) if name == "real" => *re,
                            _ => elem.as_f64()?,
                        };
                        Some(ConstVal::Real(round_real_kind(r, k), k))
                    },
                )
            }
            "dble" | "dfloat" | "dreal" => {
                validate_const_args(args, &["a"])?;
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                if name == "dfloat" && !v.base_type().is_integer() {
                    return None;
                }
                map_const_elem(
                    v,
                    |eb| eb.is_numeric().then_some(BaseType::REAL8),
                    |elem| {
                        let r = match elem {
                            ConstVal::Complex(re, _, _) => *re,
                            _ => elem.as_f64()?,
                        };
                        Some(ConstVal::Real(r, 8))
                    },
                )
            }
            _ => self.eval_complex(),
        }
    }

    /// COMPLEX construction and parts.
    fn eval_complex(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        match name {
            "cmplx" | "dcmplx" => {
                if name == "dcmplx" {
                    validate_const_args(args, &["x", "y"])?;
                } else {
                    validate_const_args(args, &["x", "y", "kind"])?;
                }
                let k = match self.specific_ret() {
                    Some(t) => t.kind_value() as u8,
                    None => {
                        self.opt_kind(2, Some("kind"), env.kinds.real, TypeCategory::Complex)?
                    }
                };
                // A BOZ part converts as by REAL(part, KIND) (F2018 16.9, CMPLX).
                let part = |e: &Expr| match boz_arg(e) {
                    Some(bits) => boz_to_const(bits, BaseType::Real(k)),
                    None => eval_const_expr(e, env),
                };
                let re = part(self.arg(0, Some("x"))?)?;
                let im_opt = match self.arg(1, Some("y")) {
                    None => None,
                    Some(e) => Some(part(e)?),
                };
                if re.base_type().is_complex() && im_opt.is_some() {
                    return None;
                }
                let to_c = |r_val: &ConstVal, i_val: Option<&ConstVal>| -> Option<ConstVal> {
                    let (r, i_def) = match r_val {
                        ConstVal::Complex(rr, ii, _) => (*rr, *ii),
                        _ => (r_val.as_f64()?, 0.0),
                    };
                    let im = match i_val {
                        Some(iv) => iv.as_f64()?,
                        None => i_def,
                    };
                    Some(ConstVal::Complex(
                        round_real_kind(r, k),
                        round_real_kind(im, k),
                        k,
                    ))
                };
                if matches!(re, ConstVal::Array { .. })
                    || matches!(im_opt, Some(ConstVal::Array { .. }))
                {
                    let (dims, len) = match (&re, &im_opt) {
                        (
                            ConstVal::Array {
                                dims: dr,
                                elems: er,
                                ..
                            },
                            Some(ConstVal::Array {
                                dims: di,
                                elems: ei,
                                ..
                            }),
                        ) if dims_conform(dr, di) && er.len() == ei.len() => {
                            (dr.as_slice(), er.len())
                        }
                        (ConstVal::Array { .. }, Some(ConstVal::Array { .. })) => return None,
                        (ConstVal::Array { dims, elems, .. }, _) => (dims.as_slice(), elems.len()),
                        (_, Some(ConstVal::Array { dims, elems, .. })) => {
                            (dims.as_slice(), elems.len())
                        }
                        _ => unreachable!(),
                    };
                    if !re.base_type().is_numeric() {
                        return None;
                    }
                    if let Some(imv) = &im_opt
                        && (!imv.base_type().is_numeric() || imv.base_type().is_complex())
                    {
                        return None;
                    }
                    let mut out = Vec::with_capacity(len);
                    let mut bytes = 24usize;
                    for i in 0..len {
                        let r_el = match &re {
                            ConstVal::Array { elems, .. } => &elems[i],
                            s => s,
                        };
                        let i_el = im_opt.as_ref().map(|imv| match imv {
                            ConstVal::Array { elems, .. } => &elems[i],
                            s => s,
                        });
                        let v = to_c(r_el, i_el)?;
                        bytes = bytes.saturating_add(const_val_mem_cost(&v));
                        if bytes > MAX_CONST_BYTES {
                            return None;
                        }
                        out.push(v);
                    }
                    Some(ConstVal::Array {
                        elem_base: BaseType::Complex(k),
                        dims: one_based_dims(dims),
                        elems: out,
                    })
                } else {
                    to_c(&re, im_opt.as_ref())
                }
            }
            "aimag" | "dimag" => {
                validate_const_args(args, &["z"])?;
                let v = eval_const_expr(self.arg(0, Some("z"))?, env)?;
                map_const_elem(
                    v,
                    |eb| match eb {
                        BaseType::Complex(ck) => {
                            Some(BaseType::Real(if name == "dimag" { 8 } else { ck }))
                        }
                        _ => None,
                    },
                    |elem| {
                        let ConstVal::Complex(_, im, k) = elem else {
                            return None;
                        };
                        Some(ConstVal::Real(*im, if name == "dimag" { 8 } else { *k }))
                    },
                )
            }
            "conjg" | "dconjg" => {
                validate_const_args(args, &["z"])?;
                let v = eval_const_expr(self.arg(0, Some("z"))?, env)?;
                let force_8 = name == "dconjg";
                map_const_elem(
                    v,
                    |eb| match eb {
                        BaseType::Complex(ck) => {
                            Some(BaseType::Complex(if force_8 { 8 } else { ck }))
                        }
                        _ => None,
                    },
                    |elem| {
                        let ConstVal::Complex(re, im, k) = elem else {
                            return None;
                        };
                        let rk = if force_8 { 8 } else { *k };
                        Some(ConstVal::Complex(
                            round_real_kind(*re, rk),
                            round_real_kind(-*im, rk),
                            rk,
                        ))
                    },
                )
            }
            _ => self.eval_arithmetic(),
        }
    }

    /// Absolute value, elementary functions, extrema, remainders, and sign transfer.
    fn eval_arithmetic(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        match name {
            "abs" | "iabs" | "dabs" | "cabs" | "zabs" | "cdabs" => {
                validate_const_args(args, &["a"])?;
                let v = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                let spec = self.specific_ret();
                let arg_ok = |eb: BaseType| match name {
                    "abs" => eb.is_numeric(),
                    "iabs" => eb.is_integer(),
                    "dabs" => eb.is_real(),
                    _ => eb.is_complex(),
                };
                map_const_elem(
                    v,
                    |eb| {
                        arg_ok(eb).then(|| {
                            spec.unwrap_or(match eb {
                                BaseType::Complex(ck) => BaseType::Real(ck),
                                b => b,
                            })
                        })
                    },
                    |elem| {
                        if !arg_ok(elem.base_type()) {
                            return None;
                        }
                        let a = match elem {
                            ConstVal::Int(n, k) => {
                                ConstVal::Int(trunc_int_kind(n.wrapping_abs(), *k), *k)
                            }
                            ConstVal::Real(x, k) => ConstVal::Real(crate::math::fabs(*x), *k),
                            ConstVal::Complex(r, i, k) => {
                                ConstVal::Real(round_real_kind(crate::math::hypot(*r, *i), *k), *k)
                            }
                            _ => return None,
                        };
                        match spec {
                            Some(t) => try_coerce_scalar_const(a, t, None).ok(),
                            None => Some(a),
                        }
                    },
                )
            }
            "sqrt" | "dsqrt" | "exp" | "dexp" | "log" | "alog" | "dlog" | "log10" | "alog10"
            | "dlog10" | "sin" | "dsin" | "cos" | "dcos" | "tan" | "dtan" | "asin" | "dasin"
            | "acos" | "dacos" | "atan" | "datan" => {
                validate_const_args(args, &["x"])?;
                let f: fn(f64) -> f64 = match name {
                    "sqrt" | "dsqrt" => crate::math::sqrt,
                    "exp" | "dexp" => crate::math::exp,
                    "log" | "alog" | "dlog" => crate::math::log,
                    "log10" | "alog10" | "dlog10" => crate::math::log10,
                    "sin" | "dsin" => crate::math::sin,
                    "cos" | "dcos" => crate::math::cos,
                    "tan" | "dtan" => crate::math::tan,
                    "asin" | "dasin" => crate::math::asin,
                    "acos" | "dacos" => crate::math::acos,
                    _ => crate::math::atan,
                };
                let spec_k = self.specific_ret().map(|t| t.kind_value() as u8);
                let v = eval_const_expr(self.arg(0, Some("x"))?, env)?;
                map_const_elem(
                    v,
                    |eb| match eb {
                        BaseType::Real(rk) => Some(BaseType::Real(spec_k.unwrap_or(rk))),
                        BaseType::Complex(ck)
                            if matches!(name, "sqrt" | "exp" | "log" | "sin" | "cos") =>
                        {
                            Some(BaseType::Complex(ck))
                        }
                        _ => None,
                    },
                    |elem| {
                        let ConstVal::Real(x, rk) = elem else {
                            return None;
                        };
                        let k = spec_k.unwrap_or(*rk);
                        let r = round_real_kind(f(*x), k);
                        Some(ConstVal::Real(r, k))
                    },
                )
            }
            "atan2" | "datan2" => {
                validate_const_args(args, &["y", "x"])?;
                let y = eval_const_expr(self.arg(0, Some("y"))?, env)?;
                let x = eval_const_expr(self.arg(1, Some("x"))?, env)?;
                if !y.base_type().is_real() || !x.base_type().is_real() {
                    return None;
                }
                let k = match self.specific_ret() {
                    Some(t) => t.kind_value() as u8,
                    None => max_real_kind(&y, &x, env.kinds.real),
                };
                let yf = round_real_kind(y.as_f64()?, k);
                let xf = round_real_kind(x.as_f64()?, k);
                Some(ConstVal::Real(
                    round_real_kind(crate::math::atan2(yf, xf), k),
                    k,
                ))
            }
            "max" | "max0" | "amax1" | "dmax1" | "amax0" | "max1" | "min" | "min0" | "amin1"
            | "dmin1" | "amin0" | "min1" => self.eval_max_min(),
            "mod" | "amod" | "dmod" => {
                validate_const_args(args, &["a", "p"])?;
                let a = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                let p = eval_const_expr(self.arg(1, Some("p"))?, env)?;
                match (name, a, p) {
                    ("mod", ConstVal::Int(x, ka), ConstVal::Int(y, kb)) => {
                        if y == 0 {
                            return None;
                        }
                        let k = ka.max(kb);
                        Some(ConstVal::Int(trunc_int_kind(x.wrapping_rem(y), k), k))
                    }
                    (_, ConstVal::Real(rx, ka), ConstVal::Real(ry, kb)) => {
                        let k = match self.specific_ret() {
                            Some(t) => t.kind_value() as u8,
                            None => ka.max(kb),
                        };
                        let x = round_real_kind(rx, k);
                        let y = round_real_kind(ry, k);
                        Some(ConstVal::Real(
                            round_real_kind(crate::math::fmod(x, y), k),
                            k,
                        ))
                    }
                    _ => None,
                }
            }
            "modulo" => {
                validate_const_args(args, &["a", "p"])?;
                let a = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                let p = eval_const_expr(self.arg(1, Some("p"))?, env)?;
                match (a, p) {
                    (ConstVal::Int(x, ka), ConstVal::Int(y, kb)) => {
                        if y == 0 {
                            return None;
                        }
                        let mut r = x.wrapping_rem(y);
                        if r != 0 && (r < 0) != (y < 0) {
                            r = r.wrapping_add(y);
                        }
                        let k = ka.max(kb);
                        Some(ConstVal::Int(trunc_int_kind(r, k), k))
                    }
                    (ConstVal::Real(rx, ka), ConstVal::Real(ry, kb)) => {
                        let k = ka.max(kb);
                        let x = round_real_kind(rx, k);
                        let y = round_real_kind(ry, k);
                        Some(ConstVal::Real(
                            round_real_kind(x - crate::math::floor(x / y) * y, k),
                            k,
                        ))
                    }
                    _ => None,
                }
            }
            "sign" | "isign" | "dsign" => {
                validate_const_args(args, &["a", "b"])?;
                let a = eval_const_expr(self.arg(0, Some("a"))?, env)?;
                let b = eval_const_expr(self.arg(1, Some("b"))?, env)?;
                match (name, a, b) {
                    ("sign" | "isign", ConstVal::Int(x, ka), ConstVal::Int(y, kb)) => {
                        let mag = x.wrapping_abs();
                        let r = if y < 0 { mag.wrapping_neg() } else { mag };
                        let k = if name == "isign" { 4 } else { ka.max(kb) };
                        Some(ConstVal::Int(trunc_int_kind(r, k), k))
                    }
                    ("sign" | "dsign", ConstVal::Real(rx, ka), ConstVal::Real(ry, kb)) => {
                        let k = if name == "dsign" { 8 } else { ka.max(kb) };
                        let x = round_real_kind(rx, k);
                        let y = round_real_kind(ry, k);
                        Some(ConstVal::Real(
                            round_real_kind(crate::math::copysign(x, y), k),
                            k,
                        ))
                    }
                    _ => None,
                }
            }
            _ => self.eval_bit(),
        }
    }

    /// Bitwise operations and shifts.
    fn eval_bit(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        match name {
            "iand" | "ior" | "ieor" => {
                validate_const_args(args, &["i", "j"])?;
                let (ie, je) = (self.arg(0, Some("i"))?, self.arg(1, Some("j"))?);
                // A BOZ argument takes the other argument's kind (F2018 16.9, IAND).
                let (a, b) = match (boz_arg(ie), boz_arg(je)) {
                    (Some(_), Some(_)) => return None,
                    (Some(bits), None) => {
                        let b = eval_const_expr(je, env)?;
                        (boz_to_const(bits, b.base_type())?, b)
                    }
                    (None, Some(bits)) => {
                        let a = eval_const_expr(ie, env)?;
                        let b = boz_to_const(bits, a.base_type())?;
                        (a, b)
                    }
                    (None, None) => (eval_const_expr(ie, env)?, eval_const_expr(je, env)?),
                };
                if !a.base_type().is_integer() || !b.base_type().is_integer() {
                    return None;
                }
                let k = normalize_int_kind(
                    a.base_type().kind_value().max(b.base_type().kind_value()) as u8,
                );
                let (x, y) = (a.as_i64()?, b.as_i64()?);
                let r = match name {
                    "iand" => x & y,
                    "ior" => x | y,
                    _ => x ^ y,
                };
                Some(ConstVal::Int(trunc_int_kind(r, k), k))
            }
            "not" => {
                validate_const_args(args, &["i"])?;
                let a = eval_const_expr(self.arg(0, Some("i"))?, env)?;
                let k = normalize_int_kind(a.base_type().kind_value() as u8);
                Some(ConstVal::Int(trunc_int_kind(!a.as_i64()?, k), k))
            }
            "ishft" => {
                validate_const_args(args, &["i", "shift"])?;
                let a = eval_const_expr(self.arg(0, Some("i"))?, env)?;
                let sh = eval_const_expr(self.arg(1, Some("shift"))?, env)?.as_i64()?;
                let k = normalize_int_kind(a.base_type().kind_value() as u8);
                let bits = u32::from(k) * 8;
                let mask = if bits == 64 {
                    u64::MAX
                } else {
                    (1u64 << bits) - 1
                };
                let u = (a.as_i64()? as u64) & mask;
                let r = if sh.unsigned_abs() >= u64::from(bits) {
                    0
                } else if sh >= 0 {
                    (u << sh) & mask
                } else {
                    u >> (-sh)
                };
                Some(ConstVal::Int(trunc_int_kind(r as i64, k), k))
            }
            _ => self.eval_array(),
        }
    }

    /// TRANSFER, RESHAPE, and MERGE.
    fn eval_array(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        match name {
            "transfer" => {
                validate_const_args(args, &["source", "mold", "size"])?;
                let src_e = self.arg(0, Some("source"))?;
                let mold_e = self.arg(1, Some("mold"))?;
                let src_val = eval_const_expr(src_e, env)?;
                let mold_ty = self
                    .arg_type(mold_e)
                    .or_else(|| eval_const_expr(mold_e, env).map(|cv| cv.ftype()))?;
                let dst_base = mold_ty.base;
                let dst_esz = env.types.base_size_of(dst_base) as usize;
                if dst_esz == 0
                    || matches!(
                        dst_base,
                        BaseType::Void
                            | BaseType::Procedure
                            | BaseType::Character(
                                CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic
                            )
                    )
                {
                    return None;
                }
                let src_ty = src_val.ftype();
                let src_esz = env.types.base_size_of(src_ty.base) as usize;
                let src_count = match &src_val {
                    ConstVal::Array { elems, .. } => elems.len(),
                    _ => 1,
                };
                let src_nbytes = src_count.checked_mul(src_esz)?;
                if src_nbytes > MAX_CONST_BYTES {
                    return None;
                }
                let mut src_bytes = alloc::vec![0u8; src_nbytes];
                write_const_to_bytes(&src_val, &src_ty, env.types, &mut src_bytes);

                let size_arg = self.arg(2, Some("size"));
                if size_arg.is_none() && mold_ty.is_scalar() {
                    return read_const_scalar_from_bytes(&src_bytes, dst_base, env.types);
                }
                let count = if let Some(se) = size_arg {
                    let n = eval_const_expr(se, env)?.as_i64()?;
                    usize::try_from(n.max(0)).ok()?
                } else {
                    src_nbytes.div_ceil(dst_esz)
                };
                if count > MAX_CONST_AC_ELEMS || count.saturating_mul(dst_esz) > MAX_CONST_BYTES {
                    return None;
                }
                let mut elems = Vec::with_capacity(count);
                for i in 0..count {
                    let start = i * dst_esz;
                    let slice = if start < src_bytes.len() {
                        &src_bytes[start..]
                    } else {
                        &[]
                    };
                    elems.push(read_const_scalar_from_bytes(slice, dst_base, env.types)?);
                }
                Some(ConstVal::Array {
                    elem_base: dst_base,
                    dims: alloc::vec![(1, count as i64)],
                    elems,
                })
            }
            "reshape" => self.eval_reshape(),
            "merge" => {
                validate_const_args(args, &["tsource", "fsource", "mask"])?;
                let t = eval_const_expr(self.arg(0, Some("tsource"))?, env)?;
                let f = eval_const_expr(self.arg(1, Some("fsource"))?, env)?;
                let m = eval_const_expr(self.arg(2, Some("mask"))?, env)?;
                if !m.base_type().is_logical() {
                    return None;
                }
                let tb = t.base_type();
                let fb = f.base_type();
                let same_type = match (tb, fb) {
                    (BaseType::Derived(a), BaseType::Derived(b)) => {
                        a == b || env.types.derived_types_compatible(a, b)
                    }
                    _ => tb == fb,
                };
                if !same_type {
                    return None;
                }
                let mut shape: Option<&[(i64, i64)]> = None;
                for v in [&t, &f, &m] {
                    if let ConstVal::Array { dims, .. } = v {
                        if let Some(prev) = shape {
                            if !dims_conform(prev, dims) {
                                return None;
                            }
                        } else {
                            shape = Some(dims.as_slice());
                        }
                    }
                }
                let Some(dims) = shape else {
                    let chosen = if m.as_bool()? { t } else { f };
                    return try_coerce_scalar_const(chosen, tb, Some(env.types)).ok();
                };
                let mut total_opt: Option<usize> = Some(1);
                let mut has_zero = false;
                for &(lo, hi) in dims {
                    let ext = dim_extent(lo, hi) as usize;
                    if ext == 0 {
                        has_zero = true;
                    } else {
                        total_opt = total_opt.and_then(|acc| acc.checked_mul(ext));
                    }
                }
                let total = if has_zero { 0 } else { total_opt? };
                if total > MAX_CONST_AC_ELEMS {
                    return None;
                }
                let get_elem = |v: &ConstVal, i: usize| -> Option<ConstVal> {
                    match v {
                        ConstVal::Array { elems, .. } => elems.get(i).cloned(),
                        other => Some(other.clone()),
                    }
                };
                let elem_base = tb;
                let mut elems = Vec::with_capacity(total.min(1024));
                let mut bytes = 24usize;
                for i in 0..total {
                    let mv = get_elem(&m, i)?.as_bool()?;
                    let raw_elem = if mv {
                        get_elem(&t, i)?
                    } else {
                        get_elem(&f, i)?
                    };
                    let elem =
                        try_coerce_scalar_const(raw_elem, elem_base, Some(env.types)).ok()?;
                    bytes = bytes.saturating_add(const_val_mem_cost(&elem));
                    if bytes > MAX_CONST_BYTES {
                        return None;
                    }
                    elems.push(elem);
                }
                Some(ConstVal::Array {
                    elem_base,
                    dims: one_based_dims(dims),
                    elems,
                })
            }
            _ => None,
        }
    }

    /// MAX, MIN, and their specific names over INTEGER, REAL, or CHARACTER arguments.
    fn eval_max_min(&self) -> Option<ConstVal> {
        let (name, args, env) = (self.name, self.args, self.env);
        if args.len() < 2 {
            return None;
        }
        let is_max = name.contains("max");
        let mut seen_kw = false;
        let mut pos = 1usize;
        let mut seen_idx: BTreeSet<usize> = BTreeSet::new();
        let mut vals: Vec<ConstVal> = Vec::with_capacity(args.len());
        for a in args {
            let CallArg::Value { keyword, expr } = a else {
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
            vals.push(eval_const_expr(expr, env)?);
        }
        if !seen_idx.contains(&1) || !seen_idx.contains(&2) {
            return None;
        }
        let mut it = vals.into_iter();
        let first = it.next()?;
        if let ConstVal::Char(mut best_s) = first {
            if name != "max" && name != "min" {
                return None;
            }
            let mut max_len = best_s.len();
            for v in it {
                let ConstVal::Char(s) = v else {
                    return None;
                };
                max_len = max_len.max(s.len());
                let ord = fortran_str_cmp(&s, &best_s);
                let take = if is_max {
                    ord == core::cmp::Ordering::Greater
                } else {
                    ord == core::cmp::Ordering::Less
                };
                if take {
                    best_s = s;
                }
            }
            if best_s.len() < max_len {
                best_s.resize(max_len, b' ');
            }
            return Some(ConstVal::Char(best_s));
        }
        let is_int_only = matches!(name, "max0" | "min0" | "amax0" | "amin0");
        let is_real_only = matches!(
            name,
            "max1" | "min1" | "amax1" | "amin1" | "dmax1" | "dmin1"
        );
        let mut best = first;
        let expect_int = match best {
            ConstVal::Int(..) if !is_real_only => true,
            ConstVal::Real(..) if !is_int_only => false,
            _ => return None,
        };
        for v in it {
            match (&best, &v) {
                (ConstVal::Int(a, ka), ConstVal::Int(b, kb)) if expect_int => {
                    best = ConstVal::Int(
                        if is_max { (*a).max(*b) } else { (*a).min(*b) },
                        (*ka).max(*kb),
                    );
                }
                (ConstVal::Real(..), ConstVal::Real(..)) if !expect_int => {
                    let k = max_real_kind(&best, &v, env.kinds.real);
                    let a = round_real_kind(best.as_f64()?, k);
                    let b = round_real_kind(v.as_f64()?, k);
                    best = ConstVal::Real(
                        round_real_kind(if is_max { a.max(b) } else { a.min(b) }, k),
                        k,
                    );
                }
                _ => return None,
            }
        }
        match self.specific_ret() {
            Some(t) => try_coerce_scalar_const(best, t, None).ok(),
            None => Some(best),
        }
    }

    /// RESHAPE with optional PAD and ORDER.
    fn eval_reshape(&self) -> Option<ConstVal> {
        let (args, env) = (self.args, self.env);
        validate_const_args(args, &["source", "shape", "pad", "order"])?;
        let ConstVal::Array {
            elem_base, elems, ..
        } = eval_const_expr(self.arg(0, Some("source"))?, env)?
        else {
            return None;
        };
        let ConstVal::Array {
            dims: shape_dims,
            elems: shape_elems,
            ..
        } = eval_const_expr(self.arg(1, Some("shape"))?, env)?
        else {
            return None;
        };
        if shape_dims.len() != 1 {
            return None;
        }
        let pad_elems = match self.arg(2, Some("pad")) {
            None => None,
            Some(pe) => match eval_const_expr(pe, env)? {
                ConstVal::Array {
                    elem_base: pad_base,
                    elems: pv,
                    ..
                } => {
                    if !body::base_types_compatible(pad_base, elem_base, env.types) {
                        return None;
                    }
                    Some(pv)
                }
                _ => return None,
            },
        };
        let order_vals = match self.arg(3, Some("order")) {
            None => None,
            Some(oe) => match eval_const_expr(oe, env)? {
                ConstVal::Array {
                    dims: order_dims,
                    elems: ov,
                    ..
                } => {
                    if order_dims.len() != 1 {
                        return None;
                    }
                    let mut ord = Vec::with_capacity(ov.len());
                    for e in ov {
                        ord.push(e.as_i64()?);
                    }
                    Some(ord)
                }
                _ => return None,
            },
        };
        if shape_elems.is_empty() || shape_elems.len() > 15 {
            return None;
        }
        let mut dims = Vec::new();
        let mut extents = Vec::new();
        let mut total_opt: Option<usize> = Some(1);
        let mut has_zero = false;
        for se in &shape_elems {
            let ext = se.as_i64()?;
            if ext < 0 {
                return None;
            }
            let ext_u = usize::try_from(ext).ok()?;
            dims.push((1, ext));
            extents.push(ext_u);
            if ext_u == 0 {
                has_zero = true;
            } else {
                total_opt = total_opt.and_then(|t| t.checked_mul(ext_u));
            }
        }
        let total = if has_zero { 0 } else { total_opt? };
        if total > MAX_CONST_AC_ELEMS {
            return None;
        }
        let mut seq = elems;
        let mut mem_used: usize = seq
            .iter()
            .fold(0usize, |acc, e| acc.saturating_add(const_val_mem_cost(e)));
        if seq.len() < total {
            let pad = pad_elems.as_ref()?;
            if pad.is_empty() {
                return None;
            }
            let mut pi = 0usize;
            while seq.len() < total {
                let elem = try_coerce_scalar_const(
                    pad[pi % pad.len()].clone(),
                    elem_base,
                    Some(env.types),
                )
                .ok()?;
                mem_used = mem_used.saturating_add(const_val_mem_cost(&elem));
                if mem_used > MAX_CONST_BYTES {
                    return None;
                }
                seq.push(elem);
                pi += 1;
            }
        } else if seq.len() > total {
            seq.truncate(total);
        }
        let out_elems = if let Some(order) = order_vals {
            let rank = extents.len();
            if order.len() != rank {
                return None;
            }
            let mut seen = alloc::vec![false; rank];
            let mut perm = Vec::with_capacity(rank);
            for o in order {
                if o < 1 || (o as usize) > rank {
                    return None;
                }
                let d = (o - 1) as usize;
                if seen[d] {
                    return None;
                }
                seen[d] = true;
                perm.push(d);
            }
            if total == 0 {
                Vec::new()
            } else {
                let mut strides = alloc::vec![1usize; rank];
                for d in 1..rank {
                    strides[d] = strides[d - 1] * extents[d - 1];
                }
                let mut ordered = alloc::vec![ConstVal::Int(0, 4); total];
                let mut coords = alloc::vec![0usize; rank];
                for src_val in seq {
                    let mut dst_idx = 0usize;
                    for d in 0..rank {
                        dst_idx += coords[d] * strides[d];
                    }
                    ordered[dst_idx] = src_val;
                    // Increment coordinates in `perm` order.
                    for &d in &perm {
                        coords[d] += 1;
                        if coords[d] < extents[d] {
                            break;
                        }
                        coords[d] = 0;
                    }
                }
                ordered
            }
        } else {
            seq
        };
        Some(ConstVal::Array {
            elem_base,
            dims,
            elems: out_elems,
        })
    }
}

/// SELECTED_INT_KIND: the smallest supported kind whose RANGE is at least `r`.
pub(crate) fn selected_int_kind(r: i64) -> i64 {
    TypeCategory::Integer
        .supported()
        .iter()
        .find(|&&k| const_range(BaseType::Integer(k)).is_some_and(|rg| rg >= r))
        .map_or(-1, |&k| i64::from(k))
}

/// SELECTED_REAL_KIND over the supported REAL kinds, which ascend in precision.
pub(crate) fn selected_real_kind(p: i64, r: i64, radix: i64) -> i64 {
    if radix != 2 {
        return -5;
    }
    let kinds = TypeCategory::Real.supported();
    let p_ok = |k: u8| const_precision(BaseType::Real(k)).is_some_and(|v| v >= p);
    let r_ok = |k: u8| const_range(BaseType::Real(k)).is_some_and(|v| v >= r);
    if let Some(&k) = kinds.iter().find(|&&k| p_ok(k) && r_ok(k)) {
        return i64::from(k);
    }
    match (
        kinds.iter().any(|&k| p_ok(k)),
        kinds.iter().any(|&k| r_ok(k)),
    ) {
        (true, true) => -4,
        (false, true) => -1,
        (true, false) => -2,
        (false, false) => -3,
    }
}

pub(crate) fn eval_type_inquiry(
    name: &str,
    bt: BaseType,
    default_int_kind: u8,
) -> Option<ConstVal> {
    match name {
        "kind" => matches!(
            bt,
            BaseType::Integer(_)
                | BaseType::Real(_)
                | BaseType::Complex(_)
                | BaseType::Logical(_)
                | BaseType::Character(_)
        )
        .then(|| ConstVal::Int(bt.kind_value(), default_int_kind)),
        "bit_size" => match bt {
            BaseType::Integer(k) => Some(ConstVal::Int(i64::from(k) * 8, k)),
            _ => None,
        },
        "huge" => const_huge(bt),
        "tiny" => const_tiny(bt),
        "epsilon" => const_epsilon(bt),
        "radix" => (bt.is_integer() || bt.is_real()).then_some(ConstVal::Int(2, default_int_kind)),
        "digits" => const_digits(bt).map(|v| ConstVal::Int(v, default_int_kind)),
        "minexponent" => const_minexponent(bt).map(|v| ConstVal::Int(v, default_int_kind)),
        "maxexponent" => const_maxexponent(bt).map(|v| ConstVal::Int(v, default_int_kind)),
        "precision" => const_precision(bt).map(|v| ConstVal::Int(v, default_int_kind)),
        "range" => const_range(bt).map(|v| ConstVal::Int(v, default_int_kind)),
        _ => None,
    }
}

pub(crate) fn const_huge(base: BaseType) -> Option<ConstVal> {
    match base {
        BaseType::Integer(1) => Some(ConstVal::Int(i64::from(i8::MAX), 1)),
        BaseType::Integer(2) => Some(ConstVal::Int(i64::from(i16::MAX), 2)),
        BaseType::Integer(4) => Some(ConstVal::Int(i64::from(i32::MAX), 4)),
        BaseType::Integer(8) => Some(ConstVal::Int(i64::MAX, 8)),
        BaseType::Real(4) => Some(ConstVal::Real(f64::from(f32::MAX), 4)),
        BaseType::Real(8) => Some(ConstVal::Real(f64::MAX, 8)),
        _ => None,
    }
}

pub(crate) fn const_tiny(base: BaseType) -> Option<ConstVal> {
    match base {
        BaseType::Real(4) => Some(ConstVal::Real(f64::from(f32::MIN_POSITIVE), 4)),
        BaseType::Real(8) => Some(ConstVal::Real(f64::MIN_POSITIVE, 8)),
        _ => None,
    }
}

pub(crate) fn const_epsilon(base: BaseType) -> Option<ConstVal> {
    match base {
        BaseType::Real(4) => Some(ConstVal::Real(f64::from(f32::EPSILON), 4)),
        BaseType::Real(8) => Some(ConstVal::Real(f64::EPSILON, 8)),
        _ => None,
    }
}

pub(crate) fn const_digits(base: BaseType) -> Option<i64> {
    match base {
        BaseType::Integer(k) => Some(i64::from(k) * 8 - 1),
        BaseType::Real(4) => Some(24),
        BaseType::Real(8) => Some(53),
        _ => None,
    }
}

pub(crate) fn const_minexponent(base: BaseType) -> Option<i64> {
    match base {
        BaseType::Real(4) => Some(-125),
        BaseType::Real(8) => Some(-1021),
        _ => None,
    }
}

pub(crate) fn const_maxexponent(base: BaseType) -> Option<i64> {
    match base {
        BaseType::Real(4) => Some(128),
        BaseType::Real(8) => Some(1024),
        _ => None,
    }
}

pub(crate) fn const_precision(base: BaseType) -> Option<i64> {
    match base {
        BaseType::Real(4) | BaseType::Complex(4) => Some(6),
        BaseType::Real(8) | BaseType::Complex(8) => Some(15),
        _ => None,
    }
}

pub(crate) fn const_range(base: BaseType) -> Option<i64> {
    match base {
        BaseType::Integer(1) => Some(2),
        BaseType::Integer(2) => Some(4),
        BaseType::Integer(4) => Some(9),
        BaseType::Integer(8) => Some(18),
        BaseType::Real(4) | BaseType::Complex(4) => Some(37),
        BaseType::Real(8) | BaseType::Complex(8) => Some(307),
        _ => None,
    }
}

/// Serialize a [`ConstVal`] into raw little-endian bytes conforming to `target_base`.
pub(crate) fn write_const_scalar_bytes(
    val: &ConstVal,
    target_base: BaseType,
    types: &TypeTable,
    out: &mut [u8],
) {
    if matches!(val, ConstVal::Null) {
        out.fill(0);
        return;
    }
    match target_base {
        BaseType::Integer(k) => {
            let n = match val {
                ConstVal::Int(i, _) => *i,
                ConstVal::Real(r, _) | ConstVal::Complex(r, _, _) => *r as i64,
                ConstVal::Logical(b, _) => i64::from(*b),
                ConstVal::Char(sb) => {
                    // Hollerith stored into integer (F77).
                    let mut v = 0u64;
                    for (idx, &b) in sb.iter().take(usize::from(k)).enumerate() {
                        v |= u64::from(b) << (idx * 8);
                    }
                    v as i64
                }
                _ => 0,
            };
            let bytes = n.to_le_bytes();
            let w = usize::from(k).min(out.len());
            out[..w].copy_from_slice(&bytes[..w]);
        }
        BaseType::Logical(k) => {
            let n: i64 = match val {
                ConstVal::Logical(b, _) => i64::from(*b),
                ConstVal::Int(i, _) => i64::from(*i != 0),
                _ => 0,
            };
            let bytes = n.to_le_bytes();
            let w = usize::from(k).min(out.len());
            out[..w].copy_from_slice(&bytes[..w]);
        }
        BaseType::Real(4) => {
            let f = match val {
                ConstVal::Complex(re, _, _) => *re,
                _ => val.as_f64().unwrap_or(0.0),
            } as f32;
            let bytes = f.to_le_bytes();
            let w = 4.min(out.len());
            out[..w].copy_from_slice(&bytes[..w]);
        }
        BaseType::Real(8) => {
            let f = match val {
                ConstVal::Complex(re, _, _) => *re,
                _ => val.as_f64().unwrap_or(0.0),
            };
            let bytes = f.to_le_bytes();
            let w = 8.min(out.len());
            out[..w].copy_from_slice(&bytes[..w]);
        }
        BaseType::Complex(4) => {
            let (re, im) = const_as_complex(val).unwrap_or((0.0, 0.0));
            if out.len() >= 8 {
                out[0..4].copy_from_slice(&(re as f32).to_le_bytes());
                out[4..8].copy_from_slice(&(im as f32).to_le_bytes());
            }
        }
        BaseType::Complex(8) => {
            let (re, im) = const_as_complex(val).unwrap_or((0.0, 0.0));
            if out.len() >= 16 {
                out[0..8].copy_from_slice(&re.to_le_bytes());
                out[8..16].copy_from_slice(&im.to_le_bytes());
            }
        }
        BaseType::Character(CharLen::Const(len)) => {
            let w = len.min(out.len());
            out[..w].fill(b' ');
            if let ConstVal::Char(sb) = val {
                let copy = sb.len().min(w);
                out[..copy].copy_from_slice(&sb[..copy]);
            }
        }
        BaseType::Derived(did) => {
            if let ConstVal::Struct { id, fields } = val
                && (*id == did || types.derived_types_compatible(*id, did))
            {
                let dt = types.get_derived(did);
                for (f, fv) in dt.fields.iter().zip(fields.iter()) {
                    let start = f.offset as usize;
                    let end = f.offset.saturating_add(f.size) as usize;
                    if start <= end && end <= out.len() {
                        if f.is_allocatable || f.is_pointer {
                            out[start..end].fill(0);
                        } else {
                            write_const_to_bytes(fv, &f.ty, types, &mut out[start..end]);
                        }
                    }
                }
            }
        }
        BaseType::CPtr | BaseType::Procedure => {
            out.fill(0);
        }
        _ => {}
    }
}

/// Serialize a scalar or array [`ConstVal`] into `out`.
pub(crate) fn write_const_to_bytes(val: &ConstVal, ty: &FType, types: &TypeTable, out: &mut [u8]) {
    if matches!(val, ConstVal::Null) {
        out.fill(0);
        return;
    }
    if ty.array.is_some() {
        let esz = types.base_size_of(ty.base) as usize;
        if esz == 0 {
            return;
        }
        match val {
            ConstVal::Array { elems, .. } => {
                for (i, e) in elems.iter().enumerate() {
                    if let Some(start) = i.checked_mul(esz)
                        && let Some(end) = start.checked_add(esz)
                        && end <= out.len()
                    {
                        write_const_scalar_bytes(e, ty.base, types, &mut out[start..end]);
                    }
                }
            }
            scalar => {
                // Scalar broadcast into entire array.
                let count = out.len() / esz;
                for i in 0..count {
                    let start = i * esz;
                    write_const_scalar_bytes(scalar, ty.base, types, &mut out[start..start + esz]);
                }
            }
        }
    } else {
        write_const_scalar_bytes(val, ty.base, types, out);
    }
}

fn read_const_scalar_from_bytes(
    bytes: &[u8],
    base: BaseType,
    types: &TypeTable,
) -> Option<ConstVal> {
    let get = |off: usize| bytes.get(off).copied().unwrap_or(0);
    match base {
        BaseType::Integer(1) => Some(ConstVal::Int(i64::from(get(0) as i8), 1)),
        BaseType::Integer(2) => {
            let v = i16::from_le_bytes([get(0), get(1)]);
            Some(ConstVal::Int(i64::from(v), 2))
        }
        BaseType::Integer(4) => {
            let v = i32::from_le_bytes([get(0), get(1), get(2), get(3)]);
            Some(ConstVal::Int(i64::from(v), 4))
        }
        BaseType::Integer(8) => {
            let v = i64::from_le_bytes([
                get(0),
                get(1),
                get(2),
                get(3),
                get(4),
                get(5),
                get(6),
                get(7),
            ]);
            Some(ConstVal::Int(v, 8))
        }
        BaseType::Logical(k) => {
            let sz = usize::from(k.clamp(1, 8));
            let nonzero = (0..sz).any(|i| get(i) != 0);
            Some(ConstVal::Logical(nonzero, k))
        }
        BaseType::Real(4) => {
            let v = f32::from_le_bytes([get(0), get(1), get(2), get(3)]);
            Some(ConstVal::Real(f64::from(v), 4))
        }
        BaseType::Real(8) => {
            let v = f64::from_le_bytes([
                get(0),
                get(1),
                get(2),
                get(3),
                get(4),
                get(5),
                get(6),
                get(7),
            ]);
            Some(ConstVal::Real(v, 8))
        }
        BaseType::Complex(4) => {
            let re = f32::from_le_bytes([get(0), get(1), get(2), get(3)]);
            let im = f32::from_le_bytes([get(4), get(5), get(6), get(7)]);
            Some(ConstVal::Complex(f64::from(re), f64::from(im), 4))
        }
        BaseType::Complex(8) => {
            let re = f64::from_le_bytes([
                get(0),
                get(1),
                get(2),
                get(3),
                get(4),
                get(5),
                get(6),
                get(7),
            ]);
            let im = f64::from_le_bytes([
                get(8),
                get(9),
                get(10),
                get(11),
                get(12),
                get(13),
                get(14),
                get(15),
            ]);
            Some(ConstVal::Complex(re, im, 8))
        }
        BaseType::Character(CharLen::Const(n)) => {
            let mut s = Vec::with_capacity(n);
            for i in 0..n {
                s.push(get(i));
            }
            Some(ConstVal::Char(s))
        }
        BaseType::Derived(did) => {
            let dt = types.get_derived(did);
            let mut fields = Vec::with_capacity(dt.fields.len());
            for f in &dt.fields {
                if f.is_allocatable || f.is_pointer || f.ty.is_array() {
                    return None;
                }
                let off = f.offset as usize;
                let sub = if off < bytes.len() {
                    &bytes[off..]
                } else {
                    &[]
                };
                fields.push(read_const_scalar_from_bytes(sub, f.ty.base, types)?);
            }
            Some(ConstVal::Struct { id: did, fields })
        }
        _ => None,
    }
}
