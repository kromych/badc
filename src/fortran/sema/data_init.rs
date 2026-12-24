//! Compile-time `EQUIVALENCE` layout, `DATA` initialization, `PARAMETER` finalization, and coercion.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::arith;
use super::super::ast::*;
use super::super::diag::{FortranError, Phase};
use super::super::hir::*;
use super::super::kinds::Kinds;
use super::super::span::Span;
use super::super::types::*;
use super::const_eval::{
    self, ConstEnv, ConstProcScope, MAX_CONST_BYTES, boz_arg, const_val_mem_cost, eval_const_expr,
    write_const_to_bytes,
};
use super::decl_rules::is_null_ast_expr;
use super::{MAX_CONST_CHAR_LEN, MAX_STATIC_OBJECT_BYTES};

pub(crate) enum StaticWriteMode<'a> {
    Whole(&'a FType),
    Scalar {
        base: BaseType,
        width: Option<usize>,
    },
}

fn write_const_mode_bytes(
    types: &TypeTable,
    buf: &mut [u8],
    byte_off: usize,
    val: &ConstVal,
    mode: StaticWriteMode<'_>,
) {
    match mode {
        StaticWriteMode::Whole(ty) => {
            let sz = types.storage_size_of(ty, false) as usize;
            let end = byte_off.saturating_add(sz).min(buf.len());
            if byte_off < end {
                write_const_to_bytes(val, ty, types, &mut buf[byte_off..end]);
            }
        }
        StaticWriteMode::Scalar { base, width } => {
            let eff_base = if let Some(w) = width
                && base.is_character()
            {
                BaseType::Character(CharLen::Const(w))
            } else {
                base
            };
            let esz = width.unwrap_or_else(|| types.base_size_of(base) as usize);
            let end = byte_off.saturating_add(esz).min(buf.len());
            if byte_off < end {
                const_eval::write_const_scalar_bytes(val, eff_base, types, &mut buf[byte_off..end]);
            }
        }
    }
}

pub(crate) fn const_array_byte_offset(
    ty: &FType,
    args: &[CallArg],
    env: &ConstEnv<'_>,
    types: &TypeTable,
) -> Option<i64> {
    let arr = ty.array.as_ref()?;
    if args.len() != arr.dims.len() {
        return None;
    }
    let esz = i64::try_from(types.base_size_of(ty.base)).ok()?;
    let mut flat = 0i64;
    let mut stride = 1i64;
    for (arg, sdim) in args.iter().zip(arr.dims.iter()) {
        let CallArg::Value {
            keyword: None,
            expr: ie,
        } = arg
        else {
            return None;
        };
        let idx = eval_const_expr(ie, env)?.as_i64()?;
        let StaticDim::Const { lower, upper } = *sdim else {
            return None;
        };
        if idx < lower || idx > upper {
            return None;
        }
        let ext = upper.checked_sub(lower)?.checked_add(1)?;
        let rel = idx.checked_sub(lower)?;
        flat = flat.checked_add(rel.checked_mul(stride)?)?;
        stride = stride.checked_mul(ext)?;
    }
    flat.checked_mul(esz)
}

fn const_char_substring_range(
    ty: &FType,
    args: &[CallArg],
    env: &ConstEnv<'_>,
) -> Option<(usize, usize)> {
    if ty.array.is_some() || args.len() != 1 {
        return None;
    }
    let BaseType::Character(CharLen::Const(total_len)) = ty.base else {
        return None;
    };
    let CallArg::Triplet {
        start,
        end,
        stride: None,
    } = &args[0]
    else {
        return None;
    };
    let lo = match start {
        Some(e) => eval_const_expr(e, env)?.as_i64()?,
        None => 1,
    };
    let hi = match end {
        Some(e) => eval_const_expr(e, env)?.as_i64()?,
        None => total_len as i64,
    };
    if hi < lo {
        return Some((0, 0));
    }
    if lo < 1 || hi > total_len as i64 {
        return None;
    }
    let start_off = (lo - 1) as usize;
    let end_off = hi as usize;
    Some((start_off, end_off - start_off))
}

pub(crate) fn solve_equiv_components<K: Ord + Clone>(
    groups: &[Vec<(K, i64)>],
) -> (Vec<Vec<(K, i64)>>, bool) {
    let mut adj: BTreeMap<K, Vec<(K, i64)>> = BTreeMap::new();
    for grp in groups {
        if grp.len() < 2 {
            continue;
        }
        let (ref a, off_a) = grp[0];
        for (b, off_b) in &grp[1..] {
            let delta = off_a.saturating_sub(*off_b);
            adj.entry(a.clone()).or_default().push((b.clone(), delta));
            adj.entry(b.clone())
                .or_default()
                .push((a.clone(), delta.saturating_neg()));
        }
    }
    let mut offsets: BTreeMap<K, i64> = BTreeMap::new();
    let mut has_conflict = false;
    let mut comps = Vec::new();
    let all_nodes: Vec<K> = adj.keys().cloned().collect();
    for start in all_nodes {
        if offsets.contains_key(&start) {
            continue;
        }
        let mut comp: Vec<(K, i64)> = Vec::new();
        offsets.insert(start.clone(), 0);
        let mut stack = alloc::vec![(start, 0i64)];
        while let Some((u, rel)) = stack.pop() {
            comp.push((u.clone(), rel));
            if let Some(nbrs) = adj.get(&u) {
                for (v, d) in nbrs {
                    let expected = rel.saturating_add(*d);
                    if let Some(&prev) = offsets.get(v) {
                        if prev != expected {
                            has_conflict = true;
                        }
                    } else {
                        offsets.insert(v.clone(), expected);
                        stack.push((v.clone(), expected));
                    }
                }
            }
        }
        comps.push(comp);
    }
    (comps, has_conflict)
}

pub(crate) fn merge_common_init_bytes(
    cb: &mut HirCommonBlock,
    off: u64,
    sz: u64,
    init_bytes: Option<Vec<u8>>,
    allow_init: bool,
) {
    let end = off.saturating_add(sz);
    if end > cb.size {
        cb.size = end;
    }
    if allow_init
        && cb.size <= MAX_STATIC_OBJECT_BYTES
        && let Some(ib) = init_bytes
    {
        let total = cb.size.max(1) as usize;
        let buf = cb.init_bytes.get_or_insert_with(|| alloc::vec![0u8; total]);
        if buf.len() < total {
            buf.resize(total, 0);
        }
        let start = off as usize;
        let n = ib.len().min(buf.len().saturating_sub(start));
        buf[start..start + n].copy_from_slice(&ib[..n]);
    }
}

