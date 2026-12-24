//! Structural validation and derived-type dependency closure for `.mod` files.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::super::ast::{DimSpec, IntentKind, SubprogramKind};
use super::super::sema::{ModuleInterface, ModuleProcSig};
use super::super::types::*;
use super::codec::MAX_CONST_DEPTH;

pub(crate) fn collect_const_derived_ids(cv: &ConstVal, ids: &mut BTreeSet<DerivedId>) {
    match cv {
        ConstVal::Struct { id, fields } => {
            ids.insert(*id);
            for f in fields {
                collect_const_derived_ids(f, ids);
            }
        }
        ConstVal::Array {
            elem_base, elems, ..
        } => {
            if let BaseType::Derived(id) = elem_base {
                ids.insert(*id);
            }
            for e in elems {
                collect_const_derived_ids(e, ids);
            }
        }
        _ => {}
    }
}

fn mod_base_assignable(
    src: BaseType,
    dst: BaseType,
    by_id: &BTreeMap<DerivedId, &DerivedType>,
) -> bool {
    base_assignable_with(src, dst, |id| by_id.get(&id).copied())
}

fn validate_const_for_field(
    f: &DerivedField,
    fv: &ConstVal,
    by_id: &BTreeMap<DerivedId, &DerivedType>,
    depth: usize,
) -> bool {
    if !validate_const_with_types(fv, by_id, depth) {
        return false;
    }
    if f.is_allocatable || f.is_pointer {
        return matches!(fv, ConstVal::Null);
    }
    match (fv, &f.ty.array) {
        (
            ConstVal::Array {
                elem_base, dims, ..
            },
            Some(arr),
        ) => {
            mod_base_assignable(*elem_base, f.ty.base, by_id)
                && dims.len() == arr.dims.len()
                && dims.iter().zip(arr.dims.iter()).all(|(&(lo, hi), sd)| {
                    sd.const_extent()
                        .is_none_or(|e| crate::fortran::sema::const_eval::dim_extent(lo, hi) == e)
                })
        }
        (ConstVal::Array { .. }, None) => false,
        (scalar, _) => mod_base_assignable(scalar.base_type(), f.ty.base, by_id),
    }
}

fn validate_const_with_types(
    cv: &ConstVal,
    by_id: &BTreeMap<DerivedId, &DerivedType>,
    depth: usize,
) -> bool {
    if depth > MAX_CONST_DEPTH {
        return false;
    }
    match cv {
        ConstVal::Struct { id, fields } => {
            let Some(dt) = by_id.get(id) else {
                return false;
            };
            if fields.len() != dt.fields.len() {
                return false;
            }
            dt.fields
                .iter()
                .zip(fields.iter())
                .all(|(f, fv)| validate_const_for_field(f, fv, by_id, depth + 1))
        }
        ConstVal::Array {
            elem_base, elems, ..
        } => {
            let base_ok = match elem_base {
                BaseType::Derived(id) => by_id.contains_key(id),
                _ => true,
            };
            base_ok
                && elems
                    .iter()
                    .all(|e| validate_const_with_types(e, by_id, depth + 1))
        }
        _ => true,
    }
}

