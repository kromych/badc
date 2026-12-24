//! Maranget usefulness-matrix exhaustiveness checker for Rust `match`
//! expressions. Supports enums (including payload ADTs), structs, tuples,
//! booleans, fixed arrays, slices, references, OR-patterns, and exact
//! integer/char range coverage across `i8..=u128` and `char`.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::hir::{HirMatchArm, HirPat, HirPatKind};
use crate::rust::types::{IntKind, TypeId, TypeKind, TypeTable};

#[derive(Debug, Clone)]
enum Ctor {
    Wildcard,
    Bool(bool),
    EnumVariant(usize),
    Product(usize),       // struct / tuple / fixed array with N fields
    IntRange(u128, u128), // inclusive range in ordered u128 space
    Slice { prefix: usize, has_rest: bool },
    Deref,
    Opaque, // float, str, ptr, fnptr, union
}

#[derive(Debug, Clone)]
struct DeconPat {
    ctor: Ctor,
    fields: Vec<DeconPat>,
    ty: TypeId,
}

#[derive(Debug, Clone)]
struct Witness {
    ctor: Ctor,
    fields: Vec<Witness>,
    ty: TypeId,
}

/// Check whether `arms` exhaustively cover `scrutinee_ty`.
/// Returns `Ok(())` if exhaustive, or `Err(witness_description)` naming an
/// uncovered pattern.
fn is_irrefutable_pat(pat: &HirPat) -> bool {
    match &pat.kind {
        HirPatKind::Wildcard => true,
        HirPatKind::Binding { subpat: None, .. } => true,
        HirPatKind::Binding {
            subpat: Some(s), ..
        } => is_irrefutable_pat(s),
        HirPatKind::Tuple { elems: ps }
        | HirPatKind::Array { elems: ps }
        | HirPatKind::Struct { fields: ps, .. } => ps.iter().all(|(_, p)| is_irrefutable_pat(p)),
        HirPatKind::Or(ps) => ps.iter().any(is_irrefutable_pat),
        _ => false,
    }
}

pub(crate) fn check_match_exhaustive(
    types: &TypeTable,
    scrutinee_ty: TypeId,
    arms: &[HirMatchArm],
) -> Result<(), String> {
    if arms
        .iter()
        .any(|arm| arm.guard.is_none() && is_irrefutable_pat(&arm.pat))
    {
        return Ok(());
    }
    let mut matrix: Vec<Vec<DeconPat>> = Vec::new();
    for arm in arms {
        // Arms with `if` guards cannot guarantee coverage.
        if arm.guard.is_some() {
            continue;
        }
        for p in flatten_or(&arm.pat, types) {
            matrix.push(vec![p]);
        }
    }
    let wildcard_row = vec![DeconPat {
        ctor: Ctor::Wildcard,
        fields: Vec::new(),
        ty: scrutinee_ty,
    }];
    let mut steps = 0usize;
    match find_witness(types, &matrix, &wildcard_row, 0, &mut steps) {
        None => Ok(()),
        Some(mut ws) => {
            let w = ws.pop().unwrap_or(Witness {
                ctor: Ctor::Wildcard,
                fields: Vec::new(),
                ty: scrutinee_ty,
            });
            Err(format_witness(types, &w))
        }
    }
}

fn flatten_or(pat: &HirPat, types: &TypeTable) -> Vec<DeconPat> {
    deconstruct_all(pat, types)
}

fn expand_fields(choices: Vec<Vec<DeconPat>>) -> Vec<Vec<DeconPat>> {
    const MAX_EXPAND: usize = 256;
    let mut acc: Vec<Vec<DeconPat>> = vec![Vec::new()];
    for alts in choices {
        if alts.len() == 1 {
            let a = alts.into_iter().next().unwrap();
            for row in &mut acc {
                row.push(a.clone());
            }
            continue;
        }
        let mut next = Vec::new();
        for row in &acc {
            for a in &alts {
                if next.len() >= MAX_EXPAND {
                    break;
                }
                let mut r = row.clone();
                r.push(a.clone());
                next.push(r);
            }
        }
        acc = next;
    }
    acc
}