fn eval_equiv_offset_inner<K, F>(
    expr: &Expr,
    env: &ConstEnv<'_>,
    resolve_var: &mut F,
) -> Option<(K, FType, i64, bool)>
where
    F: FnMut(&str, Span) -> Option<(K, FType)>,
{
    match &expr.kind {
        ExprKind::Var(name) => {
            let (k, ty) = resolve_var(name, expr.span)?;
            Some((k, ty, 0, false))
        }
        ExprKind::CallOrIndex { base, args } => {
            let (k, bty, boff, is_sub) = eval_equiv_offset_inner(base, env, resolve_var)?;
            if is_sub {
                return None;
            }
            if let Some((sub_off, w)) = const_char_substring_range(&bty, args, env) {
                if w == 0 {
                    return None;
                }
                let off = boff.checked_add(i64::try_from(sub_off).ok()?)?;
                Some((k, FType::scalar(bty.base), off, true))
            } else if let Some(eoff) = const_array_byte_offset(&bty, args, env, env.types) {
                let off = boff.checked_add(eoff)?;
                Some((k, FType::scalar(bty.base), off, false))
            } else {
                None
            }
        }
        ExprKind::Substring { base, start, end } => {
            let (k, bty, boff, is_sub) = eval_equiv_offset_inner(base, env, resolve_var)?;
            if is_sub {
                return None;
            }
            let tri = [CallArg::Triplet {
                start: start.clone(),
                end: end.clone(),
                stride: None,
            }];
            let (sub_off, w) = const_char_substring_range(&bty, &tri, env)?;
            if w == 0 {
                return None;
            }
            let off = boff.checked_add(i64::try_from(sub_off).ok()?)?;
            Some((k, FType::scalar(bty.base), off, true))
        }
        _ => None,
    }
}

pub(crate) fn eval_equiv_offset<K, F>(
    expr: &Expr,
    env: &ConstEnv<'_>,
    resolve_var: &mut F,
) -> Option<(K, FType, i64)>
where
    F: FnMut(&str, Span) -> Option<(K, FType)>,
{
    let (k, ty, off, _) = eval_equiv_offset_inner(expr, env, resolve_var)?;
    Some((k, ty, off))
}

pub(crate) fn coerce_compact_entity_init(
    cv: ConstVal,
    ftype: &FType,
    types: &TypeTable,
) -> Option<ConstVal> {
    if ftype.is_array() && matches!(cv, ConstVal::Array { .. }) {
        return try_coerce_const_val(cv, ftype, types).ok();
    }
    if let BaseType::Character(CharLen::Const(len)) = ftype.base {
        if let ConstVal::Char(mut bytes) = cv {
            if bytes.len() > len {
                bytes.truncate(len);
            }
            if bytes.len() > MAX_CONST_CHAR_LEN {
                return None;
            }
            return Some(ConstVal::Char(bytes));
        }
        return None;
    }
    try_coerce_scalar_const(cv, ftype.base, Some(types)).ok()
}

const MAX_DATA_WALK_STEPS: usize = 1_000_000;
const MAX_CONST_ARRAY_LEN: usize = 65_536;

pub(crate) struct ExpandedDataVal {
    pub val: ConstVal,
    pub is_null_call: bool,
    /// `val` holds the bits of a BOZ literal constant as INTEGER(8).
    pub is_boz: bool,
}

