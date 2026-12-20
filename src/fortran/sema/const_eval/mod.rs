//! Compile-time constant evaluation for Fortran 90 `PARAMETER`, `KIND`,
//! `SELECTED_*_KIND`, array bounds, and `DATA` initializers.

mod infer;
mod intrinsics;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::kinds::{Kinds, TypeCategory, UnsupportedKind};
use crate::fortran::span::Span;
use crate::fortran::token::KindSpec;
use crate::fortran::types::{BaseType, CharLen, ConstVal, DerivedId, FType, TypeTable};

use infer::{
    bind_struct_ctor_args, infer_ac_items, is_scalar_member_of_array, is_substring_ast_expr,
    merge_ac_base, null_expr_matches_field,
};
pub(crate) use infer::{substring_char_len, triplet_static_dim};
pub(crate) use intrinsics::{
    eval_const_intrinsic, eval_type_inquiry, parse_max_min_kw, write_const_scalar_bytes,
    write_const_to_bytes,
};

/// Procedure/external/intrinsic scope borrowed by [`ConstEnv`] so constant evaluation
/// respects `USE`-renamed intrinsics and rejects `EXTERNAL`/non-intrinsic entities.
#[derive(Clone, Copy, Default)]
pub(crate) struct ConstProcScope<'a> {
    pub external_names: Option<&'a BTreeMap<String, super::ExternalNameInfo>>,
    pub intrinsic_names: Option<&'a BTreeMap<String, String>>,
    pub procs: Option<&'a BTreeMap<String, super::ModuleProcSig>>,
    pub vars: Option<&'a BTreeMap<String, super::ModuleVarSig>>,
    pub non_intr_names: Option<&'a BTreeSet<String>>,
    pub extra_non_intr: Option<&'a BTreeSet<String>>,
    pub extra_intr: Option<&'a BTreeSet<String>>,
    pub generics: Option<&'a BTreeMap<String, Vec<super::ModuleProcSig>>>,
    pub stmt_funcs: Option<&'a BTreeMap<String, super::body::StmtFuncDef>>,
    pub non_var_names: Option<&'a BTreeSet<String>>,
    pub ptr_vars: Option<&'a BTreeSet<String>>,
}

/// Lookup environment passed to constant evaluation.
#[derive(Clone, Copy)]
pub(crate) struct ConstEnv<'a> {
    pub constants: &'a BTreeMap<String, ConstVal>,
    pub loop_vars: Option<&'a BTreeMap<String, Option<i64>>>,
    pub var_types: &'a BTreeMap<String, FType>,
    pub derived_map: &'a BTreeMap<String, DerivedId>,
    pub implicit: Option<&'a BTreeMap<u8, BaseType>>,
    pub proc_scope: ConstProcScope<'a>,
    pub types: &'a TypeTable,
    pub kinds: Kinds,
    /// Receives the errors evaluation finds in a constant whatever its context: an unsupported
    /// kind and a misplaced BOZ literal constant.
    pub const_errors: Option<&'a RefCell<Vec<FortranError>>>,
    pub step_budget: Option<&'a core::cell::Cell<usize>>,
    pub require_const: bool,
}

impl<'a> ConstEnv<'a> {
    pub fn with_loop_vars<'b>(
        &'b self,
        loop_vars: &'b BTreeMap<String, Option<i64>>,
    ) -> ConstEnv<'b> {
        ConstEnv {
            loop_vars: Some(loop_vars),
            ..*self
        }
    }

    pub fn with_implicit(mut self, implicit: &'a BTreeMap<u8, BaseType>) -> Self {
        self.implicit = Some(implicit);
        self
    }

    pub fn with_proc_scope(mut self, proc_scope: ConstProcScope<'a>) -> Self {
        self.proc_scope = proc_scope;
        self
    }

    pub fn with_require_const(mut self, require_const: bool) -> Self {
        self.require_const = require_const;
        self
    }

    pub(crate) fn is_blocked_non_intr(&self, name: &str) -> bool {
        let ps = self.proc_scope;
        let is_local_intr = ps.extra_intr.is_some_and(|s| s.contains(name));
        ps.extra_non_intr.is_some_and(|s| s.contains(name))
            || (!is_local_intr
                && (ps.external_names.is_some_and(|m| m.contains_key(name))
                    || ps.procs.is_some_and(|m| m.contains_key(name))
                    || ps.vars.is_some_and(|m| m.contains_key(name))
                    || ps.stmt_funcs.is_some_and(|m| m.contains_key(name))
                    || ps.non_intr_names.is_some_and(|s| s.contains(name))))
    }

    pub(crate) fn resolve_intr_name<'b>(&'b self, name: &'b str) -> &'b str {
        let ps = self.proc_scope;
        if ps.extra_intr.is_some_and(|s| s.contains(name)) {
            name
        } else {
            ps.intrinsic_names
                .and_then(|m| m.get(name))
                .map(String::as_str)
                .unwrap_or(name)
        }
    }

    pub(crate) fn tick_step(&self) -> bool {
        if let Some(cell) = self.step_budget {
            let next = cell.get().saturating_add(1);
            cell.set(next);
            next <= MAX_CONST_AC_STEPS
        } else {
            true
        }
    }

    /// The kind `value` names for `category`, reporting an unsupported one at `span`.
    pub fn resolve_kind(&self, category: TypeCategory, value: i64, span: Span) -> Option<u8> {
        Kinds::resolve(category, value)
            .map_err(|e| self.report(e.to_string(), span))
            .ok()
    }

    fn report(&self, message: String, span: Span) {
        if let Some(sink) = self.const_errors {
            sink.borrow_mut()
                .push(FortranError::new(Phase::Sema, span, message));
        }
    }

    /// The kind of a literal of `category` with kind parameter `spec`, or its default kind.
    fn literal_kind(
        &self,
        category: TypeCategory,
        spec: Option<&KindSpec>,
    ) -> Result<u8, LiteralError> {
        let Some(spec) = spec else {
            return Ok(self.kinds.default_of(category));
        };
        let value = match spec {
            KindSpec::Int(k) => *k,
            KindSpec::Name(name) => self
                .constants
                .get(name)
                .and_then(ConstVal::as_i64)
                .ok_or(LiteralError::Invalid)?,
        };
        Kinds::resolve(category, value).map_err(LiteralError::Kind)
    }
}

