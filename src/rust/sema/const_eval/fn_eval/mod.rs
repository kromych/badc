//! Compile-time `const fn` call interpreter, mutable place updates, block
//! execution, built-in integer const methods, and const pattern matching.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{
    ConstControl, ConstVal, MAX_CONST_DEPTH, MAX_CONST_STEPS, coerce_const_val, decode_const_val,
    mask_int,
};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{FnId, GlobalId, HirGlobal, HirGlobalInit, HirReloc};
use crate::rust::sema::Sema;
use crate::rust::span::Span;
use crate::rust::types::*;

mod stmts_match;

impl Sema {
    pub(super) fn lookup_const_local(&self, name: &str) -> Option<(ConstVal, TypeId)> {
        self.const_env.last()?.get(name).cloned()
    }

    pub(crate) fn eval_const_fn_with_vals(
        &mut self,
        fid: FnId,
        args: &[(ConstVal, TypeId)],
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
        let Some(ref body) = decl.body else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "extern function cannot be called in constant context",
            ));
        };
        let pushed_subst = if let Some(sub) = self.const_fn_substs.get(&fid).cloned() {
            self.push_subst(sub);
            true
        } else {
            false
        };
        let eval_res = (|| -> Result<(ConstVal, TypeId), RustError> {
            let param_tys = self.fn_sigs[fid.0 as usize].params.clone();
            let sig_ret = self.fn_sigs[fid.0 as usize].ret;
            let mut frame: BTreeMap<String, (ConstVal, TypeId)> = BTreeMap::new();
            for (pi, p) in decl.params.iter().enumerate() {
                let Some((av, aty)) = args.get(pi) else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "too few arguments in const fn call",
                    ));
                };
                let expected_pt = param_tys.get(pi).copied();
                match p {
                    FnParam::SelfParam { .. } => {
                        frame.insert(String::from("self"), (av.clone(), *aty));
                    }
                    FnParam::Typed { pat, .. } => {
                        let final_ty = expected_pt.unwrap_or(*aty);
                        let final_val = match av {
                            ConstVal::Int(v) if self.types.is_int(final_ty) => {
                                ConstVal::Int(mask_int(&self.types, final_ty, *v))
                            }
                            other => other.clone(),
                        };
                        if let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pat.kind
                        {
                            frame.insert(name.clone(), (final_val, final_ty));
                        } else {
                            let mut bindings = Vec::new();
                            if self.match_const_pat(
                                pat,
                                &final_val,
                                final_ty,
                                fn_mod,
                                fn_self,
                                &mut bindings,
                            )? {
                                for (bn, bv, bt) in bindings {
                                    frame.insert(bn, (bv, bt));
                                }
                            }
                        }
                    }
                }
            }
            self.const_env.push(frame);
            self.const_fn_ret_ty.push(sig_ret);
            self.const_eval_depth += 1;
            let mut steps = 0usize;
            let res = self.eval_const_block(body, Some(sig_ret), fn_mod, fn_self, &mut steps);
            self.const_eval_depth -= 1;
            self.const_fn_ret_ty.pop();
            self.pop_const_frame();
            match res? {
                ConstControl::Value(v, t) | ConstControl::Return(v, t) => {
                    let v2 = if t != sig_ret {
                        coerce_const_val(&self.types, v, t, sig_ret).0
                    } else {
                        v
                    };
                    Ok((v2, sig_ret))
                }
                _ => Err(RustError::new(
                    Phase::Sema,
                    span,
                    "unexpected break/continue in const fn",
                )),
            }
        })();
        if pushed_subst {
            self.pop_subst();
        }
        eval_res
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
        let Some(ref body) = decl.body else {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "extern function cannot be called in constant context",
            ));
        };
        let (param_tys, sig_ret) = if self.fn_sigs[fid.0 as usize].params.len() == decl.params.len()
        {
            (
                self.fn_sigs[fid.0 as usize].params.clone(),
                self.fn_sigs[fid.0 as usize].ret,
            )
        } else {
            let mut pts = Vec::with_capacity(decl.params.len());
            for p in &decl.params {
                match p {
                    FnParam::SelfParam { is_ref, is_mut, .. } => {
                        let base = fn_self.unwrap_or(TY_UNIT);
                        let pt = if *is_ref {
                            self.types.intern_ref(*is_mut, base)
                        } else {
                            base
                        };
                        pts.push(pt);
                    }
                    FnParam::Typed { ty, .. } => {
                        pts.push(self.resolve_type(ty, fn_mod, fn_self)?);
                    }
                }
            }
            let rty = match &decl.ret {
                Some(rt) => self.resolve_type(rt, fn_mod, fn_self)?,
                None => TY_UNIT,
            };
            (pts, rty)
        };
        let mut frame: BTreeMap<String, (ConstVal, TypeId)> = BTreeMap::new();
        let mut arg_idx = 0usize;
        for (pi, p) in decl.params.iter().enumerate() {
            let expected_pt = param_tys.get(pi).copied();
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
                    if let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pat.kind
                    {
                        frame.insert(name.clone(), (final_val, final_ty));
                    } else {
                        let mut bindings = Vec::new();
                        if self.match_const_pat(
                            pat,
                            &final_val,
                            final_ty,
                            fn_mod,
                            fn_self,
                            &mut bindings,
                        )? {
                            for (bn, bv, bt) in bindings {
                                frame.insert(bn, (bv, bt));
                            }
                        }
                    }
                }
            }
        }
        self.const_env.push(frame);
        self.const_fn_ret_ty.push(sig_ret);
        let mut steps = 0usize;
        let res = self.eval_const_block(body, Some(sig_ret), fn_mod, fn_self, &mut steps);
        self.const_fn_ret_ty.pop();
        self.pop_const_frame();
        match res? {
            ConstControl::Value(v, t) | ConstControl::Return(v, t) => {
                let rt = sig_ret;
                let v = match v {
                    ConstVal::Int(n) if self.types.is_int(rt) => {
                        ConstVal::Int(mask_int(&self.types, rt, n))
                    }
                    other => other,
                };
                let _ = t;
                Ok((v, rt))
            }
            ConstControl::Break(_, v, _) => Ok((v, sig_ret)),
            ConstControl::Continue(_) => Ok((ConstVal::Unit, sig_ret)),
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
                ItemKind::Use(_) | ItemKind::ExternCrate(_) => 0,
                ItemKind::Mod(_) => 1,
                ItemKind::TypeAlias(_) => 2,
                ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Union(_) => 3,
                ItemKind::Trait(_) => 4,
                ItemKind::Impl(imp) if imp.trait_path.is_some() => 5,
                ItemKind::Impl(_) => 5,
                ItemKind::Fn(_) => 6,
                ItemKind::Const(_) => 7,
                ItemKind::Static(_) => 8,
                _ => 9,
            }
        };
        for rank in 0..=8 {
            for it in items {
                if item_rank(&it.kind) != rank {
                    continue;
                }
                match &it.kind {
                    ItemKind::Use(tree) => {
                        self.apply_use_tree(sub_id, &[], tree);
                    }
                    ItemKind::Mod(__md)
                        if let ModDecl {
                            name: child_name,
                            items: Some(child_items),
                        } = __md.as_ref() =>
                    {
                        let cid =
                            self.populate_inline_local_mod(sub_id, file, child_name, child_items)?;
                        self.modules[sub_id]
                            .submodules
                            .insert(child_name.clone(), cid);
                    }
                    ItemKind::Mod(__md)
                        if let ModDecl {
                            name: child_name,
                            items: None,
                        } = __md.as_ref() =>
                    {
                        let path_attr = it.attrs.iter().find_map(|a| {
                            if a.path.len() == 1
                                && a.path[0] == "path"
                                && let AttrArgs::EqStr(s) = &a.args
                            {
                                Some(s.clone())
                            } else {
                                None
                            }
                        });
                        let found_cfid = path_attr
                            .as_deref()
                            .and_then(|ep| {
                                self.config
                                    .child_files
                                    .get(&(file, format!("{child_name}#path={ep}")))
                            })
                            .or_else(|| self.config.child_files.get(&(file, child_name.clone())))
                            .copied();
                        if let Some(cfid) = found_cfid {
                            let child_items = self.files[cfid.0 as usize].ast.items.clone();
                            let cid = self.populate_inline_local_mod(
                                sub_id,
                                cfid,
                                child_name,
                                &child_items,
                            )?;
                            self.modules[sub_id]
                                .submodules
                                .insert(child_name.clone(), cid);
                        }
                    }
                    ItemKind::TypeAlias(__ta) => {
                        let TypeAliasDecl {
                            name: aname,
                            generics,
                            ty,
                        } = __ta.as_ref();
                        if generics.is_empty() {
                            let tid = self.resolve_type(ty, sub_id, None)?;
                            self.modules[sub_id].types.insert(aname.clone(), tid);
                        } else {
                            let gid = crate::rust::sema::generics::GenericTypeId(
                                self.generic_types.len() as u32,
                            );
                            self.generic_types.push(alloc::rc::Rc::new(
                                crate::rust::sema::generics::GenericTypeTemplate {
                                    mod_id: sub_id,
                                    name: aname.clone(),
                                    generics: generics.clone(),
                                    repr: Repr::default(),
                                    kind: crate::rust::sema::generics::GenericTypeKind::Alias(
                                        ty.clone(),
                                    ),
                                },
                            ));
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
                            let tid =
                                self.types
                                    .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                                        name: s.name.clone(),
                                        is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                                        repr,
                                        fields,
                                        size,
                                        align,
                                    })));
                            self.modules[sub_id].types.insert(s.name.clone(), tid);
                            if !it.attrs.is_empty() {
                                self.synthesize_derives_for(
                                    sub_id,
                                    file,
                                    &it.attrs,
                                    &crate::rust::sema::derive::DeriveDecl::Struct(
                                        s.as_ref().clone(),
                                    ),
                                    Some(tid),
                                );
                            }
                        } else {
                            let gid = crate::rust::sema::generics::GenericTypeId(
                                self.generic_types.len() as u32,
                            );
                            self.generic_types.push(alloc::rc::Rc::new(
                                crate::rust::sema::generics::GenericTypeTemplate {
                                    mod_id: sub_id,
                                    name: s.name.clone(),
                                    generics: s.generics.clone(),
                                    repr,
                                    kind: crate::rust::sema::generics::GenericTypeKind::Struct(
                                        s.as_ref().clone(),
                                    ),
                                },
                            ));
                            self.modules[sub_id]
                                .generic_types
                                .insert(s.name.clone(), gid);
                        }
                    }
                    ItemKind::Enum(e) => {
                        let repr = crate::rust::sema::resolve::parse_repr_attrs(&it.attrs);
                        if e.generics.is_empty() {
                            let mut vlist = Vec::new();
                            let disc_ty = repr
                                .int_tag
                                .map(|k| self.types.int_type(k))
                                .unwrap_or(TY_ISIZE);
                            let mut next_disc: i128 = 0;
                            for v in &e.variants {
                                let disc = if let Some(de) = &v.discriminant {
                                    let (cv, _) =
                                        self.eval_const_expr(de, Some(disc_ty), sub_id, None)?;
                                    cv.as_i128().unwrap_or(next_disc)
                                } else {
                                    next_disc
                                };
                                next_disc = disc.wrapping_add(1);
                                let mut vfields = Vec::new();
                                let is_tuple = matches!(v.kind, StructKind::Tuple(_));
                                match &v.kind {
                                    StructKind::Unit => {}
                                    StructKind::Tuple(tfs) => {
                                        for (i, tf) in tfs.iter().enumerate() {
                                            let ft = self.resolve_type(&tf.ty, sub_id, None)?;
                                            vfields.push((format!("{i}"), ft));
                                        }
                                    }
                                    StructKind::Named(nfs) => {
                                        for nf in nfs {
                                            let ft = self.resolve_type(&nf.ty, sub_id, None)?;
                                            vfields.push((nf.name.clone(), ft));
                                        }
                                    }
                                }
                                vlist.push((v.name.clone(), disc, is_tuple, vfields));
                            }
                            let lay = self.layout_enum(repr, &vlist);
                            let tid =
                                self.types.push(TypeKind::Enum(alloc::rc::Rc::new(EnumType {
                                    name: e.name.clone(),
                                    repr,
                                    tag_ty: lay.tag_ty,
                                    has_payload: lay.has_payload,
                                    payload_offset: lay.payload_offset,
                                    variants: lay.variants,
                                    size: lay.size,
                                    align: lay.align,
                                    niche: lay.niche,
                                    is_stub: false,
                                    tagless_zst: lay.tagless_zst,
                                })));
                            self.modules[sub_id].types.insert(e.name.clone(), tid);
                            if !it.attrs.is_empty() {
                                self.synthesize_derives_for(
                                    sub_id,
                                    file,
                                    &it.attrs,
                                    &crate::rust::sema::derive::DeriveDecl::Enum(
                                        e.as_ref().clone(),
                                    ),
                                    Some(tid),
                                );
                            }
                        } else {
                            let gid = crate::rust::sema::generics::GenericTypeId(
                                self.generic_types.len() as u32,
                            );
                            self.generic_types.push(alloc::rc::Rc::new(
                                crate::rust::sema::generics::GenericTypeTemplate {
                                    mod_id: sub_id,
                                    name: e.name.clone(),
                                    generics: e.generics.clone(),
                                    repr,
                                    kind: crate::rust::sema::generics::GenericTypeKind::Enum(
                                        e.as_ref().clone(),
                                    ),
                                },
                            ));
                            self.modules[sub_id]
                                .generic_types
                                .insert(e.name.clone(), gid);
                        }
                    }
                    ItemKind::Trait(t) => {
                        let tid = crate::rust::sema::generics::TraitId(self.traits.len() as u32);
                        self.traits
                            .push(crate::rust::sema::generics::TraitTemplate {
                                mod_id: sub_id,
                                file,
                                decl: alloc::rc::Rc::new(t.as_ref().clone()),
                            });
                        self.modules[sub_id].traits.insert(t.name.clone(), tid);
                    }
                    ItemKind::Impl(imp) => {
                        if imp.is_negative {
                            continue;
                        }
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
                                    block: alloc::rc::Rc::new(imp.as_ref().clone()),
                                });
                        } else if !imp.generics.is_empty() {
                            self.generic_impls.push(
                                crate::rust::sema::generics::GenericImplTemplate {
                                    mod_id: sub_id,
                                    file,
                                    block: alloc::rc::Rc::new(imp.as_ref().clone()),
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
                                    self.insert_inherent_method(target_ty, f.name.clone(), fid);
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
                                    decl: f.as_ref().clone(),
                                    attrs: it.attrs.clone(),
                                });
                            self.modules[sub_id]
                                .generic_fns
                                .insert(f.name.clone(), gfid);
                        }
                    }
                    ItemKind::Const(_) => {}
                    ItemKind::Static(s) => {
                        let ty = self.resolve_type(&s.ty, sub_id, None)?;
                        let gid = GlobalId(self.globals.len() as u32);
                        let link_name = format!("__rs_lstatic_{}_{}", gid.0, s.name);
                        let init = if let Some(init_expr) = &s.init {
                            let (cv, _) =
                                self.eval_const_expr(init_expr, Some(ty), sub_id, None)?;
                            self.static_vals.insert(gid, cv.clone());
                            let sz = self.types.size_of(ty) as usize;
                            let mut bytes = vec![0u8; sz];
                            let mut relocs = Vec::new();
                            cv.encode(&self.types, ty, 0, &mut bytes, &mut relocs);
                            if bytes.iter().all(|&b| b == 0) && relocs.is_empty() {
                                HirGlobalInit::Zero
                            } else {
                                HirGlobalInit::Bytes { bytes, relocs }
                            }
                        } else {
                            HirGlobalInit::Zero
                        };
                        self.globals.push(HirGlobal {
                            id: gid,
                            name: s.name.clone(),
                            link_name,
                            ty,
                            is_mut: s.is_mut,
                            is_extern: s.init.is_none(),
                            is_exported: false,
                            is_thread_local: false,
                            is_used: crate::rust::sema::resolve::has_attr(&it.attrs, "used"),
                            link_section: crate::rust::sema::resolve::attr_str(
                                &it.attrs,
                                "link_section",
                            )
                            .map(crate::rust::sema::resolve::normalize_link_section),
                            init,
                            file,
                            span: s.span,
                        });
                        self.modules[sub_id]
                            .statics
                            .insert(s.name.clone(), (gid, ty));
                    }
                    _ => {}
                }
            }
            if rank == 7 {
                let mut pending_consts: Vec<(&ConstDecl, bool)> = items
                    .iter()
                    .filter_map(|it| match &it.kind {
                        ItemKind::Const(c) => Some((c.as_ref(), matches!(it.vis, Vis::Private))),
                        _ => None,
                    })
                    .collect();
                for _ in 0..8 {
                    if pending_consts.is_empty() {
                        break;
                    }
                    let mut next = Vec::new();
                    let mut progress = false;
                    for (c, is_priv) in pending_consts {
                        if let Ok(cty) = self.resolve_type(&c.ty, sub_id, None)
                            && let Ok((cv, _)) =
                                self.eval_const_expr(&c.init, Some(cty), sub_id, None)
                        {
                            self.modules[sub_id]
                                .consts
                                .insert(c.name.clone(), (cv, cty));
                            if is_priv {
                                self.modules[sub_id].private_consts.insert(c.name.clone());
                            }
                            progress = true;
                        } else {
                            next.push((c, is_priv));
                        }
                    }
                    pending_consts = next;
                    if !progress {
                        break;
                    }
                }
                for (c, is_priv) in pending_consts {
                    let cty = self.resolve_type(&c.ty, sub_id, None)?;
                    let (cv, _) = self.eval_const_expr(&c.init, Some(cty), sub_id, None)?;
                    self.modules[sub_id]
                        .consts
                        .insert(c.name.clone(), (cv, cty));
                    if is_priv {
                        self.modules[sub_id].private_consts.insert(c.name.clone());
                    }
                }
            }
            if rank == 1 || rank == 7 {
                for it in items {
                    if let ItemKind::Use(tree) = &it.kind {
                        self.apply_use_tree(sub_id, &[], tree);
                    }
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
        if let TypeKind::Slice(elem) = self.types.get(pointee).clone() {
            let elem_sz = self.types.size_of(elem) as usize;
            if let ConstVal::Bytes(b) = cv {
                return ConstVal::Aggregate {
                    bytes: b.clone(),
                    relocs: Vec::new(),
                };
            }
            if let ConstVal::Str(s) = cv {
                return ConstVal::Aggregate {
                    bytes: s.as_bytes().to_vec(),
                    relocs: Vec::new(),
                };
            }
            if let ConstVal::Aggregate {
                bytes: fat, relocs, ..
            } = cv
                && fat.len() >= 16
            {
                let len = u64::from_le_bytes(fat[8..16].try_into().unwrap()) as usize;
                let byte_len = len.saturating_mul(elem_sz);
                match relocs.first() {
                    Some(HirReloc::Bytes {
                        bytes,
                        addend,
                        sub_relocs,
                        ..
                    }) => {
                        let off = (*addend).max(0) as usize;
                        let end = off.saturating_add(byte_len).min(bytes.len());
                        let sl_bytes = if off <= end {
                            bytes[off..end].to_vec()
                        } else {
                            Vec::new()
                        };
                        let mut sl_relocs = Vec::new();
                        for r in sub_relocs.iter() {
                            let ro = super::hir_reloc_offset(r);
                            if ro >= off && ro < end {
                                sl_relocs.push(super::shift_hir_reloc(r, -(off as isize)));
                            }
                        }
                        return ConstVal::Aggregate {
                            bytes: sl_bytes,
                            relocs: sl_relocs,
                        };
                    }
                    Some(HirReloc::Global {
                        target: global,
                        addend,
                        ..
                    }) => {
                        if let Some(sv) = self.static_vals.get(global)
                            && let Some(g) = self.globals.get(global.0 as usize)
                        {
                            let sz = self.types.size_of(g.ty) as usize;
                            let mut buf = vec![0u8; sz.max(1)];
                            let mut sub_relocs = Vec::new();
                            sv.encode(&self.types, g.ty, 0, &mut buf, &mut sub_relocs);
                            let off = (*addend).max(0) as usize;
                            let end = off.saturating_add(byte_len).min(buf.len());
                            let sl_bytes = if off <= end {
                                buf[off..end].to_vec()
                            } else {
                                Vec::new()
                            };
                            let mut sl_relocs = Vec::new();
                            for r in &sub_relocs {
                                let ro = super::hir_reloc_offset(r);
                                if ro >= off && ro < end {
                                    sl_relocs.push(super::shift_hir_reloc(r, -(off as isize)));
                                }
                            }
                            return ConstVal::Aggregate {
                                bytes: sl_bytes,
                                relocs: sl_relocs,
                            };
                        }
                    }
                    _ => {}
                }
            }
        }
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
            let buf = Rc::new(buf);
            let sub_relocs = Rc::new(sub_relocs);
            let mat_unsized_len = if self.types.is_fat_ptr(ty) {
                let mut cur = *inner_ty;
                let mut found_len = None;
                for _ in 0..8 {
                    match self.types.get(cur) {
                        TypeKind::Array { len, .. } => {
                            found_len = Some(*len);
                            break;
                        }
                        TypeKind::Struct(st) => {
                            if let Some(lf) = st.fields.last() {
                                cur = lf.ty;
                                continue;
                            }
                            break;
                        }
                        _ => break,
                    }
                }
                found_len
            } else {
                None
            };
            if let Some(len) = mat_unsized_len {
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

    pub(super) fn pop_const_frame(&mut self) {
        if self.const_env.pop().is_some() {
            let popped_idx = self.const_env.len();
            self.const_untyped_arrays.retain(|(fi, _)| *fi < popped_idx);
        }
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
            ExprKind::Tuple(elems) => {
                if let TypeKind::Tuple(tt) = self.types.get(val_ty).clone()
                    && let ConstVal::Aggregate { bytes, relocs } = &val
                {
                    for (i, ep) in elems.iter().enumerate() {
                        if let (Some(&et), Some(&off)) = (tt.elems.get(i), tt.offsets.get(i)) {
                            let ev = decode_const_val(&self.types, et, off as usize, bytes, relocs);
                            self.write_const_place(ep, ev, et, mod_id, self_ty)?;
                        }
                    }
                }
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
            ExprKind::Index { .. } | ExprKind::Field { .. } => {
                enum PlaceStep<'a> {
                    Index(usize),
                    Field(&'a FieldName),
                }
                let mut steps: Vec<PlaceStep<'_>> = Vec::new();
                let mut cur = lhs;
                loop {
                    match &cur.kind {
                        ExprKind::Index { base, index } => {
                            let (iv, _) =
                                self.eval_const_expr(index, Some(TY_USIZE), mod_id, self_ty)?;
                            let Some(idx) = iv.as_i128().map(|n| n as usize) else {
                                return Ok(());
                            };
                            steps.push(PlaceStep::Index(idx));
                            cur = base;
                        }
                        ExprKind::Field { base, field } => {
                            steps.push(PlaceStep::Field(field));
                            cur = base;
                        }
                        ExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: inner,
                        } => {
                            cur = inner;
                        }
                        _ => break,
                    }
                }
                steps.reverse();
                if let ExprKind::Path { segs, .. } = &cur.kind
                    && segs.len() == 1
                {
                    let mut loc = self.const_env.iter().enumerate().rev().find_map(|(fi, f)| {
                        f.get(&segs[0]).map(|(_, t)| (fi, segs[0].clone(), *t))
                    });
                    // Follow LocalRef indirection (e.g. `&mut self` parameter) without cloning values.
                    for _ in 0..4 {
                        let next = if let Some((fi, ref vname, _)) = loc
                            && let Some((ConstVal::LocalRef { frame, name, .. }, _)) =
                                self.const_env.get(fi).and_then(|f| f.get(vname))
                            && let Some((_, t)) =
                                self.const_env.get(*frame).and_then(|f| f.get(name))
                        {
                            Some((*frame, name.clone(), *t))
                        } else {
                            None
                        };
                        if let Some(n) = next {
                            loc = Some(n);
                        } else {
                            break;
                        }
                    }
                    if let Some((fi, vname, mut bty)) = loc {
                        // Re-type untyped `[0; N]` arrays (defaulted to `[i32; N]`) on the
                        // first indexed write with a differently sized integer (e.g. `u8`).
                        if steps.len() == 1
                            && matches!(steps[0], PlaceStep::Index(_))
                            && self.types.is_int(val_ty)
                            && let TypeKind::Array { elem: old_el, len } =
                                self.types.get(bty).clone()
                            && old_el == TY_I32
                            && val_ty != TY_I32
                            && self.const_untyped_arrays.remove(&(fi, vname.clone()))
                            && let Some((ConstVal::Aggregate { bytes: old_b, .. }, _)) =
                                self.const_env.get(fi).and_then(|f| f.get(&vname))
                        {
                            let new_esz = self.types.size_of(val_ty) as usize;
                            let mut new_bytes = vec![0u8; (len as usize) * new_esz];
                            let mut new_relocs = Vec::new();
                            for k in 0..(len as usize) {
                                let v_k = decode_const_val(&self.types, old_el, k * 4, old_b, &[]);
                                let o = k * new_esz;
                                v_k.encode(
                                    &self.types,
                                    val_ty,
                                    o,
                                    &mut new_bytes[o..o + new_esz],
                                    &mut new_relocs,
                                );
                            }
                            bty = self.types.intern_array(val_ty, len);
                            self.const_env[fi].insert(
                                vname.clone(),
                                (
                                    ConstVal::Aggregate {
                                        bytes: new_bytes,
                                        relocs: new_relocs,
                                    },
                                    bty,
                                ),
                            );
                        }
                        let is_ref_root = matches!(
                            self.types.get(bty),
                            TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                        );
                        let mut cur_ty = match self.types.get(bty) {
                            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => *inner,
                            _ => bty,
                        };
                        let mut total_off = 0usize;
                        let mut ok = true;
                        for step in steps {
                            match step {
                                PlaceStep::Index(idx) => {
                                    let inner = self.types.deref_inner(cur_ty).unwrap_or(cur_ty);
                                    let elem_ty = match self.types.get(inner) {
                                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                                            Some(*elem)
                                        }
                                        _ => None,
                                    };
                                    if let Some(et) = elem_ty {
                                        let esz = self.types.size_of(et) as usize;
                                        total_off += idx * esz;
                                        cur_ty = et;
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                                PlaceStep::Field(fld) => {
                                    let st_ty = self.types.deref_inner(cur_ty).unwrap_or(cur_ty);
                                    match self.types.get(st_ty).clone() {
                                        TypeKind::Struct(st) => {
                                            let found = match fld {
                                                FieldName::Named(n) => {
                                                    st.fields.iter().find(|f| f.name == *n)
                                                }
                                                FieldName::Index(i) => st.fields.get(*i as usize),
                                            };
                                            if let Some(finfo) = found {
                                                total_off += finfo.offset as usize;
                                                cur_ty = finfo.ty;
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                        TypeKind::Tuple(tt) => {
                                            if let FieldName::Index(i) = fld
                                                && let (Some(&et), Some(&off)) = (
                                                    tt.elems.get(*i as usize),
                                                    tt.offsets.get(*i as usize),
                                                )
                                            {
                                                total_off += off as usize;
                                                cur_ty = et;
                                            } else {
                                                ok = false;
                                                break;
                                            }
                                        }
                                        TypeKind::Array { .. } | TypeKind::Slice(_) => {
                                            // Transparent DST wrapper (e.g. `UintRef { limbs: [Limb] }`)
                                            // whose LocalRef resolved directly to the underlying array.
                                            cur_ty = st_ty;
                                        }
                                        _ => {
                                            ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if ok {
                            let fsz = self.types.size_of(cur_ty) as usize;
                            let val_mat = self.materialize_const_val(val, cur_ty);
                            if let Some((ConstVal::Aggregate { bytes, relocs }, _)) =
                                self.const_env.get_mut(fi).and_then(|f| f.get_mut(&vname))
                            {
                                let (target_bytes, target_relocs) = if is_ref_root {
                                    if let Some(HirReloc::Bytes {
                                        bytes: rb,
                                        sub_relocs,
                                        ..
                                    }) = relocs.first_mut()
                                    {
                                        (Rc::make_mut(rb), Rc::make_mut(sub_relocs))
                                    } else {
                                        return Ok(());
                                    }
                                } else {
                                    (bytes, relocs)
                                };
                                if total_off + fsz <= target_bytes.len() {
                                    target_relocs.retain(|r| {
                                        let ro = super::hir_reloc_offset(r);
                                        ro < total_off || ro >= total_off + fsz
                                    });
                                    target_bytes[total_off..total_off + fsz].fill(0);
                                    val_mat.encode(
                                        &self.types,
                                        cur_ty,
                                        total_off,
                                        &mut target_bytes[total_off..total_off + fsz],
                                        target_relocs,
                                    );
                                }
                            }
                        }
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn const_place_ty(&mut self, lhs: &Expr) -> Option<TypeId> {
        match &lhs.kind {
            ExprKind::Path { segs, .. } if segs.len() == 1 => {
                let ty = self
                    .const_env
                    .iter()
                    .rev()
                    .find_map(|f| f.get(&segs[0]).map(|(_, t)| *t))?;
                if ty == TY_UNIT { None } else { Some(ty) }
            }
            ExprKind::Tuple(elems) => {
                let mut etys = Vec::with_capacity(elems.len());
                for e in elems {
                    etys.push(self.const_place_ty(e)?);
                }
                Some(self.types.intern_tuple(etys))
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let pt = self.const_place_ty(inner)?;
                self.types.deref_inner(pt)
            }
            ExprKind::Field { base, field } => {
                let bt = self.const_place_ty(base)?;
                let st_ty = match self.types.get(bt) {
                    TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => *inner,
                    _ => bt,
                };
                match self.types.get(st_ty) {
                    TypeKind::Struct(st) => match field {
                        FieldName::Named(n) => {
                            st.fields.iter().find(|f| f.name == *n).map(|f| f.ty)
                        }
                        FieldName::Index(i) => st.fields.get(*i as usize).map(|f| f.ty),
                    },
                    TypeKind::Tuple(tt) => match field {
                        FieldName::Index(i) => tt.elems.get(*i as usize).copied(),
                        _ => None,
                    },
                    _ => None,
                }
            }
            ExprKind::Index { base, .. } => {
                let bt = self.const_place_ty(base)?;
                let inner = self.types.deref_inner(bt).unwrap_or(bt);
                match self.types.get(inner) {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                    _ => None,
                }
            }
            _ => None,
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
                (GenericParam::Type(__tp), GenericArg::Type(te)) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    if !matches!(te.kind, TypeExprKind::Infer) {
                        let tid = self.resolve_type(te, caller_mod, caller_self)?;
                        inf_types.insert(name.clone(), tid);
                    }
                }
                (GenericParam::Const(__cp), arg) => {
                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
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
        self.infer_const_call_generics_from_bounds(
            &all_generics,
            &decl.where_trait_bounds,
            callee_mod,
            callee_self,
            &mut inf_types,
            &mut inf_consts,
        );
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
            let arg_exp = {
                let partial = crate::rust::sema::generics::SubstEnv {
                    types: inf_types.clone(),
                    consts: inf_consts.clone(),
                    ..Default::default()
                };
                self.push_subst(partial);
                let r = self.resolve_type(pte, callee_mod, callee_self).ok();
                self.pop_subst();
                r
            };
            let (av, aty) = self.eval_const_expr(a, arg_exp, caller_mod, caller_self)?;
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
        self.infer_const_call_generics_from_bounds(
            &all_generics,
            &decl.where_trait_bounds,
            callee_mod,
            callee_self,
            &mut inf_types,
            &mut inf_consts,
        );
        let mut out_subst = crate::rust::sema::generics::SubstEnv {
            types: inf_types,
            consts: inf_consts,
            ..Default::default()
        };
        self.bind_generic_trait_bound_args(&all_generics, callee_mod, callee_self, &mut out_subst);
        if !decl.where_trait_bounds.is_empty() {
            self.push_subst(out_subst.clone());
            let mut extra_bounds: Vec<(String, crate::rust::sema::generics::TraitId, Vec<TypeId>)> =
                Vec::new();
            for (lhs_te, tpath, targs) in &decl.where_trait_bounds {
                if !targs.is_empty()
                    && let TypeExprKind::Path {
                        segs: lsegs,
                        args: largs,
                    } = &lhs_te.kind
                    && lsegs.len() == 1
                    && largs.is_empty()
                    && out_subst.types.contains_key(&lsegs[0])
                    && let Some(btid) = self.resolve_trait_path(tpath, callee_mod)
                {
                    let mut resolved = Vec::new();
                    let mut ok = true;
                    for ga in targs {
                        if let GenericArg::Type(te) = ga {
                            if let Ok(rt) = self.resolve_type(te, callee_mod, callee_self) {
                                resolved.push(rt);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok && !resolved.is_empty() {
                        extra_bounds.push((lsegs[0].clone(), btid, resolved));
                    }
                }
            }
            self.pop_subst();
            for (pname, btid, resolved) in extra_bounds {
                let lty = out_subst.types.get(&pname).copied();
                let entry = out_subst.trait_bound_args.entry(pname).or_default();
                let pair = (btid, resolved.clone());
                if !entry.contains(&pair) {
                    entry.push(pair);
                }
                if let Some(lty) = lty {
                    let tentry = out_subst.ty_trait_bound_args.entry(lty).or_default();
                    let tpair = (btid, resolved);
                    if !tentry.contains(&tpair) {
                        tentry.push(tpair);
                    }
                }
            }
        }
        Ok((out_subst, arg_vals))
    }

    fn infer_const_call_generics_from_bounds(
        &mut self,
        all_generics: &[GenericParam],
        where_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        callee_mod: usize,
        callee_self: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        let unify_trait_bound =
            |this: &mut Sema,
             lhs_ty: TypeId,
             tpath: &[String],
             targs: &[GenericArg],
             inf_types: &mut BTreeMap<String, TypeId>,
             inf_consts: &mut BTreeMap<String, (i128, TypeId)>| {
                if targs.is_empty() {
                    return;
                }
                let Some(btid) = this.resolve_trait_path(tpath, callee_mod) else {
                    return;
                };
                // Prefer caller-scoped trait bound arguments (e.g. `impl MultipleOf<Self, Output>`
                // forwarded into `multiple_of_value`) before scanning all trait impls.
                if let Some(caller_bounds) = this
                    .subst_stack
                    .last()
                    .and_then(|s| s.ty_trait_bound_args.get(&lhs_ty))
                    .cloned()
                {
                    for (cb_tid, cb_args) in caller_bounds {
                        if cb_tid != btid || cb_args.len() != targs.len() {
                            continue;
                        }
                        let mut compatible = true;
                        for (bga, rt) in targs.iter().zip(cb_args.iter()) {
                            if let GenericArg::Type(bte) = bga {
                                let partial = crate::rust::sema::generics::SubstEnv {
                                    types: inf_types.clone(),
                                    consts: inf_consts.clone(),
                                    ..Default::default()
                                };
                                this.push_subst(partial);
                                let known = this.resolve_type(bte, callee_mod, callee_self).ok();
                                this.pop_subst();
                                if let Some(k) = known
                                    && k != *rt
                                {
                                    compatible = false;
                                    break;
                                }
                            }
                        }
                        if !compatible {
                            continue;
                        }
                        for (bga, rt) in targs.iter().zip(cb_args.iter()) {
                            if let GenericArg::Type(bte) = bga {
                                this.unify_type_expr(
                                    bte,
                                    *rt,
                                    all_generics,
                                    inf_types,
                                    inf_consts,
                                    callee_mod,
                                    callee_self,
                                );
                            }
                        }
                        return;
                    }
                }
                for idx in 0..this.trait_impls.len() {
                    if this.trait_impls[idx].trait_id != Some(btid) {
                        continue;
                    }
                    if let Some(rt) = this.trait_impls[idx].resolved_target
                        && rt != lhs_ty
                    {
                        continue;
                    }
                    let imp_mod = this.trait_impls[idx].mod_id;
                    let block = alloc::rc::Rc::clone(&this.trait_impls[idx].block);
                    let Some(imp_subst) =
                        this.match_impl_target(&block.generics, &block.target, lhs_ty, imp_mod)
                    else {
                        continue;
                    };
                    let Some((_, ref imp_targs)) = block.trait_path else {
                        continue;
                    };
                    if imp_targs.len() != targs.len() {
                        continue;
                    }
                    this.push_subst(imp_subst);
                    let mut resolved_imp_args: Vec<Option<TypeId>> =
                        Vec::with_capacity(imp_targs.len());
                    for iga in imp_targs {
                        let r = match iga {
                            GenericArg::Type(ite) => {
                                this.resolve_type(ite, imp_mod, Some(lhs_ty)).ok()
                            }
                            _ => None,
                        };
                        resolved_imp_args.push(r);
                    }
                    this.pop_subst();
                    // Ensure all already-bound bound args match this impl.
                    let mut compatible = true;
                    for (bga, opt_rt) in targs.iter().zip(resolved_imp_args.iter()) {
                        if let (GenericArg::Type(bte), Some(rt)) = (bga, opt_rt) {
                            let partial = crate::rust::sema::generics::SubstEnv {
                                types: inf_types.clone(),
                                consts: inf_consts.clone(),
                                ..Default::default()
                            };
                            this.push_subst(partial);
                            let known = this.resolve_type(bte, callee_mod, callee_self).ok();
                            this.pop_subst();
                            if let Some(k) = known
                                && k != *rt
                            {
                                compatible = false;
                                break;
                            }
                        }
                    }
                    if !compatible {
                        continue;
                    }
                    for (bga, opt_rt) in targs.iter().zip(resolved_imp_args.iter()) {
                        if let (GenericArg::Type(bte), Some(rt)) = (bga, opt_rt) {
                            this.unify_type_expr(
                                bte,
                                *rt,
                                all_generics,
                                inf_types,
                                inf_consts,
                                callee_mod,
                                callee_self,
                            );
                        }
                    }
                    break;
                }
            };

        for _ in 0..3 {
            let before = inf_types.len() + inf_consts.len();
            if all_generics.iter().all(|gp| match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    inf_types.contains_key(name)
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam { name, .. } = __cp.as_ref();
                    inf_consts.contains_key(name)
                }
            }) {
                break;
            }
            for gp in all_generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name,
                        trait_bound_args,
                        assoc_bounds,
                        ..
                    } = __tp.as_ref()
                    && let Some(&lhs_ty) = inf_types.get(name)
                {
                    for (tpath, targs) in trait_bound_args {
                        unify_trait_bound(self, lhs_ty, tpath, targs, inf_types, inf_consts);
                    }
                    for (tpath, aname, ate) in assoc_bounds {
                        let btid = self.resolve_trait_path(tpath, callee_mod);
                        let mut assoc_trait_arg_tys = Vec::new();
                        if let Some((_, targs)) =
                            trait_bound_args.iter().find(|(tp, _)| tp == tpath)
                            && !targs.is_empty()
                        {
                            let tr_gens = btid
                                .map(|tid| self.traits[tid.0 as usize].decl.generics.clone())
                                .unwrap_or_default();
                            let partial = crate::rust::sema::generics::SubstEnv {
                                types: inf_types.clone(),
                                consts: inf_consts.clone(),
                                ..Default::default()
                            };
                            self.push_subst(partial);
                            let mut ok_all = true;
                            for (gidx, ga) in targs.iter().enumerate() {
                                if matches!(tr_gens.get(gidx), Some(GenericParam::Const(_))) {
                                    continue;
                                }
                                if let GenericArg::Type(te) = ga {
                                    if let Ok(t) = self.resolve_type(te, callee_mod, callee_self) {
                                        assoc_trait_arg_tys.push(t);
                                    } else {
                                        ok_all = false;
                                        break;
                                    }
                                }
                            }
                            self.pop_subst();
                            if !ok_all {
                                continue;
                            }
                        }
                        if let Some(actual) = self.resolve_assoc_type_with_args(
                            lhs_ty,
                            btid,
                            &assoc_trait_arg_tys,
                            aname,
                            &[],
                            callee_mod,
                            callee_self,
                            Span::DUMMY,
                        ) {
                            self.unify_type_expr(
                                ate,
                                actual,
                                all_generics,
                                inf_types,
                                inf_consts,
                                callee_mod,
                                callee_self,
                            );
                        }
                    }
                }
            }
            for (lhs_te, tpath, targs) in where_bounds {
                let partial = crate::rust::sema::generics::SubstEnv {
                    types: inf_types.clone(),
                    consts: inf_consts.clone(),
                    ..Default::default()
                };
                self.push_subst(partial);
                let lhs_opt = self.resolve_type(lhs_te, callee_mod, callee_self).ok();
                self.pop_subst();
                if let Some(lhs_ty) = lhs_opt {
                    unify_trait_bound(self, lhs_ty, tpath, targs, inf_types, inf_consts);
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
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
        fn subst_self_ty_expr(te: &TypeExpr, target: &TypeExpr) -> TypeExpr {
            match &te.kind {
                TypeExprKind::Path { segs, args }
                    if segs.len() == 1 && segs[0] == "Self" && args.is_empty() =>
                {
                    target.clone()
                }
                TypeExprKind::Ref { mutable, inner } => TypeExpr {
                    kind: TypeExprKind::Ref {
                        mutable: *mutable,
                        inner: Box::new(subst_self_ty_expr(inner, target)),
                    },
                    span: te.span,
                },
                TypeExprKind::Ptr { mutable, inner } => TypeExpr {
                    kind: TypeExprKind::Ptr {
                        mutable: *mutable,
                        inner: Box::new(subst_self_ty_expr(inner, target)),
                    },
                    span: te.span,
                },
                TypeExprKind::Path { segs, args } => TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: segs.clone(),
                        args: args
                            .iter()
                            .map(|a| match a {
                                GenericArg::Type(t) => {
                                    GenericArg::Type(subst_self_ty_expr(t, target))
                                }
                                other => other.clone(),
                            })
                            .collect(),
                    },
                    span: te.span,
                },
                TypeExprKind::Tuple(es) => TypeExpr {
                    kind: TypeExprKind::Tuple(
                        es.iter().map(|e| subst_self_ty_expr(e, target)).collect(),
                    ),
                    span: te.span,
                },
                _ => te.clone(),
            }
        }
        let ret_with_self = decl
            .ret
            .as_ref()
            .map(|r| subst_self_ty_expr(r, impl_target));
        let exp_target = expected_ty.map(|exp| {
            if let Some(ref rws) = ret_with_self {
                (rws, exp, false)
            } else {
                (impl_target, exp, true)
            }
        });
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
        let typed_params: Vec<&TypeExpr> = decl
            .params
            .iter()
            .filter_map(|p| match p {
                FnParam::Typed { ty, .. } => Some(ty),
                _ => None,
            })
            .collect();
        let mut arg_vals = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let arg_exp = typed_params.get(i).and_then(|pte| {
                if let Some(ref s) = subst {
                    self.push_subst(s.clone());
                }
                let r = self.resolve_type(pte, fn_mod, fn_self).ok();
                if subst.is_some() {
                    self.pop_subst();
                }
                r
            });
            arg_vals.push(self.eval_const_expr(a, arg_exp, caller_mod, caller_self)?);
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
        let Some(ref body) = decl.body else {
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
                        let (av, aty) = self.coerce_const_unsized(av, aty, final_ty, span)?;
                        let (final_val, _) = coerce_const_val(&self.types, av, aty, final_ty);
                        if let PatKind::Ident { name, .. } = &pat.kind {
                            frame.insert(name.clone(), (final_val, final_ty));
                        }
                    }
                }
            }
            self.const_env.push(frame);
            self.const_fn_ret_ty.push(ret_ty);
            let mut steps = 0usize;
            let eval = self.eval_const_block(body, Some(ret_ty), fn_mod, fn_self, &mut steps);
            self.const_fn_ret_ty.pop();
            self.pop_const_frame();
            match eval? {
                ConstControl::Value(v, vty) | ConstControl::Return(v, vty) => {
                    let (v, vty) = self.coerce_const_unsized(v, vty, ret_ty, span)?;
                    let (v, _) = coerce_const_val(&self.types, v, vty, ret_ty);
                    Ok((v, ret_ty))
                }
                ConstControl::Break(_, v, vty) => {
                    let (v, vty) = self.coerce_const_unsized(v, vty, ret_ty, span)?;
                    let (v, _) = coerce_const_val(&self.types, v, vty, ret_ty);
                    Ok((v, ret_ty))
                }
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
            let cloned = self.modules[mod_id].clone();
            self.modules.push(cloned);
            active_mod = blk_mod;
            // Pre-register block-scoped `static` items so mutually recursive statics
            // (e.g. `tracing`'s `static META` / `static __CALLSITE`) resolve by address.
            for st in &block.stmts {
                if let StmtKind::Item(it) = &st.kind {
                    match &it.kind {
                        ItemKind::Static(s) => {
                            if let Ok(ty) = self.resolve_type(&s.ty, active_mod, self_ty) {
                                let gid = crate::rust::hir::GlobalId(self.globals.len() as u32);
                                let link_name = alloc::format!("__rs_cstatic_{}_{}", gid.0, s.name);
                                self.globals.push(crate::rust::hir::HirGlobal {
                                    id: gid,
                                    name: s.name.clone(),
                                    link_name,
                                    ty,
                                    is_mut: s.is_mut,
                                    is_extern: s.init.is_none(),
                                    is_exported: false,
                                    is_thread_local: crate::rust::sema::resolve::has_attr(
                                        &it.attrs,
                                        "thread_local",
                                    ),
                                    is_used: crate::rust::sema::resolve::has_attr(
                                        &it.attrs, "used",
                                    ),
                                    link_section: crate::rust::sema::resolve::attr_str(
                                        &it.attrs,
                                        "link_section",
                                    )
                                    .map(crate::rust::sema::resolve::normalize_link_section),
                                    init: crate::rust::hir::HirGlobalInit::Zero,
                                    file: crate::rust::FileId(0),
                                    span: s.span,
                                });
                                self.modules[active_mod]
                                    .statics
                                    .insert(s.name.clone(), (gid, ty));
                            }
                        }
                        ItemKind::ExternBlock(eb) => {
                            for eitem in &eb.items {
                                if let ItemKind::Static(es) = &eitem.kind
                                    && let Ok(ty) = self.resolve_type(&es.ty, active_mod, self_ty)
                                {
                                    let gid = crate::rust::hir::GlobalId(self.globals.len() as u32);
                                    let link_name = crate::rust::sema::resolve::attr_str(
                                        &eitem.attrs,
                                        "link_name",
                                    )
                                    .map(crate::rust::sema::resolve::normalize_extern_link_name)
                                    .unwrap_or_else(|| es.name.clone());
                                    self.globals.push(crate::rust::hir::HirGlobal {
                                        id: gid,
                                        name: es.name.clone(),
                                        link_name,
                                        ty,
                                        is_mut: es.is_mut,
                                        is_extern: true,
                                        is_exported: false,
                                        is_thread_local: crate::rust::sema::resolve::has_attr(
                                            &eitem.attrs,
                                            "thread_local",
                                        ),
                                        is_used: crate::rust::sema::resolve::has_attr(
                                            &eitem.attrs,
                                            "used",
                                        ),
                                        link_section: crate::rust::sema::resolve::attr_str(
                                            &eitem.attrs,
                                            "link_section",
                                        )
                                        .map(crate::rust::sema::resolve::normalize_link_section),
                                        init: crate::rust::hir::HirGlobalInit::Zero,
                                        file: crate::rust::FileId(0),
                                        span: es.span,
                                    });
                                    self.modules[active_mod]
                                        .statics
                                        .insert(es.name.clone(), (gid, ty));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        for (stmt_idx, st) in block.stmts.iter().enumerate() {
            *steps += 1;
            if *steps > MAX_CONST_STEPS {
                return Err(RustError::new(
                    Phase::Sema,
                    st.span,
                    "constant evaluation step limit exceeded",
                ));
            }
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt {
                        pat,
                        ty,
                        init,
                        else_blk,
                    } = __ls.as_ref();
                    let ann = match ty {
                        Some(t) if !crate::rust::sema::body::ast_util::type_expr_has_infer(t) => {
                            Some(self.resolve_type(t, active_mod, self_ty)?)
                        }
                        _ => None,
                    };
                    let infer_slice_ref_mut = match ty {
                        Some(TypeExpr {
                            kind: TypeExprKind::Ref { mutable, inner },
                            ..
                        }) if matches!(inner.kind, TypeExprKind::Slice(_))
                            && crate::rust::sema::body::ast_util::type_expr_has_infer(inner) =>
                        {
                            Some(*mutable)
                        }
                        _ => None,
                    };
                    if let Some(ie) = init {
                        let mut eff_ie = ie;
                        while let ExprKind::Block { block: ib, .. } = &eff_ie.kind
                            && ib.stmts.is_empty()
                            && let Some(tail) = ib.tail.as_deref()
                        {
                            eff_ie = tail;
                        }
                        let inferred_hint = if ann.is_none()
                            && (matches!(&eff_ie.kind, ExprKind::Call { .. })
                                || matches!(
                                    &eff_ie.kind,
                                    ExprKind::MethodCall(__mc)
                                        if { let MethodCallExpr { method, .. } = __mc.as_ref(); matches!(method.as_str(), "unwrap" | "expect") }))
                        {
                            self.infer_const_let_hint_from_usage(
                                pat,
                                &block.stmts[stmt_idx + 1..],
                                block.tail.as_deref(),
                                active_mod,
                                self_ty,
                            )
                        } else {
                            None
                        };
                        let (v, t) = match self.eval_const_stmt_expr(
                            ie,
                            ann.or(inferred_hint),
                            active_mod,
                            self_ty,
                            steps,
                        )? {
                            ConstControl::Value(v, t) => (v, t),
                            ctrl => return Ok(ctrl),
                        };
                        let (v, eff_ty) = match ann {
                            Some(ann_ty) => (coerce_const_val(&self.types, v, t, ann_ty).0, ann_ty),
                            None => {
                                if let Some(is_mut) = infer_slice_ref_mut
                                    && let TypeKind::Ref { inner: r_in, .. } =
                                        self.types.get(t).clone()
                                    && let TypeKind::Array { elem, .. } =
                                        self.types.get(r_in).clone()
                                {
                                    let sl_ty = self.types.intern_slice(elem);
                                    let target_ty = self.types.intern_ref(is_mut, sl_ty);
                                    self.coerce_const_unsized(v, t, target_ty, ie.span)?
                                } else {
                                    (v, t)
                                }
                            }
                        };
                        let is_untyped_int_arr = ann.is_none()
                            && matches!(
                                &ie.kind,
                                ExprKind::ArrayRepeat { value, .. }
                                    if matches!(value.kind, ExprKind::IntLit { suffix: None, .. })
                            );
                        if let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pat.kind
                            && else_blk.is_none()
                        {
                            let fidx = self.const_env.len().saturating_sub(1);
                            if let Some(frame) = self.const_env.last_mut() {
                                frame.insert(name.clone(), (v, eff_ty));
                            }
                            if is_untyped_int_arr {
                                self.const_untyped_arrays.insert((fidx, name.clone()));
                            } else {
                                self.const_untyped_arrays.remove(&(fidx, name.clone()));
                            }
                        } else {
                            let mut bindings = Vec::new();
                            if self.match_const_pat(
                                pat,
                                &v,
                                eff_ty,
                                active_mod,
                                self_ty,
                                &mut bindings,
                            )? {
                                if let Some(frame) = self.const_env.last_mut() {
                                    for (bn, bv, bt) in bindings {
                                        frame.insert(bn, (bv, bt));
                                    }
                                }
                            } else if let Some(eb) = else_blk {
                                match self.eval_const_block(
                                    eb,
                                    expected_ty,
                                    active_mod,
                                    self_ty,
                                    steps,
                                )? {
                                    ConstControl::Value(_, _) => {}
                                    ctrl => return Ok(ctrl),
                                }
                            }
                        }
                    } else if let PatKind::Ident {
                        name, subpat: None, ..
                    } = &pat.kind
                        && let Some(frame) = self.const_env.last_mut()
                    {
                        frame.insert(name.clone(), (ConstVal::Unit, ann.unwrap_or(TY_UNIT)));
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    match self.eval_const_stmt_expr(expr, None, active_mod, self_ty, steps)? {
                        ConstControl::Value(_, _) => {}
                        ctrl => return Ok(ctrl),
                    }
                }
                StmtKind::Item(it) => match &it.kind {
                    ItemKind::Mod(__md)
                        if let ModDecl {
                            name,
                            items: Some(inner),
                        } = __md.as_ref() =>
                    {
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
                        if c.name == "_" {
                            continue;
                        }
                        let cty = self.resolve_type(&c.ty, active_mod, self_ty)?;
                        let (cv, _) =
                            self.eval_const_expr(&c.init, Some(cty), active_mod, self_ty)?;
                        self.modules[active_mod]
                            .consts
                            .insert(c.name.clone(), (cv, cty));
                    }
                    ItemKind::ExternBlock(_) => {}
                    ItemKind::Static(s) => {
                        let (gid, ty) = if let Some(&(g, t)) =
                            self.modules[active_mod].statics.get(&s.name)
                        {
                            (g, t)
                        } else {
                            let t = self.resolve_type(&s.ty, active_mod, self_ty)?;
                            let g = crate::rust::hir::GlobalId(self.globals.len() as u32);
                            let link_name = alloc::format!("__rs_cstatic_{}_{}", g.0, s.name);
                            self.globals.push(crate::rust::hir::HirGlobal {
                                id: g,
                                name: s.name.clone(),
                                link_name,
                                ty: t,
                                is_mut: s.is_mut,
                                is_extern: s.init.is_none(),
                                is_exported: false,
                                is_thread_local: crate::rust::sema::resolve::has_attr(
                                    &it.attrs,
                                    "thread_local",
                                ),
                                is_used: crate::rust::sema::resolve::has_attr(&it.attrs, "used"),
                                link_section: crate::rust::sema::resolve::attr_str(
                                    &it.attrs,
                                    "link_section",
                                )
                                .map(crate::rust::sema::resolve::normalize_link_section),
                                init: crate::rust::hir::HirGlobalInit::Zero,
                                file: crate::rust::FileId(0),
                                span: s.span,
                            });
                            self.modules[active_mod]
                                .statics
                                .insert(s.name.clone(), (g, t));
                            (g, t)
                        };
                        if let Some(init_expr) = &s.init {
                            let (cv, _) =
                                self.eval_const_expr(init_expr, Some(ty), active_mod, self_ty)?;
                            self.static_vals.insert(gid, cv.clone());
                            let sz = self.types.size_of(ty) as usize;
                            let mut bytes = alloc::vec![0u8; sz];
                            let mut relocs = Vec::new();
                            cv.encode(&self.types, ty, 0, &mut bytes, &mut relocs);
                            self.globals[gid.0 as usize].init =
                                if bytes.iter().all(|&b| b == 0) && relocs.is_empty() {
                                    crate::rust::hir::HirGlobalInit::Zero
                                } else {
                                    crate::rust::hir::HirGlobalInit::Bytes { bytes, relocs }
                                };
                        }
                    }
                    ItemKind::Fn(f) if f.is_const && f.generics.is_empty() => {
                        let fid = FnId(self.fn_sigs.len() as u32);
                        let mut p_tys = Vec::new();
                        for p in &f.params {
                            if let FnParam::Typed { ty, .. } = p {
                                p_tys.push(
                                    self.resolve_type(ty, active_mod, self_ty)
                                        .unwrap_or(TY_UNIT),
                                );
                            }
                        }
                        let r_ty = f
                            .ret
                            .as_ref()
                            .and_then(|r| self.resolve_type(r, active_mod, self_ty).ok())
                            .unwrap_or(TY_UNIT);
                        let link_name = alloc::format!("__rs_const_local_{}_{}", fid.0, f.name);
                        self.fn_sigs.push(crate::rust::sema::FnSig {
                            name: f.name.clone(),
                            link_name: link_name.clone(),
                            is_exported: false,
                            is_c_abi: false,
                            is_inline: true,
                            is_always_inline: false,
                            is_noinline: false,
                            is_cold: false,
                            self_param: None,
                            params: p_tys.clone(),
                            ret: r_ty,
                            rpit_sig: None,
                            is_rpit: false,
                            needs_rpit_body: false,
                        });
                        let core_fid = self
                            .files
                            .iter()
                            .position(|sf| sf.path == "<core>")
                            .map(|i| crate::rust::FileId(i as u32))
                            .unwrap_or(crate::rust::FileId(0));
                        let mut locals = Vec::with_capacity(p_tys.len());
                        let mut params = Vec::with_capacity(p_tys.len());
                        for (i, &pt) in p_tys.iter().enumerate() {
                            let lid = crate::rust::hir::LocalId(i as u32);
                            locals.push(crate::rust::hir::HirLocal {
                                id: lid,
                                name: alloc::format!("__{i}"),
                                ty: pt,
                                is_mut: false,
                                is_param: true,
                                span: f.span,
                            });
                            params.push((lid, pt));
                        }
                        self.drop_glue_fn_ids.insert(fid);
                        self.completed_hir_fns.push(crate::rust::hir::HirFn {
                            id: fid,
                            name: f.name.clone(),
                            link_name,
                            is_exported: false,
                            is_c_abi: false,
                            is_inline: true,
                            is_always_inline: false,
                            is_noinline: false,
                            is_cold: false,
                            params,
                            ret: r_ty,
                            locals,
                            body: crate::rust::hir::HirBlock {
                                stmts: Vec::new(),
                                tail: Some(alloc::boxed::Box::new(crate::rust::hir::HirExpr {
                                    kind: crate::rust::hir::HirExprKind::Loop {
                                        label_id: 0,
                                        body: alloc::boxed::Box::new(crate::rust::hir::HirBlock {
                                            stmts: Vec::new(),
                                            tail: None,
                                            ty: TY_UNIT,
                                            span: f.span,
                                        }),
                                    },
                                    ty: TY_NEVER,
                                    span: f.span,
                                })),
                                ty: TY_NEVER,
                                span: f.span,
                            },
                            async_meta: None,
                            file: core_fid,
                            span: f.span,
                        });
                        self.const_fns.insert(
                            fid,
                            (active_mod, self_ty, alloc::rc::Rc::new(f.as_ref().clone())),
                        );
                        self.modules[active_mod].fns.insert(f.name.clone(), fid);
                    }
                    ItemKind::Fn(f) if !f.generics.is_empty() => {
                        let gid =
                            crate::rust::sema::generics::GenericFnId(self.generic_fns.len() as u32);
                        self.generic_fns
                            .push(crate::rust::sema::generics::GenericFnTemplate {
                                mod_id: active_mod,
                                file: crate::rust::FileId(0),
                                name: f.name.clone(),
                                decl: f.as_ref().clone(),
                                attrs: it.attrs.clone(),
                            });
                        self.modules[active_mod]
                            .generic_fns
                            .insert(f.name.clone(), gid);
                    }
                    ItemKind::Fn(f) if !f.is_const && f.generics.is_empty() => {
                        let fid = self.register_local_fn(
                            active_mod,
                            crate::rust::FileId(0),
                            self_ty,
                            f,
                            &it.attrs,
                        )?;
                        self.modules[active_mod].fns.insert(f.name.clone(), fid);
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
                        let tid =
                            self.types
                                .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                                    name: s.name.clone(),
                                    is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                                    repr,
                                    fields,
                                    size,
                                    align,
                                })));
                        self.modules[active_mod].types.insert(s.name.clone(), tid);
                    }
                    ItemKind::TypeAlias(__ta)
                        if let TypeAliasDecl { name, generics, ty } = __ta.as_ref()
                            && generics.is_empty() =>
                    {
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
                                decl: alloc::rc::Rc::new(t.as_ref().clone()),
                            });
                        self.modules[active_mod].traits.insert(t.name.clone(), tid);
                    }
                    ItemKind::Impl(imp) => {
                        if imp.is_negative {
                            continue;
                        }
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
                                    block: alloc::rc::Rc::new(imp.as_ref().clone()),
                                });
                        } else if !imp.generics.is_empty() {
                            self.generic_impls.push(
                                crate::rust::sema::generics::GenericImplTemplate {
                                    mod_id: active_mod,
                                    file: crate::rust::FileId(0),
                                    block: alloc::rc::Rc::new(imp.as_ref().clone()),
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

    fn infer_const_var_ty_in_expr(
        &mut self,
        var_name: &str,
        expr: &Expr,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        let is_var = |e: &Expr| {
            matches!(
                &e.kind,
                ExprKind::Path { segs, args: __pa } if segs.len() == 1
                    && segs[0] == var_name
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
            )
        };
        match &expr.kind {
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path,
                    ty_args,
                    fields,
                    base,
                } = __sl.as_ref();
                for (fname, fexpr) in fields {
                    if let ExprKind::Path { segs, args: __pa } = &fexpr.kind
                        && segs.len() == 1
                        && segs[0] == var_name
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                    {
                        let st_ty = if !ty_args.is_empty() {
                            self.resolve_generic_type_path(path, mod_id)
                                .and_then(|gid| {
                                    self.instantiate_generic_type(
                                        gid, ty_args, mod_id, self_ty, expr.span,
                                    )
                                    .ok()
                                })
                        } else {
                            self.resolve_type_path(path, mod_id, self_ty)
                        };
                        if let Some(sty) = st_ty
                            && let TypeKind::Struct(st) = self.types.get(sty)
                            && let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                        {
                            return Some(fi.ty);
                        }
                    }
                    if let Some(t) =
                        self.infer_const_var_ty_in_expr(var_name, fexpr, mod_id, self_ty)
                    {
                        return Some(t);
                    }
                }
                if let Some(b) = base {
                    return self.infer_const_var_ty_in_expr(var_name, b, mod_id, self_ty);
                }
                None
            }
            ExprKind::Assign { lhs, rhs } => {
                if is_var(rhs) {
                    match &lhs.kind {
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() == 1
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty() =>
                        {
                            if let Some((_, lty)) = self.lookup_const_local(&segs[0]) {
                                return Some(lty);
                            }
                        }
                        ExprKind::Index { base, .. } => {
                            if let ExprKind::Path { segs, args: __pa } = &base.kind
                                && segs.len() == 1
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && let Some((_, bty)) = self.lookup_const_local(&segs[0])
                            {
                                let inner = self.types.deref_inner(bty).unwrap_or(bty);
                                if let TypeKind::Array { elem, .. } | TypeKind::Slice(elem) =
                                    self.types.get(inner)
                                {
                                    return Some(*elem);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                self.infer_const_var_ty_in_expr(var_name, rhs, mod_id, self_ty)
            }
            ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => self
                .infer_const_var_ty_in_stmts(
                    var_name,
                    &block.stmts,
                    block.tail.as_deref(),
                    mod_id,
                    self_ty,
                ),
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .infer_const_var_ty_in_stmts(
                    var_name,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    mod_id,
                    self_ty,
                )
                .or_else(|| {
                    else_expr.as_deref().and_then(|ee| {
                        self.infer_const_var_ty_in_expr(var_name, ee, mod_id, self_ty)
                    })
                }),
            ExprKind::Loop { body, .. } => self.infer_const_var_ty_in_stmts(
                var_name,
                &body.stmts,
                body.tail.as_deref(),
                mod_id,
                self_ty,
            ),
            ExprKind::While(__wh) => {
                let WhileExpr { body, .. } = __wh.as_ref();
                self.infer_const_var_ty_in_stmts(
                    var_name,
                    &body.stmts,
                    body.tail.as_deref(),
                    mod_id,
                    self_ty,
                )
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => es
                .iter()
                .find_map(|e| self.infer_const_var_ty_in_expr(var_name, e, mod_id, self_ty)),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    if let Some((ety, vidx)) = self.resolve_enum_variant_path(segs, mod_id, self_ty)
                        && let TypeKind::Enum(et) = self.types.get(ety).clone()
                        && let Some(v) = et.variants.get(vidx)
                    {
                        for (a, fi) in args.iter().zip(v.fields.iter()) {
                            if is_var(a) {
                                return Some(fi.ty);
                            }
                        }
                    } else if segs.len() >= 2
                        && let Some(egid) =
                            self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
                        && let Some(vname) = segs.last()
                    {
                        let eff_gid = self.unwrap_generic_type_alias(egid);
                        if let Some(st) = self_ty
                            && let TypeKind::Struct(st_info) = self.types.get(st).clone()
                        {
                            for sf in &st_info.fields {
                                if self
                                    .mono_type_origin
                                    .get(&sf.ty)
                                    .is_some_and(|(og, _)| *og == eff_gid)
                                    && let TypeKind::Enum(et) = self.types.get(sf.ty).clone()
                                    && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                                {
                                    for (a, fi) in args.iter().zip(v.fields.iter()) {
                                        if is_var(a) {
                                            return Some(fi.ty);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                args.iter()
                    .find_map(|e| self.infer_const_var_ty_in_expr(var_name, e, mod_id, self_ty))
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr { args, .. } = __mc.as_ref();
                args.iter()
                    .find_map(|e| self.infer_const_var_ty_in_expr(var_name, e, mod_id, self_ty))
            }
            _ => None,
        }
    }

    fn infer_const_var_ty_in_stmts(
        &mut self,
        var_name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        for st in stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) =
                        self.infer_const_var_ty_in_expr(var_name, expr, mod_id, self_ty)
                    {
                        return Some(t);
                    }
                }
                StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                    if let Some(t) = self.infer_const_var_ty_in_expr(var_name, ie, mod_id, self_ty)
                    {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        tail.and_then(|t| self.infer_const_var_ty_in_expr(var_name, t, mod_id, self_ty))
    }

    fn infer_const_let_hint_from_usage(
        &mut self,
        pat: &Pat,
        rest_stmts: &[Stmt],
        tail: Option<&Expr>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        match &pat.kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self.infer_const_var_ty_in_stmts(name, rest_stmts, tail, mod_id, self_ty),
            PatKind::Tuple {
                elems,
                rest_pos: None,
            } => {
                let mut elem_tys = Vec::with_capacity(elems.len());
                let mut any = false;
                for ep in elems {
                    let found = if let PatKind::Ident {
                        name, subpat: None, ..
                    } = &ep.kind
                    {
                        self.infer_const_var_ty_in_stmts(name, rest_stmts, tail, mod_id, self_ty)
                    } else {
                        None
                    };
                    if let Some(t) = found {
                        any = true;
                        elem_tys.push(t);
                    } else {
                        elem_tys.push(TY_NEVER);
                    }
                }
                if any {
                    Some(self.types.intern_tuple(elem_tys))
                } else {
                    None
                }
            }
            PatKind::TupleStruct(__ts)
                if let TupleStructPat { path, elems, .. } = __ts.as_ref()
                    && elems.len() == 1
                    && path.last().map(String::as_str) == Some("Some") =>
            {
                if let PatKind::Ident {
                    name, subpat: None, ..
                } = &elems[0].kind
                    && let Some(inner) =
                        self.infer_const_var_ty_in_stmts(name, rest_stmts, tail, mod_id, self_ty)
                    && let Some(opt_gid) = self.core_option_gid()
                {
                    self.instantiate_generic_type_mono(
                        opt_gid,
                        vec![crate::rust::sema::generics::MonoArg::Type(inner)],
                        pat.span,
                    )
                    .ok()
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
