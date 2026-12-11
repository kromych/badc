//! Compile-time `const fn` call interpreter, mutable place updates, block
//! execution, built-in integer const methods, and const pattern matching.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{
    ConstControl, ConstVal, MAX_CONST_DEPTH, MAX_CONST_STEPS, const_vals_equal, decode_const_val,
    eval_int_binop, mask_int, read_const_enum_disc,
};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{FnId, HirReloc};
use crate::rust::sema::Sema;
use crate::rust::span::Span;
use crate::rust::types::*;

impl Sema {
    pub(super) fn lookup_const_local(&self, name: &str) -> Option<(ConstVal, TypeId)> {
        self.const_env.last()?.get(name).cloned()
    }

    pub(super) fn eval_const_fn_call(
        &mut self,
        fid: FnId,
        recv: Option<(ConstVal, TypeId)>,
        args: &[Expr],
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        if self.const_env.len() >= MAX_CONST_DEPTH {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "constant evaluation recursion limit exceeded",
            ));
        }
        let (fn_mod, fn_self, decl) = self.const_fns.get(&fid).cloned().ok_or_else(|| {
            RustError::new(
                Phase::Sema,
                span,
                "function is not `const fn` and cannot be called in constant context",
            )
        })?;
        let Some(body) = decl.body.clone() else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "extern function cannot be called in constant context",
            ));
        };
        let sig = self.fn_sigs[fid.0 as usize].clone();
        if sig.params.len() != decl.params.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "const fn signature not yet resolved",
            ));
        }
        let mut frame: BTreeMap<String, (ConstVal, TypeId)> = BTreeMap::new();
        let mut arg_idx = 0usize;
        for (pi, p) in decl.params.iter().enumerate() {
            let expected_pt = sig.params.get(pi).copied();
            match p {
                FnParam::SelfParam { .. } => {
                    let (rv, rty) = if let Some(r) = recv.clone() {
                        r
                    } else if let Some(a) = args.get(arg_idx) {
                        arg_idx += 1;
                        self.eval_const_expr(a, expected_pt, caller_mod, caller_self)?
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "missing `self` argument in const fn call",
                        ));
                    };
                    frame.insert(String::from("self"), (rv, rty));
                }
                FnParam::Typed { pat, .. } => {
                    let Some(a) = args.get(arg_idx) else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            "too few arguments in const fn call",
                        ));
                    };
                    arg_idx += 1;
                    let (av, aty) =
                        self.eval_const_expr(a, expected_pt, caller_mod, caller_self)?;
                    let final_ty = expected_pt.unwrap_or(aty);
                    let final_val = match av {
                        ConstVal::Int(v) if self.types.is_int(final_ty) => {
                            ConstVal::Int(mask_int(&self.types, final_ty, v))
                        }
                        other => other,
                    };
                    if let PatKind::Ident { name, .. } = &pat.kind {
                        frame.insert(name.clone(), (final_val, final_ty));
                    }
                }
            }
        }
        self.const_env.push(frame);
        let mut steps = 0usize;
        let res = self.eval_const_block(&body, Some(sig.ret), fn_mod, fn_self, &mut steps);
        self.const_env.pop();
        match res? {
            ConstControl::Value(v, t) | ConstControl::Return(v, t) => {
                let rt = sig.ret;
                let v = match v {
                    ConstVal::Int(n) if self.types.is_int(rt) => {
                        ConstVal::Int(mask_int(&self.types, rt, n))
                    }
                    other => other,
                };
                let _ = t;
                Ok((v, rt))
            }
            ConstControl::Break(_, v, _) => Ok((v, sig.ret)),
            ConstControl::Continue(_) => Ok((ConstVal::Unit, sig.ret)),
        }
    }

    pub(crate) fn populate_inline_local_mod(
        &mut self,
        parent_mod: usize,
        file: crate::rust::FileId,
        name: &str,
        items: &[Item],
    ) -> Result<usize, RustError> {
        let sub_id = self.modules.len();
        let crate_root = self.modules[parent_mod].crate_root;
        let prefix = if self.modules[parent_mod].path_prefix.is_empty() {
            String::from(name)
        } else {
            format!("{}::{name}", self.modules[parent_mod].path_prefix)
        };
        self.modules.push(crate::rust::sema::ModuleScope {
            path_prefix: prefix,
            crate_root,
            parent: Some(parent_mod),
            ..Default::default()
        });
        let item_rank = |k: &ItemKind| -> u8 {
            match k {
                ItemKind::Use(_) | ItemKind::ExternCrate { .. } => 0,
                ItemKind::Mod { .. } => 1,
                ItemKind::TypeAlias { .. } => 2,
                ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Union(_) => 3,
                ItemKind::Trait(_) => 4,
                ItemKind::Impl(imp) if imp.trait_path.is_some() => 5,
                ItemKind::Impl(_) => 5,
                ItemKind::Fn(_) => 6,
                ItemKind::Const(_) | ItemKind::Static(_) => 7,
                _ => 8,
            }
        };
        for rank in 0..=7 {
            for it in items {
                if item_rank(&it.kind) != rank {
                    continue;
                }
                match &it.kind {
                    ItemKind::Use(tree) => {
                        self.apply_use_tree(sub_id, &[], tree);
                    }
                    ItemKind::Mod {
                        name: child_name,
                        items: Some(child_items),
                    } => {
                        let cid =
                            self.populate_inline_local_mod(sub_id, file, child_name, child_items)?;
                        self.modules[sub_id]
                            .submodules
                            .insert(child_name.clone(), cid);
                    }
                    ItemKind::TypeAlias {
                        name: aname,
                        generics,
                        ty,
                    } => {
                        if generics.is_empty() {
                            let tid = self.resolve_type(ty, sub_id, None)?;
                            self.modules[sub_id].types.insert(aname.clone(), tid);
                        } else {
                            let gid = crate::rust::sema::generics::GenericTypeId(
                                self.generic_types.len() as u32,
                            );
                            self.generic_types.push(
                                crate::rust::sema::generics::GenericTypeTemplate {
                                    mod_id: sub_id,
                                    name: aname.clone(),
                                    generics: generics.clone(),
                                    repr: Repr::default(),
                                    kind: crate::rust::sema::generics::GenericTypeKind::Alias(
                                        ty.clone(),
                                    ),
                                },
                            );
                            self.modules[sub_id]
                                .generic_types
                                .insert(aname.clone(), gid);
                        }
                    }
                    ItemKind::Struct(s) => {
                        let repr = crate::rust::sema::resolve::parse_repr_attrs(&it.attrs);
                        if s.generics.is_empty() {
                            let mut flist = Vec::new();
                            match &s.kind {
                                StructKind::Unit => {}
                                StructKind::Tuple(tfs) => {
                                    for (i, tf) in tfs.iter().enumerate() {
                                        let ft = self.resolve_type(&tf.ty, sub_id, None)?;
                                        flist.push((format!("{i}"), ft));
                                    }
                                }
                                StructKind::Named(nfs) => {
                                    for nf in nfs {
                                        let ft = self.resolve_type(&nf.ty, sub_id, None)?;
                                        flist.push((nf.name.clone(), ft));
                                    }
                                }
                            }
                            let (fields, size, align) = self.types.layout_fields(&flist, repr);
                            let tid = self.types.push(TypeKind::Struct(StructType {
                                name: s.name.clone(),
                                is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                                repr,
                                fields,
                                size,
                                align,
                            }));
                            self.modules[sub_id].types.insert(s.name.clone(), tid);
                            if !it.attrs.is_empty() {
                                self.synthesize_derives_for(
                                    sub_id,
                                    file,
                                    &it.attrs,
                                    &crate::rust::sema::derive::DeriveDecl::Struct(s.clone()),
                                    Some(tid),
                                );
                            }
                        } else {
                            let gid = crate::rust::sema::generics::GenericTypeId(
                                self.generic_types.len() as u32,
                            );
                            self.generic_types.push(
                                crate::rust::sema::generics::GenericTypeTemplate {
                                    mod_id: sub_id,
                                    name: s.name.clone(),
                                    generics: s.generics.clone(),
                                    repr,
                                    kind: crate::rust::sema::generics::GenericTypeKind::Struct(
                                        s.clone(),
                                    ),
                                },
                            );
                            self.modules[sub_id]
                                .generic_types
                                .insert(s.name.clone(), gid);
                        }
                    }
                    ItemKind::Trait(t) => {
                        let tid = crate::rust::sema::generics::TraitId(self.traits.len() as u32);
                        self.traits
                            .push(crate::rust::sema::generics::TraitTemplate {
                                mod_id: sub_id,
                                file,
                                decl: t.clone(),
                            });
                        self.modules[sub_id].traits.insert(t.name.clone(), tid);
                    }
                    ItemKind::Impl(imp) => {
                        if let Some((tpath, _)) = &imp.trait_path {
                            let trait_id = self.resolve_trait_path(tpath, sub_id);
                            let resolved_target = if imp.generics.is_empty() {
                                self.resolve_type(&imp.target, sub_id, None).ok()
                            } else {
                                None
                            };
                            self.trait_impls
                                .push(crate::rust::sema::generics::TraitImplTemplate {
                                    mod_id: sub_id,
                                    file,
                                    trait_id,
                                    resolved_target,
                                    block: imp.clone(),
                                });
                        } else if !imp.generics.is_empty() {
                            self.generic_impls.push(
                                crate::rust::sema::generics::GenericImplTemplate {
                                    mod_id: sub_id,
                                    file,
                                    block: imp.clone(),
                                },
                            );
                        } else if let Ok(target_ty) = self.resolve_type(&imp.target, sub_id, None) {
                            for sub in &imp.items {
                                if let ItemKind::Fn(f) = &sub.kind
                                    && f.generics.is_empty()
                                {
                                    let fid = self.register_local_fn(
                                        sub_id,
                                        file,
                                        Some(target_ty),
                                        f,
                                        &sub.attrs,
                                    )?;
                                    self.inherent_methods
                                        .insert((target_ty, f.name.clone()), fid);
                                }
                            }
                        }
                    }
                    ItemKind::Fn(f) => {
                        if f.generics.is_empty() {
                            let fid = self.register_local_fn(sub_id, file, None, f, &it.attrs)?;
                            self.modules[sub_id].fns.insert(f.name.clone(), fid);
                        } else {
                            let gfid = crate::rust::sema::generics::GenericFnId(
                                self.generic_fns.len() as u32,
                            );
                            self.generic_fns
                                .push(crate::rust::sema::generics::GenericFnTemplate {
                                    mod_id: sub_id,
                                    file,
                                    name: f.name.clone(),
                                    decl: f.clone(),
                                    attrs: it.attrs.clone(),
                                });
                            self.modules[sub_id]
                                .generic_fns
                                .insert(f.name.clone(), gfid);
                        }
                    }
                    ItemKind::Const(c) => {
                        let cty = self.resolve_type(&c.ty, sub_id, None)?;
                        let (cv, _) = self.eval_const_expr(&c.init, Some(cty), sub_id, None)?;
                        self.modules[sub_id]
                            .consts
                            .insert(c.name.clone(), (cv, cty));
                    }
                    _ => {}
                }
            }
        }
        Ok(sub_id)
    }

    pub(super) fn deref_const_val(&self, cv: &ConstVal, ref_ty: TypeId) -> ConstVal {
        if let ConstVal::GlobalRef(gid) = cv
            && let Some(sv) = self.static_vals.get(gid)
        {
            return sv.clone();
        }
        if let ConstVal::LocalRef { frame, name, .. } = cv
            && let Some(f) = self.const_env.get(*frame)
            && let Some((v, _)) = f.get(name)
        {
            return v.clone();
        }
        let Some(pointee) = self.types.deref_inner(ref_ty) else {
            return cv.clone();
        };
        if let ConstVal::Aggregate { relocs, .. } = cv {
            match relocs.first() {
                Some(HirReloc::Bytes {
                    bytes,
                    addend,
                    sub_relocs,
                    ..
                }) => {
                    let off = (*addend).max(0) as usize;
                    return decode_const_val(&self.types, pointee, off, bytes, sub_relocs);
                }
                Some(HirReloc::Global {
                    target: global,
                    addend,
                    ..
                }) => {
                    if let Some(sv) = self.static_vals.get(global) {
                        let off = (*addend).max(0) as usize;
                        if off == 0 {
                            return sv.clone();
                        }
                        if let Some(g) = self.globals.get(global.0 as usize) {
                            let sz = self.types.size_of(g.ty) as usize;
                            let mut buf = vec![0u8; sz.max(1)];
                            let mut sub_relocs = Vec::new();
                            sv.encode(&self.types, g.ty, 0, &mut buf, &mut sub_relocs);
                            return decode_const_val(&self.types, pointee, off, &buf, &sub_relocs);
                        }
                    }
                }
                _ => {}
            }
        }
        if let ConstVal::Bytes(b) = cv {
            return decode_const_val(&self.types, pointee, 0, b, &[]);
        }
        cv.clone()
    }

    pub(super) fn materialize_const_val(&self, cv: ConstVal, ty: TypeId) -> ConstVal {
        if let ConstVal::LocalRef {
            frame,
            name,
            mutable,
        } = &cv
            && let Some(f) = self.const_env.get(*frame)
            && let Some((inner_v, inner_ty)) = f.get(name)
        {
            let resolved = self.materialize_const_val(inner_v.clone(), *inner_ty);
            let sz = self.types.size_of(*inner_ty) as usize;
            let al = self.types.align_of(*inner_ty).max(1) as usize;
            let mut buf = vec![0u8; sz.max(1)];
            let mut sub_relocs = Vec::new();
            resolved.encode(&self.types, *inner_ty, 0, &mut buf, &mut sub_relocs);
            if self.types.is_fat_ptr(ty)
                && let TypeKind::Array { len, .. } = self.types.get(*inner_ty).clone()
            {
                let mut fat_bytes = vec![0u8; 16];
                fat_bytes[8..16].copy_from_slice(&len.to_le_bytes());
                return ConstVal::Aggregate {
                    bytes: fat_bytes,
                    relocs: vec![HirReloc::Bytes {
                        offset: 0,
                        bytes: buf,
                        align: al,
                        addend: 0,
                        mutable: *mutable,
                        sub_relocs,
                    }],
                };
            }
            return ConstVal::Aggregate {
                bytes: vec![0u8; 8],
                relocs: vec![HirReloc::Bytes {
                    offset: 0,
                    bytes: buf,
                    align: al,
                    addend: 0,
                    mutable: *mutable,
                    sub_relocs,
                }],
            };
        }
        cv
    }

    pub(super) fn write_const_local(&mut self, name: &str, val: ConstVal, ty: TypeId) {
        for frame in self.const_env.iter_mut().rev() {
            if let Some(entry) = frame.get_mut(name) {
                *entry = (val, ty);
                return;
            }
        }
        if let Some(frame) = self.const_env.last_mut() {
            frame.insert(String::from(name), (val, ty));
        }
    }

    pub(super) fn write_const_place(
        &mut self,
        lhs: &Expr,
        val: ConstVal,
        val_ty: TypeId,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(), RustError> {
        match &lhs.kind {
            ExprKind::Path { segs, .. } if segs.len() == 1 => {
                self.write_const_local(&segs[0], val, val_ty);
                Ok(())
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let (ptr_v, _ptr_ty) = self.eval_const_expr(inner, None, mod_id, self_ty)?;
                if let ConstVal::LocalRef { frame, name, .. } = ptr_v
                    && let Some(f) = self.const_env.get_mut(frame)
                    && let Some(entry) = f.get_mut(&name)
                {
                    let ety = entry.1;
                    *entry = (val, ety);
                }
                Ok(())
            }
            ExprKind::Index { base, index } => {
                let (iv, _) = self.eval_const_expr(index, Some(TY_USIZE), mod_id, self_ty)?;
                let Some(idx) = iv.as_i128().map(|n| n as usize) else {
                    return Ok(());
                };
                if let ExprKind::Path { segs, .. } = &base.kind
                    && segs.len() == 1
                {
                    let found = self
                        .const_env
                        .iter()
                        .enumerate()
                        .rev()
                        .find_map(|(fi, f)| f.get(&segs[0]).map(|v| (fi, v.clone())));
                    if let Some((fi, (mut bv, bty))) = found {
                        let inner_ty = match self.types.get(bty).clone() {
                            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => inner,
                            _ => bty,
                        };
                        let elem_ty = match self.types.get(inner_ty) {
                            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                            _ => None,
                        };
                        if let Some(et) = elem_ty {
                            let esz = self.types.size_of(et) as usize;
                            let off = idx * esz;
                            let val_mat = self.materialize_const_val(val, et);
                            if let ConstVal::LocalRef { frame, name, .. } = bv {
                                if let Some(f) = self.const_env.get_mut(frame)
                                    && let Some((ConstVal::Aggregate { bytes, relocs }, _)) =
                                        f.get_mut(&name)
                                    && off + esz <= bytes.len()
                                {
                                    val_mat.encode(
                                        &self.types,
                                        et,
                                        off,
                                        &mut bytes[off..off + esz],
                                        relocs,
                                    );
                                }
                                return Ok(());
                            }
                            if let ConstVal::Aggregate {
                                ref mut bytes,
                                ref mut relocs,
                            } = bv
                            {
                                if matches!(
                                    self.types.get(bty),
                                    TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                                ) {
                                    if let Some(HirReloc::Bytes {
                                        bytes: rb,
                                        sub_relocs,
                                        ..
                                    }) = relocs.first_mut()
                                        && off + esz <= rb.len()
                                    {
                                        val_mat.encode(
                                            &self.types,
                                            et,
                                            off,
                                            &mut rb[off..off + esz],
                                            sub_relocs,
                                        );
                                    }
                                } else if off + esz <= bytes.len() {
                                    val_mat.encode(
                                        &self.types,
                                        et,
                                        off,
                                        &mut bytes[off..off + esz],
                                        relocs,
                                    );
                                }
                            }
                            if let Some(f) = self.const_env.get_mut(fi) {
                                f.insert(segs[0].clone(), (bv, bty));
                            }
                        }
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn bind_const_call_generics_and_args(
        &mut self,
        impl_generics: &[GenericParam],
        initial_subst: crate::rust::sema::generics::SubstEnv,
        callee_mod: usize,
        callee_self: Option<TypeId>,
        decl: &FnDecl,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected_target: Option<(&TypeExpr, TypeId, bool /*impl_only*/)>,
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<
        (
            crate::rust::sema::generics::SubstEnv,
            Vec<(ConstVal, TypeId)>,
        ),
        RustError,
    > {
        let mut inf_types = initial_subst.types;
        let mut inf_consts = initial_subst.consts;
        for (gp, ga) in decl.generics.iter().zip(ty_args.iter()) {
            match (gp, ga) {
                (GenericParam::Type { name, .. }, GenericArg::Type(te)) => {
                    if !matches!(te.kind, TypeExprKind::Infer) {
                        let tid = self.resolve_type(te, caller_mod, caller_self)?;
                        inf_types.insert(name.clone(), tid);
                    }
                }
                (GenericParam::Const { name, ty, .. }, arg) => {
                    let cty = self.resolve_type(ty, callee_mod, callee_self)?;
                    let val =
                        self.eval_generic_const_arg(arg, cty, caller_mod, caller_self, span)?;
                    inf_consts.insert(name.clone(), (val, cty));
                }
                _ => {}
            }
        }
        let mut all_generics = impl_generics.to_vec();
        all_generics.extend(decl.generics.iter().cloned());
        if let Some((exp_te, exp_ty, impl_only)) = expected_target {
            let gen_slice = if impl_only {
                impl_generics
            } else {
                &all_generics[..]
            };
            self.unify_type_expr(
                exp_te,
                exp_ty,
                gen_slice,
                &mut inf_types,
                &mut inf_consts,
                callee_mod,
                callee_self,
            );
        }
        let typed_params: Vec<&TypeExpr> = decl
            .params
            .iter()
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty),
                _ => None,
            })
            .collect();
        let mut arg_vals = Vec::with_capacity(args.len());
        for (a, pte) in args.iter().zip(typed_params.iter()) {
            let (av, aty) = self.eval_const_expr(a, None, caller_mod, caller_self)?;
            self.unify_type_expr(
                pte,
                aty,
                &all_generics,
                &mut inf_types,
                &mut inf_consts,
                callee_mod,
                callee_self,
            );
            arg_vals.push((av, aty));
        }
        Ok((
            crate::rust::sema::generics::SubstEnv {
                types: inf_types,
                consts: inf_consts,
            },
            arg_vals,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_generic_const_method_call(
        &mut self,
        impl_generics: &[GenericParam],
        imp_subst: crate::rust::sema::generics::SubstEnv,
        parent_ty: TypeId,
        imp_mod: usize,
        decl: &FnDecl,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected_ty: Option<TypeId>,
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        let exp_target = expected_ty
            .zip(decl.ret.as_ref())
            .map(|(exp, ret_te)| (ret_te, exp, false));
        let (subst, arg_vals) = self.bind_const_call_generics_and_args(
            impl_generics,
            imp_subst,
            imp_mod,
            Some(parent_ty),
            decl,
            ty_args,
            args,
            exp_target,
            caller_mod,
            caller_self,
            span,
        )?;
        self.eval_const_fn_decl_with_vals(
            imp_mod,
            Some(parent_ty),
            decl,
            Some(subst),
            None,
            arg_vals,
            span,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_generic_const_assoc_call(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        imp_mod: usize,
        decl: &FnDecl,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected_ty: Option<TypeId>,
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        let exp_target = expected_ty.map(|exp| (impl_target, exp, true));
        let (subst, arg_vals) = self.bind_const_call_generics_and_args(
            impl_generics,
            crate::rust::sema::generics::SubstEnv::default(),
            imp_mod,
            None,
            decl,
            ty_args,
            args,
            exp_target,
            caller_mod,
            caller_self,
            span,
        )?;
        self.push_subst(subst.clone());
        let target_res = self.resolve_type(impl_target, imp_mod, None);
        self.pop_subst();
        let target_ty = target_res?;
        self.eval_const_fn_decl_with_vals(
            imp_mod,
            Some(target_ty),
            decl,
            Some(subst),
            None,
            arg_vals,
            span,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_fn_decl(
        &mut self,
        fn_mod: usize,
        fn_self: Option<TypeId>,
        decl: &FnDecl,
        subst: Option<crate::rust::sema::generics::SubstEnv>,
        recv: Option<(ConstVal, TypeId)>,
        args: &[Expr],
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        let mut arg_vals = Vec::with_capacity(args.len());
        for a in args {
            arg_vals.push(self.eval_const_expr(a, None, caller_mod, caller_self)?);
        }
        self.eval_const_fn_decl_with_vals(fn_mod, fn_self, decl, subst, recv, arg_vals, span)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_fn_decl_with_vals(
        &mut self,
        fn_mod: usize,
        fn_self: Option<TypeId>,
        decl: &FnDecl,
        subst: Option<crate::rust::sema::generics::SubstEnv>,
        recv: Option<(ConstVal, TypeId)>,
        arg_vals: Vec<(ConstVal, TypeId)>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        if self.const_env.len() >= MAX_CONST_DEPTH {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "constant evaluation recursion limit exceeded",
            ));
        }
        let Some(body) = decl.body.clone() else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "extern function cannot be called in constant context",
            ));
        };
        let pushed_subst = subst.is_some();
        if let Some(s) = subst {
            self.push_subst(s);
        }
        let res = (|| -> Result<(ConstVal, TypeId), RustError> {
            let ret_ty = match &decl.ret {
                Some(rt) => self.resolve_type(rt, fn_mod, fn_self)?,
                None => TY_UNIT,
            };
            let mut frame: BTreeMap<String, (ConstVal, TypeId)> = BTreeMap::new();
            let mut arg_idx = 0usize;
            for p in &decl.params {
                match p {
                    FnParam::SelfParam { .. } => {
                        let (rv, rty) = if let Some(r) = recv.clone() {
                            r
                        } else if let Some(a) = arg_vals.get(arg_idx) {
                            arg_idx += 1;
                            a.clone()
                        } else {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "missing `self` argument in const fn call",
                            ));
                        };
                        frame.insert(String::from("self"), (rv, rty));
                    }
                    FnParam::Typed { pat, ty, .. } => {
                        let Some((av, aty)) = arg_vals.get(arg_idx).cloned() else {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "too few arguments in const fn call",
                            ));
                        };
                        arg_idx += 1;
                        let final_ty = self.resolve_type(ty, fn_mod, fn_self).unwrap_or(aty);
                        let final_val = match av {
                            ConstVal::Int(v) if self.types.is_int(final_ty) => {
                                ConstVal::Int(mask_int(&self.types, final_ty, v))
                            }
                            other => other,
                        };
                        if let PatKind::Ident { name, .. } = &pat.kind {
                            frame.insert(name.clone(), (final_val, final_ty));
                        }
                    }
                }
            }
            self.const_env.push(frame);
            let mut steps = 0usize;
            let eval = self.eval_const_block(&body, Some(ret_ty), fn_mod, fn_self, &mut steps);
            self.const_env.pop();
            match eval? {
                ConstControl::Value(v, _) | ConstControl::Return(v, _) => {
                    let v = match v {
                        ConstVal::Int(n) if self.types.is_int(ret_ty) => {
                            ConstVal::Int(mask_int(&self.types, ret_ty, n))
                        }
                        other => other,
                    };
                    Ok((v, ret_ty))
                }
                ConstControl::Break(_, v, _) => Ok((v, ret_ty)),
                ConstControl::Continue(_) => Ok((ConstVal::Unit, ret_ty)),
            }
        })();
        if pushed_subst {
            self.pop_subst();
        }
        res
    }

    pub(super) fn eval_const_block(
        &mut self,
        block: &Block,
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
        steps: &mut usize,
    ) -> Result<ConstControl, RustError> {
        let mut active_mod = mod_id;
        let has_items = block
            .stmts
            .iter()
            .any(|s| matches!(s.kind, StmtKind::Item(_)));
        if has_items {
            let blk_mod = self.modules.len();
            let crate_root = self.modules[mod_id].crate_root;
            self.modules.push(crate::rust::sema::ModuleScope {
                path_prefix: self.modules[mod_id].path_prefix.clone(),
                crate_root,
                parent: Some(mod_id),
                ..Default::default()
            });
            active_mod = blk_mod;
        }
        for st in &block.stmts {
            *steps += 1;
            if *steps > MAX_CONST_STEPS {
                return Err(RustError::new(
                    Phase::Sema,
                    st.span,
                    "constant evaluation step limit exceeded",
                ));
            }
            match &st.kind {
                StmtKind::Let { pat, ty, init, .. } => {
                    let ann = match ty {
                        Some(t) if !matches!(t.kind, TypeExprKind::Infer) => {
                            Some(self.resolve_type(t, active_mod, self_ty)?)
                        }
                        _ => None,
                    };
                    if let Some(ie) = init {
                        let (v, t) = self.eval_const_expr(ie, ann, active_mod, self_ty)?;
                        if let PatKind::Ident { name, .. } = &pat.kind
                            && let Some(frame) = self.const_env.last_mut()
                        {
                            frame.insert(name.clone(), (v, ann.unwrap_or(t)));
                        }
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    match self.eval_const_stmt_expr(expr, None, active_mod, self_ty, steps)? {
                        ConstControl::Value(_, _) => {}
                        ctrl => return Ok(ctrl),
                    }
                }
                StmtKind::Item(it) => match &it.kind {
                    ItemKind::Mod {
                        name,
                        items: Some(inner),
                    } => {
                        let cid = self.populate_inline_local_mod(
                            active_mod,
                            crate::rust::FileId(0),
                            name,
                            inner,
                        )?;
                        self.modules[active_mod]
                            .submodules
                            .insert(name.clone(), cid);
                    }
                    ItemKind::Const(c) => {
                        let cty = self.resolve_type(&c.ty, active_mod, self_ty)?;
                        let (cv, _) =
                            self.eval_const_expr(&c.init, Some(cty), active_mod, self_ty)?;
                        self.modules[active_mod]
                            .consts
                            .insert(c.name.clone(), (cv, cty));
                    }
                    ItemKind::Struct(s) if s.generics.is_empty() => {
                        let repr = crate::rust::sema::resolve::parse_repr_attrs(&it.attrs);
                        let mut flist = Vec::new();
                        match &s.kind {
                            StructKind::Unit => {}
                            StructKind::Tuple(tfs) => {
                                for (i, tf) in tfs.iter().enumerate() {
                                    let ft = self.resolve_type(&tf.ty, active_mod, self_ty)?;
                                    flist.push((format!("{i}"), ft));
                                }
                            }
                            StructKind::Named(nfs) => {
                                for nf in nfs {
                                    let ft = self.resolve_type(&nf.ty, active_mod, self_ty)?;
                                    flist.push((nf.name.clone(), ft));
                                }
                            }
                        }
                        let (fields, size, align) = self.types.layout_fields(&flist, repr);
                        let tid = self.types.push(TypeKind::Struct(StructType {
                            name: s.name.clone(),
                            is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                            repr,
                            fields,
                            size,
                            align,
                        }));
                        self.modules[active_mod].types.insert(s.name.clone(), tid);
                    }
                    ItemKind::TypeAlias { name, generics, ty } if generics.is_empty() => {
                        let tid = self.resolve_type(ty, active_mod, self_ty)?;
                        self.modules[active_mod].types.insert(name.clone(), tid);
                    }
                    ItemKind::Use(tree) => {
                        self.apply_use_tree(active_mod, &[], tree);
                    }
                    ItemKind::Trait(t) => {
                        let tid = crate::rust::sema::generics::TraitId(self.traits.len() as u32);
                        self.traits
                            .push(crate::rust::sema::generics::TraitTemplate {
                                mod_id: active_mod,
                                file: crate::rust::FileId(0),
                                decl: t.clone(),
                            });
                        self.modules[active_mod].traits.insert(t.name.clone(), tid);
                    }
                    ItemKind::Impl(imp) => {
                        if let Some((tpath, _)) = &imp.trait_path {
                            let trait_id = self.resolve_trait_path(tpath, active_mod);
                            let resolved_target = if imp.generics.is_empty() {
                                self.resolve_type(&imp.target, active_mod, self_ty).ok()
                            } else {
                                None
                            };
                            self.trait_impls
                                .push(crate::rust::sema::generics::TraitImplTemplate {
                                    mod_id: active_mod,
                                    file: crate::rust::FileId(0),
                                    trait_id,
                                    resolved_target,
                                    block: imp.clone(),
                                });
                        } else if !imp.generics.is_empty() {
                            self.generic_impls.push(
                                crate::rust::sema::generics::GenericImplTemplate {
                                    mod_id: active_mod,
                                    file: crate::rust::FileId(0),
                                    block: imp.clone(),
                                },
                            );
                        }
                    }
                    _ => {}
                },
            }
        }
        if let Some(tail) = &block.tail {
            self.eval_const_stmt_expr(tail, expected_ty, active_mod, self_ty, steps)
                .map(|c| match c {
                    ConstControl::Value(v, t) => {
                        if let Some(et) = expected_ty
                            && let ConstVal::Int(n) = v
                            && self.types.is_int(et)
                        {
                            ConstControl::Value(ConstVal::Int(mask_int(&self.types, et, n)), et)
                        } else {
                            ConstControl::Value(v, t)
                        }
                    }
                    other => other,
                })
        } else {
            Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
        }
    }

    pub(super) fn eval_const_stmt_expr(
        &mut self,
        expr: &Expr,
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
        steps: &mut usize,
    ) -> Result<ConstControl, RustError> {
        *steps += 1;
        if *steps > MAX_CONST_STEPS {
            return Err(RustError::new(
                Phase::Sema,
                expr.span,
                "constant evaluation step limit exceeded",
            ));
        }
        match &expr.kind {
            ExprKind::Return { value } => {
                let (v, t) = match value {
                    Some(e) => self.eval_const_expr(e, expected_ty, mod_id, self_ty)?,
                    None => (ConstVal::Unit, TY_UNIT),
                };
                Ok(ConstControl::Return(v, t))
            }
            ExprKind::Break { label, value } => {
                let (v, t) = match value {
                    Some(e) => self.eval_const_expr(e, expected_ty, mod_id, self_ty)?,
                    None => (ConstVal::Unit, TY_UNIT),
                };
                Ok(ConstControl::Break(label.clone(), v, t))
            }
            ExprKind::Continue { label } => Ok(ConstControl::Continue(label.clone())),
            ExprKind::Assign { lhs, rhs } => {
                let (rv, rt) = self.eval_const_expr(rhs, None, mod_id, self_ty)?;
                self.write_const_place(lhs, rv, rt, mod_id, self_ty)?;
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                let (lv, lty) = self.eval_const_expr(lhs, None, mod_id, self_ty)?;
                let (rv, _) = self.eval_const_expr(rhs, Some(lty), mod_id, self_ty)?;
                if let (ConstVal::Int(a), ConstVal::Int(b)) = (lv, rv) {
                    let signed = self.types.is_signed_int(lty);
                    let (nv, nty) = eval_int_binop(*op, a, b, signed, &self.types, lty, expr.span)?;
                    self.write_const_place(lhs, nv, nty, mod_id, self_ty)?;
                }
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                let (cv, _) = self.eval_const_expr(cond, Some(TY_BOOL), mod_id, self_ty)?;
                if matches!(cv, ConstVal::Bool(true)) {
                    self.eval_const_block(then_blk, expected_ty, mod_id, self_ty, steps)
                } else if let Some(ee) = else_expr {
                    self.eval_const_stmt_expr(ee, expected_ty, mod_id, self_ty, steps)
                } else {
                    Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
                }
            }
            ExprKind::While { label, cond, body } => {
                loop {
                    let (cv, _) = self.eval_const_expr(cond, Some(TY_BOOL), mod_id, self_ty)?;
                    if !matches!(cv, ConstVal::Bool(true)) {
                        break;
                    }
                    match self.eval_const_block(body, None, mod_id, self_ty, steps)? {
                        ConstControl::Value(_, _) => {}
                        ConstControl::Continue(lbl) => {
                            if lbl.is_some() && lbl != *label {
                                return Ok(ConstControl::Continue(lbl));
                            }
                        }
                        ConstControl::Break(lbl, v, t) => {
                            if lbl.is_none() || lbl == *label {
                                break;
                            }
                            return Ok(ConstControl::Break(lbl, v, t));
                        }
                        ret @ ConstControl::Return(_, _) => return Ok(ret),
                    }
                }
                Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
            }
            ExprKind::Loop { label, body } => loop {
                *steps += 1;
                if *steps > 200_000 {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "const evaluation exceeded step limit",
                    ));
                }
                match self.eval_const_block(body, expected_ty, mod_id, self_ty, steps)? {
                    ConstControl::Value(_, _) => {}
                    ConstControl::Continue(lbl) => {
                        if lbl.is_some() && lbl != *label {
                            return Ok(ConstControl::Continue(lbl));
                        }
                    }
                    ConstControl::Break(lbl, v, t) => {
                        if lbl.is_none() || lbl == *label {
                            return Ok(ConstControl::Value(v, t));
                        }
                        return Ok(ConstControl::Break(lbl, v, t));
                    }
                    ret @ ConstControl::Return(_, _) => return Ok(ret),
                }
            },
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                let (sv, sty) = self.eval_const_expr(scrutinee, None, mod_id, self_ty)?;
                let mut bindings: Vec<(String, ConstVal, TypeId)> = Vec::new();
                if self.match_const_pat(pat, &sv, sty, mod_id, self_ty, &mut bindings)? {
                    let saved: Vec<(String, Option<(ConstVal, TypeId)>)> = bindings
                        .iter()
                        .map(|(n, v, t)| {
                            let prev = self
                                .const_env
                                .last_mut()
                                .and_then(|f| f.insert(n.clone(), (v.clone(), *t)));
                            (n.clone(), prev)
                        })
                        .collect();
                    let res = self.eval_const_block(then_blk, expected_ty, mod_id, self_ty, steps);
                    if let Some(frame) = self.const_env.last_mut() {
                        for (n, prev) in saved {
                            match prev {
                                Some(v) => {
                                    frame.insert(n, v);
                                }
                                None => {
                                    frame.remove(&n);
                                }
                            }
                        }
                    }
                    res
                } else if let Some(ee) = else_expr {
                    self.eval_const_stmt_expr(ee, expected_ty, mod_id, self_ty, steps)
                } else {
                    Ok(ConstControl::Value(ConstVal::Unit, TY_UNIT))
                }
            }
            ExprKind::Block { label, block, .. } => {
                match self.eval_const_block(block, expected_ty, mod_id, self_ty, steps)? {
                    ConstControl::Break(lbl, v, t) if label.is_some() && lbl == *label => {
                        Ok(ConstControl::Value(v, t))
                    }
                    other => Ok(other),
                }
            }
            ExprKind::ConstBlock(block) => {
                self.eval_const_block(block, expected_ty, mod_id, self_ty, steps)
            }
            ExprKind::Match { scrutinee, arms } => self.eval_const_match(
                scrutinee,
                arms,
                expected_ty,
                mod_id,
                self_ty,
                expr.span,
                steps,
            ),
            _ => {
                let (v, t) = self.eval_const_expr(expr, expected_ty, mod_id, self_ty)?;
                Ok(ConstControl::Value(v, t))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_generic_const_fn_call(
        &mut self,
        fn_mod: usize,
        decl: &FnDecl,
        ty_args: &[GenericArg],
        args: &[Expr],
        expected_ty: Option<TypeId>,
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        let exp_target = expected_ty
            .zip(decl.ret.as_ref())
            .map(|(exp, ret_te)| (ret_te, exp, false));
        let (subst, arg_vals) = self.bind_const_call_generics_and_args(
            &[],
            crate::rust::sema::generics::SubstEnv::default(),
            fn_mod,
            None,
            decl,
            ty_args,
            args,
            exp_target,
            caller_mod,
            caller_self,
            span,
        )?;
        self.eval_const_fn_decl_with_vals(fn_mod, None, decl, Some(subst), None, arg_vals, span)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_int_method(
        &mut self,
        iv: i128,
        rty: TypeId,
        method: &str,
        args: &[Expr],
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
    ) -> Result<Option<(ConstVal, TypeId)>, RustError> {
        let Some(ik) = self.types.int_kind(rty) else {
            return Ok(None);
        };
        let signed = self.types.is_signed_int(rty);
        let bits = (self.types.size_of(rty) * 8) as u32;
        let bit_mask: u128 = if bits >= 128 {
            u128::MAX
        } else {
            (1u128 << bits) - 1
        };
        let uv = (iv as u128) & bit_mask;
        let eval_arg = |this: &mut Self, idx: usize, exp: TypeId| -> Result<i128, RustError> {
            let (av, _) = this.eval_const_expr(&args[idx], Some(exp), mod_id, self_ty)?;
            av.as_i128().ok_or_else(|| {
                RustError::new(
                    Phase::Sema,
                    span,
                    "expected integer argument in const method",
                )
            })
        };
        match (method, args.len()) {
            ("wrapping_add", 1) => {
                let b = eval_arg(self, 0, rty)?;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_add(b))),
                    rty,
                )))
            }
            ("wrapping_sub", 1) => {
                let b = eval_arg(self, 0, rty)?;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_sub(b))),
                    rty,
                )))
            }
            ("wrapping_mul", 1) => {
                let b = eval_arg(self, 0, rty)?;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_mul(b))),
                    rty,
                )))
            }
            ("wrapping_neg", 0) => Ok(Some((
                ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_neg())),
                rty,
            ))),
            ("wrapping_shl", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) & (bits - 1);
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_shl(s))),
                    rty,
                )))
            }
            ("wrapping_shr", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) & (bits - 1);
                let out = if signed {
                    iv.wrapping_shr(s)
                } else {
                    (uv >> s) as i128
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, out)), rty)))
            }
            ("saturating_add", 1) | ("saturating_sub", 1) | ("saturating_mul", 1) => {
                let b = eval_arg(self, 0, rty)?;
                let (min_v, max_v) = if signed {
                    if bits == 128 {
                        (i128::MIN, i128::MAX)
                    } else {
                        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
                    }
                } else {
                    (0i128, bit_mask as i128)
                };
                let res = if !signed && bits == 128 {
                    let bu = b as u128;
                    let r = match method {
                        "saturating_add" => uv.saturating_add(bu),
                        "saturating_sub" => uv.saturating_sub(bu),
                        _ => uv.saturating_mul(bu),
                    };
                    r as i128
                } else {
                    let r = match method {
                        "saturating_add" => iv.saturating_add(b),
                        "saturating_sub" => iv.saturating_sub(b),
                        _ => iv.saturating_mul(b),
                    };
                    r.clamp(min_v, max_v)
                };
                Ok(Some((ConstVal::Int(mask_int(&self.types, rty, res)), rty)))
            }
            ("rotate_left", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) % bits;
                let r = if s == 0 {
                    uv
                } else {
                    ((uv << s) | (uv >> (bits - s))) & bit_mask
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("rotate_right", 1) => {
                let s = (eval_arg(self, 0, TY_U32)? as u32) % bits;
                let r = if s == 0 {
                    uv
                } else {
                    ((uv >> s) | (uv << (bits - s))) & bit_mask
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("count_ones", 0) => Ok(Some((ConstVal::Int(i128::from(uv.count_ones())), TY_U32))),
            ("count_zeros", 0) => Ok(Some((
                ConstVal::Int(i128::from(bits - uv.count_ones())),
                TY_U32,
            ))),
            ("leading_zeros", 0) => {
                let lz = if uv == 0 {
                    bits
                } else {
                    uv.leading_zeros() - (128 - bits)
                };
                Ok(Some((ConstVal::Int(i128::from(lz)), TY_U32)))
            }
            ("trailing_zeros", 0) => {
                let tz = if uv == 0 { bits } else { uv.trailing_zeros() };
                Ok(Some((ConstVal::Int(i128::from(tz)), TY_U32)))
            }
            ("swap_bytes", 0) => {
                let nb = (bits / 8) as usize;
                let mut b = uv.to_le_bytes();
                b[..nb].reverse();
                let r = u128::from_le_bytes(b) & bit_mask;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("reverse_bits", 0) => {
                let r = uv.reverse_bits() >> (128 - bits);
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("to_le", 0) | ("from_le", 0) => Ok(Some((ConstVal::Int(iv), rty))),
            ("to_be", 0) | ("from_be", 0) => {
                let nb = (bits / 8) as usize;
                let mut b = uv.to_le_bytes();
                b[..nb].reverse();
                let r = u128::from_le_bytes(b) & bit_mask;
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, rty, r as i128)),
                    rty,
                )))
            }
            ("abs", 0) if signed => Ok(Some((
                ConstVal::Int(mask_int(&self.types, rty, iv.wrapping_abs())),
                rty,
            ))),
            ("unsigned_abs", 0) if signed => {
                let uty = match ik {
                    IntKind::I8 => TY_U8,
                    IntKind::I16 => TY_U16,
                    IntKind::I32 => TY_U32,
                    IntKind::I64 => TY_U64,
                    IntKind::I128 => TY_U128,
                    IntKind::Isize => TY_USIZE,
                    _ => rty,
                };
                Ok(Some((
                    ConstVal::Int(mask_int(&self.types, uty, iv.unsigned_abs() as i128)),
                    uty,
                )))
            }
            ("ilog2", 0) => {
                if (signed && iv <= 0) || (!signed && uv == 0) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "argument of integer logarithm must be positive",
                    ));
                }
                let val = if signed { iv as u128 } else { uv };
                Ok(Some((ConstVal::Int(i128::from(val.ilog2())), TY_U32)))
            }
            ("ilog10", 0) => {
                if (signed && iv <= 0) || (!signed && uv == 0) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "argument of integer logarithm must be positive",
                    ));
                }
                let val = if signed { iv as u128 } else { uv };
                Ok(Some((ConstVal::Int(i128::from(val.ilog10())), TY_U32)))
            }
            ("ilog", 1) => {
                let base_i = eval_arg(self, 0, rty)?;
                let base = if signed {
                    base_i as u128
                } else {
                    mask_int(&self.types, rty, base_i) as u128
                };
                if (signed && (iv <= 0 || base_i < 2)) || (!signed && (uv == 0 || base < 2)) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "invalid argument to integer logarithm",
                    ));
                }
                let val = if signed { iv as u128 } else { uv };
                Ok(Some((ConstVal::Int(i128::from(val.ilog(base))), TY_U32)))
            }
            ("pow", 1) => {
                let exp = eval_arg(self, 0, TY_U32)? as u32;
                let mut res = 1i128;
                let mut base = iv;
                let mut e = exp;
                while e > 0 {
                    if e & 1 != 0 {
                        res = mask_int(&self.types, rty, res.wrapping_mul(base));
                    }
                    base = mask_int(&self.types, rty, base.wrapping_mul(base));
                    e >>= 1;
                }
                Ok(Some((ConstVal::Int(res), rty)))
            }
            ("to_le_bytes", 0) | ("to_be_bytes", 0) | ("to_ne_bytes", 0) => {
                let nb = (bits / 8) as usize;
                let mut bytes = uv.to_le_bytes()[..nb].to_vec();
                if method == "to_be_bytes" {
                    bytes.reverse();
                }
                let arr_ty = self.types.intern_array(TY_U8, nb as u64);
                Ok(Some((
                    ConstVal::Aggregate {
                        bytes,
                        relocs: Vec::new(),
                    },
                    arr_ty,
                )))
            }
            _ => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
        steps: &mut usize,
    ) -> Result<ConstControl, RustError> {
        let (sv, sty) = self.eval_const_expr(scrutinee, None, mod_id, self_ty)?;
        for arm in arms {
            let mut bindings: Vec<(String, ConstVal, TypeId)> = Vec::new();
            if self.match_const_pat(&arm.pat, &sv, sty, mod_id, self_ty, &mut bindings)? {
                let saved: Vec<(String, Option<(ConstVal, TypeId)>)> = bindings
                    .iter()
                    .map(|(n, v, t)| {
                        let prev = self
                            .const_env
                            .last_mut()
                            .and_then(|f| f.insert(n.clone(), (v.clone(), *t)));
                        (n.clone(), prev)
                    })
                    .collect();
                let guard_ok = if let Some(g) = &arm.guard {
                    let (gv, _) = self.eval_const_expr(g, Some(TY_BOOL), mod_id, self_ty)?;
                    matches!(gv, ConstVal::Bool(true))
                } else {
                    true
                };
                if guard_ok {
                    let res =
                        self.eval_const_stmt_expr(&arm.body, expected_ty, mod_id, self_ty, steps);
                    if let Some(f) = self.const_env.last_mut() {
                        for (n, prev) in saved.into_iter().rev() {
                            match prev {
                                Some(p) => {
                                    f.insert(n, p);
                                }
                                None => {
                                    f.remove(&n);
                                }
                            }
                        }
                    }
                    return res;
                }
                if let Some(f) = self.const_env.last_mut() {
                    for (n, prev) in saved.into_iter().rev() {
                        match prev {
                            Some(p) => {
                                f.insert(n, p);
                            }
                            None => {
                                f.remove(&n);
                            }
                        }
                    }
                }
            }
        }
        Err(RustError::new(
            Phase::Sema,
            span,
            "non-exhaustive match in constant expression",
        ))
    }

    pub(super) fn match_const_pat(
        &mut self,
        pat: &Pat,
        val: &ConstVal,
        ty: TypeId,
        mod_id: usize,
        self_ty: Option<TypeId>,
        bindings: &mut Vec<(String, ConstVal, TypeId)>,
    ) -> Result<bool, RustError> {
        // Auto-deref references for non-ref, non-wildcard, non-binding patterns.
        if let TypeKind::Ref { inner, .. } = self.types.get(ty).clone()
            && !self.types.is_unsized(inner)
            && !matches!(
                pat.kind,
                PatKind::Wildcard | PatKind::Ident { .. } | PatKind::Ref { .. } | PatKind::Or(_)
            )
        {
            let dv = self.deref_const_val(val, ty);
            return self.match_const_pat(pat, &dv, inner, mod_id, self_ty, bindings);
        }
        match &pat.kind {
            PatKind::Wildcard => Ok(true),
            PatKind::Ident {
                is_mut,
                by_ref,
                name,
                subpat,
            } => {
                if !is_mut && !by_ref && subpat.is_none() {
                    if let Some((cv, _)) =
                        self.resolve_const_path(core::slice::from_ref(name), mod_id, self_ty)
                    {
                        return Ok(const_vals_equal(&self.types, val, &cv, ty));
                    }
                    if let TypeKind::Enum(e) = self.types.get(ty).clone()
                        && let Some(v) = e.variants.iter().find(|v| v.name == *name)
                    {
                        let disc = read_const_enum_disc(&self.types, val, ty);
                        return Ok(disc == Some(v.discriminant));
                    }
                }
                if let Some(sp) = subpat
                    && !self.match_const_pat(sp, val, ty, mod_id, self_ty, bindings)?
                {
                    return Ok(false);
                }
                bindings.push((name.clone(), val.clone(), ty));
                Ok(true)
            }
            PatKind::Lit(lp) => match lp {
                LitPat::Int { neg, value, .. } => {
                    let lv = if *neg {
                        -(*value as i128)
                    } else {
                        *value as i128
                    };
                    Ok(val.as_i128() == Some(mask_int(&self.types, ty, lv)))
                }
                LitPat::Bool(b) => Ok(matches!(val, ConstVal::Bool(v) if v == b)),
                LitPat::Char(c) => Ok(val.as_i128() == Some(i128::from(*c as u32))),
                LitPat::Byte(b) => Ok(val.as_i128() == Some(i128::from(*b))),
                LitPat::Float { neg, value, .. } => {
                    let lf = if *neg { -*value } else { *value };
                    Ok(matches!(val, ConstVal::Float(f) if *f == lf))
                }
                LitPat::Str(s) => Ok(matches!(val, ConstVal::Str(v) if v == s)),
                LitPat::ByteStr(bs) => Ok(matches!(
                    val,
                    ConstVal::Bytes(v) if v == bs
                ) || matches!(
                    val,
                    ConstVal::Aggregate { bytes, relocs } if relocs.is_empty() && bytes == bs
                )),
            },
            PatKind::Range { lo, hi, inclusive } => {
                let Some(v) = val.as_i128() else {
                    return Ok(false);
                };
                let signed = self.types.is_signed_int(ty);
                let lo_ok = match lo {
                    Some(le) => {
                        let (lv, _) = self.eval_const_expr(le, Some(ty), mod_id, self_ty)?;
                        let Some(ln) = lv.as_i128() else {
                            return Ok(false);
                        };
                        if signed {
                            v >= ln
                        } else {
                            (v as u128) >= (ln as u128)
                        }
                    }
                    None => true,
                };
                let hi_ok = match hi {
                    Some(he) => {
                        let (hv, _) = self.eval_const_expr(he, Some(ty), mod_id, self_ty)?;
                        let Some(hn) = hv.as_i128() else {
                            return Ok(false);
                        };
                        if *inclusive {
                            if signed {
                                v <= hn
                            } else {
                                (v as u128) <= (hn as u128)
                            }
                        } else if signed {
                            v < hn
                        } else {
                            (v as u128) < (hn as u128)
                        }
                    }
                    None => true,
                };
                Ok(lo_ok && hi_ok)
            }
            PatKind::Path(segs) => {
                if let Some((cv, _)) = self.resolve_const_path(segs, mod_id, self_ty) {
                    return Ok(const_vals_equal(&self.types, val, &cv, ty));
                }
                if let TypeKind::Enum(e) = self.types.get(ty).clone()
                    && let Some(last) = segs.last()
                    && let Some(v) = e.variants.iter().find(|v| v.name == *last)
                {
                    return Ok(read_const_enum_disc(&self.types, val, ty) == Some(v.discriminant));
                }
                Ok(false)
            }
            PatKind::Or(alts) => {
                for a in alts {
                    let mark = bindings.len();
                    if self.match_const_pat(a, val, ty, mod_id, self_ty, bindings)? {
                        return Ok(true);
                    }
                    bindings.truncate(mark);
                }
                Ok(false)
            }
            PatKind::Ref { inner, .. } => {
                let pointee = self.types.deref_inner(ty).unwrap_or(ty);
                let dv = self.deref_const_val(val, ty);
                self.match_const_pat(inner, &dv, pointee, mod_id, self_ty, bindings)
            }
            PatKind::Tuple { elems, .. } => {
                if let TypeKind::Tuple(tt) = self.types.get(ty).clone()
                    && let ConstVal::Aggregate { bytes, relocs } = val
                {
                    for (i, ep) in elems.iter().enumerate() {
                        if let (Some(&et), Some(&off)) = (tt.elems.get(i), tt.offsets.get(i)) {
                            let ev = decode_const_val(&self.types, et, off as usize, bytes, relocs);
                            if !self.match_const_pat(ep, &ev, et, mod_id, self_ty, bindings)? {
                                return Ok(false);
                            }
                        }
                    }
                    return Ok(true);
                }
                Ok(elems.is_empty() && ty == TY_UNIT)
            }
            PatKind::TupleStruct { path, elems, .. } => match self.types.get(ty).clone() {
                TypeKind::Enum(e) => {
                    let Some(last) = path.last() else {
                        return Ok(false);
                    };
                    let Some(v) = e.variants.iter().find(|v| v.name == *last) else {
                        return Ok(false);
                    };
                    if read_const_enum_disc(&self.types, val, ty) != Some(v.discriminant) {
                        return Ok(false);
                    }
                    if let ConstVal::Aggregate { bytes, relocs } = val {
                        for (ep, fi) in elems.iter().zip(v.fields.iter()) {
                            let ev = decode_const_val(
                                &self.types,
                                fi.ty,
                                (e.payload_offset + fi.offset) as usize,
                                bytes,
                                relocs,
                            );
                            if !self.match_const_pat(ep, &ev, fi.ty, mod_id, self_ty, bindings)? {
                                return Ok(false);
                            }
                        }
                    }
                    Ok(true)
                }
                TypeKind::Struct(st) => {
                    if let ConstVal::Aggregate { bytes, relocs } = val {
                        for (ep, fi) in elems.iter().zip(st.fields.iter()) {
                            let ev = decode_const_val(
                                &self.types,
                                fi.ty,
                                fi.offset as usize,
                                bytes,
                                relocs,
                            );
                            if !self.match_const_pat(ep, &ev, fi.ty, mod_id, self_ty, bindings)? {
                                return Ok(false);
                            }
                        }
                    }
                    Ok(true)
                }
                _ => Ok(false),
            },
            PatKind::Struct { fields, .. } => {
                if let TypeKind::Struct(st) = self.types.get(ty).clone()
                    && let ConstVal::Aggregate { bytes, relocs } = val
                {
                    for fp in fields {
                        if let Some(fi) = st.fields.iter().find(|f| f.name == fp.name) {
                            let ev = decode_const_val(
                                &self.types,
                                fi.ty,
                                fi.offset as usize,
                                bytes,
                                relocs,
                            );
                            if !self
                                .match_const_pat(&fp.pat, &ev, fi.ty, mod_id, self_ty, bindings)?
                            {
                                return Ok(false);
                            }
                        }
                    }
                    return Ok(true);
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }
}
