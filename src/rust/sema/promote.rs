//! Constant values as HIR: the literals and patterns that stand for them, and the constant
//! operands of `&` that become statics.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::const_eval::{self, ConstVal};
use super::{RustError, Sema};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::diag::Phase;
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

impl Sema {
    pub(crate) fn const_val_to_hir(&self, cv: &ConstVal, ty: TypeId, span: Span) -> HirExpr {
        match cv {
            ConstVal::Unit | ConstVal::UntypedNone | ConstVal::LocalRef { .. } => HirExpr {
                kind: HirExprKind::Unit,
                ty,
                span,
            },
            ConstVal::Int(v) => HirExpr {
                kind: HirExprKind::IntLit(*v),
                ty,
                span,
            },
            ConstVal::Float(f) => HirExpr {
                kind: HirExprKind::FloatLit(*f),
                ty,
                span,
            },
            ConstVal::Bool(b) => HirExpr {
                kind: HirExprKind::BoolLit(*b),
                ty,
                span,
            },
            ConstVal::Char(c) => HirExpr {
                kind: HirExprKind::CharLit(*c),
                ty,
                span,
            },
            ConstVal::Str(s) => HirExpr {
                kind: HirExprKind::StrLit(s.clone()),
                ty,
                span,
            },
            ConstVal::Bytes(b) => HirExpr {
                kind: HirExprKind::ByteStrLit(b.clone()),
                ty,
                span,
            },
            ConstVal::FnRef(fid) => HirExpr {
                kind: HirExprKind::FnRef(*fid),
                ty,
                span,
            },
            ConstVal::ExternFnRef(eid) => HirExpr {
                kind: HirExprKind::ExternFnRef(*eid),
                ty,
                span,
            },
            ConstVal::DeferredGlobal(gid) => HirExpr {
                kind: HirExprKind::Global(*gid),
                ty,
                span,
            },
            ConstVal::GlobalRef(gid) => HirExpr {
                kind: HirExprKind::Global(*gid),
                ty,
                span,
            },
            ConstVal::Aggregate { bytes, relocs, .. } => HirExpr {
                kind: HirExprKind::ConstBytes(Box::new(HirConstBytes {
                    bytes: bytes.clone(),
                    align: self.types.align_of(ty).max(1) as usize,
                    relocs: relocs.clone(),
                })),
                ty,
                span,
            },
        }
    }

