//! Type resolution, layout, bounds and constant conversions.

use super::super::types::PackedField;
use super::{
    BTreeMap, BTreeSet, CompilationUnit, ConstVal, ConstructorElement, ErrorKind, ExprId, ExprKind,
    FieldList, IntWidth, M2TypeId, M2TypeKind, ParamSig, ProcSig, QualIdent, RecordField, Sema,
    Span, String, Sym, TypeId, TypeKind, TypedExpr, TypedExprKind, VariantArm, VariantPart, Vec,
    format, short_string_char,
};

/// During declaration binding, reserve placeholders in this list for
/// anonymous pointees. With no list all targets resolve immediately.
pub(super) type PendingPointers<'a> = Option<&'a mut Vec<(M2TypeId, TypeId, Span)>>;

/// The field stores the ordinal directly. Negative values need a sign bit.
fn ordinal_width(low: i128, high: i128) -> u8 {
    let signed = low < 0;
    let magnitude = if signed { high.max(!low) } else { high }.max(0);
    (128 - magnitude.leading_zeros() + u32::from(signed)).clamp(1, 64) as u8
}

impl Sema {
    pub(super) fn resolve_named_type(&mut self, q: &QualIdent) -> M2TypeId {
        match self.lookup_qual(q) {
            Some(Sym::Type(tid)) => tid,
            Some(_) => {
                self.error(
                    ErrorKind::Type,
                    q.span,
                    format!("'{}' does not name a type", q.parts.last().unwrap().name),
                );
                self.types.ty_error
            }
            None => self.types.ty_error,
        }
    }

