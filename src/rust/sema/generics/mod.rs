//! Generic item templates, substitution environments, structural type
//! unification, and on-demand monomorphization for functions, methods,
//! structs, enums, unions, and type aliases.

mod traits;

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
}

#[derive(Debug, Clone)]
pub(crate) struct RpitFnSig {
    pub params: Vec<TypeId>,
    pub ret: TypeId,
}

const MAX_MONO_INSTANCES: usize = 524_288;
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
                            parent_ty_args: Vec::new(),
                            ty_args: Vec::new(),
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
                    TypeExprKind::DynTrait {
                        path,
                        args,
                        fn_bound,
                        ..
                    } if args.is_empty() => Some(TypeExpr {
                        kind: TypeExprKind::DynTrait {
                            path: path.clone(),
                            args: Vec::new(),
                            assoc_bindings: Vec::new(),
                            fn_bound: fn_bound.clone(),
                        },
                        span: te.span,
                    }),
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
                GenericParam::Type { name, default, .. } => {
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
                GenericParam::Const {
                    name, ty, default, ..
                } => {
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
                                GenericParam::Type { name, .. } => {
                                    crate::rust::sema::body::ast_util::type_expr_mentions_ident(
                                        &f.ty, name,
                                    )
                                }
                                _ => false,
                            })
                        }),
                        StructKind::Tuple(tfs) => tfs.last().is_some_and(|f| {
                            tpl.generics.iter().any(|gp| match gp {
                                GenericParam::Type { name, .. } => {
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
                (GenericParam::Type { name, .. }, MonoArg::Type(tid)) => {
                    subst.types.insert(name.clone(), *tid);
                }
                (GenericParam::Const { name, ty, .. }, MonoArg::Const(val)) => {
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

    /// Structurally unify a `TypeExpr` pattern (which may mention `generics`) against a
    /// concrete `TypeId`, populating `inferred_types` and `inferred_consts`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn unify_type_expr(
        &mut self,
        pat: &TypeExpr,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        self.unify_type_expr_inner(
            pat,
            concrete,
            generics,
            inferred_types,
            inferred_consts,
            tpl_mod,
            tpl_self,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn unify_type_expr_allow_never(
        &mut self,
        pat: &TypeExpr,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        self.unify_type_expr_inner(
            pat,
            concrete,
            generics,
            inferred_types,
            inferred_consts,
            tpl_mod,
            tpl_self,
            true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_type_expr_inner(
        &mut self,
        pat: &TypeExpr,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
        allow_never: bool,
    ) {
        if concrete == TY_NEVER && !allow_never {
            return;
        }
        match &pat.kind {
            TypeExprKind::Qualified {
                self_ty: qself,
                assoc,
                ..
            } => {
                // Reverse-unify `<B as ToOwned>::Owned` against concrete owned types
                // (e.g. `Cow::Owned(String)` -> `B = str`, `Cow::Owned(Vec<T>)` -> `B = [T]`).
                if assoc == "Owned" {
                    let borrowed = if self.is_string_ty(concrete) {
                        Some(TY_STR)
                    } else if let Some(elem) = self.vec_elem_ty(concrete) {
                        Some(self.types.intern_slice(elem))
                    } else if let TypeKind::Struct(st) = self.types.get(concrete) {
                        match st.name.as_str() {
                            "OsString" => self.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("ffi"),
                                    String::from("OsStr"),
                                ],
                                tpl_mod,
                                None,
                            ),
                            "PathBuf" => self.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("path"),
                                    String::from("Path"),
                                ],
                                tpl_mod,
                                None,
                            ),
                            "CString" => self.resolve_type_path(
                                &[
                                    String::new(),
                                    String::from("core"),
                                    String::from("ffi"),
                                    String::from("CStr"),
                                ],
                                tpl_mod,
                                None,
                            ),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let borrowed = borrowed.or_else(|| {
                        let to_owned_tid = self.core_trait_id("borrow", "ToOwned")?;
                        self.sync_trait_impl_index();
                        let pass1 = self
                            .trait_impl_assoc_type_index
                            .get("Owned")
                            .map(|(p1, _)| p1.clone())
                            .unwrap_or_default();
                        for idx in pass1 {
                            let imp = &self.trait_impls[idx];
                            if imp.trait_id != Some(to_owned_tid) || !imp.block.generics.is_empty()
                            {
                                continue;
                            }
                            let imp_mod = imp.mod_id;
                            let target_te = imp.block.target.clone();
                            let Some((owned_te, _, eval_mod)) =
                                self.lookup_trait_impl_or_default_type(imp, "Owned")
                            else {
                                continue;
                            };
                            let resolved_target = imp.resolved_target.or_else(|| {
                                let saved = core::mem::take(&mut self.subst_stack);
                                let r = self.resolve_type(&target_te, imp_mod, None).ok();
                                self.subst_stack = saved;
                                r
                            });
                            let Some(rt) = resolved_target else {
                                continue;
                            };
                            let saved = core::mem::take(&mut self.subst_stack);
                            let owned_ty = self.resolve_type(&owned_te, eval_mod, Some(rt)).ok();
                            self.subst_stack = saved;
                            if owned_ty == Some(concrete) {
                                return Some(rt);
                            }
                        }
                        None
                    });
                    if let Some(b_ty) = borrowed {
                        self.unify_type_expr(
                            qself,
                            b_ty,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                } else if let TypeExprKind::Qualified {
                    trait_path: Some(tp),
                    ..
                } = &pat.kind
                    && let TypeExprKind::Path {
                        segs: qsegs,
                        args: qargs,
                    } = &qself.kind
                    && qsegs.len() == 1
                    && qargs.is_empty()
                    && generics
                        .iter()
                        .any(|g| matches!(g, GenericParam::Type { name, .. } if name == &qsegs[0]))
                    && let Some(tid) = self.resolve_trait_path(tp, tpl_mod)
                    && self.resolve_assoc_type(concrete, Some(tid), assoc) == Some(concrete)
                {
                    inferred_types.entry(qsegs[0].clone()).or_insert(concrete);
                }
            }
            TypeExprKind::ImplFn(fb) => {
                let inner_c = self.types.deref_inner(concrete).unwrap_or(concrete);
                let fn_sig = match self.types.get(inner_c).clone() {
                    TypeKind::FnPtr(fp) => Some((fp.params, fp.ret)),
                    TypeKind::DynTrait(dt) => dt.fn_sig,
                    _ => self
                        .closures
                        .get(&inner_c)
                        .map(|ci| (ci.params.clone(), ci.ret)),
                };
                if let Some((fp, fr)) = fn_sig {
                    for (pte, &pt) in fb.params.iter().zip(fp.iter()) {
                        self.unify_type_expr(
                            pte,
                            pt,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                    if let Some(rte) = &fb.ret {
                        self.unify_type_expr(
                            rte,
                            fr,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                }
            }
            TypeExprKind::Infer | TypeExprKind::Never | TypeExprKind::ImplTrait { .. } => {}
            TypeExprKind::DynTrait {
                path,
                args,
                assoc_bindings,
                fn_bound,
            } => {
                if let TypeKind::DynTrait(dt) = self.types.get(concrete).clone() {
                    if let (Some(fb), Some((fp, fr))) = (fn_bound, &dt.fn_sig) {
                        for (pte, &pt) in fb.params.iter().zip(fp.iter()) {
                            self.unify_type_expr(
                                pte,
                                pt,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                        if let Some(rte) = &fb.ret {
                            self.unify_type_expr(
                                rte,
                                *fr,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                    let mut ti = 0usize;
                    for ga in args {
                        if let GenericArg::Type(te) = ga
                            && let Some(&ct) = dt.type_args.get(ti)
                        {
                            self.unify_type_expr(
                                te,
                                ct,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                            ti += 1;
                        }
                    }
                    for (aname, ate) in assoc_bindings {
                        if let Some(&(_, at)) = dt.assoc_bindings.iter().find(|(n, _)| n == aname) {
                            self.unify_type_expr(
                                ate,
                                at,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                } else if !args.is_empty()
                    && let Some(tid) = self.resolve_trait_path(path, tpl_mod)
                    && let Some(impl_targs) = self.resolve_trait_impl_type_args(concrete, tid)
                {
                    let mut ti = 0usize;
                    for ga in args {
                        if let GenericArg::Type(te) = ga {
                            if let Some(Some(ct)) = impl_targs.get(ti).copied() {
                                self.unify_type_expr(
                                    te,
                                    ct,
                                    generics,
                                    inferred_types,
                                    inferred_consts,
                                    tpl_mod,
                                    tpl_self,
                                );
                            }
                            ti += 1;
                        }
                    }
                }
            }
            TypeExprKind::Path { segs, args } => {
                if segs.len() == 1 && args.is_empty() {
                    let pname = &segs[0];
                    if pname == "Self"
                        && !generics
                            .iter()
                            .any(|g| matches!(g, GenericParam::Type { name, .. } if name == "Self"))
                    {
                        return;
                    }
                    if let Some(gp) = generics.iter().find(|g| match g {
                        GenericParam::Type { name, .. } => name == pname,
                        _ => false,
                    }) {
                        inferred_types.entry(pname.clone()).or_insert(concrete);
                        // If this type parameter carries a `Fn(A) -> R` bound, also unify
                        // its bound parameters and return type against the concrete closure/fnptr!
                        if let GenericParam::Type {
                            fn_bound: Some(fb), ..
                        } = gp
                        {
                            self.unify_fn_bound(
                                fb,
                                concrete,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                        return;
                    }
                }
                if segs.len() == 2
                    && segs[1] == "Output"
                    && args.is_empty()
                    && let Some(GenericParam::Type {
                        fn_bound: Some(fb), ..
                    }) = generics
                        .iter()
                        .find(|g| matches!(g, GenericParam::Type { name, .. } if name == &segs[0]))
                    && let Some(ret_te) = &fb.ret
                {
                    self.unify_type_expr_inner(
                        ret_te,
                        concrete,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                        allow_never,
                    );
                    return;
                }
                if segs.len() == 2
                    && segs[0] == "Self"
                    && !args.is_empty()
                    && let Some(self_ty) = tpl_self
                {
                    self.sync_trait_impl_index();
                    let aname = segs[1].as_str();
                    let mut gat_found: Option<(usize, Vec<GenericParam>, TypeExpr)> = None;
                    let cands = self
                        .trait_impl_assoc_by_head
                        .get(&super::NameHeadRef(
                            aname,
                            super::ImplTargetHead::Concrete(self_ty),
                        ))
                        .cloned()
                        .unwrap_or_default();
                    for idx in cands {
                        let imp = &self.trait_impls[idx];
                        if imp.resolved_target == Some(self_ty) {
                            for it in &imp.block.items {
                                if let ItemKind::TypeAlias {
                                    name,
                                    generics: agens,
                                    ty: ate,
                                    ..
                                } = &it.kind
                                    && name == aname
                                    && !agens.is_empty()
                                {
                                    gat_found = Some((imp.mod_id, agens.clone(), ate.clone()));
                                    break;
                                }
                            }
                            if gat_found.is_some() {
                                break;
                            }
                        }
                    }
                    if let Some((gat_mod, gat_gens, gat_te)) = gat_found {
                        let mut gat_inf_t = BTreeMap::new();
                        let mut gat_inf_c = BTreeMap::new();
                        self.unify_type_expr(
                            &gat_te,
                            concrete,
                            &gat_gens,
                            &mut gat_inf_t,
                            &mut gat_inf_c,
                            gat_mod,
                            Some(self_ty),
                        );
                        for (gp, ga) in gat_gens.iter().zip(args.iter()) {
                            if let (GenericParam::Type { name, .. }, GenericArg::Type(ate)) =
                                (gp, ga)
                                && let Some(&bound_ty) = gat_inf_t.get(name)
                            {
                                self.unify_type_expr(
                                    ate,
                                    bound_ty,
                                    generics,
                                    inferred_types,
                                    inferred_consts,
                                    tpl_mod,
                                    tpl_self,
                                );
                            }
                        }
                        return;
                    }
                }
                if !args.is_empty()
                    && let Some(gid) = self.resolve_generic_type_path(segs, tpl_mod)
                {
                    if let GenericTypeKind::Alias(aliased_te) =
                        &self.generic_types[gid.0 as usize].kind
                    {
                        let aliased_te = aliased_te.clone();
                        let tpl_gens = self.generic_types[gid.0 as usize].generics.clone();
                        let alias_mod = self.generic_types[gid.0 as usize].mod_id;
                        let mut alias_inf_types = BTreeMap::new();
                        let mut alias_inf_consts = BTreeMap::new();
                        self.unify_type_expr(
                            &aliased_te,
                            concrete,
                            &tpl_gens,
                            &mut alias_inf_types,
                            &mut alias_inf_consts,
                            alias_mod,
                            tpl_self,
                        );
                        for (gp, ga) in tpl_gens.iter().zip(args.iter()) {
                            match (gp, ga) {
                                (GenericParam::Type { name, .. }, GenericArg::Type(ate)) => {
                                    if let Some(&bound_ty) = alias_inf_types.get(name) {
                                        self.unify_type_expr(
                                            ate,
                                            bound_ty,
                                            generics,
                                            inferred_types,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                (GenericParam::Const { name, .. }, GenericArg::Const(ce)) => {
                                    let mut inner_ce = ce;
                                    while let ExprKind::Block { block, .. } = &inner_ce.kind {
                                        if block.stmts.is_empty()
                                            && let Some(t) = block.tail.as_deref()
                                        {
                                            inner_ce = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let Some(&(cv, _)) = alias_inf_consts.get(name)
                                        && let ExprKind::Path {
                                            segs: cs,
                                            parent_ty_args,
                                            ty_args,
                                        } = &inner_ce.kind
                                        && cs.len() == 1
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                (GenericParam::Const { name, .. }, GenericArg::Type(sub_te)) => {
                                    if let Some(&(cv, _)) = alias_inf_consts.get(name)
                                        && let TypeExprKind::Path { segs: cs, args: ca } =
                                            &sub_te.kind
                                        && cs.len() == 1
                                        && ca.is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        return;
                    }
                    if let Some((cgid, cargs)) = self.mono_type_origin.get(&concrete).cloned()
                        && cgid == gid
                    {
                        for (ga, ma) in args.iter().zip(cargs.iter()) {
                            match (ga, ma) {
                                (GenericArg::Type(sub_te), MonoArg::Type(sub_tid)) => {
                                    self.unify_type_expr_inner(
                                        sub_te,
                                        *sub_tid,
                                        generics,
                                        inferred_types,
                                        inferred_consts,
                                        tpl_mod,
                                        tpl_self,
                                        true,
                                    );
                                }
                                (GenericArg::Type(sub_te), MonoArg::Const(cv)) => {
                                    if let TypeExprKind::Path { segs: cs, args: ca } = &sub_te.kind
                                        && cs.len() == 1
                                        && ca.is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            *cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                (GenericArg::Const(ce), MonoArg::Const(cv)) => {
                                    let mut inner_ce = ce;
                                    while let ExprKind::Block { block, .. } = &inner_ce.kind {
                                        if block.stmts.is_empty()
                                            && let Some(t) = block.tail.as_deref()
                                        {
                                            inner_ce = t;
                                        } else {
                                            break;
                                        }
                                    }
                                    if let ExprKind::Path {
                                        segs: cs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &inner_ce.kind
                                        && cs.len() == 1
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                    {
                                        self.bind_const_param(
                                            &cs[0],
                                            *cv,
                                            generics,
                                            inferred_consts,
                                            tpl_mod,
                                            tpl_self,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            TypeExprKind::Ref {
                mutable: p_mut,
                inner: p_in,
            } => {
                if let TypeKind::Ref { inner: c_in, .. } = self.types.get(concrete).clone() {
                    // Allow `&[T]` pattern to unify against `&[E; N]` unsized coercion!
                    if let (TypeExprKind::Slice(p_elem), TypeKind::Array { elem: c_elem, .. }) =
                        (&p_in.kind, self.types.get(c_in).clone())
                    {
                        self.unify_type_expr(
                            p_elem,
                            c_elem,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    } else {
                        let before = inferred_types.len() + inferred_consts.len();
                        self.unify_type_expr(
                            p_in,
                            c_in,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                        // Also allow smart-pointer and nested-ref Deref coercion during inference
                        // (e.g. `&Rc<Cell<T>>` / `&Box<T>` / `&mut &mut Serializer<W, F>` unified
                        // against `&Cell<U>` / `&U` / `&mut Serializer<W, F>`).
                        if inferred_types.len() + inferred_consts.len() == before
                            && let Some(dt) = self
                                .rc_inner_ty(c_in)
                                .or_else(|| self.box_inner_ty(c_in))
                                .or_else(|| {
                                    if !matches!(p_in.kind, TypeExprKind::Ref { .. })
                                        && let TypeKind::Ref {
                                            mutable: c2_mut,
                                            inner: dt,
                                        } = self.types.get(c_in).clone()
                                        && (!*p_mut || c2_mut)
                                    {
                                        Some(dt)
                                    } else {
                                        None
                                    }
                                })
                        {
                            self.unify_type_expr(
                                p_in,
                                dt,
                                generics,
                                inferred_types,
                                inferred_consts,
                                tpl_mod,
                                tpl_self,
                            );
                        }
                    }
                }
            }
            TypeExprKind::Ptr { inner: p_in, .. } => {
                let c_inner = match self.types.get(concrete) {
                    TypeKind::Ptr { inner, .. } | TypeKind::Ref { inner, .. } => Some(*inner),
                    _ => None,
                };
                if let Some(c_in) = c_inner {
                    self.unify_type_expr(
                        p_in,
                        c_in,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
            }
            TypeExprKind::Slice(p_elem) => {
                let c_elem = match self.types.get(concrete) {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                    _ => self.vec_elem_ty(concrete).or_else(|| {
                        let bin = self.box_inner_ty(concrete)?;
                        match self.types.get(bin) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => None,
                        }
                    }),
                };
                if let Some(ce) = c_elem {
                    self.unify_type_expr(
                        p_elem,
                        ce,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
            }
            TypeExprKind::Array(p_elem, p_len) => {
                if let TypeKind::Array { elem: ce, len } = self.types.get(concrete).clone() {
                    self.unify_type_expr(
                        p_elem,
                        ce,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                    if let ExprKind::Path {
                        segs,
                        parent_ty_args,
                        ty_args,
                    } = &p_len.kind
                        && segs.len() == 1
                        && parent_ty_args.is_empty()
                        && ty_args.is_empty()
                    {
                        self.bind_const_param(
                            &segs[0],
                            len as i128,
                            generics,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                }
            }
            TypeExprKind::Tuple(p_elems) => {
                if let TypeKind::Tuple(ct) = self.types.get(concrete).clone() {
                    for (pe, ce) in p_elems.iter().zip(ct.elems.iter()) {
                        self.unify_type_expr(
                            pe,
                            *ce,
                            generics,
                            inferred_types,
                            inferred_consts,
                            tpl_mod,
                            tpl_self,
                        );
                    }
                }
            }
            TypeExprKind::FnPtr { params, ret, .. } => {
                let (c_params, c_ret) = match self.types.get(concrete).clone() {
                    TypeKind::FnPtr(fp) => (fp.params, fp.ret),
                    _ => match self.closures.get(&concrete) {
                        Some(ci) => (ci.params.clone(), ci.ret),
                        None => return,
                    },
                };
                for (pp, cp) in params.iter().zip(c_params.iter()) {
                    self.unify_type_expr(
                        pp,
                        *cp,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
                if let Some(pr) = ret {
                    self.unify_type_expr(
                        pr,
                        c_ret,
                        generics,
                        inferred_types,
                        inferred_consts,
                        tpl_mod,
                        tpl_self,
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn unify_fn_bound(
        &mut self,
        fb: &FnBound,
        concrete: TypeId,
        generics: &[GenericParam],
        inferred_types: &mut BTreeMap<String, TypeId>,
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        let fn_inner = self.peel_fn_wrappers(concrete);
        let (c_params, c_ret) = if let Some(ci) = self
            .closures
            .get(&concrete)
            .or_else(|| self.closures.get(&fn_inner))
        {
            (ci.params.clone(), ci.ret)
        } else if let TypeKind::FnPtr(fp) = self.types.get(concrete) {
            (fp.params.clone(), fp.ret)
        } else if let TypeKind::FnPtr(fp) = self.types.get(fn_inner) {
            (fp.params.clone(), fp.ret)
        } else if let TypeKind::DynTrait(dt) = self.types.get(concrete)
            && let Some((ps, r)) = &dt.fn_sig
        {
            (ps.clone(), *r)
        } else if let TypeKind::DynTrait(dt) = self.types.get(fn_inner)
            && let Some((ps, r)) = &dt.fn_sig
        {
            (ps.clone(), *r)
        } else {
            return;
        };
        for (pp, cp) in fb.params.iter().zip(c_params.iter()) {
            self.unify_type_expr(
                pp,
                *cp,
                generics,
                inferred_types,
                inferred_consts,
                tpl_mod,
                tpl_self,
            );
        }
        if let Some(pr) = &fb.ret {
            let eff_ret = if fb.is_async {
                let fut_tid = self.core_future_trait_id();
                self.resolve_assoc_type(c_ret, fut_tid, "Output")
                    .unwrap_or(c_ret)
            } else {
                c_ret
            };
            self.unify_type_expr(
                pr,
                eff_ret,
                generics,
                inferred_types,
                inferred_consts,
                tpl_mod,
                tpl_self,
            );
        }
    }

    fn bind_const_param(
        &mut self,
        cname: &str,
        val: i128,
        generics: &[GenericParam],
        inferred_consts: &mut BTreeMap<String, (i128, TypeId)>,
        tpl_mod: usize,
        tpl_self: Option<TypeId>,
    ) {
        if let Some(GenericParam::Const { ty, .. }) = generics
            .iter()
            .find(|g| matches!(g, GenericParam::Const { name, .. } if name == cname))
        {
            let cty = self.resolve_type(ty, tpl_mod, tpl_self).unwrap_or(TY_USIZE);
            inferred_consts
                .entry(String::from(cname))
                .or_insert((val, cty));
        }
    }

    pub(crate) fn sync_generic_impl_index(&mut self) {
        let cur_len = self.generic_impls.len();
        if self.generic_impl_index_len == cur_len {
            return;
        }
        if self.generic_impl_index_len > cur_len {
            self.generic_impl_method_index.clear();
            self.generic_impl_by_gid_method.clear();
            self.generic_impls_by_gid.clear();
            self.generic_impl_const_index.clear();
            self.generic_impl_index_len = 0;
        }
        let saved_subst = core::mem::take(&mut self.subst_stack);
        for idx in self.generic_impl_index_len..cur_len {
            let imp_mod = self.generic_impls[idx].mod_id;
            let target_gid = match &self.generic_impls[idx].block.target.kind {
                TypeExprKind::Path { segs, .. } => {
                    self.resolve_generic_type_path(segs, imp_mod).or_else(|| {
                        self.resolve_type_path(segs, imp_mod, None)
                            .and_then(|tid| self.mono_type_origin.get(&tid).map(|&(g, _)| g))
                    })
                }
                _ => None,
            };
            let unwrapped_gid = target_gid.map(|g| self.unwrap_generic_type_alias(g));
            if let Some(tgid) = target_gid {
                self.generic_impls_by_gid.entry(tgid).or_default().push(idx);
                if let Some(ugid) = unwrapped_gid
                    && ugid != tgid
                {
                    self.generic_impls_by_gid.entry(ugid).or_default().push(idx);
                }
            }
            let block = Rc::clone(&self.generic_impls[idx].block);
            for (item_idx, it) in block.items.iter().enumerate() {
                match &it.kind {
                    ItemKind::Fn(f) => {
                        self.generic_impl_method_index
                            .entry(f.name.clone())
                            .or_default()
                            .push((idx, item_idx));
                        if let Some(tgid) = target_gid {
                            self.generic_impl_by_gid_method
                                .entry((tgid, f.name.clone()))
                                .or_default()
                                .push((idx, item_idx));
                            if let Some(ugid) = unwrapped_gid
                                && ugid != tgid
                            {
                                self.generic_impl_by_gid_method
                                    .entry((ugid, f.name.clone()))
                                    .or_default()
                                    .push((idx, item_idx));
                            }
                        }
                    }
                    ItemKind::Const(c) => {
                        self.generic_impl_const_index
                            .entry(c.name.clone())
                            .or_default()
                            .push((idx, item_idx));
                    }
                    _ => {}
                }
            }
        }
        self.subst_stack = saved_subst;
        self.generic_impl_index_len = cur_len;
    }

    /// Find a generic `impl` block matching `target_ty` that defines a method named `method`.
    pub(crate) fn find_generic_impl_method(
        &mut self,
        target_ty: TypeId,
        method: &str,
    ) -> Option<(usize, SubstEnv, FnDecl, Vec<Attr>, usize, FileId)> {
        self.sync_generic_impl_index();
        let cur_len = self.generic_impls.len();
        if self.generic_impl_method_cache.0 != cur_len {
            self.generic_impl_method_cache.1.clear();
            self.generic_impl_method_cache.0 = cur_len;
        }
        if let Some(cached) = self
            .generic_impl_method_cache
            .1
            .get(&TypeNameRef(target_ty, method))
        {
            let (idx, subst, item_idx) = cached.as_ref()?;
            let imp = &self.generic_impls[*idx];
            let item = &imp.block.items[*item_idx];
            if let ItemKind::Fn(f) = &item.kind {
                return Some((
                    *idx,
                    subst.clone(),
                    f.clone(),
                    item.attrs.clone(),
                    imp.mod_id,
                    imp.file,
                ));
            }
            return None;
        }
        let Some(cands) = self.generic_impl_method_index.get(method).cloned() else {
            self.generic_impl_method_cache
                .1
                .insert((target_ty, String::from(method)), None);
            return None;
        };
        for (idx, item_idx) in cands {
            let imp_mod = self.generic_impls[idx].mod_id;
            let imp_file = self.generic_impls[idx].file;
            let block = Rc::clone(&self.generic_impls[idx].block);
            if let Some(mut subst) = self.match_impl_target_with_trait_args_where(
                &block.generics,
                &block.target,
                target_ty,
                None,
                &[],
                &[],
                &block.where_assoc_bounds,
                &block.where_trait_bounds,
                imp_mod,
                false,
            ) {
                if !self.satisfies_subst_bounds_for_self(
                    &subst,
                    &block.generics,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) || !self.satisfies_where_trait_bounds(
                    &subst,
                    &block.generics,
                    &block.where_trait_bounds,
                    imp_mod,
                    Some(target_ty),
                    1,
                ) {
                    continue;
                }
                self.bind_generic_trait_bound_args(
                    &block.generics,
                    imp_mod,
                    Some(target_ty),
                    &mut subst,
                );
                if !block.where_trait_bounds.is_empty() {
                    self.bind_where_trait_bound_args(
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(target_ty),
                        &mut subst,
                    );
                }
                let item = &block.items[item_idx];
                if let ItemKind::Fn(f) = &item.kind {
                    if self.generic_impls.len() == cur_len {
                        self.generic_impl_method_cache.1.insert(
                            (target_ty, String::from(method)),
                            Some((idx, subst.clone(), item_idx)),
                        );
                    }
                    return Some((idx, subst, f.clone(), item.attrs.clone(), imp_mod, imp_file));
                }
            }
        }
        if self.generic_impls.len() == cur_len {
            self.generic_impl_method_cache
                .1
                .insert((target_ty, String::from(method)), None);
        }
        None
    }

    /// Find a generic `impl` block matching `target_ty` that defines an associated `const`.
    pub(crate) fn resolve_generic_impl_const(
        &mut self,
        target_ty: TypeId,
        const_name: &str,
    ) -> Option<(ConstVal, TypeId)> {
        if let Some(cached) = self
            .generic_impl_const_cache
            .get(&(target_ty, String::from(const_name)))
        {
            return Some(cached.clone());
        }
        self.sync_generic_impl_index();
        let cands = self.generic_impl_const_index.get(const_name)?.clone();
        for (idx, item_idx) in cands {
            let imp_mod = self.generic_impls[idx].mod_id;
            let block = Rc::clone(&self.generic_impls[idx].block);
            if let Some(subst) = self.match_impl_target_with_trait_args_where(
                &block.generics,
                &block.target,
                target_ty,
                None,
                &[],
                &[],
                &block.where_assoc_bounds,
                &block.where_trait_bounds,
                imp_mod,
                false,
            ) && let ItemKind::Const(cdecl) = &block.items[item_idx].kind
            {
                let prev_touched = self.const_eval_touched_async;
                self.const_eval_touched_async = false;
                self.push_subst(subst.clone());
                let res = (|| -> Result<(ConstVal, TypeId), RustError> {
                    let cty = self.resolve_type(&cdecl.ty, imp_mod, Some(target_ty))?;
                    match self.eval_const_expr(&cdecl.init, Some(cty), imp_mod, Some(target_ty)) {
                        Ok(v) => Ok(v),
                        Err(_) if cty == TY_UNIT => Ok((ConstVal::Unit, TY_UNIT)),
                        Err(e) => Err(e),
                    }
                })();
                self.pop_subst();
                let touched = self.const_eval_touched_async;
                self.const_eval_touched_async = prev_touched || touched;
                if let Ok((cv, cty)) = res {
                    if touched && !self.async_layouts_finalized && self.const_eval_depth == 0 {
                        let gid = self.register_deferred_async_const(
                            Some((target_ty, String::from(const_name))),
                            &cv,
                            cty,
                            cdecl.init.clone(),
                            imp_mod,
                            Some(target_ty),
                            Some(subst),
                            cdecl.span,
                        );
                        return Some((ConstVal::DeferredGlobal(gid), cty));
                    }
                    self.generic_impl_const_cache
                        .insert((target_ty, String::from(const_name)), (cv.clone(), cty));
                    return Some((cv, cty));
                }
            }
        }
        None
    }

    /// Match an `impl<...> TargetType` header against a concrete `TypeId`, returning
    /// the concrete `SubstEnv` for the impl's generic parameters if it matches.
    pub(crate) fn match_impl_target(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        impl_mod: usize,
    ) -> Option<SubstEnv> {
        self.match_impl_target_with_trait_args(
            impl_generics,
            impl_target,
            concrete_ty,
            None,
            &[],
            &[],
            impl_mod,
        )
    }

    /// Deduce remaining type/const params from associated-type bounds such as
    /// `impl<W: Word, const N: usize, G: Generator<Output = [W; N]>> BlockRng<G>`
    /// or `impl<T, P: TypedValueParser<Value = T>> AnyValueParser for P`.
    pub(crate) fn deduce_assoc_bounds(
        &mut self,
        impl_generics: &[GenericParam],
        impl_mod: usize,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        self.deduce_assoc_bounds_with_self(impl_generics, impl_mod, None, inf_types, inf_consts);
    }

    pub(crate) fn resolve_trait_impl_generic_args(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
    ) -> Option<Vec<Option<MonoArg>>> {
        if let TypeKind::DynTrait(dt) = self.types.get(concrete_ty).clone()
            && dt.trait_id == trait_id.0 as usize
            && !dt.type_args.is_empty()
        {
            return Some(
                dt.type_args
                    .into_iter()
                    .map(|t| Some(MonoArg::Type(t)))
                    .collect(),
            );
        }
        if self.deduce_assoc_depth >= 10 {
            return None;
        }
        self.sync_trait_impl_index();
        let idxs = self.collect_trait_impl_candidates(trait_id, concrete_ty);
        if idxs.is_empty() {
            return None;
        }
        let tr_mod = self.traits[trait_id.0 as usize].mod_id;
        let tr_gens = self.traits[trait_id.0 as usize].decl.generics.clone();
        self.deduce_assoc_depth += 1;
        let mut merged: Option<Vec<Option<MonoArg>>> = None;
        let mut any_match = false;
        let resolve_imp_args =
            |this: &mut Self, imp_targs: &[GenericArg], imp_mod: usize| -> Vec<Option<MonoArg>> {
                imp_targs
                    .iter()
                    .enumerate()
                    .map(|(gi, ga)| match ga {
                        GenericArg::Type(te) => this
                            .resolve_type(te, imp_mod, Some(concrete_ty))
                            .ok()
                            .map(MonoArg::Type),
                        GenericArg::Const(ce) => {
                            let exp_cty = tr_gens.get(gi).and_then(|gp| match gp {
                                GenericParam::Const { ty, .. } => {
                                    this.resolve_type(ty, tr_mod, None).ok()
                                }
                                _ => None,
                            });
                            this.eval_const_expr(ce, exp_cty, imp_mod, Some(concrete_ty))
                                .ok()
                                .and_then(|(cv, _)| cv.as_i128())
                                .map(MonoArg::Const)
                        }
                    })
                    .collect()
            };
        for idx in idxs {
            if let Some(rt) = self.trait_impls[idx].resolved_target {
                if rt != concrete_ty {
                    continue;
                }
                let imp_mod = self.trait_impls[idx].mod_id;
                let block = Rc::clone(&self.trait_impls[idx].block);
                let imp_targs = block
                    .trait_path
                    .as_ref()
                    .map_or(&[][..], |(_, a)| a.as_slice());
                let saved = core::mem::take(&mut self.subst_stack);
                let cand = resolve_imp_args(self, imp_targs, imp_mod);
                self.subst_stack = saved;
                if cand.iter().any(Option::is_some) {
                    if !any_match {
                        merged = Some(cand);
                        any_match = true;
                    } else if let Some(ref mut acc) = merged {
                        for (a, c) in acc.iter_mut().zip(cand.iter()) {
                            if *a != *c {
                                *a = None;
                            }
                        }
                    }
                }
                continue;
            }
            let imp_mod = self.trait_impls[idx].mod_id;
            let block = Rc::clone(&self.trait_impls[idx].block);
            if block.generics.is_empty() {
                let saved = core::mem::take(&mut self.subst_stack);
                let resolved = self.resolve_type(&block.target, imp_mod, None).ok();
                self.subst_stack = saved;
                if let Some(rt) = resolved {
                    self.trait_impls[idx].resolved_target = Some(rt);
                    if rt != concrete_ty {
                        continue;
                    }
                    let imp_targs = block
                        .trait_path
                        .as_ref()
                        .map_or(&[][..], |(_, a)| a.as_slice());
                    let saved = core::mem::take(&mut self.subst_stack);
                    let cand = resolve_imp_args(self, imp_targs, imp_mod);
                    self.subst_stack = saved;
                    if cand.iter().any(Option::is_some) {
                        if !any_match {
                            merged = Some(cand);
                            any_match = true;
                        } else if let Some(ref mut acc) = merged {
                            for (a, c) in acc.iter_mut().zip(cand.iter()) {
                                if *a != *c {
                                    *a = None;
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let blanket_fn_bound =
                if let Some(bname) = traits::blanket_target_param(&block.generics, &block.target) {
                    let is_callable = self.closures.contains_key(&concrete_ty)
                        || matches!(self.types.get(concrete_ty), TypeKind::FnPtr(_));
                    if !is_callable {
                        continue;
                    }
                    let fb_opt = block.generics.iter().find_map(|gp| match gp {
                        GenericParam::Type {
                            name,
                            fn_bound: Some(fb),
                            ..
                        } if name == bname => Some(fb.clone()),
                        _ => None,
                    });
                    let Some(fb) = fb_opt else {
                        continue;
                    };
                    Some((String::from(bname), fb))
                } else {
                    None
                };
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let saved = core::mem::take(&mut self.subst_stack);
            let target_ok = if let Some((bname, fb)) = blanket_fn_bound {
                inf_t.insert(bname, concrete_ty);
                self.unify_fn_bound(
                    &fb,
                    concrete_ty,
                    &block.generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    Some(concrete_ty),
                );
                inf_t.len() > 1
            } else {
                self.unify_type_expr(
                    &block.target,
                    concrete_ty,
                    &block.generics,
                    &mut inf_t,
                    &mut inf_c,
                    imp_mod,
                    None,
                );
                self.push_subst(SubstEnv {
                    types: inf_t.clone(),
                    consts: inf_c.clone(),
                    ..SubstEnv::default()
                });
                let ok = self
                    .resolve_type(&block.target, imp_mod, Some(concrete_ty))
                    .ok()
                    == Some(concrete_ty);
                self.pop_subst();
                ok
            };
            if target_ok {
                self.deduce_assoc_bounds_with_self(
                    &block.generics,
                    imp_mod,
                    Some(concrete_ty),
                    &mut inf_t,
                    &mut inf_c,
                );
                let imp_targs = block
                    .trait_path
                    .as_ref()
                    .map_or(&[][..], |(_, a)| a.as_slice());
                let needs_wtb = !block.where_trait_bounds.is_empty()
                    && block.generics.iter().any(|gp| {
                        matches!(gp, GenericParam::Type { name, .. } if !inf_t.contains_key(name))
                    });
                if needs_wtb {
                    self.deduce_where_trait_bound_args(
                        &block.generics,
                        &block.where_trait_bounds,
                        imp_mod,
                        Some(concrete_ty),
                        &mut inf_t,
                        &mut inf_c,
                    );
                }
                self.push_subst(SubstEnv {
                    types: inf_t,
                    consts: inf_c,
                    ..SubstEnv::default()
                });
                let cand = resolve_imp_args(self, imp_targs, imp_mod);
                self.pop_subst();
                if cand.iter().any(Option::is_some) {
                    if !any_match {
                        merged = Some(cand);
                        any_match = true;
                    } else if let Some(ref mut acc) = merged {
                        for (a, c) in acc.iter_mut().zip(cand.iter()) {
                            if *a != *c {
                                *a = None;
                            }
                        }
                    }
                }
            }
            self.subst_stack = saved;
        }
        self.deduce_assoc_depth -= 1;
        merged.filter(|v| v.iter().any(Option::is_some))
    }

    pub(crate) fn resolve_trait_impl_type_args(
        &mut self,
        concrete_ty: TypeId,
        trait_id: TraitId,
    ) -> Option<Vec<Option<TypeId>>> {
        let gargs = self.resolve_trait_impl_generic_args(concrete_ty, trait_id)?;
        let tys: Vec<Option<TypeId>> = gargs
            .into_iter()
            .filter_map(|ma| match ma {
                Some(MonoArg::Type(t)) => Some(Some(t)),
                None => Some(None),
                Some(MonoArg::Const(_)) => None,
            })
            .collect();
        if tys.iter().any(Option::is_some) {
            Some(tys)
        } else {
            None
        }
    }

    pub(crate) fn deduce_where_trait_bound_args(
        &mut self,
        impl_generics: &[GenericParam],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        impl_mod: usize,
        self_ty: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if where_trait_bounds.is_empty()
            || self.assoc_type_active.len() >= 24
            || self.deduce_assoc_depth >= 4
        {
            return;
        }
        let has_unbound_gp = |wt_args: &[GenericArg], inf: &BTreeMap<String, TypeId>| -> bool {
            impl_generics.iter().any(|gp| {
                let GenericParam::Type { name, .. } = gp else {
                    return false;
                };
                !inf.contains_key(name)
                    && wt_args.iter().any(|ga| match ga {
                        GenericArg::Type(te) => {
                            crate::rust::sema::body::ast_util::type_expr_mentions_ident(te, name)
                        }
                        GenericArg::Const(_) => false,
                    })
            })
        };
        if !where_trait_bounds
            .iter()
            .any(|(_, _, wa)| !wa.is_empty() && has_unbound_gp(wa, inf_types))
        {
            return;
        }
        self.deduce_assoc_depth += 1;
        for _ in 0..2 {
            let before = inf_types.len() + inf_consts.len();
            for (lhs_te, tpath, wt_args) in where_trait_bounds {
                if wt_args.is_empty() || !has_unbound_gp(wt_args, inf_types) {
                    continue;
                }
                let Some(req_tid) = self.resolve_trait_path(tpath, impl_mod) else {
                    continue;
                };
                let saved = core::mem::take(&mut self.subst_stack);
                self.subst_stack.push(SubstEnv {
                    types: inf_types.clone(),
                    consts: inf_consts.clone(),
                    ..SubstEnv::default()
                });
                let lhs_ty_opt = self.resolve_type(lhs_te, impl_mod, self_ty).ok();
                self.subst_stack = saved;
                let Some(lhs_ty) = lhs_ty_opt else {
                    continue;
                };
                if let Some(actual_targs) = self.resolve_trait_impl_type_args(lhs_ty, req_tid) {
                    for (ga, aty_opt) in wt_args.iter().zip(actual_targs.iter()) {
                        if let (GenericArg::Type(te), Some(aty)) = (ga, *aty_opt) {
                            self.unify_type_expr(
                                te,
                                aty,
                                impl_generics,
                                inf_types,
                                inf_consts,
                                impl_mod,
                                self_ty,
                            );
                        }
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
        self.deduce_assoc_depth -= 1;
    }

    pub(crate) fn deduce_assoc_bounds_with_self(
        &mut self,
        impl_generics: &[GenericParam],
        impl_mod: usize,
        self_ty: Option<TypeId>,
        inf_types: &mut BTreeMap<String, TypeId>,
        inf_consts: &mut BTreeMap<String, (i128, TypeId)>,
    ) {
        if self.assoc_type_active.len() >= 24 || self.deduce_assoc_depth >= 10 {
            return;
        }
        self.deduce_assoc_depth += 1;
        for pass in 0..3 {
            let before = inf_types.len() + inf_consts.len();
            for gp in impl_generics {
                let GenericParam::Type {
                    name,
                    assoc_bounds,
                    trait_bound_args,
                    ..
                } = gp
                else {
                    continue;
                };
                if assoc_bounds.is_empty() && trait_bound_args.is_empty() {
                    continue;
                }
                let Some(&bound_ty) = inf_types.get(name) else {
                    continue;
                };
                for (tpath, raw_targs) in trait_bound_args {
                    if raw_targs.is_empty() {
                        continue;
                    }
                    let Some(req_tid) = self.resolve_trait_path(tpath, impl_mod) else {
                        continue;
                    };
                    if let Some(actual_gargs) =
                        self.resolve_trait_impl_generic_args(bound_ty, req_tid)
                    {
                        for (gi, ga) in raw_targs.iter().enumerate() {
                            match (ga, actual_gargs.get(gi).and_then(|x| x.as_ref())) {
                                (GenericArg::Type(te), Some(&MonoArg::Type(at))) => {
                                    self.unify_type_expr(
                                        te,
                                        at,
                                        impl_generics,
                                        inf_types,
                                        inf_consts,
                                        impl_mod,
                                        self_ty,
                                    );
                                }
                                (GenericArg::Const(ce), Some(&MonoArg::Const(cv))) => {
                                    if let ExprKind::Path {
                                        segs,
                                        parent_ty_args,
                                        ty_args,
                                    } = &ce.kind
                                        && segs.len() == 1
                                        && parent_ty_args.is_empty()
                                        && ty_args.is_empty()
                                        && !inf_consts.contains_key(&segs[0])
                                        && let Some(GenericParam::Const { ty, .. }) =
                                            impl_generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Const { name: cn, .. } if cn == &segs[0])
                                            })
                                        && let Ok(cty) = self.resolve_type(ty, impl_mod, self_ty)
                                    {
                                        inf_consts.insert(segs[0].clone(), (cv, cty));
                                    }
                                }
                                (GenericArg::Type(te), Some(&MonoArg::Const(cv))) => {
                                    if let TypeExprKind::Path { segs, args } = &te.kind
                                        && segs.len() == 1
                                        && args.is_empty()
                                        && !inf_consts.contains_key(&segs[0])
                                        && let Some(GenericParam::Const { ty, .. }) =
                                            impl_generics.iter().find(|gp| {
                                                matches!(gp, GenericParam::Const { name: cn, .. } if cn == &segs[0])
                                            })
                                        && let Ok(cty) = self.resolve_type(ty, impl_mod, self_ty)
                                    {
                                        inf_consts.insert(segs[0].clone(), (cv, cty));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                for (tpath, assoc_name, assoc_te) in assoc_bounds {
                    let req_tid = self.resolve_trait_path(tpath, impl_mod);
                    let mut resolved_targs = Vec::new();
                    if let Some((_, raw_targs)) = trait_bound_args.iter().find(|(bp, _)| {
                        bp == tpath
                            || (req_tid.is_some()
                                && self.resolve_trait_path(bp, impl_mod) == req_tid)
                    }) && !raw_targs.is_empty()
                    {
                        self.push_subst(SubstEnv {
                            types: inf_types.clone(),
                            consts: inf_consts.clone(),
                            ..SubstEnv::default()
                        });
                        for ga in raw_targs {
                            if let GenericArg::Type(te) = ga
                                && let Ok(t) = self.resolve_type(te, impl_mod, self_ty)
                            {
                                resolved_targs.push(t);
                            }
                        }
                        self.pop_subst();
                    }
                    let actual_assoc = if !resolved_targs.is_empty() {
                        self.resolve_assoc_type_with_args(
                            bound_ty,
                            req_tid,
                            &resolved_targs,
                            assoc_name,
                            &[],
                            impl_mod,
                            self_ty,
                            Span::default(),
                        )
                    } else {
                        self.resolve_assoc_type(bound_ty, req_tid, assoc_name)
                            .or_else(|| {
                                req_tid.and_then(|_| {
                                    self.resolve_assoc_type(bound_ty, None, assoc_name)
                                })
                            })
                    };
                    if let Some(actual_assoc) = actual_assoc
                        && !(pass == 0
                            && actual_assoc == TY_NEVER
                            && req_tid == self.core_future_trait_id()
                            && assoc_name == "Output")
                    {
                        self.unify_type_expr(
                            assoc_te,
                            actual_assoc,
                            impl_generics,
                            inf_types,
                            inf_consts,
                            impl_mod,
                            self_ty,
                        );
                    }
                }
            }
            if inf_types.len() + inf_consts.len() == before {
                break;
            }
        }
        self.deduce_assoc_depth -= 1;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_impl_target_with_trait_args(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        trait_id: Option<TraitId>,
        trait_args: &[GenericArg],
        trait_arg_tys: &[TypeId],
        impl_mod: usize,
    ) -> Option<SubstEnv> {
        self.match_impl_target_with_trait_args_ex(
            impl_generics,
            impl_target,
            concrete_ty,
            trait_id,
            trait_args,
            trait_arg_tys,
            impl_mod,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_impl_target_with_trait_args_ex(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        trait_id: Option<TraitId>,
        trait_args: &[GenericArg],
        trait_arg_tys: &[TypeId],
        impl_mod: usize,
        allow_unbound_trait_params: bool,
    ) -> Option<SubstEnv> {
        self.match_impl_target_with_trait_args_where(
            impl_generics,
            impl_target,
            concrete_ty,
            trait_id,
            trait_args,
            trait_arg_tys,
            &[],
            &[],
            impl_mod,
            allow_unbound_trait_params,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_impl_target_with_trait_args_where(
        &mut self,
        impl_generics: &[GenericParam],
        impl_target: &TypeExpr,
        concrete_ty: TypeId,
        trait_id: Option<TraitId>,
        trait_args: &[GenericArg],
        trait_arg_tys: &[TypeId],
        where_assoc_bounds: &[(TypeExpr, Vec<String>, String, TypeExpr)],
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
        impl_mod: usize,
        allow_unbound_trait_params: bool,
    ) -> Option<SubstEnv> {
        // Built-in marker `core::__FnPtrImpl<__F>` matches any `TypeKind::FnPtr(_)`
        // (binding `__F = concrete_ty` so each function pointer type gets its own
        // monomorphization for `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`, `Debug`, `Pointer`).
        if let TypeExprKind::Path { segs, args } = &impl_target.kind
            && segs.last().map(String::as_str) == Some("__FnPtrImpl")
            && args.len() == 1
        {
            if !matches!(self.types.get(concrete_ty), TypeKind::FnPtr(_)) {
                return None;
            }
            if let GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs: ps, args: pa },
                ..
            }) = &args[0]
                && ps.len() == 1
                && pa.is_empty()
            {
                let mut subst = SubstEnv::default();
                subst.types.insert(ps[0].clone(), concrete_ty);
                let mut args_ok = true;
                if !trait_arg_tys.is_empty() {
                    let saved_stack = core::mem::take(&mut self.subst_stack);
                    self.subst_stack.push(subst.clone());
                    for (i, &aty) in trait_arg_tys.iter().enumerate() {
                        if let Some(ga) = trait_args.get(i) {
                            if let GenericArg::Type(te) = ga
                                && self.resolve_type(te, impl_mod, Some(concrete_ty)).ok()
                                    != Some(aty)
                            {
                                args_ok = false;
                                break;
                            }
                        } else if let Some(tid) = trait_id
                            && let Some(GenericParam::Type {
                                default: Some(def_te),
                                ..
                            }) = self.traits[tid.0 as usize].decl.generics.get(i).cloned()
                        {
                            let tmod = self.traits[tid.0 as usize].mod_id;
                            if self.resolve_type(&def_te, tmod, Some(concrete_ty)).ok() != Some(aty)
                            {
                                args_ok = false;
                                break;
                            }
                        } else {
                            args_ok = false;
                            break;
                        }
                    }
                    self.subst_stack = saved_stack;
                }
                return if args_ok { Some(subst) } else { None };
            }
        }
        // Fast structural head pre-check: `resolve_type(impl_target)` can only equal
        // `concrete_ty` when the outermost non-path syntactic shape matches exactly.
        match (&impl_target.kind, self.types.get(concrete_ty)) {
            (TypeExprKind::Ref { mutable: m1, .. }, TypeKind::Ref { mutable: m2, .. })
                if m1 == m2 => {}
            (TypeExprKind::Ref { .. }, _) => return None,
            (TypeExprKind::Ptr { mutable: m1, .. }, TypeKind::Ptr { mutable: m2, .. })
                if m1 == m2 => {}
            (TypeExprKind::Ptr { .. }, _) => return None,
            (TypeExprKind::Slice(_), TypeKind::Slice(_)) => {}
            (TypeExprKind::Slice(_), _) => return None,
            (TypeExprKind::Array(..), TypeKind::Array { .. }) => {}
            (TypeExprKind::Array(..), _) => return None,
            (TypeExprKind::Tuple(es), TypeKind::Unit) if es.is_empty() => {}
            (TypeExprKind::Tuple(es), TypeKind::Tuple(t)) if es.len() == t.elems.len() => {}
            (TypeExprKind::Tuple(_), _) => return None,
            (TypeExprKind::FnPtr { .. }, TypeKind::FnPtr(_)) => {}
            (TypeExprKind::FnPtr { .. }, _) => return None,
            (TypeExprKind::DynTrait { .. }, TypeKind::DynTrait(_)) => {}
            (TypeExprKind::DynTrait { .. }, _) => return None,
            (TypeExprKind::Never, TypeKind::Never) => {}
            (TypeExprKind::Never, _) => return None,
            _ => {}
        }
        let mut inf_types = BTreeMap::new();
        let mut inf_consts = BTreeMap::new();
        let outer_subst_stack = core::mem::take(&mut self.subst_stack);
        self.unify_type_expr(
            impl_target,
            concrete_ty,
            impl_generics,
            &mut inf_types,
            &mut inf_consts,
            impl_mod,
            None,
        );
        for (ga, &aty) in trait_args.iter().zip(trait_arg_tys.iter()) {
            if let GenericArg::Type(te) = ga {
                self.unify_type_expr(
                    te,
                    aty,
                    impl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    impl_mod,
                    None,
                );
            }
        }
        self.subst_stack = outer_subst_stack;
        // When no explicit trait args were given, fill any still-unbound impl generic
        // params from defaulted trait parameters (e.g. `SimpleVmbusDevice<M = GpadlRingMem>`).
        if trait_arg_tys.is_empty()
            && !trait_args.is_empty()
            && let Some(tid) = trait_id
        {
            let tgens = self.traits[tid.0 as usize].decl.generics.clone();
            let tmod = self.traits[tid.0 as usize].mod_id;
            for (ga, tgp) in trait_args.iter().zip(tgens.iter()) {
                if let (
                    GenericArg::Type(te),
                    GenericParam::Type {
                        default: Some(def_te),
                        ..
                    },
                ) = (ga, tgp)
                    && let Ok(def_ty) = self.resolve_type(def_te, tmod, Some(concrete_ty))
                {
                    self.unify_type_expr(
                        te,
                        def_ty,
                        impl_generics,
                        &mut inf_types,
                        &mut inf_consts,
                        impl_mod,
                        None,
                    );
                }
            }
        }
        for gp in impl_generics {
            if let GenericParam::Type {
                name,
                fn_bound: Some(fb),
                ..
            } = gp
                && let Some(&fty) = inf_types.get(name)
            {
                self.unify_fn_bound(
                    fb,
                    fty,
                    impl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    impl_mod,
                    Some(concrete_ty),
                );
            }
        }
        for (lhs_te, tpath, targs) in where_trait_bounds {
            if tpath.len() == 1
                && tpath[0] == "__fn_bound"
                && let TypeExprKind::Path { segs, args } = &lhs_te.kind
                && segs.len() == 1
                && args.is_empty()
                && let Some(&fty) = inf_types.get(&segs[0])
                && let Some(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::ImplFn(fb),
                    ..
                })) = targs.first()
            {
                self.unify_fn_bound(
                    fb,
                    fty,
                    impl_generics,
                    &mut inf_types,
                    &mut inf_consts,
                    impl_mod,
                    Some(concrete_ty),
                );
            }
        }
        self.deduce_assoc_bounds(impl_generics, impl_mod, &mut inf_types, &mut inf_consts);
        if !where_assoc_bounds.is_empty() && self.deduce_assoc_depth < 8 {
            self.deduce_assoc_depth += 1;
            for _ in 0..4 {
                let before = inf_types.len() + inf_consts.len();
                for (lhs_te, tpath, assoc_name, assoc_te) in where_assoc_bounds {
                    let req_tid = self.resolve_trait_path(tpath, impl_mod);
                    let saved = core::mem::take(&mut self.subst_stack);
                    self.subst_stack.push(SubstEnv {
                        types: inf_types.clone(),
                        consts: inf_consts.clone(),
                        ..SubstEnv::default()
                    });
                    let lhs_ty_opt = self.resolve_type(lhs_te, impl_mod, Some(concrete_ty)).ok();
                    let mut resolved_targs = Vec::new();
                    if let Some(lhs_ty) = lhs_ty_opt {
                        for (wt_lhs, wt_path, wt_args) in where_trait_bounds {
                            if wt_args.is_empty() {
                                continue;
                            }
                            let wt_tid = self.resolve_trait_path(wt_path, impl_mod);
                            if (wt_path == tpath || (req_tid.is_some() && wt_tid == req_tid))
                                && self.resolve_type(wt_lhs, impl_mod, Some(concrete_ty)).ok()
                                    == Some(lhs_ty)
                            {
                                let mut cur_args = Vec::new();
                                let mut all_ok = true;
                                for ga in wt_args {
                                    if let GenericArg::Type(te) = ga {
                                        if let Ok(t) =
                                            self.resolve_type(te, impl_mod, Some(concrete_ty))
                                        {
                                            cur_args.push(t);
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                }
                                if all_ok && !cur_args.is_empty() {
                                    resolved_targs = cur_args;
                                    break;
                                }
                            }
                        }
                    }
                    self.subst_stack = saved;
                    let Some(lhs_ty) = lhs_ty_opt else {
                        continue;
                    };
                    let actual_assoc = if !resolved_targs.is_empty() {
                        self.resolve_assoc_type_with_args(
                            lhs_ty,
                            req_tid,
                            &resolved_targs,
                            assoc_name,
                            &[],
                            impl_mod,
                            Some(concrete_ty),
                            Span::default(),
                        )
                    } else {
                        self.resolve_assoc_type(lhs_ty, req_tid, assoc_name)
                    };
                    if let Some(actual_assoc) = actual_assoc {
                        self.unify_type_expr(
                            assoc_te,
                            actual_assoc,
                            impl_generics,
                            &mut inf_types,
                            &mut inf_consts,
                            impl_mod,
                            Some(concrete_ty),
                        );
                    }
                }
                if inf_types.len() + inf_consts.len() == before {
                    break;
                }
            }
            self.deduce_assoc_depth -= 1;
        }
        self.deduce_where_trait_bound_args(
            impl_generics,
            where_trait_bounds,
            impl_mod,
            Some(concrete_ty),
            &mut inf_types,
            &mut inf_consts,
        );
        let mut subst = SubstEnv::default();
        for gp in impl_generics {
            match gp {
                GenericParam::Type {
                    name, trait_bounds, ..
                } => {
                    if let Some(&tid) = inf_types.get(name) {
                        if self.types.is_unsized(tid) {
                            let allows_unsized = trait_bounds
                                .iter()
                                .any(|b| b.last().map(String::as_str) == Some("?Sized"))
                                || where_trait_bounds.iter().any(|(lhs, tp, _)| {
                                    tp.last().map(String::as_str) == Some("?Sized")
                                        && matches!(
                                            &lhs.kind,
                                            TypeExprKind::Path { segs, args }
                                                if segs.len() == 1
                                                    && args.is_empty()
                                                    && &segs[0] == name
                                        )
                                });
                            if !allows_unsized {
                                return None;
                            }
                        }
                        subst.types.insert(name.clone(), tid);
                    } else if !allow_unbound_trait_params {
                        return None;
                    }
                }
                GenericParam::Const { name, ty, .. } => {
                    if let Some(&(val, _)) = inf_consts.get(name) {
                        self.push_subst(subst.clone());
                        let cty = self.resolve_type(ty, impl_mod, None).ok();
                        self.pop_subst();
                        subst.consts.insert(name.clone(), (val, cty?));
                    } else if trait_arg_tys.len() < trait_args.len()
                        && trait_args.iter().any(|ga| match ga {
                            GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Path { segs, args },
                                ..
                            }) => segs.len() == 1 && segs[0] == *name && args.is_empty(),
                            GenericArg::Const(Expr {
                                kind: ExprKind::Path { segs, .. },
                                ..
                            }) => segs.len() == 1 && segs[0] == *name,
                            _ => false,
                        })
                    {
                        self.push_subst(subst.clone());
                        let cty = self.resolve_type(ty, impl_mod, None).ok();
                        self.pop_subst();
                        subst.consts.insert(name.clone(), (0, cty?));
                    } else if !allow_unbound_trait_params {
                        return None;
                    }
                }
            }
        }
        let saved_stack = core::mem::take(&mut self.subst_stack);
        self.subst_stack.push(subst.clone());
        let mut tba_changed = false;
        for gp in impl_generics {
            if let GenericParam::Type {
                name,
                trait_bound_args,
                ..
            } = gp
                && subst.types.contains_key(name)
            {
                for (tpath, targs) in trait_bound_args {
                    if targs.is_empty() {
                        continue;
                    }
                    let Some(btid) = self.resolve_trait_path(tpath, impl_mod) else {
                        continue;
                    };
                    let mut rargs = Vec::with_capacity(targs.len());
                    let mut all_ok = true;
                    for ga in targs {
                        if let GenericArg::Type(te) = ga {
                            if let Ok(rt) = self.resolve_type(te, impl_mod, Some(concrete_ty)) {
                                rargs.push(rt);
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                    }
                    if all_ok && !rargs.is_empty() {
                        subst
                            .trait_bound_args
                            .entry(name.clone())
                            .or_default()
                            .push((btid, rargs));
                        tba_changed = true;
                    }
                }
            }
        }
        for (lhs_te, tpath, targs) in where_trait_bounds {
            if targs.is_empty() || (tpath.len() == 1 && tpath[0] == "__fn_bound") {
                continue;
            }
            let TypeExprKind::Path { segs, args } = &lhs_te.kind else {
                continue;
            };
            if segs.len() != 1 || !args.is_empty() || !subst.types.contains_key(&segs[0]) {
                continue;
            }
            let Some(btid) = self.resolve_trait_path(tpath, impl_mod) else {
                continue;
            };
            let mut rargs = Vec::with_capacity(targs.len());
            let mut all_ok = true;
            for ga in targs {
                if let GenericArg::Type(te) = ga {
                    if let Ok(rt) = self.resolve_type(te, impl_mod, Some(concrete_ty)) {
                        rargs.push(rt);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok && !rargs.is_empty() {
                subst
                    .trait_bound_args
                    .entry(segs[0].clone())
                    .or_default()
                    .push((btid, rargs));
                tba_changed = true;
            }
        }
        if tba_changed {
            self.subst_stack[0] = subst.clone();
        }
        let resolved = self.resolve_type(impl_target, impl_mod, None).ok();
        let mut args_ok = true;
        if !trait_arg_tys.is_empty() {
            for (i, &aty) in trait_arg_tys.iter().enumerate() {
                if let Some(ga) = trait_args.get(i) {
                    if let GenericArg::Type(te) = ga
                        && self.resolve_type(te, impl_mod, Some(concrete_ty)).ok() != Some(aty)
                    {
                        args_ok = false;
                        break;
                    }
                } else if let Some(tid) = trait_id
                    && let Some(GenericParam::Type {
                        default: Some(def_te),
                        ..
                    }) = self.traits[tid.0 as usize].decl.generics.get(i).cloned()
                {
                    let tmod = self.traits[tid.0 as usize].mod_id;
                    if self.resolve_type(&def_te, tmod, Some(concrete_ty)).ok() != Some(aty) {
                        args_ok = false;
                        break;
                    }
                } else {
                    args_ok = false;
                    break;
                }
            }
        }
        self.subst_stack = saved_stack;
        if resolved == Some(concrete_ty) && args_ok {
            Some(subst)
        } else {
            None
        }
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
                                matches!(gp, GenericParam::Type { name, .. } if name == &segs[0])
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
                return Some((idx, imp.clone(), f.clone(), it.attrs.clone()));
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
                    return Some((idx, imp.clone(), f.clone(), it.attrs.clone()));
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
                        ItemKind::Fn(f) if f.name == fn_name => Some((f.clone(), it.attrs.clone())),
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
            let GenericParam::Type {
                name,
                trait_bounds,
                trait_bound_args,
                ..
            } = gp
            else {
                continue;
            };
            for (bpath, gargs) in trait_bound_args {
                let Some(btid) = self.resolve_trait_path(bpath, mod_id) else {
                    continue;
                };
                let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
                let mut arg_tys = Vec::new();
                let mut ok = true;
                for (gidx, ga) in gargs.iter().enumerate() {
                    if matches!(tr_gens.get(gidx), Some(GenericParam::Const { .. })) {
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
                        if let GenericParam::Type {
                            default: Some(def_te),
                            ..
                        } = gp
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
                if let GenericParam::Type { name, default, .. } = gp {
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
                    if matches!(st_gens.get(idx), Some(GenericParam::Const { .. })) {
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
                        if let GenericParam::Type {
                            default: Some(def_te),
                            ..
                        } = gp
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
                    if matches!(tr_gens.get(gidx), Some(GenericParam::Const { .. })) {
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
                        let tr_mod = self.traits[btid.0 as usize].mod_id;
                        let tr_gens = self.traits[btid.0 as usize].decl.generics.clone();
                        for gp in &tr_gens {
                            if let GenericParam::Type {
                                default: Some(def_te),
                                ..
                            } = gp
                                && let Ok(dt) = self.resolve_type(def_te, tr_mod, None)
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
                            .filter(|g| matches!(g, GenericParam::Type { .. }))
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
                        .any(|gp| matches!(gp, GenericParam::Type { name, .. } if name == &segs[0]))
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
                if let GenericParam::Type {
                    name, trait_bounds, ..
                } = gp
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
                    if let GenericParam::Type {
                        name, trait_bounds, ..
                    } = gp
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
                    if let GenericParam::Type {
                        name, trait_bounds, ..
                    } = gp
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
                    TypeExprKind::Qualified {
                        trait_path: Some(qtp),
                        assoc,
                        ..
                    } => {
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
                                if let GenericParam::Type {
                                    name, trait_bounds, ..
                                } = gp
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
                            if let GenericParam::Type {
                                name, trait_bounds, ..
                            } = gp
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
            self_ty,
            impl_trait_id,
            fn_id: fid,
            decl: decl.clone(),
            subst: Some(subst),
            enclosing_generics,
        };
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
        let fpath = self.files[pf.file.0 as usize].path.clone();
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
                self.pending_rpit_fns.insert(fid, pf);
                self.fn_sigs[fid.0 as usize].needs_rpit_body = true;
                return Err(e);
            }
        };
        self.fn_sigs[fid.0 as usize].ret = hf.ret;
        self.completed_hir_fns.push(hf);
        Ok(())
    }
}