fn push_unique_bad_span(bad_spans: &mut Vec<Span>, sp: Span) {
    if bad_spans.len() < 64 && !bad_spans.contains(&sp) {
        bad_spans.push(sp);
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_data_target_inner<F>(
    target: &DataTarget,
    vals: &[ExpandedDataVal],
    val_idx: &mut usize,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    implicit: Option<&BTreeMap<u8, BaseType>>,
    proc_scope: ConstProcScope<'_>,
    types: &TypeTable,
    kinds: Kinds,
    loop_vars: &mut BTreeMap<String, Option<i64>>,
    steps: &mut usize,
    bad_spans: &mut Vec<Span>,
    on_expr: &mut F,
) where
    F: FnMut(&Expr, &BTreeMap<String, Option<i64>>, &[ExpandedDataVal], &mut usize, &mut Vec<Span>),
{
    if *steps >= MAX_DATA_WALK_STEPS {
        return;
    }
    *steps += 1;
    match target {
        DataTarget::ImpliedDo {
            items,
            var,
            start,
            end,
            step,
        } => {
            let env = ConstEnv {
                constants,
                loop_vars: Some(loop_vars),
                var_types,
                derived_map,
                implicit,
                proc_scope,
                types,
                kinds,
                const_errors: None,
                step_budget: None,
                require_const: false,
            };
            let Some(lo) = eval_const_expr(start, &env).and_then(|v| v.as_i64()) else {
                push_unique_bad_span(bad_spans, start.span);
                return;
            };
            let Some(hi) = eval_const_expr(end, &env).and_then(|v| v.as_i64()) else {
                push_unique_bad_span(bad_spans, end.span);
                return;
            };
            let st = match step {
                Some(se) => {
                    let Some(v) = eval_const_expr(se, &env).and_then(|v| v.as_i64()) else {
                        push_unique_bad_span(bad_spans, se.span);
                        return;
                    };
                    if v == 0 {
                        push_unique_bad_span(bad_spans, se.span);
                        return;
                    }
                    v
                }
                None => 1,
            };
            let Some(trips) = const_eval::triplet_count(lo, hi, st) else {
                push_unique_bad_span(bad_spans, end.span);
                return;
            };
            let prev_var = loop_vars.get(var).copied();
            let mut cur = lo;
            for _ in 0..trips.min(MAX_DATA_WALK_STEPS as i64) {
                if *steps >= MAX_DATA_WALK_STEPS {
                    break;
                }
                *steps += 1;
                loop_vars.insert(var.clone(), Some(cur));
                for it in items {
                    walk_data_target_inner(
                        it,
                        vals,
                        val_idx,
                        constants,
                        var_types,
                        derived_map,
                        implicit,
                        proc_scope,
                        types,
                        kinds,
                        loop_vars,
                        steps,
                        bad_spans,
                        on_expr,
                    );
                }
                cur = cur.wrapping_add(st);
            }
            if let Some(pv) = prev_var {
                loop_vars.insert(var.clone(), pv);
            } else {
                loop_vars.remove(var);
            }
        }
        DataTarget::Expr(e) => {
            on_expr(e, loop_vars, vals, val_idx, bad_spans);
        }
    }
}

/// Apply one `DATA` target (scalar, array, element, substring, or implied-DO) using caller-supplied
/// variable resolution and element-write callbacks.
fn resolve_data_designator<S, K, R>(
    state: &mut S,
    expr: &Expr,
    env: &ConstEnv<'_>,
    resolve_var: &mut R,
) -> Option<(K, usize, FType, Option<usize>, bool)>
where
    K: Copy,
    R: FnMut(&mut S, &str, Span) -> Option<(K, FType, bool)>,
{
    match &expr.kind {
        ExprKind::Var(name) => {
            let (key, ty, is_ptr) = resolve_var(state, name, expr.span)?;
            Some((key, 0, ty, None, is_ptr))
        }
        ExprKind::Member { base, field } => {
            let (key, boff, bty, prev_w, is_ptr) =
                resolve_data_designator(state, base, env, resolve_var)?;
            if is_ptr || prev_w.is_some() || !bty.is_scalar() {
                return None;
            }
            let BaseType::Derived(did) = bty.base else {
                return None;
            };
            let f = env
                .types
                .get_derived(did)
                .fields
                .iter()
                .find(|f| f.name == *field)?;
            if f.is_allocatable || f.is_pointer {
                return None;
            }
            let off = boff.checked_add(f.offset as usize)?;
            Some((key, off, f.ty.clone(), None, false))
        }
        ExprKind::CallOrIndex { base, args } => {
            let (key, boff, bty, prev_w, is_ptr) =
                resolve_data_designator(state, base, env, resolve_var)?;
            if is_ptr || prev_w.is_some() {
                return None;
            }
            if let Some((sub_off, w)) = const_char_substring_range(&bty, args, env) {
                let off = boff.checked_add(sub_off)?;
                Some((key, off, FType::scalar(bty.base), Some(w), false))
            } else if let Some(elem_off) = const_array_byte_offset(&bty, args, env, env.types) {
                let off = boff.checked_add(usize::try_from(elem_off).ok()?)?;
                Some((key, off, FType::scalar(bty.base), None, false))
            } else {
                None
            }
        }
        ExprKind::Substring { base, start, end } => {
            let (key, boff, bty, prev_w, is_ptr) =
                resolve_data_designator(state, base, env, resolve_var)?;
            if is_ptr || prev_w.is_some() {
                return None;
            }
            let tri = [CallArg::Triplet {
                start: start.clone(),
                end: end.clone(),
                stride: None,
            }];
            let (sub_off, w) = const_char_substring_range(&bty, &tri, env)?;
            let off = boff.checked_add(sub_off)?;
            Some((key, off, FType::scalar(bty.base), Some(w), false))
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_data_target_with<S, K, R, W>(
    state: &mut S,
    target: &DataTarget,
    vals: &[ExpandedDataVal],
    val_idx: &mut usize,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    implicit: Option<&BTreeMap<u8, BaseType>>,
    proc_scope: ConstProcScope<'_>,
    types: &TypeTable,
    kinds: Kinds,
    mut resolve_var: R,
    mut write_elem: W,
) -> Vec<Span>
where
    K: Copy,
    R: FnMut(&mut S, &str, Span) -> Option<(K, FType, bool)>,
    W: FnMut(&mut S, K, usize, BaseType, Option<usize>, &ExpandedDataVal),
{
    let mut steps = 0usize;
    let mut loop_vars = BTreeMap::new();
    let mut bad_spans = Vec::new();
    walk_data_target_inner(
        target,
        vals,
        val_idx,
        constants,
        var_types,
        derived_map,
        implicit,
        proc_scope,
        types,
        kinds,
        &mut loop_vars,
        &mut steps,
        &mut bad_spans,
        &mut |expr, lv, vals, vi, bad_spans| {
            let env = ConstEnv {
                constants,
                loop_vars: Some(lv),
                var_types,
                derived_map,
                implicit,
                proc_scope,
                types,
                kinds,
                const_errors: None,
                step_budget: None,
                require_const: false,
            };
            let mut var_rejected = false;
            let Some((key, base_off, target_ty, width_override, is_ptr)) =
                resolve_data_designator(state, expr, &env, &mut |st, n, sp| {
                    let res = resolve_var(st, n, sp);
                    if res.is_none() {
                        var_rejected = true;
                    }
                    res
                })
            else {
                if !var_rejected {
                    push_unique_bad_span(bad_spans, expr.span);
                }
                return;
            };
            let elem_base = target_ty.base;
            if is_ptr || width_override.is_some() || target_ty.is_scalar() {
                if let Some(cv) = vals.get(*vi) {
                    write_elem(state, key, base_off, elem_base, width_override, cv);
                    *vi += 1;
                }
            } else {
                let esz = types.base_size_of(elem_base) as usize;
                let count = target_ty
                    .array
                    .as_ref()
                    .and_then(ArrayType::const_len)
                    .unwrap_or(1);
                let take = count.min(vals.len().saturating_sub(*vi));
                for i in 0..take {
                    let Some(elem_off) = i.checked_mul(esz) else {
                        break;
                    };
                    let Some(off) = base_off.checked_add(elem_off) else {
                        break;
                    };
                    write_elem(state, key, off, elem_base, None, &vals[*vi]);
                    *vi += 1;
                }
            }
        },
    );
    bad_spans
}

pub(crate) fn write_const_to_common_in(
    commons: &mut [HirCommonBlock],
    types: &TypeTable,
    cid: CommonId,
    byte_off: usize,
    val: &ConstVal,
    mode: StaticWriteMode<'_>,
) {
    let cb = &mut commons[cid.0 as usize];
    if cb.size > MAX_STATIC_OBJECT_BYTES {
        return;
    }
    let total = cb.size.max(1) as usize;
    let buf = cb.init_bytes.get_or_insert_with(|| alloc::vec![0u8; total]);
    if buf.len() < total {
        buf.resize(total, 0);
    }
    write_const_mode_bytes(types, buf, byte_off, val, mode);
}

pub(crate) fn write_const_to_global_in(
    globals: &mut [HirGlobal],
    commons: &mut [HirCommonBlock],
    types: &TypeTable,
    gid: GlobalId,
    byte_off: usize,
    val: &ConstVal,
    mode: StaticWriteMode<'_>,
) {
    let g = &globals[gid.0 as usize];
    if let Some((cid, alias_off)) = g.common_alias {
        write_const_to_common_in(
            commons,
            types,
            cid,
            (alias_off as usize).saturating_add(byte_off),
            val,
            mode,
        );
        return;
    }
    let g_ty = g.ty.clone();
    let g_ap = g.is_allocatable || g.is_pointer;
    let total_u64 = types.storage_size_of(&g_ty, g_ap).max(1);
    if total_u64 > MAX_STATIC_OBJECT_BYTES {
        return;
    }
    let total = total_u64 as usize;
    let fill = if !g_ap && g_ty.base.is_character() {
        b' '
    } else {
        0u8
    };
    let is_whole = matches!(mode, StaticWriteMode::Whole(_));
    let default_init = if g.init_bytes.is_none() && !g_ap && !is_whole {
        default_const_for_type(&g_ty, types)
    } else {
        None
    };
    let g = &mut globals[gid.0 as usize];
    let buf = g.init_bytes.get_or_insert_with(|| {
        let mut b = alloc::vec![fill; total];
        if let Some(def_cv) = default_init {
            write_const_to_bytes(&def_cv, &g_ty, types, &mut b);
        }
        b
    });
    if buf.len() < total {
        buf.resize(total, fill);
    }
    if g_ap && matches!(val, ConstVal::Null) {
        buf.fill(0);
        return;
    }
    write_const_mode_bytes(types, buf, byte_off, val, mode);
}

pub(crate) fn validate_data_scalar_val(
    edv: &ExpandedDataVal,
    elem_base: BaseType,
    types: &TypeTable,
    name: &str,
    span: Span,
    errors: &mut Vec<FortranError>,
    reported_val_err: &mut bool,
) -> bool {
    if edv.is_null_call {
        if !*reported_val_err {
            *reported_val_err = true;
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("NULL() can only initialize a POINTER in DATA for `{name}`"),
            ));
        }
        return false;
    }
    // A BOZ value initializes an INTEGER as by INT (F2018 8.6.7).
    if edv.is_boz && !elem_base.is_integer() {
        if !*reported_val_err {
            *reported_val_err = true;
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("a BOZ literal constant in DATA cannot initialize non-INTEGER `{name}`"),
            ));
        }
        return false;
    }
    if matches!(edv.val, ConstVal::Array { .. })
        || !const_base_assignable(edv.val.base_type(), elem_base, types)
    {
        if !*reported_val_err {
            *reported_val_err = true;
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("incompatible DATA initializer value for `{name}`"),
            ));
        }
        return false;
    }
    true
}