    pub(super) fn resolve_type(
        &mut self,
        unit: &CompilationUnit,
        id: TypeId,
        mut pointees: PendingPointers<'_>,
    ) -> M2TypeId {
        let ty = unit.ty(id);
        match &ty.kind {
            TypeKind::Named(q) => self.resolve_named_type(q),
            TypeKind::Enum(names) => {
                let width = if names.len() <= 256 {
                    IntWidth::I8
                } else if names.len() <= 65536 {
                    IntWidth::I16
                } else {
                    IntWidth::I32
                };
                let variants: Vec<String> = names.iter().map(|n| n.name.clone()).collect();
                let tid = self.types.add(
                    M2TypeKind::Enum { variants, width },
                    width.bytes(),
                    width.bytes(),
                );
                for (i, n) in names.iter().enumerate() {
                    if self.dialect.gm2()
                        && let Some(Sym::Const {
                            implicit_variant: true,
                            ty,
                            ..
                        }) = self.scopes.last().and_then(|s| s.get(&n.name))
                    {
                        let source = self.types.name_of(*ty).unwrap_or("<anonymous>");
                        self.warn(
                            ErrorKind::ShadowedBinding,
                            n.span,
                            format!("enumeration constant '{}' is unreachable because the name was imported with type '{source}'", n.name),
                        );
                        continue;
                    }
                    self.define(
                        n.name.clone(),
                        Sym::constant(ConstVal::Int(i as i128), tid),
                        n.span,
                    );
                }
                tid
            }
            TypeKind::Subrange { base, low, high } => {
                self.subrange_type(unit, base.as_ref(), (*low, *high), ty.span)
            }
            TypeKind::Array { indices, elem } => {
                let mut cur_elem = self.resolve_type(unit, *elem, pointees.as_deref_mut());
                if indices.is_empty() {
                    let (dims, inner) = match self.types.get(cur_elem).kind {
                        M2TypeKind::OpenArray { dims, elem } => (dims + 1, elem),
                        _ => (1, cur_elem),
                    };
                    let pw = self.types.ptr_width;
                    return self
                        .types
                        .add(M2TypeKind::OpenArray { dims, elem: inner }, pw, pw);
                }
                for &idx_id in indices.iter().rev() {
                    let idx_ty = self.resolve_type(unit, idx_id, pointees.as_deref_mut());
                    let (low, len) = match self.types.ordinal_bounds(idx_ty) {
                        Some((lo, hi)) if hi >= lo => {
                            let count = hi.abs_diff(lo).checked_add(1);
                            match count.and_then(|c| u64::try_from(c).ok()) {
                                Some(n) if n <= (u64::MAX / 2) => (lo, n),
                                _ => {
                                    self.error(
                                        ErrorKind::Semantic,
                                        unit.ty(idx_id).span,
                                        "array length exceeds supported maximum",
                                    );
                                    (lo, 1)
                                }
                            }
                        }
                        Some((lo, _)) => (lo, 1),
                        None if idx_ty == self.types.ty_error => (0, 1),
                        None => {
                            self.error(
                                ErrorKind::Type,
                                unit.ty(idx_id).span,
                                "array index type must be a finite ordinal type",
                            );
                            (0, 1)
                        }
                    };
                    let esz = self.types.get(cur_elem).size;
                    let eal = self.types.align_of(cur_elem);
                    if self.types.requested_align(cur_elem) > 1 && !esz.is_multiple_of(eal) {
                        self.error(
                            ErrorKind::Semantic,
                            ty.span,
                            "alignment of array elements is greater than element size",
                        );
                    }
                    let most = crate::badc_codegen::types::MAX_OBJECT_BYTES as u64;
                    let stride = esz.checked_next_multiple_of(eal).unwrap_or(u64::MAX);
                    let total = match stride.checked_mul(len) {
                        Some(t) if t <= most => t,
                        _ => {
                            self.error(
                                ErrorKind::Semantic,
                                ty.span,
                                "array byte size exceeds supported maximum",
                            );
                            0
                        }
                    };
                    cur_elem = self.types.add(
                        M2TypeKind::Array {
                            index: idx_ty,
                            low,
                            len,
                            elem: cur_elem,
                            elem_stride: stride,
                        },
                        total,
                        eal,
                    );
                }
                cur_elem
            }
            TypeKind::Record {
                fields,
                default_align,
            } => {
                let mut seen = BTreeSet::new();
                let default = default_align.map_or(1, |a| self.byte_alignment(unit, a));
                let (flat_fields, size, align, variants) =
                    self.layout_field_lists(unit, fields, default, &mut seen, pointees);
                let align = align.max(1);
                let aligned_size = size.checked_next_multiple_of(align).unwrap_or_else(|| {
                    self.error(
                        ErrorKind::Semantic,
                        ty.span,
                        "record byte size exceeds supported maximum",
                    );
                    0
                });
                self.types.add(
                    M2TypeKind::Record {
                        fields: flat_fields,
                        variants,
                    },
                    aligned_size,
                    align,
                )
            }
            TypeKind::Set { packed, base } => {
                let base_ty = self.resolve_type(unit, *base, pointees);
                // GNU permits the entire CARDINAL domain. Its number of
                // elements needs 33 bits, but its 64-bit word count fits u32.
                let limit = if self.dialect.gm2() {
                    1u128 << 32
                } else {
                    65_536
                };
                let (low, high) = match self.types.ordinal_bounds(base_ty) {
                    Some((lo, hi)) if hi >= lo && hi.abs_diff(lo) < limit => (lo, hi),
                    Some((lo, hi)) => {
                        self.error(
                            ErrorKind::Semantic,
                            ty.span,
                            format!("set base range {lo}..{hi} exceeds {limit}-element limit"),
                        );
                        (0, 63)
                    }
                    None => {
                        self.error(
                            ErrorKind::Type,
                            ty.span,
                            "set base type must be an ordinal type",
                        );
                        (0, 63)
                    }
                };
                let count = (high.abs_diff(low) + 1) as u64;
                let (width, words, size, align) = if count <= 64 {
                    let w = if *packed {
                        if count <= 8 {
                            IntWidth::I8
                        } else if count <= 16 {
                            IntWidth::I16
                        } else if count <= 32 {
                            IntWidth::I32
                        } else {
                            IntWidth::I64
                        }
                    } else {
                        IntWidth::I64
                    };
                    (w, 1u32, w.bytes(), w.bytes())
                } else {
                    let words = count.div_ceil(64) as u32;
                    (IntWidth::I64, words, words as u64 * 8, 8)
                };
                self.types.add(
                    M2TypeKind::Set {
                        base: base_ty,
                        low,
                        high,
                        packed: *packed,
                        width,
                        words,
                    },
                    size,
                    align,
                )
            }
            TypeKind::Aligned { inner, align } => {
                let base = self.resolve_type(unit, *inner, pointees);
                let n = self.byte_alignment(unit, *align);
                if n == 0
                    && let M2TypeKind::Subrange {
                        base: host,
                        low,
                        high,
                        ..
                    } = self.types.get(self.types.resolve_opaque(base)).kind
                {
                    let size = u64::from(ordinal_width(low, high).div_ceil(8).next_power_of_two());
                    let ty = self.types.add(
                        M2TypeKind::Subrange {
                            base: host,
                            low,
                            high,
                            packed: true,
                        },
                        size,
                        size,
                    );
                    if self.is_unhosted(base) {
                        self.unhosted.insert(ty);
                    }
                    return ty;
                }
                if base == self.types.ty_error || n <= 1 {
                    return base;
                }
                self.types.add_aligned(base, n)
            }
            TypeKind::Pointer { target } => {
                let pw = self.types.ptr_width;
                if !matches!(unit.ty(*target).kind, TypeKind::Named(_))
                    && let Some(pending) = pointees
                {
                    let placeholder = self.types.add(M2TypeKind::ForwardPlaceholder, 0, 1);
                    pending.push((placeholder, *target, unit.ty(*target).span));
                    return self.types.add(
                        M2TypeKind::Pointer {
                            target: placeholder,
                        },
                        pw,
                        pw,
                    );
                }
                let target_ty = self.resolve_type(unit, *target, pointees);
                self.types
                    .add(M2TypeKind::Pointer { target: target_ty }, pw, pw)
            }
            TypeKind::Procedure {
                params,
                return_type,
                optional_return,
            } => {
                let mut sig_params = Vec::new();
                for p in params {
                    let fty = self.resolve_formal_type(unit, &p.ty);
                    sig_params.push(ParamSig {
                        is_var: p.is_var,
                        allow_nil: p.allow_nil,
                        ty: fty,
                    });
                }
                let ret = return_type.as_ref().map(|q| self.resolve_named_type(q));
                let pw = self.types.ptr_width;
                self.types.add(
                    M2TypeKind::Procedure(ProcSig {
                        params: sig_params,
                        return_type: ret,
                        optional_result: *optional_return,
                    }),
                    pw,
                    pw,
                )
            }
        }
    }

