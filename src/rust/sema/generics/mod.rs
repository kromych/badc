//! Generic item templates, substitution environments, structural type
//! unification, and on-demand monomorphization for functions, methods,
//! structs, enums, unions, and type aliases.

mod traits;
mod unify;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::const_eval::ConstVal;
use super::{
    FnSig, GidNameRef, PendingFn, Sema, TypeNameRef, VariantSpec, compute_link_name, has_attr,
    parse_inline_attrs,
};

pub(crate) type VtableSlot = (Option<TraitId>, String, Option<(FnDecl, usize)>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenericTypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenericFnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraitId(pub u32);

#[derive(Debug, Clone)]
pub(crate) struct TraitTemplate {
    pub mod_id: usize,
    pub file: FileId,
    pub decl: Rc<TraitDecl>,
}

#[derive(Debug, Clone)]
pub(crate) struct TraitImplTemplate {
    pub mod_id: usize,
    pub file: FileId,
    pub trait_id: Option<TraitId>,
    pub resolved_target: Option<TypeId>,
    pub block: Rc<ImplBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum MonoArg {
    Type(TypeId),
    Const(i128),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SubstEnv {
    pub types: BTreeMap<String, TypeId>,
    pub consts: BTreeMap<String, (i128, TypeId)>,
    pub trait_bound_args: BTreeMap<String, Vec<(TraitId, Vec<TypeId>)>>,
    pub ty_trait_bound_args: BTreeMap<TypeId, Vec<(TraitId, Vec<TypeId>)>>,
    pub trait_header_bound: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum GenericTypeKind {
    Struct(StructDecl),
    Enum(EnumDecl),
    Union(UnionDecl),
    Alias(TypeExpr),
    OpaqueAlias(TypeExpr),
}

#[derive(Debug, Clone)]
pub(crate) struct GenericTypeTemplate {
    pub mod_id: usize,
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub repr: Repr,
    pub kind: GenericTypeKind,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericFnTemplate {
    pub mod_id: usize,
    pub file: FileId,
    pub name: String,
    pub decl: FnDecl,
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericImplTemplate {
    pub mod_id: usize,
    pub file: FileId,
    pub block: Rc<ImplBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum MonoFnKey {
    Free(GenericFnId),
    ImplMethod {
        impl_idx: usize,
        method_name: String,
    },
    TraitMethod {
        impl_idx: usize,
        method_name: String,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct ClosureInfo {
    pub env_ty: TypeId,
    pub call_fn: FnId,
    pub plain_fn: Option<FnId>,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub consumes_env: bool,
    pub wildcard_ref_param_mask: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct RpitFnSig {
    pub params: Vec<TypeId>,
    pub ret: TypeId,
}

const MAX_MONO_INSTANCES: usize = 1_048_576;
const MAX_MONO_DEPTH: usize = 128;

impl Sema {
    pub(crate) fn push_subst(&mut self, env: SubstEnv) {
        self.subst_stack.push(env);
    }

    pub(crate) fn pop_subst(&mut self) {
        self.subst_stack.pop();
    }

    pub(crate) fn lookup_subst_type(&self, name: &str) -> Option<TypeId> {
        self.subst_stack.last()?.types.get(name).copied()
    }

    pub(crate) fn lookup_subst_const(&self, name: &str) -> Option<(i128, TypeId)> {
        self.subst_stack.last()?.consts.get(name).copied()
    }

    pub(crate) fn resolve_generic_type_path(
        &self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<GenericTypeId> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            if let Some(&gid) = self.modules[mod_id].generic_types.get(name) {
                return Some(gid);
            }
            if self.modules[mod_id].types.contains_key(name) {
                return None;
            }
            if let Some(pm) = self.prelude_mod_id
                && let Some(&gid) = self.modules[pm].generic_types.get(name)
            {
                return Some(gid);
            }
            let mut cur = self.modules[mod_id].parent;
            while let Some(m) = cur {
                if let Some(&gid) = self.modules[m].generic_types.get(name) {
                    return Some(gid);
                }
                if self.modules[m].types.contains_key(name) {
                    return None;
                }
                cur = self.modules[m].parent;
            }
            return None;
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        let last = segs.last()?;
        self.modules[target_mod].generic_types.get(last).copied()
    }

    pub(crate) fn resolve_generic_enum_variant_path(
        &self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<(GenericTypeId, usize)> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&ev) = self.modules[m].generic_enum_variants.get(name) {
                    return Some(ev);
                }
                cur = self.modules[m].parent;
            }
            if let Some(pm) = self.prelude_mod_id
                && let Some(&ev) = self.modules[pm].generic_enum_variants.get(name)
            {
                return Some(ev);
            }
            return None;
        }
        let vname = segs.last()?;
        if let Some(target_mod) = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)
            && let Some(&ev) = self.modules[target_mod].generic_enum_variants.get(vname)
        {
            return Some(ev);
        }
        let gid = self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)?;
        let mut cur_gid = gid;
        for _ in 0..8 {
            let tpl = &self.generic_types[cur_gid.0 as usize];
            match &tpl.kind {
                GenericTypeKind::Enum(ed) => {
                    if let Some(idx) = ed.variants.iter().position(|v| v.name == *vname) {
                        return Some((cur_gid, idx));
                    }
                    return None;
                }
                GenericTypeKind::Alias(te) => {
                    if let TypeExprKind::Path {
                        segs: target_segs, ..
                    } = &te.kind
                        && let Some(next_gid) =
                            self.resolve_generic_type_path(target_segs, tpl.mod_id)
                    {
                        cur_gid = next_gid;
                        continue;
                    }
                    return None;
                }
                _ => return None,
            }
        }
        None
    }

    pub(crate) fn resolve_trait_path(&self, segs: &[String], mod_id: usize) -> Option<TraitId> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&tid) = self.modules[m].traits.get(name) {
                    return Some(tid);
                }
                cur = self.modules[m].parent;
            }
            if let Some(pm) = self.prelude_mod_id
                && let Some(&tid) = self.modules[pm].traits.get(name)
            {
                return Some(tid);
            }
            return None;
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        let last = segs.last()?;
        self.modules[target_mod].traits.get(last).copied()
    }

    pub(crate) fn resolve_generic_fn_path(
        &self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<GenericFnId> {
        if segs.is_empty() {
            return None;
        }
        if segs.len() == 1 {
            let name = &segs[0];
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                if let Some(&gid) = self.modules[m].generic_fns.get(name) {
                    return Some(gid);
                }
                if self.modules[m].fns.contains_key(name) {
                    return None;
                }
                cur = self.modules[m].parent;
            }
            if let Some(pm) = self.prelude_mod_id
                && let Some(&gid) = self.modules[pm].generic_fns.get(name)
            {
                return Some(gid);
            }
            return None;
        }
        let last = segs.last()?;
        if segs.len() == 2
            && segs[0] == "char"
            && let Some(cm) = self.core_mod_id
            && let Some(&cmod) = self.modules[cm].submodules.get("char")
            && let Some(&gid) = self.modules[cmod].generic_fns.get(last)
        {
            return Some(gid);
        }
        let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
        self.modules[target_mod].generic_fns.get(last).copied()
    }

    /// Evaluate a `GenericArg` as a compile-time constant integer for a `const N: Ty` parameter.
    pub(crate) fn eval_generic_const_arg(
        &mut self,
        arg: &GenericArg,
        expected_ty: TypeId,
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
    ) -> Result<i128, RustError> {
        match arg {
            GenericArg::Const(e) => {
                let (cv, _) = self.eval_const_expr(e, Some(expected_ty), mod_id, self_ty)?;
                cv.as_i128().ok_or_else(|| {
                    RustError::new(
                        Phase::Sema,
                        e.span,
                        "const generic argument must evaluate to an integer, bool, or char",
                    )
                })
            }
            GenericArg::Type(te) => {
                // Single-segment identifier parsed as a type arg, e.g. `ArrayBuf<i32, N>`.
                if let TypeExprKind::Path { segs, args } = &te.kind
                    && args.is_empty()
                {
                    let fake = Expr {
                        kind: ExprKind::Path {
                            segs: segs.clone(),
                            args: PathArgs::EMPTY,
                        },
                        span: te.span,
                    };
                    let (cv, _) =
                        self.eval_const_expr(&fake, Some(expected_ty), mod_id, self_ty)?;
                    return cv.as_i128().ok_or_else(|| {
                        RustError::new(
                            Phase::Sema,
                            te.span,
                            "const generic argument must evaluate to an integer, bool, or char",
                        )
                    });
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    "expected const generic argument, found type",
                ))
            }
        }
    }

    /// Resolve a `GenericArg` as a concrete `TypeId` for a type parameter.
    pub(crate) fn eval_generic_type_arg(
        &mut self,
        arg: &GenericArg,
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: Span,
    ) -> Result<TypeId, RustError> {
        match arg {
            GenericArg::Type(te) => self.resolve_type(te, mod_id, self_ty),
            GenericArg::Const(_) => Err(RustError::new(
                Phase::Sema,
                span,
                "expected type generic argument, found constant",
            )),
        }
    }

    /// Instantiate a generic type template from syntactic `GenericArg`s.
    pub(crate) fn instantiate_generic_type(
        &mut self,
        gid: GenericTypeId,
        raw_args: &[GenericArg],
        caller_mod: usize,
        caller_self: Option<TypeId>,
        span: Span,
    ) -> Result<TypeId, RustError> {
        let (tpl_mod, tpl_name, tpl_generics, dyn_alias_fallback) = {
            let t = &self.generic_types[gid.0 as usize];
            let dyn_fb = match &t.kind {
                GenericTypeKind::Alias(te) => match &te.kind {
                    TypeExprKind::DynTrait(__dt)
                        if let DynTraitTypeExpr {
                            path,
                            args,
                            fn_bound,
                            ..
                        } = __dt.as_ref()
                            && args.is_empty() =>
                    {
                        Some(TypeExpr {
                            kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                                path: path.clone(),
                                args: Vec::new(),
                                assoc_bindings: Vec::new(),
                                fn_bound: fn_bound.clone(),
                            })),
                            span: te.span,
                        })
                    }
                    _ => None,
                },
                _ => None,
            };
            (t.mod_id, t.name.clone(), t.generics.clone(), dyn_fb)
        };
        if raw_args.len() > tpl_generics.len() {
            return Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "type `{tpl_name}` expects at most {} generic argument(s), found {}",
                    tpl_generics.len(),
                    raw_args.len()
                ),
            ));
        }

        let mut subst = SubstEnv::default();
        let mut mono_args = Vec::with_capacity(tpl_generics.len());

        for (i, gp) in tpl_generics.iter().enumerate() {
            match gp {
                GenericParam::Type(__tp) => {
                    let TypeGenericParam { name, default, .. } = __tp.as_ref();
                    let tid = if let Some(arg) = raw_args.get(i) {
                        match self.eval_generic_type_arg(arg, caller_mod, caller_self, span) {
                            Ok(t) => t,
                            Err(err) => {
                                if self.layouts_resolved
                                    && let Some(ref fb_te) = dyn_alias_fallback
                                {
                                    return self.resolve_type(fb_te, tpl_mod, None);
                                }
                                return Err(err);
                            }
                        }
                    } else if let Some(def_ty) = default {
                        self.push_subst(subst.clone());
                        let res = self.resolve_type(def_ty, tpl_mod, None);
                        self.pop_subst();
                        match res {
                            Ok(t) => t,
                            Err(err) => {
                                if self.layouts_resolved
                                    && let Some(ref fb_te) = dyn_alias_fallback
                                {
                                    return self.resolve_type(fb_te, tpl_mod, None);
                                }
                                return Err(err);
                            }
                        }
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!("missing generic type argument `{name}` for `{tpl_name}`"),
                        ));
                    };
                    subst.types.insert(name.clone(), tid);
                    mono_args.push(MonoArg::Type(tid));
                }
                GenericParam::Const(__cp) => {
                    let ConstGenericParam {
                        name, ty, default, ..
                    } = __cp.as_ref();
                    self.push_subst(subst.clone());
                    let cty = self.resolve_type(ty, tpl_mod, None);
                    self.pop_subst();
                    let cty = cty?;
                    let val = if let Some(arg) = raw_args.get(i) {
                        self.eval_generic_const_arg(arg, cty, caller_mod, caller_self, span)?
                    } else if let Some(def_expr) = default {
                        self.push_subst(subst.clone());
                        let res = self.eval_const_expr(def_expr, Some(cty), tpl_mod, None);
                        self.pop_subst();
                        let (cv, _) = res?;
                        cv.as_i128().ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                def_expr.span,
                                "const generic default must be integer, bool, or char",
                            )
                        })?
                    } else {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!("missing const generic argument `{name}` for `{tpl_name}`"),
                        ));
                    };
                    subst.consts.insert(name.clone(), (val, cty));
                    mono_args.push(MonoArg::Const(val));
                }
            }
        }

        self.instantiate_generic_type_mono(gid, mono_args, span)
    }

    /// Instantiate a generic type template from concrete `MonoArg`s, with full memoization.
    pub(crate) fn instantiate_generic_type_mono(
        &mut self,
        gid: GenericTypeId,
        mono_args: Vec<MonoArg>,
        span: Span,
    ) -> Result<TypeId, RustError> {
        let cache_key = (gid, mono_args.clone());
        if let Some(&existing) = self.mono_types.get(&cache_key) {
            return Ok(existing);
        }
        if self.mono_types.len() >= MAX_MONO_INSTANCES || self.subst_stack.len() >= MAX_MONO_DEPTH {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "monomorphization recursion limit exceeded for generic types",
            ));
        }

        let tpl = self.generic_types[gid.0 as usize].clone();
        let subst = self.build_subst_env(&tpl.generics, &mono_args, tpl.mod_id)?;
        let inst_name = self.format_mono_name(&tpl.name, &mono_args);

        match &tpl.kind {
            GenericTypeKind::Alias(target_ty) => {
                self.push_subst(subst);
                let resolved = self.resolve_type(target_ty, tpl.mod_id, None);
                self.pop_subst();
                let tid = resolved?;
                self.mono_types.insert(cache_key, tid);
                Ok(tid)
            }
            GenericTypeKind::OpaqueAlias(target_ty) => {
                self.push_subst(subst);
                let resolved = self.resolve_type(target_ty, tpl.mod_id, None);
                self.pop_subst();
                let underlying = resolved?;
                let repr = Repr {
                    is_transparent: true,
                    ..Repr::default()
                };
                let (fields, size, align) = self.types.layout_fields_with_tail_pin(
                    &[(String::from("0"), underlying)],
                    repr,
                    false,
                );
                let ty_id = self.types.push(TypeKind::Struct(Rc::new(StructType {
                    name: inst_name,
                    is_tuple: true,
                    repr,
                    fields,
                    size,
                    align,
                })));
                self.mono_types.insert(cache_key, ty_id);
                self.mono_type_origin.insert(ty_id, (gid, mono_args));
                self.opaque_alias_underlying.insert(ty_id, underlying);
                Ok(ty_id)
            }
            GenericTypeKind::Struct(sd) => {
                let ty_id = self.types.push(TypeKind::Struct(Rc::new(StructType {
                    name: inst_name,
                    is_tuple: matches!(sd.kind, StructKind::Tuple(_)),
                    repr: tpl.repr,
                    fields: Vec::new(),
                    size: 0,
                    align: 1,
                })));
                self.mono_types.insert(cache_key.clone(), ty_id);
                self.mono_type_origin.insert(ty_id, (gid, mono_args));

                self.push_subst(subst);
                let mut flist = Vec::new();
                let res: Result<(), RustError> = (|| {
                    match &sd.kind {
                        StructKind::Unit => {}
                        StructKind::Tuple(tfs) => {
                            for (i, tf) in tfs.iter().enumerate() {
                                let ft = self.resolve_type(&tf.ty, tpl.mod_id, Some(ty_id))?;
                                flist.push((format!("{i}"), ft));
                            }
                        }
                        StructKind::Named(nfs) => {
                            for nf in nfs {
                                let ft = self.resolve_type(&nf.ty, tpl.mod_id, Some(ty_id))?;
                                flist.push((nf.name.clone(), ft));
                                if let Some(def) = &nf.default {
                                    self.struct_field_defaults.insert(
                                        (ty_id, nf.name.clone()),
                                        (def.clone(), tpl.mod_id),
                                    );
                                }
                            }
                        }
                    }
                    Ok(())
                })();
                self.pop_subst();
                if let Err(e) = res {
                    self.mono_types.remove(&cache_key);
                    self.mono_type_origin.remove(&ty_id);
                    return Err(e);
                }

                let pin_last = flist.len() > 1
                    && match &sd.kind {
                        StructKind::Named(nfs) => nfs.last().is_some_and(|f| {
                            tpl.generics.iter().any(|gp| match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    crate::rust::sema::body::ast_util::type_expr_mentions_ident(
                                        &f.ty, name,
                                    )
                                }
                                _ => false,
                            })
                        }),
                        StructKind::Tuple(tfs) => tfs.last().is_some_and(|f| {
                            tpl.generics.iter().any(|gp| match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    crate::rust::sema::body::ast_util::type_expr_mentions_ident(
                                        &f.ty, name,
                                    )
                                }
                                _ => false,
                            })
                        }),
                        StructKind::Unit => false,
                    };
                if pin_last {
                    self.types.mark_pin_last(ty_id);
                }
                let (fields, size, align) = self
                    .types
                    .layout_fields_with_tail_pin(&flist, tpl.repr, pin_last);
                if let TypeKind::Struct(st) = self.types.get_mut(ty_id) {
                    let st = Rc::make_mut(st);
                    st.fields = fields;
                    st.size = size;
                    st.align = align;
                }
                if self.types.len() > (ty_id.0 as usize) + 1 {
                    let mut layout_changed = false;
                    while self
                        .types
                        .recompute_aggregate_layouts_from(ty_id.0 as usize)
                    {
                        layout_changed = true;
                    }
                    if layout_changed {
                        self.needs_drop_cache.clear();
                    }
                }
                Ok(ty_id)
            }
            GenericTypeKind::Union(ud) => {
                let ty_id = self.types.push(TypeKind::Union(UnionType {
                    name: inst_name,
                    repr: tpl.repr,
                    fields: Vec::new(),
                    size: 0,
                    align: 1,
                }));
                self.mono_types.insert(cache_key.clone(), ty_id);
                self.mono_type_origin.insert(ty_id, (gid, mono_args));

                self.push_subst(subst);
                let mut flist = Vec::new();
                let res: Result<(), RustError> = (|| {
                    for nf in &ud.fields {
                        let ft = self.resolve_type(&nf.ty, tpl.mod_id, Some(ty_id))?;
                        flist.push((nf.name.clone(), ft));
                    }
                    Ok(())
                })();
                self.pop_subst();
                if let Err(e) = res {
                    self.mono_types.remove(&cache_key);
                    self.mono_type_origin.remove(&ty_id);
                    return Err(e);
                }

                let (fields, size, align) = self.types.layout_union(&flist, tpl.repr);
                if let TypeKind::Union(ut) = self.types.get_mut(ty_id) {
                    ut.fields = fields;
                    ut.size = size;
                    ut.align = align;
                }
                if self.types.len() > (ty_id.0 as usize) + 1 {
                    let mut layout_changed = false;
                    while self
                        .types
                        .recompute_aggregate_layouts_from(ty_id.0 as usize)
                    {
                        layout_changed = true;
                    }
                    if layout_changed {
                        self.needs_drop_cache.clear();
                    }
                }
                Ok(ty_id)
            }
            GenericTypeKind::Enum(ed) => {
                let ty_id = self.types.push(TypeKind::Enum(Rc::new(EnumType {
                    name: inst_name,
                    repr: tpl.repr,
                    tag_ty: TY_I32,
                    has_payload: false,
                    payload_offset: 0,
                    variants: Vec::new(),
                    size: 4,
                    align: 4,
                    niche: None,
                    is_stub: true,
                    tagless_zst: false,
                })));
                self.mono_types.insert(cache_key.clone(), ty_id);
                self.mono_type_origin.insert(ty_id, (gid, mono_args));

                self.push_subst(subst);
                let mut vlist: Vec<VariantSpec> = Vec::new();
                let res: Result<(), RustError> = (|| {
                    let mut next_disc: i128 = 0;
                    for v in &ed.variants {
                        let disc = if let Some(dexpr) = &v.discriminant {
                            let (cv, _) = self.eval_const_expr(
                                dexpr,
                                Some(TY_ISIZE),
                                tpl.mod_id,
                                Some(ty_id),
                            )?;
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
                                    let ft = self.resolve_type(&tf.ty, tpl.mod_id, Some(ty_id))?;
                                    vfields.push((format!("{i}"), ft));
                                }
                            }
                            StructKind::Named(nfs) => {
                                for nf in nfs {
                                    let ft = self.resolve_type(&nf.ty, tpl.mod_id, Some(ty_id))?;
                                    vfields.push((nf.name.clone(), ft));
                                }
                            }
                        }
                        vlist.push((v.name.clone(), disc, is_tuple, vfields));
                    }
                    Ok(())
                })();
                self.pop_subst();
                if let Err(e) = res {
                    self.mono_types.remove(&cache_key);
                    self.mono_type_origin.remove(&ty_id);
                    return Err(e);
                }

                let lay = self.layout_enum(tpl.repr, &vlist);
                if let TypeKind::Enum(et) = self.types.get_mut(ty_id) {
                    let et = Rc::make_mut(et);
                    et.tag_ty = lay.tag_ty;
                    et.has_payload = lay.has_payload;
                    et.payload_offset = lay.payload_offset;
                    et.variants = lay.variants;
                    et.size = lay.size;
                    et.align = lay.align;
                    et.niche = lay.niche;
                    et.is_stub = false;
                    et.tagless_zst = lay.tagless_zst;
                }
                if self.types.len() > (ty_id.0 as usize) + 1 {
                    let mut layout_changed = false;
                    while self
                        .types
                        .recompute_aggregate_layouts_from(ty_id.0 as usize)
                    {
                        layout_changed = true;
                    }
                    if layout_changed {
                        self.needs_drop_cache.clear();
                    }
                }
                Ok(ty_id)
            }
        }
    }

    pub(crate) fn build_subst_env(
        &mut self,
        generics: &[GenericParam],
        mono_args: &[MonoArg],
        mod_id: usize,
    ) -> Result<SubstEnv, RustError> {
        let mut subst = SubstEnv::default();
        for (gp, arg) in generics.iter().zip(mono_args.iter()) {
            match (gp, arg) {
                (GenericParam::Type(__tp), MonoArg::Type(tid)) => {
                    let TypeGenericParam { name, .. } = __tp.as_ref();
                    subst.types.insert(name.clone(), *tid);
                }
                (GenericParam::Const(__cp), MonoArg::Const(val)) => {
                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                    self.push_subst(subst.clone());
                    let cty = self.resolve_type(ty, mod_id, None);
                    self.pop_subst();
                    subst.consts.insert(name.clone(), (*val, cty?));
                }
                _ => {}
            }
        }
        if !generics.is_empty() {
            self.bind_generic_trait_bound_args(generics, mod_id, None, &mut subst);
        }
        Ok(subst)
    }

    pub(crate) fn format_mono_name(&self, base: &str, args: &[MonoArg]) -> String {
        if args.is_empty() {
            return String::from(base);
        }
        let parts: Vec<String> = args
            .iter()
            .map(|a| match a {
                MonoArg::Type(t) => self.types.type_name(*t),
                MonoArg::Const(v) => format!("{v}"),
            })
            .collect();
        format!("{base}<{}>", parts.join(", "))
    }

    /// Find a generic `impl` targeting a generic type template `gid` that defines an
    /// associated function `fn_name` (used for unannotated `Pair::new(1, 2)` calls).
    pub(crate) fn find_generic_impl_for_type_template_prefilled(
        &mut self,
        gid: GenericTypeId,
        fn_name: &str,
        prefilled: &[Option<MonoArg>],
    ) -> Option<(usize, GenericImplTemplate, FnDecl, Vec<Attr>)> {
        self.find_generic_impl_for_type_template_prefilled_ex(gid, fn_name, prefilled, &[])
    }

    pub(crate) fn find_generic_impl_for_type_template_prefilled_ex(
        &mut self,
        gid: GenericTypeId,
        fn_name: &str,
        prefilled: &[Option<MonoArg>],
        arg_heads: &[Option<GenericTypeId>],
    ) -> Option<(usize, GenericImplTemplate, FnDecl, Vec<Attr>)> {
        if prefilled.iter().all(Option::is_none) && arg_heads.iter().all(Option::is_none) {
            return self.find_generic_impl_for_type_template(gid, fn_name);
        }
        self.sync_generic_impl_index();
        let cands = self
            .generic_impl_by_gid_method
            .get(&GidNameRef(gid, fn_name))?
            .clone();
        for (idx, item_idx) in cands {
            let imp = self.generic_impls[idx].clone();
            let Some(it) = imp.block.items.get(item_idx) else {
                continue;
            };
            let ItemKind::Fn(f) = &it.kind else {
                continue;
            };
            if f.name != fn_name {
                continue;
            }
            let TypeExprKind::Path { args: targs, .. } = &imp.block.target.kind else {
                continue;
            };
            let mut compat = true;
            let saved = core::mem::take(&mut self.subst_stack);
            for (i, targ) in targs.iter().enumerate() {
                let pf = prefilled.get(i).and_then(Option::as_ref);
                let ah = arg_heads.get(i).copied().flatten();
                if let GenericArg::Type(te) = targ {
                    let is_param = match &te.kind {
                        TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                            imp.block.generics.iter().any(|gp| {
                                matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                            })
                        }
                        _ => false,
                    };
                    if !is_param {
                        if let Some(MonoArg::Type(expected_t)) = pf
                            && let Ok(resolved_t) = self.resolve_type(te, imp.mod_id, None)
                            && resolved_t != *expected_t
                        {
                            compat = false;
                            break;
                        }
                        if let Some(expected_head) = ah
                            && let TypeExprKind::Path { segs: tsegs, .. } = &te.kind
                            && let Some(actual_raw) =
                                self.resolve_generic_type_path(tsegs, imp.mod_id)
                        {
                            let mut actual_head = actual_raw;
                            for _ in 0..8 {
                                let tpl = &self.generic_types[actual_head.0 as usize];
                                let GenericTypeKind::Alias(TypeExpr {
                                    kind: TypeExprKind::Path { segs: asegs, .. },
                                    ..
                                }) = &tpl.kind
                                else {
                                    break;
                                };
                                let Some(next_g) =
                                    self.resolve_generic_type_path(asegs, tpl.mod_id)
                                else {
                                    break;
                                };
                                if next_g == actual_head {
                                    break;
                                }
                                actual_head = next_g;
                            }
                            if actual_head != expected_head {
                                compat = false;
                                break;
                            }
                        }
                    }
                }
            }
            self.subst_stack = saved;
            if compat {
                return Some((idx, imp.clone(), f.as_ref().clone(), it.attrs.clone()));
            }
        }
        self.find_generic_impl_for_type_template(gid, fn_name)
    }

    pub(crate) fn find_generic_impl_for_type_template(
        &self,
        gid: GenericTypeId,
        fn_name: &str,
    ) -> Option<(usize, GenericImplTemplate, FnDecl, Vec<Attr>)> {
        let indexed_len = self.generic_impl_index_len.min(self.generic_impls.len());
        if indexed_len > 0
            && let Some(cands) = self
                .generic_impl_by_gid_method
                .get(&GidNameRef(gid, fn_name))
        {
            for &(idx, item_idx) in cands {
                if idx >= indexed_len {
                    continue;
                }
                let imp = &self.generic_impls[idx];
                if let Some(it) = imp.block.items.get(item_idx)
                    && let ItemKind::Fn(f) = &it.kind
                    && f.name == fn_name
                {
                    return Some((idx, imp.clone(), f.as_ref().clone(), it.attrs.clone()));
                }
            }
        }
        for (idx, imp) in self.generic_impls.iter().enumerate().skip(indexed_len) {
            if let TypeExprKind::Path { segs, .. } = &imp.block.target.kind
                && imp
                    .block
                    .items
                    .iter()
                    .any(|it| matches!(&it.kind, ItemKind::Fn(f) if f.name == fn_name))
                && self.resolve_generic_type_path(segs, imp.mod_id) == Some(gid)
                && let Some((fdecl, fattrs)) =
                    imp.block.items.iter().find_map(|it| match &it.kind {
                        ItemKind::Fn(f) if f.name == fn_name => {
                            Some((f.as_ref().clone(), it.attrs.clone()))
                        }
                        _ => None,
                    })
            {
                return Some((idx, imp.clone(), fdecl, fattrs));
            }
        }
        None
    }

    pub(crate) fn bind_generic_trait_bound_args(
        &mut self,
        generics: &[GenericParam],
        mod_id: usize,
        self_ty: Option<TypeId>,
        subst: &mut SubstEnv,
    ) {
        let mut to_add: Vec<(String, TraitId, Vec<TypeId>)> = Vec::new();
        self.push_subst(subst.clone());
        for gp in generics {
            let GenericParam::Type(__tp) = gp else {
                continue;
            };
            let TypeGenericParam {
                name,
                trait_bounds,
                trait_bound_args,
                ..
            } = __tp.as_ref();
            for (bpath, gargs) in trait_bound_args {
                let Some(btid) = self.resolve_trait_path(bpath, mod_id) else {
                    continue;
                };
                let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
                let mut arg_tys = Vec::new();
                let mut ok = true;
                for (gidx, ga) in gargs.iter().enumerate() {
                    if matches!(tr_gens.get(gidx), Some(GenericParam::Const(_))) {
                        continue;
                    }
                    if let GenericArg::Type(te) = ga {
                        if let Ok(t) = self.resolve_type(te, mod_id, self_ty) {
                            arg_tys.push(t);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    to_add.push((name.clone(), btid, arg_tys));
                }
            }
            for bpath in trait_bounds {
                if trait_bound_args.iter().any(|(p, _)| p == bpath) {
                    continue;
                }
                if let Some(btid) = self.resolve_trait_path(bpath, mod_id) {
                    let tr_mod = self.traits[btid.0 as usize].mod_id;
                    let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
                    let mut def_args = Vec::new();
                    for gp in &tr_gens {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
                            && let Ok(dt) = self.resolve_type(def_te, tr_mod, None)
                        {
                            def_args.push(dt);
                        } else {
                            break;
                        }
                    }
                    to_add.push((name.clone(), btid, def_args));
                }
            }
        }
        self.pop_subst();
        for (name, btid, arg_tys) in to_add {
            let expanded = self.expand_supertrait_bound_args(btid, &arg_tys);
            let lty = subst.types.get(&name).copied();
            let entry = subst.trait_bound_args.entry(name).or_default();
            for (tid, targs) in core::iter::once((btid, arg_tys)).chain(expanded) {
                if !entry.iter().any(|(t, a)| *t == tid && *a == targs) {
                    entry.push((tid, targs.clone()));
                }
                if let Some(lty) = lty {
                    let tentry = subst.ty_trait_bound_args.entry(lty).or_default();
                    if !tentry.iter().any(|(t, a)| *t == tid && *a == targs) {
                        tentry.push((tid, targs));
                    }
                }
            }
        }
    }

    fn expand_supertrait_bound_args(
        &mut self,
        root_tid: TraitId,
        root_args: &[TypeId],
    ) -> Vec<(TraitId, Vec<TypeId>)> {
        self.expand_supertrait_bound_args_for_self(root_tid, root_args, None)
    }

    pub(crate) fn expand_supertrait_bound_args_for_self(
        &mut self,
        root_tid: TraitId,
        root_args: &[TypeId],
        self_ty: Option<TypeId>,
    ) -> Vec<(TraitId, Vec<TypeId>)> {
        let mut out = Vec::new();
        let mut queue = alloc::collections::VecDeque::new();
        let mut visited = alloc::collections::BTreeSet::new();
        queue.push_back((root_tid, root_args.to_vec()));
        visited.insert((root_tid, root_args.to_vec()));
        while let Some((cur_tid, cur_args)) = queue.pop_front() {
            let tr_mod = self.traits[cur_tid.0 as usize].mod_id;
            let tr_gens = self.traits[cur_tid.0 as usize].decl.generics.clone();
            let sbargs = self.traits[cur_tid.0 as usize]
                .decl
                .supertrait_bound_args
                .clone();
            let supers = self.traits[cur_tid.0 as usize].decl.supertraits.clone();
            if sbargs.is_empty() && supers.is_empty() {
                continue;
            }
            let mut tr_subst = SubstEnv::default();
            let mut arg_idx = 0usize;
            for gp in &tr_gens {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam { name, default, .. } = __tp.as_ref()
                {
                    if let Some(&ty) = cur_args.get(arg_idx) {
                        tr_subst.types.insert(name.clone(), ty);
                        arg_idx += 1;
                    } else if let Some(def_te) = default {
                        self.push_subst(tr_subst.clone());
                        let dt = self.resolve_type(def_te, tr_mod, self_ty).ok();
                        self.pop_subst();
                        if let Some(dt) = dt {
                            tr_subst.types.insert(name.clone(), dt);
                        }
                        arg_idx += 1;
                    }
                }
            }
            self.push_subst(tr_subst);
            let mut next_pairs = Vec::new();
            for (spath, sargs) in &sbargs {
                let Some(stid) = self.resolve_trait_path(spath, tr_mod) else {
                    continue;
                };
                let st_gens = self.traits[stid.0 as usize].decl.generics.clone();
                let mut resolved = Vec::new();
                let mut ok = true;
                for (idx, ga) in sargs.iter().enumerate() {
                    if matches!(st_gens.get(idx), Some(GenericParam::Const(_))) {
                        continue;
                    }
                    if let GenericArg::Type(te) = ga {
                        if let Ok(rt) = self.resolve_type(te, tr_mod, self_ty) {
                            resolved.push(rt);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    next_pairs.push((stid, resolved));
                }
            }
            for spath in &supers {
                if sbargs.iter().any(|(p, _)| p == spath) {
                    continue;
                }
                if let Some(stid) = self.resolve_trait_path(spath, tr_mod) {
                    let st_mod = self.traits[stid.0 as usize].mod_id;
                    let st_gens = self.traits[stid.0 as usize].decl.generics.clone();
                    let mut def_args = Vec::new();
                    for gp in &st_gens {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                default: Some(def_te),
                                ..
                            } = __tp.as_ref()
                            && let Ok(dt) = self.resolve_type(def_te, st_mod, self_ty)
                        {
                            def_args.push(dt);
                        } else {
                            break;
                        }
                    }
                    next_pairs.push((stid, def_args));
                }
            }
            self.pop_subst();
            for pair in next_pairs {
                if visited.insert(pair.clone()) {
                    out.push(pair.clone());
                    queue.push_back(pair);
                }
            }
        }
        out
    }

    pub(crate) fn bind_where_trait_bound_args(
        &mut self,
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        mod_id: usize,
        self_ty: Option<TypeId>,
        subst: &mut SubstEnv,
    ) {
        if where_trait_bounds.is_empty() {
            return;
        }
        let mut to_add: Vec<(String, TraitId, Vec<TypeId>)> = Vec::new();
        let mut to_add_ty: Vec<(TypeId, TraitId, Vec<TypeId>)> = Vec::new();
        self.push_subst(subst.clone());
        for (lhs_te, tpath, targs) in where_trait_bounds {
            let bare_name = if let TypeExprKind::Path {
                segs: lsegs,
                args: largs,
            } = &lhs_te.kind
                && lsegs.len() == 1
                && largs.is_empty()
                && (subst.types.contains_key(&lsegs[0])
                    || (lsegs[0] == "Self" && self_ty.is_some()))
            {
                Some(lsegs[0].clone())
            } else {
                None
            };
            let concrete_lhs = if bare_name.is_none() {
                self.resolve_type(lhs_te, mod_id, self_ty).ok()
            } else {
                None
            };
            if (bare_name.is_some() || concrete_lhs.is_some())
                && let Some(btid) = self.resolve_trait_path(tpath, mod_id)
            {
                let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
                let mut resolved = Vec::new();
                let mut ok = true;
                for (gidx, ga) in targs.iter().enumerate() {
                    if matches!(tr_gens.get(gidx), Some(GenericParam::Const(_))) {
                        continue;
                    }
                    if let GenericArg::Type(te) = ga {
                        if let Ok(rt) = self.resolve_type(te, mod_id, self_ty) {
                            resolved.push(rt);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    if resolved.is_empty() {
                        let lhs_self_ty = concrete_lhs.or_else(|| {
                            bare_name
                                .as_deref()
                                .and_then(|n| subst.types.get(n).copied())
                        });
                        let tr_mod = self.traits[btid.0 as usize].mod_id;
                        let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
                        for gp in &tr_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    default: Some(def_te),
                                    ..
                                } = __tp.as_ref()
                                && let Ok(dt) = self.resolve_type(def_te, tr_mod, lhs_self_ty)
                            {
                                resolved.push(dt);
                            } else {
                                break;
                            }
                        }
                    }
                    if let Some(bn) = bare_name {
                        to_add.push((bn, btid, resolved));
                    } else if let Some(lty) = concrete_lhs {
                        to_add_ty.push((lty, btid, resolved));
                    }
                }
            }
        }
        self.pop_subst();
        for (name, btid, arg_tys) in to_add {
            let expanded = self.expand_supertrait_bound_args(btid, &arg_tys);
            let lty = subst.types.get(&name).copied();
            let entry = subst.trait_bound_args.entry(name).or_default();
            for (tid, targs) in core::iter::once((btid, arg_tys)).chain(expanded) {
                if !entry.iter().any(|(t, a)| *t == tid && *a == targs) {
                    entry.push((tid, targs.clone()));
                }
                if let Some(lty) = lty {
                    let tentry = subst.ty_trait_bound_args.entry(lty).or_default();
                    if !tentry.iter().any(|(t, a)| *t == tid && *a == targs) {
                        tentry.push((tid, targs));
                    }
                }
            }
        }
        for (lty, btid, arg_tys) in to_add_ty {
            let expanded = self.expand_supertrait_bound_args(btid, &arg_tys);
            let tentry = subst.ty_trait_bound_args.entry(lty).or_default();
            for (tid, targs) in core::iter::once((btid, arg_tys)).chain(expanded) {
                if !tentry.iter().any(|(t, a)| *t == tid && *a == targs) {
                    tentry.push((tid, targs));
                }
            }
        }
    }

    /// Monomorphize a generic function or generic impl method for concrete `subst` and `mono_args`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn instantiate_mono_fn(
        &mut self,
        key: MonoFnKey,
        mono_args: Vec<MonoArg>,
        mod_id: usize,
        file: FileId,
        self_ty: Option<TypeId>,
        decl: &FnDecl,
        attrs: &[Attr],
        mut subst: SubstEnv,
        span: Span,
    ) -> Result<FnId, RustError> {
        let mut key_args = mono_args;
        if matches!(key, MonoFnKey::TraitMethod { .. })
            && let Some(st) = self_ty
        {
            key_args.push(MonoArg::Type(st));
        }
        let cache_key = (key, key_args);
        if let Some(&fid) = self.mono_fns.get(&cache_key) {
            return Ok(fid);
        }
        if self.mono_fns.len() >= MAX_MONO_INSTANCES || self.subst_stack.len() >= MAX_MONO_DEPTH {
            return Err(RustError::new(
                Phase::Sema,
                span,
                "monomorphization recursion limit exceeded for generic functions",
            ));
        }

        if !decl.generics.is_empty() {
            self.bind_generic_trait_bound_args(&decl.generics, mod_id, self_ty, &mut subst);
        }
        if !decl.where_trait_bounds.is_empty() {
            self.bind_where_trait_bound_args(&decl.where_trait_bounds, mod_id, self_ty, &mut subst);
        }
        if !decl.where_assoc_bounds.is_empty() {
            let assoc_as_trait: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> = decl
                .where_assoc_bounds
                .iter()
                .map(|(lhs, tp, _, _)| (lhs.clone(), tp.clone(), Vec::new()))
                .collect();
            self.bind_where_trait_bound_args(&assoc_as_trait, mod_id, self_ty, &mut subst);
        }
        if let MonoFnKey::ImplMethod { impl_idx, .. } = &cache_key.0
            && let Some(gi) = self.generic_impls.get(*impl_idx).cloned()
        {
            if !gi.block.generics.is_empty() {
                self.bind_generic_trait_bound_args(
                    &gi.block.generics,
                    gi.mod_id,
                    self_ty,
                    &mut subst,
                );
            }
            if !gi.block.where_trait_bounds.is_empty() {
                self.bind_where_trait_bound_args(
                    &gi.block.where_trait_bounds,
                    gi.mod_id,
                    self_ty,
                    &mut subst,
                );
            }
            if !gi.block.where_assoc_bounds.is_empty() {
                let assoc_as_trait: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> = gi
                    .block
                    .where_assoc_bounds
                    .iter()
                    .map(|(lhs, tp, _, _)| (lhs.clone(), tp.clone(), Vec::new()))
                    .collect();
                self.bind_where_trait_bound_args(&assoc_as_trait, gi.mod_id, self_ty, &mut subst);
            }
        }
        if let MonoFnKey::TraitMethod {
            impl_idx,
            method_name,
        } = &cache_key.0
            && let Some(ti) = self.trait_impls.get(*impl_idx).cloned()
        {
            let is_default_method = self.trait_impl_uses_default_method(&ti, method_name);
            if !is_default_method && !ti.block.generics.is_empty() {
                self.bind_generic_trait_bound_args(
                    &ti.block.generics,
                    ti.mod_id,
                    self_ty,
                    &mut subst,
                );
            }
            if !is_default_method && !ti.block.where_trait_bounds.is_empty() {
                self.bind_where_trait_bound_args(
                    &ti.block.where_trait_bounds,
                    ti.mod_id,
                    self_ty,
                    &mut subst,
                );
            }
            if !is_default_method && !ti.block.where_assoc_bounds.is_empty() {
                let assoc_as_trait: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)> = ti
                    .block
                    .where_assoc_bounds
                    .iter()
                    .map(|(lhs, tp, _, _)| (lhs.clone(), tp.clone(), Vec::new()))
                    .collect();
                self.bind_where_trait_bound_args(&assoc_as_trait, ti.mod_id, self_ty, &mut subst);
            }
            if let Some(tid) = ti.trait_id {
                let tr_mod = self.traits[tid.0 as usize].mod_id;
                let tr_gens = self.traits[tid.0 as usize].decl.generics.clone();
                if is_default_method && !tr_gens.is_empty() {
                    if let Some(st) = self_ty {
                        let imp_targs = ti
                            .block
                            .trait_path
                            .as_ref()
                            .map_or(&[][..], |(_, a)| a.as_slice());
                        self.bind_trait_impl_header_type_args_ex(
                            &ti.block.generics,
                            Some(tid),
                            imp_targs,
                            ti.mod_id,
                            ti.block.span,
                            st,
                            &mut subst,
                            true,
                        );
                    }
                    self.bind_generic_trait_bound_args(&tr_gens, tr_mod, self_ty, &mut subst);
                }
                let expected_targs = ti.block.trait_path.as_ref().map_or(0, |(_, a)| {
                    a.iter()
                        .filter(|ga| matches!(ga, GenericArg::Type(_)))
                        .count()
                });
                let existing_targs = subst.trait_bound_args.get("Self").and_then(|v| {
                    v.iter()
                        .find(|(t, a)| *t == tid && a.len() >= expected_targs)
                        .map(|(_, a)| a.clone())
                });
                let resolved_targs = if let Some(existing) = existing_targs {
                    existing
                } else {
                    let mut r = Vec::new();
                    if let Some((_, ref imp_targs)) = ti.block.trait_path {
                        self.push_subst(subst.clone());
                        for ga in imp_targs {
                            if let GenericArg::Type(te) = ga
                                && let Ok(t) = self.resolve_type(te, ti.mod_id, self_ty)
                            {
                                r.push(t);
                            }
                        }
                        self.pop_subst();
                    }
                    r
                };
                if is_default_method {
                    for igp in &ti.block.generics {
                        match igp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                let in_scope = tr_gens.iter().chain(decl.generics.iter()).any(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name: gn, .. } = __tp.as_ref(); gn == name })
                                });
                                if !in_scope {
                                    subst.types.remove(name);
                                }
                            }
                            GenericParam::Const(__cp3) => {
                                let ConstGenericParam { name, .. } = __cp3.as_ref();
                                let in_scope = tr_gens.iter().chain(decl.generics.iter()).any(|gp| {
                                    matches!(gp, GenericParam::Const(__cp) if { let ConstGenericParam { name: gn, .. } = __cp.as_ref(); gn == name })
                                });
                                if !in_scope {
                                    subst.consts.remove(name);
                                }
                            }
                        }
                    }
                }
                let mut to_add = vec![(tid, resolved_targs.clone())];
                let mut self_param_hints: Vec<(TraitId, Vec<TypeId>)> = Vec::new();
                if is_default_method {
                    self_param_hints.push((tid, resolved_targs.clone()));
                }
                let all_supers = self.collect_supertraits(tid);
                self.push_subst(subst.clone());
                for &st_id in &all_supers {
                    let st_mod = self.traits[st_id.0 as usize].mod_id;
                    let st_bargs = self.traits[st_id.0 as usize]
                        .decl
                        .supertrait_bound_args
                        .clone();
                    for (bpath, bargs) in &st_bargs {
                        if let Some(btid) = self.resolve_trait_path(bpath, st_mod) {
                            let mut resolved = Vec::new();
                            let mut ok = true;
                            for ga in bargs {
                                if let GenericArg::Type(te) = ga {
                                    if let Ok(rt) = self.resolve_type(te, st_mod, self_ty) {
                                        resolved.push(rt);
                                    } else {
                                        ok = false;
                                        break;
                                    }
                                }
                            }
                            if ok && !resolved.is_empty() {
                                let pair = (btid, resolved);
                                if !to_add.contains(&pair) {
                                    to_add.push(pair.clone());
                                }
                                if is_default_method && !self_param_hints.contains(&pair) {
                                    self_param_hints.push(pair);
                                }
                            }
                        }
                    }
                    if is_default_method && !self_param_hints.iter().any(|(t, _)| *t == st_id) {
                        self_param_hints.push((st_id, Vec::new()));
                    }
                }
                self.pop_subst();
                let supers = self.traits[tid.0 as usize].decl.supertraits.clone();
                for spath in &supers {
                    if let Some(stid) = self.resolve_trait_path(spath, tr_mod)
                        && !to_add.iter().any(|(t, _)| *t == stid)
                    {
                        let s_arity = self.traits[stid.0 as usize]
                            .decl
                            .generics
                            .iter()
                            .filter(|g| matches!(g, GenericParam::Type(_)))
                            .count();
                        let s_args = if s_arity == resolved_targs.len() {
                            resolved_targs.clone()
                        } else {
                            Vec::new()
                        };
                        to_add.push((stid, s_args));
                    }
                }
                let entry = subst
                    .trait_bound_args
                    .entry(String::from("Self"))
                    .or_default();
                for pair in to_add {
                    entry.retain(|(t, a)| *t != pair.0 || a.len() >= pair.1.len());
                    if !entry.contains(&pair) {
                        entry.push(pair);
                    }
                }
                if !self_param_hints.is_empty() {
                    let sentry = subst
                        .trait_bound_args
                        .entry(String::from("self"))
                        .or_default();
                    for pair in self_param_hints {
                        if !sentry.contains(&pair) {
                            sentry.push(pair);
                        }
                    }
                }
                if let TypeExprKind::Path { segs, args } = &ti.block.target.kind
                    && segs.len() == 1
                    && args.is_empty()
                    && ti
                        .block
                        .generics
                        .iter()
                        .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
                {
                    subst
                        .trait_bound_args
                        .entry(String::from("__self_is_ty_param"))
                        .or_default();
                }
            }
        }

        let fid = FnId(self.fn_sigs.len() as u32);
        let is_c_abi = decl
            .abi
            .as_deref()
            .is_some_and(|a| matches!(a, "C" | "C-unwind" | "system" | "system-unwind"));
        let (is_inline, is_always_inline, is_noinline) = parse_inline_attrs(attrs);
        let is_cold = has_attr(attrs, "cold");
        if has_attr(attrs, "track_caller") {
            self.track_caller_fns.insert(fid);
        }
        let prefix = if let Some(st) = self_ty {
            self.types.type_name(st)
        } else {
            self.modules[mod_id].path_prefix.clone()
        };
        let raw_link = compute_link_name(&prefix, &decl.name, attrs, true);
        let link_name = format!("{raw_link}__m{}", fid.0);

        self.fn_sigs.push(FnSig {
            name: decl.name.clone(),
            link_name,
            is_exported: false,
            is_c_abi,
            is_inline,
            is_always_inline,
            is_noinline,
            is_cold,
            self_param: None,
            params: Vec::new(),
            ret: TY_UNIT,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        });
        self.mono_fns.insert(cache_key.clone(), fid);
        // Record associated-type trait bounds on the return type (e.g. `fn inputs(self) -> I::FnInputTys`
        // where `I: Interner` and `type FnInputTys: SliceLike`, or `fn sig_as_fn_ptr_ty(self) -> I::Ty`
        // where `type Ty: inherent::Ty`) so downstream method resolution prefers the trait method
        // over concrete inherent methods on the underlying representation (e.g. `&[Ty]::get`, `Ty::kind`).
        if let Some(TypeExpr {
            kind: TypeExprKind::Path { segs, args: rargs },
            ..
        }) = &decl.ret
            && rargs.is_empty()
            && segs.len() == 2
            && let Some(&owner_ty) = subst.types.get(&segs[0])
        {
            let mut owner_bounds: Vec<(Vec<Vec<String>>, usize)> = Vec::new();
            for gp in &decl.generics {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam {
                        name, trait_bounds, ..
                    } = __tp.as_ref()
                    && name == &segs[0]
                    && !trait_bounds.is_empty()
                {
                    owner_bounds.push((trait_bounds.clone(), mod_id));
                }
            }
            if let MonoFnKey::ImplMethod { impl_idx, .. } = &cache_key.0
                && let Some(gi) = self.generic_impls.get(*impl_idx)
            {
                for gp in &gi.block.generics {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name, trait_bounds, ..
                        } = __tp.as_ref()
                        && name == &segs[0]
                        && !trait_bounds.is_empty()
                    {
                        owner_bounds.push((trait_bounds.clone(), gi.mod_id));
                    }
                }
            } else if let MonoFnKey::TraitMethod { impl_idx, .. } = &cache_key.0
                && let Some(ti) = self.trait_impls.get(*impl_idx)
            {
                for gp in &ti.block.generics {
                    if let GenericParam::Type(__tp) = gp
                        && let TypeGenericParam {
                            name, trait_bounds, ..
                        } = __tp.as_ref()
                        && name == &segs[0]
                        && !trait_bounds.is_empty()
                    {
                        owner_bounds.push((trait_bounds.clone(), ti.mod_id));
                    }
                }
            }
            let aname = &segs[1];
            let mut owner_tids = Vec::new();
            let mut ret_tids = Vec::new();
            for (tbounds, bmod) in owner_bounds {
                for bp in &tbounds {
                    if let Some(tid) = self.resolve_trait_path(bp, bmod) {
                        for stid in self.collect_supertraits(tid) {
                            if !owner_tids.contains(&stid) {
                                owner_tids.push(stid);
                            }
                            let tr = self.traits[stid.0 as usize].clone();
                            for it in &tr.decl.items {
                                if let TraitItem::Type {
                                    name: tname,
                                    trait_bound_args,
                                    ..
                                } = it
                                    && tname == aname
                                {
                                    for (abp, _) in trait_bound_args {
                                        if let Some(atid) = self.resolve_trait_path(abp, tr.mod_id)
                                        {
                                            for sup in self.collect_supertraits(atid) {
                                                if !ret_tids.contains(&sup) {
                                                    ret_tids.push(sup);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !ret_tids.is_empty() && !owner_tids.is_empty() {
                self.fn_ret_assoc_bounds
                    .insert(fid, (owner_ty, owner_tids, ret_tids));
            }
        }
        if !self.fn_ret_assoc_bounds.contains_key(&fid)
            && let MonoFnKey::TraitMethod {
                impl_idx,
                method_name,
            } = &cache_key.0
            && let Some(owner_ty) = self_ty
            && let Some(ti) = self.trait_impls.get(*impl_idx)
            && let Some(tr_tid) = ti.trait_id
        {
            let owner_tids = self.collect_supertraits(tr_tid);
            let mut tr_ret_and_mod: Option<(TypeExpr, usize, TraitId)> = None;
            for &stid in &owner_tids {
                let tr = &self.traits[stid.0 as usize];
                if let Some(tf) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == *method_name => Some(f),
                    _ => None,
                }) && let Some(rt) = &tf.ret
                {
                    tr_ret_and_mod = Some((rt.clone(), tr.mod_id, stid));
                    break;
                }
            }
            if let Some((tr_ret, tr_mod, def_tid)) = tr_ret_and_mod {
                let mut ret_tids = Vec::new();
                let add_assoc_bounds = |btid: TraitId, aname: &str, out: &mut Vec<TraitId>| {
                    for stid in self.collect_supertraits(btid) {
                        let tr = self.traits[stid.0 as usize].clone();
                        for it in &tr.decl.items {
                            if let TraitItem::Type {
                                name: tname,
                                trait_bound_args,
                                ..
                            } = it
                                && tname == aname
                            {
                                for (abp, _) in trait_bound_args {
                                    if let Some(atid) = self.resolve_trait_path(abp, tr.mod_id) {
                                        for sup in self.collect_supertraits(atid) {
                                            if !out.contains(&sup) {
                                                out.push(sup);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                };
                match &tr_ret.kind {
                    TypeExprKind::Qualified(__qt)
                        if let QualifiedTypeExpr {
                            trait_path: Some(qtp),
                            assoc,
                            ..
                        } = __qt.as_ref() =>
                    {
                        if let Some(qtid) = self.resolve_trait_path(qtp, tr_mod) {
                            add_assoc_bounds(qtid, assoc, &mut ret_tids);
                        }
                    }
                    TypeExprKind::Path { segs, args } if args.is_empty() && segs.len() == 2 => {
                        if segs[0] == "Self" {
                            add_assoc_bounds(def_tid, &segs[1], &mut ret_tids);
                        } else {
                            let tr_gens = self.traits[def_tid.0 as usize].decl.generics.clone();
                            for gp in &tr_gens {
                                if let GenericParam::Type(__tp) = gp
                                    && let TypeGenericParam {
                                        name, trait_bounds, ..
                                    } = __tp.as_ref()
                                    && name == &segs[0]
                                {
                                    for bp in trait_bounds {
                                        if let Some(btid) = self.resolve_trait_path(bp, tr_mod) {
                                            add_assoc_bounds(btid, &segs[1], &mut ret_tids);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    TypeExprKind::Path { segs, args } if args.is_empty() && segs.len() == 1 => {
                        let tr_gens = self.traits[def_tid.0 as usize].decl.generics.clone();
                        for gp in &tr_gens {
                            if let GenericParam::Type(__tp) = gp
                                && let TypeGenericParam {
                                    name, trait_bounds, ..
                                } = __tp.as_ref()
                                && name == &segs[0]
                            {
                                for bp in trait_bounds {
                                    if let Some(btid) = self.resolve_trait_path(bp, tr_mod) {
                                        for sup in self.collect_supertraits(btid) {
                                            if !ret_tids.contains(&sup) {
                                                ret_tids.push(sup);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
                if !ret_tids.is_empty() && !owner_tids.is_empty() {
                    self.fn_ret_assoc_bounds
                        .insert(fid, (owner_ty, owner_tids, ret_tids));
                }
            }
        }

        struct ResolvedMonoSig {
            self_param: Option<(bool, bool)>,
            param_tys: Vec<TypeId>,
            ret_ty: TypeId,
            rpit_sig: Option<RpitFnSig>,
        }

        self.push_subst(subst.clone());
        let sig_res: Result<(ResolvedMonoSig, bool), RustError> = (|| {
            let mut param_tys = Vec::new();
            let mut self_param = None;
            for p in &decl.params {
                match p {
                    FnParam::SelfParam {
                        is_ref,
                        is_mut,
                        span: psp,
                    } => {
                        let Some(st) = self_ty else {
                            return Err(RustError::new(
                                Phase::Sema,
                                *psp,
                                "`self` parameter is only allowed inside an `impl` block",
                            ));
                        };
                        self_param = Some((*is_ref, *is_mut));
                        let pty = if *is_ref {
                            self.types.intern_ref(*is_mut, st)
                        } else {
                            st
                        };
                        param_tys.push(pty);
                    }
                    FnParam::Typed { pat, ty, .. } => {
                        let pt = self.resolve_type(ty, mod_id, self_ty)?;
                        if param_tys.is_empty()
                            && self_param.is_none()
                            && matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                            && let Some(st) = self_ty
                        {
                            if pt == st {
                                self_param = Some((false, false));
                            } else if let TypeKind::Ref { mutable, inner } = *self.types.get(pt)
                                && inner == st
                            {
                                self_param = Some((true, mutable));
                            }
                        }
                        param_tys.push(pt);
                    }
                }
            }
            let (ret_ty, rpit_sig, is_rpit) = match &decl.ret {
                Some(TypeExpr {
                    kind: TypeExprKind::ImplFn(fb),
                    ..
                }) => {
                    let mut fparams = Vec::with_capacity(fb.params.len());
                    for fp in &fb.params {
                        fparams.push(self.resolve_type(fp, mod_id, self_ty)?);
                    }
                    let fret = match &fb.ret {
                        Some(fr) => self.resolve_type(fr, mod_id, self_ty)?,
                        None => TY_UNIT,
                    };
                    (
                        TY_UNIT,
                        Some(RpitFnSig {
                            params: fparams,
                            ret: fret,
                        }),
                        true,
                    )
                }
                Some(rt) if super::type_expr_has_impl_trait(rt) => (TY_UNIT, None, true),
                Some(rt) => (self.resolve_type(rt, mod_id, self_ty)?, None, false),
                None => (TY_UNIT, None, false),
            };
            Ok((
                ResolvedMonoSig {
                    self_param,
                    param_tys,
                    ret_ty,
                    rpit_sig,
                },
                is_rpit,
            ))
        })();
        self.pop_subst();

        let (
            ResolvedMonoSig {
                self_param,
                param_tys,
                ret_ty,
                rpit_sig,
            },
            is_rpit,
        ) = match sig_res {
            Ok(v) => v,
            Err(e) => {
                self.mono_fns.remove(&cache_key);
                if self.fn_sigs.len() == fid.0 as usize + 1 {
                    self.fn_sigs.pop();
                } else {
                    self.push_discarded_hir_fn(fid, file, decl.span);
                }
                return Err(e);
            }
        };
        let sig = &mut self.fn_sigs[fid.0 as usize];
        sig.self_param = self_param;
        sig.params = param_tys;
        sig.ret = ret_ty;
        sig.rpit_sig = rpit_sig;
        sig.is_rpit = is_rpit;
        sig.needs_rpit_body = is_rpit;

        let enclosing_generics = match &cache_key.0 {
            MonoFnKey::TraitMethod {
                impl_idx,
                method_name,
            } => self
                .trait_impls
                .get(*impl_idx)
                .map(|ti| {
                    if self.trait_impl_uses_default_method(ti, method_name) {
                        ti.trait_id
                            .map(|tid| self.traits[tid.0 as usize].decl.generics.clone())
                            .unwrap_or_default()
                    } else {
                        ti.block.generics.clone()
                    }
                })
                .unwrap_or_default(),
            MonoFnKey::ImplMethod { impl_idx, .. } => self
                .generic_impls
                .get(*impl_idx)
                .map(|gi| gi.block.generics.clone())
                .unwrap_or_default(),
            MonoFnKey::Free(_) => Vec::new(),
        };
        if decl.is_const {
            self.const_fns
                .insert(fid, (mod_id, self_ty, Rc::new(decl.clone())));
            self.const_fn_substs.insert(fid, subst.clone());
        }
        let impl_trait_id = match &cache_key.0 {
            MonoFnKey::TraitMethod { impl_idx, .. } => {
                self.trait_impls.get(*impl_idx).and_then(|ti| ti.trait_id)
            }
            _ => None,
        };
        let pf = PendingFn {
            mod_id,
            file,
            origin_file: super::extract_origin_file_attr(attrs),
            self_ty,
            impl_trait_id,
            fn_id: fid,
            decl: decl.clone(),
            subst: Some(subst),
            enclosing_generics,
        };
        #[cfg(feature = "std")]
        if std::env::var_os("BADC_TRACE_ERRORS").is_some()
            && decl.name == "collect"
            && let Some(&b_ty) = pf.subst.as_ref().and_then(|s| s.types.get("B"))
        {
            let bname = self.types.type_name(b_ty);
            if bname.contains("Cow") || bname.contains("TextEdit") {
                let sname = self_ty.map(|t| self.types.type_name(t));
                eprintln!("[BADC_TRACE_COLLECT] self={:?} B={}", sname, bname);
            }
        }
        if is_rpit {
            self.pending_rpit_fns.insert(fid, pf);
        } else {
            self.mono_worklist.push_back(pf);
        }
        Ok(fid)
    }

    /// Force body-checking of an `-> impl Fn(...)` function so its concrete closure return type
    /// is resolved before its caller uses the returned value.
    pub(crate) fn ensure_rpit_fn_checked(&mut self, fid: FnId) -> Result<(), RustError> {
        if !self.fn_sigs[fid.0 as usize].needs_rpit_body {
            return Ok(());
        }
        self.fn_sigs[fid.0 as usize].needs_rpit_body = false;
        let Some(pf) = self.pending_rpit_fns.remove(&fid) else {
            return Ok(());
        };
        let fpath = pf
            .origin_file
            .clone()
            .unwrap_or_else(|| self.files[pf.file.0 as usize].path.clone());
        let prev_ret = self.fn_sigs[fid.0 as usize].ret;
        let wl_snap = self.mono_worklist.len();
        let subst = pf.subst.clone().unwrap_or_default();
        self.push_subst(subst);
        let res = self.check_fn_body(pf.clone());
        self.pop_subst();
        let hf = match res {
            Ok(hf) => hf,
            Err(mut e) => {
                if e.file.is_none() {
                    e.file = Some(fpath);
                }
                self.discard_mono_worklist_from(wl_snap);
                self.fn_sigs[fid.0 as usize].ret = prev_ret;
                self.fn_sigs[fid.0 as usize].needs_rpit_body = true;
                self.pending_rpit_fns.insert(fid, pf);
                return Err(e);
            }
        };
        self.fn_sigs[fid.0 as usize].ret = hf.ret;
        self.completed_hir_fns.push(hf);
        Ok(())
    }
}
