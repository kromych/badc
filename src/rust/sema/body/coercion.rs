//! Type coercions, smart-pointer conversions, const rvalue promotion, and core helpers.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::const_eval::ConstVal;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{expr_is_closure_like, is_cheap_hir_place, is_untyped_num_lit};

impl<'a> BodyChecker<'a> {
    pub(super) fn coerce_block(
        &mut self,
        mut b: HirBlock,
        target: TypeId,
    ) -> Result<HirBlock, RustError> {
        if b.ty == target || b.ty == TY_NEVER || target == TY_NEVER {
            return Ok(b);
        }
        if let Some(tail) = b.tail.take() {
            let c = self.coerce_expr(*tail, target)?;
            b.ty = target;
            b.tail = Some(Box::new(c));
        }
        Ok(b)
    }

    pub(in crate::rust::sema) fn coerce_expr(
        &mut self,
        expr: HirExpr,
        target: TypeId,
    ) -> Result<HirExpr, RustError> {
        let src = expr.ty;
        if src == target || src == TY_NEVER || target == TY_NEVER {
            return Ok(expr);
        }
        let span = expr.span;
        // Nominal generic TAIT (`#[define_opaque]`): transparently wrap/unwrap between
        // the opaque alias wrapper struct and its underlying concrete type.
        if self.sema.opaque_alias_underlying.get(&target) == Some(&src) {
            return Ok(HirExpr {
                kind: HirExprKind::StructInit {
                    fields: vec![(0, expr)],
                },
                ty: target,
                span,
            });
        }
        if self.sema.opaque_alias_underlying.get(&src) == Some(&target) {
            return Ok(HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(expr),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: target,
                span,
            });
        }
        if let (
            TypeKind::Ref {
                mutable: sm,
                inner: si,
            },
            TypeKind::Ref {
                mutable: tm,
                inner: ti,
            },
        ) = (
            self.sema.types.get(src).clone(),
            self.sema.types.get(target).clone(),
        ) && (sm || !tm)
            && (self.sema.opaque_alias_underlying.get(&ti) == Some(&si)
                || self.sema.opaque_alias_underlying.get(&si) == Some(&ti))
        {
            return Ok(HirExpr {
                kind: HirExprKind::Transmute(Box::new(expr)),
                ty: target,
                span,
            });
        }
        let mut deferred_vtable_err: Option<RustError> = None;