    /// On an individual field or variable, zero requests no extra alignment.
    /// Only zero on the record itself packs the fields together.
    pub(super) fn resolve_storage_type(
        &mut self,
        unit: &CompilationUnit,
        id: TypeId,
        pointees: PendingPointers<'_>,
    ) -> M2TypeId {
        if let TypeKind::Aligned { inner, align } = unit.ty(id).kind {
            let base = self.resolve_type(unit, inner, pointees);
            let n = self.byte_alignment(unit, align);
            if n > 1 && base != self.types.ty_error {
                return self.types.add_aligned(base, n);
            }
            return base;
        }
        self.resolve_type(unit, id, pointees)
    }

    /// In GNU ISO mode a variant part without ELSE must cover its entire
    /// tag type. Walk the sorted, disjoint label intervals only, even for
    /// a tag with as many values as LONGCARD.
    fn check_variant_coverage(&mut self, tag: M2TypeId, span: Span, labels: &BTreeMap<i128, i128>) {
        let Some((mut next, high)) = self.types.ordinal_bounds(tag) else {
            return;
        };
        for (&lo, &hi) in labels {
            if lo != next {
                break;
            }
            if hi == high {
                return;
            }
            next = hi + 1;
        }
        self.error(
            ErrorKind::Semantic,
            span,
            format!("variant record has no alternative for tag value {next} and no ELSE"),
        );
    }