/// The value of a KIND= argument `arg` selecting a kind of `category`, `default` when absent.
pub(super) fn eval_kind_arg(
    arg: Option<&Expr>,
    default: u8,
    category: TypeCategory,
    env: &ConstEnv<'_>,
) -> Option<u8> {
    let Some(e) = arg else {
        return Some(default);
    };
    env.resolve_kind(category, eval_const_expr(e, env)?.as_i64()?, e.span)
}

/// Why a literal constant has no value.
pub(crate) enum LiteralError {
    Kind(UnsupportedKind),
    /// A BOZ literal constant outside DATA and the arguments that take one (F2018 7.7).
    Boz,
    Invalid,
}

impl LiteralError {
    pub fn message(&self) -> String {
        match self {
            LiteralError::Kind(e) => e.to_string(),
            LiteralError::Boz => String::from(
                "a BOZ literal constant is allowed only in DATA or as an argument of INT, \
                 REAL, DBLE, CMPLX, IAND, IOR, or IEOR",
            ),
            LiteralError::Invalid => String::from("invalid literal value or KIND specifier"),
        }
    }
}

/// The bits of a BOZ literal constant, truncated on the left to 64 (F2018 16.3.3).
pub(crate) fn boz_bits(radix: u8, digits: &str) -> Option<u64> {
    let shift = radix.trailing_zeros();
    digits
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .try_fold(0u64, |acc, c| {
            let d = c.to_digit(u32::from(radix))?;
            Some((acc << shift) | u64::from(d))
        })
}

/// The value of a BOZ literal constant `bits` converted to INTEGER or REAL `target` as by INT
/// or REAL: the bit pattern, padded or truncated on the left (F2018 16.3.3).
pub(crate) fn boz_to_const(bits: u64, target: BaseType) -> Option<ConstVal> {
    match target {
        BaseType::Integer(k) => Some(ConstVal::Int(trunc_int_kind(bits as i64, k), k)),
        BaseType::Real(4) => Some(ConstVal::Real(f64::from(f32::from_bits(bits as u32)), 4)),
        BaseType::Real(8) => Some(ConstVal::Real(f64::from_bits(bits), 8)),
        _ => None,
    }
}

/// The bits of `e` when it is a BOZ literal constant.
pub(crate) fn boz_arg(e: &Expr) -> Option<u64> {
    match &e.kind {
        ExprKind::BozLit { radix, digits } => boz_bits(*radix, digits),
        _ => None,
    }
}

/// The value of a literal constant.
pub(crate) fn eval_literal(expr: &Expr, env: &ConstEnv<'_>) -> Result<ConstVal, LiteralError> {
    match &expr.kind {
        ExprKind::IntLit { value, kind } => {
            let mut k = env.literal_kind(TypeCategory::Integer, kind.as_ref())?;
            if kind.is_none() && k < 8 && i32::try_from(*value).is_err() {
                k = 8;
            }
            Ok(ConstVal::Int(trunc_int_kind(*value as i64, k), k))
        }
        ExprKind::RealLit {
            text,
            is_double,
            kind,
        } => {
            let k = if *is_double && kind.is_none() {
                Kinds::DOUBLE
            } else {
                env.literal_kind(TypeCategory::Real, kind.as_ref())?
            };
            let v = text.parse::<f64>().map_err(|_| LiteralError::Invalid)?;
            Ok(ConstVal::Real(round_real_kind(v, k), k))
        }
        ExprKind::BozLit { .. } => Err(LiteralError::Boz),
        ExprKind::StringLit { value, kind } => {
            env.literal_kind(TypeCategory::Character, kind.as_ref())?;
            Ok(ConstVal::Char(value.as_bytes().to_vec()))
        }
        ExprKind::LogicalLit { value, kind } => {
            let k = env.literal_kind(TypeCategory::Logical, kind.as_ref())?;
            Ok(ConstVal::Logical(*value, k))
        }
        _ => Err(LiteralError::Invalid),
    }
}

pub(crate) fn ac_bases_compatible(a: BaseType, b: BaseType, types: &TypeTable) -> bool {
    if a.is_numeric() && b.is_numeric() {
        return true;
    }
    match (a, b) {
        (BaseType::Character(_), BaseType::Character(_)) => true,
        (BaseType::Logical(_), BaseType::Logical(_)) => true,
        (BaseType::Derived(x), BaseType::Derived(y)) => types.derived_types_compatible(x, y),
        (BaseType::CPtr, BaseType::CPtr) => true,
        _ => false,
    }
}

pub(crate) fn promote_ac_base(a: BaseType, b: BaseType) -> BaseType {
    if a.is_numeric() && b.is_numeric() {
        return BaseType::promote_numeric(a, b);
    }
    match (a, b) {
        (BaseType::Character(CharLen::Const(l1)), BaseType::Character(CharLen::Const(l2))) => {
            BaseType::Character(CharLen::Const(l1.max(l2)))
        }
        (BaseType::Character(_), BaseType::Character(_)) => BaseType::Character(CharLen::Dynamic),
        (BaseType::Logical(k1), BaseType::Logical(k2)) => BaseType::Logical(k1.max(k2)),
        _ => a,
    }
}