fn deconstruct_all(pat: &HirPat, types: &TypeTable) -> Vec<DeconPat> {
    let ty = pat.ty;
    match &pat.kind {
        HirPatKind::Or(alts) => alts
            .iter()
            .flat_map(|a| deconstruct_all(a, types))
            .collect(),
        HirPatKind::Wildcard => vec![DeconPat {
            ctor: Ctor::Wildcard,
            fields: Vec::new(),
            ty,
        }],
        HirPatKind::Binding { subpat, .. } => match subpat {
            Some(sub) => deconstruct_all(sub, types),
            None => vec![DeconPat {
                ctor: Ctor::Wildcard,
                fields: Vec::new(),
                ty,
            }],
        },
        HirPatKind::BoolLit(b) => vec![DeconPat {
            ctor: Ctor::Bool(*b),
            fields: Vec::new(),
            ty,
        }],
        HirPatKind::IntLit(v) => {
            let o = int_to_ordered(types, ty, *v);
            vec![DeconPat {
                ctor: Ctor::IntRange(o, o),
                fields: Vec::new(),
                ty,
            }]
        }
        HirPatKind::IntRange(ir) => {
            let olo = int_to_ordered(types, ty, ir.lo);
            let mut ohi = int_to_ordered(types, ty, ir.hi);
            if !ir.inclusive {
                if ohi == 0 || ohi <= olo {
                    return vec![DeconPat {
                        ctor: Ctor::Opaque,
                        fields: Vec::new(),
                        ty,
                    }];
                }
                ohi -= 1;
            }
            if olo > ohi {
                return vec![DeconPat {
                    ctor: Ctor::Opaque,
                    fields: Vec::new(),
                    ty,
                }];
            }
            vec![DeconPat {
                ctor: Ctor::IntRange(olo, ohi),
                fields: Vec::new(),
                ty,
            }]
        }
        HirPatKind::FloatRange { .. } | HirPatKind::Overloaded { .. } => vec![DeconPat {
            ctor: Ctor::Opaque,
            fields: Vec::new(),
            ty,
        }],
        HirPatKind::EnumVariant(ev) => {
            let variant_idx = &ev.variant_idx;
            let fields = &ev.fields;
            let field_tys: Vec<TypeId> = match types.get(ty) {
                TypeKind::Enum(e) => e.variants[*variant_idx]
                    .fields
                    .iter()
                    .map(|f| f.ty)
                    .collect(),
                _ => Vec::new(),
            };
            let mut choices: Vec<Vec<DeconPat>> = field_tys
                .iter()
                .map(|&ft| {
                    vec![DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: ft,
                    }]
                })
                .collect();
            for (idx, fp) in fields {
                if *idx < choices.len() {
                    choices[*idx] = deconstruct_all(fp, types);
                }
            }
            expand_fields(choices)
                .into_iter()
                .map(|sub| DeconPat {
                    ctor: Ctor::EnumVariant(*variant_idx),
                    fields: sub,
                    ty,
                })
                .collect()
        }
        HirPatKind::Struct { fields } => {
            let field_tys: Vec<TypeId> = match types.get(ty) {
                TypeKind::Struct(s) => s.fields.iter().map(|f| f.ty).collect(),
                TypeKind::Union(u) => u.fields.iter().map(|f| f.ty).collect(),
                _ => Vec::new(),
            };
            let mut choices: Vec<Vec<DeconPat>> = field_tys
                .iter()
                .map(|&ft| {
                    vec![DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: ft,
                    }]
                })
                .collect();
            for (idx, fp) in fields {
                if *idx < choices.len() {
                    choices[*idx] = deconstruct_all(fp, types);
                }
            }
            let arity = field_tys.len();
            expand_fields(choices)
                .into_iter()
                .map(|sub| DeconPat {
                    ctor: Ctor::Product(arity),
                    fields: sub,
                    ty,
                })
                .collect()
        }
        HirPatKind::Tuple { elems } => {
            let elem_tys: Vec<TypeId> = match types.get(ty) {
                TypeKind::Tuple(t) => t.elems.clone(),
                TypeKind::Unit => Vec::new(),
                _ => Vec::new(),
            };
            let mut choices: Vec<Vec<DeconPat>> = elem_tys
                .iter()
                .map(|&et| {
                    vec![DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: et,
                    }]
                })
                .collect();
            for (idx, ep) in elems {
                if *idx < choices.len() {
                    choices[*idx] = deconstruct_all(ep, types);
                }
            }
            let arity = elem_tys.len();
            expand_fields(choices)
                .into_iter()
                .map(|sub| DeconPat {
                    ctor: Ctor::Product(arity),
                    fields: sub,
                    ty,
                })
                .collect()
        }
        HirPatKind::Array { elems } => {
            let (elem_ty, len) = match types.get(ty) {
                TypeKind::Array { elem, len } => (*elem, *len as usize),
                _ => (ty, 0),
            };
            let mut choices: Vec<Vec<DeconPat>> = (0..len)
                .map(|_| {
                    vec![DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: elem_ty,
                    }]
                })
                .collect();
            for (idx, ep) in elems {
                if *idx < choices.len() {
                    choices[*idx] = deconstruct_all(ep, types);
                }
            }
            expand_fields(choices)
                .into_iter()
                .map(|sub| DeconPat {
                    ctor: Ctor::Product(len),
                    fields: sub,
                    ty,
                })
                .collect()
        }
        HirPatKind::Slice(sp) => {
            let prefix = &sp.prefix;
            let has_rest = &sp.has_rest;
            let suffix = &sp.suffix;
            let min_len = prefix.len() + suffix.len();
            if let TypeKind::Array { elem, len } = types.get(ty) {
                let n = *len as usize;
                let mut choices: Vec<Vec<DeconPat>> = (0..n)
                    .map(|_| {
                        vec![DeconPat {
                            ctor: Ctor::Wildcard,
                            fields: Vec::new(),
                            ty: *elem,
                        }]
                    })
                    .collect();
                for (i, p) in prefix.iter().enumerate() {
                    if i < choices.len() {
                        choices[i] = deconstruct_all(p, types);
                    }
                }
                for (i, p) in suffix.iter().enumerate() {
                    let pos = n.saturating_sub(suffix.len()) + i;
                    if pos < choices.len() {
                        choices[pos] = deconstruct_all(p, types);
                    }
                }
                return expand_fields(choices)
                    .into_iter()
                    .map(|sub| DeconPat {
                        ctor: Ctor::Product(n),
                        fields: sub,
                        ty,
                    })
                    .collect();
            }
            let has_rest = *has_rest;
            if min_len == 0 && has_rest {
                return vec![DeconPat {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty,
                }];
            }
            let mut choices = Vec::with_capacity(min_len);
            for p in prefix {
                choices.push(deconstruct_all(p, types));
            }
            for p in suffix {
                choices.push(deconstruct_all(p, types));
            }
            let pre_len = prefix.len();
            expand_fields(choices)
                .into_iter()
                .map(|fields| DeconPat {
                    ctor: Ctor::Slice {
                        prefix: pre_len,
                        has_rest,
                    },
                    fields,
                    ty,
                })
                .collect()
        }
        HirPatKind::Deref(inner) => {
            if let TypeKind::Ref { inner: r_in, .. } = types.get(ty)
                && matches!(types.get(*r_in), TypeKind::Slice(_))
            {
                return deconstruct_all(inner, types);
            }
            deconstruct_all(inner, types)
                .into_iter()
                .map(|sub| DeconPat {
                    ctor: Ctor::Deref,
                    fields: vec![sub],
                    ty,
                })
                .collect()
        }
        HirPatKind::FloatLit(_) | HirPatKind::StrLit(_) | HirPatKind::ByteStrLit(_) => {
            vec![DeconPat {
                ctor: Ctor::Opaque,
                fields: Vec::new(),
                ty,
            }]
        }
    }
}

