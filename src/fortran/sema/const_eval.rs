//! Compile-time constant evaluation for Fortran 90 `PARAMETER`, `KIND`,
//! `SELECTED_*_KIND`, array bounds, and `DATA` initializers.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::token::KindSpec;
use crate::fortran::types::{
    ArrayKind, ArrayType, BaseType, CharLen, ConstVal, DerivedId, FType, StaticDim, TypeTable,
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
    pub default_int_kind: u8,
    pub default_real_kind: u8,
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

    /// Resolve a `KIND` specifier on a literal.
    pub fn resolve_kind_spec(&self, spec: &KindSpec) -> Option<u8> {
        let raw = match spec {
            KindSpec::Int(k) => *k,
            KindSpec::Name(name) => self.constants.get(name)?.as_i64()?,
        };
        if !(1..=16).contains(&raw) {
            return None;
        }
        Some(raw as u8)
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
        ExprKind::IntLit { value, kind } => {
            let k = match kind {
                Some(ks) => env.resolve_kind_spec(ks)?,
                None => env.default_int_kind,
            };
            let k = if k <= 1 {
                1
            } else if k <= 2 {
                2
            } else if k <= 4 && *value >= i32::MIN as i128 && *value <= i32::MAX as i128 {
                4
            } else if k <= 4 && kind.is_none() {
                8
            } else if k <= 4 {
                4
            } else {
                8
            };
            Some(ConstVal::Int(trunc_int_kind(*value as i64, k), k))
        }
        ExprKind::RealLit {
            text,
            is_double,
            kind,
        } => {
            let k = if let Some(ks) = kind {
                let raw = env.resolve_kind_spec(ks)?;
                if raw >= 8 { 8 } else { 4 }
            } else if *is_double {
                8
            } else {
                env.default_real_kind
            };
            let v = text.parse::<f64>().ok()?;
            let v = if k == 4 { (v as f32) as f64 } else { v };
            Some(ConstVal::Real(v, k))
        }
        ExprKind::BozLit { radix, digits } => {
            let clean: String = digits
                .chars()
                .filter(|c| !c.is_ascii_whitespace())
                .collect();
            let u = u64::from_str_radix(&clean, u32::from(*radix)).ok()?;
            let k = if u > i32::MAX as u64 {
                8
            } else {
                env.default_int_kind.max(4)
            };
            Some(ConstVal::Int(u as i64, k))
        }
        ExprKind::StringLit { value, kind } => {
            if let Some(ks) = kind
                && env.resolve_kind_spec(ks)? != 1
            {
                return None;
            }
            Some(ConstVal::Char(value.as_bytes().to_vec()))
        }
        ExprKind::LogicalLit { value, kind } => {
            let k = match kind {
                Some(ks) => env.resolve_kind_spec(ks)?,
                None => 4,
            };
            Some(ConstVal::Logical(*value, normalize_int_kind(k)))
        }
        ExprKind::ComplexLit { re, im } => {
            let r = eval_const_expr(re, env)?;
            let i = eval_const_expr(im, env)?;
            let k = max_real_kind(&r, &i, env.default_real_kind);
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
            eval_const_binary(op, &a, &b)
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

fn eval_const_array_index(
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

fn eval_const_char_substring(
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

fn eval_const_substring_val(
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
    span: crate::fortran::span::Span,
) -> Result<BaseType, crate::fortran::diag::FortranError> {
    use crate::fortran::diag::{FortranError, Phase};
    let err = |msg: alloc::string::String| Err(FortranError::new(Phase::Sema, span, msg));
    match ts {
        TypeSpec::Integer { kind } => {
            let k = match kind {
                Some(e) => match eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                    Some(n) => normalize_int_kind(n.clamp(1, 8) as u8),
                    None => return err(alloc::string::String::from("non-constant kind")),
                },
                None => env.default_int_kind,
            };
            Ok(BaseType::Integer(k))
        }
        TypeSpec::Real { kind } => {
            let k = match kind {
                Some(e) => match eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                    Some(n) => normalize_real_kind(n.clamp(4, 8) as u8),
                    None => return err(alloc::string::String::from("non-constant kind")),
                },
                None => env.default_real_kind,
            };
            Ok(BaseType::Real(k))
        }
        TypeSpec::DoublePrecision => Ok(BaseType::Real(8)),
        TypeSpec::DoubleComplex => Ok(BaseType::Complex(8)),
        TypeSpec::Complex { kind, is_byte_star } => {
            let k = match kind {
                Some(e) => match eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                    Some(raw) => {
                        let eff = if *is_byte_star { raw / 2 } else { raw };
                        normalize_real_kind(eff.clamp(4, 8) as u8)
                    }
                    None => return err(alloc::string::String::from("non-constant kind")),
                },
                None => env.default_real_kind,
            };
            Ok(BaseType::Complex(k))
        }
        TypeSpec::Logical { kind } => {
            let k = match kind {
                Some(e) => match eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                    Some(n) => normalize_int_kind(n.clamp(1, 8) as u8),
                    None => return err(alloc::string::String::from("non-constant kind")),
                },
                None => 4,
            };
            Ok(BaseType::Logical(k))
        }
        TypeSpec::Character { len, kind } => {
            if let Some(ke) = kind {
                match eval_const_expr(ke, env).and_then(|v| v.as_i64()) {
                    Some(1) => {}
                    Some(k) => return err(alloc::format!("unsupported CHARACTER kind ({k})")),
                    None => return err(alloc::string::String::from("non-constant kind")),
                }
            }
            let cl = match len {
                None => CharLen::Const(1),
                Some(CharLenSpec::Assumed) if !strict_const => CharLen::Assumed,
                Some(CharLenSpec::Deferred) if !strict_const => CharLen::Deferred,
                Some(CharLenSpec::Expr(e)) => {
                    if let Some(n) = eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                        if n > crate::fortran::sema::MAX_STATIC_OBJECT_BYTES as i64 {
                            return err(alloc::format!("CHARACTER length ({n}) exceeds limit"));
                        }
                        CharLen::Const(n.max(0) as usize)
                    } else if strict_const {
                        return err(alloc::string::String::from("non-constant character length"));
                    } else {
                        CharLen::Dynamic
                    }
                }
                _ => return err(alloc::string::String::from("non-constant character length")),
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
            err(alloc::format!("unknown derived type `{name}`"))
        }
    }
}

const MAX_CONST_AC_ELEMS: usize = 65_536;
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

fn eval_const_ac_item(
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

pub(crate) fn normalize_real_kind(k: u8) -> u8 {
    if k >= 8 { 8 } else { 4 }
}

pub(crate) fn round_real_kind(v: f64, k: u8) -> f64 {
    if k == 4 { (v as f32) as f64 } else { v }
}

fn max_real_kind(a: &ConstVal, b: &ConstVal, def: u8) -> u8 {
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

fn dims_conform(a: &[(i64, i64)], b: &[(i64, i64)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(&(la, ha), &(lb, hb))| dim_extent(la, ha) == dim_extent(lb, hb))
}

fn one_based_dims(dims: &[(i64, i64)]) -> Vec<(i64, i64)> {
    dims.iter()
        .map(|&(lo, hi)| (1, dim_extent(lo, hi)))
        .collect()
}

fn map_const_elem<F, B>(v: ConstVal, empty_base: B, f: F) -> Option<ConstVal>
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

fn binary_result_base(op: &BinaryOp, a: BaseType, b: BaseType) -> Option<BaseType> {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Power => {
            (a.is_numeric() && b.is_numeric()).then(|| BaseType::promote_numeric(a, b))
        }
        BinaryOp::Eq | BinaryOp::Ne => ((a.is_numeric() && b.is_numeric())
            || (a.is_character() && b.is_character()))
        .then_some(BaseType::LOGICAL4),
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            ((a.is_numeric() && !a.is_complex() && b.is_numeric() && !b.is_complex())
                || (a.is_character() && b.is_character()))
            .then_some(BaseType::LOGICAL4)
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

fn eval_const_unary(op: &UnaryOp, v: &ConstVal) -> Option<ConstVal> {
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

fn eval_const_binary(op: &BinaryOp, a: &ConstVal, b: &ConstVal) -> Option<ConstVal> {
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
            let v = eval_const_binary(op, xa, xb)?;
            bytes = bytes.saturating_add(const_val_mem_cost(&v));
            if bytes > MAX_CONST_BYTES {
                return None;
            }
            out.push(v);
        }
        let new_base = match out.first() {
            Some(first) => first.base_type(),
            None => binary_result_base(op, a_base, b_base)?,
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
            Some(ConstVal::Logical(res, 4))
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
                                libm::pow(x, y)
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
                                let r = libm::hypot(ar, ai);
                                let th = libm::atan2(ai, ar);
                                let lr = libm::log(r);
                                let pr = br * lr - bi * th;
                                let pi = br * th + bi * lr;
                                let mag = libm::exp(pr);
                                (mag * libm::cos(pi), mag * libm::sin(pi))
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

fn const_as_complex(v: &ConstVal) -> Option<(f64, f64)> {
    match v {
        ConstVal::Complex(r, i, _) => Some((*r, *i)),
        _ => Some((v.as_f64()?, 0.0)),
    }
}

fn int_pow(mut base: i64, mut exp: u64) -> i64 {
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

fn real_int_pow(mut base: f64, exp: i64) -> f64 {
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

fn complex_int_pow(mut br: f64, mut bi: f64, exp: i64) -> (f64, f64) {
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

fn trim_end_spaces(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b' ' {
        end -= 1;
    }
    &bytes[..end]
}

// Inquiry helpers that inspect an expression's type without needing runtime evaluation.
fn resolve_const_loop_var_kind(name: &str, env: &ConstEnv<'_>) -> Option<u8> {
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
    Some(env.default_int_kind)
}

fn loop_var_int_kind(name: &str, env: &ConstEnv<'_>) -> u8 {
    resolve_const_loop_var_kind(name, env).unwrap_or(env.default_int_kind)
}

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

fn expr_is_designator_no_paren(e: &Expr, env: &ConstEnv<'_>) -> bool {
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

fn expr_is_const_ptr_or_alloc_mold(e: &Expr, env: &ConstEnv<'_>) -> bool {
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

fn extract_null_mold_arg<'a>(e: &'a Expr, env: &ConstEnv<'_>) -> Option<&'a Expr> {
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

fn merge_ac_base(
    elem_base: &mut Option<BaseType>,
    explicit_base: Option<BaseType>,
    b: BaseType,
    types: &TypeTable,
) -> Option<()> {
    if let Some(eb) = explicit_base {
        if !super::const_base_assignable(b, eb, types) {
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

fn null_expr_matches_field(
    ae: &Expr,
    f: &crate::fortran::types::DerivedField,
    env: &ConstEnv<'_>,
) -> bool {
    if super::is_null_ast_expr(ae, env) {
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
        super::body::base_types_compatible(f.ty.base, mold_ty.base, env.types)
            && super::body::char_const_lens_match(f.ty.base, mold_ty.base)
            && mold_ty.rank() == f.ty.rank()
    }
}

fn combine_elem_arrays(a: Option<&ArrayType>, b: Option<&ArrayType>) -> Option<Option<ArrayType>> {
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

fn bind_struct_ctor_args<'a>(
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

fn get_const_arg_expr<'a>(args: &'a [CallArg], idx: usize, kw: Option<&str>) -> Option<&'a Expr> {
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
                        || !super::const_base_assignable(aty.base, f.ty.base, env.types)
                        || (f.ty.is_array() && aty.rank() != f.ty.rank())
                        || (!f.ty.is_array() && aty.is_array())
                    {
                        return None;
                    }
                }
            } else {
                let aty = infer_expr_type(ae, env)?;
                if aty.is_assumed_size()
                    || !super::const_base_assignable(aty.base, f.ty.base, env.types)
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
            && (f.is_pointer || super::expanded_default_const_for_type(&f.ty, env.types).is_none())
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
    let eval_opt_kind = |pos: usize, kw: Option<&str>, default: u8, is_real: bool| -> Option<u8> {
        match get_arg_expr(pos, kw) {
            None => Some(default),
            Some(e) => {
                let raw = eval_const_expr(e, env)?.as_i64()?;
                let k = u8::try_from(raw).ok()?;
                let valid = if is_real {
                    matches!(k, 4 | 8)
                } else {
                    matches!(k, 1 | 2 | 4 | 8)
                };
                valid.then_some(k)
            }
        }
    };
    let infer_non_as = |e: &Expr| -> Option<FType> {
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
                "iabs" if a.base.is_integer() => BaseType::INT4,
                "dabs" if a.base.is_real() => BaseType::REAL8,
                "cabs" if a.base.is_complex() => BaseType::REAL4,
                "cdabs" | "zabs" if a.base.is_complex() => BaseType::REAL8,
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
            let k = if has_kind {
                eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?
            } else {
                4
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
                        _ => env.default_real_kind,
                    };
                    BaseType::Real(eval_opt_kind(1, Some("kind"), def_k, true)?)
                }
                "float" if a.base.is_integer() => BaseType::REAL4,
                "sngl" if a.base.is_real() => BaseType::REAL4,
                "dble" if a.base.is_numeric() => BaseType::REAL8,
                "dfloat" if a.base.is_integer() => BaseType::REAL8,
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
            let k = if name == "cmplx" {
                eval_opt_kind(2, Some("kind"), env.default_real_kind, true)?
            } else {
                8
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
            let base = match name {
                "conjg" => BaseType::Complex(k),
                "dconjg" => BaseType::CMPLX8,
                "aimag" => BaseType::Real(k),
                _ => BaseType::REAL8,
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
            let k = eval_opt_kind(1, Some("kind"), 4, false)?;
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
            if let Some(ke) = get_arg_expr(1, Some("kind"))
                && eval_const_expr(ke, env)?.as_i64()? != 1
            {
                return None;
            }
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
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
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
                "isign" | "idim" if a.base.is_integer() && b.base.is_integer() => BaseType::INT4,
                "amod" if a.base.is_real() && b.base.is_real() => BaseType::REAL4,
                "dmod" | "dsign" | "ddim" | "datan2" if a.base.is_real() && b.base.is_real() => {
                    BaseType::REAL8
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
                "max0" | "min0" if ab.is_integer() => BaseType::INT4,
                "amax0" | "amin0" if ab.is_integer() => BaseType::REAL4,
                "max1" | "min1" if ab.is_real() => BaseType::INT4,
                "amax1" | "amin1" if ab.is_real() => BaseType::REAL4,
                "dmax1" | "dmin1" if ab.is_real() => BaseType::REAL8,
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
                "csqrt" | "cexp" | "clog" | "csin" | "ccos" if a.base.is_complex() => {
                    BaseType::CMPLX4
                }
                "dsqrt" | "dexp" | "dlog" | "dlog10" | "dsin" | "dcos" | "dtan" | "dasin"
                | "dacos" | "datan" | "dsinh" | "dcosh" | "dtanh" | "dint" | "dnint"
                    if a.base.is_real() =>
                {
                    BaseType::REAL8
                }
                "alog" | "alog10" if a.base.is_real() => BaseType::REAL4,
                "aint" | "anint" if a.base.is_real() => {
                    let def_k = match a.base {
                        BaseType::Real(k) => k,
                        _ => env.default_real_kind,
                    };
                    BaseType::Real(eval_opt_kind(1, Some("kind"), def_k, true)?)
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
            let a = infer_non_as(get_arg_expr(0, Some(kws[0]))?)?;
            let b = infer_non_as(get_arg_expr(1, Some(kws[1]))?)?;
            if !a.base.is_integer() || !b.base.is_integer() {
                return None;
            }
            let array = combine_elem_arrays(a.array.as_ref(), b.array.as_ref())?;
            let base = if name == "btest" {
                BaseType::LOGICAL4
            } else if matches!(name, "iand" | "ior" | "ieor") {
                BaseType::promote_numeric(a.base, b.base)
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
                || !super::body::base_types_compatible(t.base, f.base, env.types)
                || !super::body::char_const_lens_match(t.base, f.base)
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
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            Some(FType {
                base: BaseType::Integer(k),
                array: s.array,
            })
        }
        _ => None,
    }
}

fn infer_ac_items(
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

fn infer_expr_type(e: &Expr, env: &ConstEnv<'_>) -> Option<FType> {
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
                _ => env.default_real_kind,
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
                binary_result_base(op, lt.base, rt.base)?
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

fn is_substring_ast_expr(e: &Expr, env: &ConstEnv<'_>) -> bool {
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

fn is_scalar_member_of_array(base: &Expr, env: &ConstEnv<'_>) -> bool {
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

pub(crate) fn parse_max_min_kw(kw: &str) -> Option<usize> {
    kw.strip_prefix('a')
        .filter(|rest| {
            !rest.is_empty() && !rest.starts_with('0') && rest.bytes().all(|b| b.is_ascii_digit())
        })
        .and_then(|rest| rest.parse::<usize>().ok())
}

fn validate_const_args(args: &[CallArg], param_kws: &[&str]) -> Option<()> {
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
    let get_arg_expr = |idx: usize, kw: Option<&str>| get_const_arg_expr(args, idx, kw);

    let eval_opt_i64 = |idx: usize, kw: Option<&str>, default: i64| -> Option<i64> {
        match get_arg_expr(idx, kw) {
            None => Some(default),
            Some(e) => eval_const_expr(e, env)?.as_i64(),
        }
    };

    let eval_opt_kind = |pos: usize, kw: Option<&str>, default: u8, is_real: bool| -> Option<u8> {
        let raw = eval_opt_i64(pos, kw, i64::from(default))?.clamp(1, 16) as u8;
        Some(if is_real {
            normalize_real_kind(raw)
        } else {
            normalize_int_kind(raw)
        })
    };

    let infer_arg_type = |e: &Expr| -> Option<FType> { infer_expr_type(e, env) };

    let single_arg_expr = |kw: &str| -> Option<&Expr> {
        validate_const_args(args, &[kw])?;
        if args.len() != 1 {
            return None;
        }
        get_arg_expr(0, Some(kw))
    };
    let single_arg_type = |kw: &str| -> Option<FType> { infer_arg_type(single_arg_expr(kw)?) };

    match name {
        "kind" | "bit_size" | "huge" | "tiny" | "epsilon" | "radix" | "digits" | "minexponent"
        | "maxexponent" | "precision" | "range" => {
            let kw = if name == "bit_size" { "i" } else { "x" };
            eval_type_inquiry(name, single_arg_type(kw)?.base, env.default_int_kind)
        }
        "storage_size" => {
            validate_const_args(args, &["a", "kind"])?;
            let a = get_arg_expr(0, Some("a"))?;
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            let ty = infer_arg_type(a)?;
            if matches!(
                ty.base,
                BaseType::Void
                    | BaseType::Procedure
                    | BaseType::Character(CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic)
            ) {
                return None;
            }
            let bits = (env.types.base_size_of(ty.base) as i64).saturating_mul(8);
            Some(ConstVal::Int(trunc_int_kind(bits, k), k))
        }
        "rank" => {
            validate_const_args(args, &["a"])?;
            let a = get_arg_expr(0, Some("a"))?;
            let ty = infer_arg_type(a)?;
            if ty.is_assumed_rank() {
                return None;
            }
            Some(ConstVal::Int(ty.rank() as i64, env.default_int_kind))
        }
        "new_line" => {
            validate_const_args(args, &["a"])?;
            let a = get_arg_expr(0, Some("a"))?;
            let ty = infer_arg_type(a)?;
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
            let v = eval_const_expr(single_arg_expr("i")?, env)?.as_i64()?;
            Some(ConstVal::Logical(v == -1, 4))
        }
        "is_iostat_eor" => {
            let v = eval_const_expr(single_arg_expr("i")?, env)?.as_i64()?;
            Some(ConstVal::Logical(v == -2, 4))
        }
        "transfer" => {
            validate_const_args(args, &["source", "mold", "size"])?;
            let src_e = get_arg_expr(0, Some("source"))?;
            let mold_e = get_arg_expr(1, Some("mold"))?;
            let src_val = eval_const_expr(src_e, env)?;
            let mold_ty = infer_arg_type(mold_e)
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

            let size_arg = get_arg_expr(2, Some("size"));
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
        "selected_int_kind" => {
            let r = eval_const_expr(single_arg_expr("r")?, env)?.as_i64()?;
            let k = if r <= 2 {
                1
            } else if r <= 4 {
                2
            } else if r <= 9 {
                4
            } else if r <= 18 {
                8
            } else {
                -1
            };
            Some(ConstVal::Int(k, env.default_int_kind))
        }
        "selected_real_kind" => {
            validate_const_args(args, &["p", "r", "radix"])?;
            if args.is_empty() {
                return None;
            }
            let p = eval_opt_i64(0, Some("p"), 0)?;
            let r = eval_opt_i64(1, Some("r"), 0)?;
            let radix = eval_opt_i64(2, Some("radix"), 2)?;
            let k = if radix != 2 {
                -5
            } else if p <= 6 && r <= 37 {
                4
            } else if p <= 15 && r <= 307 {
                8
            } else if p > 15 && r > 307 {
                -3
            } else if p > 15 {
                -1
            } else {
                -2
            };
            Some(ConstVal::Int(k, env.default_int_kind))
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
            if let Some(xe) = get_arg_expr(0, Some("x")) {
                let ty = infer_arg_type(xe)?;
                if !ty.base.is_real() {
                    return None;
                }
            }
            Some(ConstVal::Logical(true, 4))
        }
        "len" => {
            validate_const_args(args, &["string", "kind"])?;
            let e = get_arg_expr(0, Some("string"))?;
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            if let Some(ConstVal::Char(s)) = eval_const_expr(e, env) {
                return Some(ConstVal::Int(trunc_int_kind(s.len() as i64, k), k));
            }
            if let Some(ty) = infer_arg_type(e)
                && let BaseType::Character(CharLen::Const(n)) = ty.base
            {
                return Some(ConstVal::Int(trunc_int_kind(n as i64, k), k));
            }
            None
        }
        "len_trim" => {
            validate_const_args(args, &["string", "kind"])?;
            let s = eval_const_expr(get_arg_expr(0, Some("string"))?, env)?;
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            let ConstVal::Char(st) = s else { return None };
            Some(ConstVal::Int(
                trunc_int_kind(trim_end_spaces(&st).len() as i64, k),
                k,
            ))
        }
        "trim" => {
            validate_const_args(args, &["string"])?;
            let ConstVal::Char(st) = eval_const_expr(get_arg_expr(0, Some("string"))?, env)? else {
                return None;
            };
            Some(ConstVal::Char(trim_end_spaces(&st).to_vec()))
        }
        "repeat" => {
            validate_const_args(args, &["string", "ncopies"])?;
            if args.len() != 2 {
                return None;
            }
            let ConstVal::Char(st) = eval_const_expr(get_arg_expr(0, Some("string"))?, env)? else {
                return None;
            };
            let n =
                usize::try_from(eval_const_expr(get_arg_expr(1, Some("ncopies"))?, env)?.as_i64()?)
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
        "size" => {
            validate_const_args(args, &["array", "dim", "kind"])?;
            let e = get_arg_expr(0, Some("array"))?;
            let dim = match get_arg_expr(1, Some("dim")) {
                None => None,
                Some(de) => Some(eval_const_expr(de, env)?.as_i64()?),
            };
            let k = eval_opt_kind(2, Some("kind"), env.default_int_kind, false)?;
            if let Some(ConstVal::Array { dims, elems, .. }) = eval_const_expr(e, env) {
                if let Some(d) = dim {
                    let idx = usize::try_from(d.checked_sub(1)?).ok()?;
                    let (lo, hi) = *dims.get(idx)?;
                    return Some(ConstVal::Int(trunc_int_kind(dim_extent(lo, hi), k), k));
                }
                return Some(ConstVal::Int(trunc_int_kind(elems.len() as i64, k), k));
            }
            if let Some(ty) = infer_arg_type(e)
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
        "int" | "ifix" | "idint" => {
            if name == "int" {
                validate_const_args(args, &["a", "kind"])?;
            } else {
                validate_const_args(args, &["a"])?;
            }
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            let k = if name == "int" {
                eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?
            } else {
                4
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
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            if !v.base_type().is_real() {
                return None;
            }
            let k = if name == "nint" {
                eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?
            } else {
                4
            };
            map_const_elem(
                v,
                |eb| eb.is_real().then_some(BaseType::Integer(k)),
                |elem| {
                    let ConstVal::Real(r, _) = elem else {
                        return None;
                    };
                    Some(ConstVal::Int(trunc_int_kind(libm::round(*r) as i64, k), k))
                },
            )
        }
        "floor" => {
            validate_const_args(args, &["a", "kind"])?;
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            if !v.base_type().is_real() {
                return None;
            }
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            map_const_elem(
                v,
                |eb| eb.is_real().then_some(BaseType::Integer(k)),
                |elem| {
                    let ConstVal::Real(r, _) = elem else {
                        return None;
                    };
                    Some(ConstVal::Int(trunc_int_kind(libm::floor(*r) as i64, k), k))
                },
            )
        }
        "ceiling" => {
            validate_const_args(args, &["a", "kind"])?;
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            if !v.base_type().is_real() {
                return None;
            }
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            map_const_elem(
                v,
                |eb| eb.is_real().then_some(BaseType::Integer(k)),
                |elem| {
                    let ConstVal::Real(r, _) = elem else {
                        return None;
                    };
                    Some(ConstVal::Int(trunc_int_kind(libm::ceil(*r) as i64, k), k))
                },
            )
        }
        "real" | "float" | "sngl" => {
            if name == "real" {
                validate_const_args(args, &["a", "kind"])?;
            } else {
                validate_const_args(args, &["a"])?;
            }
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            if name == "float" && !v.base_type().is_integer() {
                return None;
            }
            if name == "sngl" && !v.base_type().is_real() {
                return None;
            }
            let k = if name == "real" {
                let def_k = match v.base_type() {
                    BaseType::Complex(ck) => ck,
                    _ => env.default_real_kind,
                };
                eval_opt_kind(1, Some("kind"), def_k, true)?
            } else {
                4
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
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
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
        "cmplx" | "dcmplx" => {
            if name == "dcmplx" {
                validate_const_args(args, &["x", "y"])?;
            } else {
                validate_const_args(args, &["x", "y", "kind"])?;
            }
            let re = eval_const_expr(get_arg_expr(0, Some("x"))?, env)?;
            let im_opt = match get_arg_expr(1, Some("y")) {
                None => None,
                Some(e) => Some(eval_const_expr(e, env)?),
            };
            if re.base_type().is_complex() && im_opt.is_some() {
                return None;
            }
            let k = if name == "dcmplx" {
                8
            } else {
                eval_opt_kind(2, Some("kind"), env.default_real_kind, true)?
            };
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
                    ) if dims_conform(dr, di) && er.len() == ei.len() => (dr.as_slice(), er.len()),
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
            let v = eval_const_expr(get_arg_expr(0, Some("z"))?, env)?;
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
            let v = eval_const_expr(get_arg_expr(0, Some("z"))?, env)?;
            let force_8 = name == "dconjg";
            map_const_elem(
                v,
                |eb| match eb {
                    BaseType::Complex(ck) => Some(BaseType::Complex(if force_8 { 8 } else { ck })),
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
        "abs" | "iabs" | "dabs" | "cabs" | "zabs" | "cdabs" => {
            validate_const_args(args, &["a"])?;
            let v = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            map_const_elem(
                v,
                |eb| match name {
                    "iabs" => matches!(eb, BaseType::Integer(_)).then_some(BaseType::INT4),
                    "dabs" => matches!(eb, BaseType::Real(_)).then_some(BaseType::REAL8),
                    "cabs" => matches!(eb, BaseType::Complex(_)).then_some(BaseType::REAL4),
                    "zabs" | "cdabs" => {
                        matches!(eb, BaseType::Complex(_)).then_some(BaseType::REAL8)
                    }
                    _ => match eb {
                        BaseType::Complex(ck) => Some(BaseType::Real(ck)),
                        b if b.is_numeric() => Some(b),
                        _ => None,
                    },
                },
                |elem| match (name, elem) {
                    ("iabs", ConstVal::Int(n, _)) => {
                        Some(ConstVal::Int(trunc_int_kind(n.wrapping_abs(), 4), 4))
                    }
                    ("dabs", ConstVal::Real(x, _)) => Some(ConstVal::Real(libm::fabs(*x), 8)),
                    ("cabs", ConstVal::Complex(r, i, _)) => {
                        let h = round_real_kind(libm::hypot(*r, *i), 4);
                        Some(ConstVal::Real(h, 4))
                    }
                    ("zabs" | "cdabs", ConstVal::Complex(r, i, _)) => {
                        Some(ConstVal::Real(libm::hypot(*r, *i), 8))
                    }
                    ("abs", ConstVal::Int(n, k)) => {
                        Some(ConstVal::Int(trunc_int_kind(n.wrapping_abs(), *k), *k))
                    }
                    ("abs", ConstVal::Real(x, k)) => Some(ConstVal::Real(libm::fabs(*x), *k)),
                    ("abs", ConstVal::Complex(r, i, k)) => {
                        let h = round_real_kind(libm::hypot(*r, *i), *k);
                        Some(ConstVal::Real(h, *k))
                    }
                    _ => None,
                },
            )
        }
        "sqrt" | "dsqrt" | "exp" | "dexp" | "log" | "alog" | "dlog" | "log10" | "alog10"
        | "dlog10" | "sin" | "dsin" | "cos" | "dcos" | "tan" | "dtan" | "asin" | "dasin"
        | "acos" | "dacos" | "atan" | "datan" => {
            validate_const_args(args, &["x"])?;
            let f: fn(f64) -> f64 = match name {
                "sqrt" | "dsqrt" => libm::sqrt,
                "exp" | "dexp" => libm::exp,
                "log" | "alog" | "dlog" => libm::log,
                "log10" | "alog10" | "dlog10" => libm::log10,
                "sin" | "dsin" => libm::sin,
                "cos" | "dcos" => libm::cos,
                "tan" | "dtan" => libm::tan,
                "asin" | "dasin" => libm::asin,
                "acos" | "dacos" => libm::acos,
                _ => libm::atan,
            };
            let spec_k: Option<u8> = match name {
                "dsqrt" | "dexp" | "dlog" | "dlog10" | "dsin" | "dcos" | "dtan" | "dasin"
                | "dacos" | "datan" => Some(8),
                "alog" | "alog10" => Some(4),
                _ => None,
            };
            let v = eval_const_expr(get_arg_expr(0, Some("x"))?, env)?;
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
            let y = eval_const_expr(get_arg_expr(0, Some("y"))?, env)?;
            let x = eval_const_expr(get_arg_expr(1, Some("x"))?, env)?;
            if !y.base_type().is_real() || !x.base_type().is_real() {
                return None;
            }
            let k = if name == "datan2" {
                8
            } else {
                max_real_kind(&y, &x, env.default_real_kind)
            };
            let yf = round_real_kind(y.as_f64()?, k);
            let xf = round_real_kind(x.as_f64()?, k);
            Some(ConstVal::Real(round_real_kind(libm::atan2(yf, xf), k), k))
        }
        "max" | "max0" | "amax1" | "dmax1" | "amax0" | "max1" | "min" | "min0" | "amin1"
        | "dmin1" | "amin0" | "min1" => {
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
                        let k = max_real_kind(&best, &v, env.default_real_kind);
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
            match name {
                "max0" | "min0" | "max1" | "min1" => {
                    let iv = match best {
                        ConstVal::Int(n, _) => n,
                        ConstVal::Real(f, _) => f as i64,
                        _ => return None,
                    };
                    Some(ConstVal::Int(trunc_int_kind(iv, 4), 4))
                }
                "amax1" | "amin1" | "amax0" | "amin0" => {
                    Some(ConstVal::Real(round_real_kind(best.as_f64()?, 4), 4))
                }
                "dmax1" | "dmin1" => Some(ConstVal::Real(best.as_f64()?, 8)),
                _ => Some(best),
            }
        }
        "mod" | "amod" | "dmod" => {
            validate_const_args(args, &["a", "p"])?;
            let a = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            let p = eval_const_expr(get_arg_expr(1, Some("p"))?, env)?;
            match (name, a, p) {
                ("mod", ConstVal::Int(x, ka), ConstVal::Int(y, kb)) => {
                    if y == 0 {
                        return None;
                    }
                    let k = ka.max(kb);
                    Some(ConstVal::Int(trunc_int_kind(x.wrapping_rem(y), k), k))
                }
                (_, ConstVal::Real(rx, ka), ConstVal::Real(ry, kb)) => {
                    let k = match name {
                        "amod" => 4,
                        "dmod" => 8,
                        _ => ka.max(kb),
                    };
                    let x = round_real_kind(rx, k);
                    let y = round_real_kind(ry, k);
                    Some(ConstVal::Real(round_real_kind(libm::fmod(x, y), k), k))
                }
                _ => None,
            }
        }
        "modulo" => {
            validate_const_args(args, &["a", "p"])?;
            let a = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            let p = eval_const_expr(get_arg_expr(1, Some("p"))?, env)?;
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
                        round_real_kind(x - libm::floor(x / y) * y, k),
                        k,
                    ))
                }
                _ => None,
            }
        }
        "sign" | "isign" | "dsign" => {
            validate_const_args(args, &["a", "b"])?;
            let a = eval_const_expr(get_arg_expr(0, Some("a"))?, env)?;
            let b = eval_const_expr(get_arg_expr(1, Some("b"))?, env)?;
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
                    Some(ConstVal::Real(round_real_kind(libm::copysign(x, y), k), k))
                }
                _ => None,
            }
        }
        "ichar" | "iachar" => {
            validate_const_args(args, &["c", "kind"])?;
            let ConstVal::Char(bytes) = eval_const_expr(get_arg_expr(0, Some("c"))?, env)? else {
                return None;
            };
            if bytes.len() != 1 {
                return None;
            }
            let k = eval_opt_kind(1, Some("kind"), env.default_int_kind, false)?;
            Some(ConstVal::Int(trunc_int_kind(i64::from(bytes[0]), k), k))
        }
        "char" | "achar" => {
            validate_const_args(args, &["i", "kind"])?;
            let n = eval_const_expr(get_arg_expr(0, Some("i"))?, env)?.as_i64()?;
            if let Some(ke) = get_arg_expr(1, Some("kind"))
                && eval_const_expr(ke, env)?.as_i64()? != 1
            {
                return None;
            }
            Some(ConstVal::Char(alloc::vec![n as u8]))
        }
        "iand" | "ior" | "ieor" => {
            validate_const_args(args, &["i", "j"])?;
            let a = eval_const_expr(get_arg_expr(0, Some("i"))?, env)?;
            let b = eval_const_expr(get_arg_expr(1, Some("j"))?, env)?;
            let k = normalize_int_kind(
                a.base_type().kind_value().max(b.base_type().kind_value()) as u8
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
            let a = eval_const_expr(get_arg_expr(0, Some("i"))?, env)?;
            let k = normalize_int_kind(a.base_type().kind_value() as u8);
            Some(ConstVal::Int(trunc_int_kind(!a.as_i64()?, k), k))
        }
        "ishft" => {
            validate_const_args(args, &["i", "shift"])?;
            let a = eval_const_expr(get_arg_expr(0, Some("i"))?, env)?;
            let sh = eval_const_expr(get_arg_expr(1, Some("shift"))?, env)?.as_i64()?;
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
        "reshape" => {
            validate_const_args(args, &["source", "shape", "pad", "order"])?;
            let ConstVal::Array {
                elem_base, elems, ..
            } = eval_const_expr(get_arg_expr(0, Some("source"))?, env)?
            else {
                return None;
            };
            let ConstVal::Array {
                dims: shape_dims,
                elems: shape_elems,
                ..
            } = eval_const_expr(get_arg_expr(1, Some("shape"))?, env)?
            else {
                return None;
            };
            if shape_dims.len() != 1 {
                return None;
            }
            let pad_elems = match get_arg_expr(2, Some("pad")) {
                None => None,
                Some(pe) => match eval_const_expr(pe, env)? {
                    ConstVal::Array {
                        elem_base: pad_base,
                        elems: pv,
                        ..
                    } => {
                        if !super::body::base_types_compatible(pad_base, elem_base, env.types) {
                            return None;
                        }
                        Some(pv)
                    }
                    _ => return None,
                },
            };
            let order_vals = match get_arg_expr(3, Some("order")) {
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
                    let elem = super::try_coerce_scalar_const(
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
        "merge" => {
            validate_const_args(args, &["tsource", "fsource", "mask"])?;
            let t = eval_const_expr(get_arg_expr(0, Some("tsource"))?, env)?;
            let f = eval_const_expr(get_arg_expr(1, Some("fsource"))?, env)?;
            let m = eval_const_expr(get_arg_expr(2, Some("mask"))?, env)?;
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
                return super::try_coerce_scalar_const(chosen, tb, Some(env.types)).ok();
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
                    super::try_coerce_scalar_const(raw_elem, elem_base, Some(env.types)).ok()?;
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