pub(crate) fn collect_interface_derived_ids(
    m: &ModuleInterface,
    public_only: bool,
    types: Option<&TypeTable>,
) -> BTreeSet<DerivedId> {
    let mut ids = BTreeSet::new();
    let keep = |name: &str| !public_only || !m.private_names.contains(name);
    for (name, dt) in &m.derived_types {
        if keep(name) {
            ids.insert(dt.id);
        }
    }
    for (name, cv) in &m.constants {
        if keep(name) {
            collect_const_derived_ids(cv, &mut ids);
        }
    }
    let mut record = |b: BaseType| {
        if let BaseType::Derived(id) = b {
            ids.insert(id);
        }
    };
    for &bt in m.implicit_rules.values() {
        record(bt);
    }
    for (name, info) in &m.external_names {
        if keep(name)
            && let Some(bt) = info.implicit_ret
        {
            record(bt);
        }
    }
    for (name, v) in &m.vars {
        if keep(name) {
            record(v.ty.base);
        }
    }
    let mut record_proc = |p: &ModuleProcSig| {
        record(p.ret_type.base);
        for param in &p.params {
            record(param.ty.base);
        }
    };
    for (name, p) in &m.procs {
        if keep(name) || p.is_separate_iface {
            record_proc(p);
        }
    }
    for (name, list) in &m.generics {
        if keep(name) {
            for p in list {
                record_proc(p);
            }
        }
    }
    for (op, list) in &m.operators {
        if keep(&crate::fortran::sema::op_access_key(op)) {
            for p in list {
                record_proc(p);
            }
        }
    }
    if keep(crate::fortran::sema::ASSIGN_ACCESS_KEY) {
        for p in &m.assignments {
            record_proc(p);
        }
    }
    // Transitively close over derived-type field types and default initializers.
    let mut stack: Vec<DerivedId> = ids.iter().copied().collect();
    while let Some(did) = stack.pop() {
        let dt_opt = types
            .and_then(|tt| tt.try_get_derived(did))
            .or_else(|| m.derived_types.values().find(|dt| dt.id == did));
        if let Some(dt) = dt_opt {
            for f in &dt.fields {
                if let BaseType::Derived(fid) = f.ty.base
                    && ids.insert(fid)
                {
                    stack.push(fid);
                }
                if let Some(def) = &f.default_init {
                    let mut extra = BTreeSet::new();
                    collect_const_derived_ids(def, &mut extra);
                    for eid in extra {
                        if ids.insert(eid) {
                            stack.push(eid);
                        }
                    }
                }
            }
        }
    }
    ids
}

fn const_val_eq_bits(a: &ConstVal, b: &ConstVal) -> bool {
    match (a, b) {
        (ConstVal::Int(x, kx), ConstVal::Int(y, ky)) => x == y && kx == ky,
        (ConstVal::Real(x, kx), ConstVal::Real(y, ky)) => x.to_bits() == y.to_bits() && kx == ky,
        (ConstVal::Complex(xr, xi, kx), ConstVal::Complex(yr, yi, ky)) => {
            xr.to_bits() == yr.to_bits() && xi.to_bits() == yi.to_bits() && kx == ky
        }
        (ConstVal::Logical(x, kx), ConstVal::Logical(y, ky)) => x == y && kx == ky,
        (ConstVal::Char(x), ConstVal::Char(y)) => x == y,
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
        ) => {
            ba == bb
                && da == db
                && ea.len() == eb.len()
                && ea
                    .iter()
                    .zip(eb.iter())
                    .all(|(x, y)| const_val_eq_bits(x, y))
        }
        (ConstVal::Struct { id: ia, fields: fa }, ConstVal::Struct { id: ib, fields: fb }) => {
            ia == ib
                && fa.len() == fb.len()
                && fa
                    .iter()
                    .zip(fb.iter())
                    .all(|(x, y)| const_val_eq_bits(x, y))
        }
        (ConstVal::Null, ConstVal::Null) => true,
        _ => false,
    }
}

