//! Representability and conversion of compile-time values.

use super::super::ast::*;
use super::super::span::Span;
use super::super::types::*;
use super::comptime_val::{ComptimePtr, ComptimeVal, TypedComptime};
use super::{CallSite, Sema, comptime_val, enum_union, layout};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::F128;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;

impl Sema {
    /// Whether integer `v` of type `src_ty` is a value of `dst_ty`.
    pub fn int_value_fits(&self, v: i128, src_ty: TypeId, dst_ty: TypeId) -> bool {
        let Some((signed, bits)) = self.types.int_info(dst_ty) else {
            return true;
        };
        if v < 0 && self.types.int_info(src_ty) == Some((false, 128)) {
            return !signed && bits >= 128;
        }
        comptime_val::int_fits(v, signed, bits)
    }

    /// Reports `v` of type `src_ty` unless it is a value of `dst_ty`.
    pub fn check_int_fits(
        &mut self,
        file: FileId,
        span: Span,
        v: i128,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> bool {
        if self.int_value_fits(v, src_ty, dst_ty) {
            return true;
        }
        let v = comptime_val::int_value(&self.types, &ComptimeVal::Int(v), src_ty)
            .unwrap_or_else(|| BigInt::from_i128(v));
        self.int_unrepresentable(file, span, dst_ty, &v);
        false
    }

    /// Reports that integer type `ty` cannot represent the integer `v`.
    pub(crate) fn int_unrepresentable(&mut self, file: FileId, span: Span, ty: TypeId, v: &BigInt) {
        let name = self.types.type_name(ty);
        self.err(
            file,
            span,
            format!("type `{name}` cannot represent integer value `{v}`"),
        );
    }

    /// The float `fv` as a value of integer type `ty`, as Zig's
    /// `intFromFloat`: reported when `ty` cannot hold its integer part, or,
    /// when `exact`, when it has a fractional part.
    pub fn int_from_float(
        &mut self,
        file: FileId,
        span: Span,
        fv: F128,
        ty: TypeId,
        exact: bool,
    ) -> Option<ComptimeVal> {
        let name = self.types.type_name(ty);
        let Some(int) = fv.to_big() else {
            let v = if fv.is_nan() { "NaN" } else { "Inf" };
            self.err(
                file,
                span,
                format!("float value {v} cannot be stored in integer type `{name}`"),
            );
            return None;
        };
        if exact && !fv.is_integral() {
            let msg = format!(
                "fractional component prevents float value `{fv}` from coercion to type `{name}`"
            );
            self.err(file, span, msg);
            return None;
        }
        let v = comptime_val::int_of_type(&self.types, &int, ty, false);
        if v.is_none() {
            let msg = format!("float value `{fv}` cannot be stored in integer type `{name}`");
            self.err(file, span, msg);
        }
        v
    }

    /// Integer literal `v` given integer type `ty`, reported when `ty` cannot
    /// represent it.
    pub fn int_lit(
        &mut self,
        file: FileId,
        span: Span,
        v: u128,
        ty: TypeId,
    ) -> Option<TypedComptime> {
        self.exact_int(file, span, BigInt::from_u128(v), ty)
    }

    /// The exact integer `v` as a value of integer type `ty`, reported when
    /// `ty` cannot represent it.
    pub fn exact_int(
        &mut self,
        file: FileId,
        span: Span,
        v: BigInt,
        ty: TypeId,
    ) -> Option<TypedComptime> {
        if let Some(cv) = comptime_val::int_of_type(&self.types, &v, ty, false) {
            return Some(TypedComptime::new(ty, cv));
        }
        self.int_unrepresentable(file, span, ty, &v);
        None
    }

    /// Reports that the integer `v` an operation gives is not a value of
    /// its type `ty`, Zig's comptime overflow error.
    pub(crate) fn int_overflow(&mut self, file: FileId, span: Span, ty: TypeId, v: &BigInt) {
        let name = self.types.type_name(ty);
        let msg = format!("overflow of integer type `{name}` with value `{v}`");
        self.err(file, span, msg);
    }

    /// Reports a comptime division or remainder by zero.
    pub(crate) fn div_by_zero(&mut self, file: FileId, span: Span) {
        self.err(file, span, "division by zero here causes illegal behavior");
    }

    /// The negative integer literal `-v` given result type `target`.
    pub fn neg_int_lit(
        &mut self,
        file: FileId,
        span: Span,
        v: BigInt,
        target: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let ty = match target {
            Some(t) if self.types.int_info(t).is_some() => t,
            _ => TypeId::COMPTIME_INT,
        };
        self.exact_int(file, span, v.neg(), ty)
    }

    /// The value of the integer literal `expr`, of any width.
    pub fn int_lit_value(&self, file: FileId, expr: ExprId) -> Option<BigInt> {
        match &self.files[file.0 as usize].ast.expr(expr).kind {
            ExprKind::IntLit(v) => Some(BigInt::from_u128(*v)),
            ExprKind::BigIntLit(limbs) => Some(BigInt::from_limbs(limbs)),
            _ => None,
        }
    }

    /// `src` coerced to `payload`, the payload of the optional or error
    /// union `dst_ty`; a failure is a mismatch with `dst_ty`, as Zig's
    /// `coerceExtra` tries the payload without reporting.
    pub(super) fn coerce_comptime_payload(
        &mut self,
        file: FileId,
        span: Span,
        src: TypedComptime,
        (payload, dst_ty): (TypeId, TypeId),
    ) -> TypedComptime {
        let (src_ty, cp) = (src.ty, self.checkpoint());
        let c = self.coerce_comptime(file, span, src, payload);
        if self.reported_since(cp) {
            self.rollback(cp);
            self.err_coercion(file, span, src_ty, dst_ty);
        }
        c
    }

    pub fn coerce_comptime(
        &mut self,
        file: FileId,
        span: Span,
        src: TypedComptime,
        dst_ty: TypeId,
    ) -> TypedComptime {
        if self.types.is_array_ptr(dst_ty)
            && let ComptimeVal::Slice { ptr, len } = &src.val
            && let Some(ty) = self.types.slice_array_ptr(src.ty, *len)
        {
            if !self.coercion_ok(ty, dst_ty, true) {
                self.err_coercion(file, span, src.ty, dst_ty);
                return TypedComptime::new(dst_ty, ComptimeVal::Undef);
            }
            return TypedComptime::new(dst_ty, ptr.clone().into_val());
        }
        self.note_error_flow(src.ty, dst_ty);
        if src.ty == dst_ty {
            return src;
        }
        if !self.ensure_layout_resolved(file, span, dst_ty, layout::LayoutReason::Coerce) {
            return TypedComptime::new(dst_ty, ComptimeVal::Undef);
        }
        let known = !matches!(src.val, ComptimeVal::RuntimeValue);
        if !self.coercion_ok(src.ty, dst_ty, known) {
            self.err_coercion(file, span, src.ty, dst_ty);
            return TypedComptime::new(dst_ty, ComptimeVal::Undef);
        }
        if matches!(src.val, ComptimeVal::Undef) && !self.wraps_payload(src.ty, dst_ty) {
            return TypedComptime::new(dst_ty, ComptimeVal::Undef);
        }
        if matches!(src.val, ComptimeVal::RuntimeValue) {
            return TypedComptime::new(dst_ty, ComptimeVal::RuntimeValue);
        }
        self.ensure_fields(dst_ty);
        match self.types.get(dst_ty).clone() {
            TypeKind::Fn(f) if f.is_generic(&self.types) => {
                if let ComptimeVal::FnTemplate(mut key) = src.val {
                    key.signature = Some(dst_ty);
                    return TypedComptime::new(dst_ty, ComptimeVal::FnTemplate(key));
                }
            }
            TypeKind::ComptimeInt => {
                let v = match src.val {
                    ComptimeVal::Float(fv) => self.int_from_float(file, span, fv, dst_ty, true),
                    _ => comptime_val::int_value(&self.types, &src.val, src.ty)
                        .map(ComptimeVal::from_big),
                };
                return TypedComptime::new(dst_ty, v.unwrap_or(ComptimeVal::Undef));
            }
            TypeKind::Int { signed, bits } => {
                if (bits > 128 || matches!(src.val, ComptimeVal::BigInt(_)))
                    && let Some(v) = comptime_val::int_value(&self.types, &src.val, src.ty)
                {
                    let types = &self.types;
                    let cv = comptime_val::int_of_type(types, &v, dst_ty, false);
                    let cv = cv.or_else(|| {
                        self.int_unrepresentable(file, span, dst_ty, &v);
                        comptime_val::int_of_type(&self.types, &v, dst_ty, true)
                    });
                    return TypedComptime::new(dst_ty, cv.unwrap_or(ComptimeVal::Undef));
                }
                if let ComptimeVal::Float(fv) = src.val {
                    let v = self.int_from_float(file, span, fv, dst_ty, true);
                    return TypedComptime::new(dst_ty, v.unwrap_or(ComptimeVal::Undef));
                }
                if let Some(iv) = src.val.as_int() {
                    self.check_int_fits(file, span, iv, src.ty, dst_ty);
                    return TypedComptime::new(
                        dst_ty,
                        ComptimeVal::Int(comptime_val::wrap_int(iv, signed, bits)),
                    );
                }
            }
            TypeKind::Float { .. } | TypeKind::ComptimeFloat => {
                let fmt = comptime_val::float_format(&self.types, dst_ty);
                // An integer or a typed float coerces only to a float holding
                // its value exactly; a `comptime_float` rounds.
                let int = comptime_val::int_value(&self.types, &src.val, src.ty);
                let typed = self.types.float_bits(src.ty).is_some();
                let converted = match (&src.val, int) {
                    (ComptimeVal::Float(fv), _) => {
                        let r = comptime_val::convert_float(&self.types, *fv, src.ty, dst_ty);
                        // Zig compares the value converted back by its bits.
                        let back = comptime_val::convert_float(&self.types, r, dst_ty, src.ty);
                        let lost = typed && back != *fv;
                        let text = if fv.is_nan() {
                            "nan".into()
                        } else {
                            fv.to_string()
                        };
                        Some((r, lost.then(|| format!("float value `{text}`"))))
                    }
                    (_, Some(v)) => {
                        let r = F128::from_big(&v, fmt);
                        let lost = r.to_big().as_ref() != Some(&v);
                        Some((r, lost.then(|| format!("integer value `{v}`"))))
                    }
                    _ => None,
                };
                if let Some((rounded, inexact)) = converted {
                    if let Some(value) = inexact {
                        let name = self.types.type_name(dst_ty);
                        self.err(
                            file,
                            span,
                            format!("type `{name}` cannot represent {value}"),
                        );
                    }
                    return TypedComptime::new(dst_ty, ComptimeVal::Float(rounded));
                }
            }
            TypeKind::Optional(inner) => {
                if self.optional_wraps_optional(dst_ty, src.ty) {
                    let inner_c = self.coerce_comptime_payload(file, span, src, (inner, dst_ty));
                    let some = ComptimeVal::Optional(Some(alloc::boxed::Box::new(inner_c.val)));
                    return TypedComptime::new(dst_ty, some);
                }
                // The null of a C pointer is a value of it.
                let c_ptr = self.types.is_c_ptr(src.ty);
                if !c_ptr && matches!(src.val, ComptimeVal::Null) {
                    return TypedComptime::new(dst_ty, ComptimeVal::Optional(None));
                }
                if !c_ptr && let ComptimeVal::Optional(opt) = src.val {
                    let coerced = opt.map(|v| {
                        let inner_src_ty = match self.types.get(src.ty) {
                            TypeKind::Optional(c) => *c,
                            _ => src.ty,
                        };
                        alloc::boxed::Box::new(
                            self.coerce_comptime(
                                file,
                                span,
                                TypedComptime::new(inner_src_ty, *v),
                                inner,
                            )
                            .val,
                        )
                    });
                    return TypedComptime::new(dst_ty, ComptimeVal::Optional(coerced));
                }
                let inner_c = self.coerce_comptime_payload(file, span, src, (inner, dst_ty));
                return TypedComptime::new(
                    dst_ty,
                    ComptimeVal::Optional(Some(alloc::boxed::Box::new(inner_c.val))),
                );
            }
            TypeKind::ErrorUnion { payload, .. } => {
                if let ComptimeVal::Error(code) = src.val {
                    return TypedComptime::new(dst_ty, ComptimeVal::ErrorUnion(Err(code)));
                }
                if let ComptimeVal::ErrorUnion(res) = src.val {
                    // An error union converts to another only in memory.
                    if matches!(self.types.get(src.ty), TypeKind::ErrorUnion { .. })
                        && !self.in_memory(dst_ty, src.ty, false)
                    {
                        self.err_coercion(file, span, src.ty, dst_ty);
                        return TypedComptime::new(dst_ty, ComptimeVal::Undef);
                    }
                    let out = match res {
                        Ok(v) => {
                            let inner_src_ty = match self.types.get(src.ty) {
                                TypeKind::ErrorUnion { payload: p, .. } => *p,
                                _ => src.ty,
                            };
                            Ok(alloc::boxed::Box::new(
                                self.coerce_comptime(
                                    file,
                                    span,
                                    TypedComptime::new(inner_src_ty, *v),
                                    payload,
                                )
                                .val,
                            ))
                        }
                        Err(e) => Err(e),
                    };
                    return TypedComptime::new(dst_ty, ComptimeVal::ErrorUnion(out));
                }
                let inner_c = self.coerce_comptime_payload(file, span, src, (payload, dst_ty));
                return TypedComptime::new(
                    dst_ty,
                    ComptimeVal::ErrorUnion(Ok(alloc::boxed::Box::new(inner_c.val))),
                );
            }
            TypeKind::Enum(e) => {
                if let ComptimeVal::EnumLiteral(ref lit) = src.val {
                    if let Some(f) = e.fields.iter().find(|f| &f.name == lit) {
                        return TypedComptime::new(dst_ty, f.value().clone());
                    }
                    let name = self.types.type_name(dst_ty);
                    self.err(
                        file,
                        span,
                        format!("enum `{name}` has no member named `{lit}`"),
                    );
                    return TypedComptime::new(dst_ty, ComptimeVal::Undef);
                }
                if let ComptimeVal::Union { field_idx, .. } = src.val
                    && let Some(tag) = self.types.union_field_tag(src.ty, field_idx)
                {
                    return TypedComptime::new(dst_ty, tag.clone());
                }
            }
            TypeKind::Union(_)
                if matches!(
                    self.types.get(src.ty),
                    TypeKind::Enum(_) | TypeKind::EnumLiteral
                ) =>
            {
                let val = match self.enum_to_union(file, span, (src.ty, Some(&src.val)), dst_ty) {
                    enum_union::EnumToUnion::Field(idx) => ComptimeVal::Union {
                        field_idx: idx,
                        payload: Box::new(ComptimeVal::Void),
                    },
                    enum_union::EnumToUnion::Runtime => src.val,
                    enum_union::EnumToUnion::Invalid => ComptimeVal::Undef,
                };
                return TypedComptime::new(dst_ty, val);
            }
            TypeKind::Pointer(dp) => {
                if dp.size == PtrSize::Slice {
                    // Coerce `*[N]T` or `*const [N:0]u8` or `Bytes` to `[]T`.
                    match &src.val {
                        ComptimeVal::Int(addr) if self.types.is_array_ptr(src.ty) => {
                            let ptr = ComptimePtr::Address(*addr);
                            let len = self.array_ptr_len(src.ty, &ptr);
                            return TypedComptime::new(dst_ty, ComptimeVal::Slice { ptr, len });
                        }
                        ComptimeVal::Bytes(b) => {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Slice {
                                    ptr: ComptimePtr::Bytes {
                                        bytes: b.clone(),
                                        offset: 0,
                                        nul_terminated: true,
                                        within: None,
                                    },
                                    len: b.len(),
                                },
                            );
                        }
                        ComptimeVal::Ptr(p) => {
                            if let Some(s) = self.tuple_ptr_to_slice(file, span, src.ty, p, dst_ty)
                            {
                                return s;
                            }
                            let len = self.array_ptr_len(src.ty, p);
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Slice {
                                    ptr: p.clone(),
                                    len,
                                },
                            );
                        }
                        ComptimeVal::Slice { ptr, len } => {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Slice {
                                    ptr: ptr.clone(),
                                    len: *len,
                                },
                            );
                        }
                        _ => {}
                    }
                } else if dp.size == PtrSize::One
                    && matches!(self.types.get(dp.child), TypeKind::Fn(_))
                {
                    // Function template / concrete fn -> `*const fn(...) ...`.
                    if let ComptimeVal::FnTemplate(ref key) = src.val {
                        if let Some(fid) = self.instantiate_concrete(key, CallSite::at(file, span))
                        {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Ptr(ComptimePtr::Fn(fid)),
                            );
                        }
                    } else if let ComptimeVal::FnConcrete(fid) = src.val {
                        return TypedComptime::new(dst_ty, ComptimeVal::Ptr(ComptimePtr::Fn(fid)));
                    } else if let ComptimeVal::ExternFn(eid) = src.val {
                        return TypedComptime::new(
                            dst_ty,
                            ComptimeVal::Ptr(ComptimePtr::ExternFn(eid)),
                        );
                    }
                } else if matches!(src.val, ComptimeVal::Ptr(_)) {
                    // Single-item pointer `*T` -> `*[1]T` or anonymous struct pointee coercion.
                    if dp.size == PtrSize::One
                        && let ComptimeVal::Ptr(ComptimePtr::Const { val, ty }) = src.val
                    {
                        if let TypeKind::Array(a) = self.types.get(dp.child).clone()
                            && a.len == 1
                            && ty == a.child
                        {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: alloc::boxed::Box::new(ComptimeVal::Array(
                                        alloc::vec![*val].into(),
                                    )),
                                    ty: dp.child,
                                }),
                            );
                        }
                        if ty != dp.child
                            && matches!(
                                self.types.get(dp.child),
                                TypeKind::Struct(_) | TypeKind::Union(_)
                            )
                        {
                            let coerced = self.coerce_comptime(
                                file,
                                span,
                                TypedComptime::new(ty, *val),
                                dp.child,
                            );
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: alloc::boxed::Box::new(coerced.val),
                                    ty: dp.child,
                                }),
                            );
                        }
                        return TypedComptime::new(
                            dst_ty,
                            ComptimeVal::Ptr(ComptimePtr::Const { val, ty }),
                        );
                    }
                    if let ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) = &src.val
                        && let TypeKind::Pointer(sp) = self.types.get(src.ty)
                        && sp.size == PtrSize::One
                        && !matches!(self.types.get(sp.child), TypeKind::Array(_))
                        && let TypeKind::Array(a) = self.types.get(dp.child)
                        && (a.len, a.child) == (1, sp.child)
                    {
                        let mut path = path.clone();
                        path.push(comptime_val::ComptimePathStep::Single);
                        let ptr = ComptimePtr::Slot {
                            slot: *slot,
                            path,
                            offset: *offset,
                        };
                        return TypedComptime::new(dst_ty, ComptimeVal::Ptr(ptr));
                    }
                    return TypedComptime::new(dst_ty, src.val);
                }
            }
            TypeKind::Struct(dst_s) => {
                if let ComptimeVal::Struct(src_vals) = src.val {
                    if let Some(tcid) = dst_s.container_id {
                        self.ensure_container_fields(tcid);
                    }
                    self.ensure_struct_defaults(file, span, dst_ty);
                    let dst_s = match self.types.get(dst_ty).clone() {
                        TypeKind::Struct(s) => s,
                        _ => return TypedComptime::new(dst_ty, ComptimeVal::Struct(src_vals)),
                    };
                    let src_s = match self.types.get(src.ty).clone() {
                        TypeKind::Struct(s) => Some(s),
                        _ => None,
                    };
                    let mut out_vals = Vec::with_capacity(dst_s.fields.len());
                    for (di, df) in dst_s.fields.iter().enumerate() {
                        let matched = if let Some(ref ss) = src_s {
                            if let Some((si, sf)) = ss
                                .fields
                                .iter()
                                .enumerate()
                                .find(|(_, f)| f.name == df.name)
                            {
                                src_vals.get(si).map(|v| (sf.ty, v.clone()))
                            } else if ss.is_tuple || dst_s.is_tuple {
                                src_vals.get(di).map(|v| {
                                    let sty = ss.fields.get(di).map(|f| f.ty).unwrap_or(df.ty);
                                    (sty, v.clone())
                                })
                            } else {
                                None
                            }
                        } else {
                            src_vals.get(di).map(|v| (df.ty, v.clone()))
                        };
                        if let Some((sty, sv)) = matched {
                            let c = self.coerce_comptime(
                                file,
                                span,
                                TypedComptime::new(sty, sv),
                                df.ty,
                            );
                            if dst_s.is_tuple
                                && df.is_comptime
                                && let Some(ci) = df.comptime_val_idx
                            {
                                let own = self.comptime_defaults[ci].val.clone();
                                if !self.same_value(df.ty, &own, &c.val) {
                                    self.err(file, span, "value stored in comptime field does not match the default value of the field");
                                }
                            }
                            out_vals.push(c.val);
                        } else if let Some(ci) = df.comptime_val_idx {
                            out_vals.push(self.comptime_defaults[ci].val.clone());
                        } else {
                            if dst_s.is_tuple {
                                self.err(file, span, format!("missing tuple field: {di}"));
                            }
                            self.ensure_type_fields_deep(df.ty);
                            out_vals.push(comptime_val::default_undef_val(&self.types, df.ty));
                        }
                    }
                    return TypedComptime::new(dst_ty, ComptimeVal::Struct(out_vals.into()));
                }
            }
            TypeKind::Array(a) => {
                if let ComptimeVal::Array(elems)
                | ComptimeVal::Struct(elems)
                | ComptimeVal::Vector(elems) = src.val
                {
                    let src_kind = self.types.get(src.ty).clone();
                    let coerced: Vec<ComptimeVal> = elems
                        .into_iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let sty = match &src_kind {
                                TypeKind::Array(sa) => sa.child,
                                TypeKind::Vector(sv) => sv.child,
                                TypeKind::Struct(ss) => ss
                                    .fields
                                    .get(i)
                                    .map(|f| f.ty)
                                    .unwrap_or(TypeId::COMPTIME_INT),
                                _ => TypeId::COMPTIME_INT,
                            };
                            self.coerce_comptime(file, span, TypedComptime::new(sty, e), a.child)
                                .val
                        })
                        .collect();
                    return TypedComptime::new(dst_ty, ComptimeVal::Array(coerced.into()));
                }
            }
            TypeKind::Vector(v) => {
                // A byte array's elements, as a vector holds them.
                let src_val = match src.val {
                    ComptimeVal::Bytes(b) => ComptimeVal::Array(
                        b.iter().map(|&x| ComptimeVal::Int(i128::from(x))).collect(),
                    ),
                    val => val,
                };
                if let ComptimeVal::Array(elems)
                | ComptimeVal::Struct(elems)
                | ComptimeVal::Vector(elems) = src_val
                {
                    let src_kind = self.types.get(src.ty).clone();
                    let coerced: Vec<ComptimeVal> = elems
                        .into_iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let sty = match &src_kind {
                                TypeKind::Array(sa) => sa.child,
                                TypeKind::Vector(sv) => sv.child,
                                TypeKind::Struct(ss) => ss
                                    .fields
                                    .get(i)
                                    .map(|f| f.ty)
                                    .unwrap_or(TypeId::COMPTIME_INT),
                                _ => TypeId::COMPTIME_INT,
                            };
                            self.coerce_comptime(file, span, TypedComptime::new(sty, e), v.child)
                                .val
                        })
                        .collect();
                    return TypedComptime::new(dst_ty, ComptimeVal::Vector(coerced.into()));
                }
                return TypedComptime::new(dst_ty, src_val);
            }
            _ => {}
        }
        TypedComptime::new(dst_ty, src.val)
    }

    /// The slice `dst_ty` of a pointer to a tuple: Zig coerces the tuple to
    /// an array of the slice's element type and points to that.
    fn tuple_ptr_to_slice(
        &mut self,
        file: FileId,
        span: Span,
        ptr_ty: TypeId,
        ptr: &ComptimePtr,
        dst_ty: TypeId,
    ) -> Option<TypedComptime> {
        let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (
            self.types.get(ptr_ty).clone(),
            self.types.get(dst_ty).clone(),
        ) else {
            return None;
        };
        if !matches!(self.types.get(sp.child), TypeKind::Struct(s) if s.is_tuple) {
            return None;
        }
        let val = match ptr {
            ComptimePtr::Const { val, .. } => (**val).clone(),
            ComptimePtr::Slot {
                slot,
                path,
                offset: 0,
            } => self.heap.read_path(&self.types, *slot, path)?,
            _ => return None,
        };
        let ComptimeVal::Struct(fields) = &val else {
            return None;
        };
        let len = fields.len();
        let arr_ty = self.types.intern_array(len as u64, dp.child, None);
        let arr = self.coerce_comptime(file, span, TypedComptime::new(sp.child, val), arr_ty);
        let ptr = ComptimePtr::Const {
            val: alloc::boxed::Box::new(arr.val),
            ty: arr_ty,
        };
        Some(TypedComptime::new(dst_ty, ComptimeVal::Slice { ptr, len }))
    }

    pub(super) fn array_ptr_len(&self, ptr_ty: TypeId, ptr: &ComptimePtr) -> usize {
        if let TypeKind::Pointer(p) = self.types.get(ptr_ty)
            && let TypeKind::Array(a) = self.types.get(p.child)
        {
            return a.len as usize;
        }
        match ptr {
            ComptimePtr::Bytes { bytes, offset, .. } => bytes.len().saturating_sub(*offset),
            ComptimePtr::Const { val, .. } => match val.as_ref() {
                ComptimeVal::Bytes(b) => b.len(),
                ComptimeVal::Array(a) => a.len(),
                _ => 0,
            },
            ComptimePtr::Slot { slot, path, offset } => {
                match self.heap.read_path(&self.types, *slot, path) {
                    Some(ComptimeVal::Bytes(b)) => b.len().saturating_sub(*offset),
                    Some(ComptimeVal::Array(a)) => a.len().saturating_sub(*offset),
                    _ => 0,
                }
            }
            _ => 0,
        }
    }
}