/// Evaluate a constant expression if possible. Returns `None` when the expression
/// depends on runtime values.
pub(crate) fn eval_const_expr(expr: &Expr, env: &ConstEnv<'_>) -> Option<ConstVal> {
    let local_steps;
    let env_buf;
    let env = if env.step_budget.is_some() && !env.require_const {
        env
    } else {
        local_steps = core::cell::Cell::new(0usize);
        env_buf = ConstEnv {
            step_budget: env.step_budget.or(Some(&local_steps)),
            require_const: false,
            ..*env
        };
        &env_buf
    };
    if !env.tick_step() {
        return None;
    }
    match &expr.kind {
        ExprKind::IntLit { .. }
        | ExprKind::RealLit { .. }
        | ExprKind::BozLit { .. }
        | ExprKind::StringLit { .. }
        | ExprKind::LogicalLit { .. } => match eval_literal(expr, env) {
            Ok(v) => Some(v),
            Err(LiteralError::Invalid) => None,
            Err(e) => {
                env.report(e.message(), expr.span);
                None
            }
        },
        ExprKind::ComplexLit { re, im } => {
            let r = eval_const_expr(re, env)?;
            let i = eval_const_expr(im, env)?;
            let k = max_real_kind(&r, &i, env.kinds.real);
            Some(ConstVal::Complex(
                round_real_kind(r.as_f64()?, k),
                round_real_kind(i.as_f64()?, k),
                k,
            ))
        }
        ExprKind::Var(name) => {
            if let Some(opt_v) = env.loop_vars.and_then(|lv| lv.get(name).copied()) {
                let v = opt_v?;
                let kind = loop_var_int_kind(name, env);
                return Some(ConstVal::Int(trunc_int_kind(v, kind), kind));
            }
            env.constants.get(name).cloned()
        }
        ExprKind::Paren(inner) => eval_const_expr(inner, env),
        ExprKind::Unary { op, expr } => {
            let v = eval_const_expr(expr, env)?;
            eval_const_unary(op, &v)
        }
        ExprKind::Binary { op, lhs, rhs } => {
            let a = eval_const_expr(lhs, env)?;
            let b = eval_const_expr(rhs, env)?;
            eval_const_binary(op, &a, &b, env.kinds)
        }
        ExprKind::ArrayCtor { type_spec, items } => {
            let explicit_base = match type_spec {
                Some(ts) => Some(
                    resolve_type_spec_in_env(ts, env, true, crate::fortran::span::Span::DUMMY)
                        .ok()?,
                ),
                None => None,
            };
            let mut elems = Vec::new();
            let mut bytes = 0usize;
            let mut elem_base = explicit_base;
            for item in items {
                eval_const_ac_item(
                    item,
                    env,
                    explicit_base,
                    &mut elem_base,
                    &mut elems,
                    &mut bytes,
                )?;
            }
            let elem_base = elem_base?;
            if matches!(
                elem_base,
                BaseType::Void
                    | BaseType::Procedure
                    | BaseType::Character(CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic)
            ) {
                return None;
            }
            if let BaseType::Character(CharLen::Const(w)) = elem_base
                && (w > super::MAX_CONST_CHAR_LEN
                    || elems.len().saturating_mul(w.saturating_add(24)) > MAX_CONST_BYTES)
            {
                return None;
            }
            let mut coerced = Vec::with_capacity(elems.len());
            for e in elems {
                coerced.push(super::try_coerce_scalar_const(e, elem_base, Some(env.types)).ok()?);
            }
            let n = coerced.len() as i64;
            Some(ConstVal::Array {
                elem_base,
                dims: alloc::vec![(1, n)],
                elems: coerced,
            })
        }
        ExprKind::Member { base, field } => match eval_const_expr(base, env)? {
            ConstVal::Struct { id, fields } => {
                let dt = env.types.try_get_derived(id)?;
                let (fi, f) = dt.find_field(field)?;
                if f.is_pointer || f.is_allocatable {
                    return None;
                }
                fields.get(fi).cloned()
            }
            ConstVal::Array {
                elem_base: BaseType::Derived(id),
                dims,
                elems,
            } => {
                let dt = env.types.try_get_derived(id)?;
                let (fi, f) = dt.find_field(field)?;
                if f.ty.is_array() || f.is_pointer || f.is_allocatable {
                    return None;
                }
                let mut out = Vec::with_capacity(elems.len());
                for el in elems {
                    if let ConstVal::Struct { fields, .. } = el
                        && let Some(v) = fields.get(fi)
                    {
                        out.push(v.clone());
                    } else {
                        return None;
                    }
                }
                Some(ConstVal::Array {
                    elem_base: f.ty.base,
                    dims,
                    elems: out,
                })
            }
            _ => None,
        },
        ExprKind::Substring { base, start, end } => {
            if is_substring_ast_expr(base, env) {
                return None;
            }
            eval_const_substring_val(
                eval_const_expr(base, env)?,
                start.as_deref(),
                end.as_deref(),
                env,
            )
        }
        ExprKind::CallOrIndex { base, args } => {
            if is_substring_ast_expr(base, env) {
                return None;
            }
            let ExprKind::Var(name) = &base.kind else {
                let bv = eval_const_expr(base, env)?;
                if is_scalar_member_of_array(base, env) {
                    return if args.len() == 1
                        && let CallArg::Triplet {
                            start,
                            end,
                            stride: None,
                        } = &args[0]
                    {
                        eval_const_substring_val(bv, start.as_deref(), end.as_deref(), env)
                    } else {
                        None
                    };
                }
                return match bv {
                    ConstVal::Array { dims, elems, .. } => {
                        eval_const_array_index(&dims, &elems, args, env)
                    }
                    ConstVal::Char(bytes)
                        if args.len() == 1
                            && let CallArg::Triplet {
                                start,
                                end,
                                stride: None,
                            } = &args[0] =>
                    {
                        eval_const_char_substring(&bytes, start.as_deref(), end.as_deref(), env)
                    }
                    _ => None,
                };
            };
            // Constant array element indexing or character substring.
            if let Some(cv) = env.constants.get(name) {
                return match cv {
                    ConstVal::Array { dims, elems, .. } => {
                        eval_const_array_index(dims, elems, args, env)
                    }
                    ConstVal::Char(bytes)
                        if args.len() == 1
                            && let CallArg::Triplet {
                                start,
                                end,
                                stride: None,
                            } = &args[0] =>
                    {
                        eval_const_char_substring(bytes, start.as_deref(), end.as_deref(), env)
                    }
                    _ => None,
                };
            }
            // Derived type constructor (positional and keyword arguments).
            if let Some(&did) = env.derived_map.get(name) {
                let dt = env.types.try_get_derived(did)?;
                let bound = bind_struct_ctor_args(dt, args)?;
                let mut fields = Vec::with_capacity(dt.fields.len());
                let mut total_bytes = 24usize;
                for (opt, f) in bound.into_iter().zip(dt.fields.iter()) {
                    let fv = if let Some(ae) = opt {
                        if f.is_allocatable || f.is_pointer {
                            if !null_expr_matches_field(ae, f, env) {
                                return None;
                            }
                            ConstVal::Null
                        } else {
                            let v = eval_const_expr(ae, env)?;
                            super::try_coerce_const_val(v, &f.ty, env.types).ok()?
                        }
                    } else if let Some(def) = &f.default_init {
                        if f.is_allocatable || f.is_pointer {
                            ConstVal::Null
                        } else {
                            super::try_coerce_const_val(def.clone(), &f.ty, env.types).ok()?
                        }
                    } else if f.is_allocatable {
                        ConstVal::Null
                    } else if !f.is_pointer
                        && let Some(def) = super::expanded_default_const_for_type(&f.ty, env.types)
                    {
                        def
                    } else {
                        return None;
                    };
                    total_bytes = total_bytes.saturating_add(const_val_mem_cost(&fv));
                    if total_bytes > MAX_CONST_BYTES {
                        return None;
                    }
                    fields.push(fv);
                }
                return Some(ConstVal::Struct { id: did, fields });
            }
            if env
                .var_types
                .get(name)
                .is_some_and(|t| t.is_array() || t.base == BaseType::Procedure)
                || env.is_blocked_non_intr(name)
            {
                return None;
            }
            eval_const_intrinsic(env.resolve_intr_name(name), args, env)
        }
    }
}