    /// Lay out `fields` from offset zero, aligning to at least `default`
    /// bytes or, for a zero default, packing ordinal fields bit by bit.
    fn layout_field_lists(
        &mut self,
        unit: &CompilationUnit,
        fields: &[FieldList],
        default: u64,
        seen: &mut BTreeSet<String>,
        mut pointees: PendingPointers<'_>,
    ) -> (Vec<RecordField>, u64, u64, Vec<VariantPart>) {
        let mut out = Vec::new();
        let mut parts = Vec::new();
        let mut cur = 0u64;
        let mut bit = 0u8;
        let mut max_align = 1u64;
        for fl in fields {
            match fl {
                FieldList::Fixed {
                    names, ty, unused, ..
                } => {
                    let fty = self.resolve_storage_type(unit, *ty, pointees.as_deref_mut());
                    let mut visiting = BTreeSet::new();
                    self.compute_layout(fty, &mut visiting, unit.ty(*ty).span);
                    let fsz = self.types.get(fty).size;
                    let width = if default == 0 {
                        match self.types.ordinal_bounds(fty) {
                            Some((lo, hi)) => Some((ordinal_width(lo, hi), lo < 0)),
                            None => {
                                self.error(
                                    ErrorKind::Type,
                                    unit.ty(*ty).span,
                                    "a bit-packed record field must have ordinal type",
                                );
                                None
                            }
                        }
                    } else {
                        None
                    };
                    let fal = if width.is_some() {
                        1
                    } else {
                        self.types.align_of(fty).max(default)
                    };
                    max_align = max_align.max(fal);
                    for n in names {
                        if !seen.insert(n.name.clone()) {
                            self.error(
                                ErrorKind::Semantic,
                                n.span,
                                format!("duplicate record field '{}'", n.name),
                            );
                        }
                        let packed = width.map(|(width, signed)| PackedField {
                            lsb: bit,
                            width,
                            signed,
                        });
                        cur = cur.checked_next_multiple_of(fal).unwrap_or(u64::MAX / 2);
                        out.push(RecordField {
                            name: n.name.clone(),
                            ty: fty,
                            offset: cur,
                            packed,
                            unused: *unused,
                            span: n.span,
                        });
                        if let Some(field) = packed {
                            bit += field.width;
                            cur += u64::from(bit / 8);
                            bit %= 8;
                        } else {
                            cur = cur.saturating_add(fsz);
                        }
                    }
                }
                FieldList::Variant {
                    tag,
                    tag_type,
                    variants,
                    else_fields,
                    ..
                } => {
                    if default == 0 {
                        self.error(
                            ErrorKind::Type,
                            tag_type.span,
                            "bit-packed variant records are not supported",
                        );
                    }
                    let tag_ty = self.resolve_named_type(tag_type);
                    if let Some(tag_id) = tag {
                        let tsz = self.types.get(tag_ty).size;
                        let tal = self.types.align_of(tag_ty).max(default);
                        max_align = max_align.max(tal);
                        if !seen.insert(tag_id.name.clone()) {
                            self.error(
                                ErrorKind::Semantic,
                                tag_id.span,
                                format!("duplicate record field '{}'", tag_id.name),
                            );
                        }
                        cur = cur.next_multiple_of(tal);
                        out.push(RecordField {
                            name: tag_id.name.clone(),
                            ty: tag_ty,
                            offset: cur,
                            packed: None,
                            unused: false,
                            span: tag_id.span,
                        });
                        cur += tsz;
                    }

                    if !self.types.is_ordinal(tag_ty) && tag_ty != self.types.ty_error {
                        self.error(
                            ErrorKind::Type,
                            tag_type.span,
                            "a variant tag must have ordinal type",
                        );
                    }
                    let mut arm_layouts = Vec::new();
                    let mut union_align = 1u64;
                    let mut union_size = 0u64;
                    let mut seen_labels = BTreeMap::new();
                    let before_labels = self.error_count;
                    for v in variants {
                        self.check_case_labels(unit, &v.labels, tag_ty, false, &mut seen_labels);
                        let arm = self.layout_field_lists(
                            unit,
                            &v.fields,
                            default,
                            seen,
                            pointees.as_deref_mut(),
                        );
                        union_align = union_align.max(arm.2);
                        union_size = union_size.max(arm.1);
                        arm_layouts.push(arm);
                    }
                    if let Some(ef) = else_fields {
                        let arm = self.layout_field_lists(
                            unit,
                            ef,
                            default,
                            seen,
                            pointees.as_deref_mut(),
                        );
                        union_align = union_align.max(arm.2);
                        union_size = union_size.max(arm.1);
                        arm_layouts.push(arm);
                    } else if self.dialect == super::Dialect::Gm2Iso
                        && self.error_count == before_labels
                    {
                        self.check_variant_coverage(tag_ty, tag_type.span, &seen_labels);
                    }
                    max_align = max_align.max(union_align);
                    let union_start = cur
                        .checked_next_multiple_of(union_align)
                        .unwrap_or(u64::MAX / 2);
                    let mut arms = Vec::with_capacity(arm_layouts.len());
                    for (af, size, align, mut nested) in arm_layouts {
                        let base = out.len();
                        nested.iter_mut().for_each(|p| p.shift(base, union_start));
                        for mut f in af {
                            f.offset = f.offset.saturating_add(union_start);
                            out.push(f);
                        }
                        arms.push(VariantArm {
                            fields: (base..out.len()).collect(),
                            parts: nested,
                            size: size.next_multiple_of(align.max(1)),
                            align,
                        });
                    }
                    parts.push(VariantPart {
                        offset: union_start,
                        size: union_size.next_multiple_of(union_align),
                        align: union_align,
                        arms,
                    });
                    cur = union_start.saturating_add(union_size);
                }
            }
        }
        (
            out,
            cur.saturating_add(u64::from(bit != 0)),
            max_align,
            parts,
        )
    }

    pub(super) fn compute_layout(
        &mut self,
        tid: M2TypeId,
        visiting: &mut BTreeSet<M2TypeId>,
        span: Span,
    ) -> (u64, u64) {
        let resolved = self.types.resolve_opaque(tid);
        if self.layout_done.contains(&resolved) {
            let t = self.types.get(resolved);
            let res = (t.size, t.align.max(1));
            if tid != resolved {
                self.types.get_mut(tid).size = res.0;
                self.types.get_mut(tid).align = res.1;
            }
            return res;
        }
        if !visiting.insert(resolved) {
            self.error(ErrorKind::Semantic, span, "cyclic type definition");
            return (0, 1);
        }
        let kind = self.types.get(resolved).kind.clone();
        let is_placeholder = matches!(kind, M2TypeKind::ForwardPlaceholder);
        let (size, align) = match kind {
            M2TypeKind::Pointer { .. } | M2TypeKind::Procedure(_) | M2TypeKind::Address => {
                (self.types.ptr_width, self.types.ptr_width)
            }
            M2TypeKind::Subrange {
                base,
                packed: false,
                ..
            } => self.compute_layout(base, visiting, span),
            M2TypeKind::Array {
                index,
                low,
                len,
                elem,
                ..
            } => {
                let (es, ea) = self.compute_layout(elem, visiting, span);
                let ea = ea.max(self.types.requested_align(elem));
                let stride = es.checked_next_multiple_of(ea).unwrap_or(u64::MAX / 2);
                let total = stride.saturating_mul(len).min(u64::MAX / 2);
                self.types.get_mut(resolved).kind = M2TypeKind::Array {
                    index,
                    low,
                    len,
                    elem,
                    elem_stride: stride,
                };
                (total, ea)
            }
            M2TypeKind::Record { fields, .. } => {
                let mut cur = 0u64;
                let mut max_al = 1u64;
                for f in &fields {
                    if let Some(field) = f.packed {
                        cur = cur.max(f.offset.saturating_add(u64::from(field.bytes())));
                        continue;
                    }
                    let (fs, fa) = self.compute_layout(f.ty, visiting, f.span);
                    max_al = max_al.max(fa.max(1));
                    cur = cur.max(f.offset.saturating_add(fs));
                }
                let s = self.types.get(resolved).size;
                let a = self.types.get(resolved).align.max(max_al);
                let total = s
                    .max(cur)
                    .checked_next_multiple_of(a)
                    .unwrap_or(u64::MAX / 2);
                (total, a)
            }
            M2TypeKind::ForwardPlaceholder => {
                self.error(ErrorKind::Semantic, span, "incomplete type definition");
                (0, 1)
            }
            _ => {
                let t = self.types.get(resolved);
                (t.size, t.align.max(1))
            }
        };
        visiting.remove(&resolved);
        self.types.get_mut(resolved).size = size;
        self.types.get_mut(resolved).align = align;
        if tid != resolved {
            self.types.get_mut(tid).size = size;
            self.types.get_mut(tid).align = align;
        }
        if !is_placeholder {
            self.layout_done.insert(resolved);
        }
        (size, align)
    }