pub(crate) fn const_init_bytes_for_type(
    cv: &ConstVal,
    ty: &FType,
    is_desc_or_ptr: bool,
    types: &TypeTable,
) -> Option<Vec<u8>> {
    let sz = types.storage_size_of(ty, is_desc_or_ptr).max(1);
    if sz > MAX_STATIC_OBJECT_BYTES {
        return None;
    }
    let mut buf = alloc::vec![0u8; sz as usize];
    write_const_to_bytes(cv, ty, types, &mut buf);
    Some(buf)
}

pub(crate) fn default_init_bytes_for_type(ty: &FType, types: &TypeTable) -> Option<Vec<u8>> {
    let def_cv = default_const_for_type(ty, types)?;
    const_init_bytes_for_type(&def_cv, ty, false, types)
}

pub(crate) fn init_bytes_or_default(
    explicit: Option<&ConstVal>,
    ty: &FType,
    is_ap: bool,
    types: &TypeTable,
) -> Option<Vec<u8>> {
    if let Some(cv) = explicit {
        const_init_bytes_for_type(cv, ty, is_ap, types)
    } else if !is_ap {
        default_init_bytes_for_type(ty, types)
    } else {
        None
    }
}

pub(crate) fn zero_const_for_type(ty: &FType, types: &TypeTable) -> ConstVal {
    let mut budget = MAX_CONST_BYTES;
    let mut visiting = BTreeSet::new();
    try_zero_const_for_type_inner(ty, types, 0, &mut visiting, &mut budget, false)
        .unwrap_or(ConstVal::Null)
}

fn has_any_default(base: BaseType, types: &TypeTable) -> bool {
    let BaseType::Derived(start) = base else {
        return false;
    };
    let mut seen: BTreeSet<DerivedId> = BTreeSet::new();
    let mut stack: Vec<DerivedId> = alloc::vec![start];
    while let Some(cur) = stack.pop() {
        if !seen.insert(cur) {
            continue;
        }
        let Some(dt) = types.try_get_derived(cur) else {
            continue;
        };
        for f in &dt.fields {
            if f.default_init.is_some() {
                return true;
            }
            if !f.is_allocatable
                && !f.is_pointer
                && let BaseType::Derived(sub) = f.ty.base
            {
                stack.push(sub);
            }
        }
    }
    false
}