pub(super) fn eval_const_array_index(
    dims: &[(i64, i64)],
    elems: &[ConstVal],
    args: &[CallArg],
    env: &ConstEnv<'_>,
) -> Option<ConstVal> {
    if args.len() != dims.len() {
        return None;
    }
    let mut flat: i128 = 0;
    let mut stride: i128 = 1;
    for (arg, &(lo, hi)) in args.iter().zip(dims.iter()) {
        let CallArg::Value {
            keyword: None,
            expr: idx_e,
        } = arg
        else {
            return None;
        };
        let idx = eval_const_expr(idx_e, env)?.as_i64()?;
        let ext = (i128::from(hi) - i128::from(lo) + 1).max(0);
        if idx < lo || idx > hi {
            return None;
        }
        flat = flat.checked_add((i128::from(idx) - i128::from(lo)).checked_mul(stride)?)?;
        stride = stride.checked_mul(ext)?;
    }
    elems.get(usize::try_from(flat).ok()?).cloned()
}

pub(super) fn eval_const_char_substring(
    bytes: &[u8],
    start: Option<&Expr>,
    end: Option<&Expr>,
    env: &ConstEnv<'_>,
) -> Option<ConstVal> {
    let len = bytes.len() as i64;
    let lo = match start {
        Some(se) => eval_const_expr(se, env)?.as_i64()?,
        None => 1,
    };
    let hi = match end {
        Some(ee) => eval_const_expr(ee, env)?.as_i64()?,
        None => len,
    };
    if hi < lo {
        return Some(ConstVal::Char(Vec::new()));
    }
    if lo < 1 || hi > len {
        return None;
    }
    Some(ConstVal::Char(
        bytes[(lo - 1) as usize..hi as usize].to_vec(),
    ))
}

pub(super) fn eval_const_substring_val(
    bv: ConstVal,
    start: Option<&Expr>,
    end: Option<&Expr>,
    env: &ConstEnv<'_>,
) -> Option<ConstVal> {
    match bv {
        ConstVal::Char(bytes) => eval_const_char_substring(&bytes, start, end, env),
        ConstVal::Array {
            elem_base: BaseType::Character(CharLen::Const(clen)),
            dims,
            elems,
        } => {
            let len = clen as i64;
            let lo = match start {
                Some(se) => eval_const_expr(se, env)?.as_i64()?,
                None => 1,
            };
            let hi = match end {
                Some(ee) => eval_const_expr(ee, env)?.as_i64()?,
                None => len,
            };
            if hi >= lo && (lo < 1 || hi > len) {
                return None;
            }
            let new_len = if hi < lo { 0 } else { (hi - lo + 1) as usize };
            let mut out = Vec::with_capacity(elems.len());
            for el in elems {
                let ConstVal::Char(bytes) = el else {
                    return None;
                };
                if new_len == 0 {
                    out.push(ConstVal::Char(Vec::new()));
                } else {
                    if hi as usize > bytes.len() {
                        return None;
                    }
                    out.push(ConstVal::Char(
                        bytes[(lo - 1) as usize..hi as usize].to_vec(),
                    ));
                }
            }
            Some(ConstVal::Array {
                elem_base: BaseType::Character(CharLen::Const(new_len)),
                dims,
                elems: out,
            })
        }
        _ => None,
    }
}