const MAX_WITNESS_STEPS: usize = 100_000;

fn is_potentially_uninhabited(types: &TypeTable, ty: TypeId, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    match types.get(ty) {
        TypeKind::Never => true,
        TypeKind::Enum(e) => e.variants.is_empty(),
        TypeKind::Tuple(t) => t
            .elems
            .iter()
            .any(|&e| is_potentially_uninhabited(types, e, depth + 1)),
        TypeKind::Struct(s) => s
            .fields
            .iter()
            .any(|f| is_potentially_uninhabited(types, f.ty, depth + 1)),
        TypeKind::Array { elem, len } if *len > 0 => {
            is_potentially_uninhabited(types, *elem, depth + 1)
        }
        TypeKind::Ref { inner, .. } => is_potentially_uninhabited(types, *inner, depth + 1),
        _ => false,
    }
}

/// Recursive Maranget usefulness check returning a witness row if `vec_q` is
/// useful (not completely covered by `matrix`).
fn find_witness(
    types: &TypeTable,
    matrix: &[Vec<DeconPat>],
    vec_q: &[DeconPat],
    depth: usize,
    steps: &mut usize,
) -> Option<Vec<Witness>> {
    *steps += 1;
    if depth > 64 || *steps > MAX_WITNESS_STEPS {
        return None;
    }
    if vec_q.is_empty() {
        return if matrix.is_empty() {
            Some(Vec::new())
        } else {
            None
        };
    }
    if matrix
        .iter()
        .any(|row| row.iter().all(|p| matches!(p.ctor, Ctor::Wildcard)))
    {
        return None;
    }

    let ty = vec_q[0].ty;
    let q_head = &vec_q[0];
    let q_tail = &vec_q[1..];

    // Never type (`!`) is uninhabited: no witness exists.
    if matches!(types.get(ty), TypeKind::Never) {
        return None;
    }

    // If `q_head` is a specific constructor, specialize directly on it.
    if !matches!(q_head.ctor, Ctor::Wildcard) {
        let sub_tys = ctor_field_types(types, ty, &q_head.ctor);
        let spec_m = specialize_matrix(types, matrix, &q_head.ctor, &sub_tys);
        let mut spec_q = q_head.fields.clone();
        spec_q.extend_from_slice(q_tail);
        let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
        let arity = sub_tys.len();
        let tail_w = w.split_off(arity);
        let mut out = vec![Witness {
            ctor: q_head.ctor.clone(),
            fields: w,
            ty,
        }];
        out.extend(tail_w);
        return Some(out);
    }

    // If no row tests column 0 (all column-0 entries are wildcards), skip splitting
    // `ty` unless `ty` might be uninhabited (e.g. empty enum / `!`).
    if !matrix.is_empty()
        && !is_potentially_uninhabited(types, ty, 0)
        && matrix
            .iter()
            .all(|row| matches!(row[0].ctor, Ctor::Wildcard))
    {
        let def_m = default_matrix(matrix);
        let w = find_witness(types, &def_m, q_tail, depth + 1, steps)?;
        let mut out = vec![Witness {
            ctor: Ctor::Wildcard,
            fields: Vec::new(),
            ty,
        }];
        out.extend(w);
        return Some(out);
    }

    // `q_head` is a wildcard: inspect the domain of `ty` and the constructors present in column 0.
    match types.get(ty) {
        TypeKind::Unit => {
            let ctor = Ctor::Product(0);
            let spec_m = specialize_matrix(types, matrix, &ctor, &[]);
            let mut w = find_witness(types, &spec_m, q_tail, depth + 1, steps)?;
            let mut out = vec![Witness {
                ctor,
                fields: Vec::new(),
                ty,
            }];
            out.append(&mut w);
            Some(out)
        }
        TypeKind::Bool => {
            for b in [false, true] {
                let ctor = Ctor::Bool(b);
                let spec_m = specialize_matrix(types, matrix, &ctor, &[]);
                if let Some(w) = find_witness(types, &spec_m, q_tail, depth + 1, steps) {
                    let mut out = vec![Witness {
                        ctor,
                        fields: Vec::new(),
                        ty,
                    }];
                    out.extend(w);
                    return Some(out);
                }
            }
            None
        }
        TypeKind::Enum(e) => {
            if e.variants.is_empty() {
                return None;
            }
            let mut mentioned = vec![false; e.variants.len()];
            for row in matrix {
                if let Ctor::EnumVariant(vi) = row[0].ctor
                    && vi < mentioned.len()
                {
                    mentioned[vi] = true;
                }
            }
            let mut tested_unmentioned = false;
            for (v_idx, variant) in e.variants.iter().enumerate() {
                if !mentioned[v_idx] {
                    if tested_unmentioned {
                        continue;
                    }
                    if variant
                        .fields
                        .iter()
                        .any(|f| is_potentially_uninhabited(types, f.ty, 0))
                    {
                        // Let uninhabited variants be checked explicitly below.
                    } else {
                        tested_unmentioned = true;
                    }
                }
                let ctor = Ctor::EnumVariant(v_idx);
                let sub_tys: Vec<TypeId> = variant.fields.iter().map(|f| f.ty).collect();
                let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
                let mut spec_q: Vec<DeconPat> = sub_tys
                    .iter()
                    .map(|&ft| DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: ft,
                    })
                    .collect();
                spec_q.extend_from_slice(q_tail);
                if let Some(mut w) = find_witness(types, &spec_m, &spec_q, depth + 1, steps) {
                    let tail_w = w.split_off(sub_tys.len());
                    let mut out = vec![Witness {
                        ctor,
                        fields: w,
                        ty,
                    }];
                    out.extend(tail_w);
                    return Some(out);
                }
            }
            None
        }
        TypeKind::Struct(s)
            if s.fields.len() == 1
                && matrix
                    .iter()
                    .any(|r| r.first().is_some_and(|p| matches!(p.ctor, Ctor::Deref)))
                && let Some(inner) = types.deref_inner(s.fields[0].ty)
                && !types.is_unsized(inner) =>
        {
            let ctor = Ctor::Deref;
            let sub_tys = vec![inner];
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q = vec![DeconPat {
                ctor: Ctor::Wildcard,
                fields: Vec::new(),
                ty: inner,
            }];
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(1);
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Struct(s) => {
            let sub_tys: Vec<TypeId> = s.fields.iter().map(|f| f.ty).collect();
            let ctor = Ctor::Product(sub_tys.len());
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q: Vec<DeconPat> = sub_tys
                .iter()
                .map(|&ft| DeconPat {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty: ft,
                })
                .collect();
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(sub_tys.len());
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Union(u) => {
            let sub_tys: Vec<TypeId> = u.fields.iter().map(|f| f.ty).collect();
            let ctor = Ctor::Product(sub_tys.len());
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q: Vec<DeconPat> = sub_tys
                .iter()
                .map(|&ft| DeconPat {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty: ft,
                })
                .collect();
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(sub_tys.len());
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Tuple(t) => {
            let sub_tys = t.elems.clone();
            let ctor = Ctor::Product(sub_tys.len());
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q: Vec<DeconPat> = sub_tys
                .iter()
                .map(|&ft| DeconPat {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty: ft,
                })
                .collect();
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(sub_tys.len());
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Array { elem, len } if *len <= 32 => {
            let sub_tys = vec![*elem; *len as usize];
            let ctor = Ctor::Product(sub_tys.len());
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q: Vec<DeconPat> = sub_tys
                .iter()
                .map(|&ft| DeconPat {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty: ft,
                })
                .collect();
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(sub_tys.len());
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Slice(_) | TypeKind::Ref { .. }
            if matches!(types.get(ty), TypeKind::Slice(_))
                || matches!(types.get(ty), TypeKind::Ref { inner, .. } if matches!(types.get(*inner), TypeKind::Slice(_))) =>
        {
            let elem = match types.get(ty) {
                TypeKind::Slice(e) => *e,
                TypeKind::Ref { inner, .. } => match types.get(*inner) {
                    TypeKind::Slice(e) => *e,
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            };
            let max_len = matrix
                .iter()
                .filter_map(|row| match row[0].ctor {
                    Ctor::Slice { .. } => Some(row[0].fields.len()),
                    _ => None,
                })
                .max();
            let Some(max_len) = max_len.filter(|&n| n <= 16) else {
                let def_m = default_matrix(matrix);
                let w = find_witness(types, &def_m, q_tail, depth + 1, steps)?;
                let mut out = vec![Witness {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty,
                }];
                out.extend(w);
                return Some(out);
            };
            for len in 0..=max_len {
                let ctor = Ctor::Slice {
                    prefix: len,
                    has_rest: false,
                };
                let sub_tys = vec![elem; len];
                let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
                let mut spec_q: Vec<DeconPat> = sub_tys
                    .iter()
                    .map(|&ft| DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: ft,
                    })
                    .collect();
                spec_q.extend_from_slice(q_tail);
                if let Some(mut w) = find_witness(types, &spec_m, &spec_q, depth + 1, steps) {
                    let tail_w = w.split_off(len);
                    let mut out = vec![Witness {
                        ctor,
                        fields: w,
                        ty,
                    }];
                    out.extend(tail_w);
                    return Some(out);
                }
            }
            let open_len = max_len + 1;
            let ctor = Ctor::Slice {
                prefix: open_len,
                has_rest: true,
            };
            let sub_tys = vec![elem; open_len];
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q: Vec<DeconPat> = sub_tys
                .iter()
                .map(|&ft| DeconPat {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty: ft,
                })
                .collect();
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(open_len);
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Ref { inner, .. } if !types.is_unsized(*inner) => {
            let ctor = Ctor::Deref;
            let sub_tys = vec![*inner];
            let spec_m = specialize_matrix(types, matrix, &ctor, &sub_tys);
            let mut spec_q = vec![DeconPat {
                ctor: Ctor::Wildcard,
                fields: Vec::new(),
                ty: *inner,
            }];
            spec_q.extend_from_slice(q_tail);
            let mut w = find_witness(types, &spec_m, &spec_q, depth + 1, steps)?;
            let tail_w = w.split_off(1);
            let mut out = vec![Witness {
                ctor,
                fields: w,
                ty,
            }];
            out.extend(tail_w);
            Some(out)
        }
        TypeKind::Int(_) | TypeKind::Char => {
            // Partition the full integer/char domain into elementary disjoint sub-ranges
            // based on all range endpoints present in column 0.
            let domain = type_int_domain(types, ty);
            let mut present_ranges: Vec<(u128, u128)> = Vec::new();
            for row in matrix {
                if let Ctor::IntRange(lo, hi) = row[0].ctor {
                    present_ranges.push((lo, hi));
                }
            }
            if present_ranges.is_empty() {
                let def_m = default_matrix(matrix);
                let w = find_witness(types, &def_m, q_tail, depth + 1, steps)?;
                let mut out = vec![Witness {
                    ctor: Ctor::Wildcard,
                    fields: Vec::new(),
                    ty,
                }];
                out.extend(w);
                return Some(out);
            }
            let partitions = partition_domain(&domain, &present_ranges);
            let mut tested_gap = false;
            for (plo, phi) in partitions {
                let covered_by_any = present_ranges
                    .iter()
                    .any(|&(rlo, rhi)| plo <= rhi && phi >= rlo);
                if !covered_by_any {
                    if tested_gap {
                        continue;
                    }
                    tested_gap = true;
                }
                let ctor = Ctor::IntRange(plo, phi);
                let spec_m = specialize_matrix(types, matrix, &ctor, &[]);
                if let Some(w) = find_witness(types, &spec_m, q_tail, depth + 1, steps) {
                    let mut out = vec![Witness {
                        ctor,
                        fields: Vec::new(),
                        ty,
                    }];
                    out.extend(w);
                    return Some(out);
                }
            }
            None
        }
        _ => {
            // Infinite / opaque domain (float, str, slice, ptr, fnptr, union, huge array):
            // only wildcard rows in column 0 cover all values.
            let def_m = default_matrix(matrix);
            let w = find_witness(types, &def_m, q_tail, depth + 1, steps)?;
            let mut out = vec![Witness {
                ctor: Ctor::Wildcard,
                fields: Vec::new(),
                ty,
            }];
            out.extend(w);
            Some(out)
        }
    }
}

fn default_matrix(matrix: &[Vec<DeconPat>]) -> Vec<Vec<DeconPat>> {
    let mut out = Vec::new();
    for row in matrix {
        if matches!(row[0].ctor, Ctor::Wildcard) {
            out.push(row[1..].to_vec());
        }
    }
    out
}

fn specialize_matrix(
    _types: &TypeTable,
    matrix: &[Vec<DeconPat>],
    ctor: &Ctor,
    sub_tys: &[TypeId],
) -> Vec<Vec<DeconPat>> {
    let mut out = Vec::new();
    for row in matrix {
        let head = &row[0];
        let tail = &row[1..];
        match (&head.ctor, ctor) {
            (Ctor::Wildcard, _) => {
                let mut new_row: Vec<DeconPat> = sub_tys
                    .iter()
                    .map(|&ft| DeconPat {
                        ctor: Ctor::Wildcard,
                        fields: Vec::new(),
                        ty: ft,
                    })
                    .collect();
                new_row.extend_from_slice(tail);
                out.push(new_row);
            }
            (Ctor::Bool(a), Ctor::Bool(b)) if a == b => {
                out.push(tail.to_vec());
            }
            (Ctor::EnumVariant(a), Ctor::EnumVariant(b)) if a == b => {
                let mut new_row = head.fields.clone();
                new_row.extend_from_slice(tail);
                out.push(new_row);
            }
            (Ctor::Product(a), Ctor::Product(b)) if a == b => {
                let mut new_row = head.fields.clone();
                new_row.extend_from_slice(tail);
                out.push(new_row);
            }
            (Ctor::Deref, Ctor::Deref) => {
                let mut new_row = head.fields.clone();
                new_row.extend_from_slice(tail);
                out.push(new_row);
            }
            (Ctor::IntRange(rlo, rhi), Ctor::IntRange(plo, phi)) => {
                // Elementary partition `[plo..=phi]` is either completely contained
                // in `[rlo..=rhi]` or completely disjoint.
                if *rlo <= *plo && *phi <= *rhi {
                    out.push(tail.to_vec());
                }
            }
            (
                Ctor::Slice {
                    prefix: rp,
                    has_rest: rrest,
                },
                Ctor::Slice {
                    prefix: target_len,
                    has_rest: target_rest,
                },
            ) => {
                let row_min = head.fields.len();
                let matches = if *target_rest {
                    *rrest && row_min <= *target_len
                } else {
                    (!*rrest && row_min == *target_len) || (*rrest && row_min <= *target_len)
                };
                if matches {
                    let gap = target_len - row_min;
                    let mut new_row = Vec::with_capacity(*target_len + tail.len());
                    new_row.extend_from_slice(&head.fields[..*rp]);
                    for &ft in &sub_tys[*rp..*rp + gap] {
                        new_row.push(DeconPat {
                            ctor: Ctor::Wildcard,
                            fields: Vec::new(),
                            ty: ft,
                        });
                    }
                    new_row.extend_from_slice(&head.fields[*rp..]);
                    new_row.extend_from_slice(tail);
                    out.push(new_row);
                }
            }
            _ => {}
        }
    }
    out
}

fn ctor_field_types(types: &TypeTable, ty: TypeId, ctor: &Ctor) -> Vec<TypeId> {
    match ctor {
        Ctor::EnumVariant(v) => match types.get(ty) {
            TypeKind::Enum(e) => e.variants[*v].fields.iter().map(|f| f.ty).collect(),
            _ => Vec::new(),
        },
        Ctor::Product(_) => match types.get(ty) {
            TypeKind::Struct(s) => s.fields.iter().map(|f| f.ty).collect(),
            TypeKind::Union(u) => u.fields.iter().map(|f| f.ty).collect(),
            TypeKind::Tuple(t) => t.elems.clone(),
            TypeKind::Array { elem, len } => vec![*elem; *len as usize],
            _ => Vec::new(),
        },
        Ctor::Deref => match types.get(ty) {
            TypeKind::Ref { inner, .. } => vec![*inner],
            TypeKind::Struct(s) if s.fields.len() == 1 => {
                types.deref_inner(s.fields[0].ty).into_iter().collect()
            }
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// Monotonic bijection from any integer / `char` value to `u128` order space.
fn int_to_ordered(types: &TypeTable, ty: TypeId, v: i128) -> u128 {
    match types.get(ty) {
        TypeKind::Int(k) if k.signed() => (v as u128) ^ (1u128 << 127),
        _ => v as u128,
    }
}

fn ordered_to_int(types: &TypeTable, ty: TypeId, o: u128) -> i128 {
    match types.get(ty) {
        TypeKind::Int(k) if k.signed() => (o ^ (1u128 << 127)) as i128,
        _ => o as i128,
    }
}

fn type_int_domain(types: &TypeTable, ty: TypeId) -> Vec<(u128, u128)> {
    match types.get(ty) {
        TypeKind::Char => vec![(0, 0xD7FF), (0xE000, 0x10_FFFF)],
        TypeKind::Int(k) => {
            let lo = match k {
                IntKind::I8 => int_to_ordered(types, ty, i128::from(i8::MIN)),
                IntKind::I16 => int_to_ordered(types, ty, i128::from(i16::MIN)),
                IntKind::I32 => int_to_ordered(types, ty, i128::from(i32::MIN)),
                IntKind::I64 | IntKind::Isize => int_to_ordered(types, ty, i128::from(i64::MIN)),
                IntKind::I128 => int_to_ordered(types, ty, i128::MIN),
                _ => 0,
            };
            let hi = match k {
                IntKind::I8 => int_to_ordered(types, ty, i128::from(i8::MAX)),
                IntKind::I16 => int_to_ordered(types, ty, i128::from(i16::MAX)),
                IntKind::I32 => int_to_ordered(types, ty, i128::from(i32::MAX)),
                IntKind::I64 | IntKind::Isize => int_to_ordered(types, ty, i128::from(i64::MAX)),
                IntKind::I128 => int_to_ordered(types, ty, i128::MAX),
                _ => k.max_val_u128(),
            };
            vec![(lo, hi)]
        }
        _ => Vec::new(),
    }
}

/// Partition `domain` into disjoint elementary inclusive sub-ranges aligned to
/// every endpoint in `ranges`.
fn partition_domain(domain: &[(u128, u128)], ranges: &[(u128, u128)]) -> Vec<(u128, u128)> {
    let mut out = Vec::new();
    for &(dlo, dhi) in domain {
        let mut cuts = vec![dlo];
        for &(rlo, rhi) in ranges {
            if rhi < dlo || rlo > dhi {
                continue;
            }
            let clo = rlo.max(dlo);
            let chi = rhi.min(dhi);
            cuts.push(clo);
            if chi < dhi {
                cuts.push(chi + 1);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for i in 0..cuts.len() {
            let seg_lo = cuts[i];
            let seg_hi = if i + 1 < cuts.len() {
                cuts[i + 1] - 1
            } else {
                dhi
            };
            if seg_lo <= seg_hi {
                out.push((seg_lo, seg_hi));
            }
        }
    }
    out
}

fn format_witness(types: &TypeTable, w: &Witness) -> String {
    match &w.ctor {
        Ctor::Wildcard | Ctor::Opaque => String::from("_"),
        Ctor::Bool(b) => String::from(if *b { "true" } else { "false" }),
        Ctor::IntRange(lo, hi) => {
            if matches!(types.get(w.ty), TypeKind::Char) {
                let c_lo = char::from_u32(*lo as u32).unwrap_or('\0');
                let c_hi = char::from_u32(*hi as u32).unwrap_or('\0');
                if lo == hi {
                    format!("{c_lo:?}")
                } else {
                    format!("{c_lo:?}..={c_hi:?}")
                }
            } else if matches!(types.get(w.ty), TypeKind::Int(k) if !k.signed()) {
                if lo == hi {
                    format!("{lo}")
                } else {
                    format!("{lo}..={hi}")
                }
            } else {
                let ilo = ordered_to_int(types, w.ty, *lo);
                let ihi = ordered_to_int(types, w.ty, *hi);
                if ilo == ihi {
                    format!("{ilo}")
                } else {
                    format!("{ilo}..={ihi}")
                }
            }
        }
        Ctor::EnumVariant(v_idx) => match types.get(w.ty) {
            TypeKind::Enum(e) => {
                let v = &e.variants[*v_idx];
                if v.fields.is_empty() {
                    format!("{}::{}", e.name, v.name)
                } else if v.is_tuple {
                    let args: Vec<String> =
                        w.fields.iter().map(|f| format_witness(types, f)).collect();
                    format!("{}::{}({})", e.name, v.name, args.join(", "))
                } else {
                    let args: Vec<String> = v
                        .fields
                        .iter()
                        .zip(w.fields.iter())
                        .map(|(fi, fw)| format!("{}: {}", fi.name, format_witness(types, fw)))
                        .collect();
                    format!("{}::{} {{ {} }}", e.name, v.name, args.join(", "))
                }
            }
            _ => String::from("_"),
        },
        Ctor::Product(_) => match types.get(w.ty) {
            TypeKind::Unit => String::from("()"),
            TypeKind::Tuple(_) => {
                let args: Vec<String> = w.fields.iter().map(|f| format_witness(types, f)).collect();
                if args.len() == 1 {
                    format!("({},)", args[0])
                } else {
                    format!("({})", args.join(", "))
                }
            }
            TypeKind::Struct(s) => {
                if s.fields.is_empty() {
                    s.name.clone()
                } else if s.is_tuple {
                    let args: Vec<String> =
                        w.fields.iter().map(|f| format_witness(types, f)).collect();
                    format!("{}({})", s.name, args.join(", "))
                } else {
                    let args: Vec<String> = s
                        .fields
                        .iter()
                        .zip(w.fields.iter())
                        .map(|(fi, fw)| format!("{}: {}", fi.name, format_witness(types, fw)))
                        .collect();
                    format!("{} {{ {} }}", s.name, args.join(", "))
                }
            }
            TypeKind::Union(u) => format!("{} {{ .. }}", u.name),
            TypeKind::Array { .. } => {
                let args: Vec<String> = w.fields.iter().map(|f| format_witness(types, f)).collect();
                format!("[{}]", args.join(", "))
            }
            _ => String::from("_"),
        },
        Ctor::Deref => {
            if let Some(inner) = w.fields.first() {
                format!("&{}", format_witness(types, inner))
            } else {
                String::from("&_")
            }
        }
        Ctor::Slice { has_rest, .. } => {
            let mut parts: Vec<String> =
                w.fields.iter().map(|f| format_witness(types, f)).collect();
            if *has_rest {
                parts.push(String::from(".."));
            }
            format!("[{}]", parts.join(", "))
        }
    }
}