fn try_zero_const_for_type_inner(
    ty: &FType,
    types: &TypeTable,
    depth: usize,
    visiting: &mut BTreeSet<DerivedId>,
    budget: &mut usize,
    expand_full: bool,
) -> Option<ConstVal> {
    if depth > 64 || *budget < 24 {
        return None;
    }
    *budget -= 24;
    let scalar = match ty.base {
        BaseType::Integer(k) => ConstVal::Int(0, k),
        BaseType::Real(k) => ConstVal::Real(0.0, k),
        BaseType::Complex(k) => ConstVal::Complex(0.0, 0.0, k),
        BaseType::Logical(k) => ConstVal::Logical(false, k),
        BaseType::Character(CharLen::Const(n)) if expand_full => {
            if n > MAX_CONST_CHAR_LEN || n > *budget {
                return None;
            }
            *budget -= n;
            ConstVal::Char(alloc::vec![b' '; n])
        }
        BaseType::Character(_) => ConstVal::Char(Vec::new()),
        BaseType::Derived(did) => {
            if !visiting.insert(did) {
                return None;
            }
            let res = if let Some(dt) = types.try_get_derived(did) {
                let mut fields = Vec::with_capacity(dt.fields.len());
                for f in &dt.fields {
                    if f.is_allocatable || f.is_pointer {
                        fields.push(ConstVal::Null);
                    } else if let Some(def) = &f.default_init {
                        let fv = if expand_full {
                            let Ok(v) = try_coerce_const_val(def.clone(), &f.ty, types) else {
                                visiting.remove(&did);
                                return None;
                            };
                            v
                        } else {
                            def.clone()
                        };
                        let cost = const_val_mem_cost(&fv);
                        if cost > *budget {
                            visiting.remove(&did);
                            return None;
                        }
                        *budget -= cost;
                        fields.push(fv);
                    } else if !expand_full
                        && matches!(f.ty.base, BaseType::Derived(_))
                        && !has_any_default(f.ty.base, types)
                    {
                        // Default-free nested struct: Null zero-fills its storage in O(1).
                        fields.push(ConstVal::Null);
                    } else {
                        let Some(fv) = try_zero_const_for_type_inner(
                            &f.ty,
                            types,
                            depth + 1,
                            visiting,
                            budget,
                            expand_full,
                        ) else {
                            visiting.remove(&did);
                            return None;
                        };
                        fields.push(fv);
                    }
                }
                ConstVal::Struct { id: did, fields }
            } else {
                ConstVal::Int(0, 4)
            };
            visiting.remove(&did);
            res
        }
        BaseType::Procedure | BaseType::CPtr | BaseType::Void => ConstVal::Null,
    };
    if expand_full && ty.is_array() {
        let arr = ty.array.as_ref()?;
        let n = arr.const_len()?;
        if n > MAX_CONST_ARRAY_LEN {
            return None;
        }
        let extra = n
            .saturating_sub(1)
            .saturating_mul(const_val_mem_cost(&scalar));
        if extra > *budget {
            return None;
        }
        *budget -= extra;
        return try_coerce_const_val(scalar, ty, types).ok();
    }
    Some(scalar)
}

/// Build a scalar default initializer [`ConstVal`] for `ty.base` if any derived component
/// has a `default_init` (callers broadcast it across array elements when `ty` is an array).
pub(crate) fn default_const_for_type(ty: &FType, types: &TypeTable) -> Option<ConstVal> {
    if !has_any_default(ty.base, types) {
        return None;
    }
    let scalar_ty = FType::scalar(ty.base);
    if types.storage_size_of(&scalar_ty, false) > MAX_STATIC_OBJECT_BYTES {
        return None;
    }
    let mut budget = MAX_CONST_BYTES;
    let mut visiting = BTreeSet::new();
    try_zero_const_for_type_inner(&scalar_ty, types, 0, &mut visiting, &mut budget, false)
}

/// Build a fully expanded default [`ConstVal`] for constant structure constructors,
/// preserving nested `CHARACTER` widths and array-component shapes.
pub(crate) fn expanded_default_const_for_type(ty: &FType, types: &TypeTable) -> Option<ConstVal> {
    if !has_any_default(ty.base, types) {
        return None;
    }
    if types.storage_size_of(ty, false) > MAX_STATIC_OBJECT_BYTES {
        return None;
    }
    if let Some(arr) = &ty.array
        && arr.const_len().is_none_or(|n| n > MAX_CONST_ARRAY_LEN)
    {
        return None;
    }
    let mut budget = MAX_CONST_BYTES;
    let mut visiting = BTreeSet::new();
    try_zero_const_for_type_inner(ty, types, 0, &mut visiting, &mut budget, true)
}

pub(crate) fn eval_data_vals_const(vals: &[DataVal], env: &ConstEnv<'_>) -> Option<ConstVal> {
    let flat = expand_data_vals_strict(vals, env)?;
    if flat.is_empty() {
        return None;
    }
    if flat.len() == 1 {
        return Some(flat[0].clone());
    }
    let elem_base = flat[0].base_type();
    let n = flat.len() as i64;
    Some(ConstVal::Array {
        elem_base,
        dims: alloc::vec![(1, n)],
        elems: flat,
    })
}

pub(crate) fn coerce_data_vals_init(
    vals: &[DataVal],
    ftype: &FType,
    env: &ConstEnv<'_>,
) -> Option<ConstVal> {
    let mut flat = expand_data_vals_strict(vals, env)?;
    if let Some(arr) = &ftype.array {
        let dims: Vec<(i64, i64)> = if let Some(expected_len) = arr.const_len() {
            if flat.len() != expected_len {
                return None;
            }
            let mut ds = Vec::with_capacity(arr.dims.len());
            for d in &arr.dims {
                let StaticDim::Const { lower, upper } = *d else {
                    return None;
                };
                ds.push((lower, upper));
            }
            ds
        } else {
            if flat.is_empty() {
                return None;
            }
            alloc::vec![(1, flat.len() as i64)]
        };
        if let BaseType::Character(CharLen::Const(w)) = ftype.base
            && (w > MAX_CONST_CHAR_LEN
                || flat.len().saturating_mul(w.saturating_add(24)) > MAX_CONST_BYTES)
        {
            return None;
        }
        let mut coerced = Vec::with_capacity(flat.len());
        let mut max_char_len = 0usize;
        for el in flat {
            let c = match ftype.base {
                BaseType::Character(CharLen::Const(w)) => {
                    let ConstVal::Char(mut b) = el else {
                        return None;
                    };
                    b.resize(w, b' ');
                    ConstVal::Char(b)
                }
                BaseType::Character(_) => {
                    let ConstVal::Char(b) = el else {
                        return None;
                    };
                    max_char_len = max_char_len.max(b.len());
                    ConstVal::Char(b)
                }
                _ => try_coerce_scalar_const(el, ftype.base, Some(env.types)).ok()?,
            };
            coerced.push(c);
        }
        let elem_base = if matches!(ftype.base, BaseType::Character(cl) if !matches!(cl, CharLen::Const(_)))
        {
            BaseType::Character(CharLen::Const(max_char_len))
        } else {
            ftype.base
        };
        Some(ConstVal::Array {
            elem_base,
            dims,
            elems: coerced,
        })
    } else {
        if flat.len() != 1 {
            return None;
        }
        coerce_compact_entity_init(flat.pop()?, ftype, env.types)
    }
}