pub(crate) fn resolve_type_spec_in_env(
    ts: &TypeSpec,
    env: &ConstEnv<'_>,
    strict_const: bool,
    span: Span,
) -> Result<BaseType, FortranError> {
    let err = |msg: alloc::string::String| FortranError::new(Phase::Sema, span, msg);
    // A COMPLEX*n byte count is twice the kind.
    let kind_of = |category: TypeCategory, kind: &Option<Box<Expr>>, bytes: bool| {
        let Some(e) = kind else {
            return Ok(env.kinds.default_of(category));
        };
        let n = eval_const_expr(e, env)
            .and_then(|v| v.as_i64())
            .ok_or_else(|| err(alloc::string::String::from("non-constant kind")))?;
        if bytes && n % 2 != 0 {
            return Err(err(alloc::format!("unsupported COMPLEX*{n}")));
        }
        Kinds::resolve(category, if bytes { n / 2 } else { n }).map_err(|e| err(e.to_string()))
    };
    match ts {
        TypeSpec::Integer { kind } => Ok(BaseType::Integer(kind_of(
            TypeCategory::Integer,
            kind,
            false,
        )?)),
        TypeSpec::Real { kind } => Ok(BaseType::Real(kind_of(TypeCategory::Real, kind, false)?)),
        TypeSpec::DoublePrecision => Ok(BaseType::Real(Kinds::DOUBLE)),
        TypeSpec::DoubleComplex => Ok(BaseType::Complex(Kinds::DOUBLE)),
        TypeSpec::Complex { kind, is_byte_star } => Ok(BaseType::Complex(kind_of(
            TypeCategory::Complex,
            kind,
            *is_byte_star,
        )?)),
        TypeSpec::Logical { kind } => Ok(BaseType::Logical(kind_of(
            TypeCategory::Logical,
            kind,
            false,
        )?)),
        TypeSpec::Character { len, kind } => {
            kind_of(TypeCategory::Character, kind, false)?;
            let cl = match len {
                None => CharLen::Const(1),
                Some(CharLenSpec::Assumed) if !strict_const => CharLen::Assumed,
                Some(CharLenSpec::Deferred) if !strict_const => CharLen::Deferred,
                Some(CharLenSpec::Expr(e)) => {
                    if let Some(n) = eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                        if n > crate::fortran::sema::MAX_STATIC_OBJECT_BYTES as i64 {
                            return Err(err(alloc::format!(
                                "CHARACTER length ({n}) exceeds limit"
                            )));
                        }
                        CharLen::Const(n.max(0) as usize)
                    } else if strict_const {
                        return Err(err(alloc::string::String::from(
                            "non-constant character length",
                        )));
                    } else {
                        CharLen::Dynamic
                    }
                }
                _ => {
                    return Err(err(alloc::string::String::from(
                        "non-constant character length",
                    )));
                }
            };
            Ok(BaseType::Character(cl))
        }
        TypeSpec::Derived(name) => {
            if let Some(&id) = env.derived_map.get(name) {
                return Ok(BaseType::Derived(id));
            }
            if name == "c_ptr" || name == "c_funptr" {
                return Ok(BaseType::CPtr);
            }
            Err(err(alloc::format!("unknown derived type `{name}`")))
        }
    }
}

pub(super) const MAX_CONST_AC_ELEMS: usize = 65_536;
const MAX_CONST_AC_STEPS: usize = 262_144;
pub(crate) const MAX_CONST_BYTES: usize = 16 * 1024 * 1024;

pub(crate) fn const_val_mem_cost(cv: &ConstVal) -> usize {
    match cv {
        ConstVal::Int(..) | ConstVal::Real(..) | ConstVal::Logical(..) | ConstVal::Null => 16,
        ConstVal::Complex(..) => 24,
        ConstVal::Char(b) => 24usize.saturating_add(b.len()),
        ConstVal::Struct { fields, .. } => fields
            .iter()
            .fold(24usize, |acc, f| acc.saturating_add(const_val_mem_cost(f))),
        ConstVal::Array { elems, .. } => elems
            .iter()
            .fold(32usize, |acc, e| acc.saturating_add(const_val_mem_cost(e))),
    }
}

pub(super) fn eval_const_ac_item(
    item: &ArrayCtorItem,
    env: &ConstEnv<'_>,
    explicit_base: Option<BaseType>,
    elem_base: &mut Option<BaseType>,
    out: &mut Vec<ConstVal>,
    bytes: &mut usize,
) -> Option<()> {
    if !env.tick_step() || out.len() >= MAX_CONST_AC_ELEMS || *bytes > MAX_CONST_BYTES {
        return None;
    }
    match item {
        ArrayCtorItem::Expr(e) => {
            let v = eval_const_expr(e, env)?;
            match v {
                ConstVal::Array {
                    elem_base: arr_eb,
                    elems,
                    ..
                } => {
                    merge_ac_base(elem_base, explicit_base, arr_eb, env.types)?;
                    if out.len().saturating_add(elems.len()) > MAX_CONST_AC_ELEMS {
                        return None;
                    }
                    for el in elems {
                        *bytes = bytes.saturating_add(const_val_mem_cost(&el));
                        if *bytes > MAX_CONST_BYTES {
                            return None;
                        }
                        out.push(el);
                    }
                }
                other => {
                    merge_ac_base(elem_base, explicit_base, other.base_type(), env.types)?;
                    *bytes = bytes.saturating_add(const_val_mem_cost(&other));
                    if *bytes > MAX_CONST_BYTES {
                        return None;
                    }
                    out.push(other);
                }
            }
            Some(())
        }
        ArrayCtorItem::ImpliedDo {
            items,
            var,
            start,
            end,
            step,
        } => {
            resolve_const_loop_var_kind(var, env)?;
            let lo = eval_const_expr(start, env)?.as_i64()?;
            let hi = eval_const_expr(end, env)?.as_i64()?;
            let st = match step {
                Some(se) => eval_const_expr(se, env)?.as_i64()?,
                None => 1,
            };
            let trips = triplet_count(lo, hi, st)?;
            if trips > 65_536 {
                return None;
            }
            let mut local_lv = env.loop_vars.cloned().unwrap_or_default();
            if trips == 0 {
                local_lv.insert(var.clone(), None);
                let dyn_env = env.with_loop_vars(&local_lv).with_require_const(true);
                let mut sub_count = Some(0i64);
                infer_ac_items(items, explicit_base, &dyn_env, elem_base, &mut sub_count)?;
                return Some(());
            }
            let mut cur = lo;
            for _ in 0..trips {
                if !env.tick_step() || out.len() >= MAX_CONST_AC_ELEMS || *bytes > MAX_CONST_BYTES {
                    return None;
                }
                local_lv.insert(var.clone(), Some(cur));
                let sub_env = env.with_loop_vars(&local_lv);
                for sub in items {
                    eval_const_ac_item(sub, &sub_env, explicit_base, elem_base, out, bytes)?;
                }
                cur = cur.wrapping_add(st);
            }
            Some(())
        }
    }
}

