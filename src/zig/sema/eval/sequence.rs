//! Concatenation, pointer arithmetic, indexing, and slicing.

use super::super::Sema;
use super::super::comptime_val::*;
use super::{EvalFlow, SliceEnd, in_bounds};
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

impl Sema {
    pub(super) fn is_tuple(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), TypeKind::Struct(s) if s.is_tuple)
    }

    /// The elements of the `++` operand `v`, each coerced to the result's
    /// element type `elem_ty`, as Zig's `zirArrayCat` coerces them.
    pub(super) fn cat_elems(
        &mut self,
        file: FileId,
        span: Span,
        v: &TypedComptime,
        elem_ty: TypeId,
    ) -> Option<Vec<ComptimeVal>> {
        let vals = self.seq_elems(v)?;
        let tys: Vec<TypeId> = match self.types.get(v.ty) {
            TypeKind::Struct(s) if s.is_tuple => s.fields.iter().map(|f| f.ty).collect(),
            _ => vec![self.seq_shape(v.ty).0; vals.len()],
        };
        let coerce = |(val, ty)| {
            self.coerce_comptime(file, span, TypedComptime::new(ty, val), elem_ty)
                .val
        };
        Some(vals.into_iter().zip(tys).map(coerce).collect())
    }

    /// `a ++ b` of two tuples, or `a ** n` of a tuple: the tuple of their
    /// fields, comptime ones kept, as Zig's `analyzeTupleCat` and
    /// `analyzeTupleMul` give it.
    pub(super) fn eval_tuple_cat(
        &mut self,
        op: BinaryOp,
        lv: &TypedComptime,
        rv: &TypedComptime,
    ) -> Option<EvalFlow> {
        let fields_of = |s: &mut Self, v: &TypedComptime| {
            s.ensure_type_laid_out(v.ty);
            let TypeKind::Struct(st) = s.types.get(v.ty).clone() else {
                return None;
            };
            let vals = match &v.val {
                ComptimeVal::Undef => vec![ComptimeVal::Undef; st.fields.len()],
                other => s.extract_val_list(other)?,
            };
            (st.is_tuple && vals.len() == st.fields.len()).then_some((st.fields, vals))
        };
        let (lf, lvals) = fields_of(self, lv)?;
        let (fields, vals) = if op == BinaryOp::ArrayCat {
            let (rf, rvals) = fields_of(self, rv)?;
            ([lf, rf].concat(), [lvals, rvals].concat())
        } else {
            let n = rv.as_usize()?;
            let fields = (0..n).flat_map(|_| lf.iter().cloned()).collect();
            (fields, (0..n).flat_map(|_| lvals.iter().cloned()).collect())
        };
        let fields = (fields.into_iter().enumerate())
            .map(|(i, f)| StructFieldInfo {
                name: format!("{i}"),
                ..f
            })
            .collect();
        let ty = self.intern_tuple(fields);
        Some(EvalFlow::Value(TypedComptime::new(
            ty,
            ComptimeVal::Struct(vals),
        )))
    }

    /// `a - b` of two comptime pointers into one allocation: their distance
    /// in elements of `a`'s pointee, which must divide it.
    pub(super) fn eval_ptr_diff(
        &mut self,
        file: FileId,
        span: Span,
        a: &TypedComptime,
        b: &TypedComptime,
    ) -> EvalFlow {
        let Some(size) = self.ptr_diff_elem_size(file, span, a.ty, b.ty) else {
            return EvalFlow::Err;
        };
        let size = i128::from(size);
        let (Some((ka, xa)), Some((kb, xb))) =
            (self.comptime_addr(&a.val), self.comptime_addr(&b.val))
        else {
            return EvalFlow::Err;
        };
        let d = i128::from(xa) - i128::from(xb);
        let msg = if ka != kb {
            "pointers into different comptime allocations cannot be subtracted"
        } else if d < 0 {
            "operation results in overflow"
        } else {
            return EvalFlow::Value(TypedComptime::new(
                TypeId::USIZE,
                ComptimeVal::Int(d / size),
            ));
        };
        self.err(file, span, msg);
        EvalFlow::Err
    }

    /// The comptime pointer `n` elements of `elem` past `p`, as `p + n` of a
    /// many-item or C pointer gives it; `None` before its allocation.
    pub(super) fn offset_comptime_ptr(
        &mut self,
        p: &ComptimeVal,
        elem: TypeId,
        n: i128,
    ) -> Option<ComptimeVal> {
        let size = i128::from(self.size_of(elem));
        let displacement = n.checked_mul(size)?;
        let ptr = match p {
            ComptimeVal::Int(a) => return Some(ComptimeVal::Int(a.checked_add(displacement)?)),
            ComptimeVal::Ptr(p) => p,
            _ => return None,
        };
        Some(ComptimeVal::Ptr(match ptr.clone() {
            // A place's offset counts the elements of the array there, or the place.
            ComptimePtr::Slot { slot, path, offset } => {
                let (ty, _) = self.slot_place(slot, &path)?;
                let unit = match self.types.get(ty) {
                    TypeKind::Array(a) => a.child,
                    _ => ty,
                };
                if i128::from(self.size_of(unit)) != size {
                    return None;
                }
                let offset = usize::try_from(offset as i128 + n).ok()?;
                ComptimePtr::Slot { slot, path, offset }
            }
            ComptimePtr::Bytes {
                bytes,
                offset,
                nul_terminated,
                within,
            } => ComptimePtr::Bytes {
                bytes,
                offset: usize::try_from((offset as i128).checked_add(displacement)?).ok()?,
                nul_terminated,
                within,
            },
            ComptimePtr::Global { id, offset } => ComptimePtr::Global {
                id,
                offset: i64::try_from(i128::from(offset).checked_add(displacement)?).ok()?,
            },
            _ => return None,
        }))
    }

    pub(in crate::zig::sema) fn eval_comptime_index(
        &mut self,
        file: FileId,
        span: Span,
        mut base: TypedComptime,
        idx: usize,
        mode: super::EvalMode,
    ) -> EvalFlow {
        if base.val.targets_global() {
            base.val = ComptimeVal::RuntimeValue;
        }
        // A single-item pointer to a tuple or a vector indexes its pointee.
        if let TypeKind::Pointer(p) = self.types.get(base.ty).clone()
            && p.size == PtrSize::One
        {
            self.ensure_type_laid_out(p.child);
            if matches!(self.types.get(p.child), TypeKind::Struct(s) if s.is_tuple)
                || matches!(self.types.get(p.child), TypeKind::Vector(_))
            {
                let val = match base.val {
                    ComptimeVal::RuntimeValue => ComptimeVal::RuntimeValue,
                    ref v => match self.read_comptime_ptr(v, p.child) {
                        Some(v) => v,
                        None => return EvalFlow::Err,
                    },
                };
                let pointee = TypedComptime::new(p.child, val);
                return self.eval_comptime_index(file, span, pointee, idx, mode);
            }
        }
        let elem_ty = match self.types.get(base.ty) {
            TypeKind::Array(a) => a.child,
            TypeKind::Vector(v) => v.child,
            TypeKind::Pointer(p) => match self.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            TypeKind::Struct(s) if s.is_tuple => {
                if let Some(f) = s.fields.get(idx) {
                    if let Some(ci) = f.comptime_val_idx.filter(|_| f.is_comptime) {
                        return EvalFlow::Value(self.comptime_defaults[ci].clone());
                    }
                    if matches!(base.val, ComptimeVal::RuntimeValue) {
                        return EvalFlow::Value(TypedComptime::new(
                            f.ty,
                            ComptimeVal::RuntimeValue,
                        ));
                    }
                    if let ComptimeVal::Struct(ref vals) = base.val
                        && let Some(v) = vals.get(idx)
                    {
                        return EvalFlow::Value(TypedComptime::new(f.ty, v.clone()));
                    }
                }
                return EvalFlow::Err;
            }
            _ => TypeId::U8,
        };
        if matches!(base.val, ComptimeVal::RuntimeValue) {
            return EvalFlow::Value(TypedComptime::new(elem_ty, ComptimeVal::RuntimeValue));
        }
        if let Some(elems) = self.extract_val_list(&base.val) {
            if let Some(v) = elems.get(idx) {
                return EvalFlow::Value(TypedComptime::new(elem_ty, v.clone()));
            }
            // Sentinel access at index == len.
            if idx == elems.len() {
                let sent = match self.types.get(base.ty) {
                    TypeKind::Array(a) => a.sentinel,
                    TypeKind::Pointer(p) => p.sentinel.or_else(|| match self.types.get(p.child) {
                        TypeKind::Array(a) => a.sentinel,
                        _ => None,
                    }),
                    _ => None,
                };
                if let Some(s) = sent.or_else(|| self.pointee_sentinel(&base.val)) {
                    let v = self.types.sentinel_val(s).clone();
                    return EvalFlow::Value(TypedComptime::new(elem_ty, v));
                }
            }
            self.err(
                file,
                span,
                format!("comptime index {idx} out of bounds (len {})", elems.len()),
            );
            return EvalFlow::Err;
        }
        // Under @TypeOf an element's type and alignment need no read of
        // the underlying storage. Still check any bounds the type gives.
        if mode.type_only {
            let bounds = match self.types.get(base.ty) {
                TypeKind::Array(a) => Some((a.len, a.sentinel)),
                TypeKind::Pointer(p) => match p.size {
                    PtrSize::One => match self.types.get(p.child) {
                        TypeKind::Array(a) => Some((a.len, a.sentinel)),
                        _ => return EvalFlow::Err,
                    },
                    PtrSize::Slice => match base.val {
                        ComptimeVal::Slice { len, .. } => Some((len as u64, p.sentinel)),
                        _ => None,
                    },
                    PtrSize::Many | PtrSize::C if matches!(base.val, ComptimeVal::Undef) => {
                        self.err(
                            file,
                            span,
                            "use of undefined value here causes illegal behavior",
                        );
                        return EvalFlow::Err;
                    }
                    _ => None,
                },
                _ => return EvalFlow::Err,
            };
            if let Some((len, sentinel)) = bounds
                && !in_bounds(idx, len, sentinel)
            {
                self.err(
                    file,
                    span,
                    format!("index {idx} outside array of length {len}"),
                );
                return EvalFlow::Err;
            }
            return EvalFlow::Value(TypedComptime::new(elem_ty, ComptimeVal::RuntimeValue));
        }
        EvalFlow::Err
    }

    /// `base[lo..hi :sentinel]`, `lo` `None` where only known at run time,
    /// the sentinel with the file and span it is written at; `place` is the
    /// array place a run-time array `base` is in.
    pub(in crate::zig::sema) fn eval_comptime_slice(
        &mut self,
        base: TypedComptime,
        lo_known: Option<usize>,
        hi: SliceEnd,
        sentinel: Option<(FileId, Span, TypedComptime)>,
        place: Option<PlaceAttrs>,
        mode: super::EvalMode,
    ) -> EvalFlow {
        let lo = lo_known.unwrap_or(0);
        let (elem_ty, is_const, type_len) = match self.types.get(base.ty).clone() {
            TypeKind::Array(a) => (a.child, true, Some(a.len as usize)),
            TypeKind::Pointer(p) => match self.types.get(p.child).clone() {
                TypeKind::Array(a) if p.size == PtrSize::One => {
                    (a.child, p.is_const, Some(a.len as usize))
                }
                _ => (p.child, p.is_const, None),
            },
            _ => (TypeId::U8, true, None),
        };
        let sent_at = sentinel.as_ref().map(|(f, s, _)| (*f, *s));
        let sentinel = sentinel.map(|(file, span, v)| {
            let v = self.coerce_comptime(file, span, v, elem_ty);
            self.types.intern_sentinel(v.val)
        });
        // A comptime-known slice has a comptime-known length, as in Zig.
        let base_len = type_len.or(match &base.val {
            ComptimeVal::Slice { len, .. } => Some(*len),
            ComptimeVal::Bytes(b) => Some(b.len()),
            _ => None,
        });
        let end = match hi {
            SliceEnd::Len => base_len,
            SliceEnd::Explicit(e) => e,
        };
        let new_len = end.unwrap_or(0).saturating_sub(lo);
        let attrs = (self.types.pointee_place(base.ty).or(place)).unwrap_or(PlaceAttrs {
            is_const,
            ..Default::default()
        });
        let ends_at_len = matches!(hi, SliceEnd::Len) || (end.is_some() && end == base_len);
        let seq_sentinel = self.types.seq_sentinel(base.ty);
        let open_ptr = matches!(hi, SliceEnd::Len)
            && matches!(self.types.get(base.ty), TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C));
        let result_ty = if open_ptr {
            if let Some((file, span)) = sent_at
                && sentinel != seq_sentinel
            {
                self.err(
                    file,
                    span,
                    "sentinel-terminated slicing of many-item pointer must match existing sentinel",
                );
                return EvalFlow::Err;
            }
            self.types.offset_ptr(base.ty, lo_known.map(|l| l as u64))
        } else {
            self.types.slice_result_ty(
                elem_ty,
                attrs,
                lo_known.map(|l| l as u64),
                end.map(|e| e as u64),
                ends_at_len,
                seq_sentinel,
                sentinel,
            )
        };
        let to_array =
            matches!(self.types.get(result_ty), TypeKind::Pointer(p) if p.size == PtrSize::One);
        let value = |ptr: ComptimePtr| match to_array {
            true => ComptimeVal::Ptr(ptr),
            false => ComptimeVal::Slice { ptr, len: new_len },
        };
        if mode.type_only && matches!(base.val, ComptimeVal::Undef) {
            return EvalFlow::Value(TypedComptime::new(result_ty, ComptimeVal::RuntimeValue));
        }
        if (open_ptr || to_array && matches!(base.val, ComptimeVal::Int(_)))
            && let Some(lo) = lo_known.filter(|_| !matches!(base.val, ComptimeVal::RuntimeValue))
        {
            return match self.offset_comptime_ptr(&base.val, elem_ty, lo as i128) {
                Some(v) => EvalFlow::Value(TypedComptime::new(result_ty, v)),
                None => EvalFlow::Err,
            };
        }
        if matches!(base.val, ComptimeVal::RuntimeValue) || lo_known.is_none() || end.is_none() {
            return EvalFlow::Value(TypedComptime::new(result_ty, ComptimeVal::RuntimeValue));
        }
        match base.val {
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                ..
            }
            | ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let mut path = path;
                if matches!(self.types.get(base.ty), TypeKind::Pointer(p) if p.size==PtrSize::One && !matches!(self.types.get(p.child),TypeKind::Array(_)))
                {
                    path.push(ComptimePathStep::Single);
                }
                let Some(offset) = offset.checked_add(lo) else {
                    return EvalFlow::Err;
                };
                let ptr = ComptimePtr::Slot { slot, path, offset };
                return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
            }
            _ => {}
        }
        let sub_sentinel = match self.types.get(result_ty) {
            TypeKind::Pointer(p) => p.sentinel.or_else(|| match self.types.get(p.child) {
                TypeKind::Array(a) => a.sentinel,
                _ => None,
            }),
            _ => None,
        };
        if elem_ty == TypeId::U8
            && let Some(mut bytes) = base.val.as_bytes(&self.heap, &self.types)
        {
            // A slice may explicitly include the sentinel as its final
            // element. The backing sequence omits it from its normal length.
            if end.is_some_and(|hi| hi > bytes.len())
                && let Some(s) = seq_sentinel
                && let Some(v) = self.types.sentinel_val(s).as_int()
            {
                bytes.push(v as u8);
            }
            let stop = end.unwrap_or(bytes.len()).min(bytes.len());
            // A slice of a pointer's bytes is into the string they are part of.
            let within = match &base.val {
                ComptimeVal::Ptr(ComptimePtr::Bytes {
                    bytes,
                    offset,
                    nul_terminated,
                    within,
                })
                | ComptimeVal::Slice {
                    ptr:
                        ComptimePtr::Bytes {
                            bytes,
                            offset,
                            nul_terminated,
                            within,
                        },
                    ..
                } => Some(Box::new(match within.as_deref() {
                    Some(w) => BytesWithin {
                        start: w.start + offset + lo,
                        ..w.clone()
                    },
                    None => BytesWithin {
                        bytes: bytes.clone(),
                        start: offset + lo,
                        nul_terminated: *nul_terminated,
                    },
                })),
                _ => None,
            };
            let ptr = ComptimePtr::Bytes {
                bytes: bytes.get(lo..stop).unwrap_or(&[]).to_vec(),
                offset: 0,
                nul_terminated: sub_sentinel == Some(Sentinel::ZERO),
                within,
            };
            return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
        }
        if let Some(mut elems) = self.extract_val_list(&base.val) {
            if end.is_some_and(|hi| hi > elems.len())
                && let Some(s) = seq_sentinel
            {
                elems.push(self.types.sentinel_val(s).clone());
            }
            let stop = end.unwrap_or(elems.len()).min(elems.len());
            let sub = elems.get(lo..stop).unwrap_or(&[]).to_vec();
            let arr_ty = self
                .types
                .intern_array(sub.len() as u64, elem_ty, sub_sentinel);
            let ptr = ComptimePtr::Const {
                val: Box::new(ComptimeVal::Array(sub)),
                ty: arr_ty,
            };
            return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
        }
        if let ComptimeVal::Ptr(ComptimePtr::Global { id, offset })
        | ComptimeVal::Slice {
            ptr: ComptimePtr::Global { id, offset },
            ..
        } = base.val
        {
            let offset = offset + (lo as u64 * self.size_of(elem_ty)) as i64;
            let ptr = ComptimePtr::Global { id, offset };
            return EvalFlow::Value(TypedComptime::new(result_ty, value(ptr)));
        }
        EvalFlow::Err
    }
}