const MAX_DATA_VALS: usize = 1_000_000;

fn expand_data_vals_inner(
    vals: &[DataVal],
    env: &ConstEnv<'_>,
    allow_null_call: bool,
    mut errors: Option<&mut Vec<FortranError>>,
) -> Option<Vec<ExpandedDataVal>> {
    let mut out = Vec::new();
    let mut total_bytes = 0usize;
    for dv in vals {
        let count = match &dv.repeat {
            Some(re) => {
                let Some(r) = eval_const_expr(re, env).and_then(|v| v.as_i64()) else {
                    if let Some(errs) = errors.as_deref_mut() {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            re.span,
                            String::from("DATA repeat count must be a constant integer"),
                        ));
                        continue;
                    }
                    return None;
                };
                if r < 0 {
                    if let Some(errs) = errors.as_deref_mut() {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            re.span,
                            String::from("DATA repeat count cannot be negative"),
                        ));
                        continue;
                    }
                    return None;
                }
                let Ok(u) = usize::try_from(r) else {
                    if let Some(errs) = errors.as_deref_mut() {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            re.span,
                            String::from("DATA repeat count exceeds supported limit"),
                        ));
                        continue;
                    }
                    return None;
                };
                u
            }
            None => 1,
        };
        let is_null_call = allow_null_call && is_null_ast_expr(&dv.value, env);
        let boz = boz_arg(&dv.value).filter(|_| allow_null_call);
        let cv = if is_null_call {
            ConstVal::Null
        } else if let Some(bits) = boz {
            ConstVal::Int(bits as i64, 8)
        } else if let Some(v) = eval_const_expr(&dv.value, env) {
            v
        } else {
            if let Some(errs) = errors.as_deref_mut() {
                errs.push(FortranError::new(
                    Phase::Sema,
                    dv.value.span,
                    String::from("DATA value must be a constant expression"),
                ));
                continue;
            }
            return None;
        };
        let elem_cost = const_val_mem_cost(&cv).max(1);
        if count > MAX_DATA_VALS.saturating_sub(out.len())
            || count > MAX_CONST_BYTES.saturating_sub(total_bytes) / elem_cost
        {
            if let Some(errs) = errors.as_deref_mut() {
                errs.push(FortranError::new(
                    Phase::Sema,
                    dv.value.span,
                    String::from("DATA value list exceeds supported size limit"),
                ));
                break;
            }
            return None;
        }
        total_bytes = total_bytes.saturating_add(count.saturating_mul(elem_cost));
        for _ in 0..count {
            out.push(ExpandedDataVal {
                val: cv.clone(),
                is_null_call,
                is_boz: boz.is_some(),
            });
        }
    }
    Some(out)
}

fn expand_data_vals_strict(vals: &[DataVal], env: &ConstEnv<'_>) -> Option<Vec<ConstVal>> {
    Some(
        expand_data_vals_inner(vals, env, false, None)?
            .into_iter()
            .map(|e| e.val)
            .collect(),
    )
}

pub(crate) fn expand_data_vals(
    vals: &[DataVal],
    env: &ConstEnv<'_>,
    errors: &mut Vec<FortranError>,
) -> Vec<ExpandedDataVal> {
    expand_data_vals_inner(vals, env, true, Some(errors)).unwrap_or_default()
}

pub(crate) fn resolve_param_const(ftype: &mut FType, init_val: &ConstVal) {
    if matches!(ftype.base, BaseType::Character(CharLen::Assumed)) {
        match init_val {
            ConstVal::Char(s) => {
                ftype.base = BaseType::Character(CharLen::Const(s.len()));
            }
            ConstVal::Array {
                elem_base: BaseType::Character(CharLen::Const(n)),
                ..
            } => {
                ftype.base = BaseType::Character(CharLen::Const(*n));
            }
            _ => {}
        }
    }
    if let ConstVal::Array { dims: val_dims, .. } = init_val
        && let Some(arr) = &mut ftype.array
        && arr.dims.len() == val_dims.len()
        && arr
            .dims
            .iter()
            .any(|d| matches!(d, StaticDim::AssumedSize { .. }))
    {
        for (sd, &(vlo, vhi)) in arr.dims.iter_mut().zip(val_dims.iter()) {
            if let StaticDim::AssumedSize { lower_const } = sd {
                let lo = lower_const.unwrap_or(1);
                let ext = (i128::from(vhi) - i128::from(vlo) + 1).max(0);
                let upper = (i128::from(lo) + ext - 1)
                    .clamp(i128::from(i64::MIN), i128::from(i64::MAX))
                    as i64;
                *sd = StaticDim::Const { lower: lo, upper };
            }
        }
        if arr
            .dims
            .iter()
            .all(|d| matches!(d, StaticDim::Const { .. }))
        {
            arr.kind = ArrayKind::Explicit;
        }
    }
}

/// Runtime byte storage footprint of a `ConstVal` (for `MAX_STATIC_OBJECT_BYTES` enforcement).
pub(crate) fn const_val_storage_bytes(cv: &ConstVal, types: &TypeTable) -> u64 {
    match cv {
        ConstVal::Int(_, k) | ConstVal::Real(_, k) | ConstVal::Logical(_, k) => {
            u64::from((*k).max(1))
        }
        ConstVal::Complex(_, _, k) => u64::from((*k).max(1)) * 2,
        ConstVal::Char(b) => b.len() as u64,
        ConstVal::Null => 8,
        ConstVal::Struct { id, .. } => types.get_derived(*id).size.max(1),
        ConstVal::Array {
            elem_base,
            dims,
            elems,
        } => {
            let elem_sz = match elem_base {
                BaseType::Character(CharLen::Const(n)) => (*n as u64).max(1),
                BaseType::Character(_) => elems
                    .iter()
                    .map(|e| match e {
                        ConstVal::Char(b) => b.len() as u64,
                        _ => 1,
                    })
                    .max()
                    .unwrap_or(1)
                    .max(1),
                other => types.base_size_of(*other).max(1),
            };
            let mut total: u64 = 1;
            for &(lo, hi) in dims {
                let ext =
                    (i128::from(hi) - i128::from(lo) + 1).clamp(0, i128::from(u64::MAX)) as u64;
                total = total.saturating_mul(ext);
            }
            let count = total.max(elems.len() as u64);
            count.saturating_mul(elem_sz)
        }
    }
}

