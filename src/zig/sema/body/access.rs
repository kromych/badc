//! Fields, slices, and assignment through a place.

use super::super::comptime_val::*;
use super::{FnAnalyzer, LocalEntry};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;

impl<'a> FnAnalyzer<'a> {
    pub(super) fn check_field(
        &mut self,
        base_expr: ExprId,
        name: (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        self.check_field_as(base_expr, name, target_ty, span, false)
    }

    /// A store and an address both need the field's place even when its
    /// type has just one possible value.
    pub(super) fn check_place_expr(&mut self, expr: ExprId, target: Option<TypeId>) -> HirExpr {
        let e = self.sema.files[self.file.0 as usize].ast.expr(expr);
        if let ExprKind::Field {
            base,
            name,
            name_at,
        } = e.kind.clone()
        {
            self.check_field_as(base, (&name, name_at), target, e.span, true)
        } else {
            self.check_expr(expr, target)
        }
    }

    /// `base.fname`; as a `place` (the operand of `&`) a field with run-time
    /// values stays a place in its container even when its value is known.
    fn check_field_as(
        &mut self,
        base_expr: ExprId,
        (fname, name_at): (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
        place: bool,
    ) -> HirExpr {
        // First check if `base_expr` is a comptime type / namespace (e.g. `std.math.pi`, `MyEnum.foo`)
        // or a comptime value (e.g. `f.value` on `std.builtin.Type.EnumField` in `inline for`).
        if let Some(mut cv) = self.try_eval_comptime(base_expr, None) {
            // A single-item pointer to a type reaches the type's declarations.
            if let TypeKind::Pointer(p) = self.sema.types.get(cv.ty)
                && p.size == PtrSize::One
                && p.child == TypeId::TYPE
                && let Some(v) = self.sema.read_comptime_ptr(&cv.val, TypeId::TYPE)
            {
                cv = TypedComptime::new(TypeId::TYPE, v);
            }
            if cv.ty == TypeId::TYPE {
                if let Some(target_t) = cv.val.as_type() {
                    if let Some(tcid) = self.sema.types.container_id_of(target_t)
                        && let Some(binding) = self.sema.resolve_container_decl(tcid, fname)
                    {
                        return self.binding_to_hir(binding, target_ty, span);
                    }
                    if let Some(val) = self
                        .sema
                        .eval_comptime_field_access(self.file, self.cid, cv, fname, span)
                    {
                        return self.comptime_to_hir(val, target_ty, span);
                    }
                }
            } else if !matches!(cv.val, ComptimeVal::RuntimeValue)
                && matches!(
                    self.sema.types.get(cv.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                )
                && let Some(val) = self
                    .sema
                    .eval_comptime_field_access(self.file, self.cid, cv, fname, span)
                && (self.sema.comptime_only(val.ty)
                    || !place
                        && matches!(
                            val.val,
                            ComptimeVal::Int(_)
                                | ComptimeVal::Float(_)
                                | ComptimeVal::Bool(_)
                                | ComptimeVal::Type(_)
                                | ComptimeVal::EnumLiteral(_)
                        ))
            {
                return self.comptime_to_hir(val, target_ty, span);
            }
        }

        let mut base = self.check_expr(base_expr, None);

        // Auto-dereference a single-item pointer: `ptr.field`, `ptr.len`.
        if let TypeKind::Pointer(p) = self.sema.types.get(base.ty).clone()
            && p.size == PtrSize::One
        {
            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone()
                && fname == "len"
            {
                return HirExpr {
                    kind: HirExprKind::Int(i128::from(a.len)),
                    ty: TypeId::USIZE,
                    span,
                };
            }
            // `.ptr` of a pointer to an array: a many-item pointer to its elements.
            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone()
                && fname == "ptr"
            {
                let ty = self.sema.types.intern_ptr(PtrTypeInfo {
                    size: PtrSize::Many,
                    child: a.child,
                    sentinel: a.sentinel,
                    ..p
                });
                let kind = HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand: Box::new(base),
                };
                return HirExpr { kind, ty, span };
            }
            base = HirExpr {
                kind: HirExprKind::Deref(Box::new(base)),
                ty: p.child,
                span,
            };
        }
        // Slice `.ptr` and `.len`
        if let TypeKind::Pointer(p) = self.sema.types.get(base.ty).clone()
            && p.size == PtrSize::Slice
        {
            if fname == "len" {
                return HirExpr {
                    kind: HirExprKind::SliceLen(Box::new(base)),
                    ty: TypeId::USIZE,
                    span,
                };
            }
            if fname == "ptr" {
                let mptr_ty = self.sema.types.intern_ptr(PtrTypeInfo {
                    size: PtrSize::Many,
                    ..p
                });
                return HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(base)),
                    ty: mptr_ty,
                    span,
                };
            }
        }

        self.sema.ensure_fields(base.ty);

        match self.sema.types.get(base.ty).clone() {
            TypeKind::Array(a) if fname == "len" => HirExpr {
                kind: HirExprKind::Int(i128::from(a.len)),
                ty: TypeId::USIZE,
                span,
            },
            TypeKind::Struct(s) => {
                if s.is_tuple && fname == "len" {
                    return HirExpr {
                        kind: HirExprKind::Int(s.fields.len() as i128),
                        ty: TypeId::USIZE,
                        span,
                    };
                }
                if let Some((idx, f)) = s.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if f.is_comptime
                        && let Some(ci) = f.comptime_val_idx
                    {
                        let dv = self.read_comptime_field(ci, span);
                        return self.comptime_to_hir(dv, target_ty, span);
                    }
                    return HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(base),
                            field_idx: idx,
                        },
                        ty: f.ty,
                        span,
                    };
                }
                self.sema
                    .report_missing_field(self.file, name_at, base.ty, fname);
                self.void_expr(span)
            }
            TypeKind::Union(u) => {
                if let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if let Some(tag_ty) = u.runtime_tag() {
                        self.sema.generic_panic(PanicFn::InactiveUnionField, tag_ty);
                    }
                    return HirExpr {
                        kind: HirExprKind::UnionPayload {
                            base: Box::new(base),
                            field_idx: idx,
                            checked: true,
                        },
                        ty: f.ty,
                        span,
                    };
                }
                self.sema
                    .report_missing_field(self.file, name_at, base.ty, fname);
                self.void_expr(span)
            }
            _ => {
                self.sema.err(
                    self.file,
                    span,
                    format!(
                        "cannot access field `{fname}` on type `{}`",
                        self.sema.types.type_name(base.ty)
                    ),
                );
                self.void_expr(span)
            }
        }
    }

    /// For `@ptrCast` of a single-item pointer of type `src` to the slice type
    /// `dst`, the many-item pointer the slice holds and its length: the
    /// pointee's bytes in `dst`'s elements, as Zig infers it.
    pub(super) fn ptr_cast_slice_len(
        &mut self,
        src: TypeId,
        dst: TypeId,
        span: Span,
    ) -> Option<(TypeId, u64)> {
        let types = &self.sema.types;
        let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (types.get(src), types.get(dst))
        else {
            return None;
        };
        if dp.size != PtrSize::Slice || sp.size == PtrSize::Slice {
            return None;
        }
        let (sp, dp) = (sp.clone(), dp.clone());
        let msg = match sp.size {
            PtrSize::Many => Some(String::from("many-item pointer")),
            PtrSize::C => Some(String::from("C pointer")),
            _ => None,
        };
        if let Some(what) = msg {
            let msg = format!("cannot infer length of slice from {what}");
            self.sema.err(self.file, span, msg);
            return None;
        }
        let (src_elem, src_len) = match types.get(sp.child) {
            TypeKind::Array(a) => (a.child, a.len),
            _ => (sp.child, 1),
        };
        let len = if src_elem == dp.child {
            src_len
        } else {
            let (se, de) = (self.sema.size_of(src_elem), self.sema.size_of(dp.child));
            let name = |t| self.sema.types.type_name(t);
            let msg = match (self.sema.types.get(src_elem), de) {
                (TypeKind::Opaque { .. }, _) => Some(format!(
                    "cannot infer length of slice of '{}' from pointer to opaque type '{}' with unknown size",
                    name(dp.child),
                    name(src_elem)
                )),
                (_, 0) => Some(format!(
                    "cannot infer length of slice of zero-bit '{}' from '{}'",
                    name(dp.child),
                    name(src)
                )),
                _ if (src_len * se) % de != 0 => Some(format!(
                    "type '{}' does not divide exactly into destination elements",
                    name(sp.child)
                )),
                _ => None,
            };
            if let Some(msg) = msg {
                self.sema.err(self.file, span, msg);
                return None;
            }
            src_len * se / de
        };
        let many = PtrTypeInfo {
            size: PtrSize::Many,
            ..dp
        };
        Some((self.sema.types.intern_ptr(many), len))
    }

    /// The pointer `index` elements of `elem_ty` past `base`, of type `ty`.
    fn advance_ptr(
        &mut self,
        base: HirExpr,
        index: HirExpr,
        elem_ty: TypeId,
        ty: TypeId,
        span: Span,
    ) -> HirExpr {
        let usize_expr = |kind| HirExpr {
            kind,
            ty: TypeId::USIZE,
            span,
        };
        let elem_sz = usize_expr(HirExprKind::Int(i128::from(self.sema.size_of(elem_ty))));
        let byte_off = usize_expr(HirExprKind::Binary {
            op: HirBinOp::MulWrap,
            lhs: Box::new(index),
            rhs: Box::new(elem_sz),
        });
        let ptr_int = usize_expr(HirExprKind::Cast {
            kind: HirCastKind::PtrToInt,
            operand: Box::new(base),
        });
        let sum = usize_expr(HirExprKind::Binary {
            op: HirBinOp::AddWrap,
            lhs: Box::new(ptr_int),
            rhs: Box::new(byte_off),
        });
        HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::IntToPtr,
                operand: Box::new(sum),
            },
            ty,
            span,
        }
    }

    pub(super) fn check_slice(
        &mut self,
        base_expr: ExprId,
        start_expr: ExprId,
        end_expr: Option<ExprId>,
        sentinel_expr: Option<ExprId>,
        span: Span,
    ) -> HirExpr {
        let base = self.check_expr(base_expr, None);
        let base_ty = base.ty;
        let ct_start = self
            .try_eval_comptime(start_expr, None)
            .and_then(|cv| cv.val.as_int())
            .and_then(|v| u64::try_from(v).ok());
        let ct_end_explicit = end_expr.and_then(|e| {
            self.try_eval_comptime(e, None)
                .and_then(|cv| cv.val.as_int())
                .and_then(|v| u64::try_from(v).ok())
        });
        let lo_raw = self.check_expr(start_expr, Some(TypeId::USIZE));
        let lo = self.coerce_value(start_expr, lo_raw, TypeId::USIZE);
        let env = self.current_comptime_env();
        let elem = match self.sema.types.get(base.ty) {
            TypeKind::Array(a) => a.child,
            TypeKind::Pointer(p) => match self.sema.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            _ => TypeId::U8,
        };
        // Zig's `analyzeSlice` resolves the elements' layout to address them.
        self.sema.ensure_type_laid_out(elem);
        let (file, cid) = (self.file, self.cid);
        let sent = sentinel_expr.and_then(|s| self.sema.eval_sentinel(file, cid, &env, s, elem));

        // The pointer the slice goes through, or the array place it takes.
        let attrs = match self.sema.types.pointee_place(base.ty) {
            Some(a) => a,
            None => PlaceAttrs {
                is_const: self.place_is_const(&base),
                ..self.place_attrs(&base)
            },
        };
        let (base_ptr, base_len, base_ct_len, elem_ty) = match self.sema.types.get(base.ty).clone()
        {
            TypeKind::Array(a) => {
                let mptr = self.sema.types.intern_many_ptr(a.child, false, a.sentinel);
                let arr_ty = self.sema.types.intern_array(a.len, a.child, a.sentinel);
                let one_ptr_arr = self.sema.types.intern_one_ptr(arr_ty, false);
                let ptr = HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToPtr,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(base)),
                            ty: one_ptr_arr,
                            span,
                        }),
                    },
                    ty: mptr,
                    span,
                };
                let len = HirExpr {
                    kind: HirExprKind::Int(i128::from(a.len)),
                    ty: TypeId::USIZE,
                    span,
                };
                (ptr, Some(len), Some(a.len), a.child)
            }
            TypeKind::Pointer(p) => match p.size {
                PtrSize::Slice => {
                    let mptr = self
                        .sema
                        .types
                        .intern_many_ptr(p.child, p.is_const, p.sentinel);
                    let tmp = self.alloc_local(String::from("__sl"), base.ty, false, None, span);
                    let ptr = HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: vec![HirStmt::InitLocal {
                                local: tmp,
                                value: Some(base),
                                span,
                            }],
                            result: Some(Box::new(HirExpr {
                                kind: HirExprKind::SlicePtr(Box::new(HirExpr {
                                    kind: HirExprKind::Local(tmp),
                                    ty: self.locals[tmp.0 as usize].ty,
                                    span,
                                })),
                                ty: mptr,
                                span,
                            })),
                            ty: mptr,
                            span,
                        }),
                        ty: mptr,
                        span,
                    };
                    let len = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(HirExpr {
                            kind: HirExprKind::Local(tmp),
                            ty: self.locals[tmp.0 as usize].ty,
                            span,
                        })),
                        ty: TypeId::USIZE,
                        span,
                    };
                    (ptr, Some(len), None, p.child)
                }
                PtrSize::One => {
                    if let TypeKind::Array(a) = self.sema.types.get(p.child).clone() {
                        let mptr = self
                            .sema
                            .types
                            .intern_many_ptr(a.child, p.is_const, a.sentinel);
                        let ptr = HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::PtrToPtr,
                                operand: Box::new(base),
                            },
                            ty: mptr,
                            span,
                        };
                        let len = HirExpr {
                            kind: HirExprKind::Int(i128::from(a.len)),
                            ty: TypeId::USIZE,
                            span,
                        };
                        (ptr, Some(len), Some(a.len), a.child)
                    } else {
                        (base, None, None, p.child)
                    }
                }
                PtrSize::Many | PtrSize::C => (base, None, None, p.child),
            },
            _ => {
                self.sema
                    .err(self.file, span, "cannot slice non-array/pointer type");
                return self.void_expr(span);
            }
        };
        // `p[a..]` of a many-item or C pointer is the pointer `a` elements on,
        // of the same kind and sentinel, as Zig's pointer arithmetic gives it.
        if end_expr.is_none()
            && let TypeKind::Pointer(p) = self.sema.types.get(base_ty).clone()
            && matches!(p.size, PtrSize::Many | PtrSize::C)
        {
            if sent.is_some_and(|s| Some(s) != p.sentinel) {
                let msg =
                    "sentinel-terminated slicing of many-item pointer must match existing sentinel";
                self.sema.err(self.file, span, msg);
            }
            let ty = self.sema.types.offset_ptr(base_ty, ct_start);
            return self.advance_ptr(base_ptr, lo, elem_ty, ty, span);
        }

        let ct_end = if end_expr.is_some() {
            ct_end_explicit
        } else {
            base_ct_len
        };
        let ends_at_len = end_expr.is_none() || (ct_end.is_some() && ct_end == base_ct_len);
        let seq_sentinel = self.sema.types.seq_sentinel(base_ty);
        let result_ty = (self.sema.types).slice_result_ty(
            elem_ty,
            attrs,
            ct_start,
            ct_end,
            ends_at_len,
            seq_sentinel,
            sent,
        );

        let check_len = base_len.clone();
        let hi = match end_expr {
            Some(e) => {
                let raw = self.check_expr(e, Some(TypeId::USIZE));
                self.coerce_value(e, raw, TypeId::USIZE)
            }
            None => base_len.unwrap_or(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            }),
        };

        let lo_local = self.alloc_local(String::from("__slo"), TypeId::USIZE, false, None, span);
        let attrs = self.sema.types.elem_place(attrs, elem_ty, ct_start);
        let mptr_ty = (self.sema.types).attrs_ptr(PtrSize::Many, elem_ty, attrs, sent);
        let lo_ref = HirExpr {
            kind: HirExprKind::Local(lo_local),
            ty: TypeId::USIZE,
            span,
        };
        let new_ptr = self.advance_ptr(base_ptr, lo_ref, elem_ty, mptr_ty, span);
        // The pointer and the end, in locals, precede the safe modes' checks:
        // `start <= end`, then `end <= len`, each end and length counting a
        // sentinel.
        let ptr_local = self.alloc_local(String::from("__sptr"), mptr_ty, false, None, span);
        let hi_local = self.alloc_local(String::from("__shi"), TypeId::USIZE, false, None, span);
        let local = |id: LocalId, ty: TypeId| HirExpr {
            kind: HirExprKind::Local(id),
            ty,
            span,
        };
        let plus_one = |e: HirExpr, sentinel: bool| match sentinel {
            false => e,
            true => HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::AddWrap,
                    lhs: Box::new(e),
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::Int(1),
                        ty: TypeId::USIZE,
                        span,
                    }),
                },
                ty: TypeId::USIZE,
                span,
            },
        };
        let mut checks = vec![
            local(lo_local, TypeId::USIZE),
            local(hi_local, TypeId::USIZE),
            plus_one(local(hi_local, TypeId::USIZE), sent.is_some()),
        ];
        checks.extend(check_len.map(|len| plus_one(len, seq_sentinel.is_some())));
        let mut stmts = vec![
            HirStmt::InitLocal {
                local: lo_local,
                value: Some(lo),
                span,
            },
            HirStmt::InitLocal {
                local: ptr_local,
                value: Some(new_ptr),
                span,
            },
            HirStmt::InitLocal {
                local: hi_local,
                value: Some(hi),
                span,
            },
            HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckSlice,
                    args: checks,
                },
                ty: TypeId::VOID,
                span,
            }),
        ];
        if let Some(value) = sent {
            let len = HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::SubWrap,
                    lhs: Box::new(local(hi_local, TypeId::USIZE)),
                    rhs: Box::new(local(lo_local, TypeId::USIZE)),
                },
                ty: TypeId::USIZE,
                span,
            };
            let at_end = self.elem_hir(local(ptr_local, mptr_ty), len, elem_ty, span);
            let expected = self.sentinel_hir(value, elem_ty, span);
            // `!=` of the element type: `null` is no payload, a NaN differs.
            let differs = match expected.kind {
                HirExprKind::Null => HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(at_end.clone())),
                    ty: TypeId::BOOL,
                    span,
                },
                _ => self.binary_hir(BinaryOp::Ne, at_end.clone(), expected.clone(), None, span),
            };
            self.sema.generic_panic(PanicFn::SentinelMismatch, elem_ty);
            stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckSentinel,
                    args: vec![differs, expected, at_end],
                },
                ty: TypeId::VOID,
                span,
            }));
        }
        let new_ptr = local(ptr_local, mptr_ty);
        // Slicing with comptime-known start and end gives `*[N]T`.
        let result = match self.sema.types.get(result_ty) {
            TypeKind::Pointer(rp) if rp.size == PtrSize::One => HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand: Box::new(new_ptr),
                },
                ty: result_ty,
                span,
            },
            _ => HirExpr {
                kind: HirExprKind::SliceInit {
                    ptr: Box::new(new_ptr),
                    len: Box::new(HirExpr {
                        kind: HirExprKind::Binary {
                            op: HirBinOp::SubWrap,
                            lhs: Box::new(local(hi_local, TypeId::USIZE)),
                            rhs: Box::new(local(lo_local, TypeId::USIZE)),
                        },
                        ty: TypeId::USIZE,
                        span,
                    }),
                },
                ty: result_ty,
                span,
            },
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty: result_ty,
                span,
            }),
            ty: result_ty,
            span,
        }
    }

    /// The part of a comptime field a store selects, stopping at a pointer.
    pub(super) fn comptime_field_part(
        &mut self,
        lhs: ExprId,
        at: Span,
        field: TypedComptime,
    ) -> Option<TypedComptime> {
        let expr = self.sema.files[self.file.0 as usize].ast.expr(lhs).clone();
        if expr.span == at {
            return Some(field);
        }
        match expr.kind {
            ExprKind::Index { base, index } => {
                let value = self.comptime_field_part(base, at, field)?;
                if !matches!(
                    self.sema.types.get(value.ty),
                    TypeKind::Array(_) | TypeKind::Vector(_)
                ) {
                    return None;
                }
                let i = self
                    .eval_comptime_checked(index, Some(TypeId::USIZE), expr.span)?
                    .as_usize()?;
                match self
                    .sema
                    .eval_comptime_index(self.file, expr.span, value, i)
                {
                    super::super::eval::EvalFlow::Value(v) => Some(v),
                    _ => None,
                }
            }
            ExprKind::Field { base, name, .. } => {
                let value = self.comptime_field_part(base, at, field)?;
                if !matches!(
                    self.sema.types.get(value.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                ) {
                    return None;
                }
                self.sema
                    .eval_comptime_field_access(self.file, self.cid, value, &name, expr.span)
            }
            _ => None,
        }
    }

    /// A store to a comptime field whose value is `field`: Zig checks it at
    /// comptime (`storeComptimePtr`), and the value stored must equal it.
    pub(super) fn store_comptime_field(
        &mut self,
        op: AssignOp,
        rhs: ExprId,
        field: TypedComptime,
        span: Span,
    ) {
        let target = match op.binary() {
            None => Some(field.ty),
            Some(_) => self.sema.compound_operand_type(op, field.ty),
        };
        let Some(v) = self.eval_comptime_checked(rhs, target, span) else {
            return;
        };
        let (file, cur) = (self.file, field.val.clone());
        let stored = self
            .sema
            .apply_comptime_compound_op(file, span, op, field.ty, cur, v);
        if stored.is_some_and(|s| s.to_key() != field.val.to_key()) {
            let msg =
                "value stored in comptime field does not match the default value of the field";
            self.sema.err(self.file, span, msg);
        }
    }

    /// Reports an assignment to `place`, checked from `lhs`, that is not a variable.
    pub(super) fn check_assignable(&mut self, lhs: ExprId, place: &HirExpr, span: Span) {
        self.check_vector_lane_place(place);
        // A place with one possible value is checked as its value, so its
        // constness is its root's.
        self.sema.ensure_type_laid_out(place.ty);
        let is_const = match one_possible_value(&self.sema.types, place.ty) {
            Some(_) => self.root_is_const(lhs),
            None => self.place_is_const(place),
        };
        if is_const {
            self.sema.err(self.file, span, "cannot assign to constant");
        }
    }

    /// Reports a lane of a vector used as a place at an index that is not
    /// comptime-known: Zig's `elemPtrVector` addresses only a known lane.
    pub(super) fn check_vector_lane_place(&mut self, place: &HirExpr) {
        if let HirExprKind::Index { base, index } = &place.kind {
            self.check_lane_index(base.ty, index);
        }
    }

    pub(super) fn check_lane_index(&mut self, base_ty: TypeId, index: &HirExpr) {
        if matches!(self.sema.types.get(base_ty), TypeKind::Vector(_))
            && !matches!(index.kind, HirExprKind::Int(_))
        {
            self.sema
                .err(self.file, index.span, "vector index not comptime known");
        }
    }

    /// Whether the local that `lhs` projects fields, elements or payloads
    /// of is a constant, or the pointer it reaches them through is.
    fn root_is_const(&self, mut lhs: ExprId) -> bool {
        let mut projected = false;
        loop {
            match &self.sema.files[self.file.0 as usize].ast.expr(lhs).kind {
                ExprKind::Field { base, .. }
                | ExprKind::Index { base, .. }
                | ExprKind::UnwrapOptional(base) => (lhs, projected) = (*base, true),
                ExprKind::Ident(n) => {
                    return match self.lookup_local(n) {
                        Some(LocalEntry::Runtime { id, ty, .. }) => match self.sema.types.get(ty) {
                            TypeKind::Pointer(p) if projected => p.is_const,
                            _ => !self.locals[id.0 as usize].is_var,
                        },
                        Some(LocalEntry::Comptime(_)) => true,
                        _ => false,
                    };
                }
                _ => return false,
            }
        }
    }

    /// Whether `place` is a constant: a local not declared `var`, a `const`
    /// global, memory reached through a `*const` pointer, or a comptime-known value.
    pub(super) fn place_is_const(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Int(_)
            | HirExprKind::WideInt(_)
            | HirExprKind::Bool(_)
            | HirExprKind::Float(_)
            | HirExprKind::Null
            | HirExprKind::ErrorCode(_)
            | HirExprKind::EnumLiteral(_)
            | HirExprKind::ConstData { .. }
            | HirExprKind::ConstAggregate { .. } => true,
            _ => self.place_attrs(e).is_const,
        }
    }
}