pub(crate) fn normalize_int_kind(k: u8) -> u8 {
    match k {
        1 => 1,
        2 => 2,
        8 => 8,
        _ => 4,
    }
}

pub(crate) fn trunc_int_kind(v: i64, k: u8) -> i64 {
    match k {
        1 => i64::from(v as i8),
        2 => i64::from(v as i16),
        4 => i64::from(v as i32),
        _ => v,
    }
}

pub(crate) fn round_real_kind(v: f64, k: u8) -> f64 {
    if k == 4 { (v as f32) as f64 } else { v }
}

pub(super) fn max_real_kind(a: &ConstVal, b: &ConstVal, def: u8) -> u8 {
    let ka = match a {
        ConstVal::Real(_, k) | ConstVal::Complex(_, _, k) => Some(*k),
        _ => None,
    };
    let kb = match b {
        ConstVal::Real(_, k) | ConstVal::Complex(_, _, k) => Some(*k),
        _ => None,
    };
    match (ka, kb) {
        (Some(x), Some(y)) => x.max(y),
        (Some(x), None) | (None, Some(x)) => x,
        (None, None) => def,
    }
}

pub(crate) fn dim_extent(lo: i64, hi: i64) -> i64 {
    (i128::from(hi) - i128::from(lo) + 1).clamp(0, i128::from(i64::MAX)) as i64
}

pub(crate) fn triplet_count(lo: i64, hi: i64, st: i64) -> Option<i64> {
    if st == 0 {
        return None;
    }
    if (st > 0 && lo > hi) || (st < 0 && lo < hi) {
        return Some(0);
    }
    i64::try_from(((i128::from(hi) - i128::from(lo)) / i128::from(st)) + 1).ok()
}

pub(super) fn dims_conform(a: &[(i64, i64)], b: &[(i64, i64)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(&(la, ha), &(lb, hb))| dim_extent(la, ha) == dim_extent(lb, hb))
}

pub(super) fn one_based_dims(dims: &[(i64, i64)]) -> Vec<(i64, i64)> {
    dims.iter()
        .map(|&(lo, hi)| (1, dim_extent(lo, hi)))
        .collect()
}

pub(super) fn map_const_elem<F, B>(v: ConstVal, empty_base: B, f: F) -> Option<ConstVal>
where
    F: Fn(&ConstVal) -> Option<ConstVal>,
    B: FnOnce(BaseType) -> Option<BaseType>,
{
    match v {
        ConstVal::Array {
            elem_base,
            dims,
            elems,
        } => {
            let mut out = Vec::with_capacity(elems.len());
            for e in &elems {
                out.push(f(e)?);
            }
            let new_base = match out.first() {
                Some(first) => first.base_type(),
                None => empty_base(elem_base)?,
            };
            Some(ConstVal::Array {
                elem_base: new_base,
                dims: one_based_dims(&dims),
                elems: out,
            })
        }
        scalar => f(&scalar),
    }
}

pub(super) fn binary_result_base(
    op: &BinaryOp,
    a: BaseType,
    b: BaseType,
    kinds: Kinds,
) -> Option<BaseType> {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Power => {
            (a.is_numeric() && b.is_numeric()).then(|| BaseType::promote_numeric(a, b))
        }
        BinaryOp::Eq | BinaryOp::Ne => ((a.is_numeric() && b.is_numeric())
            || (a.is_character() && b.is_character()))
        .then_some(BaseType::Logical(kinds.logical())),
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            ((a.is_numeric() && !a.is_complex() && b.is_numeric() && !b.is_complex())
                || (a.is_character() && b.is_character()))
            .then_some(BaseType::Logical(kinds.logical()))
        }
        BinaryOp::And | BinaryOp::Or | BinaryOp::Eqv | BinaryOp::Neqv => {
            if let (BaseType::Logical(ka), BaseType::Logical(kb)) = (a, b) {
                Some(BaseType::Logical(ka.max(kb)))
            } else {
                None
            }
        }
        BinaryOp::Concat => {
            if let (
                BaseType::Character(CharLen::Const(la)),
                BaseType::Character(CharLen::Const(lb)),
            ) = (a, b)
            {
                let total = la.saturating_add(lb);
                (total <= super::MAX_CONST_CHAR_LEN)
                    .then_some(BaseType::Character(CharLen::Const(total)))
            } else {
                None
            }
        }
        BinaryOp::Defined(_) => None,
    }
}

pub(super) fn eval_const_unary(op: &UnaryOp, v: &ConstVal) -> Option<ConstVal> {
    map_const_elem(
        v.clone(),
        |eb| match op {
            UnaryOp::Plus | UnaryOp::Minus => eb.is_numeric().then_some(eb),
            UnaryOp::Not => eb.is_logical().then_some(eb),
            UnaryOp::Defined(_) => None,
        },
        |elem| match op {
            UnaryOp::Plus => elem.base_type().is_numeric().then(|| elem.clone()),
            UnaryOp::Minus => match elem {
                ConstVal::Int(n, k) => {
                    Some(ConstVal::Int(trunc_int_kind(n.wrapping_neg(), *k), *k))
                }
                ConstVal::Real(x, k) => Some(ConstVal::Real(-*x, *k)),
                ConstVal::Complex(r, i, k) => Some(ConstVal::Complex(-*r, -*i, *k)),
                _ => None,
            },
            UnaryOp::Not => match elem {
                ConstVal::Logical(b, k) => Some(ConstVal::Logical(!*b, *k)),
                _ => None,
            },
            UnaryOp::Defined(_) => None,
        },
    )
}

