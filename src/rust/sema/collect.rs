//! Module item collection, `use` import resolution, and top-level signature,
//! layout, constant, and static declaration passes.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::derive::{DeriveDecl, PendingDerive};
use super::generics::*;
use super::resolve::{
    attr_str, compute_link_name, extract_link_lib, has_attr, has_derive, has_export_attr,
    is_test_attr, parse_inline_attrs, parse_repr_attrs, type_expr_has_impl_trait,
};
use super::{
    ExternFnSig, FieldList, FnSig, ModuleScope, PendingConst, PendingEnum, PendingExternFn,
    PendingFn, PendingImpl, PendingStatic, PendingStruct, PendingTypeAlias, PendingUnion,
    PendingUse, Sema, VariantSpec,
};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::types::*;

impl Sema {
    pub(super) fn collect_module_items(&mut self, mod_id: usize, file: FileId, items: &[Item]) {
        self.collect_module_items_with_prefix(mod_id, file, items, &[]);
    }

    fn collect_module_items_with_prefix(
        &mut self,
        mod_id: usize,
        file: FileId,
        items: &[Item],
        inline_prefix: &[String],
    ) {
        for item in items {
            match &item.kind {
                ItemKind::Struct(s) => {
                    let repr = parse_repr_attrs(&item.attrs);
                    if !s.generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        self.generic_types.push(GenericTypeTemplate {
                            mod_id,
                            name: s.name.clone(),
                            generics: s.generics.clone(),
                            repr,
                            kind: GenericTypeKind::Struct(s.clone()),
                        });
                        self.modules[mod_id]
                            .generic_types
                            .insert(s.name.clone(), gid);
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Struct(s.clone()),
                                resolved_target: None,
                            });
                        }
                    } else {
                        let ty_id = self.types.push(TypeKind::Struct(StructType {
                            name: s.name.clone(),
                            is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                            repr,
                            fields: Vec::new(),
                            size: 0,
                            align: 1,
                        }));
                        self.modules[mod_id].types.insert(s.name.clone(), ty_id);
                        if has_derive(&item.attrs, "PartialEq") || has_derive(&item.attrs, "Eq") {
                            self.derived_partial_eq.insert(ty_id);
                        }
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Struct(s.clone()),
                                resolved_target: Some(ty_id),
                            });
                        }
                        self.pending_structs.push(PendingStruct {
                            mod_id,
                            ty_id,
                            decl: s.clone(),
                            repr,
                        });
                    }
                }
                ItemKind::Union(u) => {
                    let repr = parse_repr_attrs(&item.attrs);
                    if !u.generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        self.generic_types.push(GenericTypeTemplate {
                            mod_id,
                            name: u.name.clone(),
                            generics: u.generics.clone(),
                            repr,
                            kind: GenericTypeKind::Union(u.clone()),
                        });
                        self.modules[mod_id]
                            .generic_types
                            .insert(u.name.clone(), gid);
                        if has_derive(&item.attrs, "Clone") {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Union(u.clone()),
                                resolved_target: None,
                            });
                        }
                    } else {
                        let ty_id = self.types.push(TypeKind::Union(UnionType {
                            name: u.name.clone(),
                            repr,
                            fields: Vec::new(),
                            size: 0,
                            align: 1,
                        }));
                        self.modules[mod_id].types.insert(u.name.clone(), ty_id);
                        self.pending_unions.push(PendingUnion {
                            mod_id,
                            ty_id,
                            decl: u.clone(),
                            repr,
                        });
                        if has_derive(&item.attrs, "Clone") {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Union(u.clone()),
                                resolved_target: Some(ty_id),
                            });
                        }
                    }
                }
                ItemKind::Enum(e) => {
                    let repr = parse_repr_attrs(&item.attrs);
                    if !e.generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        self.generic_types.push(GenericTypeTemplate {
                            mod_id,
                            name: e.name.clone(),
                            generics: e.generics.clone(),
                            repr,
                            kind: GenericTypeKind::Enum(e.clone()),
                        });
                        self.modules[mod_id]
                            .generic_types
                            .insert(e.name.clone(), gid);
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Enum(e.clone()),
                                resolved_target: None,
                            });
                        }
                    } else {
                        let ty_id = self.types.push(TypeKind::Enum(EnumType {
                            name: e.name.clone(),
                            repr,
                            tag_ty: TY_I32,
                            has_payload: false,
                            payload_offset: 0,
                            variants: Vec::new(),
                            size: 4,
                            align: 4,
                            null_ptr_niche: None,
                        }));
                        self.modules[mod_id].types.insert(e.name.clone(), ty_id);
                        if has_derive(&item.attrs, "PartialEq") || has_derive(&item.attrs, "Eq") {
                            self.derived_partial_eq.insert(ty_id);
                        }
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Enum(e.clone()),
                                resolved_target: Some(ty_id),
                            });
                        }
                        self.pending_enums.push(PendingEnum {
                            mod_id,
                            ty_id,
                            decl: e.clone(),
                            repr,
                        });
                    }
                }
                ItemKind::TypeAlias { name, generics, ty } => {
                    if !generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        self.generic_types.push(GenericTypeTemplate {
                            mod_id,
                            name: name.clone(),
                            generics: generics.clone(),
                            repr: Repr::default(),
                            kind: GenericTypeKind::Alias(ty.clone()),
                        });
                        self.modules[mod_id].generic_types.insert(name.clone(), gid);
                    } else {
                        self.pending_aliases.push(PendingTypeAlias {
                            mod_id,
                            name: name.clone(),
                            ty: ty.clone(),
                            span: item.span,
                        });
                    }
                }
                ItemKind::Const(c) => {
                    // Anonymous `const _: () = { <items> };` blocks (used heavily by
                    // `bitflags!` and `serde` to scope hidden structs and trait impls)
                    // hoist their block items into a private anonymous child module so
                    // multiple invocations in the same module never collide on names.
                    if c.name == "_"
                        && let ExprKind::Block { block, .. } = &c.init.kind
                    {
                        let mut block_items = Vec::new();
                        for st in &block.stmts {
                            if let StmtKind::Item(it) = &st.kind {
                                block_items.push(it.clone());
                            }
                        }
                        if !block_items.is_empty() {
                            let anon_id = self.modules.len();
                            let crate_root = self.modules[mod_id].crate_root;
                            let prefix = if self.modules[mod_id].path_prefix.is_empty() {
                                format!("__const_anon_{anon_id}")
                            } else {
                                format!(
                                    "{}::__const_anon_{anon_id}",
                                    self.modules[mod_id].path_prefix
                                )
                            };
                            self.modules.push(ModuleScope {
                                path_prefix: prefix,
                                crate_root,
                                parent: Some(mod_id),
                                ..Default::default()
                            });
                            self.collect_module_items(anon_id, file, &block_items);
                            continue;
                        }
                    }
                    if matches!(item.vis, Vis::Private) {
                        self.modules[mod_id].private_consts.insert(c.name.clone());
                    }
                    self.pending_consts.push(PendingConst {
                        mod_id,
                        file,
                        self_ty: None,
                        decl: c.clone(),
                    });
                }
                ItemKind::Static(s) => {
                    let gid = GlobalId(self.globals.len() as u32);
                    let link_name = compute_link_name(
                        &self.modules[mod_id].path_prefix,
                        &s.name,
                        &item.attrs,
                        false,
                    );
                    let is_exported = has_export_attr(&item.attrs);
                    let is_thread_local = has_attr(&item.attrs, "thread_local");
                    self.globals.push(HirGlobal {
                        id: gid,
                        name: s.name.clone(),
                        link_name,
                        ty: TY_UNIT,
                        is_mut: s.is_mut,
                        is_extern: false,
                        is_exported,
                        is_thread_local,
                        init: HirGlobalInit::Zero,
                        file,
                        span: s.span,
                    });
                    self.modules[mod_id]
                        .statics
                        .insert(s.name.clone(), (gid, TY_UNIT));
                    self.pending_statics.push(PendingStatic {
                        mod_id,
                        global_id: gid,
                        decl: s.clone(),
                        is_extern: false,
                    });
                }
                ItemKind::Fn(f) => {
                    if !f.generics.is_empty() {
                        let gid = GenericFnId(self.generic_fns.len() as u32);
                        self.generic_fns.push(GenericFnTemplate {
                            mod_id,
                            file,
                            name: f.name.clone(),
                            decl: f.clone(),
                            attrs: item.attrs.clone(),
                        });
                        self.modules[mod_id].generic_fns.insert(f.name.clone(), gid);
                    } else {
                        let fid = self.reserve_fn(mod_id, file, None, f, &item.attrs);
                        self.modules[mod_id].fns.insert(f.name.clone(), fid);
                        if mod_id == 0 && f.name == "main" {
                            self.entry_fn = Some(fid);
                        }
                        if is_test_attr(&item.attrs) {
                            let tname = if self.modules[mod_id].path_prefix.is_empty() {
                                f.name.clone()
                            } else {
                                format!("{}::{}", self.modules[mod_id].path_prefix, f.name)
                            };
                            self.tests.push(HirTest {
                                name: tname,
                                fn_id: fid,
                                should_panic: has_attr(&item.attrs, "should_panic"),
                                ignored: has_attr(&item.attrs, "ignore"),
                            });
                        }
                    }
                }
                ItemKind::ExternBlock(eb) => {
                    for eitem in &eb.items {
                        match &eitem.kind {
                            ItemKind::Fn(ef) => {
                                let eid = ExternFnId(self.extern_fns.len() as u32);
                                let link_name = attr_str(&eitem.attrs, "link_name")
                                    .unwrap_or_else(|| ef.name.clone());
                                let link_lib = extract_link_lib(&item.attrs)
                                    .or_else(|| extract_link_lib(&eitem.attrs));
                                self.extern_fns.push(ExternFnSig {
                                    id: eid,
                                    name: ef.name.clone(),
                                    link_name,
                                    params: Vec::new(),
                                    ret: TY_UNIT,
                                    is_variadic: ef.is_variadic,
                                    link_lib,
                                });
                                self.modules[mod_id].extern_fns.insert(ef.name.clone(), eid);
                                self.pending_extern_fns.push(PendingExternFn {
                                    mod_id,
                                    id: eid,
                                    decl: ef.clone(),
                                    attrs: eitem.attrs.clone(),
                                    block_attrs: item.attrs.clone(),
                                });
                            }
                            ItemKind::Static(es) => {
                                let gid = GlobalId(self.globals.len() as u32);
                                let link_name = attr_str(&eitem.attrs, "link_name")
                                    .unwrap_or_else(|| es.name.clone());
                                self.globals.push(HirGlobal {
                                    id: gid,
                                    name: es.name.clone(),
                                    link_name,
                                    ty: TY_UNIT,
                                    is_mut: es.is_mut,
                                    is_extern: true,
                                    is_exported: false,
                                    is_thread_local: has_attr(&eitem.attrs, "thread_local"),
                                    init: HirGlobalInit::Zero,
                                    file,
                                    span: es.span,
                                });
                                self.modules[mod_id]
                                    .statics
                                    .insert(es.name.clone(), (gid, TY_UNIT));
                                self.pending_statics.push(PendingStatic {
                                    mod_id,
                                    global_id: gid,
                                    decl: es.clone(),
                                    is_extern: true,
                                });
                            }
                            _ => {}
                        }
                    }
                }
                ItemKind::Trait(tr) => {
                    let tid = TraitId(self.traits.len() as u32);
                    self.traits.push(TraitTemplate {
                        mod_id,
                        file,
                        decl: alloc::rc::Rc::new(tr.clone()),
                    });
                    self.modules[mod_id].traits.insert(tr.name.clone(), tid);
                }
                ItemKind::ExternCrate { name, alias } => {
                    let bind = alias.clone().unwrap_or_else(|| name.clone());
                    let is_priv = matches!(item.vis, Vis::Private);
                    if name == "self" {
                        let root = self.modules[mod_id].crate_root;
                        if is_priv {
                            self.modules[mod_id].private_submodules.insert(bind.clone());
                        }
                        self.modules[mod_id].submodules.insert(bind, root);
                    } else if (name == "core" || name == "alloc" || name == "std")
                        && !self.extern_crates.contains_key(name)
                        && let Some(cm) = self.core_mod_id
                    {
                        if is_priv {
                            self.modules[mod_id].private_submodules.insert(bind.clone());
                        }
                        self.modules[mod_id].submodules.insert(bind, cm);
                    } else if let Some(&em) = self.extern_crates.get(name) {
                        if is_priv {
                            self.modules[mod_id].private_submodules.insert(bind.clone());
                        }
                        self.modules[mod_id].submodules.insert(bind, em);
                    }
                }
                ItemKind::Impl(imp) => {
                    self.pending_impls.push(PendingImpl {
                        mod_id,
                        file,
                        block: imp.clone(),
                    });
                }
                ItemKind::Mod { name, items: sub } => {
                    let prefix = if self.modules[mod_id].path_prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{}::{name}", self.modules[mod_id].path_prefix)
                    };
                    let (child_file, child_items, next_prefix) = match sub {
                        Some(list) => {
                            let path_attr = item.attrs.iter().find_map(|a| {
                                if a.path.len() == 1
                                    && a.path[0] == "path"
                                    && let AttrArgs::EqStr(s) = &a.args
                                {
                                    Some(s.clone())
                                } else {
                                    None
                                }
                            });
                            let mut np = inline_prefix.to_vec();
                            np.push(path_attr.unwrap_or_else(|| name.clone()));
                            (file, list.clone(), np)
                        }
                        None => {
                            let path_attr = item.attrs.iter().find_map(|a| {
                                if a.path.len() == 1
                                    && a.path[0] == "path"
                                    && let AttrArgs::EqStr(s) = &a.args
                                {
                                    Some(s.clone())
                                } else {
                                    None
                                }
                            });
                            let key = if inline_prefix.is_empty() {
                                name.clone()
                            } else {
                                format!("{}::{name}", inline_prefix.join("::"))
                            };
                            let found_cfid = path_attr
                                .as_deref()
                                .and_then(|ep| {
                                    self.config
                                        .child_files
                                        .get(&(file, format!("{key}#path={ep}")))
                                        .or_else(|| {
                                            self.config
                                                .child_files
                                                .get(&(file, format!("{name}#path={ep}")))
                                        })
                                })
                                .or_else(|| self.config.child_files.get(&(file, key)))
                                .or_else(|| self.config.child_files.get(&(file, name.clone())))
                                .copied();
                            if let Some(cfid) = found_cfid {
                                (
                                    cfid,
                                    self.files[cfid.0 as usize].ast.items.clone(),
                                    Vec::new(),
                                )
                            } else {
                                self.errors.push(RustError::new(
                                    Phase::Sema,
                                    item.span,
                                    format!("external module `{name}` not found"),
                                ));
                                continue;
                            }
                        }
                    };
                    let sub_id = self.modules.len();
                    let crate_root = self.modules[mod_id].crate_root;
                    self.modules.push(ModuleScope {
                        path_prefix: prefix,
                        crate_root,
                        parent: Some(mod_id),
                        ..Default::default()
                    });
                    if matches!(item.vis, Vis::Private) {
                        self.modules[mod_id].private_submodules.insert(name.clone());
                    }
                    self.modules[mod_id].submodules.insert(name.clone(), sub_id);
                    self.collect_module_items_with_prefix(
                        sub_id,
                        child_file,
                        &child_items,
                        &next_prefix,
                    );
                }
                ItemKind::Use(tree) => {
                    self.pending_uses.push(PendingUse {
                        mod_id,
                        tree: tree.clone(),
                    });
                }
                ItemKind::MacroDef(_) => {}
            }
        }
    }

    fn reserve_fn(
        &mut self,
        mod_id: usize,
        file: FileId,
        self_ty: Option<TypeId>,
        f: &FnDecl,
        attrs: &[Attr],
    ) -> FnId {
        let fid = FnId(self.fn_sigs.len() as u32);
        let is_c_abi = f.abi.as_deref().is_some_and(|a| a == "C" || a == "system");
        let is_exported = has_export_attr(attrs);
        let prefix = if let Some(st) = self_ty {
            let tn = self.types.type_name(st);
            if self.modules[mod_id].path_prefix.is_empty() {
                tn
            } else {
                format!("{}::{tn}", self.modules[mod_id].path_prefix)
            }
        } else {
            self.modules[mod_id].path_prefix.clone()
        };
        let is_root_main = mod_id == 0 && self_ty.is_none() && f.name == "main";
        let link_name = if is_exported {
            compute_link_name(&prefix, &f.name, attrs, false)
        } else if is_root_main {
            String::from("__rs_user_main")
        } else {
            compute_link_name(&prefix, &f.name, attrs, true)
        };
        let (is_inline, is_always_inline, is_noinline) = parse_inline_attrs(attrs);
        let is_cold = has_attr(attrs, "cold");

        self.fn_sigs.push(FnSig {
            name: f.name.clone(),
            link_name,
            is_exported,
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
        if f.is_const {
            self.const_fns
                .insert(fid, (mod_id, self_ty, alloc::rc::Rc::new(f.clone())));
        }
        self.pending_fns.push(PendingFn {
            mod_id,
            file,
            self_ty,
            fn_id: fid,
            decl: f.clone(),
            subst: None,
        });
        fid
    }

    pub(super) fn register_local_fn(
        &mut self,
        mod_id: usize,
        file: FileId,
        self_ty: Option<TypeId>,
        f: &FnDecl,
        attrs: &[Attr],
    ) -> Result<FnId, RustError> {
        let fid = FnId(self.fn_sigs.len() as u32);
        let is_c_abi = f.abi.as_deref().is_some_and(|a| a == "C" || a == "system");
        let is_exported = has_export_attr(attrs);
        let prefix = if let Some(st) = self_ty {
            let tn = self.types.type_name(st);
            if self.modules[mod_id].path_prefix.is_empty() {
                tn
            } else {
                format!("{}::{tn}", self.modules[mod_id].path_prefix)
            }
        } else {
            self.modules[mod_id].path_prefix.clone()
        };
        let raw_link = compute_link_name(&prefix, &f.name, attrs, !is_exported);
        let link_name = if is_exported {
            raw_link
        } else {
            format!("{raw_link}__l{}", fid.0)
        };
        let (is_inline, is_always_inline, is_noinline) = parse_inline_attrs(attrs);
        let is_cold = has_attr(attrs, "cold");

        let mut param_tys = Vec::new();
        let mut self_param = None;
        for p in &f.params {
            match p {
                FnParam::SelfParam {
                    is_ref,
                    is_mut,
                    span,
                } => {
                    let Some(st) = self_ty else {
                        return Err(RustError::new(
                            Phase::Sema,
                            *span,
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
                FnParam::Typed { ty, .. } => {
                    param_tys.push(self.resolve_type(ty, mod_id, self_ty)?);
                }
            }
        }
        let (ret_ty, is_rpit) = match &f.ret {
            Some(rt) if type_expr_has_impl_trait(rt) => (TY_UNIT, true),
            Some(rt) => (self.resolve_type(rt, mod_id, self_ty)?, false),
            None => (TY_UNIT, false),
        };

        self.fn_sigs.push(FnSig {
            name: f.name.clone(),
            link_name,
            is_exported,
            is_c_abi,
            is_inline,
            is_always_inline,
            is_noinline,
            is_cold,
            self_param,
            params: param_tys,
            ret: ret_ty,
            rpit_sig: None,
            is_rpit,
            needs_rpit_body: is_rpit,
        });
        if f.is_const {
            self.const_fns
                .insert(fid, (mod_id, self_ty, alloc::rc::Rc::new(f.clone())));
        }
        let pf = PendingFn {
            mod_id,
            file,
            self_ty,
            fn_id: fid,
            decl: f.clone(),
            subst: None,
        };
        if is_rpit {
            self.pending_rpit_fns.insert(fid, pf);
        } else {
            self.mono_worklist.push_back(pf);
        }
        Ok(fid)
    }

    fn is_descendant_mod(&self, mut child: usize, ancestor: usize) -> bool {
        loop {
            if child == ancestor {
                return true;
            }
            match self.modules[child].parent {
                Some(p) => child = p,
                None => return false,
            }
        }
    }

    pub(super) fn module_symbol_count(&self) -> usize {
        self.modules
            .iter()
            .map(|m| {
                m.types.len()
                    + m.fns.len()
                    + m.extern_fns.len()
                    + m.consts.len()
                    + m.statics.len()
                    + m.enum_variants.len()
                    + m.generic_types.len()
                    + m.generic_fns.len()
                    + m.generic_enum_variants.len()
                    + m.submodules.len()
                    + m.traits.len()
            })
            .sum()
    }

    pub(super) fn resolve_uses(&mut self) {
        let uses = self.pending_uses.clone();
        for _ in 0..16 {
            let before = self.module_symbol_count();
            for u in &uses {
                self.apply_use_tree(u.mod_id, &[], &u.tree);
            }
            if self.module_symbol_count() == before {
                break;
            }
        }
    }

    pub(super) fn apply_use_tree(&mut self, mod_id: usize, prefix: &[String], tree: &UseTree) {
        match tree {
            UseTree::Path { prefix: seg, rest } => {
                let mut next = prefix.to_vec();
                next.push(seg.clone());
                self.apply_use_tree(mod_id, &next, rest);
            }
            UseTree::Group(list) => {
                for sub in list {
                    self.apply_use_tree(mod_id, prefix, sub);
                }
            }
            UseTree::Glob => {
                // `use Enum::*;` (concrete or generic) or `use mod_path::*;`
                if let Some(ty) = self.resolve_type_path(prefix, mod_id, None)
                    && let TypeKind::Enum(e) = self.types.get(ty).clone()
                {
                    for (vi, v) in e.variants.iter().enumerate() {
                        self.modules[mod_id]
                            .enum_variants
                            .insert(v.name.clone(), (ty, vi));
                    }
                    return;
                }
                if let Some(gid) = self.resolve_generic_type_path(prefix, mod_id)
                    && let GenericTypeKind::Enum(ed) =
                        self.generic_types[gid.0 as usize].kind.clone()
                {
                    for (vi, v) in ed.variants.iter().enumerate() {
                        self.modules[mod_id]
                            .generic_enum_variants
                            .insert(v.name.clone(), (gid, vi));
                    }
                    return;
                }
                let glob_target =
                    if prefix.is_empty() || (prefix.len() == 1 && prefix[0].is_empty()) {
                        let crate_seg = [String::from("crate")];
                        self.resolve_module_path(&crate_seg, mod_id)
                    } else {
                        self.resolve_module_path(prefix, mod_id)
                    };
                if let Some(target_mod) = glob_target {
                    let can_see_priv = self.is_descendant_mod(mod_id, target_mod);
                    let src = self.modules[target_mod].clone();
                    let dst = &mut self.modules[mod_id];
                    for (k, v) in src.types {
                        dst.types.entry(k).or_insert(v);
                    }
                    for (k, v) in src.fns {
                        dst.fns.entry(k).or_insert(v);
                    }
                    for (k, v) in src.extern_fns {
                        dst.extern_fns.entry(k).or_insert(v);
                    }
                    for (k, v) in src.consts {
                        if !can_see_priv && src.private_consts.contains(&k) {
                            continue;
                        }
                        dst.consts.entry(k).or_insert(v);
                    }
                    for (k, v) in src.statics {
                        dst.statics.entry(k).or_insert(v);
                    }
                    for (k, v) in src.enum_variants {
                        dst.enum_variants.entry(k).or_insert(v);
                    }
                    for (k, v) in src.generic_types {
                        dst.generic_types.entry(k).or_insert(v);
                    }
                    for (k, v) in src.generic_fns {
                        dst.generic_fns.entry(k).or_insert(v);
                    }
                    for (k, v) in src.generic_enum_variants {
                        dst.generic_enum_variants.entry(k).or_insert(v);
                    }
                    for (k, v) in src.submodules {
                        if !can_see_priv && src.private_submodules.contains(&k) {
                            continue;
                        }
                        dst.submodules.entry(k).or_insert(v);
                    }
                    for (k, v) in src.traits {
                        dst.traits.entry(k).or_insert(v);
                    }
                }
            }
            UseTree::Name { name, alias } => {
                let bind_name = match alias {
                    Some(a) => a.clone(),
                    None if name == "self" => {
                        prefix.last().cloned().unwrap_or_else(|| name.clone())
                    }
                    None => name.clone(),
                };
                if bind_name == "_" {
                    return;
                }
                let mut full = prefix.to_vec();
                if name != "self" {
                    full.push(name.clone());
                }
                if let Some(ty) = self.resolve_type_path(&full, mod_id, None) {
                    self.modules[mod_id].types.insert(bind_name.clone(), ty);
                }
                if let Some(gid) = self.resolve_generic_type_path(&full, mod_id) {
                    self.modules[mod_id]
                        .generic_types
                        .insert(bind_name.clone(), gid);
                }
                if let Some(tid) = self.resolve_trait_path(&full, mod_id) {
                    self.modules[mod_id].traits.insert(bind_name.clone(), tid);
                }
                if let Some(fid) = self.resolve_fn_path(&full, mod_id, None) {
                    self.modules[mod_id].fns.insert(bind_name.clone(), fid);
                }
                if let Some(gfid) = self.resolve_generic_fn_path(&full, mod_id) {
                    self.modules[mod_id]
                        .generic_fns
                        .insert(bind_name.clone(), gfid);
                }
                if let Some(eid) = self.resolve_extern_fn_path(&full, mod_id) {
                    self.modules[mod_id]
                        .extern_fns
                        .insert(bind_name.clone(), eid);
                }
                if let Some(cv) = self.resolve_const_path(&full, mod_id, None) {
                    self.modules[mod_id].consts.insert(bind_name.clone(), cv);
                }
                if let Some(st) = self.resolve_static_path(&full, mod_id) {
                    self.modules[mod_id].statics.insert(bind_name.clone(), st);
                }
                if let Some(ev) = self.resolve_enum_variant_path(&full, mod_id, None) {
                    self.modules[mod_id]
                        .enum_variants
                        .insert(bind_name.clone(), ev);
                }
                if let Some(gev) = self.resolve_generic_enum_variant_path(&full, mod_id) {
                    self.modules[mod_id]
                        .generic_enum_variants
                        .insert(bind_name.clone(), gev);
                }
                if let Some(sub_m) = self.resolve_module_path(&full, mod_id) {
                    self.modules[mod_id].submodules.insert(bind_name, sub_m);
                }
            }
        }
    }

    pub(super) fn resolve_type_aliases(&mut self) {
        let mut remaining = core::mem::take(&mut self.pending_aliases);
        for _ in 0..16 {
            if remaining.is_empty() {
                break;
            }
            let mut next = Vec::new();
            let mut progress = false;
            for pa in remaining {
                match self.resolve_type(&pa.ty, pa.mod_id, None) {
                    Ok(tid) => {
                        self.modules[pa.mod_id].types.insert(pa.name, tid);
                        progress = true;
                    }
                    Err(_) => next.push(pa),
                }
            }
            remaining = next;
            if progress {
                self.resolve_uses();
            } else {
                break;
            }
        }
        self.resolve_uses();
        for pa in remaining {
            if let Err(e) = self.resolve_type(&pa.ty, pa.mod_id, None) {
                self.errors.push(e);
            } else {
                let _ = pa.span;
            }
        }
    }

    pub(super) fn resolve_type_layouts(&mut self) {
        // Compute struct/union/enum fields and layouts. Run multiple passes so
        // nested by-value aggregates settle even when declared out of order.
        let structs = core::mem::take(&mut self.pending_structs);
        let unions = core::mem::take(&mut self.pending_unions);
        let enums = core::mem::take(&mut self.pending_enums);

        // First populate field types (so pointers and references resolve immediately),
        // then recompute offsets/sizes until fixed point.
        let mut struct_field_lists: Vec<(TypeId, Repr, FieldList)> = Vec::new();
        for ps in &structs {
            let mut flist = Vec::new();
            match &ps.decl.kind {
                StructKind::Unit => {}
                StructKind::Tuple(tfs) => {
                    for (i, tf) in tfs.iter().enumerate() {
                        match self.resolve_type(&tf.ty, ps.mod_id, Some(ps.ty_id)) {
                            Ok(ft) => flist.push((format!("{i}"), ft)),
                            Err(e) => self.errors.push(e),
                        }
                    }
                }
                StructKind::Named(nfs) => {
                    for nf in nfs {
                        match self.resolve_type(&nf.ty, ps.mod_id, Some(ps.ty_id)) {
                            Ok(ft) => flist.push((nf.name.clone(), ft)),
                            Err(e) => self.errors.push(e),
                        }
                    }
                }
            }
            struct_field_lists.push((ps.ty_id, ps.repr, flist));
        }

        let mut union_field_lists: Vec<(TypeId, Repr, FieldList)> = Vec::new();
        for pu in &unions {
            let mut flist = Vec::new();
            for nf in &pu.decl.fields {
                match self.resolve_type(&nf.ty, pu.mod_id, Some(pu.ty_id)) {
                    Ok(ft) => flist.push((nf.name.clone(), ft)),
                    Err(e) => self.errors.push(e),
                }
            }
            union_field_lists.push((pu.ty_id, pu.repr, flist));
        }

        let mut enum_variant_lists: Vec<(TypeId, Repr, Vec<VariantSpec>)> = Vec::new();
        for pe in &enums {
            let mut vlist = Vec::new();
            let mut next_disc: i128 = 0;
            let disc_ty = pe
                .repr
                .int_tag
                .map(|k| self.types.int_type(k))
                .unwrap_or(TY_ISIZE);
            for v in &pe.decl.variants {
                let disc = if let Some(dexpr) = &v.discriminant {
                    match self.eval_const_expr(dexpr, Some(disc_ty), pe.mod_id, Some(pe.ty_id)) {
                        Ok((cv, _)) => cv.as_i128().unwrap_or(next_disc),
                        Err(e) => {
                            self.errors.push(e);
                            next_disc
                        }
                    }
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
                            match self.resolve_type(&tf.ty, pe.mod_id, Some(pe.ty_id)) {
                                Ok(ft) => vfields.push((format!("{i}"), ft)),
                                Err(e) => self.errors.push(e),
                            }
                        }
                    }
                    StructKind::Named(nfs) => {
                        for nf in nfs {
                            match self.resolve_type(&nf.ty, pe.mod_id, Some(pe.ty_id)) {
                                Ok(ft) => vfields.push((nf.name.clone(), ft)),
                                Err(e) => self.errors.push(e),
                            }
                        }
                    }
                }
                vlist.push((v.name.clone(), disc, is_tuple, vfields));
            }
            // Populate preliminary variant discriminants immediately so subsequent enums
            // can reference earlier enum variants (e.g. `enum Y { A = X::A as isize }`).
            if let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id) {
                et.variants = vlist
                    .iter()
                    .map(|(vname, disc, is_tuple, _)| EnumVariantInfo {
                        name: vname.clone(),
                        discriminant: *disc,
                        is_tuple: *is_tuple,
                        fields: Vec::new(),
                        payload_size: 0,
                        payload_align: 1,
                    })
                    .collect();
            }
            enum_variant_lists.push((pe.ty_id, pe.repr, vlist));
        }

        // Fixed-point layout computation across structs, unions, and enums.
        for _ in 0..12 {
            let mut changed = false;
            for (tid, repr, flist) in &struct_field_lists {
                let (fields, size, align) = self.types.layout_fields(flist, *repr);
                if let TypeKind::Struct(st) = self.types.get_mut(*tid) {
                    if st.size != size || st.align != align || st.fields.len() != fields.len() {
                        changed = true;
                    }
                    st.fields = fields;
                    st.size = size;
                    st.align = align;
                }
            }
            for (tid, repr, flist) in &union_field_lists {
                let (fields, size, align) = self.types.layout_union(flist, *repr);
                if let TypeKind::Union(ut) = self.types.get_mut(*tid) {
                    if ut.size != size || ut.align != align || ut.fields.len() != fields.len() {
                        changed = true;
                    }
                    ut.fields = fields;
                    ut.size = size;
                    ut.align = align;
                }
            }
            for (tid, repr, vlist) in &enum_variant_lists {
                let lay = self.layout_enum(*repr, vlist);
                if let TypeKind::Enum(et) = self.types.get_mut(*tid) {
                    if et.size != lay.size
                        || et.align != lay.align
                        || et.variants.len() != lay.variants.len()
                        || et.payload_offset != lay.payload_offset
                        || et.null_ptr_niche != lay.null_ptr_niche
                    {
                        changed = true;
                    }
                    et.tag_ty = lay.tag_ty;
                    et.has_payload = lay.has_payload;
                    et.payload_offset = lay.payload_offset;
                    et.variants = lay.variants;
                    et.size = lay.size;
                    et.align = lay.align;
                    et.null_ptr_niche = lay.null_ptr_niche;
                }
            }
            if self.types.recompute_all_aggregate_layouts() {
                changed = true;
            }
            if !changed {
                break;
            }
        }
    }

    pub(super) fn register_trait_impls(&mut self) {
        let mut remaining = Vec::new();
        let impls = core::mem::take(&mut self.pending_impls);
        for imp in impls {
            if let Some((ref tpath, _)) = imp.block.trait_path {
                let trait_id = self.resolve_trait_path(tpath, imp.mod_id);
                self.trait_impls.push(TraitImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    trait_id,
                    resolved_target: None,
                    block: alloc::rc::Rc::new(imp.block),
                });
            } else {
                remaining.push(imp);
            }
        }
        self.pending_impls = remaining;
    }

    pub(super) fn resolve_impl_headers(&mut self) {
        let impls = core::mem::take(&mut self.pending_impls);
        for imp in impls {
            if let Some((ref tpath, _)) = imp.block.trait_path {
                let trait_id = self.resolve_trait_path(tpath, imp.mod_id);
                self.trait_impls.push(TraitImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    trait_id,
                    resolved_target: None,
                    block: alloc::rc::Rc::new(imp.block),
                });
                continue;
            }
            if !imp.block.generics.is_empty() {
                self.generic_impls.push(GenericImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    block: alloc::rc::Rc::new(imp.block),
                });
                continue;
            }
            let target_ty = match self.resolve_type(&imp.block.target, imp.mod_id, None) {
                Ok(t) => t,
                Err(e) => {
                    self.errors.push(e);
                    continue;
                }
            };
            let mut generic_items = Vec::new();
            for item in &imp.block.items {
                match &item.kind {
                    ItemKind::Fn(f) if !f.generics.is_empty() => {
                        generic_items.push(item.clone());
                    }
                    ItemKind::Fn(f) => {
                        let fid =
                            self.reserve_fn(imp.mod_id, imp.file, Some(target_ty), f, &item.attrs);
                        self.inherent_methods
                            .insert((target_ty, f.name.clone()), fid);
                    }
                    ItemKind::Const(c) => {
                        self.pending_consts.push(PendingConst {
                            mod_id: imp.mod_id,
                            file: imp.file,
                            self_ty: Some(target_ty),
                            decl: c.clone(),
                        });
                    }
                    _ => {}
                }
            }
            if !generic_items.is_empty() {
                self.generic_impls.push(GenericImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    block: alloc::rc::Rc::new(ImplBlock {
                        generics: Vec::new(),
                        trait_path: None,
                        target: imp.block.target,
                        items: generic_items,
                        span: imp.block.span,
                    }),
                });
            }
        }
    }

    pub(super) fn resolve_fn_sigs(&mut self) {
        let fns: Vec<(usize, Option<TypeId>, FnId, FnDecl)> = self
            .pending_fns
            .iter()
            .map(|p| (p.mod_id, p.self_ty, p.fn_id, p.decl.clone()))
            .collect();
        let mut rpit_ids: Vec<FnId> = Vec::new();
        for (mod_id, self_ty, fid, decl) in fns {
            let mut param_tys = Vec::new();
            let mut self_param = None;
            for p in &decl.params {
                match p {
                    FnParam::SelfParam {
                        is_ref,
                        is_mut,
                        span,
                    } => {
                        let Some(st) = self_ty else {
                            self.errors.push(RustError::new(
                                Phase::Sema,
                                *span,
                                "`self` parameter is only allowed inside an `impl` block",
                            ));
                            continue;
                        };
                        self_param = Some((*is_ref, *is_mut));
                        let pty = if *is_ref {
                            self.types.intern_ref(*is_mut, st)
                        } else {
                            st
                        };
                        param_tys.push(pty);
                    }
                    FnParam::Typed { ty, .. } => match self.resolve_type(ty, mod_id, self_ty) {
                        Ok(pt) => param_tys.push(pt),
                        Err(e) => self.errors.push(e),
                    },
                }
            }
            let (ret_ty, rpit_sig, is_rpit) = match &decl.ret {
                Some(TypeExpr {
                    kind: TypeExprKind::ImplFn(fb),
                    ..
                }) => {
                    let mut fp_tys = Vec::with_capacity(fb.params.len());
                    for fp in &fb.params {
                        match self.resolve_type(fp, mod_id, self_ty) {
                            Ok(t) => fp_tys.push(t),
                            Err(e) => self.errors.push(e),
                        }
                    }
                    let fr_ty = match &fb.ret {
                        Some(fr) => match self.resolve_type(fr, mod_id, self_ty) {
                            Ok(t) => t,
                            Err(e) => {
                                self.errors.push(e);
                                TY_UNIT
                            }
                        },
                        None => TY_UNIT,
                    };
                    (
                        TY_UNIT,
                        Some(RpitFnSig {
                            params: fp_tys,
                            ret: fr_ty,
                        }),
                        true,
                    )
                }
                Some(rt) if type_expr_has_impl_trait(rt) => (TY_UNIT, None, true),
                Some(rt) => match self.resolve_type(rt, mod_id, self_ty) {
                    Ok(t) => (t, None, false),
                    Err(e) => {
                        self.errors.push(e);
                        (TY_UNIT, None, false)
                    }
                },
                None => (TY_UNIT, None, false),
            };
            let sig = &mut self.fn_sigs[fid.0 as usize];
            sig.self_param = self_param;
            sig.params = param_tys;
            sig.ret = ret_ty;
            sig.rpit_sig = rpit_sig;
            sig.is_rpit = is_rpit;
            sig.needs_rpit_body = is_rpit;
            if is_rpit {
                rpit_ids.push(fid);
            }
        }
        if !rpit_ids.is_empty() {
            let all = core::mem::take(&mut self.pending_fns);
            for pf in all {
                if rpit_ids.contains(&pf.fn_id) {
                    self.pending_rpit_fns.insert(pf.fn_id, pf);
                } else {
                    self.pending_fns.push(pf);
                }
            }
        }

        let ext_fns = core::mem::take(&mut self.pending_extern_fns);
        for ef in ext_fns {
            let mut param_tys = Vec::new();
            for p in &ef.decl.params {
                if let FnParam::Typed { ty, .. } = p {
                    match self.resolve_type(ty, ef.mod_id, None) {
                        Ok(pt) => param_tys.push(pt),
                        Err(e) => self.errors.push(e),
                    }
                }
            }
            let ret_ty = match &ef.decl.ret {
                Some(rt) => match self.resolve_type(rt, ef.mod_id, None) {
                    Ok(t) => t,
                    Err(e) => {
                        self.errors.push(e);
                        TY_UNIT
                    }
                },
                None => TY_UNIT,
            };
            let sig = &mut self.extern_fns[ef.id.0 as usize];
            sig.params = param_tys;
            sig.ret = ret_ty;
            let _ = (ef.attrs, ef.block_attrs);
        }
    }

    pub(super) fn resolve_impl_consts_prelim(&mut self) {
        let mut candidates: Vec<(usize, TypeId, ConstDecl)> = Vec::new();
        let n = self.pending_impls.len();
        for idx in 0..n {
            if self.pending_impls[idx].block.trait_path.is_some()
                || !self.pending_impls[idx].block.generics.is_empty()
            {
                continue;
            }
            let imp_mod = self.pending_impls[idx].mod_id;
            let imp_target = self.pending_impls[idx].block.target.clone();
            let Ok(target_ty) = self.resolve_type(&imp_target, imp_mod, None) else {
                continue;
            };
            for sub in &self.pending_impls[idx].block.items {
                if let ItemKind::Const(c) = &sub.kind {
                    candidates.push((imp_mod, target_ty, c.clone()));
                }
            }
        }
        for _ in 0..4 {
            let mut progress = false;
            let mut next = Vec::new();
            for (mod_id, target_ty, decl) in candidates {
                let Ok(ty) = self.resolve_type(&decl.ty, mod_id, Some(target_ty)) else {
                    next.push((mod_id, target_ty, decl));
                    continue;
                };
                match self.eval_const_expr(&decl.init, Some(ty), mod_id, Some(target_ty)) {
                    Ok((cv, _)) => {
                        self.inherent_consts
                            .insert((target_ty, decl.name), (cv, ty));
                        progress = true;
                    }
                    Err(_) => next.push((mod_id, target_ty, decl)),
                }
            }
            candidates = next;
            if !progress || candidates.is_empty() {
                break;
            }
        }
    }

    pub(super) fn resolve_consts_prelim(&mut self) {
        let mut remaining = core::mem::take(&mut self.pending_consts);
        for _ in 0..4 {
            if remaining.is_empty() {
                break;
            }
            let mut next = Vec::new();
            let mut progress = false;
            for pc in remaining {
                let Ok(ty) = self.resolve_type(&pc.decl.ty, pc.mod_id, pc.self_ty) else {
                    next.push(pc);
                    continue;
                };
                match self.eval_const_expr(&pc.decl.init, Some(ty), pc.mod_id, pc.self_ty) {
                    Ok((cv, _)) => {
                        if let Some(st) = pc.self_ty {
                            self.inherent_consts
                                .insert((st, pc.decl.name.clone()), (cv, ty));
                        } else {
                            self.modules[pc.mod_id]
                                .consts
                                .insert(pc.decl.name.clone(), (cv, ty));
                        }
                        progress = true;
                    }
                    Err(_) => next.push(pc),
                }
            }
            remaining = next;
            if !progress {
                break;
            }
        }
        self.pending_consts = remaining;
    }

    pub(super) fn resolve_consts(&mut self) {
        let mut remaining = core::mem::take(&mut self.pending_consts);
        for _ in 0..8 {
            if remaining.is_empty() {
                break;
            }
            let mut next = Vec::new();
            let mut progress = false;
            for pc in remaining {
                let ty = match self.resolve_type(&pc.decl.ty, pc.mod_id, pc.self_ty) {
                    Ok(t) => t,
                    Err(_) => {
                        next.push(pc);
                        continue;
                    }
                };
                match self.eval_const_expr(&pc.decl.init, Some(ty), pc.mod_id, pc.self_ty) {
                    Ok((cv, _)) => {
                        if let Some(st) = pc.self_ty {
                            self.inherent_consts
                                .insert((st, pc.decl.name.clone()), (cv, ty));
                        } else {
                            self.modules[pc.mod_id]
                                .consts
                                .insert(pc.decl.name.clone(), (cv, ty));
                        }
                        progress = true;
                    }
                    Err(_) => next.push(pc),
                }
            }
            remaining = next;
            if !progress {
                break;
            }
            self.resolve_uses();
        }
        for pc in remaining {
            let fpath = self.files[pc.file.0 as usize].path.clone();
            match self.resolve_type(&pc.decl.ty, pc.mod_id, pc.self_ty) {
                Ok(ty) => {
                    if let Err(e) =
                        self.eval_const_expr(&pc.decl.init, Some(ty), pc.mod_id, pc.self_ty)
                    {
                        self.errors.push(e.with_file(fpath));
                    }
                }
                Err(e) => self.errors.push(e.with_file(fpath)),
            }
        }
    }

    pub(super) fn resolve_statics(&mut self) {
        let statics = core::mem::take(&mut self.pending_statics);
        // Pass 1: resolve and register all static types so mutual/forward `&STATIC` refs resolve.
        let mut resolved: Vec<(PendingStatic, TypeId)> = Vec::with_capacity(statics.len());
        for ps in statics {
            let ty = match self.resolve_type(&ps.decl.ty, ps.mod_id, None) {
                Ok(t) => t,
                Err(e) => {
                    self.errors.push(e);
                    continue;
                }
            };
            self.modules[ps.mod_id]
                .statics
                .insert(ps.decl.name.clone(), (ps.global_id, ty));
            self.globals[ps.global_id.0 as usize].ty = ty;
            if !ps.is_extern {
                resolved.push((ps, ty));
            }
        }
        // Pass 2: evaluate initializers with fixed-point retry for out-of-order static reads.
        let mut remaining = resolved;
        for _ in 0..4 {
            if remaining.is_empty() {
                break;
            }
            let mut next_rem = Vec::new();
            let mut progressed = false;
            for (ps, ty) in remaining {
                let Some(init_expr) = &ps.decl.init else {
                    continue;
                };
                match self.eval_const_expr(init_expr, Some(ty), ps.mod_id, None) {
                    Ok((cv, _)) => {
                        self.static_vals.insert(ps.global_id, cv.clone());
                        let sz = self.types.size_of(ty) as usize;
                        let mut bytes = vec![0u8; sz];
                        let mut relocs = Vec::new();
                        cv.encode(&self.types, ty, 0, &mut bytes, &mut relocs);
                        self.globals[ps.global_id.0 as usize].init =
                            if bytes.iter().all(|&b| b == 0) && relocs.is_empty() {
                                HirGlobalInit::Zero
                            } else {
                                HirGlobalInit::Bytes { bytes, relocs }
                            };
                        progressed = true;
                    }
                    Err(e) => {
                        next_rem.push((ps, ty, e));
                    }
                }
            }
            if !progressed {
                for (_, _, e) in next_rem {
                    self.errors.push(e);
                }
                break;
            }
            remaining = next_rem.into_iter().map(|(ps, ty, _)| (ps, ty)).collect();
        }
    }
}