/// Handle an F77 `PARAMETER (name = expr)` declaration, deferring coercion when a later
/// `TypeDecl` in the same scope specifies the constant's type.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_f77_param(
    name: &str,
    span: Span,
    raw_val: Option<ConstVal>,
    existing_ty: Option<&mut FType>,
    has_later_typedecl: bool,
    implicit_bt: Option<BaseType>,
    pending: &mut BTreeMap<String, (ConstVal, Span)>,
    types: &TypeTable,
    errors: &mut Vec<FortranError>,
) -> Option<ConstVal> {
    if existing_ty.is_none() && has_later_typedecl {
        let Some(cv) = raw_val else {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("PARAMETER `{name}` initializer is not a constant expression"),
            ));
            return None;
        };
        if const_val_storage_bytes(&cv, types) > MAX_STATIC_OBJECT_BYTES {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("PARAMETER `{name}` size exceeds limit"),
            ));
            return None;
        }
        pending.insert(String::from(name), (cv.clone(), span));
        return Some(cv);
    }
    finalize_parameter_const(name, span, raw_val, existing_ty, implicit_bt, types, errors)
}

/// Re-coerce a previously recorded F77 `PARAMETER` once its `TypeDecl` is processed.
pub(crate) fn finalize_pending_f77_param(
    name: &str,
    ftype: &mut FType,
    pending: &mut BTreeMap<String, (ConstVal, Span)>,
    types: &TypeTable,
    errors: &mut Vec<FortranError>,
) -> Option<ConstVal> {
    let (raw_cv, pspan) = pending.remove(name)?;
    finalize_parameter_const(name, pspan, Some(raw_cv), Some(ftype), None, types, errors)
}

pub(crate) fn finalize_parameter_const(
    name: &str,
    span: Span,
    raw_val: Option<ConstVal>,
    explicit_ty: Option<&mut FType>,
    implicit_bt: Option<BaseType>,
    types: &TypeTable,
    errors: &mut Vec<FortranError>,
) -> Option<ConstVal> {
    let Some(cv) = raw_val else {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PARAMETER `{name}` initializer is not a constant expression"),
        ));
        return None;
    };
    if const_val_storage_bytes(&cv, types) > MAX_STATIC_OBJECT_BYTES {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PARAMETER `{name}` size exceeds limit"),
        ));
        return None;
    }
    let push_coerce_err = |errors: &mut Vec<FortranError>, err: CoerceConstErr| {
        let msg = match err {
            CoerceConstErr::SizeLimit => format!("PARAMETER `{name}` size exceeds limit"),
            CoerceConstErr::TypeMismatch => {
                format!("PARAMETER `{name}` initializer type is incompatible with declared type")
            }
        };
        errors.push(FortranError::new(Phase::Sema, span, msg));
    };
    if let Some(eff_ty) = explicit_ty {
        resolve_param_const(eff_ty, &cv);
        if types.storage_size_of(eff_ty, false) > MAX_STATIC_OBJECT_BYTES {
            push_coerce_err(errors, CoerceConstErr::SizeLimit);
            return None;
        }
        match try_coerce_const_val(cv, eff_ty, types) {
            Ok(coerced) => Some(coerced),
            Err(e) => {
                push_coerce_err(errors, e);
                None
            }
        }
    } else if let Some(bt) = implicit_bt {
        let mut target = FType::scalar(bt);
        resolve_param_const(&mut target, &cv);
        if types.storage_size_of(&target, false) > MAX_STATIC_OBJECT_BYTES {
            push_coerce_err(errors, CoerceConstErr::SizeLimit);
            return None;
        }
        match try_coerce_const_val(cv, &target, types) {
            Ok(coerced) => Some(coerced),
            Err(e) => {
                push_coerce_err(errors, e);
                None
            }
        }
    } else {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("undeclared PARAMETER `{name}` (IMPLICIT NONE is active)"),
        ));
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoerceConstErr {
    TypeMismatch,
    SizeLimit,
}

pub(crate) fn const_base_assignable(src: BaseType, dst: BaseType, types: &TypeTable) -> bool {
    base_assignable_with(src, dst, |id| types.try_get_derived(id))
}