    /// A subrange type (PIM4 6.3): its bounds are constants of one ordinal
    /// type, of the host type when one is named and within its range, and
    /// the lower does not exceed the upper.
    fn subrange_type(
        &mut self,
        unit: &CompilationUnit,
        base: Option<&QualIdent>,
        (low, high): (ExprId, ExprId),
        span: Span,
    ) -> M2TypeId {
        let named = base.map(|q| self.resolve_named_type(q));
        let lo = self.subrange_bound(unit, low);
        let hi = self.subrange_bound(unit, high);
        let (Some((lo, lo_ty)), Some((hi, hi_ty))) = (lo, hi) else {
            return self.types.ty_error;
        };
        if named == Some(self.types.ty_error) {
            return self.types.ty_error;
        }
        let lit = self.types.ty_int_lit;
        let bound_ty = match (self.types.base_type(lo_ty), self.types.base_type(hi_ty)) {
            (a, b) if a == b => a,
            (a, b) if a == lit && self.types.is_integer(b) => b,
            (a, b) if b == lit && self.types.is_integer(a) => a,
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "the bounds of a subrange are not of one type",
                );
                return self.types.ty_error;
            }
        };
        let mut of_host = true;
        let host = match named {
            Some(h) if !self.types.is_ordinal(h) => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "a subrange's host type is not ordinal",
                );
                return self.types.ty_error;
            }
            Some(h) => {
                if self.types.base_type(h) != bound_ty
                    && !(bound_ty == lit && self.types.is_integer(h))
                {
                    self.error(
                        ErrorKind::Type,
                        span,
                        "the bounds of a subrange are not of its host type",
                    );
                    of_host = false;
                }
                h
            }
            None if bound_ty != lit => bound_ty,
            None if lo < 0 && (lo < i128::from(i32::MIN) || hi > i128::from(i32::MAX)) => {
                self.types.ty_longint
            }
            None if lo < 0 => self.types.ty_integer,
            None if hi > i128::from(u32::MAX) => self.types.ty_longcard,
            None => self.types.ty_cardinal,
        };
        if of_host && let Some((min, max)) = self.types.ordinal_bounds(host) {
            for (v, e) in [(lo, low), (hi, high)] {
                if !(min..=max).contains(&v) {
                    self.error(
                        ErrorKind::Semantic,
                        unit.expr(e).span,
                        format!("the constant {v} is outside the type's range {min}..{max}"),
                    );
                }
            }
        }
        if lo > hi {
            self.error(
                ErrorKind::Semantic,
                span,
                format!("subrange lower bound {lo} exceeds upper bound {hi}"),
            );
        }
        let (size, align) = (self.types.get(host).size, self.types.get(host).align);
        let ty = self.types.add(
            M2TypeKind::Subrange {
                packed: false,
                base: host,
                low: lo,
                high: hi,
            },
            size,
            align,
        );
        if named.is_none() && bound_ty == lit && self.dialect.gm2() {
            self.unhosted.insert(ty);
        }
        ty
    }

    fn is_unhosted(&self, t: M2TypeId) -> bool {
        self.unhosted.contains(&self.types.resolve_opaque(t))
    }

    /// The whole type that an unhosted operand meeting it is converted to.
    pub(super) fn unhosted_mixed(&self, a: M2TypeId, b: M2TypeId) -> Option<M2TypeId> {
        match (self.is_unhosted(a), self.is_unhosted(b)) {
            (true, false) if self.types.is_integer(b) => Some(self.types.base_type(b)),
            (false, true) if self.types.is_integer(a) => Some(self.types.base_type(a)),
            _ => None,
        }
    }

    /// Whether each operand is unhosted or a literal, and one is unhosted.
    pub(super) fn keeps_unhosted(&self, a: M2TypeId, b: M2TypeId) -> bool {
        let lit = |t: M2TypeId| self.types.base_type(t) == self.types.ty_int_lit;
        let (ua, ub) = (self.is_unhosted(a), self.is_unhosted(b));
        (ua || lit(a)) && (ub || lit(b)) && (ua || ub)
    }

    /// LONGINT, else LONGCARD, when it holds both operands' ranges.
    pub(super) fn unhosted_host(&self, a: &TypedExpr, b: &TypedExpr) -> Option<M2TypeId> {
        let range = |e: &TypedExpr| match (
            &e.kind,
            &self.types.get(self.types.resolve_opaque(e.ty)).kind,
        ) {
            (TypedExprKind::Int(v), _) => (*v, *v),
            (_, M2TypeKind::Subrange { low, high, .. }) => (*low, *high),
            _ => (i128::from(i64::MIN), i128::from(i64::MAX)),
        };
        let ((al, ah), (bl, bh)) = (range(a), range(b));
        let (lo, hi) = (al.min(bl), ah.max(bh));
        [self.types.ty_longint, self.types.ty_longcard]
            .into_iter()
            .find(|&t| {
                (self.types.ordinal_bounds(t)).is_some_and(|(min, max)| min <= lo && hi <= max)
            })
    }

    pub(super) fn unhosted_of(&mut self, host: M2TypeId) -> M2TypeId {
        if let Some(&t) = self.unhosted_full.get(&host) {
            return t;
        }
        let Some((low, high)) = self.types.ordinal_bounds(host) else {
            return host;
        };
        let (size, align) = (self.types.get(host).size, self.types.get(host).align);
        let t = self.types.add(
            M2TypeKind::Subrange {
                packed: false,
                base: host,
                low,
                high,
            },
            size,
            align,
        );
        self.unhosted.insert(t);
        self.unhosted_full.insert(host, t);
        t
    }

    /// A subrange bound's value and type, a one-character string being a
    /// CHAR; `None` for a bound already diagnosed or not ordinal.
    fn subrange_bound(&mut self, unit: &CompilationUnit, id: ExprId) -> Option<(i128, M2TypeId)> {
        let (v, ty) = self.const_value(unit, id);
        if let ConstVal::String(s) = &v
            && let Some(c) = short_string_char(s)
        {
            return Some((i128::from(c), self.types.ty_char));
        }
        let n = self.ordinal_of(&v, ty, unit.expr(id).span)?;
        Some((n, ty))
    }

    /// Zero selects packing. Positive alignments must be powers of two
    /// no larger than 8192, the largest badc gives an object.
    fn byte_alignment(&mut self, unit: &CompilationUnit, id: ExprId) -> u64 {
        let span = unit.expr(id).span;
        let (v, ty) = self.const_value(unit, id);
        if ty != self.types.ty_error && !self.types.is_integer(ty) {
            self.error(
                ErrorKind::Type,
                span,
                "a byte alignment is not a whole-number constant",
            );
            return 1;
        }
        let Some(n) = self.ordinal_of(&v, ty, span) else {
            return 1;
        };
        let msg = match n {
            0 => return 0,
            _ if n < 0 || !(n as u128).is_power_of_two() => {
                "requested alignment is not a power of 2"
            }
            _ if n > 8192 => "requested alignment exceeds 8192, the largest badc gives an object",
            _ => return n as u64,
        };
        self.error(ErrorKind::Semantic, span, msg);
        1
    }

    /// FOR starts with an assignment. GNU Modula-2 checks the upper bound
    /// and increment as operands of a comparison and an addition, before
    /// either can be converted by assignment to the counter.
    pub(super) fn check_for_operand(
        &mut self,
        counter: M2TypeId,
        operand: M2TypeId,
        span: Span,
        role: &str,
    ) {
        if self.dialect.gm2()
            && self.types.is_integer(counter)
            && self.types.is_integer(operand)
            && !self.is_unhosted(counter)
            && !self.is_unhosted(operand)
            && self.types.common_numeric(counter, operand).is_none()
        {
            self.error(
                ErrorKind::Type,
                span,
                format!("FOR {role} is not expression-compatible with the control variable"),
            );
        }
    }

    /// A FOR statement's step, a whole-number constant (PIM4 9.8).
    pub(super) fn for_step(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
        counter: M2TypeId,
    ) -> Option<i128> {
        let (v, ty) = self.const_value(unit, id);
        if ty != self.types.ty_error && !self.types.is_integer(ty) {
            self.error(
                ErrorKind::Type,
                unit.expr(id).span,
                "a FOR step is not a whole-number constant",
            );
            return None;
        }
        self.check_for_operand(counter, ty, unit.expr(id).span, "BY step");
        self.ordinal_of(&v, ty, unit.expr(id).span)
    }

    /// `e` with a literal type replaced: by `expected` when it is of the
    /// literal's class, as in an assignment; otherwise a whole number by the
    /// narrowest of INTEGER, CARDINAL, LONGINT and LONGCARD that holds it,
    /// and a real or complex number by its long type.
    pub(super) fn type_literal(&mut self, e: TypedExpr, expected: Option<M2TypeId>) -> TypedExpr {
        let lit = self.types.get(e.ty).kind.clone();
        let ty = match (lit, expected) {
            (M2TypeKind::IntLit, Some(t)) if self.types.is_integer(t) => t,
            (M2TypeKind::RealLit, Some(t)) if self.types.is_real(t) => t,
            (M2TypeKind::ComplexLit, Some(t)) if self.types.is_complex(t) => t,
            (M2TypeKind::IntLit, _) => {
                let n = if let TypedExprKind::Int(n) = e.kind {
                    n
                } else {
                    0
                };
                let t = &self.types;
                [t.ty_integer, t.ty_cardinal, t.ty_longint, t.ty_longcard]
                    .into_iter()
                    .find(|&w| {
                        t.ordinal_bounds(w)
                            .is_some_and(|(lo, hi)| (lo..=hi).contains(&n))
                    })
                    .unwrap_or(t.ty_longcard)
            }
            (M2TypeKind::RealLit | M2TypeKind::ComplexLit, _) => self.types.materialize_lit(e.ty),
            _ => return e,
        };
        self.coerce(e, ty)
    }

    /// The operand of a type transfer to `to`: a whole-number literal takes
    /// `to` when it holds the value, so the bits of a wider literal transfer.
    pub(super) fn transfer_operand(&mut self, e: TypedExpr, to: M2TypeId) -> TypedExpr {
        let holds = match e.kind {
            TypedExprKind::Int(n) if e.ty == self.types.ty_int_lit => self
                .types
                .ordinal_bounds(to)
                .is_some_and(|(lo, hi)| (lo..=hi).contains(&n)),
            _ => true,
        };
        self.type_literal(e, holds.then_some(to))
    }

    /// The value of a constant expression of ordinal type; `None` once
    /// diagnosed.
    pub(super) fn const_ordinal(&mut self, unit: &CompilationUnit, id: ExprId) -> Option<i128> {
        let (v, ty) = self.const_value(unit, id);
        self.ordinal_of(&v, ty, unit.expr(id).span)
    }

    /// The ordinal number of the constant `val` of type `ty`, a
    /// one-character string being a CHAR.
    pub(super) fn ordinal_of(&mut self, val: &ConstVal, ty: M2TypeId, span: Span) -> Option<i128> {
        match *val {
            _ if ty == self.types.ty_error => None,
            ConstVal::Int(n) => Some(n),
            ConstVal::Char(c) => Some(i128::from(c)),
            ConstVal::Bool(b) => Some(i128::from(b)),
            ConstVal::String(ref s) if let Some(c) = short_string_char(s) => Some(i128::from(c)),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "expected ordinal constant expression",
                );
                None
            }
        }
    }

    /// A constant expression's value and type: the expression checked as at
    /// run time, then folded.
    pub(super) fn const_value(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
    ) -> (ConstVal, M2TypeId) {
        self.forming_constant += 1;
        let e = self.check_expr(unit, id, None);
        self.forming_constant -= 1;
        match self.fold_required(&e) {
            Ok(v) if self.unhosted_full.get(&self.types.base_type(e.ty)) == Some(&e.ty) => {
                (v, self.types.ty_int_lit)
            }
            Ok(v) => (v, e.ty),
            Err(()) => (ConstVal::Int(0), self.types.ty_error),
        }
    }

    /// `e` converted to `dst` to be stored at run time. A whole-number
    /// constant outside a subrange `dst` but inside its host type is left to
    /// the run-time range check, with a warning; a constant being formed is
    /// refused as [`Self::coerce`] refuses it.
    pub(super) fn coerce_stored(&mut self, e: TypedExpr, dst: M2TypeId) -> TypedExpr {
        if self.forming_constant == 0
            && let TypedExprKind::Int(v) = e.kind
            && let Some((base, low, high)) = self.outside_subrange(v, dst)
            && self.types.is_integer(base)
            && self.types.is_assignable(dst, e.ty)
            && (self.types.ordinal_bounds(base)).is_some_and(|(lo, hi)| (lo..=hi).contains(&v))
        {
            self.warn(
                ErrorKind::RangeException,
                e.span,
                format!(
                    "the constant {v} is outside the subrange {low}..{high}; \
                     the statement raises a range exception when it runs"
                ),
            );
            return TypedExpr { ty: dst, ..e };
        }
        self.coerce(e, dst)
    }

    /// The host type and bounds of `ty` when it is a subrange excluding `v`.
    pub(in super::super) fn outside_subrange(
        &self,
        v: i128,
        ty: M2TypeId,
    ) -> Option<(M2TypeId, i128, i128)> {
        match self.types.get(self.types.resolve_opaque(ty)).kind {
            M2TypeKind::Subrange {
                base, low, high, ..
            } if !(low..=high).contains(&v) => Some((base, low, high)),
            _ => None,
        }
    }

    /// `v`, of type `ty`, when it lies in the type's range; a whole number
    /// outside it is diagnosed rather than wrapped.
    pub(super) fn in_range(&mut self, v: i128, ty: M2TypeId, span: Span) -> bool {
        let bounds = match self.types.storage_bounds(ty) {
            Some(b) => Some(b),
            None if self.types.is_integer(ty) => {
                self.types.ordinal_bounds(self.types.resolve_opaque(ty))
            }
            None => None,
        };
        let Some((lo, hi)) = bounds else {
            return true;
        };
        if (lo..=hi).contains(&v) {
            return true;
        }
        self.error(
            ErrorKind::Semantic,
            span,
            format!("the constant {v} is outside the type's range {lo}..{hi}"),
        );
        false
    }

    pub(super) fn synthesize_open_array_ctor_type(
        &mut self,
        unit: &CompilationUnit,
        elem_ty_ident: &QualIdent,
        elements: &[ConstructorElement],
        span: Span,
    ) -> M2TypeId {
        let elem = self.resolve_named_type(elem_ty_ident);
        if elem == self.types.ty_error {
            return self.types.ty_error;
        }
        let mut total: u64 = 0;
        for el in elements {
            match el {
                ConstructorElement::Single(_) => {
                    total = total.saturating_add(1);
                }
                ConstructorElement::Repeated { count, .. } => {
                    let n = self.const_ordinal(unit, *count).unwrap_or(0);
                    if n > 0 {
                        total = total.saturating_add(n as u64);
                    }
                }
                ConstructorElement::Range { span: rspan, .. } => {
                    self.error(
                        ErrorKind::Type,
                        *rspan,
                        "range element is not allowed in array constructors",
                    );
                }
            }
        }
        let len = total.max(1);
        let idx_ty = self.types.add(
            M2TypeKind::Subrange {
                packed: false,
                base: self.types.ty_cardinal,
                low: 0,
                high: (len - 1) as i128,
            },
            4,
            4,
        );
        let esz = self.types.get(elem).size;
        let eal = self.types.get(elem).align.max(1);
        let stride = esz.checked_next_multiple_of(eal).unwrap_or(u64::MAX / 2);
        let size = match stride.checked_mul(total) {
            Some(t) if t <= (u64::MAX / 2) => t,
            _ => {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "array constructor byte size exceeds supported maximum",
                );
                0
            }
        };
        self.types.add(
            M2TypeKind::Array {
                index: idx_ty,
                low: 0,
                len: total,
                elem,
                elem_stride: stride,
            },
            size,
            eal,
        )
    }

    pub(super) fn eval_min_max(
        &mut self,
        tid: M2TypeId,
        is_max: bool,
        span: Span,
    ) -> (ConstVal, M2TypeId) {
        let resolved = self.types.resolve_opaque(tid);
        if resolved == self.types.ty_error {
            return (ConstVal::Int(0), resolved);
        }
        if let Some((lo, hi)) = self.types.ordinal_bounds(resolved) {
            let v = if is_max { hi } else { lo };
            let base = self.types.base_type(resolved);
            let cv = if base == self.types.ty_boolean {
                ConstVal::Bool(v != 0)
            } else if base == self.types.ty_char {
                ConstVal::Char(v as u32)
            } else {
                ConstVal::Int(v)
            };
            return (cv, tid);
        }
        match self.types.get(resolved).kind {
            M2TypeKind::Set { base, .. } => self.eval_min_max(base, is_max, span),
            M2TypeKind::Real(w) => {
                let max = w.max();
                (ConstVal::Real(if is_max { max } else { -max }), tid)
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "MIN/MAX requires ordinal, real, or set type",
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
        }
    }

    pub(super) fn resolve_type_arg(&mut self, unit: &CompilationUnit, id: ExprId) -> M2TypeId {
        let expr = unit.expr(id);
        if let ExprKind::Designator(d) = &expr.kind
            && let Ok(q) = d.clone().into_qual_ident()
        {
            return self.resolve_named_type(&q);
        }
        self.error(ErrorKind::Type, expr.span, "expected type name");
        self.types.ty_error
    }

    pub(super) fn resolve_type_or_var_type(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
    ) -> M2TypeId {
        let expr = unit.expr(id);
        if let ExprKind::Designator(d) = &expr.kind
            && let Ok(q) = d.clone().into_qual_ident()
            && let Some(Sym::Type(tid)) = self.lookup_qual_silent(&q)
        {
            return tid;
        }
        let te = self.check_expr(unit, id, None);
        te.ty
    }
}