pub(super) fn validate_interface_derived_ids(
    iface: &ModuleInterface,
    defined: &BTreeSet<DerivedId>,
) -> bool {
    let check_base = |b: BaseType| match b {
        BaseType::Derived(id) => defined.contains(&id),
        _ => true,
    };
    let check_storage_slot = |ty: &FType, is_alloc: bool, is_ptr: bool| {
        if (is_alloc && is_ptr) || ty.base == BaseType::Void || !check_base(ty.base) {
            return false;
        }
        if ty.base == BaseType::Procedure && (!is_ptr || ty.array.is_some()) {
            return false;
        }
        if is_alloc || is_ptr {
            !matches!(
                ty.base,
                BaseType::Character(CharLen::Assumed | CharLen::Dynamic)
            ) && ty
                .array
                .as_ref()
                .is_none_or(|a| a.kind == ArrayKind::Deferred)
        } else {
            !matches!(ty.base, BaseType::Character(cl) if !matches!(cl, CharLen::Const(_)))
                && ty.array.as_ref().is_none_or(|a| {
                    a.kind == ArrayKind::Explicit
                        && a.dims.iter().all(|d| matches!(d, StaticDim::Const { .. }))
                })
        }
    };
    let check_proc = |p: &ModuleProcSig| {
        if !check_base(p.ret_type.base) {
            return false;
        }
        let ret_ok = match p.kind {
            SubprogramKind::Subroutine => {
                p.ret_type.base == BaseType::Void
                    && p.ret_type.array.is_none()
                    && !p.ret_is_pointer
                    && !p.ret_is_allocatable
            }
            SubprogramKind::Function => {
                let ap = p.ret_is_pointer || p.ret_is_allocatable;
                p.ret_type.base != BaseType::Void
                    && !(p.ret_is_pointer && p.ret_is_allocatable)
                    && (p.ret_type.base != BaseType::Procedure
                        || (p.ret_is_pointer && p.ret_type.array.is_none()))
                    && (!ap || !matches!(p.ret_type.base, BaseType::Character(CharLen::Assumed)))
                    && (ap || !matches!(p.ret_type.base, BaseType::Character(CharLen::Deferred)))
                    && p.ret_type.array.as_ref().is_none_or(|a| {
                        if ap {
                            a.kind == ArrayKind::Deferred
                        } else {
                            a.kind == ArrayKind::Explicit
                        }
                    })
                    && (!p.is_elemental
                        || (p.ret_type.is_scalar()
                            && !ap
                            && p.ret_type.base != BaseType::Procedure))
            }
        };
        if !ret_ok {
            return false;
        }
        let res_name = p.result_name.as_deref().unwrap_or(p.name.as_str());
        let mut seen_params: BTreeSet<&str> = BTreeSet::new();
        let params_ok = p.params.iter().all(|pm| {
            if pm.is_alt_return {
                return p.kind == SubprogramKind::Subroutine
                    && !p.is_elemental
                    && pm.ty.is_scalar()
                    && matches!(pm.ty.base, BaseType::Void | BaseType::Integer(_))
                    && !pm.is_allocatable
                    && !pm.is_pointer
                    && !pm.is_value;
            }
            if pm.name.is_empty()
                || !seen_params.insert(pm.name.as_str())
                || (p.kind == SubprogramKind::Function && pm.name == res_name)
            {
                return false;
            }
            let ap = pm.is_allocatable || pm.is_pointer;
            if pm.ty.base == BaseType::Void
                || !check_base(pm.ty.base)
                || (pm.is_allocatable && pm.is_pointer)
            {
                return false;
            }
            if pm.is_value
                && (ap
                    || pm.ty.base == BaseType::Procedure
                    || matches!(pm.intent, Some(IntentKind::Out | IntentKind::InOut))
                    || pm.ty.is_assumed_size()
                    || pm.ty.is_assumed_rank())
            {
                return false;
            }
            if ap {
                if pm.ty.array.as_ref().is_some_and(|a| {
                    !matches!(a.kind, ArrayKind::Deferred | ArrayKind::AssumedRank)
                }) {
                    return false;
                }
                if pm.ty.base == BaseType::Procedure && (!pm.is_pointer || pm.ty.is_array()) {
                    return false;
                }
            } else if matches!(pm.ty.base, BaseType::Character(CharLen::Deferred))
                || (pm.ty.base == BaseType::Procedure && pm.ty.is_array())
                || pm
                    .ty
                    .array
                    .as_ref()
                    .is_some_and(|a| a.kind == ArrayKind::Deferred)
            {
                return false;
            }
            !(p.is_elemental && (pm.ty.is_array() || ap || pm.ty.base == BaseType::Procedure))
        });
        if !params_ok {
            return false;
        }
        let dims_ok = p.param_dim_specs.iter().all(|(k, ds)| {
            if let Some(pm) = p
                .params
                .iter()
                .find(|pm| !pm.is_alt_return && pm.name == *k)
            {
                (pm.ty.is_assumed_rank() && ds.len() == 1 && matches!(ds[0], DimSpec::AssumedRank))
                    || ds.len() == pm.ty.rank()
            } else if k == res_name && p.kind == SubprogramKind::Function {
                ds.len() == p.ret_type.rank()
            } else {
                false
            }
        });
        let char_lens_ok = p.param_char_lens.keys().all(|k| {
            if let Some(pm) = p
                .params
                .iter()
                .find(|pm| !pm.is_alt_return && pm.name == *k)
            {
                pm.ty.base.is_character()
            } else if k == res_name && p.kind == SubprogramKind::Function {
                p.ret_type.base.is_character()
            } else {
                false
            }
        });
        dims_ok && char_lens_ok
    };
    let mut by_id: BTreeMap<DerivedId, &DerivedType> = BTreeMap::new();
    for dt in iface.derived_types.values() {
        let mut seen_fnames: BTreeSet<&str> = BTreeSet::new();
        if !dt.fields.iter().all(|f| {
            seen_fnames.insert(f.name.as_str())
                && check_storage_slot(&f.ty, f.is_allocatable, f.is_pointer)
        }) {
            return false;
        }
        if let Some(prev) = by_id.insert(dt.id, dt) {
            let same = prev.name == dt.name
                && prev.module == dt.module
                && prev.is_sequence == dt.is_sequence
                && prev.bind_c == dt.bind_c
                && prev.fields.len() == dt.fields.len()
                && prev.fields.iter().zip(dt.fields.iter()).all(|(a, b)| {
                    a.name == b.name
                        && a.ty == b.ty
                        && a.is_allocatable == b.is_allocatable
                        && a.is_pointer == b.is_pointer
                        && match (&a.default_init, &b.default_init) {
                            (Some(da), Some(db)) => const_val_eq_bits(da, db),
                            (None, None) => true,
                            _ => false,
                        }
                });
            if !same {
                return false;
            }
        }
    }
    // Reject cyclic-by-value derived types (iterative DFS to avoid stack overflow on deep chains).
    let mut visited: BTreeSet<DerivedId> = BTreeSet::new();
    let mut visiting: BTreeSet<DerivedId> = BTreeSet::new();
    for &start_id in by_id.keys() {
        if visited.contains(&start_id) {
            continue;
        }
        let mut stack: Vec<(DerivedId, usize)> = alloc::vec![(start_id, 0)];
        visiting.insert(start_id);
        while let Some((cur, idx)) = stack.last_mut() {
            let cur_id = *cur;
            let fields = by_id
                .get(&cur_id)
                .map_or(&[][..], |dt| dt.fields.as_slice());
            if *idx >= fields.len() {
                stack.pop();
                visiting.remove(&cur_id);
                visited.insert(cur_id);
                continue;
            }
            let f = &fields[*idx];
            *idx += 1;
            if f.is_allocatable || f.is_pointer {
                continue;
            }
            if let BaseType::Derived(next_id) = f.ty.base {
                if visiting.contains(&next_id) {
                    return false;
                }
                if !visited.contains(&next_id) && by_id.contains_key(&next_id) {
                    visiting.insert(next_id);
                    stack.push((next_id, 0));
                }
            }
        }
    }
    for dt in by_id.values() {
        for f in &dt.fields {
            if let Some(d) = &f.default_init
                && !validate_const_for_field(f, d, &by_id, 0)
            {
                return false;
            }
        }
    }
    if !iface
        .constants
        .values()
        .all(|cv| validate_const_with_types(cv, &by_id, 0))
    {
        return false;
    }
    let check_implicit_base = |b: BaseType| {
        b != BaseType::Void
            && b != BaseType::Procedure
            && !matches!(
                b,
                BaseType::Character(CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic)
            )
            && check_base(b)
    };
    if !iface
        .implicit_rules
        .values()
        .all(|&b| check_implicit_base(b))
    {
        return false;
    }
    if !iface
        .external_names
        .values()
        .filter_map(|info| info.implicit_ret)
        .all(check_implicit_base)
    {
        return false;
    }
    if !iface.vars.values().all(|v| {
        check_storage_slot(&v.ty, v.is_allocatable, v.is_pointer)
            && !(v.common_alias.is_some() && (v.is_allocatable || v.is_pointer))
    }) {
        return false;
    }
    if !iface
        .procs
        .values()
        .all(|p| check_proc(p) && !(p.is_abstract && p.is_separate_iface))
    {
        return false;
    }
    if iface
        .external_names
        .keys()
        .any(|k| iface.intrinsic_names.contains_key(k))
    {
        return false;
    }
    if !iface.generics.iter().all(|(gname, l)| {
        !iface.procs.get(gname).is_some_and(|p| p.is_abstract)
            && l.iter().all(|p| check_proc(p) && !p.is_abstract)
    }) {
        return false;
    }
    if !iface.operators.iter().all(|(op, l)| {
        l.iter().all(|p| {
            check_proc(p) && !p.is_abstract && crate::fortran::sema::operator_sig_valid(op, p)
        })
    }) {
        return false;
    }
    if !iface
        .assignments
        .iter()
        .all(|p| check_proc(p) && !p.is_abstract && crate::fortran::sema::assignment_sig_valid(p))
    {
        return false;
    }
    true
}