    pub(crate) fn const_val_to_pat(
        &self,
        cv: &ConstVal,
        ty: TypeId,
        span: Span,
    ) -> Result<HirPat, RustError> {
        match cv {
            ConstVal::Unit => Ok(HirPat {
                kind: HirPatKind::Wildcard,
                ty,
                span,
            }),
            ConstVal::UntypedNone => {
                if let TypeKind::Enum(et) = self.types.get(ty)
                    && let Some((vi, var)) = et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == "None" && v.fields.is_empty())
                {
                    return Ok(HirPat {
                        kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                            variant_idx: vi,
                            discriminant: var.discriminant,
                            fields: Vec::new(),
                        })),
                        ty,
                        span,
                    });
                }
                Ok(HirPat {
                    kind: HirPatKind::Wildcard,
                    ty,
                    span,
                })
            }
            ConstVal::Int(v) => {
                if let TypeKind::Enum(et) = self.types.get(ty)
                    && let Some(vi) = et.variants.iter().position(|var| var.discriminant == *v)
                {
                    return Ok(HirPat {
                        kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                            variant_idx: vi,
                            discriminant: *v,
                            fields: Vec::new(),
                        })),
                        ty,
                        span,
                    });
                }
                Ok(HirPat {
                    kind: HirPatKind::IntLit(*v),
                    ty,
                    span,
                })
            }
            ConstVal::Bool(b) => Ok(HirPat {
                kind: HirPatKind::BoolLit(*b),
                ty,
                span,
            }),
            ConstVal::Char(c) => Ok(HirPat {
                kind: HirPatKind::IntLit(i128::from(*c)),
                ty,
                span,
            }),
            ConstVal::Float(f) => Ok(HirPat {
                kind: HirPatKind::FloatLit(*f),
                ty,
                span,
            }),
            ConstVal::Str(s) => Ok(HirPat {
                kind: HirPatKind::StrLit(s.clone()),
                ty,
                span,
            }),
            ConstVal::Bytes(b) => Ok(HirPat {
                kind: HirPatKind::ByteStrLit(b.clone()),
                ty,
                span,
            }),
            ConstVal::Aggregate { bytes, relocs } => {
                const_bytes_to_pat(&self.types, bytes, relocs, 0, ty, span)
            }
            _ => Err(RustError::new(
                Phase::Sema,
                span,
                "constant value cannot be used as a pattern",
            )),
        }
    }

    pub(crate) fn promote_ref(
        &mut self,
        hi: &HirExpr,
        ref_ty: TypeId,
        span: Span,
    ) -> Option<HirExpr> {
        // Preserve higher base alignment on `&CONST.field` (e.g. `AlignedTags { _align: [u64; 0], tags: [u8; 8] }`).
        if let HirExprKind::Field {
            base,
            field_idx,
            offset,
            is_packed,
        } = &hi.kind
            && self.types.align_of(base.ty) > self.types.align_of(hi.ty)
            && let Some(gid) = self.promote_const_hir_global(base, span)
        {
            return Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(HirExpr {
                                kind: HirExprKind::Global(gid),
                                ty: base.ty,
                                span: base.span,
                            }),
                            field_idx: *field_idx,
                            offset: *offset,
                            is_packed: *is_packed,
                        },
                        ty: hi.ty,
                        span: hi.span,
                    }),
                },
                ty: ref_ty,
                span,
            });
        }
        if let Some(gid) = self.promote_const_hir_global(hi, span) {
            return Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Global(gid),
                        ty: hi.ty,
                        span,
                    }),
                },
                ty: ref_ty,
                span,
            });
        }
        // Promote constant base of `&CONST_ARR[i]` so dynamic indexing returns `'static` refs.
        if let HirExprKind::Index { base, index } = &hi.kind
            && let Some(gid) = self.promote_const_hir_global(base, span)
        {
            return Some(HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Index {
                            base: Box::new(HirExpr {
                                kind: HirExprKind::Global(gid),
                                ty: base.ty,
                                span: base.span,
                            }),
                            index: index.clone(),
                        },
                        ty: hi.ty,
                        span: hi.span,
                    }),
                },
                ty: ref_ty,
                span,
            });
        }
        None
    }

    fn hir_expr_value_needs_drop(&mut self, expr: &HirExpr) -> bool {
        if !self.type_needs_drop(expr.ty) {
            return false;
        }
        match &expr.kind {
            HirExprKind::ConstBytes(_) => false,
            HirExprKind::EnumInit(ei) => {
                self.has_explicit_drop_impl(expr.ty)
                    || ei
                        .fields
                        .iter()
                        .any(|(_, fe)| self.hir_expr_value_needs_drop(fe))
            }
            HirExprKind::StructInit { fields } => {
                self.has_explicit_drop_impl(expr.ty)
                    || self.box_inner_ty(expr.ty).is_some()
                    || fields
                        .iter()
                        .any(|(_, fe)| self.hir_expr_value_needs_drop(fe))
            }
            HirExprKind::TupleInit(elems) | HirExprKind::ArrayInit(elems) => {
                elems.iter().any(|el| self.hir_expr_value_needs_drop(el))
            }
            HirExprKind::ArrayRepeat { value, len } => {
                *len > 0 && self.hir_expr_value_needs_drop(value)
            }
            _ => true,
        }
    }

    fn promote_const_hir_global(&mut self, expr: &HirExpr, span: Span) -> Option<GlobalId> {
        self.demand_layout(expr.ty, span).ok()?;
        if self.types.is_unsized(expr.ty)
            || self.hir_expr_value_needs_drop(expr)
            || self.types.has_interior_mutability(expr.ty)
        {
            return None;
        }
        let init = if crate::rust::next() {
            if !self.is_promotable(expr) {
                return None;
            }
            // An expression that fails is evaluated at run time.
            let (bytes, relocs) = self.interpret_data(&[], expr).ok()?;
            HirGlobalInit::of(bytes, relocs)
        } else {
            if self.types.size_of(expr.ty) > (1 << 20) {
                return None;
            }
            let cv = self.eval_hir(expr, true)?;
            let sz = self.types.size_of(expr.ty) as usize;
            let mut bytes = vec![0u8; sz.max(1)];
            let mut relocs = Vec::new();
            cv.encode(&self.types, expr.ty, 0, &mut bytes, &mut relocs);
            HirGlobalInit::Bytes { bytes, relocs }
        };
        let (size, align) = (self.types.size_of(expr.ty), self.types.align_of(expr.ty));
        let key = (size, align, init);
        if let Some(&id) = self.constants.promoted.get(&key) {
            return Some(id);
        }
        let id = GlobalId(self.globals.len() as u32);
        let init = key.2.clone();
        self.constants.promoted.insert(key, id);
        self.globals
            .push(HirGlobal::constant(id, "promoted", expr.ty, init, span));
        Some(id)
    }

    /// Whether the value of `e` is the same each time, so that a reference to it can point to
    /// one static. No function is called.
    fn is_promotable(&mut self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Unit
            | HirExprKind::IntLit(_)
            | HirExprKind::FloatLit(_)
            | HirExprKind::BoolLit(_)
            | HirExprKind::CharLit(_)
            | HirExprKind::StrLit(_)
            | HirExprKind::ByteStrLit(_)
            | HirExprKind::FnRef(_)
            | HirExprKind::ExternFnRef(_)
            | HirExprKind::ConstBytes(_) => true,
            HirExprKind::SizeOf(ty) | HirExprKind::AlignOf(ty) => {
                self.async_layouts_finalized || !self.type_contains_async_future(*ty)
            }
            HirExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr,
            } => {
                matches!(expr.kind, HirExprKind::Global(_))
                    || !self.hir_expr_value_needs_drop(expr)
                        && !self.types.has_interior_mutability(expr.ty)
                        && self.is_promotable(expr)
            }
            HirExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not | UnaryOp::Deref,
                expr,
            }
            | HirExprKind::Cast { expr }
            | HirExprKind::Transmute(expr)
            | HirExprKind::UnsizeToDyn { expr, .. }
            | HirExprKind::DynUpcast { expr, .. }
            | HirExprKind::SliceLen(expr)
            | HirExprKind::SlicePtr(expr)
            | HirExprKind::Field { base: expr, .. }
            | HirExprKind::UnionField { base: expr, .. }
            | HirExprKind::UnionInit { value: expr, .. }
            | HirExprKind::ArrayRepeat { value: expr, .. }
            | HirExprKind::ArrayToSlice {
                array_ptr: expr, ..
            } => self.is_promotable(expr),
            HirExprKind::Binary { lhs: a, rhs: b, .. }
            | HirExprKind::Index { base: a, index: b }
            | HirExprKind::MakeSlice { ptr: a, len: b } => {
                self.is_promotable(a) && self.is_promotable(b)
            }
            HirExprKind::TupleInit(es) | HirExprKind::ArrayInit(es) => {
                es.iter().all(|e| self.is_promotable(e))
            }
            HirExprKind::StructInit { fields } => fields.iter().all(|(_, e)| self.is_promotable(e)),
            HirExprKind::EnumInit(init) => init.fields.iter().all(|(_, e)| self.is_promotable(e)),
            HirExprKind::Block { block, .. } => {
                let tail = block.tail.as_deref().filter(|_| block.stmts.is_empty());
                tail.is_some_and(|e| self.is_promotable(e))
            }
            _ => false,
        }
    }

    /// The value of a constant expression.
    pub(crate) fn eval_hir_const(&mut self, e: &HirExpr) -> Option<ConstVal> {
        self.eval_hir(e, true)
    }

    /// The value of `e` if it is known; calls are evaluated if `calls`.
    fn eval_hir(&mut self, e: &HirExpr, calls: bool) -> Option<ConstVal> {
        match &e.kind {
            HirExprKind::Unit => Some(ConstVal::Unit),
            HirExprKind::BoolLit(b) => Some(ConstVal::Bool(*b)),
            HirExprKind::CharLit(c) => Some(ConstVal::Char(*c)),
            HirExprKind::IntLit(v) => Some(ConstVal::Int(*v)),
            HirExprKind::FloatLit(f) => Some(ConstVal::Float(*f)),
            HirExprKind::StrLit(s) => Some(ConstVal::Str(s.clone())),
            HirExprKind::ByteStrLit(b) => Some(ConstVal::Bytes(b.clone())),
            HirExprKind::FnRef(fid) => Some(ConstVal::FnRef(*fid)),
            HirExprKind::ExternFnRef(eid) => Some(ConstVal::ExternFnRef(*eid)),
            HirExprKind::ConstBytes(cb) => Some(ConstVal::Aggregate {
                bytes: cb.bytes.clone(),
                relocs: cb.relocs.clone(),
            }),
            HirExprKind::Field {
                base,
                field_idx,
                offset,
                ..
            } => match &base.kind {
                HirExprKind::TupleInit(elems) => elems
                    .get(*field_idx)
                    .and_then(|el| self.eval_hir(el, calls)),
                HirExprKind::StructInit { fields } => fields
                    .iter()
                    .find(|(idx, _)| idx == field_idx)
                    .and_then(|(_, fe)| self.eval_hir(fe, calls)),
                _ => {
                    let bv = self.eval_hir(base, calls)?;
                    let ConstVal::Aggregate { bytes, relocs } = bv else {
                        return None;
                    };
                    let off = *offset as usize;
                    let sz = self.types.size_of(e.ty) as usize;
                    if sz == 0 {
                        return Some(ConstVal::Unit);
                    }
                    if off + sz > bytes.len() {
                        return None;
                    }
                    Some(const_eval::decode_const_val(
                        &self.types,
                        e.ty,
                        off,
                        &bytes,
                        &relocs,
                    ))
                }
            },
            HirExprKind::UnionField { base, .. } => {
                let bv = self.eval_hir(base, calls)?;
                let ConstVal::Aggregate { bytes, relocs } = bv else {
                    return None;
                };
                let sz = self.types.size_of(e.ty) as usize;
                if sz == 0 {
                    return Some(ConstVal::Unit);
                }
                if sz > bytes.len() {
                    return None;
                }
                Some(const_eval::decode_const_val(
                    &self.types,
                    e.ty,
                    0,
                    &bytes,
                    &relocs,
                ))
            }
            HirExprKind::Index { base, index } => {
                let ConstVal::Int(idx) = self.eval_hir(index, calls)? else {
                    return None;
                };
                if idx < 0 {
                    return None;
                }
                match &base.kind {
                    HirExprKind::ArrayInit(elems) => elems
                        .get(idx as usize)
                        .and_then(|el| self.eval_hir(el, calls)),
                    HirExprKind::ArrayRepeat { value, len } => {
                        if (idx as u64) < *len {
                            self.eval_hir(value, calls)
                        } else {
                            None
                        }
                    }
                    _ => {
                        let TypeKind::Array { elem, len } = self.types.get(base.ty).clone() else {
                            return None;
                        };
                        if (idx as u64) >= len {
                            return None;
                        }
                        let ConstVal::Aggregate { bytes, relocs } = self.eval_hir(base, calls)?
                        else {
                            return None;
                        };
                        let esz = self.types.size_of(elem) as usize;
                        if esz == 0 {
                            return Some(ConstVal::Unit);
                        }
                        let off = (idx as usize).checked_mul(esz)?;
                        if off + esz > bytes.len() {
                            return None;
                        }
                        Some(const_eval::decode_const_val(
                            &self.types,
                            elem,
                            off,
                            &bytes,
                            &relocs,
                        ))
                    }
                }
            }
            HirExprKind::TupleInit(elems) => {
                let TypeKind::Tuple(tt) = self.types.get(e.ty).clone() else {
                    return None;
                };
                let mut bytes = vec![0u8; tt.size as usize];
                let mut relocs = Vec::new();
                for (i, el) in elems.iter().enumerate() {
                    let cv = self.eval_hir(el, calls)?;
                    let off = tt.offsets[i] as usize;
                    let esz = self.types.size_of(el.ty) as usize;
                    if off + esz <= bytes.len() {
                        cv.encode(
                            &self.types,
                            el.ty,
                            off,
                            &mut bytes[off..off + esz],
                            &mut relocs,
                        );
                    }
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::ArrayInit(elems) => {
                let TypeKind::Array { elem, .. } = self.types.get(e.ty).clone() else {
                    return None;
                };
                let esz = self.types.size_of(elem) as usize;
                let total = self.types.size_of(e.ty) as usize;
                let mut bytes = vec![0u8; total];
                let mut relocs = Vec::new();
                for (i, el) in elems.iter().enumerate() {
                    let cv = self.eval_hir(el, calls)?;
                    let off = i * esz;
                    if off + esz <= bytes.len() {
                        cv.encode(
                            &self.types,
                            elem,
                            off,
                            &mut bytes[off..off + esz],
                            &mut relocs,
                        );
                    }
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::ArrayRepeat { value, len } => {
                let TypeKind::Array { elem, .. } = self.types.get(e.ty).clone() else {
                    return None;
                };
                let cv = self.eval_hir(value, calls)?;
                let esz = self.types.size_of(elem) as usize;
                let total = self.types.size_of(e.ty) as usize;
                if esz == 0 {
                    return Some(ConstVal::Aggregate {
                        bytes: Vec::new(),
                        relocs: Vec::new(),
                    });
                }
                if total > (4 << 20) {
                    return None;
                }
                let mut bytes = vec![0u8; total];
                let mut relocs = Vec::new();
                for i in 0..(*len as usize) {
                    let off = i * esz;
                    if off + esz <= bytes.len() {
                        cv.encode(
                            &self.types,
                            elem,
                            off,
                            &mut bytes[off..off + esz],
                            &mut relocs,
                        );
                    }
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::StructInit { fields } => {
                let TypeKind::Struct(st) = self.types.get(e.ty).clone() else {
                    return None;
                };
                let mut bytes = vec![0u8; st.size as usize];
                let mut relocs = Vec::new();
                for (fidx, fe) in fields {
                    let cv = self.eval_hir(fe, calls)?;
                    let fi = st.fields.get(*fidx)?;
                    let off = fi.offset as usize;
                    let fsz = self.types.size_of(fi.ty) as usize;
                    if off + fsz <= bytes.len() {
                        cv.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::EnumInit(ei) => {
                let HirEnumInit {
                    variant_idx,
                    discriminant,
                    fields,
                } = ei.as_ref();
                let TypeKind::Enum(et) = self.types.get(e.ty).clone() else {
                    return None;
                };
                if !et.has_payload {
                    return Some(ConstVal::Int(*discriminant));
                }
                let v = et.variants.get(*variant_idx)?;
                let mut bytes = vec![0u8; et.size as usize];
                let mut relocs = Vec::new();
                if let Some(niche) = et.niche {
                    if *variant_idx == niche.none_idx {
                        let noff = niche.niche_offset as usize;
                        let nsz = self.types.size_of(niche.niche_ty) as usize;
                        if noff + nsz <= bytes.len() {
                            ConstVal::Int(niche.niche_val).encode(
                                &self.types,
                                niche.niche_ty,
                                noff,
                                &mut bytes[noff..noff + nsz],
                                &mut relocs,
                            );
                        }
                    }
                } else if et.tag_ty != TY_UNIT {
                    let tag_sz = self.types.size_of(et.tag_ty) as usize;
                    if tag_sz <= bytes.len() {
                        ConstVal::Int(*discriminant).encode(
                            &self.types,
                            et.tag_ty,
                            0,
                            &mut bytes[..tag_sz],
                            &mut relocs,
                        );
                    }
                }
                for (fidx, fe) in fields {
                    let cv = self.eval_hir(fe, calls)?;
                    let fi = v.fields.get(*fidx)?;
                    let off = (et.payload_offset + fi.offset) as usize;
                    let fsz = self.types.size_of(fi.ty) as usize;
                    if off + fsz <= bytes.len() {
                        cv.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: inner,
            } => {
                if let HirExprKind::Global(gid) = inner.kind {
                    return Some(ConstVal::GlobalRef(gid));
                }
                if self.types.is_unsized(inner.ty)
                    || self.hir_expr_value_needs_drop(inner)
                    || self.types.has_interior_mutability(inner.ty)
                {
                    return None;
                }
                let cv = self.eval_hir(inner, calls)?;
                let isz = self.types.size_of(inner.ty) as usize;
                let align = self.types.align_of(inner.ty).max(1) as usize;
                let mut sub_bytes = vec![0u8; isz.max(1)];
                let mut sub_relocs = Vec::new();
                cv.encode(
                    &self.types,
                    inner.ty,
                    0,
                    &mut sub_bytes[..isz],
                    &mut sub_relocs,
                );
                Some(ConstVal::Aggregate {
                    bytes: vec![0u8; 8],
                    relocs: vec![HirReloc::Bytes {
                        offset: 0,
                        bytes: alloc::rc::Rc::new(sub_bytes),
                        align,
                        addend: 0,
                        mutable: false,
                        sub_relocs: alloc::rc::Rc::new(sub_relocs),
                    }],
                })
            }
            HirExprKind::ArrayToSlice { array_ptr, len } => {
                let ptr_cv = self.eval_hir(array_ptr, calls)?;
                let mut bytes = vec![0u8; 16];
                let mut relocs = Vec::new();
                ptr_cv.encode(&self.types, array_ptr.ty, 0, &mut bytes[..8], &mut relocs);
                bytes[8..16].copy_from_slice(&(*len).to_le_bytes());
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let ptr_cv = self.eval_hir(ptr, calls)?;
                let ConstVal::Int(n) = self.eval_hir(len, calls)? else {
                    return None;
                };
                let mut bytes = vec![0u8; 16];
                let mut relocs = Vec::new();
                ptr_cv.encode(&self.types, ptr.ty, 0, &mut bytes[..8], &mut relocs);
                bytes[8..16].copy_from_slice(&(n as u64).to_le_bytes());
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let ptr_cv = self.eval_hir(expr, calls)?;
                let mut bytes = vec![0u8; 16];
                let mut relocs = Vec::new();
                ptr_cv.encode(&self.types, expr.ty, 0, &mut bytes[..8], &mut relocs);
                relocs.push(HirReloc::Vtable {
                    offset: 8,
                    target: *vtable,
                });
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::Transmute(inner) => {
                let iv = self.eval_hir(inner, calls)?;
                let isz = self.types.size_of(inner.ty) as usize;
                let osz = self.types.size_of(e.ty) as usize;
                if isz != osz {
                    return None;
                }
                if osz == 0 {
                    return Some(ConstVal::Unit);
                }
                let mut bytes = vec![0u8; isz];
                let mut relocs = Vec::new();
                iv.encode(&self.types, inner.ty, 0, &mut bytes, &mut relocs);
                Some(const_eval::decode_const_val(
                    &self.types,
                    e.ty,
                    0,
                    &bytes,
                    &relocs,
                ))
            }
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let ConstVal::Aggregate { relocs, .. } = self.eval_hir(inner, calls)? else {
                    return None;
                };
                if relocs.len() != 1 {
                    return None;
                }
                let HirReloc::Bytes {
                    offset: 0,
                    bytes: target_bytes,
                    addend,
                    mutable: false,
                    sub_relocs,
                    ..
                } = &relocs[0]
                else {
                    return None;
                };
                if *addend < 0 {
                    return None;
                }
                let off = *addend as usize;
                let sz = self.types.size_of(e.ty) as usize;
                if sz == 0 {
                    return Some(ConstVal::Unit);
                }
                if off + sz > target_bytes.len() {
                    return None;
                }
                Some(const_eval::decode_const_val(
                    &self.types,
                    e.ty,
                    off,
                    target_bytes,
                    sub_relocs,
                ))
            }
            HirExprKind::SizeOf(tid) => {
                if !self.async_layouts_finalized && self.type_contains_async_future(*tid) {
                    return None;
                }
                Some(ConstVal::Int(self.types.size_of(*tid) as i128))
            }
            HirExprKind::AlignOf(tid) => {
                if !self.async_layouts_finalized && self.type_contains_async_future(*tid) {
                    return None;
                }
                Some(ConstVal::Int(self.types.align_of(*tid) as i128))
            }
            HirExprKind::CallDirect { callee, args } => {
                if !calls || !self.const_fns.contains_key(callee) {
                    return None;
                }
                let mut arg_vals = Vec::with_capacity(args.len());
                for a in args {
                    arg_vals.push((self.eval_hir(a, calls)?, a.ty));
                }
                let prev_touched = self.const_eval_touched_async;
                self.const_eval_touched_async = false;
                let res = self.eval_const_fn_with_vals(*callee, &arg_vals, e.span);
                let touched = self.const_eval_touched_async;
                self.const_eval_touched_async = prev_touched || touched;
                if touched && !self.async_layouts_finalized {
                    return None;
                }
                res.ok().map(|(cv, _)| cv)
            }
            HirExprKind::UnionInit { field_idx, value } => {
                let TypeKind::Union(ut) = self.types.get(e.ty).clone() else {
                    return None;
                };
                let cv = self.eval_hir(value, calls)?;
                let fi = ut.fields.get(*field_idx)?;
                let mut bytes = vec![0u8; ut.size as usize];
                let mut relocs = Vec::new();
                let fsz = self.types.size_of(fi.ty) as usize;
                if fsz <= bytes.len() {
                    cv.encode(&self.types, fi.ty, 0, &mut bytes[..fsz], &mut relocs);
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::Block { block, .. } => {
                if !block.stmts.is_empty() {
                    return None;
                }
                match &block.tail {
                    Some(t) => self.eval_hir(t, calls),
                    None => Some(ConstVal::Unit),
                }
            }
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => match self.eval_hir(cond, calls)? {
                ConstVal::Bool(true) => {
                    if !then_blk.stmts.is_empty() {
                        return None;
                    }
                    match &then_blk.tail {
                        Some(t) => self.eval_hir(t, calls),
                        None => Some(ConstVal::Unit),
                    }
                }
                ConstVal::Bool(false) => match else_expr {
                    Some(ee) => self.eval_hir(ee, calls),
                    None => Some(ConstVal::Unit),
                },
                _ => None,
            },
            HirExprKind::Binary { op, lhs, rhs } => {
                let lv = self.eval_hir(lhs, calls)?;
                match (*op, &lv) {
                    (BinOpKind::LogAnd, ConstVal::Bool(false)) => {
                        return Some(ConstVal::Bool(false));
                    }
                    (BinOpKind::LogOr, ConstVal::Bool(true)) => return Some(ConstVal::Bool(true)),
                    _ => {}
                }
                let rv = self.eval_hir(rhs, calls)?;
                match (lv, rv) {
                    (ConstVal::Int(a), ConstVal::Int(b)) => {
                        let signed = self.types.is_signed_int(lhs.ty);
                        const_eval::eval_int_binop(*op, a, b, signed, &self.types, lhs.ty, e.span)
                            .ok()
                            .map(|(cv, _)| cv)
                    }
                    (ConstVal::Bool(a), ConstVal::Bool(b)) => Some(ConstVal::Bool(match op {
                        BinOpKind::LogAnd | BinOpKind::BitAnd => a && b,
                        BinOpKind::LogOr | BinOpKind::BitOr => a || b,
                        BinOpKind::BitXor | BinOpKind::Ne => a != b,
                        BinOpKind::Eq => a == b,
                        BinOpKind::Lt => !a && b,
                        BinOpKind::Le => !a || b,
                        BinOpKind::Gt => a && !b,
                        BinOpKind::Ge => a || !b,
                        _ => return None,
                    })),
                    (ConstVal::Float(a), ConstVal::Float(b)) => match op {
                        BinOpKind::Add => Some(ConstVal::Float(a + b)),
                        BinOpKind::Sub => Some(ConstVal::Float(a - b)),
                        BinOpKind::Mul => Some(ConstVal::Float(a * b)),
                        BinOpKind::Div => Some(ConstVal::Float(a / b)),
                        BinOpKind::Rem => Some(ConstVal::Float(a % b)),
                        BinOpKind::Eq => Some(ConstVal::Bool(a == b)),
                        BinOpKind::Ne => Some(ConstVal::Bool(a != b)),
                        BinOpKind::Lt => Some(ConstVal::Bool(a < b)),
                        BinOpKind::Le => Some(ConstVal::Bool(a <= b)),
                        BinOpKind::Gt => Some(ConstVal::Bool(a > b)),
                        BinOpKind::Ge => Some(ConstVal::Bool(a >= b)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            HirExprKind::Cast { expr: inner } => {
                let iv = self.eval_hir(inner, calls)?;
                if let Some(v) = const_eval::cast_scalar(&self.types, &iv, inner.ty, e.ty) {
                    return Some(v);
                }
                if matches!(
                    self.types.get(e.ty),
                    TypeKind::Ptr { .. } | TypeKind::FnPtr(_)
                ) {
                    match iv {
                        ConstVal::FnRef(_)
                        | ConstVal::ExternFnRef(_)
                        | ConstVal::GlobalRef(_)
                        | ConstVal::Int(_) => return Some(iv),
                        _ => {}
                    }
                }
                None
            }
            HirExprKind::Unary {
                op: UnaryOp::Neg,
                expr: inner,
            } => match self.eval_hir(inner, calls)? {
                ConstVal::Int(v) => Some(ConstVal::Int(const_eval::mask_int(
                    &self.types,
                    e.ty,
                    v.wrapping_neg(),
                ))),
                ConstVal::Float(f) => Some(ConstVal::Float(-f)),
                _ => None,
            },
            HirExprKind::Unary {
                op: UnaryOp::Not,
                expr: inner,
            } => match self.eval_hir(inner, calls)? {
                ConstVal::Bool(b) => Some(ConstVal::Bool(!b)),
                ConstVal::Int(v) => {
                    Some(ConstVal::Int(const_eval::mask_int(&self.types, e.ty, !v)))
                }
                _ => None,
            },
            _ => None,
        }
    }
}

fn const_bytes_to_pat(
    types: &TypeTable,
    bytes: &[u8],
    relocs: &[HirReloc],
    off: usize,
    ty: TypeId,
    span: Span,
) -> Result<HirPat, RustError> {
    let sz = types.size_of(ty) as usize;
    if sz == 0 {
        return Ok(HirPat {
            kind: HirPatKind::Wildcard,
            ty,
            span,
        });
    }
    if off + sz > bytes.len() {
        return Err(RustError::new(
            Phase::Sema,
            span,
            "constant value cannot be used as a pattern",
        ));
    }
    let slice = &bytes[off..off + sz];
    match types.get(ty).clone() {
        TypeKind::Unit | TypeKind::Never => Ok(HirPat {
            kind: HirPatKind::Wildcard,
            ty,
            span,
        }),
        TypeKind::Bool => Ok(HirPat {
            kind: HirPatKind::BoolLit(slice[0] != 0),
            ty,
            span,
        }),
        TypeKind::Char => {
            let c = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
            Ok(HirPat {
                kind: HirPatKind::IntLit(i128::from(c)),
                ty,
                span,
            })
        }
        TypeKind::Int(k) => {
            let v = decode_int(k, slice);
            Ok(HirPat {
                kind: HirPatKind::IntLit(v),
                ty,
                span,
            })
        }
        TypeKind::Float(FloatKind::F32) => {
            let f = f64::from(f32::from_bits(u32::from_le_bytes([
                slice[0], slice[1], slice[2], slice[3],
            ])));
            Ok(HirPat {
                kind: HirPatKind::FloatLit(f),
                ty,
                span,
            })
        }
        TypeKind::Float(FloatKind::F64) => {
            let mut a = [0u8; 8];
            a.copy_from_slice(slice);
            Ok(HirPat {
                kind: HirPatKind::FloatLit(f64::from_bits(u64::from_le_bytes(a))),
                ty,
                span,
            })
        }
        TypeKind::Array { elem, len } => {
            let esz = types.size_of(elem) as usize;
            let mut elems = Vec::with_capacity(len as usize);
            for i in 0..(len as usize) {
                elems.push((
                    i,
                    const_bytes_to_pat(types, bytes, relocs, off + i * esz, elem, span)?,
                ));
            }
            Ok(HirPat {
                kind: HirPatKind::Array { elems },
                ty,
                span,
            })
        }
        TypeKind::Tuple(tt) => {
            let mut elems = Vec::with_capacity(tt.elems.len());
            for (i, (&et, &foff)) in tt.elems.iter().zip(tt.offsets.iter()).enumerate() {
                elems.push((
                    i,
                    const_bytes_to_pat(types, bytes, relocs, off + foff as usize, et, span)?,
                ));
            }
            Ok(HirPat {
                kind: HirPatKind::Tuple { elems },
                ty,
                span,
            })
        }
        TypeKind::Struct(st) => {
            if st.fields.is_empty() {
                return Ok(HirPat {
                    kind: HirPatKind::Wildcard,
                    ty,
                    span,
                });
            }
            let mut fields = Vec::with_capacity(st.fields.len());
            for (idx, fi) in st.fields.iter().enumerate() {
                let fp = const_bytes_to_pat(
                    types,
                    bytes,
                    relocs,
                    off + fi.offset as usize,
                    fi.ty,
                    span,
                )?;
                fields.push((idx, fp));
            }
            Ok(HirPat {
                kind: HirPatKind::Struct { fields },
                ty,
                span,
            })
        }
        TypeKind::Enum(et) => {
            let (vi, var, disc) = if let Some(niche) = et.niche {
                let noff = off + niche.niche_offset as usize;
                let nsz = types.size_of(niche.niche_ty) as usize;
                let has_reloc = relocs.iter().any(|r| {
                    let roff = match r {
                        HirReloc::Global { offset, .. }
                        | HirReloc::Bytes { offset, .. }
                        | HirReloc::Fn { offset, .. }
                        | HirReloc::ExternFn { offset, .. }
                        | HirReloc::Vtable { offset, .. } => *offset,
                    };
                    roff >= noff && roff < noff + nsz
                });
                let is_none = !has_reloc
                    && match types.int_kind(niche.niche_ty) {
                        Some(k) if noff + nsz <= bytes.len() => {
                            decode_int(k, &bytes[noff..noff + nsz]) == niche.niche_val
                        }
                        _ => false,
                    };
                let vidx = if is_none {
                    niche.none_idx
                } else {
                    niche.some_idx
                };
                (vidx, &et.variants[vidx], et.variants[vidx].discriminant)
            } else if et.variants.len() == 1 && et.tag_ty == TY_UNIT {
                (0, &et.variants[0], et.variants[0].discriminant)
            } else {
                let tag_sz = types.size_of(et.tag_ty) as usize;
                let disc = match types.int_kind(et.tag_ty) {
                    Some(k) if off + tag_sz <= bytes.len() => {
                        decode_int(k, &bytes[off..off + tag_sz])
                    }
                    _ => 0,
                };
                let Some((vi, var)) = et
                    .variants
                    .iter()
                    .enumerate()
                    .find(|(_, v)| v.discriminant == disc)
                else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "constant value cannot be used as a pattern",
                    ));
                };
                (vi, var, disc)
            };
            let mut fields = Vec::with_capacity(var.fields.len());
            for (idx, fi) in var.fields.iter().enumerate() {
                let fp = const_bytes_to_pat(
                    types,
                    bytes,
                    relocs,
                    off + (et.payload_offset + fi.offset) as usize,
                    fi.ty,
                    span,
                )?;
                fields.push((idx, fp));
            }
            Ok(HirPat {
                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                    variant_idx: vi,
                    discriminant: disc,
                    fields,
                })),
                ty,
                span,
            })
        }
        TypeKind::Ref { inner, .. } => {
            let found_reloc = relocs.iter().find_map(|r| match r {
                HirReloc::Bytes {
                    offset,
                    bytes: rb,
                    sub_relocs,
                    ..
                } if *offset == off => Some((rb.as_slice(), sub_relocs.as_slice())),
                _ => None,
            });
            match types.get(inner).clone() {
                TypeKind::Str => {
                    let mut lb = [0u8; 8];
                    lb.copy_from_slice(&slice[8..16]);
                    let len = u64::from_le_bytes(lb) as usize;
                    let s = if len == 0 {
                        String::new()
                    } else if let Some((rb, _)) = found_reloc {
                        let end = len.min(rb.len());
                        String::from_utf8_lossy(&rb[..end]).into_owned()
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "constant value cannot be used as a pattern",
                        ));
                    };
                    Ok(HirPat {
                        kind: HirPatKind::StrLit(s),
                        ty,
                        span,
                    })
                }
                TypeKind::Slice(elem) => {
                    let mut lb = [0u8; 8];
                    lb.copy_from_slice(&slice[8..16]);
                    let len = u64::from_le_bytes(lb) as usize;
                    if len == 0 {
                        return Ok(HirPat {
                            kind: HirPatKind::Slice(Box::new(HirSlicePat {
                                prefix: Vec::new(),
                                has_rest: false,
                                rest_binding: None,
                                suffix: Vec::new(),
                            })),
                            ty,
                            span,
                        });
                    }
                    let Some((rb, sub_r)) = found_reloc else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "constant value cannot be used as a pattern",
                        ));
                    };
                    if elem == TY_U8 && len <= rb.len() {
                        return Ok(HirPat {
                            kind: HirPatKind::ByteStrLit(rb[..len].to_vec()),
                            ty,
                            span,
                        });
                    }
                    let esz = types.size_of(elem) as usize;
                    let mut prefix = Vec::with_capacity(len);
                    for i in 0..len {
                        prefix.push(const_bytes_to_pat(types, rb, sub_r, i * esz, elem, span)?);
                    }
                    Ok(HirPat {
                        kind: HirPatKind::Slice(Box::new(HirSlicePat {
                            prefix,
                            has_rest: false,
                            rest_binding: None,
                            suffix: Vec::new(),
                        })),
                        ty,
                        span,
                    })
                }
                _ => {
                    let Some((rb, sub_r)) = found_reloc else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "constant value cannot be used as a pattern",
                        ));
                    };
                    let inner_pat = const_bytes_to_pat(types, rb, sub_r, 0, inner, span)?;
                    Ok(HirPat {
                        kind: HirPatKind::Deref(Box::new(inner_pat)),
                        ty,
                        span,
                    })
                }
            }
        }
        TypeKind::Ptr { .. } if relocs.is_empty() && slice.len() == 8 => {
            let v = decode_int(IntKind::Usize, slice);
            Ok(HirPat {
                kind: HirPatKind::IntLit(v),
                ty,
                span,
            })
        }
        _ => Err(RustError::new(
            Phase::Sema,
            span,
            "constant value cannot be used as a pattern",
        )),
    }
}

/// The integer of the kind `k` in the little-endian `bytes`.
fn decode_int(k: IntKind, bytes: &[u8]) -> i128 {
    let bytes = bytes.iter().rev();
    let v = bytes.fold(0, |v: i128, &b| v << 8 | i128::from(b));
    let unused = 128 - u32::from(k.bits());
    match k.signed() {
        true => v << unused >> unused,
        false => v,
    }
}