pub(super) fn eval_const_binary(
    op: &BinaryOp,
    a: &ConstVal,
    b: &ConstVal,
    kinds: Kinds,
) -> Option<ConstVal> {
    if matches!(a, ConstVal::Array { .. }) || matches!(b, ConstVal::Array { .. }) {
        let (dims, len, a_base, b_base) = match (a, b) {
            (
                ConstVal::Array {
                    elem_base: ba,
                    dims: da,
                    elems: ea,
                },
                ConstVal::Array {
                    elem_base: bb,
                    dims: db,
                    elems: eb,
                },
            ) if dims_conform(da, db) && ea.len() == eb.len() => (da, ea.len(), *ba, *bb),
            (ConstVal::Array { .. }, ConstVal::Array { .. }) => return None,
            (
                ConstVal::Array {
                    elem_base: ba,
                    dims,
                    elems: ea,
                },
                sb,
            ) => (dims, ea.len(), *ba, sb.base_type()),
            (
                sa,
                ConstVal::Array {
                    elem_base: bb,
                    dims,
                    elems: eb,
                },
            ) => (dims, eb.len(), sa.base_type(), *bb),
            _ => unreachable!(),
        };
        let mut out = Vec::with_capacity(len);
        let mut bytes = 24usize;
        for i in 0..len {
            let xa = match a {
                ConstVal::Array { elems, .. } => &elems[i],
                s => s,
            };
            let xb = match b {
                ConstVal::Array { elems, .. } => &elems[i],
                s => s,
            };
            let v = eval_const_binary(op, xa, xb, kinds)?;
            bytes = bytes.saturating_add(const_val_mem_cost(&v));
            if bytes > MAX_CONST_BYTES {
                return None;
            }
            out.push(v);
        }
        let new_base = match out.first() {
            Some(first) => first.base_type(),
            None => binary_result_base(op, a_base, b_base, kinds)?,
        };
        return Some(ConstVal::Array {
            elem_base: new_base,
            dims: one_based_dims(dims),
            elems: out,
        });
    }
    match op {
        BinaryOp::Concat => match (a, b) {
            (ConstVal::Char(sa), ConstVal::Char(sb)) => {
                if sa.len().saturating_add(sb.len()) > super::MAX_CONST_CHAR_LEN {
                    return None;
                }
                let mut s = sa.clone();
                s.extend_from_slice(sb);
                Some(ConstVal::Char(s))
            }
            _ => None,
        },
        BinaryOp::And | BinaryOp::Or | BinaryOp::Eqv | BinaryOp::Neqv => {
            let (ConstVal::Logical(la, ka), ConstVal::Logical(lb, kb)) = (a, b) else {
                return None;
            };
            let res = match op {
                BinaryOp::And => *la && *lb,
                BinaryOp::Or => *la || *lb,
                BinaryOp::Eqv => *la == *lb,
                BinaryOp::Neqv => *la != *lb,
                _ => unreachable!(),
            };
            Some(ConstVal::Logical(res, (*ka).max(*kb)))
        }
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            let res = match (a, b) {
                (ConstVal::Int(x, _), ConstVal::Int(y, _)) => match op {
                    BinaryOp::Eq => x == y,
                    BinaryOp::Ne => x != y,
                    BinaryOp::Lt => x < y,
                    BinaryOp::Le => x <= y,
                    BinaryOp::Gt => x > y,
                    BinaryOp::Ge => x >= y,
                    _ => unreachable!(),
                },
                (ConstVal::Char(x), ConstVal::Char(y)) => {
                    let ord = fortran_str_cmp(x, y);
                    match op {
                        BinaryOp::Eq => ord == core::cmp::Ordering::Equal,
                        BinaryOp::Ne => ord != core::cmp::Ordering::Equal,
                        BinaryOp::Lt => ord == core::cmp::Ordering::Less,
                        BinaryOp::Le => ord != core::cmp::Ordering::Greater,
                        BinaryOp::Gt => ord == core::cmp::Ordering::Greater,
                        BinaryOp::Ge => ord != core::cmp::Ordering::Less,
                        _ => unreachable!(),
                    }
                }
                (ConstVal::Complex(..), _) | (_, ConstVal::Complex(..)) => {
                    let k = match BaseType::promote_numeric(a.base_type(), b.base_type()) {
                        BaseType::Complex(ck) => ck,
                        _ => 8,
                    };
                    let (ar, ai) = const_as_complex(a)?;
                    let (br, bi) = const_as_complex(b)?;
                    let (ar, ai) = (round_real_kind(ar, k), round_real_kind(ai, k));
                    let (br, bi) = (round_real_kind(br, k), round_real_kind(bi, k));
                    match op {
                        BinaryOp::Eq => ar == br && ai == bi,
                        BinaryOp::Ne => ar != br || ai != bi,
                        _ => return None,
                    }
                }
                _ => {
                    let k = match BaseType::promote_numeric(a.base_type(), b.base_type()) {
                        BaseType::Real(rk) => rk,
                        _ => 8,
                    };
                    let x = round_real_kind(a.as_f64()?, k);
                    let y = round_real_kind(b.as_f64()?, k);
                    match op {
                        BinaryOp::Eq => x == y,
                        BinaryOp::Ne => x != y,
                        BinaryOp::Lt => x < y,
                        BinaryOp::Le => x <= y,
                        BinaryOp::Gt => x > y,
                        BinaryOp::Ge => x >= y,
                        _ => unreachable!(),
                    }
                }
            };
            Some(ConstVal::Logical(res, kinds.logical()))
        }
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Power => {
            let promoted = BaseType::promote_numeric(a.base_type(), b.base_type());
            match promoted {
                BaseType::Integer(k) => {
                    let x = a.as_i64()?;
                    let y = b.as_i64()?;
                    let v = match op {
                        BinaryOp::Add => x.wrapping_add(y),
                        BinaryOp::Sub => x.wrapping_sub(y),
                        BinaryOp::Mul => x.wrapping_mul(y),
                        BinaryOp::Div => {
                            if y == 0 {
                                return None;
                            }
                            x.wrapping_div(y)
                        }
                        BinaryOp::Power => {
                            if y < 0 {
                                if x == 0 {
                                    return None;
                                } else if x == 1 {
                                    1
                                } else if x == -1 {
                                    if y % 2 == 0 { 1 } else { -1 }
                                } else {
                                    0
                                }
                            } else {
                                int_pow(x, y as u64)
                            }
                        }
                        _ => unreachable!(),
                    };
                    Some(ConstVal::Int(trunc_int_kind(v, k), k))
                }
                BaseType::Real(k) => {
                    let x = round_real_kind(a.as_f64()?, k);
                    let y = round_real_kind(b.as_f64()?, k);
                    let v = match op {
                        BinaryOp::Add => x + y,
                        BinaryOp::Sub => x - y,
                        BinaryOp::Mul => x * y,
                        BinaryOp::Div => x / y,
                        BinaryOp::Power => {
                            if let ConstVal::Int(e, _) = b {
                                real_int_pow(x, *e)
                            } else {
                                crate::math::pow(x, y)
                            }
                        }
                        _ => unreachable!(),
                    };
                    Some(ConstVal::Real(round_real_kind(v, k), k))
                }
                BaseType::Complex(k) => {
                    let (ar, ai) = const_as_complex(a)?;
                    let (br, bi) = const_as_complex(b)?;
                    let (ar, ai) = (round_real_kind(ar, k), round_real_kind(ai, k));
                    let (br, bi) = (round_real_kind(br, k), round_real_kind(bi, k));
                    let (rr, ri) = match op {
                        BinaryOp::Add => (ar + br, ai + bi),
                        BinaryOp::Sub => (ar - br, ai - bi),
                        BinaryOp::Mul => (ar * br - ai * bi, ar * bi + ai * br),
                        BinaryOp::Div => {
                            let d = br * br + bi * bi;
                            ((ar * br + ai * bi) / d, (ai * br - ar * bi) / d)
                        }
                        BinaryOp::Power => {
                            if let ConstVal::Int(e, _) = b {
                                complex_int_pow(ar, ai, *e)
                            } else {
                                let r = crate::math::hypot(ar, ai);
                                let th = crate::math::atan2(ai, ar);
                                let lr = crate::math::log(r);
                                let pr = br * lr - bi * th;
                                let pi = br * th + bi * lr;
                                let mag = crate::math::exp(pr);
                                (mag * crate::math::cos(pi), mag * crate::math::sin(pi))
                            }
                        }
                        _ => unreachable!(),
                    };
                    Some(ConstVal::Complex(
                        round_real_kind(rr, k),
                        round_real_kind(ri, k),
                        k,
                    ))
                }
                _ => None,
            }
        }
        BinaryOp::Defined(_) => None,
    }
}