        // Non-capturing closure -> `fn(...) -> ...` function pointer coercion.
        if let Some(cinfo) = self.sema.closures.get(&src).cloned()
            && let Some(pfid) = cinfo.plain_fn
            && let TypeKind::FnPtr(fp) = self.sema.types.get(target).clone()
            && !fp.is_variadic
            && cinfo.params == fp.params
            && (cinfo.ret == fp.ret
                || matches!(
                    (self.sema.types.get(cinfo.ret), self.sema.types.get(fp.ret)),
                    (
                        TypeKind::Ptr {
                            mutable: true,
                            inner: a
                        },
                        TypeKind::Ptr {
                            mutable: false,
                            inner: b
                        },
                    ) | (
                        TypeKind::Ref {
                            mutable: true,
                            inner: a
                        },
                        TypeKind::Ref {
                            mutable: false,
                            inner: b
                        },
                    ) if a == b
                ))
        {
            let fn_ref = HirExpr {
                kind: HirExprKind::FnRef(pfid),
                ty: target,
                span,
            };
            if matches!(expr.kind, HirExprKind::StructInit { ref fields } if fields.is_empty())
                || matches!(expr.kind, HirExprKind::Local(_))
            {
                return Ok(fn_ref);
            }
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts: vec![HirStmt::Expr { expr, span }],
                        tail: Some(Box::new(fn_ref)),
                        ty: target,
                        span,
                    }),
                },
                ty: target,
                span,
            });
        }

        // By-value closure coerced to `&dyn Fn(...)` / `&mut dyn Fn(...)` (e.g. RPIT
        // `impl Fn(..., F)` instantiated with `F = &dyn Fn(...)`).
        if self.sema.closures.contains_key(&src)
            && let TypeKind::Ref { mutable, inner } = self.sema.types.get(target).clone()
            && let TypeKind::DynTrait(dt) = self.sema.types.get(inner)
            && dt.fn_sig.is_some()
        {
            let ref_src = self.sema.types.intern_ref(mutable, src);
            let addr_expr = HirExpr {
                kind: HirExprKind::Unary {
                    op: if mutable {
                        UnaryOp::AddrOfMut
                    } else {
                        UnaryOp::AddrOf
                    },
                    expr: Box::new(expr),
                },
                ty: ref_src,
                span,
            };
            return self.coerce_expr(addr_expr, target);
        }

        // Unsized coercion: `&[T; N]` -> `&[T]`, `&mut [T; N]` -> `&mut [T]` or `&[T]`.
        if let (
            TypeKind::Ref {
                mutable: sm,
                inner: si,
            },
            TypeKind::Ref {
                mutable: tm,
                inner: ti,
            },
        ) = (
            self.sema.types.get(src).clone(),
            self.sema.types.get(target).clone(),
        ) {
            let (src_leaf, dst_leaf) = self.sema.peel_matching_transparent_wrappers(si, ti);
            if let (TypeKind::Array { elem: ae, len }, TypeKind::Slice(se)) = (
                self.sema.types.get(src_leaf).clone(),
                self.sema.types.get(dst_leaf).clone(),
            ) && (ae == se || (len == 0 && ae == TY_UNIT))
                && (!tm || sm)
            {
                let array_ptr = if !tm
                    && let HirExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: ref inner,
                    } = expr.kind
                    && let Some(promoted) = self.try_promote_hir_rvalue_ref(inner, src, span)
                {
                    promoted
                } else {
                    expr
                };
                return Ok(HirExpr {
                    kind: HirExprKind::ArrayToSlice {
                        array_ptr: Box::new(array_ptr),
                        len,
                    },
                    ty: target,
                    span,
                });
            }
            // Reborrow nested `&dyn Trait` references (`&&dyn Trait` -> `&dyn Trait`,
            // `&mut &dyn Trait` -> `&dyn Trait`, `&mut &mut dyn Trait` -> `&mut dyn Trait`)
            // BEFORE attempting to create a new vtable for `&dyn Trait`.
            if let TypeKind::Ref {
                mutable: m2,
                inner: inner2,
            } = self.sema.types.get(si).clone()
                && inner2 == ti
                && matches!(self.sema.types.get(ti), TypeKind::DynTrait(_))
                && (!tm || (sm && m2))
            {
                let deref_expr = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(expr),
                    },
                    ty: si,
                    span,
                };
                if si == target {
                    return Ok(deref_expr);
                }
                return Ok(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(deref_expr),
                    },
                    ty: target,
                    span,
                });
            }
            // Unsized coercion: `&T` / `&mut T` -> `&dyn Trait` / `&mut dyn Trait` (including DST wrappers).
            // If `src_leaf` does not implement `dst_leaf`, fall through so `Deref` coercions
            // (e.g. `&SmallBox<dyn Trait, S>` -> `&dyn Trait`) can still succeed.
            if !self.sema.types.is_unsized(src_leaf)
                && matches!(self.sema.types.get(dst_leaf), TypeKind::DynTrait(_))
                && (!tm || sm)
            {
                match self.sema.get_or_create_vtable(src_leaf, dst_leaf, span) {
                    Ok(vtable) => {
                        return Ok(HirExpr {
                            kind: HirExprKind::UnsizeToDyn {
                                expr: Box::new(expr),
                                vtable,
                            },
                            ty: target,
                            span,
                        });
                    }
                    Err(e) => {
                        deferred_vtable_err = Some(e);
                    }
                }
            }
            // Trait object upcast coercion: `&dyn Sub` -> `&dyn Super`.
            if (!tm || sm)
                && let Some(up) = self.try_build_dyn_upcast(expr.clone(), si, ti, target, span)
            {
                return Ok(up);
            }
            // `&mut T` -> `&T`.
            if sm && !tm && si == ti {
                return Ok(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(expr),
                    },
                    ty: target,
                    span,
                });
            }
            // Deref coercion on nested references (`&&T` -> `&T`, `&mut &T` -> `&T`,
            // `&mut &mut T` -> `&mut T`, `&&T` -> `&dyn Trait`).
            if let TypeKind::Ref {
                mutable: m2,
                inner: inner2,
            } = self.sema.types.get(si).clone()
                && (!tm || (sm && m2))
            {
                if inner2 == ti {
                    return Ok(HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(expr),
                        },
                        ty: target,
                        span,
                    });
                }
                {
                    let derefed = HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(expr.clone()),
                        },
                        ty: si,
                        span,
                    };
                    if let Ok(c) = self.coerce_expr(derefed, target) {
                        return Ok(c);
                    }
                }
            }
        }

        // `Box<Concrete>` -> `Box<dyn Trait>`, `Box<[T; N]>` -> `Box<[T]>`, `Box<dyn Sub>` -> `Box<dyn Super>`,
        // and `NonNull<Concrete>` -> `NonNull<dyn Trait>`, `NonNull<[T; N]>` -> `NonNull<[T]>`.
        let box_pair = self
            .sema
            .box_inner_ty(src)
            .zip(self.sema.box_inner_ty(target))
            .map(|(si, ti)| (si, ti, true));
        let nonnull_pair = if box_pair.is_none()
            && let (Some((sgid, sargs)), Some((tgid, targs))) = (
                self.sema.mono_type_origin.get(&src),
                self.sema.mono_type_origin.get(&target),
            )
            && sgid == tgid
            && self.sema.generic_types[sgid.0 as usize].name == "NonNull"
            && let (Some(MonoArg::Type(si)), Some(MonoArg::Type(ti))) =
                (sargs.first(), targs.first())
        {
            Some((*si, *ti, false))
        } else {
            None
        };
        if let Some((si, ti, is_box)) = box_pair.or(nonnull_pair)
            && let Some(coerced) =
                self.try_coerce_box(expr.clone(), si, target, ti, is_box, span)?
        {
            return Ok(coerced);
        }

        // TAIT (`type Alias = impl Trait;`) defining-site coercion: box a concrete value
        // implementing the trait and unsize to `Box<dyn Trait>`.
        if self.sema.tait_types.contains(&target)
            && self.sema.box_inner_ty(src).is_none()
            && !self.sema.types.is_unsized(src)
            && let Some(ti) = self.sema.box_inner_ty(target)
            && let Some(box_gid) = self.sema.core_box_gid()
            && let Ok(box_src_ty) =
                self.sema
                    .instantiate_generic_type_mono(box_gid, vec![MonoArg::Type(src)], span)
            && let Some((impl_idx, imp_subst, fdecl, fattrs, imp_mod, imp_file)) =
                self.sema.find_generic_impl_method(box_src_ty, "new")
        {
            let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
            let mut mono_args = Vec::with_capacity(impl_generics.len());
            for gp in &impl_generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                    && let Some(&tid) = imp_subst.types.get(name)
                {
                    mono_args.push(MonoArg::Type(tid));
                }
            }
            let fid = self.sema.instantiate_mono_fn(
                MonoFnKey::ImplMethod {
                    impl_idx,
                    method_name: String::from("new"),
                },
                mono_args,
                imp_mod,
                imp_file,
                Some(box_src_ty),
                &fdecl,
                &fattrs,
                imp_subst,
                span,
            )?;
            let boxed = HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: fid,
                    args: vec![expr.clone()],
                },
                ty: box_src_ty,
                span,
            };
            if let Some(coerced) = self.try_coerce_box(boxed, src, target, ti, true, span)? {
                return Ok(coerced);
            }
        }

        // `Arc<Concrete>` -> `Arc<dyn Trait>`, `Rc<Concrete>` -> `Rc<dyn Trait>`,
        // `Weak<Concrete>` -> `Weak<dyn Trait>` (and `[T; N]` -> `[T]`).
        if let (Some((sgid, _)), Some((tgid, _))) = (
            self.sema.mono_type_origin.get(&src).cloned(),
            self.sema.mono_type_origin.get(&target).cloned(),
        ) && sgid == tgid
            && ((self.sema.rc_inner_ty(src).is_some() && self.sema.rc_inner_ty(target).is_some())
                || (self.sema.weak_inner_ty(src).is_some()
                    && self.sema.weak_inner_ty(target).is_some()))
            && let Some(coerced) = self.try_coerce_rc_arc(expr.clone(), target, span)?
        {
            return Ok(coerced);
        }

        // Deref coercions for smart pointers & containers:
        // `&Box<T>` / `&mut Box<T>` -> `&T` / `&mut T` / `&dyn Trait`,
        // `&Rc<T>` / `&Arc<T>` -> `&T`,
        // `&Vec<T>` / `&mut Vec<T>` -> `&[T]` / `&mut [T]`,
        // `&String` / `&mut String` -> `&str`.
        if let (
            TypeKind::Ref {
                mutable: sm,
                inner: si,
            },
            TypeKind::Ref {
                mutable: tm,
                inner: ti,
            },
        ) = (
            self.sema.types.get(src).clone(),
            self.sema.types.get(target).clone(),
        ) && (!tm || sm)
        {
            if let Some(box_in) = self.sema.box_inner_ty(si) {
                let derefed_box = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(expr.clone()),
                    },
                    ty: si,
                    span,
                };
                let ptr_ty = self.sema.types.intern_ptr(true, box_in);
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(derefed_box),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: ptr_ty,
                    span,
                };
                let rref_ty = self.sema.types.intern_ref(tm, box_in);
                let as_ref = HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(ptr_expr),
                    },
                    ty: rref_ty,
                    span,
                };
                if rref_ty == target {
                    return Ok(as_ref);
                }
                if let Ok(c) = self.coerce_expr(as_ref, target) {
                    return Ok(c);
                }
            }
            if let Some(rc_in) = self.sema.rc_inner_ty(si)
                && !tm
                && let TypeKind::Struct(st) = self.sema.types.get(si).clone()
                && let Some(rc_ptr_f) = st.fields.first()
                && let Some(inner_box_ty) = self.sema.types.deref_inner(rc_ptr_f.ty)
                && let TypeKind::Struct(ib) = self.sema.types.get(inner_box_ty).clone()
                && let Some((val_idx, val_field)) = ib
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.name == "value")
            {
                let derefed_rc = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(expr.clone()),
                    },
                    ty: si,
                    span,
                };
                let ptr_expr = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(derefed_rc),
                        field_idx: 0,
                        offset: 0,
                        is_packed: false,
                    },
                    ty: rc_ptr_f.ty,
                    span,
                };
                let deref_box = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(ptr_expr),
                    },
                    ty: inner_box_ty,
                    span,
                };
                let val_place = HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(deref_box),
                        field_idx: val_idx,
                        offset: val_field.offset,
                        is_packed: false,
                    },
                    ty: rc_in,
                    span,
                };
                let rref_ty = self.sema.types.intern_ref(false, rc_in);
                let as_ref = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: Box::new(val_place),
                    },
                    ty: rref_ty,
                    span,
                };
                if rref_ty == target {
                    return Ok(as_ref);
                }
                if let Ok(c) = self.coerce_expr(as_ref, target) {
                    return Ok(c);
                }
            }
            if let Some(elem) = self.sema.vec_elem_ty(si)
                && matches!(self.sema.types.get(ti), TypeKind::Slice(e) if *e == elem)
            {
                let derefed_v = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(expr),
                    },
                    ty: si,
                    span,
                };
                return Ok(self.make_vec_slice_expr(derefed_v, elem, tm, span));
            }
            if self.sema.is_string_ty(si) && ti == TY_STR {
                let derefed_s = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(expr),
                    },
                    ty: si,
                    span,
                };
                return Ok(self.make_string_str_expr_ex(derefed_s, tm, span));
            }
            if self.sema.box_inner_ty(si).is_none()
                && self.sema.rc_inner_ty(si).is_none()
                && self.sema.vec_elem_ty(si).is_none()
                && !self.sema.is_string_ty(si)
                && self.sema.types.deref_inner(si).is_none()
                && let Ok(Some((dref_call, _))) = self.try_call_deref_trait(
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(expr.clone()),
                        },
                        ty: si,
                        span,
                    },
                    tm,
                    span,
                )
            {
                if dref_call.ty == target {
                    return Ok(dref_call);
                }
                if let Ok(c) = self.coerce_expr(dref_call, target) {
                    return Ok(c);
                }
            }
        }

        // Raw pointer unsizing / upcasting to `dyn Trait`.
        if let (Some(si), Some(ti)) = (
            self.sema.types.deref_inner(src),
            self.sema.types.deref_inner(target),
        ) && matches!(self.sema.types.get(target), TypeKind::Ptr { .. })
            && matches!(self.sema.types.get(ti), TypeKind::DynTrait(_))
        {
            if !self.sema.types.is_unsized(si) {
                let vtable = self.sema.get_or_create_vtable(si, ti, span)?;
                return Ok(HirExpr {
                    kind: HirExprKind::UnsizeToDyn {
                        expr: Box::new(expr),
                        vtable,
                    },
                    ty: target,
                    span,
                });
            }
            if let Some(up) = self.try_build_dyn_upcast(expr.clone(), si, ti, target, span) {
                return Ok(up);
            }
        }

        // `&T` / `&mut T` -> `*const T` / `*mut T`, `&[E; N]` -> `*const [E]`, and `*mut T` -> `*const T`.
        match (
            self.sema.types.get(src).clone(),
            self.sema.types.get(target).clone(),
        ) {
            (
                TypeKind::Ref {
                    mutable: sm,
                    inner: si,
                },
                TypeKind::Ptr {
                    mutable: tm,
                    inner: ti,
                },
            ) if (!tm || sm)
                && (si == ti
                    || matches!(
                        (self.sema.types.get(si), self.sema.types.get(ti)),
                        (TypeKind::Array { elem: se, .. }, TypeKind::Slice(te)) if se == te
                    )) =>
            {
                return Ok(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(expr),
                    },
                    ty: target,
                    span,
                });
            }
            (
                TypeKind::Ptr {
                    mutable: true,
                    inner: si,
                },
                TypeKind::Ptr {
                    mutable: false,
                    inner: ti,
                },
            ) if si == ti => {
                return Ok(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(expr),
                    },
                    ty: target,
                    span,
                });
            }
            // C-string literal `*const i8` <-> `*const u8` convenience for C FFI (`c"..."`).
            (
                TypeKind::Ptr {
                    mutable: false,
                    inner: TY_I8 | TY_U8,
                },
                _,
            ) if matches!(expr.kind, HirExprKind::CStrLit(_)) => {
                return Ok(HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(expr),
                    },
                    ty: target,
                    span,
                });
            }
            _ => {}
        }

        // `Pin<P1>` -> `Pin<P2>` unsizing coercion (e.g. `Pin<Box<F>>` -> `Pin<Box<dyn Future>>`,
        // `Pin<&mut F>` -> `Pin<&mut dyn Future>`).
        if let (Some(src_pin_inner), Some(dst_pin_inner)) =
            (self.sema.pin_inner_ty(src), self.sema.pin_inner_ty(target))
            && src_pin_inner != dst_pin_inner
        {
            let inner_expr = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(expr.clone()),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: src_pin_inner,
                span,
            };
            if let Ok(coerced_inner) = self.coerce_expr(inner_expr, dst_pin_inner) {
                return Ok(HirExpr {
                    kind: HirExprKind::StructInit {
                        fields: vec![(0, coerced_inner)],
                    },
                    ty: target,
                    span,
                });
            }
        }

        // Element-wise tuple coercion (e.g. `(&[u8; 64], &[u8; 64])` -> `(&[u8], &[u8])`,
        // `(&Vec<T>, &U)` -> `(&[T], &U)`).
        if let (TypeKind::Tuple(st), TypeKind::Tuple(tt)) = (
            self.sema.types.get(src).clone(),
            self.sema.types.get(target).clone(),
        ) && st.elems.len() == tt.elems.len()
        {
            if let HirExprKind::TupleInit(es) = expr.kind.clone() {
                let mut coerced = Vec::with_capacity(es.len());
                let mut ok = true;
                for (e, &dt) in es.into_iter().zip(tt.elems.iter()) {
                    match self.coerce_expr(e, dt) {
                        Ok(ce) => coerced.push(ce),
                        Err(_) => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return Ok(HirExpr {
                        kind: HirExprKind::TupleInit(coerced),
                        ty: target,
                        span,
                    });
                }
            } else if let HirExprKind::Block { label_id, block } = expr.kind.clone()
                && let HirBlock {
                    stmts,
                    tail: Some(tail),
                    span: blk_span,
                    ..
                } = *block
                && let Ok(coerced_tail) = self.coerce_expr(*tail, target)
            {
                return Ok(HirExpr {
                    kind: HirExprKind::Block {
                        label_id,
                        block: Box::new(HirBlock {
                            stmts,
                            tail: Some(Box::new(coerced_tail)),
                            ty: target,
                            span: blk_span,
                        }),
                    },
                    ty: target,
                    span,
                });
            } else if is_cheap_hir_place(&expr) {
                let mut coerced = Vec::with_capacity(st.elems.len());
                let mut ok = true;
                for (i, (&se, &te)) in st.elems.iter().zip(tt.elems.iter()).enumerate() {
                    let fe = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(expr.clone()),
                            field_idx: i,
                            offset: st.offsets[i],
                            is_packed: false,
                        },
                        ty: se,
                        span,
                    };
                    match self.coerce_expr(fe, te) {
                        Ok(ce) => coerced.push(ce),
                        Err(_) => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return Ok(HirExpr {
                        kind: HirExprKind::TupleInit(coerced),
                        ty: target,
                        span,
                    });
                }
            } else {
                let saved_locals_len = self.locals.len();
                let tmp_lid =
                    self.alloc_local(String::from("__tup_coerce"), src, false, false, span);
                let tmp_expr = HirExpr {
                    kind: HirExprKind::Local(tmp_lid),
                    ty: src,
                    span,
                };
                let mut coerced = Vec::with_capacity(st.elems.len());
                let mut ok = true;
                for (i, (&se, &te)) in st.elems.iter().zip(tt.elems.iter()).enumerate() {
                    let fe = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(tmp_expr.clone()),
                            field_idx: i,
                            offset: st.offsets[i],
                            is_packed: false,
                        },
                        ty: se,
                        span,
                    };
                    match self.coerce_expr(fe, te) {
                        Ok(ce) => coerced.push(ce),
                        Err(_) => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts: vec![HirStmt::Let {
                                    pat: Box::new(HirPat {
                                        kind: HirPatKind::Binding {
                                            local: tmp_lid,
                                            by_ref: false,
                                            subpat: None,
                                        },
                                        ty: src,
                                        span,
                                    }),
                                    init: Some(Box::new(expr)),
                                    span,
                                }],
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::TupleInit(coerced),
                                    ty: target,
                                    span,
                                })),
                                ty: target,
                                span,
                            }),
                        },
                        ty: target,
                        span,
                    });
                }
                self.locals.truncate(saved_locals_len);
            }
        }

        if let Some(e) = deferred_vtable_err {
            return Err(e);
        }

        Err(RustError::new(
            Phase::Sema,
            span,
            format!(
                "mismatched types: expected `{}`, found `{}`",
                self.sema.types.type_name(target),
                self.sema.types.type_name(src)
            ),
        ))
    }

    pub(super) fn is_coercive_branch_expected(&self, exp: TypeId) -> bool {
        matches!(self.sema.types.get(exp), TypeKind::FnPtr(_))
            || self.sema.types.is_fat_ptr(exp)
            || self
                .sema
                .box_inner_ty(exp)
                .is_some_and(|bi| self.sema.types.is_unsized(bi))
            || self
                .sema
                .rc_inner_ty(exp)
                .is_some_and(|ri| self.sema.types.is_unsized(ri))
            || self.sema.pin_inner_ty(exp).is_some_and(|pi| {
                self.sema.types.is_fat_ptr(pi)
                    || self
                        .sema
                        .box_inner_ty(pi)
                        .is_some_and(|bi| self.sema.types.is_unsized(bi))
                    || self
                        .sema
                        .rc_inner_ty(pi)
                        .is_some_and(|ri| self.sema.types.is_unsized(ri))
            })
    }

    pub(super) fn try_coerce_rc_arc(
        &mut self,
        expr: HirExpr,
        target_rc: TypeId,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let (TypeKind::Struct(src_st), TypeKind::Struct(dst_st)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(target_rc).clone(),
        ) else {
            return Ok(None);
        };
        let (Some(sf0), Some(df0)) = (src_st.fields.first(), dst_st.fields.first()) else {
            return Ok(None);
        };
        let (Some(src_box), Some(dst_box)) = (
            self.sema.types.deref_inner(sf0.ty),
            self.sema.types.deref_inner(df0.ty),
        ) else {
            return Ok(None);
        };
        let (src_leaf, dst_leaf) = self
            .sema
            .peel_matching_transparent_wrappers(src_box, dst_box);
        let b_lid = self.alloc_local(String::from("__rc_unsize"), expr.ty, false, false, span);
        let b_ptr = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Local(b_lid),
                    ty: expr.ty,
                    span,
                }),
                field_idx: 0,
                offset: 0,
                is_packed: false,
            },
            ty: sf0.ty,
            span,
        };
        let converted_ptr = if !self.sema.types.is_unsized(src_leaf)
            && matches!(self.sema.types.get(dst_leaf), TypeKind::DynTrait(_))
        {
            let vtable = self.sema.get_or_create_vtable(src_leaf, dst_leaf, span)?;
            HirExpr {
                kind: HirExprKind::UnsizeToDyn {
                    expr: Box::new(b_ptr),
                    vtable,
                },
                ty: df0.ty,
                span,
            }
        } else if let (TypeKind::Array { elem: se, len }, TypeKind::Slice(te)) = (
            self.sema.types.get(src_leaf).clone(),
            self.sema.types.get(dst_leaf).clone(),
        ) && se == te
        {
            HirExpr {
                kind: HirExprKind::ArrayToSlice {
                    array_ptr: Box::new(b_ptr),
                    len,
                },
                ty: df0.ty,
                span,
            }
        } else if let Some(up) =
            self.try_build_dyn_upcast(b_ptr.clone(), src_leaf, dst_leaf, df0.ty, span)
        {
            up
        } else {
            return Ok(None);
        };
        let forget_call = self.emit_core_mem_forget(
            HirExpr {
                kind: HirExprKind::Local(b_lid),
                ty: expr.ty,
                span,
            },
            span,
        )?;
        let out_lid = self.alloc_local(String::from("__rc_fat"), target_rc, false, false, span);
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: b_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: expr.ty,
                                span,
                            }),
                            init: Some(Box::new(expr)),
                            span,
                        },
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: out_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: target_rc,
                                span,
                            }),
                            init: Some(Box::new(HirExpr {
                                kind: HirExprKind::StructInit {
                                    fields: vec![(0, converted_ptr)],
                                },
                                ty: target_rc,
                                span,
                            })),
                            span,
                        },
                        HirStmt::Expr {
                            expr: forget_call,
                            span,
                        },
                    ],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(out_lid),
                        ty: target_rc,
                        span,
                    })),
                    ty: target_rc,
                    span,
                }),
            },
            ty: target_rc,
            span,
        }))
    }

    pub(super) fn try_coerce_box(
        &mut self,
        expr: HirExpr,
        src_inner: TypeId,
        target_box: TypeId,
        dst_inner: TypeId,
        is_box: bool,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        if src_inner == dst_inner {
            return Ok(Some(expr));
        }
        let src_ptr_ty = self.sema.types.intern_ptr(is_box, src_inner);
        let dst_ptr_ty = self.sema.types.intern_ptr(is_box, dst_inner);
        let b_lid = self.alloc_local(String::from("__box_unsize"), expr.ty, false, false, span);
        let b_ptr = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Local(b_lid),
                    ty: expr.ty,
                    span,
                }),
                field_idx: 0,
                offset: 0,
                is_packed: false,
            },
            ty: src_ptr_ty,
            span,
        };
        let (src_leaf, dst_leaf) = self
            .sema
            .peel_matching_transparent_wrappers(src_inner, dst_inner);
        let converted_ptr = if !self.sema.types.is_unsized(src_leaf)
            && matches!(self.sema.types.get(dst_leaf), TypeKind::DynTrait(_))
        {
            let vtable = self.sema.get_or_create_vtable(src_leaf, dst_leaf, span)?;
            HirExpr {
                kind: HirExprKind::UnsizeToDyn {
                    expr: Box::new(b_ptr),
                    vtable,
                },
                ty: dst_ptr_ty,
                span,
            }
        } else if let (TypeKind::Array { elem: se, len }, TypeKind::Slice(te)) = (
            self.sema.types.get(src_leaf).clone(),
            self.sema.types.get(dst_leaf).clone(),
        ) && se == te
        {
            HirExpr {
                kind: HirExprKind::ArrayToSlice {
                    array_ptr: Box::new(b_ptr),
                    len,
                },
                ty: dst_ptr_ty,
                span,
            }
        } else if let Some(up) =
            self.try_build_dyn_upcast(b_ptr.clone(), src_leaf, dst_leaf, dst_ptr_ty, span)
        {
            up
        } else {
            return Ok(None);
        };
        // Transfer ownership of the heap pointer cleanly into the new unsized Box by calling
        // `core::mem::forget` on the temporary source Box so it doesn't double-free!
        let forget_call = self.emit_core_mem_forget(
            HirExpr {
                kind: HirExprKind::Local(b_lid),
                ty: expr.ty,
                span,
            },
            span,
        )?;
        let out_lid = self.alloc_local(String::from("__box_fat"), target_box, false, false, span);
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: b_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: expr.ty,
                                span,
                            }),
                            init: Some(Box::new(expr)),
                            span,
                        },
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: out_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: target_box,
                                span,
                            }),
                            init: Some(Box::new(HirExpr {
                                kind: HirExprKind::StructInit {
                                    fields: vec![(0, converted_ptr)],
                                },
                                ty: target_box,
                                span,
                            })),
                            span,
                        },
                        HirStmt::Expr {
                            expr: forget_call,
                            span,
                        },
                    ],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(out_lid),
                        ty: target_box,
                        span,
                    })),
                    ty: target_box,
                    span,
                }),
            },
            ty: target_box,
            span,
        }))
    }

    fn emit_core_mem_forget(&mut self, val: HirExpr, span: Span) -> Result<HirExpr, RustError> {
        let Some(cm) = self.sema.core_mod_id else {
            return Ok(HirExpr {
                kind: HirExprKind::Unit,
                ty: TY_UNIT,
                span,
            });
        };
        let &mm = self.sema.modules[cm]
            .submodules
            .get("mem")
            .ok_or_else(|| RustError::new(Phase::Sema, span, "missing core::mem"))?;
        let &gfid = self.sema.modules[mm]
            .generic_fns
            .get("forget")
            .ok_or_else(|| RustError::new(Phase::Sema, span, "missing core::mem::forget"))?;
        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
        let mut subst = SubstEnv::default();
        if let Some(GenericParam::Type(__tp)) = tpl.decl.generics.first()
            && let TypeGenericParam { name, .. } = __tp.as_ref()
        {
            subst.types.insert(name.clone(), val.ty);
        }
        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::Free(gfid),
            vec![MonoArg::Type(val.ty)],
            tpl.mod_id,
            tpl.file,
            None,
            &tpl.decl,
            &tpl.attrs,
            subst,
            span,
        )?;
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![val],
            },
            ty: TY_UNIT,
            span,
        })
    }

    pub(super) fn make_vec_slice_expr(
        &mut self,
        vec_val: HirExpr,
        elem: TypeId,
        mutable: bool,
        span: Span,
    ) -> HirExpr {
        let vty = vec_val.ty;
        let ptr_ty = self.sema.types.intern_ptr(true, elem);
        let sl_ty = self.sema.types.intern_slice(elem);
        let ref_ty = self.sema.types.intern_ref(mutable, sl_ty);
        let (ptr_off, len_off) = match self.sema.types.get(vty) {
            TypeKind::Struct(st) if st.fields.len() >= 2 => {
                (st.fields[0].offset, st.fields[1].offset)
            }
            _ => (0, 8),
        };
        if is_cheap_hir_place(&vec_val) {
            let p = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(vec_val.clone()),
                    field_idx: 0,
                    offset: ptr_off,
                    is_packed: false,
                },
                ty: ptr_ty,
                span,
            };
            let l = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(vec_val),
                    field_idx: 1,
                    offset: len_off,
                    is_packed: false,
                },
                ty: TY_USIZE,
                span,
            };
            return HirExpr {
                kind: HirExprKind::MakeSlice {
                    ptr: Box::new(p),
                    len: Box::new(l),
                },
                ty: ref_ty,
                span,
            };
        }
        // Rvalue `Vec<T>`: borrow via `&vec_val` / `&mut vec_val` and call `Vec::as_slice` /
        // `Vec::as_mut_slice` so drop elaboration keeps the temporary alive for the full
        // enclosing statement (or extended `let` binding) instead of freeing inside an inner block.
        let vref_ty = self.sema.types.intern_ref(mutable, vty);
        let vref = HirExpr {
            kind: HirExprKind::Unary {
                op: if mutable {
                    UnaryOp::AddrOfMut
                } else {
                    UnaryOp::AddrOf
                },
                expr: Box::new(vec_val),
            },
            ty: vref_ty,
            span,
        };
        let method = if mutable { "as_mut_slice" } else { "as_slice" };
        if let Ok(call) = self.call_vec_method_hir(vty, method, vref.clone(), span) {
            return call;
        }
        let p = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(vref.clone()),
                    },
                    ty: vty,
                    span,
                }),
                field_idx: 0,
                offset: ptr_off,
                is_packed: false,
            },
            ty: ptr_ty,
            span,
        };
        let l = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(vref),
                    },
                    ty: vty,
                    span,
                }),
                field_idx: 1,
                offset: len_off,
                is_packed: false,
            },
            ty: TY_USIZE,
            span,
        };
        HirExpr {
            kind: HirExprKind::MakeSlice {
                ptr: Box::new(p),
                len: Box::new(l),
            },
            ty: ref_ty,
            span,
        }
    }

    pub(super) fn make_string_str_expr(&mut self, str_val: HirExpr, span: Span) -> HirExpr {
        self.make_string_str_expr_ex(str_val, false, span)
    }

    pub(super) fn make_string_mut_str_expr(&mut self, str_val: HirExpr, span: Span) -> HirExpr {
        self.make_string_str_expr_ex(str_val, true, span)
    }

    fn make_string_str_expr_ex(&mut self, str_val: HirExpr, mutable: bool, span: Span) -> HirExpr {
        let sty = str_val.ty;
        let out_str_ty = if mutable {
            self.sema.types.intern_ref(true, TY_STR)
        } else {
            TY_STR_REF
        };
        if is_cheap_hir_place(&str_val) {
            let vec_ty = match self.sema.types.get(sty) {
                TypeKind::Struct(st) if !st.fields.is_empty() => st.fields[0].ty,
                _ => return str_val,
            };
            let vec_field = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(str_val),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: vec_ty,
                span,
            };
            let byte_sl = self.make_vec_slice_expr(vec_field, TY_U8, mutable, span);
            return HirExpr {
                kind: HirExprKind::Cast {
                    expr: Box::new(byte_sl),
                },
                ty: out_str_ty,
                span,
            };
        }
        // Rvalue `String`: call `String::as_str(&str_val)` directly so the temporary lives
        // for the full enclosing statement (or extended `let` binding) without premature drop.
        let method_name = if mutable { "as_mut_str" } else { "as_str" };
        if let Some(fid) = self.sema.get_inherent_method(sty, method_name) {
            let sref_ty = self.sema.types.intern_ref(mutable, sty);
            return HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: fid,
                    args: vec![HirExpr {
                        kind: HirExprKind::Unary {
                            op: if mutable {
                                UnaryOp::AddrOfMut
                            } else {
                                UnaryOp::AddrOf
                            },
                            expr: Box::new(str_val),
                        },
                        ty: sref_ty,
                        span,
                    }],
                },
                ty: out_str_ty,
                span,
            };
        }
        let vec_ty = match self.sema.types.get(sty) {
            TypeKind::Struct(st) if !st.fields.is_empty() => st.fields[0].ty,
            _ => return str_val,
        };
        let vec_field = HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(str_val),
                field_idx: 0,
                offset: 0,
                is_packed: false,
            },
            ty: vec_ty,
            span,
        };
        let byte_sl = self.make_vec_slice_expr(vec_field, TY_U8, mutable, span);
        HirExpr {
            kind: HirExprKind::Cast {
                expr: Box::new(byte_sl),
            },
            ty: out_str_ty,
            span,
        }
    }

    pub(super) fn emit_structural_clone(
        &mut self,
        hrecv: HirExpr,
        stripped_recv: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let ty = stripped_recv.ty;
        let ref_ty = self.sema.types.intern_ref(false, ty);
        let ref_init = if matches!(
            self.sema.types.get(hrecv.ty),
            TypeKind::Ref { inner, .. } if *inner == ty
        ) {
            hrecv
        } else {
            HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    expr: Box::new(stripped_recv),
                },
                ty: ref_ty,
                span,
            }
        };
        let rlid = self.alloc_local(String::from("__cl_ref"), ref_ty, false, false, span);
        let let_stmt = HirStmt::Let {
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: rlid,
                    by_ref: false,
                    subpat: None,
                },
                ty: ref_ty,
                span,
            }),
            init: Some(Box::new(ref_init)),
            span,
        };
        let deref_ref = || HirExpr {
            kind: HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: Box::new(HirExpr {
                    kind: HirExprKind::Local(rlid),
                    ty: ref_ty,
                    span,
                }),
            },
            ty,
            span,
        };
        let cloned = match self.sema.types.get(ty).clone() {
            TypeKind::Struct(st) => {
                let packed = st.repr.packed.is_some();
                let mut fields = Vec::with_capacity(st.fields.len());
                for (idx, fi) in st.fields.iter().enumerate() {
                    let fexpr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(deref_ref()),
                            field_idx: idx,
                            offset: fi.offset,
                            is_packed: packed,
                        },
                        ty: fi.ty,
                        span,
                    };
                    let val = if self.sema.type_needs_drop(fi.ty) {
                        let fref = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(fexpr),
                            },
                            ty: self.sema.types.intern_ref(false, fi.ty),
                            span,
                        };
                        self.check_method_call_on_hir(
                            fref,
                            span,
                            "clone",
                            &[],
                            &[],
                            Some(fi.ty),
                            span,
                            0,
                        )?
                    } else {
                        fexpr
                    };
                    fields.push((idx, val));
                }
                HirExpr {
                    kind: HirExprKind::StructInit { fields },
                    ty,
                    span,
                }
            }
            TypeKind::Tuple(tt) => {
                let mut elems = Vec::with_capacity(tt.elems.len());
                for (idx, &et) in tt.elems.iter().enumerate() {
                    let fexpr = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(deref_ref()),
                            field_idx: idx,
                            offset: tt.offsets[idx],
                            is_packed: false,
                        },
                        ty: et,
                        span,
                    };
                    let val = if self.sema.type_needs_drop(et) {
                        let fref = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(fexpr),
                            },
                            ty: self.sema.types.intern_ref(false, et),
                            span,
                        };
                        self.check_method_call_on_hir(
                            fref,
                            span,
                            "clone",
                            &[],
                            &[],
                            Some(et),
                            span,
                            0,
                        )?
                    } else {
                        fexpr
                    };
                    elems.push(val);
                }
                HirExpr {
                    kind: HirExprKind::TupleInit(elems),
                    ty,
                    span,
                }
            }
            TypeKind::Array { elem, len } if len <= 64 => {
                let mut elems = Vec::with_capacity(len as usize);
                for i in 0..len {
                    let fexpr = HirExpr {
                        kind: HirExprKind::Index {
                            base: Box::new(deref_ref()),
                            index: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(i as i128),
                                ty: TY_USIZE,
                                span,
                            }),
                        },
                        ty: elem,
                        span,
                    };
                    let val = if self.sema.type_needs_drop(elem) {
                        let fref = HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(fexpr),
                            },
                            ty: self.sema.types.intern_ref(false, elem),
                            span,
                        };
                        self.check_method_call_on_hir(
                            fref,
                            span,
                            "clone",
                            &[],
                            &[],
                            Some(elem),
                            span,
                            0,
                        )?
                    } else {
                        fexpr
                    };
                    elems.push(val);
                }
                HirExpr {
                    kind: HirExprKind::ArrayInit(elems),
                    ty,
                    span,
                }
            }
            TypeKind::Enum(et) => {
                let mut arms = Vec::with_capacity(et.variants.len());
                for (v_idx, var) in et.variants.iter().enumerate() {
                    let mut pat_fields = Vec::with_capacity(var.fields.len());
                    let mut init_fields = Vec::with_capacity(var.fields.len());
                    for (fidx, fi) in var.fields.iter().enumerate() {
                        let fref_ty = self.sema.types.intern_ref(false, fi.ty);
                        let flid = self.alloc_local(
                            format!("__cl_ev_{v_idx}_{fidx}"),
                            fref_ty,
                            false,
                            false,
                            span,
                        );
                        pat_fields.push((
                            fidx,
                            HirPat {
                                kind: HirPatKind::Binding {
                                    local: flid,
                                    by_ref: true,
                                    subpat: None,
                                },
                                ty: fi.ty,
                                span,
                            },
                        ));
                        let fval = if self.sema.type_needs_drop(fi.ty) {
                            self.check_method_call_on_hir(
                                HirExpr {
                                    kind: HirExprKind::Local(flid),
                                    ty: fref_ty,
                                    span,
                                },
                                span,
                                "clone",
                                &[],
                                &[],
                                Some(fi.ty),
                                span,
                                0,
                            )?
                        } else {
                            HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(HirExpr {
                                        kind: HirExprKind::Local(flid),
                                        ty: fref_ty,
                                        span,
                                    }),
                                },
                                ty: fi.ty,
                                span,
                            }
                        };
                        init_fields.push((fidx, fval));
                    }
                    arms.push(HirMatchArm {
                        pat: HirPat {
                            kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                variant_idx: v_idx,
                                discriminant: var.discriminant,
                                fields: pat_fields,
                            })),
                            ty,
                            span,
                        },
                        guard: None,
                        body: HirExpr {
                            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                variant_idx: v_idx,
                                discriminant: var.discriminant,
                                fields: init_fields,
                            })),
                            ty,
                            span,
                        },
                        span,
                    });
                }
                HirExpr {
                    kind: HirExprKind::Match(Box::new(HirMatch {
                        scrutinee: Box::new(deref_ref()),
                        arms,
                        drop_before_else: false,
                    })),
                    ty,
                    span,
                }
            }
            _ => deref_ref(),
        };
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![let_stmt],
                    tail: Some(Box::new(cloned)),
                    ty,
                    span,
                }),
            },
            ty,
            span,
        })
    }

    pub(super) fn make_ref_expr(
        &mut self,
        expr: HirExpr,
        mutable: bool,
        ref_ty: TypeId,
        span: Span,
    ) -> HirExpr {
        if !mutable && let Some(promoted) = self.try_promote_hir_rvalue_ref(&expr, ref_ty, span) {
            return promoted;
        }
        HirExpr {
            kind: HirExprKind::Unary {
                op: if mutable {
                    UnaryOp::AddrOfMut
                } else {
                    UnaryOp::AddrOf
                },
                expr: Box::new(expr),
            },
            ty: ref_ty,
            span,
        }
    }

    pub(super) fn try_promote_hir_rvalue_ref(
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
            && self.sema.types.align_of(base.ty) > self.sema.types.align_of(hi.ty)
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
        if !self.sema.type_needs_drop(expr.ty) {
            return false;
        }
        match &expr.kind {
            HirExprKind::ConstBytes(_) => false,
            HirExprKind::EnumInit(ei) => {
                self.sema.has_explicit_drop_impl(expr.ty)
                    || ei
                        .fields
                        .iter()
                        .any(|(_, fe)| self.hir_expr_value_needs_drop(fe))
            }
            HirExprKind::StructInit { fields } => {
                self.sema.has_explicit_drop_impl(expr.ty)
                    || self.sema.box_inner_ty(expr.ty).is_some()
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
        if self.sema.types.is_unsized(expr.ty)
            || self.sema.types.size_of(expr.ty) > (1 << 20)
            || self.hir_expr_value_needs_drop(expr)
            || self.sema.types.has_interior_mutability(expr.ty)
        {
            return None;
        }
        let cv = self.eval_hir_const(expr)?;
        let sz = self.sema.types.size_of(expr.ty) as usize;
        let mut bytes = vec![0u8; sz.max(1)];
        let mut relocs = Vec::new();
        cv.encode(&self.sema.types, expr.ty, 0, &mut bytes, &mut relocs);
        let gid = GlobalId(self.sema.globals.len() as u32);
        let name = format!("__promoted_{}", gid.0);
        self.sema.globals.push(HirGlobal {
            id: gid,
            name: name.clone(),
            link_name: name,
            ty: expr.ty,
            is_mut: false,
            is_extern: false,
            is_exported: false,
            is_thread_local: false,
            is_used: false,
            link_section: None,
            init: HirGlobalInit::Bytes { bytes, relocs },
            file: self.file,
            span,
        });
        Some(gid)
    }

    fn eval_hir_const(&mut self, e: &HirExpr) -> Option<ConstVal> {
        match &e.kind {
            HirExprKind::Unit => Some(ConstVal::Unit),
            HirExprKind::BoolLit(b) => Some(ConstVal::Bool(*b)),
            HirExprKind::CharLit(c) => Some(ConstVal::Char(*c)),
            HirExprKind::IntLit(v) => Some(ConstVal::Int(*v)),
            HirExprKind::FloatLit(f) => Some(ConstVal::Float(*f)),
            HirExprKind::StrLit(s) => Some(ConstVal::Str(s.clone())),
            HirExprKind::ByteStrLit(b) => Some(ConstVal::Bytes(b.clone())),
            HirExprKind::CStrLit(b) => Some(ConstVal::CStr(b.clone())),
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
                HirExprKind::TupleInit(elems) => {
                    elems.get(*field_idx).and_then(|el| self.eval_hir_const(el))
                }
                HirExprKind::StructInit { fields } => fields
                    .iter()
                    .find(|(idx, _)| idx == field_idx)
                    .and_then(|(_, fe)| self.eval_hir_const(fe)),
                _ => {
                    let bv = self.eval_hir_const(base)?;
                    let ConstVal::Aggregate { bytes, relocs } = bv else {
                        return None;
                    };
                    let off = *offset as usize;
                    let sz = self.sema.types.size_of(e.ty) as usize;
                    if sz == 0 {
                        return Some(ConstVal::Unit);
                    }
                    if off + sz > bytes.len() {
                        return None;
                    }
                    Some(crate::rust::sema::const_eval::decode_const_val(
                        &self.sema.types,
                        e.ty,
                        off,
                        &bytes,
                        &relocs,
                    ))
                }
            },
            HirExprKind::UnionField { base, .. } => {
                let bv = self.eval_hir_const(base)?;
                let ConstVal::Aggregate { bytes, relocs } = bv else {
                    return None;
                };
                let sz = self.sema.types.size_of(e.ty) as usize;
                if sz == 0 {
                    return Some(ConstVal::Unit);
                }
                if sz > bytes.len() {
                    return None;
                }
                Some(crate::rust::sema::const_eval::decode_const_val(
                    &self.sema.types,
                    e.ty,
                    0,
                    &bytes,
                    &relocs,
                ))
            }
            HirExprKind::Index { base, index } => {
                let ConstVal::Int(idx) = self.eval_hir_const(index)? else {
                    return None;
                };
                if idx < 0 {
                    return None;
                }
                match &base.kind {
                    HirExprKind::ArrayInit(elems) => elems
                        .get(idx as usize)
                        .and_then(|el| self.eval_hir_const(el)),
                    HirExprKind::ArrayRepeat { value, len } => {
                        if (idx as u64) < *len {
                            self.eval_hir_const(value)
                        } else {
                            None
                        }
                    }
                    _ => {
                        let TypeKind::Array { elem, len } = self.sema.types.get(base.ty).clone()
                        else {
                            return None;
                        };
                        if (idx as u64) >= len {
                            return None;
                        }
                        let ConstVal::Aggregate { bytes, relocs } = self.eval_hir_const(base)?
                        else {
                            return None;
                        };
                        let esz = self.sema.types.size_of(elem) as usize;
                        if esz == 0 {
                            return Some(ConstVal::Unit);
                        }
                        let off = (idx as usize).checked_mul(esz)?;
                        if off + esz > bytes.len() {
                            return None;
                        }
                        Some(crate::rust::sema::const_eval::decode_const_val(
                            &self.sema.types,
                            elem,
                            off,
                            &bytes,
                            &relocs,
                        ))
                    }
                }
            }
            HirExprKind::TupleInit(elems) => {
                let TypeKind::Tuple(tt) = self.sema.types.get(e.ty).clone() else {
                    return None;
                };
                let mut bytes = vec![0u8; tt.size as usize];
                let mut relocs = Vec::new();
                for (i, el) in elems.iter().enumerate() {
                    let cv = self.eval_hir_const(el)?;
                    let off = tt.offsets[i] as usize;
                    let esz = self.sema.types.size_of(el.ty) as usize;
                    if off + esz <= bytes.len() {
                        cv.encode(
                            &self.sema.types,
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
                let TypeKind::Array { elem, .. } = self.sema.types.get(e.ty).clone() else {
                    return None;
                };
                let esz = self.sema.types.size_of(elem) as usize;
                let total = self.sema.types.size_of(e.ty) as usize;
                let mut bytes = vec![0u8; total];
                let mut relocs = Vec::new();
                for (i, el) in elems.iter().enumerate() {
                    let cv = self.eval_hir_const(el)?;
                    let off = i * esz;
                    if off + esz <= bytes.len() {
                        cv.encode(
                            &self.sema.types,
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
                let TypeKind::Array { elem, .. } = self.sema.types.get(e.ty).clone() else {
                    return None;
                };
                let cv = self.eval_hir_const(value)?;
                let esz = self.sema.types.size_of(elem) as usize;
                let total = self.sema.types.size_of(e.ty) as usize;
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
                            &self.sema.types,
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
                let TypeKind::Struct(st) = self.sema.types.get(e.ty).clone() else {
                    return None;
                };
                let mut bytes = vec![0u8; st.size as usize];
                let mut relocs = Vec::new();
                for (fidx, fe) in fields {
                    let cv = self.eval_hir_const(fe)?;
                    let fi = st.fields.get(*fidx)?;
                    let off = fi.offset as usize;
                    let fsz = self.sema.types.size_of(fi.ty) as usize;
                    if off + fsz <= bytes.len() {
                        cv.encode(
                            &self.sema.types,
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
                let TypeKind::Enum(et) = self.sema.types.get(e.ty).clone() else {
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
                        let nsz = self.sema.types.size_of(niche.niche_ty) as usize;
                        if noff + nsz <= bytes.len() {
                            ConstVal::Int(niche.niche_val).encode(
                                &self.sema.types,
                                niche.niche_ty,
                                noff,
                                &mut bytes[noff..noff + nsz],
                                &mut relocs,
                            );
                        }
                    }
                } else if et.tag_ty != TY_UNIT {
                    let tag_sz = self.sema.types.size_of(et.tag_ty) as usize;
                    if tag_sz <= bytes.len() {
                        ConstVal::Int(*discriminant).encode(
                            &self.sema.types,
                            et.tag_ty,
                            0,
                            &mut bytes[..tag_sz],
                            &mut relocs,
                        );
                    }
                }
                for (fidx, fe) in fields {
                    let cv = self.eval_hir_const(fe)?;
                    let fi = v.fields.get(*fidx)?;
                    let off = (et.payload_offset + fi.offset) as usize;
                    let fsz = self.sema.types.size_of(fi.ty) as usize;
                    if off + fsz <= bytes.len() {
                        cv.encode(
                            &self.sema.types,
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
                if self.sema.types.is_unsized(inner.ty)
                    || self.hir_expr_value_needs_drop(inner)
                    || self.sema.types.has_interior_mutability(inner.ty)
                {
                    return None;
                }
                let cv = self.eval_hir_const(inner)?;
                let isz = self.sema.types.size_of(inner.ty) as usize;
                let align = self.sema.types.align_of(inner.ty).max(1) as usize;
                let mut sub_bytes = vec![0u8; isz.max(1)];
                let mut sub_relocs = Vec::new();
                cv.encode(
                    &self.sema.types,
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
                let ptr_cv = self.eval_hir_const(array_ptr)?;
                let mut bytes = vec![0u8; 16];
                let mut relocs = Vec::new();
                ptr_cv.encode(
                    &self.sema.types,
                    array_ptr.ty,
                    0,
                    &mut bytes[..8],
                    &mut relocs,
                );
                bytes[8..16].copy_from_slice(&(*len).to_le_bytes());
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let ptr_cv = self.eval_hir_const(ptr)?;
                let ConstVal::Int(n) = self.eval_hir_const(len)? else {
                    return None;
                };
                let mut bytes = vec![0u8; 16];
                let mut relocs = Vec::new();
                ptr_cv.encode(&self.sema.types, ptr.ty, 0, &mut bytes[..8], &mut relocs);
                bytes[8..16].copy_from_slice(&(n as u64).to_le_bytes());
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let ptr_cv = self.eval_hir_const(expr)?;
                let mut bytes = vec![0u8; 16];
                let mut relocs = Vec::new();
                ptr_cv.encode(&self.sema.types, expr.ty, 0, &mut bytes[..8], &mut relocs);
                relocs.push(HirReloc::Vtable {
                    offset: 8,
                    target: *vtable,
                });
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::Transmute(inner) => {
                let iv = self.eval_hir_const(inner)?;
                let isz = self.sema.types.size_of(inner.ty) as usize;
                let osz = self.sema.types.size_of(e.ty) as usize;
                if isz != osz {
                    return None;
                }
                if osz == 0 {
                    return Some(ConstVal::Unit);
                }
                let mut bytes = vec![0u8; isz];
                let mut relocs = Vec::new();
                iv.encode(&self.sema.types, inner.ty, 0, &mut bytes, &mut relocs);
                Some(crate::rust::sema::const_eval::decode_const_val(
                    &self.sema.types,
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
                let ConstVal::Aggregate { relocs, .. } = self.eval_hir_const(inner)? else {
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
                let sz = self.sema.types.size_of(e.ty) as usize;
                if sz == 0 {
                    return Some(ConstVal::Unit);
                }
                if off + sz > target_bytes.len() {
                    return None;
                }
                Some(crate::rust::sema::const_eval::decode_const_val(
                    &self.sema.types,
                    e.ty,
                    off,
                    target_bytes,
                    sub_relocs,
                ))
            }
            HirExprKind::SizeOf(tid) => {
                if !self.sema.async_layouts_finalized && self.sema.type_contains_async_future(*tid)
                {
                    return None;
                }
                Some(ConstVal::Int(self.sema.types.size_of(*tid) as i128))
            }
            HirExprKind::AlignOf(tid) => {
                if !self.sema.async_layouts_finalized && self.sema.type_contains_async_future(*tid)
                {
                    return None;
                }
                Some(ConstVal::Int(self.sema.types.align_of(*tid) as i128))
            }
            HirExprKind::CallDirect { callee, args } => {
                if !self.sema.const_fns.contains_key(callee) {
                    return None;
                }
                let mut arg_vals = Vec::with_capacity(args.len());
                for a in args {
                    arg_vals.push((self.eval_hir_const(a)?, a.ty));
                }
                let prev_touched = self.sema.const_eval_touched_async;
                self.sema.const_eval_touched_async = false;
                let res = self
                    .sema
                    .eval_const_fn_with_vals(*callee, &arg_vals, e.span);
                let touched = self.sema.const_eval_touched_async;
                self.sema.const_eval_touched_async = prev_touched || touched;
                if touched && !self.sema.async_layouts_finalized {
                    return None;
                }
                res.ok().map(|(cv, _)| cv)
            }
            HirExprKind::UnionInit { field_idx, value } => {
                let TypeKind::Union(ut) = self.sema.types.get(e.ty).clone() else {
                    return None;
                };
                let cv = self.eval_hir_const(value)?;
                let fi = ut.fields.get(*field_idx)?;
                let mut bytes = vec![0u8; ut.size as usize];
                let mut relocs = Vec::new();
                let fsz = self.sema.types.size_of(fi.ty) as usize;
                if fsz <= bytes.len() {
                    cv.encode(&self.sema.types, fi.ty, 0, &mut bytes[..fsz], &mut relocs);
                }
                Some(ConstVal::Aggregate { bytes, relocs })
            }
            HirExprKind::Block { block, .. } => {
                if !block.stmts.is_empty() {
                    return None;
                }
                match &block.tail {
                    Some(t) => self.eval_hir_const(t),
                    None => Some(ConstVal::Unit),
                }
            }
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => match self.eval_hir_const(cond)? {
                ConstVal::Bool(true) => {
                    if !then_blk.stmts.is_empty() {
                        return None;
                    }
                    match &then_blk.tail {
                        Some(t) => self.eval_hir_const(t),
                        None => Some(ConstVal::Unit),
                    }
                }
                ConstVal::Bool(false) => match else_expr {
                    Some(ee) => self.eval_hir_const(ee),
                    None => Some(ConstVal::Unit),
                },
                _ => None,
            },
            HirExprKind::Binary { op, lhs, rhs } => {
                let lv = self.eval_hir_const(lhs)?;
                match (*op, &lv) {
                    (BinOpKind::LogAnd, ConstVal::Bool(false)) => {
                        return Some(ConstVal::Bool(false));
                    }
                    (BinOpKind::LogOr, ConstVal::Bool(true)) => return Some(ConstVal::Bool(true)),
                    _ => {}
                }
                let rv = self.eval_hir_const(rhs)?;
                match (lv, rv) {
                    (ConstVal::Int(a), ConstVal::Int(b)) => {
                        let signed = self.sema.types.is_signed_int(lhs.ty);
                        crate::rust::sema::const_eval::eval_int_binop(
                            *op,
                            a,
                            b,
                            signed,
                            &self.sema.types,
                            lhs.ty,
                            e.span,
                        )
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
                let iv = self.eval_hir_const(inner)?;
                if self.sema.types.is_int(e.ty) {
                    let raw = match iv {
                        ConstVal::Int(v) => v,
                        ConstVal::Bool(b) => i128::from(b),
                        ConstVal::Char(c) => i128::from(c),
                        ConstVal::Float(f) => f as i128,
                        _ => return None,
                    };
                    return Some(ConstVal::Int(crate::rust::sema::const_eval::mask_int(
                        &self.sema.types,
                        e.ty,
                        raw,
                    )));
                }
                if self.sema.types.is_float(e.ty) {
                    return match iv {
                        ConstVal::Int(v) => Some(ConstVal::Float(v as f64)),
                        ConstVal::Float(f) => Some(ConstVal::Float(f)),
                        _ => None,
                    };
                }
                if matches!(
                    self.sema.types.get(e.ty),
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
            } => match self.eval_hir_const(inner)? {
                ConstVal::Int(v) => Some(ConstVal::Int(crate::rust::sema::const_eval::mask_int(
                    &self.sema.types,
                    e.ty,
                    v.wrapping_neg(),
                ))),
                ConstVal::Float(f) => Some(ConstVal::Float(-f)),
                _ => None,
            },
            HirExprKind::Unary {
                op: UnaryOp::Not,
                expr: inner,
            } => {
                match self.eval_hir_const(inner)? {
                    ConstVal::Bool(b) => Some(ConstVal::Bool(!b)),
                    ConstVal::Int(v) => Some(ConstVal::Int(
                        crate::rust::sema::const_eval::mask_int(&self.sema.types, e.ty, !v),
                    )),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(super) fn call_vec_method_hir(
        &mut self,
        vec_ty: TypeId,
        method: &str,
        self_arg: HirExpr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
            self.sema.find_generic_impl_method(vec_ty, method)
        else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("missing `Vec::{method}`"),
            ));
        };
        let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
        let mut mono_args = Vec::with_capacity(impl_generics.len());
        for gp in &impl_generics {
            if let GenericParam::Type(__tp) = gp
                && let TypeGenericParam { name, .. } = __tp.as_ref()
                && let Some(&tid) = impl_subst.types.get(name)
            {
                mono_args.push(MonoArg::Type(tid));
            }
        }
        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::ImplMethod {
                impl_idx,
                method_name: String::from(method),
            },
            mono_args,
            imp_mod,
            imp_file,
            Some(vec_ty),
            &fdecl,
            &fattrs,
            impl_subst,
            span,
        )?;
        let ret = self.sema.fn_sigs[fid.0 as usize].ret;
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: vec![self_arg],
            },
            ty: ret,
            span,
        })
    }

    pub(super) fn emit_to_string_expr(
        &mut self,
        val: HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let Some(str_ty) = self.sema.core_string_ty() else {
            return Ok(None);
        };
        if self.sema.types.is_str_ref(val.ty) {
            let from_fid = if let Some(fid) = self.sema.get_inherent_method(str_ty, "from") {
                fid
            } else if let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) = self
                .sema
                .find_trait_impl_method_with_trait_args(str_ty, "from", None, &[TY_STR_REF])
            {
                self.instantiate_trait_method_direct(
                    imp_idx, imp_subst, &fdecl, &fattrs, fn_mod, fn_file, str_ty, "from", span,
                )?
            } else {
                return Err(RustError::new(Phase::Sema, span, "missing String::from"));
            };
            return Ok(Some(HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: from_fid,
                    args: vec![val],
                },
                ty: str_ty,
                span,
            }));
        }
        if self.sema.is_string_ty(val.ty) {
            let sref = self.make_string_str_expr(val, span);
            return self.emit_to_string_expr(sref, span);
        }
        // Generic `Display` / primitive formatting into a fresh `String` via `core::fmt::Write`!
        let new_fid = self
            .sema
            .get_inherent_method(str_ty, "new")
            .ok_or_else(|| RustError::new(Phase::Sema, span, "missing String::new"))?;
        let Some(cm) = self.sema.core_mod_id else {
            return Ok(None);
        };
        let core_fmt_mod = self.sema.modules[cm].submodules["fmt"];
        let display_tid = self.sema.modules[core_fmt_mod].traits["Display"];
        let formatter_ty = self.sema.modules[core_fmt_mod].types["Formatter"];
        let fmt_res_ty = self.sema.modules[core_fmt_mod].types["Result"];
        let Some((imp_idx, imp_subst, fdecl, fattrs, fn_mod, fn_file)) = self
            .sema
            .find_trait_impl_method(val.ty, "fmt", Some(display_tid))
        else {
            return Ok(None);
        };
        let fmt_fid = self.instantiate_trait_method_direct(
            imp_idx, imp_subst, &fdecl, &fattrs, fn_mod, fn_file, val.ty, "fmt", span,
        )?;
        let s_lid = self.alloc_local(String::from("__to_str"), str_ty, true, false, span);
        let f_lid = self.alloc_local(String::from("__to_str_f"), formatter_ty, true, false, span);
        let s_ref_ty = self.sema.types.intern_ref(true, str_ty);
        let f_ref_ty = self.sema.types.intern_ref(true, formatter_ty);
        let v_ref_ty = self.sema.types.intern_ref(false, val.ty);
        let mk_fmtr = self.emit_core_fmt_generic_call(
            core_fmt_mod,
            "__make_formatter",
            str_ty,
            vec![HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::AddrOfMut,
                    expr: Box::new(HirExpr {
                        kind: HirExprKind::Local(s_lid),
                        ty: str_ty,
                        span,
                    }),
                },
                ty: s_ref_ty,
                span,
            }],
            span,
        )?;
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: s_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: str_ty,
                                span,
                            }),
                            init: Some(Box::new(HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: new_fid,
                                    args: Vec::new(),
                                },
                                ty: str_ty,
                                span,
                            })),
                            span,
                        },
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: f_lid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: formatter_ty,
                                span,
                            }),
                            init: Some(Box::new(mk_fmtr)),
                            span,
                        },
                        HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: fmt_fid,
                                    args: vec![
                                        HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOf,
                                                expr: Box::new(val),
                                            },
                                            ty: v_ref_ty,
                                            span,
                                        },
                                        HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOfMut,
                                                expr: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(f_lid),
                                                    ty: formatter_ty,
                                                    span,
                                                }),
                                            },
                                            ty: f_ref_ty,
                                            span,
                                        },
                                    ],
                                },
                                ty: fmt_res_ty,
                                span,
                            },
                            span,
                        },
                    ],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(s_lid),
                        ty: str_ty,
                        span,
                    })),
                    ty: str_ty,
                    span,
                }),
            },
            ty: str_ty,
            span,
        }))
    }

    pub(super) fn try_emit_slice_to_vec(
        &mut self,
        recv: HirExpr,
        span: Span,
    ) -> Result<Option<HirExpr>, RustError> {
        let Some(vgid) = self.sema.core_vec_gid() else {
            return Ok(None);
        };
        let (sl_expr, elem) = match self.sema.types.get(recv.ty).clone() {
            TypeKind::Ref { inner, .. } => match self.sema.types.get(inner).clone() {
                TypeKind::Slice(e) => (recv, e),
                TypeKind::Array { elem: e, len } => {
                    let sl = self.sema.types.intern_slice(e);
                    let sref = self.sema.types.intern_ref(false, sl);
                    (
                        HirExpr {
                            kind: HirExprKind::ArrayToSlice {
                                array_ptr: Box::new(recv),
                                len,
                            },
                            ty: sref,
                            span,
                        },
                        e,
                    )
                }
                _ => return Ok(None),
            },
            TypeKind::Array { elem: e, len } => {
                let aref = self.sema.types.intern_ref(false, recv.ty);
                let sl = self.sema.types.intern_slice(e);
                let sref = self.sema.types.intern_ref(false, sl);
                let arr_ref = self.make_ref_expr(recv, false, aref, span);
                (
                    HirExpr {
                        kind: HirExprKind::ArrayToSlice {
                            array_ptr: Box::new(arr_ref),
                            len,
                        },
                        ty: sref,
                        span,
                    },
                    e,
                )
            }
            _ => return Ok(None),
        };
        let vec_ty =
            self.sema
                .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem)], span)?;
        let Some((impl_idx, impl_subst, new_decl, new_attrs, imp_mod, imp_file)) =
            self.sema.find_generic_impl_method(vec_ty, "new")
        else {
            return Ok(None);
        };
        let new_fid = self.sema.instantiate_mono_fn(
            MonoFnKey::ImplMethod {
                impl_idx,
                method_name: String::from("new"),
            },
            vec![MonoArg::Type(elem)],
            imp_mod,
            imp_file,
            Some(vec_ty),
            &new_decl,
            &new_attrs,
            impl_subst.clone(),
            span,
        )?;
        let Some((e_idx, e_subst, ext_decl, ext_attrs, e_mod, e_file)) = self
            .sema
            .find_generic_impl_method(vec_ty, "extend_from_slice")
        else {
            return Ok(None);
        };
        let ext_fid = self.sema.instantiate_mono_fn(
            MonoFnKey::ImplMethod {
                impl_idx: e_idx,
                method_name: String::from("extend_from_slice"),
            },
            vec![MonoArg::Type(elem)],
            e_mod,
            e_file,
            Some(vec_ty),
            &ext_decl,
            &ext_attrs,
            e_subst,
            span,
        )?;
        let vlid = self.alloc_local(String::from("__to_vec"), vec_ty, true, false, span);
        let vref_ty = self.sema.types.intern_ref(true, vec_ty);
        Ok(Some(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: Box::new(HirBlock {
                    stmts: vec![
                        HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Binding {
                                    local: vlid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: vec_ty,
                                span,
                            }),
                            init: Some(Box::new(HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: new_fid,
                                    args: Vec::new(),
                                },
                                ty: vec_ty,
                                span,
                            })),
                            span,
                        },
                        HirStmt::Expr {
                            expr: HirExpr {
                                kind: HirExprKind::CallDirect {
                                    callee: ext_fid,
                                    args: vec![
                                        HirExpr {
                                            kind: HirExprKind::Unary {
                                                op: UnaryOp::AddrOfMut,
                                                expr: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(vlid),
                                                    ty: vec_ty,
                                                    span,
                                                }),
                                            },
                                            ty: vref_ty,
                                            span,
                                        },
                                        sl_expr,
                                    ],
                                },
                                ty: TY_UNIT,
                                span,
                            },
                            span,
                        },
                    ],
                    tail: Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(vlid),
                        ty: vec_ty,
                        span,
                    })),
                    ty: vec_ty,
                    span,
                }),
            },
            ty: vec_ty,
            span,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn call_core_helper(
        &mut self,
        submod_name: &str,
        fn_name: &str,
        explicit_ty_args: &[GenericArg],
        first_arg: HirExpr,
        rest_args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let Some(core_mod) = self.sema.core_mod_id else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("built-in `core::{submod_name}::{fn_name}` is unavailable"),
            ));
        };
        let sub_mod = self.sema.modules[core_mod].submodules[submod_name];

        // Non-generic helper (e.g. `core::str::rsplit_once`).
        if let Some(&fid) = self.sema.modules[sub_mod].fns.get(fn_name) {
            let sig = self.sema.fn_sigs[fid.0 as usize].clone();
            if rest_args.len() + 1 != sig.params.len() {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "method `{fn_name}` expects {} argument(s), found {}",
                        sig.params.len() - 1,
                        rest_args.len()
                    ),
                ));
            }
            let mut hargs = Vec::with_capacity(sig.params.len());
            hargs.push(self.coerce_expr(first_arg, sig.params[0])?);
            for (a, &pt) in rest_args.iter().zip(sig.params[1..].iter()) {
                let ha = self.check_expr(a, Some(pt))?;
                hargs.push(self.coerce_expr(ha, pt)?);
            }
            return Ok(HirExpr {
                kind: HirExprKind::CallDirect {
                    callee: fid,
                    args: hargs,
                },
                ty: sig.ret,
                span,
            });
        }

        // Generic helper (e.g. `core::slice::first`, `iter`, `windows`, `str::parse`).
        let gfid = *self.sema.modules[sub_mod]
            .generic_fns
            .get(fn_name)
            .ok_or_else(|| {
                RustError::new(
                    Phase::Sema,
                    span,
                    format!("unknown core helper `core::{submod_name}::{fn_name}`"),
                )
            })?;
        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
        let param_tes: Vec<TypeExpr> = tpl
            .decl
            .params
            .iter()
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty.clone()),
                _ => None,
            })
            .collect();
        if rest_args.len() + 1 != param_tes.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "method `{fn_name}` expects {} argument(s), found {}",
                    param_tes.len() - 1,
                    rest_args.len()
                ),
            ));
        }
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        self.sema.unify_type_expr(
            &param_tes[0],
            first_arg.ty,
            &tpl.decl.generics,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
            None,
        );
        if !explicit_ty_args.is_empty() {
            let method_generics: Vec<_> = tpl
                .decl
                .generics
                .iter()
                .filter(|gp| match gp {
                    GenericParam::Type(__tp) => {
                        let TypeGenericParam { name, .. } = __tp.as_ref();
                        !inf_types.contains_key(name)
                    }
                    GenericParam::Const(__cp) => {
                        let ConstGenericParam { name, .. } = __cp.as_ref();
                        !inf_consts.contains_key(name)
                    }
                })
                .cloned()
                .collect();
            let target_generics = if explicit_ty_args.len() <= method_generics.len() {
                &method_generics[..]
            } else {
                &tpl.decl.generics[..]
            };
            self.bind_explicit_generic_args(
                target_generics,
                explicit_ty_args,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                span,
            )?;
        }
        if let Some(exp_ty) = expected
            && let Some(ret_te) = &tpl.decl.ret
        {
            self.sema.unify_type_expr(
                ret_te,
                exp_ty,
                &tpl.decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
        }

        let mut checked_rest: Vec<Option<HirExpr>> = vec![None; rest_args.len()];
        for pass_untyped in [false, true] {
            for (i, (a, pte)) in rest_args.iter().zip(param_tes[1..].iter()).enumerate() {
                if expr_is_closure_like(a) {
                    continue;
                }
                if is_untyped_num_lit(a) != pass_untyped {
                    continue;
                }
                let hint = self
                    .try_resolve_under(pte, tpl.mod_id, None, None, &inf_types, &inf_consts)
                    .or_else(|| {
                        self.infer_empty_vec_from_into_iter_bound(
                            a,
                            pte,
                            &tpl.decl.generics,
                            &tpl.decl.where_assoc_bounds,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    })
                    .or_else(|| {
                        self.infer_range_from_range_bounds_bound(
                            a,
                            pte,
                            &tpl.decl.generics,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                    });
                let csig = self.closure_hint_for_param(
                    pte,
                    &tpl.decl.generics,
                    tpl.mod_id,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                    tpl.decl.ret.as_ref().zip(expected),
                );
                let saved_csig = self.expected_closure_sig.take();
                self.expected_closure_sig = csig;
                let ha_res = self.check_generic_arg_expr(
                    a,
                    pte,
                    hint,
                    tpl.mod_id,
                    None,
                    None,
                    &inf_types,
                    &inf_consts,
                );
                self.expected_closure_sig = saved_csig;
                let ha = ha_res?;
                self.sema.unify_type_expr(
                    pte,
                    ha.ty,
                    &tpl.decl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                checked_rest[i] = Some(ha);
            }
        }
        for (i, (a, pte)) in rest_args.iter().zip(param_tes[1..].iter()).enumerate() {
            if !expr_is_closure_like(a) {
                continue;
            }
            let exp_hint =
                self.try_resolve_under(pte, tpl.mod_id, None, None, &inf_types, &inf_consts);
            let csig = self.closure_hint_for_param(
                pte,
                &tpl.decl.generics,
                tpl.mod_id,
                None,
                None,
                &inf_types,
                &inf_consts,
                tpl.decl.ret.as_ref().zip(expected),
            );
            let saved = self.expected_closure_sig.take();
            self.expected_closure_sig = csig;
            let ha_res = self.check_expr(a, exp_hint);
            self.expected_closure_sig = saved;
            let ha = ha_res?;
            self.sema.unify_type_expr(
                pte,
                ha.ty,
                &tpl.decl.generics,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                None,
            );
            checked_rest[i] = Some(ha);
        }

        let (subst, mono_args) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.decl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        )?;
        let fid = self.sema.instantiate_mono_fn(
            MonoFnKey::Free(gfid),
            mono_args,
            tpl.mod_id,
            tpl.file,
            None,
            &tpl.decl,
            &tpl.attrs,
            subst,
            span,
        )?;
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        let mut hargs = Vec::with_capacity(sig.params.len());
        hargs.push(self.coerce_expr(first_arg, sig.params[0])?);
        for (ha_opt, &pt) in checked_rest.into_iter().zip(sig.params[1..].iter()) {
            hargs.push(self.coerce_expr(ha_opt.unwrap(), pt)?);
        }
        Ok(HirExpr {
            kind: HirExprKind::CallDirect {
                callee: fid,
                args: hargs,
            },
            ty: sig.ret,
            span,
        })
    }
}
