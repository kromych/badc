//! Call-expression dispatch and concrete/generic tuple constructor checking.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::Sema;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    is_untyped_float_expr, is_untyped_int_expr, is_untyped_num_lit, is_var_path,
    type_expr_has_infer,
};

impl<'a> BodyChecker<'a> {
    pub(super) fn check_call_expr(
        &mut self,
        callee: &Expr,
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // Qualified path call: `<Self as Trait>::method(args)` or `<T>::method(args)`.
        if let ExprKind::QualifiedPath {
            self_ty: qself,
            trait_path,
            trait_args,
            item,
            ty_args,
        } = &callee.kind
        {
            let req_trait = trait_path
                .as_ref()
                .and_then(|tp| self.sema.resolve_trait_path(tp, self.mod_id));
            let mut resolved_trait_args = Vec::new();
            let mut trait_args_had_infer = false;
            for ga in trait_args {
                if let GenericArg::Type(te) = ga {
                    if type_expr_has_infer(te) {
                        trait_args_had_infer = true;
                        break;
                    }
                    if let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty) {
                        resolved_trait_args.push(t);
                    }
                }
            }
            let mut inferred_self_recv: Option<(HirExpr, Span)> = None;
            let is_slice_infer_qself = matches!(
                &qself.kind,
                TypeExprKind::Slice(inner) if matches!(inner.kind, TypeExprKind::Infer)
            );
            let concrete = if is_slice_infer_qself && !args.is_empty() {
                let h0 = self.check_expr(&args[0], None)?;
                let inner = self.sema.types.deref_inner(h0.ty).unwrap_or(h0.ty);
                let cty = match self.sema.types.get(inner).clone() {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                        self.sema.types.intern_slice(elem)
                    }
                    _ => inner,
                };
                inferred_self_recv = Some((h0, args[0].span));
                cty
            } else if matches!(qself.kind, TypeExprKind::Infer) {
                let trait_has_self_param = req_trait.is_some_and(|tid| {
                    self.sema.traits[tid.0 as usize].decl.items.iter().any(|ti| {
                        matches!(
                            ti,
                            TraitItem::Fn(decl)
                                if decl.name == *item
                                    && matches!(decl.params.first(), Some(FnParam::SelfParam { .. }))
                        )
                    })
                });
                if trait_has_self_param && !args.is_empty() {
                    let h0 = self.check_expr(&args[0], None)?;
                    let cty = if self
                        .sema
                        .find_trait_impl_method_with_trait_args(
                            h0.ty,
                            item,
                            req_trait,
                            &resolved_trait_args,
                        )
                        .is_some()
                    {
                        h0.ty
                    } else if let Some(inner) = self.sema.types.deref_inner(h0.ty)
                        && self
                            .sema
                            .find_trait_impl_method_with_trait_args(
                                inner,
                                item,
                                req_trait,
                                &resolved_trait_args,
                            )
                            .is_some()
                    {
                        inner
                    } else {
                        h0.ty
                    };
                    inferred_self_recv = Some((h0, args[0].span));
                    cty
                } else if let Some(exp) = expected {
                    exp
                } else {
                    self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
                }
            } else {
                self.sema.resolve_type(qself, self.mod_id, self.self_ty)?
            };
            if trait_args_had_infer && let Some(tid) = req_trait {
                let tdecl = self.sema.traits[tid.0 as usize].decl.clone();
                let tmod = self.sema.traits[tid.0 as usize].mod_id;
                if let Some(tm) = tdecl.items.iter().find_map(|ti| match ti {
                    TraitItem::Fn(f) if f.name == *item => Some(f.clone()),
                    _ => None,
                }) {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    let mut gens = tdecl.generics.clone();
                    gens.extend(tm.generics.iter().cloned());
                    for (p, a) in tm.params.iter().zip(args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && let Some(aty) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte,
                                aty,
                                &gens,
                                &mut inf_t,
                                &mut inf_c,
                                tmod,
                                Some(concrete),
                            );
                        }
                    }
                    resolved_trait_args.clear();
                    for (gp, ga) in tdecl.generics.iter().zip(trait_args.iter()) {
                        let GenericArg::Type(te) = ga else {
                            continue;
                        };
                        if !type_expr_has_infer(te)
                            && let Ok(t) = self.sema.resolve_type(te, self.mod_id, self.self_ty)
                        {
                            resolved_trait_args.push(t);
                        } else if let GenericParam::Type { name: gname, .. } = gp
                            && let Some(&raw_t) = inf_t.get(gname)
                        {
                            let adapted = if matches!(
                                &te.kind,
                                TypeExprKind::Slice(inner) if matches!(inner.kind, TypeExprKind::Infer)
                            ) {
                                match self.sema.types.get(raw_t).clone() {
                                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                                        self.sema.types.intern_slice(elem)
                                    }
                                    _ => raw_t,
                                }
                            } else {
                                raw_t
                            };
                            resolved_trait_args.push(adapted);
                        }
                    }
                }
            }
            if let Some(tid) = req_trait {
                let t_gens = self.sema.traits[tid.0 as usize].decl.generics.clone();
                let t_mod = self.sema.traits[tid.0 as usize].mod_id;
                for gp in t_gens.iter().skip(resolved_trait_args.len()) {
                    if let GenericParam::Type {
                        default: Some(def_te),
                        ..
                    } = gp
                        && let Ok(def_ty) = self.sema.resolve_type(def_te, t_mod, Some(concrete))
                    {
                        resolved_trait_args.push(def_ty);
                    }
                }
            }
            let call_args = if inferred_self_recv.is_some() {
                &args[1..]
            } else {
                args
            };
            if req_trait.is_none() {
                if ty_args.is_empty()
                    && args.len() == 1
                    && item == "from_bits"
                    && (concrete == TY_F32 || concrete == TY_F64)
                {
                    let int_ty = if concrete == TY_F32 { TY_U32 } else { TY_U64 };
                    let ha = self.check_expr(&args[0], Some(int_ty))?;
                    let ha = self.coerce_expr(ha, int_ty)?;
                    return Ok(HirExpr {
                        kind: HirExprKind::BuiltinFloat {
                            op: BuiltinFloatOp::FromBits,
                            lhs: Box::new(ha),
                            rhs: None,
                        },
                        ty: concrete,
                        span,
                    });
                }
                if (ty_args.is_empty() || item == "to_int_unchecked")
                    && !args.is_empty()
                    && (self.sema.types.is_int(concrete) || self.sema.types.is_float(concrete))
                    && let Ok(hrecv) = self.check_expr(&args[0], Some(concrete))
                    && let Ok(hrecv) = self.coerce_expr(hrecv, concrete)
                    && let Some(res) = self.try_builtin_primitive_method(
                        &hrecv,
                        item,
                        ty_args,
                        &args[1..],
                        expected,
                        span,
                    )?
                {
                    return Ok(res);
                }
                if ty_args.is_empty()
                    && let Some(&fid) = self.sema.inherent_methods.get(&(concrete, item.clone()))
                {
                    return self.call_concrete_fn(fid, args, span);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                    self.sema.find_generic_impl_method(concrete, item)
                {
                    let impl_generics = self.sema.generic_impls[impl_idx].block.generics.clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::ImplMethod {
                            impl_idx,
                            method_name: item.clone(),
                        },
                        imp_mod,
                        imp_file,
                        Some(concrete),
                        &impl_generics,
                        Some(&impl_subst),
                        &fdecl,
                        &fattrs,
                        ty_args,
                        None,
                        args,
                        expected,
                        span,
                    );
                }
            }
            if matches!(self.sema.types.get(concrete), TypeKind::DynTrait(_))
                && req_trait.is_some()
                && !args.is_empty()
            {
                let h0 = if let Some((h, _)) = inferred_self_recv.clone() {
                    h
                } else {
                    self.check_expr(&args[0], None)?
                };
                if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0)
                    && let Some(res) = self.try_emit_dyn_method_call(
                        dyn_recv,
                        dyn_ty,
                        req_trait,
                        item,
                        &args[1..],
                        span,
                    )?
                {
                    return Ok(res);
                }
            }
            let mut found_qtrait = None;
            if resolved_trait_args.is_empty() && !call_args.is_empty() {
                let mut arg_tys = Vec::with_capacity(call_args.len());
                let mut all_ok = true;
                for a in call_args {
                    if let Some(at) = self.quick_infer_expr_ty(a) {
                        arg_tys.push(at);
                    } else if let Ok(ha) = self.check_expr(a, None) {
                        arg_tys.push(ha.ty);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    found_qtrait = self
                        .sema
                        .find_trait_impl_method_with_trait_args(concrete, item, req_trait, &arg_tys)
                        .or_else(|| {
                            self.find_assoc_trait_method_by_args(
                                concrete, item, &arg_tys, req_trait,
                            )
                        });
                }
            }
            if found_qtrait.is_none() {
                found_qtrait = self.sema.find_trait_impl_method_with_trait_args(
                    concrete,
                    item,
                    req_trait,
                    &resolved_trait_args,
                );
            }
            if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) = found_qtrait {
                let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                return self.call_generic_fn_or_method(
                    MonoFnKey::TraitMethod {
                        impl_idx,
                        method_name: item.clone(),
                    },
                    fn_mod,
                    fn_file,
                    Some(concrete),
                    &impl_generics,
                    Some(&impl_subst),
                    &fdecl,
                    &fattrs,
                    ty_args,
                    inferred_self_recv,
                    call_args,
                    expected,
                    span,
                );
            }
            // Fallback for `<T as Clone>::clone(&x)` on closures, fn pointers, Copy types, or
            // structural-clone values without an explicit `impl Clone`.
            if item == "clone"
                && ty_args.is_empty()
                && (req_trait.is_none() || req_trait == self.sema.core_trait_id("clone", "Clone"))
            {
                let harg = if let Some((h0, _)) = inferred_self_recv {
                    Some(h0)
                } else if call_args.len() == 1 {
                    let ref_ty = self.sema.types.intern_ref(false, concrete);
                    Some(self.check_expr(&call_args[0], Some(ref_ty))?)
                } else {
                    None
                };
                if let Some(harg) = harg {
                    let derefed = if self.sema.types.deref_inner(harg.ty) == Some(concrete) {
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(harg.clone()),
                            },
                            ty: concrete,
                            span,
                        }
                    } else if harg.ty == concrete {
                        harg.clone()
                    } else {
                        let ref_ty = self.sema.types.intern_ref(false, concrete);
                        let coerced = self.coerce_expr(harg.clone(), ref_ty)?;
                        HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(coerced),
                            },
                            ty: concrete,
                            span,
                        }
                    };
                    if !self.sema.type_needs_drop(concrete) {
                        return Ok(self.materialize_copy_clone(derefed, span));
                    }
                    return self.emit_structural_clone(harg, derefed, span);
                }
            }
            let targs_desc = if resolved_trait_args.is_empty() {
                String::new()
            } else {
                let ts: Vec<String> = resolved_trait_args
                    .iter()
                    .map(|&t| self.sema.types.type_name(t))
                    .collect();
                alloc::format!("<{}>", ts.join(", "))
            };
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "no method `{item}{targs_desc}` found for `{}`",
                    self.sema.types.type_name(concrete)
                ),
            ));
        }

        if let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        {
            // Builtin `f32::from_bits(x)` / `f64::from_bits(x)` / `Self::from_bits(x)`.
            if segs.len() == 2
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && args.len() == 1
                && segs[1] == "from_bits"
                && let Some((int_ty, flt_ty)) = match segs[0].as_str() {
                    "f32" => Some((TY_U32, TY_F32)),
                    "f64" => Some((TY_U64, TY_F64)),
                    "Self" => match self.self_ty {
                        Some(TY_F32) => Some((TY_U32, TY_F32)),
                        Some(TY_F64) => Some((TY_U64, TY_F64)),
                        _ => None,
                    },
                    _ => None,
                }
            {
                let ha = self.check_expr(&args[0], Some(int_ty))?;
                let ha = self.coerce_expr(ha, int_ty)?;
                return Ok(HirExpr {
                    kind: HirExprKind::BuiltinFloat {
                        op: BuiltinFloatOp::FromBits,
                        lhs: Box::new(ha),
                        rhs: None,
                    },
                    ty: flt_ty,
                    span,
                });
            }

            // Builtin `size_of::<T>()` / `align_of::<T>()` / `needs_drop::<T>()` /
            // `zeroed::<T>()` / `null::<T>()` / `null_mut::<T>()` / `size_of_val(&x)` /
            // `align_of_val(&x)` / `transmute` / `transmute_copy`.
            if let Some(last) = segs.last()
                && parent_ty_args.is_empty()
            {
                let is_any_path = segs.len() == 1
                    || segs
                        .iter()
                        .rev()
                        .skip(1)
                        .any(|s| s == "any" || s == "intrinsics");
                if is_any_path && last == "type_name" && ty_args.len() == 1 && args.is_empty() {
                    let tid = self.sema.eval_generic_type_arg(
                        &ty_args[0],
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    let str_ref = self.sema.types.intern_ref(false, TY_STR);
                    return Ok(HirExpr {
                        kind: HirExprKind::StrLit(self.sema.types.type_name(tid)),
                        ty: str_ref,
                        span,
                    });
                }
                if is_any_path && last == "type_name_of_val" && args.len() == 1 {
                    let ha = self.check_expr(&args[0], None)?;
                    let inner = self.sema.types.deref_inner(ha.ty).unwrap_or(ha.ty);
                    let str_ref = self.sema.types.intern_ref(false, TY_STR);
                    let name = self.sema.types.type_name(inner);
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts: vec![HirStmt::Expr { expr: ha, span }],
                                tail: Some(Box::new(HirExpr {
                                    kind: HirExprKind::StrLit(name),
                                    ty: str_ref,
                                    span,
                                })),
                                ty: str_ref,
                                span,
                            },
                        },
                        ty: str_ref,
                        span,
                    });
                }
                if segs.len() >= 2
                    && segs[segs.len() - 2] == "TypeId"
                    && last == "of"
                    && ty_args.len() == 1
                    && args.is_empty()
                    && let Some(type_id_ty) = self.sema.resolve_type_path(
                        &[
                            String::new(),
                            String::from("core"),
                            String::from("any"),
                            String::from("TypeId"),
                        ],
                        self.mod_id,
                        None,
                    )
                {
                    let tid = self.sema.eval_generic_type_arg(
                        &ty_args[0],
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    return Ok(HirExpr {
                        kind: HirExprKind::StructInit {
                            fields: vec![(
                                0,
                                HirExpr {
                                    kind: HirExprKind::IntLit(i128::from(tid.0)),
                                    ty: TY_U64,
                                    span,
                                },
                            )],
                        },
                        ty: type_id_ty,
                        span,
                    });
                }
                let is_core_mem_or_ptr_path = segs.len() == 1
                    || segs
                        .iter()
                        .rev()
                        .skip(1)
                        .any(|s| s == "mem" || s == "ptr" || s == "intrinsics" || s == "slice");
                if is_core_mem_or_ptr_path
                    && (last == "from_raw_parts" || last == "from_raw_parts_mut")
                    && args.len() == 2
                {
                    let mutable = last == "from_raw_parts_mut";
                    let exp_ptr = if ty_args.len() == 1 {
                        self.sema
                            .eval_generic_type_arg(&ty_args[0], self.mod_id, self.self_ty, span)
                            .ok()
                            .map(|el| self.sema.types.intern_ptr(mutable, el))
                    } else {
                        expected.and_then(|e| {
                            let sl = self.sema.types.deref_inner(e)?;
                            if let TypeKind::Slice(el) = self.sema.types.get(sl) {
                                Some(self.sema.types.intern_ptr(mutable, *el))
                            } else {
                                None
                            }
                        })
                    };
                    let hp = self.check_expr(&args[0], exp_ptr)?;
                    let hl = self.check_expr(&args[1], Some(TY_USIZE))?;
                    let hl = self.coerce_expr(hl, TY_USIZE)?;
                    let elem_ty = if ty_args.len() == 1 {
                        self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?
                    } else if let Some(inner) = self.sema.types.deref_inner(hp.ty) {
                        inner
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "from_raw_parts requires a pointer first argument",
                        ));
                    };
                    let sl_ty = self.sema.types.intern_slice(elem_ty);
                    let ref_ty = self.sema.types.intern_ref(mutable, sl_ty);
                    return Ok(HirExpr {
                        kind: HirExprKind::MakeSlice {
                            ptr: Box::new(hp),
                            len: Box::new(hl),
                        },
                        ty: ref_ty,
                        span,
                    });
                }
                if is_core_mem_or_ptr_path && last == "drop_in_place" && args.len() == 1 {
                    let arg0 = self.check_expr(&args[0], None)?;
                    let elem_ty = if ty_args.len() == 1 {
                        self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?
                    } else if let Some(inner) = self.sema.types.deref_inner(arg0.ty) {
                        inner
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "drop_in_place requires a pointer argument",
                        ));
                    };
                    if let Some(dfid) = self.sema.get_or_create_drop_glue(elem_ty, span)? {
                        let ptr_ty = self.sema.types.intern_ptr(true, elem_ty);
                        let pexpr = if arg0.ty == ptr_ty {
                            arg0
                        } else {
                            HirExpr {
                                kind: HirExprKind::Cast {
                                    expr: Box::new(arg0),
                                },
                                ty: ptr_ty,
                                span,
                            }
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::CallDirect {
                                callee: dfid,
                                args: vec![pexpr],
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts: vec![HirStmt::Expr { expr: arg0, span }],
                                tail: None,
                                ty: TY_UNIT,
                                span,
                            },
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
                if last == "spin_loop"
                    && args.is_empty()
                    && ty_args.is_empty()
                    && let Some(core_mod) = self.sema.core_mod_id
                    && let Some(&hint_mod) = self.sema.modules[core_mod].submodules.get("hint")
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                    && self.sema.modules[hint_mod].fns.get("spin_loop") == Some(&fid)
                {
                    return Ok(HirExpr {
                        kind: HirExprKind::AtomicOp {
                            op: HirAtomicOp::CpuRelax,
                            order: HirMemOrder::Relaxed,
                            ptr: None,
                            val: None,
                            val2: None,
                            elem_ty: TY_UNIT,
                        },
                        ty: TY_UNIT,
                        span,
                    });
                }
                if last.starts_with("__atomic_")
                    && let Some((aop, aord)) = parse_atomic_intrinsic(last)
                {
                    match aop {
                        HirAtomicOp::Fence | HirAtomicOp::CompilerFence if args.is_empty() => {
                            return Ok(HirExpr {
                                kind: HirExprKind::AtomicOp {
                                    op: aop,
                                    order: aord,
                                    ptr: None,
                                    val: None,
                                    val2: None,
                                    elem_ty: TY_UNIT,
                                },
                                ty: TY_UNIT,
                                span,
                            });
                        }
                        HirAtomicOp::Load if args.len() == 1 => {
                            let ph = self.check_expr(&args[0], None)?;
                            if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                                return Ok(HirExpr {
                                    kind: HirExprKind::AtomicOp {
                                        op: aop,
                                        order: aord,
                                        ptr: Some(Box::new(ph)),
                                        val: None,
                                        val2: None,
                                        elem_ty: inner,
                                    },
                                    ty: inner,
                                    span,
                                });
                            }
                        }
                        HirAtomicOp::Store
                        | HirAtomicOp::Xchg
                        | HirAtomicOp::Add
                        | HirAtomicOp::Sub
                        | HirAtomicOp::And
                        | HirAtomicOp::Or
                        | HirAtomicOp::Xor
                            if args.len() == 2 =>
                        {
                            let ph = self.check_expr(&args[0], None)?;
                            if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                                let vh = self.check_expr(&args[1], Some(inner))?;
                                let vh = self.coerce_expr(vh, inner)?;
                                let rty = if aop == HirAtomicOp::Store {
                                    TY_UNIT
                                } else {
                                    inner
                                };
                                return Ok(HirExpr {
                                    kind: HirExprKind::AtomicOp {
                                        op: aop,
                                        order: aord,
                                        ptr: Some(Box::new(ph)),
                                        val: Some(Box::new(vh)),
                                        val2: None,
                                        elem_ty: inner,
                                    },
                                    ty: rty,
                                    span,
                                });
                            }
                        }
                        HirAtomicOp::Cas if args.len() == 3 => {
                            let ph = self.check_expr(&args[0], None)?;
                            if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(ph.ty) {
                                let v1 = self.check_expr(&args[1], Some(inner))?;
                                let v1 = self.coerce_expr(v1, inner)?;
                                let v2 = self.check_expr(&args[2], Some(inner))?;
                                let v2 = self.coerce_expr(v2, inner)?;
                                return Ok(HirExpr {
                                    kind: HirExprKind::AtomicOp {
                                        op: aop,
                                        order: aord,
                                        ptr: Some(Box::new(ph)),
                                        val: Some(Box::new(v1)),
                                        val2: Some(Box::new(v2)),
                                        elem_ty: inner,
                                    },
                                    ty: inner,
                                    span,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                if (last == "write" || last == "write_unaligned" || last == "write_volatile")
                    && args.len() == 2
                    && ty_args.len() <= 1
                    && let Some(core_mod) = self.sema.core_mod_id
                    && let Some(&ptr_mod) = self.sema.modules[core_mod].submodules.get("ptr")
                    && let Some(gid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    && self.sema.generic_fns[gid.0 as usize].mod_id == ptr_mod
                {
                    let unaligned = last == "write_unaligned";
                    let dst_needs_expected = ty_args.is_empty()
                        && (matches!(
                            &args[0].kind,
                            ExprKind::Cast { ty, .. } if type_expr_has_infer(ty)
                        ) || matches!(
                            &args[0].kind,
                            ExprKind::MethodCall {
                                method,
                                ty_args: mta,
                                ..
                            } if method == "cast" && mta.is_empty()
                        ));
                    if dst_needs_expected {
                        let val_hir = self.check_expr(&args[1], None)?;
                        let elem_ty = val_hir.ty;
                        let exp_ptr = self.sema.types.intern_ptr(true, elem_ty);
                        let dst_hir = self.check_expr(&args[0], Some(exp_ptr))?;
                        let dst_hir = self.coerce_expr(dst_hir, exp_ptr)?;
                        return Ok(HirExpr {
                            kind: HirExprKind::PtrWrite {
                                dst: Box::new(dst_hir),
                                val: Box::new(val_hir),
                                unaligned,
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                    let exp_dst = if ty_args.len() == 1 {
                        let elem = self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?;
                        Some((elem, self.sema.types.intern_ptr(true, elem)))
                    } else {
                        None
                    };
                    let dst_hir = self.check_expr(&args[0], exp_dst.map(|(_, p)| p))?;
                    let dst_hir = if let Some((_, p)) = exp_dst {
                        self.coerce_expr(dst_hir, p)?
                    } else {
                        dst_hir
                    };
                    let elem_ty = if let Some((el, _)) = exp_dst {
                        Some(el)
                    } else if let TypeKind::Ptr { inner, .. } = *self.sema.types.get(dst_hir.ty) {
                        Some(inner)
                    } else {
                        None
                    };
                    if let Some(el) = elem_ty {
                        let val_hir = self.check_expr(&args[1], Some(el))?;
                        let val_hir = self.coerce_expr(val_hir, el)?;
                        return Ok(HirExpr {
                            kind: HirExprKind::PtrWrite {
                                dst: Box::new(dst_hir),
                                val: Box::new(val_hir),
                                unaligned,
                            },
                            ty: TY_UNIT,
                            span,
                        });
                    }
                }
                if is_core_mem_or_ptr_path
                    && (last == "size_of"
                        || last == "align_of"
                        || last == "needs_drop"
                        || last == "__is_bitwise_clone")
                    && ty_args.len() == 1
                    && args.is_empty()
                {
                    let tid = self.sema.eval_generic_type_arg(
                        &ty_args[0],
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    if last == "needs_drop" {
                        return Ok(HirExpr {
                            kind: HirExprKind::BoolLit(self.sema.type_needs_drop(tid)),
                            ty: TY_BOOL,
                            span,
                        });
                    }
                    if last == "__is_bitwise_clone" {
                        return Ok(HirExpr {
                            kind: HirExprKind::BoolLit(self.sema.type_is_bitwise_clone(tid)),
                            ty: TY_BOOL,
                            span,
                        });
                    }
                    let val = if last == "size_of" {
                        self.sema.types.size_of(tid)
                    } else {
                        self.sema.types.align_of(tid)
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::IntLit(val as i128),
                        ty: TY_USIZE,
                        span,
                    });
                }
                if is_core_mem_or_ptr_path
                    && (last == "size_of_val" || last == "align_of_val")
                    && args.len() == 1
                {
                    let ha = self.check_expr(&args[0], None)?;
                    let inner = self.sema.types.deref_inner(ha.ty).unwrap_or(ha.ty);
                    if matches!(self.sema.types.get(inner), TypeKind::DynTrait(_)) {
                        let vt_ptr = HirExpr {
                            kind: HirExprKind::SliceLen(Box::new(ha)),
                            ty: TY_USIZE,
                            span,
                        };
                        let field_off = if last == "size_of_val" { 8i128 } else { 16i128 };
                        let addr_usize = HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Add,
                                lhs: Box::new(vt_ptr),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(field_off),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_USIZE,
                            span,
                        };
                        let ptr_usize_ty = self.sema.types.intern_ptr(false, TY_USIZE);
                        let ptr_e = HirExpr {
                            kind: HirExprKind::Cast {
                                expr: Box::new(addr_usize),
                            },
                            ty: ptr_usize_ty,
                            span,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Unary {
                                op: UnaryOp::Deref,
                                expr: Box::new(ptr_e),
                            },
                            ty: TY_USIZE,
                            span,
                        });
                    }
                    if last == "size_of_val"
                        && let Some(elem) = self.sema.types.fat_ptr_elem(ha.ty)
                    {
                        let esz = self.sema.types.size_of(elem) as i128;
                        let len_e = HirExpr {
                            kind: HirExprKind::SliceLen(Box::new(ha)),
                            ty: TY_USIZE,
                            span,
                        };
                        return Ok(HirExpr {
                            kind: HirExprKind::Binary {
                                op: BinOpKind::Mul,
                                lhs: Box::new(len_e),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::IntLit(esz),
                                    ty: TY_USIZE,
                                    span,
                                }),
                            },
                            ty: TY_USIZE,
                            span,
                        });
                    }
                    let target_t = if let Some(elem) = self.sema.types.fat_ptr_elem(ha.ty) {
                        elem
                    } else {
                        inner
                    };
                    let val = if last == "size_of_val" {
                        self.sema.types.size_of(target_t)
                    } else {
                        self.sema.types.align_of(target_t)
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::IntLit(val as i128),
                        ty: TY_USIZE,
                        span,
                    });
                }
                if is_core_mem_or_ptr_path && last == "discriminant" && args.len() == 1 {
                    let arg0 = self.check_expr(&args[0], None)?;
                    let inner_ty = self.sema.types.deref_inner(arg0.ty).unwrap_or(arg0.ty);
                    let disc_gid = self
                        .sema
                        .resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("mem"),
                                String::from("Discriminant"),
                            ],
                            self.mod_id,
                        )
                        .ok_or_else(|| {
                            RustError::new(Phase::Sema, span, "missing `core::mem::Discriminant`")
                        })?;
                    let disc_ty = self.sema.instantiate_generic_type_mono(
                        disc_gid,
                        vec![MonoArg::Type(inner_ty)],
                        span,
                    )?;
                    let tag_u64 = match self.sema.types.get(inner_ty).clone() {
                        TypeKind::Enum(et) => {
                            if let Some((some_idx, none_idx)) = et.null_ptr_niche {
                                let ptr_ty = self.sema.types.intern_ptr(false, TY_U64);
                                let cast_ptr = HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(arg0),
                                    },
                                    ty: ptr_ty,
                                    span,
                                };
                                let loaded = HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: Box::new(cast_ptr),
                                    },
                                    ty: TY_U64,
                                    span,
                                };
                                let is_zero = HirExpr {
                                    kind: HirExprKind::Binary {
                                        op: BinOpKind::Eq,
                                        lhs: Box::new(loaded),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::IntLit(0),
                                            ty: TY_U64,
                                            span,
                                        }),
                                    },
                                    ty: TY_BOOL,
                                    span,
                                };
                                HirExpr {
                                    kind: HirExprKind::If {
                                        cond: Box::new(is_zero),
                                        then_blk: HirBlock {
                                            stmts: Vec::new(),
                                            tail: Some(Box::new(HirExpr {
                                                kind: HirExprKind::IntLit(
                                                    et.variants[none_idx].discriminant,
                                                ),
                                                ty: TY_U64,
                                                span,
                                            })),
                                            ty: TY_U64,
                                            span,
                                        },
                                        else_expr: Some(Box::new(HirExpr {
                                            kind: HirExprKind::IntLit(
                                                et.variants[some_idx].discriminant,
                                            ),
                                            ty: TY_U64,
                                            span,
                                        })),
                                    },
                                    ty: TY_U64,
                                    span,
                                }
                            } else {
                                let tag_ty = et.tag_ty;
                                let ptr_ty = self.sema.types.intern_ptr(false, tag_ty);
                                let cast_ptr = HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(arg0),
                                    },
                                    ty: ptr_ty,
                                    span,
                                };
                                let loaded_tag = HirExpr {
                                    kind: HirExprKind::Unary {
                                        op: UnaryOp::Deref,
                                        expr: Box::new(cast_ptr),
                                    },
                                    ty: tag_ty,
                                    span,
                                };
                                HirExpr {
                                    kind: HirExprKind::Cast {
                                        expr: Box::new(loaded_tag),
                                    },
                                    ty: TY_U64,
                                    span,
                                }
                            }
                        }
                        _ => HirExpr {
                            kind: HirExprKind::Block {
                                label_id: None,
                                block: HirBlock {
                                    stmts: vec![HirStmt::Expr { expr: arg0, span }],
                                    tail: Some(Box::new(HirExpr {
                                        kind: HirExprKind::IntLit(0),
                                        ty: TY_U64,
                                        span,
                                    })),
                                    ty: TY_U64,
                                    span,
                                },
                            },
                            ty: TY_U64,
                            span,
                        },
                    };
                    let pd_ty = match self.sema.types.get(disc_ty) {
                        TypeKind::Struct(st) if st.fields.len() >= 2 => st.fields[1].ty,
                        _ => TY_UNIT,
                    };
                    return Ok(HirExpr {
                        kind: HirExprKind::StructInit {
                            fields: vec![
                                (0, tag_u64),
                                (
                                    1,
                                    HirExpr {
                                        kind: HirExprKind::StructInit { fields: Vec::new() },
                                        ty: pd_ty,
                                        span,
                                    },
                                ),
                            ],
                        },
                        ty: disc_ty,
                        span,
                    });
                }
                if is_core_mem_or_ptr_path && last == "zeroed" && args.is_empty() {
                    let tid = if ty_args.len() == 1 {
                        Some(self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?)
                    } else {
                        expected
                    };
                    if let Some(tid) = tid {
                        let sz = self.sema.types.size_of(tid) as usize;
                        let al = self.sema.types.align_of(tid).max(1) as usize;
                        let kind = if sz == 0 {
                            HirExprKind::Unit
                        } else if self.sema.types.is_int(tid)
                            || matches!(
                                self.sema.types.get(tid),
                                TypeKind::Ptr { .. } | TypeKind::Ref { .. } | TypeKind::FnPtr(_)
                            ) && !self.sema.types.is_fat_ptr(tid)
                        {
                            HirExprKind::IntLit(0)
                        } else if tid == TY_BOOL {
                            HirExprKind::BoolLit(false)
                        } else if tid == TY_CHAR {
                            HirExprKind::CharLit(0)
                        } else if self.sema.types.is_float(tid) {
                            HirExprKind::FloatLit(0.0)
                        } else {
                            HirExprKind::ConstBytes {
                                bytes: vec![0u8; sz],
                                align: al,
                                relocs: Vec::new(),
                            }
                        };
                        return Ok(HirExpr {
                            kind,
                            ty: tid,
                            span,
                        });
                    }
                }
                if is_core_mem_or_ptr_path
                    && (last == "null" || last == "null_mut")
                    && args.is_empty()
                {
                    let inner = if ty_args.len() == 1 {
                        Some(self.sema.eval_generic_type_arg(
                            &ty_args[0],
                            self.mod_id,
                            self.self_ty,
                            span,
                        )?)
                    } else {
                        expected.and_then(|e| self.sema.types.deref_inner(e))
                    };
                    if let Some(inner) = inner {
                        let pty = self.sema.types.intern_ptr(last == "null_mut", inner);
                        return Ok(HirExpr {
                            kind: HirExprKind::IntLit(0),
                            ty: pty,
                            span,
                        });
                    }
                }
                if is_core_mem_or_ptr_path && last == "transmute" && args.len() == 1 {
                    let (src_hint, dst_ty) = match ty_args.len() {
                        2 => {
                            let s = if matches!(
                                &ty_args[0],
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                })
                            ) {
                                None
                            } else {
                                Some(self.sema.eval_generic_type_arg(
                                    &ty_args[0],
                                    self.mod_id,
                                    self.self_ty,
                                    span,
                                )?)
                            };
                            let d = if matches!(
                                &ty_args[1],
                                GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Infer,
                                    ..
                                })
                            ) {
                                expected
                            } else {
                                Some(self.sema.eval_generic_type_arg(
                                    &ty_args[1],
                                    self.mod_id,
                                    self.self_ty,
                                    span,
                                )?)
                            };
                            (s, d)
                        }
                        0 => (None, expected),
                        _ => (None, None),
                    };
                    if let Some(dst) = dst_ty {
                        let ha = self.check_expr(&args[0], src_hint)?;
                        let ha = if let Some(s) = src_hint {
                            self.coerce_expr(ha, s)?
                        } else {
                            ha
                        };
                        if ha.ty == dst {
                            return Ok(ha);
                        }
                        return Ok(HirExpr {
                            kind: HirExprKind::Transmute(Box::new(ha)),
                            ty: dst,
                            span,
                        });
                    }
                }
            }

            // Concrete tuple enum variant constructor: `Shape::Circle(r)` or `Some(x)`.
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some((enum_ty, v_idx)) =
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
            {
                return self.check_tuple_enum_variant_init(enum_ty, v_idx, args, span);
            }

            // Generic tuple enum variant constructor: `Option::<i32>::Some(42)`, `Option::Some(42)`, `Some(42)`.
            if let Some((gid, v_idx)) = self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
            {
                let explicit = if !parent_ty_args.is_empty() {
                    parent_ty_args.as_slice()
                } else {
                    ty_args.as_slice()
                };
                return self
                    .check_generic_tuple_enum_init(gid, v_idx, explicit, args, expected, span);
            }

            // Concrete tuple struct constructor: `Pair(1, 2)`.
            if parent_ty_args.is_empty()
                && ty_args.is_empty()
                && let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                && matches!(self.sema.types.get(st_ty), TypeKind::Struct(s) if s.is_tuple)
            {
                return self.check_tuple_struct_init(st_ty, args, span);
            }

            // Generic tuple struct constructor: `Wrapper::<i32>(42)` or `Wrapper(42)`.
            if parent_ty_args.is_empty()
                && let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                && matches!(
                    self.sema.generic_types[gid.0 as usize].kind,
                    GenericTypeKind::Struct(StructDecl {
                        kind: StructKind::Tuple(_),
                        ..
                    })
                )
            {
                return self.check_generic_tuple_struct_init(gid, ty_args, args, expected, span);
            }

            // Direct call to defined function / associated fn (unless shadowed by a local/captured var).
            let shadowed_local = segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && self.has_capturable_var(&segs[0]);
            if !shadowed_local {
                // Associated function on a turbofished generic type: `Pair::<i32, f64>::new(1, 2.0)`.
                if segs.len() >= 2
                    && !parent_ty_args.is_empty()
                    && let Some(gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let fn_name = segs.last().unwrap();
                    let has_infer = parent_ty_args
                        .iter()
                        .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
                    if has_infer {
                        let (eff_gid, prefilled) =
                            self.unwrap_generic_type_alias_with_args(gid, parent_ty_args, span)?;
                        if let Some((imp_idx, imp, fdecl, fattrs)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, fn_name)
                        {
                            return self.call_uninstantiated_assoc_fn(
                                imp_idx, &imp, &fdecl, &fattrs, &prefilled, ty_args, args,
                                expected, span,
                            );
                        }
                    } else {
                        let target_ty = self.sema.instantiate_generic_type(
                            gid,
                            parent_ty_args,
                            self.mod_id,
                            self.self_ty,
                            callee.span,
                        )?;
                        if ty_args.is_empty()
                            && let Some(&fid) = self
                                .sema
                                .inherent_methods
                                .get(&(target_ty, fn_name.clone()))
                        {
                            return self.call_concrete_fn(fid, args, span);
                        }
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.sema.find_generic_impl_method(target_ty, fn_name)
                        {
                            let impl_generics =
                                self.sema.generic_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::ImplMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                imp_mod,
                                imp_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                        let mut found_turbo_trait = None;
                        if !args.is_empty() {
                            let mut arg_tys = Vec::with_capacity(args.len());
                            let mut all_ok = true;
                            for a in args {
                                if let Ok(ha) = self.check_expr(a, None) {
                                    arg_tys.push(ha.ty);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok {
                                found_turbo_trait = self
                                    .sema
                                    .find_trait_impl_method_with_trait_args(
                                        target_ty, fn_name, None, &arg_tys,
                                    )
                                    .or_else(|| {
                                        self.find_assoc_trait_method_by_args(
                                            target_ty, fn_name, &arg_tys, None,
                                        )
                                    });
                            }
                        }
                        if found_turbo_trait.is_none() {
                            found_turbo_trait =
                                self.sema.find_trait_impl_method(target_ty, fn_name, None);
                        }
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            found_turbo_trait
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(target_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                    }
                }

                // Concrete free or associated function.
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                {
                    let arity_ok = segs.len() < 2
                        || self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                        || self
                            .sema
                            .resolve_type_path_or_assoc(
                                &segs[..segs.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            )
                            .and_then(|ct| {
                                self.sema
                                    .find_trait_impl_method(ct, segs.last().unwrap(), None)
                            })
                            .is_none();
                    if arity_ok {
                        return self.call_concrete_fn(fid, args, span);
                    }
                }

                // Generic free function: `foo::<i32>(x)` or `foo(x)`.
                if parent_ty_args.is_empty()
                    && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                {
                    let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                    return self.call_generic_fn_or_method(
                        MonoFnKey::Free(gfid),
                        tpl.mod_id,
                        tpl.file,
                        None,
                        &[],
                        None,
                        &tpl.decl,
                        &tpl.attrs,
                        ty_args,
                        None,
                        args,
                        expected,
                        span,
                    );
                }

                // Associated function on a resolved concrete or projected associated type
                // (e.g. `Self::new(...)`, `Self::Bits::from_str_radix(...)`).
                if segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && let Some(parent_ty) = self.sema.resolve_type_path_or_assoc(
                        &segs[..segs.len() - 1],
                        self.mod_id,
                        self.self_ty,
                    )
                {
                    let fn_name = segs.last().unwrap();
                    // A generic type parameter `T` has no inherent methods; `T::method(...)`
                    // must resolve exclusively against trait impls even after monomorphization.
                    let is_type_param =
                        segs.len() == 2 && self.sema.lookup_subst_type(&segs[0]).is_some();
                    if !is_type_param
                        && ty_args.is_empty()
                        && let Some(&fid) = self
                            .sema
                            .inherent_methods
                            .get(&(parent_ty, fn_name.clone()))
                        && (self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                            || self
                                .sema
                                .find_trait_impl_method(parent_ty, fn_name, None)
                                .is_none())
                    {
                        return self.call_concrete_fn(fid, args, span);
                    }
                    if !is_type_param
                        && let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.sema.find_generic_impl_method(parent_ty, fn_name)
                        && (fdecl.params.len() == args.len()
                            || self
                                .sema
                                .find_trait_impl_method(parent_ty, fn_name, None)
                                .is_none())
                    {
                        let impl_generics =
                            self.sema.generic_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            imp_mod,
                            imp_file,
                            Some(parent_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        );
                    }
                    let mut found_trait_m = None;
                    let bound_tids: Vec<TraitId> = if is_type_param {
                        self.type_param_trait_bounds
                            .get(&segs[0])
                            .cloned()
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    if !args.is_empty() {
                        let from_vec_hint = if fn_name == "from" && args.len() == 1 {
                            let is_vec_like = matches!(
                                &args[0].kind,
                                ExprKind::MethodCall { method, args: ma, .. }
                                    if method == "to_vec" && ma.is_empty()
                            ) || matches!(
                                &args[0].kind,
                                ExprKind::Block { block, .. }
                                    if block.tail.as_deref().is_some_and(|t| {
                                        is_var_path(t, "__v")
                                            || is_var_path(t, "__vec_lit")
                                            || is_var_path(t, "__vec_buf")
                                    })
                            ) || self.extract_unannotated_ctor_gid(&args[0])
                                == self.sema.core_vec_gid();
                            if is_vec_like
                                && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                                && let Some(vgid) = self.sema.core_vec_gid()
                            {
                                let mut uniq: Option<TypeId> = None;
                                let mut multi = false;
                                for imp_idx in 0..self.sema.trait_impls.len() {
                                    let imp_ref = &self.sema.trait_impls[imp_idx];
                                    if imp_ref.trait_id != Some(from_tid) {
                                        continue;
                                    }
                                    let imp_rt = if let Some(rt) = imp_ref.resolved_target {
                                        Some(rt)
                                    } else if imp_ref.block.generics.is_empty() {
                                        let te = imp_ref.block.target.clone();
                                        let im = imp_ref.mod_id;
                                        let saved = core::mem::take(&mut self.sema.subst_stack);
                                        let r = self.sema.resolve_type(&te, im, None).ok();
                                        self.sema.subst_stack = saved;
                                        if let Some(rt) = r {
                                            self.sema.trait_impls[imp_idx].resolved_target =
                                                Some(rt);
                                        }
                                        r
                                    } else {
                                        None
                                    };
                                    if imp_rt != Some(parent_ty) {
                                        continue;
                                    }
                                    let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                                    let first_targ = self.sema.trait_impls[imp_idx]
                                        .block
                                        .trait_path
                                        .as_ref()
                                        .and_then(|(_, ta)| ta.first())
                                        .cloned();
                                    if let Some(GenericArg::Type(ate)) = first_targ
                                        && let Ok(at) =
                                            self.sema.resolve_type(&ate, imp_mod, Some(parent_ty))
                                        && self
                                            .sema
                                            .mono_type_origin
                                            .get(&at)
                                            .is_some_and(|(og, _)| *og == vgid)
                                    {
                                        if uniq.is_none() {
                                            uniq = Some(at);
                                        } else if uniq != Some(at) {
                                            multi = true;
                                        }
                                    }
                                }
                                if !multi { uniq } else { None }
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        let mut arg_tys = Vec::with_capacity(args.len());
                        let mut all_ok = true;
                        for a in args {
                            let arg_exp = if fn_name == "from"
                                && args.len() == 1
                                && is_untyped_int_expr(a)
                                && self.sema.types.is_int(parent_ty)
                            {
                                Some(parent_ty)
                            } else if from_vec_hint.is_some() {
                                from_vec_hint
                            } else {
                                None
                            };
                            if let Ok(ha) = self.check_expr(a, arg_exp) {
                                arg_tys.push(ha.ty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            for &btid in &bound_tids {
                                if found_trait_m.is_some() {
                                    break;
                                }
                                found_trait_m = self.find_assoc_trait_method_by_args(
                                    parent_ty,
                                    fn_name,
                                    &arg_tys,
                                    Some(btid),
                                );
                            }
                            if found_trait_m.is_none()
                                && fn_name == "from_iter"
                                && arg_tys.len() == 1
                                && let Some(fi_tid) =
                                    self.sema.core_trait_id("iter", "FromIterator")
                                && let Some(ii_tid) =
                                    self.sema.core_trait_id("iter", "IntoIterator")
                                && let Some(item_ty) =
                                    self.sema
                                        .resolve_assoc_type(arg_tys[0], Some(ii_tid), "Item")
                            {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty,
                                    fn_name,
                                    Some(fi_tid),
                                    &[item_ty],
                                );
                            }
                            if found_trait_m.is_none() && arg_tys.len() >= 2 {
                                let non_self_args = &arg_tys[1..];
                                found_trait_m = if non_self_args.len() == 1 {
                                    self.find_ref_aware_trait_method(
                                        parent_ty,
                                        fn_name,
                                        non_self_args[0],
                                        false,
                                    )
                                } else {
                                    self.sema
                                        .find_trait_impl_method_with_trait_args(
                                            parent_ty,
                                            fn_name,
                                            None,
                                            non_self_args,
                                        )
                                        .filter(|c| {
                                            matches!(
                                                c.2.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            )
                                        })
                                };
                            }
                            if found_trait_m.is_none() {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    parent_ty, fn_name, None, &arg_tys,
                                );
                            }
                            if found_trait_m.is_none() {
                                found_trait_m = self.find_assoc_trait_method_by_args(
                                    parent_ty, fn_name, &arg_tys, None,
                                );
                            }
                        }
                    }
                    if found_trait_m.is_none() {
                        for &btid in &bound_tids {
                            if let Some(m) =
                                self.sema
                                    .find_trait_impl_method(parent_ty, fn_name, Some(btid))
                            {
                                found_trait_m = Some(m);
                                break;
                            }
                        }
                    }
                    if found_trait_m.is_none() {
                        found_trait_m = self.sema.find_trait_impl_method(parent_ty, fn_name, None);
                    }
                    if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                        found_trait_m
                    {
                        let impl_generics = self.sema.trait_impls[impl_idx].block.generics.clone();
                        return self.call_generic_fn_or_method(
                            MonoFnKey::TraitMethod {
                                impl_idx,
                                method_name: fn_name.clone(),
                            },
                            fn_mod,
                            fn_file,
                            Some(parent_ty),
                            &impl_generics,
                            Some(&impl_subst),
                            &fdecl,
                            &fattrs,
                            ty_args,
                            None,
                            args,
                            expected,
                            span,
                        );
                    }
                }

                // UFCS trait method call: `core::fmt::Display::fmt(self, f)` or `Default::default()`.
                if segs.len() >= 2
                    && parent_ty_args.is_empty()
                    && let Some(trait_id) = self
                        .sema
                        .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let fn_name = segs.last().unwrap();
                    let trait_decl = self.sema.traits[trait_id.0 as usize].decl.clone();
                    let trait_mod = self.sema.traits[trait_id.0 as usize].mod_id;
                    let tmethod = trait_decl.items.iter().find_map(|it| match it {
                        TraitItem::Fn(f) if f.name == *fn_name => Some(f.clone()),
                        _ => None,
                    });
                    let method_first_param =
                        tmethod.as_ref().and_then(|f| f.params.first().cloned());
                    let takes_ref_self = matches!(
                        method_first_param,
                        Some(FnParam::SelfParam { is_ref: true, .. })
                    );
                    let takes_no_self =
                        !matches!(method_first_param, Some(FnParam::SelfParam { .. }));
                    let mut candidate_tys: Vec<TypeId> = Vec::new();
                    let mut checked_h0_ty: Option<TypeId> = None;
                    if takes_no_self && let Some(exp) = expected {
                        candidate_tys.push(exp);
                        if let TypeKind::Enum(et) = self.sema.types.get(exp).clone()
                            && let Some(ok_v) = et.variants.iter().find(|v| {
                                (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1
                            })
                            && !candidate_tys.contains(&ok_v.fields[0].ty)
                        {
                            candidate_tys.push(ok_v.fields[0].ty);
                        }
                    } else if takes_no_self && args.is_empty() {
                        let mut uniq_impl: Option<TypeId> = None;
                        let mut multi = false;
                        for imp in &self.sema.trait_impls {
                            if imp.trait_id == Some(trait_id) {
                                if let Some(rt) = imp.resolved_target {
                                    if uniq_impl.is_some_and(|u| u != rt) {
                                        multi = true;
                                        break;
                                    }
                                    uniq_impl = Some(rt);
                                } else {
                                    multi = true;
                                    break;
                                }
                            }
                        }
                        if !multi && let Some(rt) = uniq_impl {
                            candidate_tys.push(rt);
                        }
                    }
                    let first_arg_hint = match self.pending_arg0_hint.take() {
                        Some(super::PendingArgHint::Type(t)) => Some(t),
                        Some(super::PendingArgHint::IterItem(it)) => {
                            self.infer_iter_expr_hint(&args[0], it)
                        }
                        None => {
                            if fn_name == "into_iter" {
                                expected
                            } else {
                                None
                            }
                        }
                    };
                    let mut checked_h0: Option<HirExpr> = None;
                    if let Some(first_arg) = args.first()
                        && let Ok(h0) = self.check_expr(first_arg, first_arg_hint)
                    {
                        checked_h0_ty = Some(h0.ty);
                        checked_h0 = Some(h0.clone());
                        // Function pointers are `Copy + Clone`; `Clone::clone(&f)` derefs directly.
                        if fn_name == "clone"
                            && args.len() == 1
                            && let Some(inner) = self.sema.types.deref_inner(h0.ty)
                            && matches!(self.sema.types.get(inner), TypeKind::FnPtr(_))
                        {
                            return Ok(HirExpr {
                                kind: HirExprKind::Unary {
                                    op: UnaryOp::Deref,
                                    expr: Box::new(h0),
                                },
                                ty: inner,
                                span,
                            });
                        }
                        // UFCS call on a trait object, e.g. `Foo::test(a)` or `Display::fmt(a, f)`.
                        if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(h0.clone())
                            && let Some(res) = self.try_emit_dyn_method_call(
                                dyn_recv,
                                dyn_ty,
                                Some(trait_id),
                                fn_name,
                                &args[1..],
                                span,
                            )?
                        {
                            return Ok(res);
                        }
                        let push_cand = |cands: &mut Vec<TypeId>, t: TypeId| {
                            if !cands.contains(&t) {
                                cands.push(t);
                            }
                        };
                        let unwrap_pin_or_smart = |sema: &Sema, t: TypeId| -> Option<TypeId> {
                            if let Some(inner) = sema.types.deref_inner(t) {
                                return Some(inner);
                            }
                            if let TypeKind::Struct(st) = sema.types.get(t)
                                && (st.name.starts_with("Pin<")
                                    || st.name.starts_with("Box<")
                                    || st.name.starts_with("Rc<")
                                    || st.name.starts_with("Arc<"))
                                && let Some(f0) = st.fields.first()
                            {
                                let pty = f0.ty;
                                return sema.types.deref_inner(pty).or(Some(pty));
                            }
                            None
                        };
                        if takes_ref_self {
                            if let Some(inner) = unwrap_pin_or_smart(self.sema, h0.ty) {
                                push_cand(&mut candidate_tys, inner);
                            }
                            push_cand(&mut candidate_tys, h0.ty);
                        } else {
                            if let Some(inner) = unwrap_pin_or_smart(self.sema, h0.ty) {
                                if matches!(
                                    method_first_param,
                                    Some(FnParam::Typed {
                                        pat: Pat {
                                            kind: PatKind::Ident { ref name, .. },
                                            ..
                                        },
                                        ..
                                    }) if name == "self"
                                ) {
                                    push_cand(&mut candidate_tys, inner);
                                    push_cand(&mut candidate_tys, h0.ty);
                                } else {
                                    push_cand(&mut candidate_tys, h0.ty);
                                    push_cand(&mut candidate_tys, inner);
                                }
                            } else {
                                push_cand(&mut candidate_tys, h0.ty);
                            }
                        }
                    }
                    if let Some(exp) = expected
                        && !candidate_tys.contains(&exp)
                    {
                        candidate_tys.push(exp);
                    }
                    let mut inferred_trait_args: Vec<TypeId> = Vec::new();
                    if let Some(tm) = &tmethod {
                        let mut self_and_gens: Vec<GenericParam> =
                            Vec::with_capacity(1 + trait_decl.generics.len() + tm.generics.len());
                        self_and_gens.push(GenericParam::Type {
                            name: String::from("Self"),
                            default: None,
                            fn_bound: None,
                            trait_bounds: Vec::new(),
                            trait_bound_args: Vec::new(),
                            assoc_bounds: Vec::new(),
                            span,
                        });
                        self_and_gens.extend(trait_decl.generics.iter().cloned());
                        self_and_gens.extend(tm.generics.iter().cloned());
                        let mut inf_types = BTreeMap::new();
                        let mut inf_consts = BTreeMap::new();
                        if let Some(exp) = expected
                            && let Some(ret_te) = &tm.ret
                        {
                            self.sema.unify_type_expr(
                                ret_te,
                                exp,
                                &self_and_gens,
                                &mut inf_types,
                                &mut inf_consts,
                                trait_mod,
                                None,
                            );
                        }
                        for (idx, (p, a)) in tm.params.iter().zip(args.iter()).enumerate() {
                            if let FnParam::Typed { ty: pte, .. } = p {
                                let aty = if idx == 0 {
                                    checked_h0_ty
                                } else {
                                    self.quick_infer_expr_ty(a)
                                };
                                if let Some(aty) = aty {
                                    self.sema.unify_type_expr(
                                        pte,
                                        aty,
                                        &self_and_gens,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        trait_mod,
                                        None,
                                    );
                                }
                            }
                        }
                        if let Some(&self_cand) = inf_types.get("Self")
                            && !candidate_tys.contains(&self_cand)
                        {
                            candidate_tys.insert(0, self_cand);
                        }
                        if !trait_decl.generics.is_empty() {
                            for gp in &trait_decl.generics {
                                if let GenericParam::Type { name, .. } = gp {
                                    if let Some(&t) = inf_types.get(name) {
                                        inferred_trait_args.push(t);
                                    } else {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    for cand_ty in candidate_tys {
                        let found_m = if !inferred_trait_args.is_empty() {
                            self.sema
                                .find_trait_impl_method_with_trait_args(
                                    cand_ty,
                                    fn_name,
                                    Some(trait_id),
                                    &inferred_trait_args,
                                )
                                .or_else(|| {
                                    self.sema.find_trait_impl_method(
                                        cand_ty,
                                        fn_name,
                                        Some(trait_id),
                                    )
                                })
                        } else {
                            self.sema
                                .find_trait_impl_method(cand_ty, fn_name, Some(trait_id))
                        };
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            found_m
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            let (self_recv, call_args) =
                                if matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                                    && let Some(h0) = checked_h0.take()
                                {
                                    (Some((h0, args[0].span)), &args[1..])
                                } else {
                                    (None, args)
                                };
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(cand_ty),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                self_recv,
                                call_args,
                                expected,
                                span,
                            );
                        }
                    }
                }

                // Unannotated (or partial-turbofish `T::<_, _>::f(...)`) associated function
                // on a generic type template.
                let parent_has_infer = parent_ty_args
                    .iter()
                    .any(|ga| matches!(ga, GenericArg::Type(t) if type_expr_has_infer(t)));
                if segs.len() >= 2
                    && (parent_ty_args.is_empty() || parent_has_infer)
                    && let Some(gid) = self
                        .sema
                        .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                {
                    let (eff_gid, prefilled) =
                        self.unwrap_generic_type_alias_with_args(gid, parent_ty_args, span)?;
                    let fn_name = segs.last().unwrap();
                    if let Some((imp_idx, imp, fdecl, fattrs)) = self
                        .sema
                        .find_generic_impl_for_type_template(eff_gid, fn_name)
                    {
                        return self.call_uninstantiated_assoc_fn(
                            imp_idx, &imp, &fdecl, &fattrs, &prefilled, ty_args, args, expected,
                            span,
                        );
                    }
                    // Concrete inherent impl on a specific instantiation of a generic type
                    // (e.g. `impl Map<String, Value> { pub fn new() -> Self }`).
                    if ty_args.is_empty() {
                        let matching_fids: Vec<FnId> = self
                            .sema
                            .inherent_methods
                            .iter()
                            .filter_map(|((ty_id, mname), &fid)| {
                                if mname == fn_name
                                    && self
                                        .sema
                                        .mono_type_origin
                                        .get(ty_id)
                                        .is_some_and(|(og, _)| *og == eff_gid)
                                    && self.sema.fn_sigs[fid.0 as usize].params.len() == args.len()
                                {
                                    Some(fid)
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if matching_fids.len() == 1 {
                            return self.call_concrete_fn(matching_fids[0], args, span);
                        }
                    }
                    if let Some(exp) = expected
                        && self
                            .sema
                            .mono_type_origin
                            .get(&exp)
                            .is_some_and(|(og, _)| *og == eff_gid)
                    {
                        let mut found_trait_m = None;
                        if !args.is_empty() {
                            let mut arg_tys = Vec::with_capacity(args.len());
                            let mut all_ok = true;
                            for a in args {
                                if let Ok(ha) = self.check_expr(a, None) {
                                    arg_tys.push(ha.ty);
                                } else {
                                    all_ok = false;
                                    break;
                                }
                            }
                            if all_ok {
                                found_trait_m = self.sema.find_trait_impl_method_with_trait_args(
                                    exp, fn_name, None, &arg_tys,
                                );
                            }
                        }
                        if found_trait_m.is_none() {
                            found_trait_m = self.sema.find_trait_impl_method(exp, fn_name, None);
                        }
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            found_trait_m
                        {
                            let impl_generics =
                                self.sema.trait_impls[impl_idx].block.generics.clone();
                            return self.call_generic_fn_or_method(
                                MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: fn_name.clone(),
                                },
                                fn_mod,
                                fn_file,
                                Some(exp),
                                &impl_generics,
                                Some(&impl_subst),
                                &fdecl,
                                &fattrs,
                                ty_args,
                                None,
                                args,
                                expected,
                                span,
                            );
                        }
                    }
                    // Unannotated trait associated function on a generic type template,
                    // e.g. `VecDeque::from([1, 2, 3])` or `BinaryHeap::from(v)`.
                    if !args.is_empty() {
                        let mut arg_tys = Vec::with_capacity(args.len());
                        let mut all_ok = true;
                        for a in args {
                            if let Ok(ha) = self.check_expr(a, None) {
                                arg_tys.push(ha.ty);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            let n_timpls = self.sema.trait_impls.len();
                            for impl_idx in 0..n_timpls {
                                let imp = self.sema.trait_impls[impl_idx].clone();
                                let targets_gid = match &imp.block.target.kind {
                                    TypeExprKind::Path { segs: tsegs, .. } => {
                                        self.sema
                                            .resolve_generic_type_path(tsegs, imp.mod_id)
                                            .map(|g| self.unwrap_generic_type_alias(g))
                                            == Some(eff_gid)
                                    }
                                    _ => false,
                                };
                                if !targets_gid {
                                    continue;
                                }
                                let Some((fdecl, fattrs, fn_mod, fn_file)) =
                                    self.sema.lookup_trait_impl_or_default_method(&imp, fn_name)
                                else {
                                    continue;
                                };
                                if fdecl.params.len() != arg_tys.len()
                                    || fdecl
                                        .params
                                        .iter()
                                        .any(|p| matches!(p, FnParam::SelfParam { .. }))
                                {
                                    continue;
                                }
                                let mut inf_types = BTreeMap::new();
                                let mut inf_consts = BTreeMap::new();
                                let mut combined_gens = imp.block.generics.clone();
                                combined_gens.extend(fdecl.generics.iter().cloned());
                                if !parent_ty_args.is_empty()
                                    && let TypeExprKind::Path {
                                        args: imp_targs, ..
                                    } = &imp.block.target.kind
                                {
                                    for (ita, pta) in imp_targs.iter().zip(parent_ty_args.iter()) {
                                        if let (GenericArg::Type(ite), GenericArg::Type(pte)) =
                                            (ita, pta)
                                            && !type_expr_has_infer(pte)
                                            && let Ok(cty) = self.sema.resolve_type(
                                                pte,
                                                self.mod_id,
                                                self.self_ty,
                                            )
                                        {
                                            self.sema.unify_type_expr(
                                                ite,
                                                cty,
                                                &combined_gens,
                                                &mut inf_types,
                                                &mut inf_consts,
                                                imp.mod_id,
                                                None,
                                            );
                                        }
                                    }
                                }
                                for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                                    if let FnParam::Typed { ty: pte, .. } = p {
                                        self.sema.unify_type_expr(
                                            pte,
                                            aty,
                                            &combined_gens,
                                            &mut inf_types,
                                            &mut inf_consts,
                                            imp.mod_id,
                                            None,
                                        );
                                    }
                                }
                                for _ in 0..3 {
                                    let before = inf_types.len();
                                    for gp in &combined_gens {
                                        if let GenericParam::Type {
                                            name, assoc_bounds, ..
                                        } = gp
                                            && !assoc_bounds.is_empty()
                                            && let Some(&concrete_ty) = inf_types.get(name)
                                        {
                                            for (tpath, assoc_name, rhs_ty) in assoc_bounds {
                                                let req_tid =
                                                    self.sema.resolve_trait_path(tpath, imp.mod_id);
                                                if let Some(proj_ty) = self
                                                    .sema
                                                    .resolve_assoc_type(
                                                        concrete_ty,
                                                        req_tid,
                                                        assoc_name,
                                                    )
                                                    .or_else(|| {
                                                        self.sema.resolve_assoc_type(
                                                            concrete_ty,
                                                            None,
                                                            assoc_name,
                                                        )
                                                    })
                                                {
                                                    self.sema.unify_type_expr(
                                                        rhs_ty,
                                                        proj_ty,
                                                        &combined_gens,
                                                        &mut inf_types,
                                                        &mut inf_consts,
                                                        imp.mod_id,
                                                        None,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    if inf_types.len() == before {
                                        break;
                                    }
                                }
                                // Fill any remaining unbound impl type params from defaults on `eff_gid`
                                // (e.g. `S = RandomState` in `impl<K, V, S> FromIterator<(K, V)> for IndexMap<K, V, S>`).
                                if let TypeExprKind::Path {
                                    args: imp_targs, ..
                                } = &imp.block.target.kind
                                {
                                    let tpl_gens = self.sema.generic_types[eff_gid.0 as usize]
                                        .generics
                                        .clone();
                                    let tpl_mod =
                                        self.sema.generic_types[eff_gid.0 as usize].mod_id;
                                    for (ita, tgp) in imp_targs.iter().zip(tpl_gens.iter()) {
                                        if let (
                                            GenericArg::Type(TypeExpr {
                                                kind:
                                                    TypeExprKind::Path {
                                                        segs: isegs,
                                                        args: iargs,
                                                    },
                                                ..
                                            }),
                                            GenericParam::Type {
                                                default: Some(def_te),
                                                ..
                                            },
                                        ) = (ita, tgp)
                                            && isegs.len() == 1
                                            && iargs.is_empty()
                                            && !inf_types.contains_key(&isegs[0])
                                            && let Ok(def_ty) =
                                                self.sema.resolve_type(def_te, tpl_mod, None)
                                        {
                                            inf_types.insert(isegs[0].clone(), def_ty);
                                        }
                                    }
                                }
                                let mut subst = SubstEnv::default();
                                let mut bound_all = true;
                                for gp in &imp.block.generics {
                                    match gp {
                                        GenericParam::Type { name, .. } => {
                                            if let Some(&tid) = inf_types.get(name) {
                                                subst.types.insert(name.clone(), tid);
                                            } else {
                                                bound_all = false;
                                                break;
                                            }
                                        }
                                        GenericParam::Const { name, ty, .. } => {
                                            if let Some(&(val, _)) = inf_consts.get(name) {
                                                self.sema.push_subst(subst.clone());
                                                let cty = self
                                                    .sema
                                                    .resolve_type(ty, imp.mod_id, None)
                                                    .ok();
                                                self.sema.pop_subst();
                                                if let Some(ct) = cty {
                                                    subst.consts.insert(name.clone(), (val, ct));
                                                } else {
                                                    bound_all = false;
                                                    break;
                                                }
                                            } else {
                                                bound_all = false;
                                                break;
                                            }
                                        }
                                    }
                                }
                                if !bound_all {
                                    continue;
                                }
                                let mut check_subst = subst.clone();
                                for (k, &v) in &inf_types {
                                    check_subst.types.entry(k.clone()).or_insert(v);
                                }
                                self.sema.push_subst(check_subst);
                                let target_res = self
                                    .sema
                                    .resolve_type(&imp.block.target, imp.mod_id, None)
                                    .ok();
                                let mut params_match = target_res.is_some();
                                if let Some(self_t) = target_res {
                                    for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                                        if let FnParam::Typed { ty: pte, .. } = p
                                            && self
                                                .sema
                                                .resolve_type(pte, imp.mod_id, Some(self_t))
                                                .ok()
                                                != Some(aty)
                                        {
                                            params_match = false;
                                            break;
                                        }
                                    }
                                }
                                self.sema.pop_subst();
                                if let Some(self_t) = target_res
                                    && params_match
                                {
                                    self.sema
                                        .bind_trait_impl_type_args(&imp, self_t, &mut subst);
                                    return self.call_generic_fn_or_method(
                                        MonoFnKey::TraitMethod {
                                            impl_idx,
                                            method_name: fn_name.clone(),
                                        },
                                        fn_mod,
                                        fn_file,
                                        Some(self_t),
                                        &imp.block.generics,
                                        Some(&subst),
                                        &fdecl,
                                        &fattrs,
                                        ty_args,
                                        None,
                                        args,
                                        expected,
                                        span,
                                    );
                                }
                            }
                        }
                    }
                }

                // Extern function.
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(eid) = self.sema.resolve_extern_fn_path(segs, self.mod_id)
                {
                    let sig = self.sema.extern_fns[eid.0 as usize].clone();
                    if (!sig.is_variadic && args.len() != sig.params.len())
                        || (sig.is_variadic && args.len() < sig.params.len())
                    {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "extern function `{}` expects {} arguments, found {}",
                                sig.name,
                                sig.params.len(),
                                args.len()
                            ),
                        ));
                    }
                    let mut hargs = Vec::with_capacity(args.len());
                    for (i, a) in args.iter().enumerate() {
                        let pt = sig.params.get(i).copied();
                        let ha = self.check_expr(a, pt)?;
                        let ha = if let Some(t) = pt {
                            self.coerce_expr(ha, t)?
                        } else {
                            ha
                        };
                        hargs.push(ha);
                    }
                    return Ok(HirExpr {
                        kind: HirExprKind::CallExtern {
                            callee: eid,
                            args: hargs,
                        },
                        ty: sig.ret,
                        span,
                    });
                }
            }
        }

        // Indirect call through a closure, `dyn Fn`, or function pointer expression.
        // For immediately-invoked closures `(|x| ...)(arg)`, seed param types from `args`.
        let prev_csig = self.expected_closure_sig.clone();
        if let ExprKind::Closure { params, .. } = &callee.kind
            && params.len() == args.len()
            && (params.iter().any(|p| p.ty.is_none()) || expected.is_some())
        {
            let mut inferred = Vec::with_capacity(args.len());
            let mut ok = true;
            for (p, a) in params.iter().zip(args.iter()) {
                if let Some(pt) = &p.ty
                    && !type_expr_has_infer(pt)
                    && let Ok(t) = self.sema.resolve_type(pt, self.mod_id, self.self_ty)
                {
                    inferred.push(t);
                } else if let Some(t) = self.quick_infer_expr_ty(a) {
                    inferred.push(t);
                } else if is_untyped_int_expr(a) {
                    inferred.push(TY_I32);
                } else if is_untyped_float_expr(a) {
                    inferred.push(TY_F64);
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                self.expected_closure_sig = Some((inferred, expected));
            }
        }
        let callee_exp = if matches!(
            callee.kind,
            ExprKind::If { .. } | ExprKind::Match { .. } | ExprKind::Block { .. }
        ) && let Some(ret_ty) = expected
        {
            let mut arg_tys = Vec::with_capacity(args.len());
            let mut all_known = true;
            for a in args {
                if let Some(t) = self.quick_infer_expr_ty(a) {
                    arg_tys.push(t);
                } else {
                    all_known = false;
                    break;
                }
            }
            all_known.then(|| {
                self.sema.types.intern_fn_ptr(FnPtrType {
                    params: arg_tys,
                    ret: ret_ty,
                    is_c_abi: false,
                    is_variadic: false,
                })
            })
        } else {
            None
        };
        let hcallee_res = self.check_expr(callee, callee_exp);
        self.expected_closure_sig = prev_csig;
        let mut hcallee = hcallee_res?;
        if let Some(box_in) = self.sema.box_inner_ty(hcallee.ty)
            && !self.sema.types.is_unsized(box_in)
        {
            let ptr_ty = self.sema.types.intern_ptr(true, box_in);
            let pexpr = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(hcallee),
                    field_idx: 0,
                    offset: 0,
                    is_packed: false,
                },
                ty: ptr_ty,
                span: callee.span,
            };
            hcallee = HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(pexpr),
                },
                ty: box_in,
                span: callee.span,
            };
        }
        if !self.sema.closures.contains_key(&hcallee.ty)
            && let TypeKind::Struct(st) = self.sema.types.get(hcallee.ty).clone()
            && st.is_tuple
            && st.fields.len() == 1
            && (self.sema.closures.contains_key(&st.fields[0].ty)
                || matches!(self.sema.types.get(st.fields[0].ty), TypeKind::FnPtr(_)))
        {
            hcallee = HirExpr {
                kind: HirExprKind::Field {
                    base: Box::new(hcallee),
                    field_idx: 0,
                    offset: st.fields[0].offset,
                    is_packed: false,
                },
                ty: st.fields[0].ty,
                span: callee.span,
            };
        }
        if let Some(res) = self.try_emit_closure_call(hcallee.clone(), args, span)? {
            return Ok(res);
        }
        if let Some((dyn_recv, dyn_ty)) = self.peel_to_dyn_ref(hcallee.clone())
            && let TypeKind::DynTrait(dt) = self.sema.types.get(dyn_ty).clone()
            && let Some((fparams, fret)) = dt.fn_sig
        {
            if args.len() != fparams.len() {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("expected {} arguments, found {}", fparams.len(), args.len()),
                ));
            }
            let mut hargs = Vec::with_capacity(args.len());
            for (a, &pt) in args.iter().zip(fparams.iter()) {
                let ha = self.check_expr(a, Some(pt))?;
                hargs.push(self.coerce_expr(ha, pt)?);
            }
            return Ok(HirExpr {
                kind: HirExprKind::DynMethodCall {
                    receiver: Box::new(dyn_recv),
                    slot: 0,
                    args: hargs,
                    param_tys: fparams,
                    ret_ty: fret,
                },
                ty: fret,
                span,
            });
        }
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(hcallee.ty).clone() {
            let mut probe = inner;
            while let TypeKind::Ref { inner: ni, .. } = self.sema.types.get(probe) {
                probe = *ni;
            }
            if matches!(self.sema.types.get(probe), TypeKind::FnPtr(_)) {
                hcallee = HirExpr {
                    kind: HirExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(hcallee),
                    },
                    ty: inner,
                    span: callee.span,
                };
            } else {
                break;
            }
        }
        let TypeKind::FnPtr(fp) = self.sema.types.get(hcallee.ty).clone() else {
            return Err(RustError::new(
                Phase::Sema,
                callee.span,
                format!(
                    "expected function, found `{}`",
                    self.sema.types.type_name(hcallee.ty)
                ),
            ));
        };
        if (!fp.is_variadic && args.len() != fp.params.len())
            || (fp.is_variadic && args.len() < fp.params.len())
        {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "expected {} arguments, found {}",
                    fp.params.len(),
                    args.len()
                ),
            ));
        }
        let mut hargs = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let pt = fp.params.get(i).copied();
            let ha = self.check_expr(a, pt)?;
            let ha = if let Some(t) = pt {
                self.coerce_expr(ha, t)?
            } else {
                ha
            };
            hargs.push(ha);
        }
        Ok(HirExpr {
            kind: HirExprKind::CallIndirect {
                callee: Box::new(hcallee),
                args: hargs,
            },
            ty: fp.ret,
            span,
        })
    }

    fn call_concrete_fn(
        &mut self,
        fid: FnId,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        self.sema.ensure_rpit_fn_checked(fid)?;
        let sig = self.sema.fn_sigs[fid.0 as usize].clone();
        if args.len() != sig.params.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "function `{}` expects {} arguments, found {}",
                    sig.name,
                    sig.params.len(),
                    args.len()
                ),
            ));
        }
        let mut hargs = Vec::with_capacity(args.len());
        for (a, &pt) in args.iter().zip(sig.params.iter()) {
            let ha = self.check_expr(a, Some(pt))?;
            hargs.push(self.coerce_expr(ha, pt)?);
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

    fn check_tuple_enum_variant_init(
        &mut self,
        enum_ty: TypeId,
        v_idx: usize,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let (disc, fields, vname) = match self.sema.types.get(enum_ty) {
            TypeKind::Enum(e) => {
                let v = &e.variants[v_idx];
                (v.discriminant, v.fields.clone(), v.name.clone())
            }
            _ => unreachable!(),
        };
        if args.len() != fields.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "variant `{vname}` expects {} arguments, found {}",
                    fields.len(),
                    args.len()
                ),
            ));
        }
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (a, fi)) in args.iter().zip(fields.iter()).enumerate() {
            let ha = self.check_expr(a, Some(fi.ty))?;
            let ha = self.coerce_expr(ha, fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: hfields,
            },
            ty: enum_ty,
            span,
        })
    }

    fn check_tuple_struct_init(
        &mut self,
        st_ty: TypeId,
        args: &[Expr],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let TypeKind::Struct(s) = self.sema.types.get(st_ty).clone() else {
            unreachable!();
        };
        if args.len() != s.fields.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "tuple struct `{}` expects {} arguments, found {}",
                    s.name,
                    s.fields.len(),
                    args.len()
                ),
            ));
        }
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (a, fi)) in args.iter().zip(s.fields.iter()).enumerate() {
            let ha = self.check_expr(a, Some(fi.ty))?;
            let ha = self.coerce_expr(ha, fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::StructInit { fields: hfields },
            ty: st_ty,
            span,
        })
    }

    fn check_generic_tuple_enum_init(
        &mut self,
        gid: GenericTypeId,
        v_idx: usize,
        explicit_ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let GenericTypeKind::Enum(ed) = &tpl.kind else {
            unreachable!();
        };
        let variant = &ed.variants[v_idx];
        let StructKind::Tuple(tfs) = &variant.kind else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!("variant `{}` is not a tuple variant", variant.name),
            ));
        };
        if args.len() != tfs.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "variant `{}` expects {} arguments, found {}",
                    variant.name,
                    tfs.len(),
                    args.len()
                ),
            ));
        }

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        self.bind_explicit_generic_args(
            &tpl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
            span,
        )?;
        self.seed_from_expected_generic(
            gid,
            &tpl.generics,
            expected,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
        );

        let mut checked: Vec<Option<HirExpr>> = vec![None; args.len()];
        for pass_untyped in [false, true] {
            for (i, (a, tf)) in args.iter().zip(tfs.iter()).enumerate() {
                if is_untyped_num_lit(a) != pass_untyped {
                    continue;
                }
                let hint =
                    self.try_resolve_under(&tf.ty, tpl.mod_id, None, None, &inf_types, &inf_consts);
                let iter_item_hint = if hint.is_none()
                    && tpl.generics.len() == 1
                    && tfs.len() == 1
                    && let GenericParam::Type { name: tname, .. } = &tpl.generics[0]
                    && matches!(&tf.ty.kind, TypeExprKind::Path { segs: s, args: pa } if s.len() == 1 && pa.is_empty() && s[0] == *tname)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    let mut cand_ates: Vec<(TypeExpr, usize)> = Vec::new();
                    for ti in &self.sema.trait_impls {
                        if ti.trait_id != Some(iter_tid) || ti.block.generics.len() != 1 {
                            continue;
                        }
                        let TypeExprKind::Path { segs: tsegs, .. } = &ti.block.target.kind else {
                            continue;
                        };
                        if self.sema.resolve_generic_type_path(tsegs, ti.mod_id) != Some(gid) {
                            continue;
                        }
                        if let GenericParam::Type { assoc_bounds, .. } = &ti.block.generics[0] {
                            for (_, aname, ate) in assoc_bounds {
                                if aname == "Item" && !type_expr_has_infer(ate) {
                                    cand_ates.push((ate.clone(), ti.mod_id));
                                }
                            }
                        }
                    }
                    for (ate, ti_mod) in cand_ates {
                        let saved = core::mem::take(&mut self.sema.subst_stack);
                        let resolved = self.sema.resolve_type(&ate, ti_mod, None).ok();
                        self.sema.subst_stack = saved;
                        if let Some(rt) = resolved {
                            if uniq.is_some_and(|u| u != rt) {
                                multi = true;
                            } else {
                                uniq = Some(rt);
                            }
                        }
                    }
                    if !multi { uniq } else { None }
                } else {
                    None
                };
                let ha = if let Some(item_ty) = iter_item_hint {
                    self.check_iter_expr_with_item_hint(a, item_ty)?
                } else {
                    self.check_expr(a, hint)?
                };
                self.sema.unify_type_expr(
                    &tf.ty,
                    ha.ty,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                checked[i] = Some(ha);
            }
        }
        if expected.is_none() && self.provisional_try_ret.is_some() {
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                None,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
        }

        let (_, mono_args) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        )?;
        let enum_ty = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, span)?;
        let (disc, fields) = match self.sema.types.get(enum_ty) {
            TypeKind::Enum(e) => {
                let v = &e.variants[v_idx];
                (v.discriminant, v.fields.clone())
            }
            _ => unreachable!(),
        };
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (ha_opt, fi)) in checked.into_iter().zip(fields.iter()).enumerate() {
            let ha = self.coerce_expr(ha_opt.unwrap(), fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: hfields,
            },
            ty: enum_ty,
            span,
        })
    }

    fn check_generic_tuple_struct_init(
        &mut self,
        gid: GenericTypeId,
        explicit_ty_args: &[GenericArg],
        args: &[Expr],
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let tpl = self.sema.generic_types[gid.0 as usize].clone();
        let GenericTypeKind::Struct(sd) = &tpl.kind else {
            unreachable!();
        };
        let StructKind::Tuple(tfs) = &sd.kind else {
            unreachable!();
        };
        if args.len() != tfs.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "tuple struct `{}` expects {} arguments, found {}",
                    tpl.name,
                    tfs.len(),
                    args.len()
                ),
            ));
        }

        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        self.bind_explicit_generic_args(
            &tpl.generics,
            explicit_ty_args,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
            span,
        )?;
        self.seed_from_expected_generic(
            gid,
            &tpl.generics,
            expected,
            &mut inf_types,
            &mut inf_consts,
            tpl.mod_id,
        );

        let mut checked: Vec<Option<HirExpr>> = vec![None; args.len()];
        for pass_untyped in [false, true] {
            for (i, (a, tf)) in args.iter().zip(tfs.iter()).enumerate() {
                if is_untyped_num_lit(a) != pass_untyped {
                    continue;
                }
                let hint =
                    self.try_resolve_under(&tf.ty, tpl.mod_id, None, None, &inf_types, &inf_consts);
                let iter_item_hint = if hint.is_none()
                    && tpl.generics.len() == 1
                    && tfs.len() == 1
                    && let GenericParam::Type { name: tname, .. } = &tpl.generics[0]
                    && matches!(&tf.ty.kind, TypeExprKind::Path { segs: s, args: pa } if s.len() == 1 && pa.is_empty() && s[0] == *tname)
                    && let Some(iter_tid) = self.sema.core_trait_id("iter", "Iterator")
                {
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = false;
                    let mut cand_ates: Vec<(TypeExpr, usize)> = Vec::new();
                    for ti in &self.sema.trait_impls {
                        if ti.trait_id != Some(iter_tid) || ti.block.generics.len() != 1 {
                            continue;
                        }
                        let TypeExprKind::Path { segs: tsegs, .. } = &ti.block.target.kind else {
                            continue;
                        };
                        if self.sema.resolve_generic_type_path(tsegs, ti.mod_id) != Some(gid) {
                            continue;
                        }
                        if let GenericParam::Type { assoc_bounds, .. } = &ti.block.generics[0] {
                            for (_, aname, ate) in assoc_bounds {
                                if aname == "Item" && !type_expr_has_infer(ate) {
                                    cand_ates.push((ate.clone(), ti.mod_id));
                                }
                            }
                        }
                    }
                    for (ate, ti_mod) in cand_ates {
                        let saved = core::mem::take(&mut self.sema.subst_stack);
                        let resolved = self.sema.resolve_type(&ate, ti_mod, None).ok();
                        self.sema.subst_stack = saved;
                        if let Some(rt) = resolved {
                            if uniq.is_some_and(|u| u != rt) {
                                multi = true;
                            } else {
                                uniq = Some(rt);
                            }
                        }
                    }
                    if !multi { uniq } else { None }
                } else {
                    None
                };
                let ha = if let Some(item_ty) = iter_item_hint {
                    self.check_iter_expr_with_item_hint(a, item_ty)?
                } else {
                    self.check_expr(a, hint)?
                };
                self.sema.unify_type_expr(
                    &tf.ty,
                    ha.ty,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
                checked[i] = Some(ha);
            }
        }
        if expected.is_none() && self.provisional_try_ret.is_some() {
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                None,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
        }

        let (_, mono_args) = self.finalize_generic_bindings(
            &tpl.name,
            &tpl.generics,
            &inf_types,
            &inf_consts,
            tpl.mod_id,
            span,
        )?;
        let st_ty = self
            .sema
            .instantiate_generic_type_mono(gid, mono_args, span)?;
        let fields = match self.sema.types.get(st_ty) {
            TypeKind::Struct(s) => s.fields.clone(),
            _ => unreachable!(),
        };
        let mut hfields = Vec::with_capacity(args.len());
        for (i, (ha_opt, fi)) in checked.into_iter().zip(fields.iter()).enumerate() {
            let ha = self.coerce_expr(ha_opt.unwrap(), fi.ty)?;
            hfields.push((i, ha));
        }
        Ok(HirExpr {
            kind: HirExprKind::StructInit { fields: hfields },
            ty: st_ty,
            span,
        })
    }

    fn find_assoc_trait_method_by_args(
        &mut self,
        target_ty: TypeId,
        fn_name: &str,
        arg_tys: &[TypeId],
        required_trait: Option<TraitId>,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        let n = self.sema.trait_impls.len();
        for concrete_only in [true, false] {
            for idx in 0..n {
                let imp_ref = &self.sema.trait_impls[idx];
                if let Some(rt) = required_trait
                    && imp_ref.trait_id != Some(rt)
                {
                    continue;
                }
                let is_concrete =
                    imp_ref.resolved_target.is_some() || imp_ref.block.generics.is_empty();
                if is_concrete != concrete_only {
                    continue;
                }
                if !self.sema.trait_impl_has_method(imp_ref, fn_name) {
                    continue;
                }
                let imp_resolved = if let Some(rt) = imp_ref.resolved_target {
                    Some(rt)
                } else if imp_ref.block.generics.is_empty() {
                    let target_te = imp_ref.block.target.clone();
                    let imp_mod = imp_ref.mod_id;
                    let saved = core::mem::take(&mut self.sema.subst_stack);
                    let resolved = self.sema.resolve_type(&target_te, imp_mod, None).ok();
                    self.sema.subst_stack = saved;
                    if let Some(rt) = resolved {
                        self.sema.trait_impls[idx].resolved_target = Some(rt);
                    }
                    resolved
                } else {
                    None
                };
                let imp = self.sema.trait_impls[idx].clone();
                let mut subst = if let Some(rt) = imp_resolved {
                    if rt != target_ty {
                        continue;
                    }
                    SubstEnv::default()
                } else {
                    let targs = imp
                        .block
                        .trait_path
                        .as_ref()
                        .map_or_else(Vec::new, |(_, a)| a.clone());
                    let Some(s) = self.sema.match_impl_target_with_trait_args(
                        &imp.block.generics,
                        &imp.block.target,
                        target_ty,
                        imp.trait_id,
                        &targs,
                        &[],
                        imp.mod_id,
                    ) else {
                        continue;
                    };
                    if !self
                        .sema
                        .satisfies_subst_bounds(&s, &imp.block.generics, imp.mod_id, 1)
                    {
                        continue;
                    }
                    s
                };
                let Some((fdecl, fattrs, fn_mod, fn_file)) =
                    self.sema.lookup_trait_impl_or_default_method(&imp, fn_name)
                else {
                    continue;
                };
                if fdecl.params.len() != arg_tys.len() {
                    continue;
                }
                let targs = imp
                    .block
                    .trait_path
                    .as_ref()
                    .map_or_else(Vec::new, |(_, a)| a.clone());
                self.sema.bind_trait_impl_header_type_args(
                    &imp.block.generics,
                    imp.trait_id,
                    &targs,
                    imp.mod_id,
                    imp.block.span,
                    target_ty,
                    &mut subst,
                );
                let mut inf_t = subst.types.clone();
                let mut inf_c = subst.consts.clone();
                let mut all_gens = imp.block.generics.clone();
                all_gens.extend(fdecl.generics.iter().cloned());
                let mut ok = true;
                for (p, &aty) in fdecl.params.iter().zip(arg_tys.iter()) {
                    let FnParam::Typed { ty: pte, .. } = p else {
                        ok = false;
                        break;
                    };
                    self.sema.unify_type_expr(
                        pte,
                        aty,
                        &all_gens,
                        &mut inf_t,
                        &mut inf_c,
                        fn_mod,
                        Some(target_ty),
                    );
                    if let Some(rpty) = self.try_resolve_under(
                        pte,
                        fn_mod,
                        Some(target_ty),
                        Some(&subst),
                        &inf_t,
                        &inf_c,
                    ) && rpty != aty
                    {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return Some((idx, subst, fdecl, fattrs, fn_mod, fn_file));
                }
            }
        }
        None
    }
}

fn parse_atomic_intrinsic(name: &str) -> Option<(HirAtomicOp, HirMemOrder)> {
    if name == "__atomic_compiler_fence" {
        return Some((HirAtomicOp::CompilerFence, HirMemOrder::SeqCst));
    }
    let rest = name.strip_prefix("__atomic_")?;
    let (op_s, ord_s) = rest.rsplit_once('_')?;
    let ord = match ord_s {
        "relaxed" => HirMemOrder::Relaxed,
        "acquire" => HirMemOrder::Acquire,
        "release" => HirMemOrder::Release,
        "acqrel" => HirMemOrder::AcqRel,
        "seqcst" => HirMemOrder::SeqCst,
        _ => return None,
    };
    let op = match op_s {
        "load" => HirAtomicOp::Load,
        "store" => HirAtomicOp::Store,
        "xchg" => HirAtomicOp::Xchg,
        "add" => HirAtomicOp::Add,
        "sub" => HirAtomicOp::Sub,
        "and" => HirAtomicOp::And,
        "or" => HirAtomicOp::Or,
        "xor" => HirAtomicOp::Xor,
        "cas" => HirAtomicOp::Cas,
        "fence" => HirAtomicOp::Fence,
        _ => return None,
    };
    Some((op, ord))
}