pub(super) fn const_as_complex(v: &ConstVal) -> Option<(f64, f64)> {
    match v {
        ConstVal::Complex(r, i, _) => Some((*r, *i)),
        _ => Some((v.as_f64()?, 0.0)),
    }
}

pub(super) fn int_pow(mut base: i64, mut exp: u64) -> i64 {
    let mut acc: i64 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc.wrapping_mul(base);
        }
        exp >>= 1;
        if exp > 0 {
            base = base.wrapping_mul(base);
        }
    }
    acc
}

pub(super) fn real_int_pow(mut base: f64, exp: i64) -> f64 {
    if exp == 0 {
        return 1.0;
    }
    let neg = exp < 0;
    let mut e = exp.unsigned_abs();
    let mut acc = 1.0;
    while e > 0 {
        if e & 1 == 1 {
            acc *= base;
        }
        e >>= 1;
        if e > 0 {
            base *= base;
        }
    }
    if neg { 1.0 / acc } else { acc }
}

pub(super) fn complex_int_pow(mut br: f64, mut bi: f64, exp: i64) -> (f64, f64) {
    if exp == 0 {
        return (1.0, 0.0);
    }
    let neg = exp < 0;
    let mut e = exp.unsigned_abs();
    let (mut ar, mut ai) = (1.0, 0.0);
    while e > 0 {
        if e & 1 == 1 {
            (ar, ai) = (ar * br - ai * bi, ar * bi + ai * br);
        }
        e >>= 1;
        if e > 0 {
            (br, bi) = (br * br - bi * bi, 2.0 * br * bi);
        }
    }
    if neg {
        let d = ar * ar + ai * ai;
        (ar / d, -ai / d)
    } else {
        (ar, ai)
    }
}

/// Fortran space-padded lexicographic byte comparison.
pub(crate) fn fortran_str_cmp(ab: &[u8], bb: &[u8]) -> core::cmp::Ordering {
    let n = ab.len().max(bb.len());
    for i in 0..n {
        let ca = ab.get(i).copied().unwrap_or(b' ');
        let cb = bb.get(i).copied().unwrap_or(b' ');
        if ca != cb {
            return ca.cmp(&cb);
        }
    }
    core::cmp::Ordering::Equal
}

pub(super) fn trim_end_spaces(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b' ' {
        end -= 1;
    }
    &bytes[..end]
}

// Inquiry helpers that inspect an expression's type without needing runtime evaluation.
pub(super) fn resolve_const_loop_var_kind(name: &str, env: &ConstEnv<'_>) -> Option<u8> {
    if let Some(ft) = env.var_types.get(name) {
        return match ft.base {
            BaseType::Integer(k) if ft.is_scalar() => Some(k),
            _ => None,
        };
    }
    if let Some(imp) = env.implicit
        && let Some(first) = name.as_bytes().first()
        && let Some(bt) = imp.get(&first.to_ascii_lowercase())
    {
        return match *bt {
            BaseType::Integer(k) => Some(k),
            _ => None,
        };
    }
    Some(env.kinds.int)
}

pub(super) fn loop_var_int_kind(name: &str, env: &ConstEnv<'_>) -> u8 {
    resolve_const_loop_var_kind(name, env).unwrap_or(env.kinds.int)
}