pub(crate) fn try_coerce_const_val(
    val: ConstVal,
    target: &FType,
    types: &TypeTable,
) -> Result<ConstVal, CoerceConstErr> {
    if matches!(target.base, BaseType::Character(CharLen::Const(w)) if w > MAX_CONST_CHAR_LEN) {
        return Err(CoerceConstErr::SizeLimit);
    }
    if target.array.is_some() {
        if let ConstVal::Array {
            elem_base,
            dims,
            elems,
        } = val
        {
            if !const_base_assignable(elem_base, target.base, types) {
                return Err(CoerceConstErr::TypeMismatch);
            }
            let eff_base = if let BaseType::Character(cl) = target.base
                && !matches!(cl, CharLen::Const(_))
            {
                let max_w = elems
                    .iter()
                    .filter_map(|e| match e {
                        ConstVal::Char(b) => Some(b.len()),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(0);
                if max_w > MAX_CONST_CHAR_LEN
                    || elems.len().saturating_mul(max_w.saturating_add(24)) > MAX_CONST_BYTES
                {
                    return Err(CoerceConstErr::SizeLimit);
                }
                BaseType::Character(CharLen::Const(max_w))
            } else {
                target.base
            };
            if let BaseType::Character(CharLen::Const(w)) = eff_base
                && elems.len().saturating_mul(w.saturating_add(24)) > MAX_CONST_BYTES
            {
                return Err(CoerceConstErr::SizeLimit);
            }
            let mut coerced = Vec::with_capacity(elems.len());
            let mut bytes = 24usize;
            for e in elems {
                let ce = try_coerce_scalar_const(e, eff_base, Some(types))?;
                bytes = bytes.saturating_add(const_val_mem_cost(&ce));
                if bytes > MAX_CONST_BYTES {
                    return Err(CoerceConstErr::SizeLimit);
                }
                coerced.push(ce);
            }
            let Some(arr) = &target.array else {
                return Err(CoerceConstErr::TypeMismatch);
            };
            let mut eff_dims = Vec::with_capacity(arr.dims.len());
            for sd in &arr.dims {
                let StaticDim::Const { lower, upper } = sd else {
                    return Err(CoerceConstErr::TypeMismatch);
                };
                eff_dims.push((*lower, *upper));
            }
            if eff_dims.len() != dims.len()
                || eff_dims
                    .iter()
                    .zip(dims.iter())
                    .any(|(&(tlo, thi), &(vlo, vhi))| {
                        const_eval::dim_extent(tlo, thi) != const_eval::dim_extent(vlo, vhi)
                    })
            {
                return Err(CoerceConstErr::TypeMismatch);
            }
            let Some(n) = arr.const_len() else {
                return Err(CoerceConstErr::SizeLimit);
            };
            if n > MAX_CONST_ARRAY_LEN {
                return Err(CoerceConstErr::SizeLimit);
            }
            if n != coerced.len() {
                return Err(CoerceConstErr::TypeMismatch);
            }
            return Ok(ConstVal::Array {
                elem_base: eff_base,
                dims: eff_dims,
                elems: coerced,
            });
        }
        // Scalar broadcast into constant array.
        if let Some(arr) = &target.array {
            if let Some(n) = arr.const_len() {
                if n > MAX_CONST_ARRAY_LEN {
                    return Err(CoerceConstErr::SizeLimit);
                }
                let elem = try_coerce_scalar_const(val, target.base, Some(types))?;
                let eff_base = if matches!(
                    target.base,
                    BaseType::Character(cl) if !matches!(cl, CharLen::Const(_))
                ) {
                    elem.base_type()
                } else {
                    target.base
                };
                if n.saturating_mul(const_val_mem_cost(&elem)) > MAX_CONST_BYTES {
                    return Err(CoerceConstErr::SizeLimit);
                }
                let dims: Vec<(i64, i64)> = arr
                    .dims
                    .iter()
                    .filter_map(|sd| match sd {
                        StaticDim::Const { lower, upper } => Some((*lower, *upper)),
                        _ => None,
                    })
                    .collect();
                return Ok(ConstVal::Array {
                    elem_base: eff_base,
                    dims,
                    elems: alloc::vec![elem; n],
                });
            }
            if arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Const { .. }))
            {
                return Err(CoerceConstErr::SizeLimit);
            }
        }
        return Err(CoerceConstErr::TypeMismatch);
    }
    if matches!(val, ConstVal::Array { .. }) {
        return Err(CoerceConstErr::TypeMismatch);
    }
    try_coerce_scalar_const(val, target.base, Some(types))
}

/// Coerce a flat `DataVals` constant initializer into a target variable type, reshaping
/// a 1D element sequence into multi-dimensional `StaticDim::Const` bounds when total
/// element counts match (ISO F90 5.2.9 column-major sequence initialization).
pub(crate) fn coerce_datavals_const(val: ConstVal, target: &FType, types: &TypeTable) -> ConstVal {
    let reshaped = match (val, &target.array) {
        (
            ConstVal::Array {
                elem_base,
                dims,
                elems,
            },
            Some(arr),
        ) if dims.len() == 1
            && arr.const_len().is_some_and(|n| n == elems.len())
            && arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Const { .. })) =>
        {
            let target_dims = arr
                .dims
                .iter()
                .filter_map(|d| match d {
                    StaticDim::Const { lower, upper } => Some((*lower, *upper)),
                    _ => None,
                })
                .collect();
            ConstVal::Array {
                elem_base,
                dims: target_dims,
                elems,
            }
        }
        (v, _) => v,
    };
    try_coerce_const_val(reshaped.clone(), target, types).unwrap_or(reshaped)
}

pub(crate) fn try_coerce_scalar_const(
    val: ConstVal,
    target: BaseType,
    types: Option<&TypeTable>,
) -> Result<ConstVal, CoerceConstErr> {
    match target {
        BaseType::Integer(k) => match val {
            ConstVal::Int(n, _) => Ok(ConstVal::Int(const_eval::trunc_int_kind(n, k), k)),
            ConstVal::Real(x, _) | ConstVal::Complex(x, _, _) => {
                Ok(ConstVal::Int(const_eval::trunc_int_kind(x as i64, k), k))
            }
            _ => Err(CoerceConstErr::TypeMismatch),
        },
        BaseType::Real(k) => {
            let x = match val {
                ConstVal::Real(r, _) | ConstVal::Complex(r, _, _) => r,
                ConstVal::Int(n, _) => arith::real_of_int(n, k),
                _ => return Err(CoerceConstErr::TypeMismatch),
            };
            Ok(ConstVal::Real(const_eval::round_real_kind(x, k), k))
        }
        BaseType::Complex(k) => {
            let (r, i) = match val {
                ConstVal::Complex(r, i, _) => (r, i),
                ConstVal::Real(r, _) => (r, 0.0),
                ConstVal::Int(n, _) => (arith::real_of_int(n, k), 0.0),
                _ => return Err(CoerceConstErr::TypeMismatch),
            };
            Ok(ConstVal::Complex(
                const_eval::round_real_kind(r, k),
                const_eval::round_real_kind(i, k),
                k,
            ))
        }
        BaseType::Logical(k) => match val {
            ConstVal::Logical(b, _) => Ok(ConstVal::Logical(b, k)),
            _ => Err(CoerceConstErr::TypeMismatch),
        },
        BaseType::Character(CharLen::Const(len)) => {
            if len > MAX_CONST_CHAR_LEN {
                return Err(CoerceConstErr::SizeLimit);
            }
            if let ConstVal::Char(mut bytes) = val {
                if bytes.len() > len {
                    bytes.truncate(len);
                } else {
                    bytes.resize(len, b' ');
                }
                Ok(ConstVal::Char(bytes))
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::Character(_) => {
            if let ConstVal::Char(bytes) = val {
                if bytes.len() > MAX_CONST_CHAR_LEN {
                    return Err(CoerceConstErr::SizeLimit);
                }
                Ok(ConstVal::Char(bytes))
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::Derived(tid) => {
            if let ConstVal::Struct { id, fields } = val
                && (id == tid || types.is_some_and(|tt| tt.derived_types_compatible(id, tid)))
            {
                Ok(ConstVal::Struct { id: tid, fields })
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::CPtr | BaseType::Procedure => {
            if matches!(val, ConstVal::Null) {
                Ok(ConstVal::Null)
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::Void => Err(CoerceConstErr::TypeMismatch),
    }
}
