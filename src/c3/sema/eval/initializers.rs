//! Constant object images, backing storage, and designated initializers.

use alloc::vec::Vec;

use super::{Analyzer, ConstVal, DesignatedPlace, Expr, TypeId, TypeKind, UnionPick};

impl Analyzer {
    pub(crate) fn serialize_const_bytes(&self, v: &ConstVal, ty: TypeId) -> Option<Vec<u8>> {
        let ut = self.types.underlying_repr(ty);
        let sz = self.types.size_of(ut) as usize;
        match (self.types.get(ut).kind.clone(), v) {
            (TypeKind::Bool, ConstVal::Bool(b)) => Some(alloc::vec![u8::from(*b)]),
            (TypeKind::Int { .. }, ConstVal::Int(n)) => {
                let le = n.to_le_bytes();
                Some(le[..sz.min(16)].to_vec())
            }
            (TypeKind::Int { .. }, ConstVal::Uint(n)) => {
                let le = n.to_le_bytes();
                Some(le[..sz.min(16)].to_vec())
            }
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: false,
                },
                ConstVal::Float(f),
            ) => Some(
                crate::c3::float16::f64_to_f16_bits(*f)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: false,
                },
                ConstVal::Int(n),
            ) => Some(
                crate::c3::float16::u128_to_f16_bits_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: false,
                },
                ConstVal::Uint(n),
            ) => Some(
                crate::c3::float16::u128_to_f16_bits_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: true,
                },
                ConstVal::Float(f),
            ) => Some(
                crate::c3::float16::f64_to_bf16_bits(*f)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: true,
                },
                ConstVal::Int(n),
            ) => Some(
                crate::c3::float16::u128_to_bf16_bits_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: true,
                },
                ConstVal::Uint(n),
            ) => Some(
                crate::c3::float16::u128_to_bf16_bits_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 32, .. }, ConstVal::Float(f)) => {
                Some((*f as f32).to_le_bytes().to_vec())
            }
            (TypeKind::Float { bits: 32, .. }, ConstVal::Int(n)) => Some(
                crate::c3::float16::u128_to_f32_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 32, .. }, ConstVal::Uint(n)) => Some(
                crate::c3::float16::u128_to_f32_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 64, .. }, ConstVal::Float(f)) => {
                Some(f.to_le_bytes().to_vec())
            }
            (TypeKind::Float { bits: 64, .. }, ConstVal::Int(n)) => Some(
                crate::c3::float16::u128_to_f64_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 64, .. }, ConstVal::Uint(n)) => Some(
                crate::c3::float16::u128_to_f64_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (_, ConstVal::Null) => Some(alloc::vec![0u8; sz]),
            (TypeKind::Slice(_), ConstVal::GlobalSlice { gid, len }) if *gid == u32::MAX => {
                let psz = self.types.ptr_size() as usize;
                let mut out = alloc::vec![0u8; 2 * psz];
                let len_bytes = len.to_le_bytes();
                out[psz..2 * psz].copy_from_slice(&len_bytes[..psz]);
                Some(out)
            }
            (
                TypeKind::Array { elem, len } | TypeKind::Vector { elem, len },
                ConstVal::List(items),
            ) => {
                let esz = self.types.size_of(elem) as usize;
                let mut out = Vec::with_capacity((len as usize).saturating_mul(esz));
                for i in 0..(len as usize) {
                    let it = items
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| self.zero_const(elem));
                    let conv = self.cast_const_val(it, elem)?;
                    out.extend_from_slice(&self.serialize_const_bytes(&conv, elem)?);
                }
                Some(out)
            }
            (TypeKind::Slice(_), ConstVal::Bytes(_) | ConstVal::String(_)) => None,
            (TypeKind::Ptr(_), ConstVal::String(_)) => None,
            (_, ConstVal::Bytes(b) | ConstVal::String(b)) => {
                let mut out = alloc::vec![0u8; sz];
                let n = b.len().min(sz);
                out[..n].copy_from_slice(&b[..n]);
                Some(out)
            }
            _ => None,
        }
    }

    pub(crate) fn eval_const_for_type(&mut self, expr: &Expr, ty: TypeId) -> Option<ConstVal> {
        let res = if let Some(gmod) = self.generic_inst_mod_of_type(ty) {
            let prev = self.generic_infer_mod.replace(gmod);
            let res = self.eval_const_for_type_inner(expr, ty);
            self.generic_infer_mod = prev;
            res
        } else {
            self.eval_const_for_type_inner(expr, ty)
        };
        res.map(|v| self.bytes_as_scalar(v, ty))
    }

    /// Provisional declaration checks and explicitly typed constant
    /// operands use the same initializer conversion and folding as globals.
    fn eval_const_for_type_inner(&mut self, expr: &Expr, ty: TypeId) -> Option<ConstVal> {
        let te = self.check_const_input(expr, Some(ty))?;
        self.fold_init_or_object(te)
    }

    pub(crate) fn alloc_const_slice_backing(
        &mut self,
        items: &[ConstVal],
        elem_ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::GlobalId {
        let arr_ty = self.types.make_array(elem_ty, items.len() as u64);
        let mut packed = Vec::new();
        let mut all_bytes = true;
        for item in items {
            if let Some(b) = self.serialize_const_bytes(item, elem_ty) {
                packed.extend_from_slice(&b);
            } else {
                all_bytes = false;
                break;
            }
        }
        if all_bytes {
            return self
                .alloc_static_const_global(arr_ty, crate::c3::hir::GlobalInit::Bytes(packed));
        }
        let exprs: Vec<crate::c3::hir::TypedExpr> = items
            .iter()
            .cloned()
            .map(|cv| self.const_val_to_init_expr(cv, elem_ty, span))
            .collect();
        self.alloc_static_const_global(
            arr_ty,
            crate::c3::hir::GlobalInit::RuntimeExpr {
                expr: crate::c3::hir::TypedExpr {
                    kind: crate::c3::hir::TypedExprKind::ArrayLit(exprs),
                    ty: arr_ty,
                    span,
                },
                locals: Vec::new(),
            },
        )
    }

    pub(crate) fn const_val_to_init_expr(
        &mut self,
        cv: ConstVal,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::TypedExpr {
        use crate::c3::hir::{TypedExpr, TypedExprKind};
        let kind = match cv {
            ConstVal::ListItem { ty: item_ty, value } => {
                let item = self.materialize_const_val(*value, Some(item_ty), Some(ty), span);
                return self.coerce_expr(item, ty);
            }
            ConstVal::String(b) => TypedExprKind::StringLit(b),
            ConstVal::Bytes(b) => TypedExprKind::BytesLit(b),
            ConstVal::Fn(fid) => TypedExprKind::FnRef(crate::c3::hir::FnId(fid)),
            ConstVal::List(items) => self.const_list_init(items, ty, span),
            ConstVal::Member { .. } => self.unconvertible_const(&cv, ty, span),
            other => TypedExprKind::Const(other),
        };
        TypedExpr { kind, ty, span }
    }

    /// The compile-time list `items` as an initializer of type `ty`.
    fn const_list_init(
        &mut self,
        items: Vec<ConstVal>,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::TypedExprKind {
        let ut = self.types.unwrap_distinct(self.types.unwrap_optional(ty));
        let listed = matches!(
            self.types.get(ut).kind,
            TypeKind::Bitstruct(_)
                | TypeKind::Array { .. }
                | TypeKind::Vector { .. }
                | TypeKind::Slice(_)
                | TypeKind::Struct(_)
        );
        if !listed {
            return self.unconvertible_const(&ConstVal::List(items), ty, span);
        }
        self.materialize_const_list(items, Some(ty), Some(ty), span)
            .kind
    }

    /// A compile-time value sema has no initializer form for at `ty`.
    fn unconvertible_const(
        &self,
        cv: &ConstVal,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::TypedExprKind {
        panic!(
            "internal compiler error: a constant {} has no initializer as `{}` at {}",
            cv.form_name(),
            self.types.type_name(ty),
            self.source_position(span)
        )
    }

    pub(crate) fn alloc_const_val_global(
        &mut self,
        cv: ConstVal,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> Option<crate::c3::hir::GlobalId> {
        if let Some(bytes) = self.serialize_const_bytes(&cv, ty) {
            return Some(
                self.alloc_static_const_global(ty, crate::c3::hir::GlobalInit::Bytes(bytes)),
            );
        }
        if let ConstVal::String(ref bytes) = cv
            && self.types.is_slice(ty)
        {
            return Some(self.alloc_static_const_global(
                ty,
                crate::c3::hir::GlobalInit::StringSlice(bytes.clone()),
            ));
        }
        if let ConstVal::Fn(fid) = cv {
            return Some(self.alloc_static_const_global(
                ty,
                crate::c3::hir::GlobalInit::RuntimeExpr {
                    expr: crate::c3::hir::TypedExpr {
                        kind: crate::c3::hir::TypedExprKind::FnRef(crate::c3::hir::FnId(fid)),
                        ty,
                        span,
                    },
                    locals: Vec::new(),
                },
            ));
        }
        if matches!(
            cv,
            ConstVal::GlobalAddr { .. }
                | ConstVal::GlobalSlice { .. }
                | ConstVal::GlobalValue { .. }
        ) {
            return Some(self.alloc_static_const_global(
                ty,
                crate::c3::hir::GlobalInit::RuntimeExpr {
                    expr: crate::c3::hir::TypedExpr {
                        kind: crate::c3::hir::TypedExprKind::Const(cv),
                        ty,
                        span,
                    },
                    locals: Vec::new(),
                },
            ));
        }
        None
    }

    /// Resolve a simple, nested, or range initializer designator (`.a.b`, `.data[0]`,
    /// `.c[0..1]`, `[0..2]`, bitstruct field) to all target `(byte_offset, field_type, bitfield)` entries.
    pub(crate) fn resolve_designator_paths(
        &mut self,
        root_ty: TypeId,
        des: &crate::c3::ast::Designator,
    ) -> Vec<DesignatedPlace> {
        use crate::c3::ast::Designator;
        let parts: &[Designator] = match des {
            Designator::Nested(ps) => ps.as_slice(),
            single => core::slice::from_ref(single),
        };
        if !self.require_layout(root_ty) {
            return Vec::new();
        }
        let mut states: Vec<DesignatedPlace> =
            alloc::vec![(0u64, self.types.unwrap_distinct(root_ty), None, Vec::new())];
        for part in parts {
            let mut next_states = Vec::new();
            for (cur_off, cur_ty, _, picks) in states {
                let cur_ty = self.types.unwrap_distinct(cur_ty);
                match part {
                    Designator::Field(name) => {
                        if let TypeKind::Bitstruct(ref b) = self.types.get(cur_ty).kind {
                            if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| &f.0 == name) {
                                let bf = crate::c3::types::BitFieldInfo {
                                    backing: b.backing,
                                    bit_lo: *lo,
                                    bit_width: *w,
                                    is_bigendian: b.is_bigendian,
                                };
                                next_states.push((cur_off, *fty, Some(bf), picks.clone()));
                            }
                        } else if let TypeKind::Vector { elem, len } = self.types.get(cur_ty).kind
                            && let Some(lanes) =
                                crate::c3::sema::validate_types::parse_vector_init_swizzle(name)
                        {
                            let esz = self.types.size_of(elem);
                            for l in lanes {
                                if u64::from(l) < len {
                                    next_states.push((
                                        cur_off + u64::from(l) * esz,
                                        elem,
                                        None,
                                        picks.clone(),
                                    ));
                                }
                            }
                        } else if let Some((off, fty, bf)) = self.types.lookup_field(cur_ty, name) {
                            let mut picks = picks.clone();
                            if !self.union_picks(cur_ty, name, cur_off, true, &mut picks) {
                                picks.push(UnionPick {
                                    offset: cur_off,
                                    member: None,
                                });
                            }
                            next_states.push((cur_off + off, fty, bf, picks));
                        }
                    }
                    Designator::FieldEval(fe) => {
                        if let Some(name) = self.eval_const_str_name(fe) {
                            if let TypeKind::Bitstruct(ref b) = self.types.get(cur_ty).kind {
                                if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| f.0 == name)
                                {
                                    let bf = crate::c3::types::BitFieldInfo {
                                        backing: b.backing,
                                        bit_lo: *lo,
                                        bit_width: *w,
                                        is_bigendian: b.is_bigendian,
                                    };
                                    next_states.push((cur_off, *fty, Some(bf), picks.clone()));
                                }
                            } else if let Some((off, fty, bf)) =
                                self.types.lookup_field(cur_ty, &name)
                            {
                                let mut picks = picks.clone();
                                if !self.union_picks(cur_ty, &name, cur_off, true, &mut picks) {
                                    picks.push(UnionPick {
                                        offset: cur_off,
                                        member: None,
                                    });
                                }
                                next_states.push((cur_off + off, fty, bf, picks));
                            }
                        }
                    }
                    Designator::Index(ie) => {
                        if let Some(idx) = self.eval_const_int(ie)
                            && idx >= 0
                            && let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
                                self.types.get(cur_ty).kind
                            && (idx as u64) < len
                        {
                            let esz = self.types.size_of(elem);
                            if let Some(byte_off) = (idx as u64).checked_mul(esz)
                                && let Some(next_off) = cur_off.checked_add(byte_off)
                            {
                                next_states.push((next_off, elem, None, picks.clone()));
                            }
                        }
                    }
                    Designator::IndexRange(lo_e, hi_e) => {
                        if let (Some(lo), Some(hi)) =
                            (self.eval_const_int(lo_e), self.eval_const_int(hi_e))
                            && lo >= 0
                            && hi >= lo
                            && let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
                                self.types.get(cur_ty).kind
                            && len > 0
                            && (lo as u64) < len
                        {
                            let esz = self.types.size_of(elem);
                            let last = (hi as u64).min(len - 1);
                            for i in (lo as u64)..=last {
                                if let Some(byte_off) = i.checked_mul(esz)
                                    && let Some(next_off) = cur_off.checked_add(byte_off)
                                {
                                    next_states.push((next_off, elem, None, picks.clone()));
                                }
                                if next_states.len() >= 4096 {
                                    break;
                                }
                            }
                        }
                    }
                    Designator::Nested(_) => {}
                }
            }
            if next_states.is_empty() {
                return Vec::new();
            }
            states = next_states;
        }
        states
    }

    pub(crate) fn eval_const_slice_bounds(
        &mut self,
        total: usize,
        start: Option<&Expr>,
        end: Option<&Expr>,
        is_len: bool,
        start_from_end: bool,
        end_from_end: bool,
    ) -> Option<(usize, usize)> {
        let lo = match start {
            None => 0usize,
            Some(se) => {
                let v = self.eval_const_int(se)?;
                if v < 0 {
                    return None;
                }
                let u = usize::try_from(v).ok()?;
                if start_from_end {
                    total.checked_sub(u)?
                } else {
                    u
                }
            }
        };
        let hi = match end {
            None => total,
            Some(ee) => {
                let v = self.eval_const_int(ee)?;
                if v < 0 {
                    return None;
                }
                let u = usize::try_from(v).ok()?;
                if is_len {
                    lo.checked_add(u)?
                } else if end_from_end {
                    total.checked_sub(u)?.checked_add(1)?
                } else {
                    u.checked_add(1)?
                }
            }
        };
        if lo > total || hi > total || hi < lo {
            return None;
        }
        Some((lo, hi))
    }
}
