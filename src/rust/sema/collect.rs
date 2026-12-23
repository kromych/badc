//! Module item collection, `use` import resolution, and top-level signature,
//! layout, constant, and static declaration passes.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::derive::{DeriveDecl, PendingDerive};
use super::generics::*;
use super::resolve::{
    attr_str, compute_link_name, extract_link_attrs, extract_link_lib_and_kind, has_attr,
    has_derive, has_export_attr, is_test_attr, normalize_extern_link_name, normalize_link_section,
    parse_inline_attrs, parse_repr_attrs, type_expr_has_impl_trait,
};
use super::{
    ExternFnSig, FieldList, FnSig, ModuleScope, PendingConst, PendingEnum, PendingExternFn,
    PendingFn, PendingGlobalAsm, PendingImpl, PendingStatic, PendingStruct, PendingTypeAlias,
    PendingUnion, PendingUse, Sema, VariantSpec,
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
                        self.generic_types
                            .push(alloc::rc::Rc::new(GenericTypeTemplate {
                                mod_id,
                                name: s.name.clone(),
                                generics: s.generics.clone(),
                                repr,
                                kind: GenericTypeKind::Struct(s.as_ref().clone()),
                            }));
                        self.modules[mod_id]
                            .generic_types
                            .insert(s.name.clone(), gid);
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Struct(s.as_ref().clone()),
                                resolved_target: None,
                            });
                        }
                    } else {
                        let ty_id =
                            self.types
                                .push(TypeKind::Struct(alloc::rc::Rc::new(StructType {
                                    name: s.name.clone(),
                                    is_tuple: matches!(s.kind, StructKind::Tuple(_)),
                                    repr,
                                    fields: Vec::new(),
                                    size: 0,
                                    align: 1,
                                })));
                        self.modules[mod_id].types.insert(s.name.clone(), ty_id);
                        if matches!(item.vis, Vis::Private) {
                            self.modules[mod_id].private_types.insert(s.name.clone());
                        } else {
                            self.modules[mod_id].private_types.remove(&s.name);
                        }
                        if has_derive(&item.attrs, "PartialEq") || has_derive(&item.attrs, "Eq") {
                            self.derived_partial_eq.insert(ty_id);
                        }
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Struct(s.as_ref().clone()),
                                resolved_target: Some(ty_id),
                            });
                        }
                        if matches!(s.kind, StructKind::Unit) {
                            self.unit_struct_tys.insert(ty_id);
                        }
                        self.pending_structs.push(PendingStruct {
                            mod_id,
                            ty_id,
                            decl: s.as_ref().clone(),
                            repr,
                        });
                    }
                }
                ItemKind::Union(u) => {
                    let repr = parse_repr_attrs(&item.attrs);
                    if !u.generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        self.generic_types
                            .push(alloc::rc::Rc::new(GenericTypeTemplate {
                                mod_id,
                                name: u.name.clone(),
                                generics: u.generics.clone(),
                                repr,
                                kind: GenericTypeKind::Union(u.as_ref().clone()),
                            }));
                        self.modules[mod_id]
                            .generic_types
                            .insert(u.name.clone(), gid);
                        if has_derive(&item.attrs, "Clone") {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Union(u.as_ref().clone()),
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
                        if matches!(item.vis, Vis::Private) {
                            self.modules[mod_id].private_types.insert(u.name.clone());
                        } else {
                            self.modules[mod_id].private_types.remove(&u.name);
                        }
                        self.pending_unions.push(PendingUnion {
                            mod_id,
                            ty_id,
                            decl: u.as_ref().clone(),
                            repr,
                        });
                        if has_derive(&item.attrs, "Clone") {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Union(u.as_ref().clone()),
                                resolved_target: Some(ty_id),
                            });
                        }
                    }
                }
                ItemKind::Enum(e) => {
                    let repr = parse_repr_attrs(&item.attrs);
                    if !e.generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        self.generic_types
                            .push(alloc::rc::Rc::new(GenericTypeTemplate {
                                mod_id,
                                name: e.name.clone(),
                                generics: e.generics.clone(),
                                repr,
                                kind: GenericTypeKind::Enum(e.as_ref().clone()),
                            }));
                        self.modules[mod_id]
                            .generic_types
                            .insert(e.name.clone(), gid);
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Enum(e.as_ref().clone()),
                                resolved_target: None,
                            });
                        }
                    } else {
                        let ty_id = self.types.push(TypeKind::Enum(alloc::rc::Rc::new(EnumType {
                            name: e.name.clone(),
                            repr,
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
                        self.modules[mod_id].types.insert(e.name.clone(), ty_id);
                        if matches!(item.vis, Vis::Private) {
                            self.modules[mod_id].private_types.insert(e.name.clone());
                        } else {
                            self.modules[mod_id].private_types.remove(&e.name);
                        }
                        if has_derive(&item.attrs, "PartialEq") || has_derive(&item.attrs, "Eq") {
                            self.derived_partial_eq.insert(ty_id);
                        }
                        if !item.attrs.is_empty() {
                            self.pending_derives.push(PendingDerive {
                                mod_id,
                                file,
                                attrs: item.attrs.clone(),
                                decl: DeriveDecl::Enum(e.as_ref().clone()),
                                resolved_target: Some(ty_id),
                            });
                        }
                        self.pending_enums.push(PendingEnum {
                            mod_id,
                            ty_id,
                            decl: e.as_ref().clone(),
                            repr,
                        });
                    }
                }
                ItemKind::TypeAlias(__ta) => {
                    let TypeAliasDecl { name, generics, ty } = __ta.as_ref();
                    // Resolve TAIT (`pub type Foo<T> = Outer<impl Trait>;`) using any same-module
                    // `#[define_opaque(Foo)]` function's concrete return constructor type args.
                    let (eff_ty, is_opaque_tait) = if super::type_expr_has_impl_trait(ty) {
                        fn replace_first_impl_trait(te: &TypeExpr, repl: &TypeExpr) -> TypeExpr {
                            match &te.kind {
                                TypeExprKind::ImplTrait(_) | TypeExprKind::ImplFn(_) => {
                                    repl.clone()
                                }
                                TypeExprKind::Path { segs, args } => TypeExpr {
                                    kind: TypeExprKind::Path {
                                        segs: segs.clone(),
                                        args: args
                                            .iter()
                                            .map(|ga| match ga {
                                                GenericArg::Type(t) => GenericArg::Type(
                                                    replace_first_impl_trait(t, repl),
                                                ),
                                                GenericArg::Const(e) => {
                                                    GenericArg::Const(e.clone())
                                                }
                                            })
                                            .collect(),
                                    },
                                    span: te.span,
                                },
                                TypeExprKind::Ref { mutable, inner } => TypeExpr {
                                    kind: TypeExprKind::Ref {
                                        mutable: *mutable,
                                        inner: alloc::boxed::Box::new(replace_first_impl_trait(
                                            inner, repl,
                                        )),
                                    },
                                    span: te.span,
                                },
                                TypeExprKind::Tuple(es) => TypeExpr {
                                    kind: TypeExprKind::Tuple(
                                        es.iter()
                                            .map(|e| replace_first_impl_trait(e, repl))
                                            .collect(),
                                    ),
                                    span: te.span,
                                },
                                _ => te.clone(),
                            }
                        }
                        fn find_define_opaque_arg(
                            items: &[Item],
                            alias_name: &str,
                            alias_ty: &TypeExpr,
                        ) -> Option<TypeExpr> {
                            let outer_last = match &alias_ty.kind {
                                TypeExprKind::Path { segs, args } if args.len() == 1 => {
                                    segs.last().map(String::as_str)
                                }
                                _ => None,
                            };
                            for it in items {
                                let ItemKind::Fn(f) = &it.kind else {
                                    continue;
                                };
                                let defines = it.attrs.iter().any(|a| {
                                    a.path.last().map(String::as_str) == Some("define_opaque")
                                        && match &a.args {
                                            AttrArgs::List(ms) => ms
                                                .iter()
                                                .any(|m| matches!(m, AttrMeta::Word(w) if w == alias_name)),
                                            AttrArgs::Raw(r) => {
                                                r.split(',').any(|s| s.trim() == alias_name)
                                            }
                                            _ => false,
                                        }
                                });
                                if !defines {
                                    continue;
                                }
                                let Some(body) = &f.body else {
                                    continue;
                                };
                                if let Some(tail) = body.tail.as_deref()
                                    && let ExprKind::StructLit(__sl) = &tail.kind
                                    && let StructLitExpr { path, ty_args, .. } = __sl.as_ref()
                                    && outer_last.is_some()
                                    && path.last().map(String::as_str) == outer_last
                                    && let Some(GenericArg::Type(concrete_te)) = ty_args.first()
                                {
                                    return Some(concrete_te.clone());
                                }
                                for st in &body.stmts {
                                    if let StmtKind::Let(__ls) = &st.kind
                                        && let LetStmt { ty: Some(lte), .. } = __ls.as_ref()
                                        && let TypeExprKind::Path { segs, args } = &lte.kind
                                        && outer_last.is_some()
                                        && segs.last().map(String::as_str) == outer_last
                                        && let Some(GenericArg::Type(concrete_te)) = args.first()
                                    {
                                        return Some(concrete_te.clone());
                                    }
                                }
                            }
                            None
                        }
                        if let Some(repl) = find_define_opaque_arg(items, name, ty) {
                            (replace_first_impl_trait(ty, &repl), true)
                        } else {
                            (ty.clone(), false)
                        }
                    } else {
                        (ty.clone(), false)
                    };
                    if !generics.is_empty() {
                        let gid = GenericTypeId(self.generic_types.len() as u32);
                        let kind = if is_opaque_tait {
                            GenericTypeKind::OpaqueAlias(eff_ty)
                        } else {
                            GenericTypeKind::Alias(eff_ty)
                        };
                        self.generic_types
                            .push(alloc::rc::Rc::new(GenericTypeTemplate {
                                mod_id,
                                name: name.clone(),
                                generics: generics.clone(),
                                repr: Repr::default(),
                                kind,
                            }));
                        self.modules[mod_id].generic_types.insert(name.clone(), gid);
                        if matches!(item.vis, Vis::Private) {
                            self.modules[mod_id]
                                .private_generic_types
                                .insert(name.clone());
                        }
                    } else {
                        self.pending_aliases.push(PendingTypeAlias {
                            mod_id,
                            name: name.clone(),
                            ty: eff_ty,
                            is_priv: matches!(item.vis, Vis::Private),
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
                                block_items.push(it.as_ref().clone());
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
                                is_transparent_scope: true,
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
                        decl: c.as_ref().clone(),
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
                    let is_used = has_attr(&item.attrs, "used");
                    let link_section =
                        attr_str(&item.attrs, "link_section").map(normalize_link_section);
                    self.globals.push(HirGlobal {
                        id: gid,
                        name: s.name.clone(),
                        link_name,
                        ty: TY_UNIT,
                        is_mut: s.is_mut,
                        is_extern: false,
                        is_exported,
                        is_thread_local,
                        is_used,
                        link_section,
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
                        decl: s.as_ref().clone(),
                        is_extern: false,
                    });
                    if has_attr(&item.attrs, "global_allocator") {
                        self.global_allocator_static = Some(gid);
                    }
                }
                ItemKind::Fn(f) => {
                    if !f.generics.is_empty() {
                        let gid = GenericFnId(self.generic_fns.len() as u32);
                        self.generic_fns.push(GenericFnTemplate {
                            mod_id,
                            file,
                            name: f.name.clone(),
                            decl: f.as_ref().clone(),
                            attrs: item.attrs.clone(),
                        });
                        self.modules[mod_id].generic_fns.insert(f.name.clone(), gid);
                    } else {
                        let fid = self.reserve_fn(mod_id, file, None, f, &item.attrs);
                        self.modules[mod_id].fns.insert(f.name.clone(), fid);
                        if mod_id == 0 && f.name == "main" {
                            self.entry_fn = Some(fid);
                        }
                        if has_attr(&item.attrs, "panic_handler") {
                            self.panic_handler = Some(fid);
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
                    for pair in extract_link_attrs(&item.attrs) {
                        if !self.native_links.contains(&pair) {
                            self.native_links.push(pair);
                        }
                    }
                    for eitem in &eb.items {
                        for pair in extract_link_attrs(&eitem.attrs) {
                            if !self.native_links.contains(&pair) {
                                self.native_links.push(pair);
                            }
                        }
                        match &eitem.kind {
                            ItemKind::Fn(ef) => {
                                let eid = ExternFnId(self.extern_fns.len() as u32);
                                let link_name = attr_str(&eitem.attrs, "link_name")
                                    .map(normalize_extern_link_name)
                                    .unwrap_or_else(|| ef.name.clone());
                                let (link_lib, link_kind) =
                                    match extract_link_lib_and_kind(&item.attrs)
                                        .or_else(|| extract_link_lib_and_kind(&eitem.attrs))
                                    {
                                        Some((n, k)) => (Some(n), k),
                                        None => (None, None),
                                    };
                                self.extern_fns.push(ExternFnSig {
                                    id: eid,
                                    name: ef.name.clone(),
                                    link_name,
                                    params: Vec::new(),
                                    ret: TY_UNIT,
                                    is_variadic: ef.is_variadic,
                                    link_lib,
                                    link_kind,
                                });
                                self.modules[mod_id].extern_fns.insert(ef.name.clone(), eid);
                                self.pending_extern_fns.push(PendingExternFn {
                                    mod_id,
                                    id: eid,
                                    decl: ef.as_ref().clone(),
                                    attrs: eitem.attrs.clone(),
                                    block_attrs: item.attrs.clone(),
                                });
                            }
                            ItemKind::Static(es) => {
                                let gid = GlobalId(self.globals.len() as u32);
                                let link_name = attr_str(&eitem.attrs, "link_name")
                                    .map(normalize_extern_link_name)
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
                                    is_used: false,
                                    link_section: None,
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
                                    decl: es.as_ref().clone(),
                                    is_extern: true,
                                });
                            }
                            ItemKind::Struct(s) => {
                                let ty_id = self.types.push(TypeKind::Struct(alloc::rc::Rc::new(
                                    StructType {
                                        name: s.name.clone(),
                                        is_tuple: false,
                                        repr: Repr::default(),
                                        fields: Vec::new(),
                                        size: 0,
                                        align: 1,
                                    },
                                )));
                                self.modules[mod_id].types.insert(s.name.clone(), ty_id);
                                if matches!(eitem.vis, Vis::Private) {
                                    self.modules[mod_id].private_types.insert(s.name.clone());
                                } else {
                                    self.modules[mod_id].private_types.remove(&s.name);
                                }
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
                        decl: alloc::rc::Rc::new(tr.as_ref().clone()),
                    });
                    self.modules[mod_id].traits.insert(tr.name.clone(), tid);
                }
                ItemKind::ExternCrate(__ec) => {
                    let ExternCrateDecl { name, alias } = __ec.as_ref();
                    let bind = alias.clone().unwrap_or_else(|| name.clone());
                    let is_priv = matches!(item.vis, Vis::Private);
                    if name == "self" {
                        let root = self.modules[mod_id].crate_root;
                        if is_priv {
                            self.modules[mod_id].private_submodules.insert(bind.clone());
                        }
                        self.modules[mod_id].submodules.insert(bind, root);
                    } else if (name == "core" || name == "alloc" || name == "std")
                        && self.resolve_extern_crate(mod_id, name).is_none()
                        && let Some(cm) = self.core_mod_id
                    {
                        if is_priv {
                            self.modules[mod_id].private_submodules.insert(bind.clone());
                        }
                        self.modules[mod_id].submodules.insert(bind, cm);
                    } else if let Some(em) = self.resolve_extern_crate(mod_id, name) {
                        if is_priv {
                            self.modules[mod_id].private_submodules.insert(bind.clone());
                        }
                        if mod_id == self.modules[mod_id].crate_root {
                            self.crate_root_deps
                                .entry(mod_id)
                                .or_default()
                                .insert(bind.clone(), em);
                        }
                        self.modules[mod_id].submodules.insert(bind, em);
                    }
                }
                ItemKind::Impl(imp) => {
                    self.pending_impls.push(PendingImpl {
                        mod_id,
                        file,
                        block: imp.as_ref().clone(),
                    });
                }
                ItemKind::Mod(__md) => {
                    let ModDecl { name, items: sub } = __md.as_ref();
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
                                let idx = cfid.0 as usize;
                                let items =
                                    if self.child_fid_uses.get(idx).copied().unwrap_or(2) <= 1 {
                                        core::mem::take(&mut self.files[idx].ast.items)
                                    } else {
                                        self.files[idx].ast.items.clone()
                                    };
                                (cfid, items, Vec::new())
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
                        tree: tree.as_ref().clone(),
                        is_pub: !matches!(item.vis, Vis::Private),
                    });
                }
                ItemKind::MacroDef(_) => {}
                ItemKind::GlobalAsm(__ga) => {
                    let GlobalAsmDecl {
                        templates,
                        operands,
                        options,
                    } = __ga.as_ref();
                    self.pending_global_asms.push(PendingGlobalAsm {
                        mod_id,
                        file,
                        templates: templates.clone(),
                        operands: operands.clone(),
                        options: options.clone(),
                        span: item.span,
                    });
                }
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
        let is_c_abi = f
            .abi
            .as_deref()
            .is_some_and(|a| matches!(a, "C" | "C-unwind" | "system" | "system-unwind"));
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
        if has_attr(attrs, "track_caller") {
            self.track_caller_fns.insert(fid);
        }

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
            origin_file: super::extract_origin_file_attr(attrs),
            self_ty,
            impl_trait_id: None,
            fn_id: fid,
            decl: f.clone(),
            subst: None,
            enclosing_generics: Vec::new(),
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
        let is_c_abi = f
            .abi
            .as_deref()
            .is_some_and(|a| matches!(a, "C" | "C-unwind" | "system" | "system-unwind"));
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
        if has_attr(attrs, "track_caller") {
            self.track_caller_fns.insert(fid);
        }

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
            origin_file: super::extract_origin_file_attr(attrs),
            self_ty,
            impl_trait_id: None,
            fn_id: fid,
            decl: f.clone(),
            subst: None,
            enclosing_generics: Vec::new(),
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

    pub(super) fn resolve_uses(&mut self) {
        let uses = core::mem::take(&mut self.pending_uses);
        let mut prefix = Vec::with_capacity(8);
        for _ in 0..16 {
            let mut changed = false;
            for u in &uses {
                prefix.clear();
                self.apply_use_tree_inner(
                    u.mod_id,
                    &mut prefix,
                    &u.tree,
                    u.is_pub,
                    false,
                    &mut changed,
                );
            }
            if !changed {
                break;
            }
        }
        self.pending_uses = uses;
    }

    pub(super) fn apply_use_tree(&mut self, mod_id: usize, prefix: &[String], tree: &UseTree) {
        let mut buf = prefix.to_vec();
        let mut changed = false;
        self.apply_use_tree_inner(mod_id, &mut buf, tree, false, true, &mut changed);
        self.invalidate_mod_in_scope_traits(mod_id);
    }

    fn apply_use_tree_inner(
        &mut self,
        mod_id: usize,
        prefix: &mut Vec<String>,
        tree: &UseTree,
        is_pub: bool,
        overwrite_glob: bool,
        changed: &mut bool,
    ) {
        match tree {
            UseTree::Path { prefix: seg, rest } => {
                prefix.push(seg.clone());
                self.apply_use_tree_inner(mod_id, prefix, rest, is_pub, overwrite_glob, changed);
                prefix.pop();
            }
            UseTree::Group(list) => {
                for sub in list {
                    self.apply_use_tree_inner(mod_id, prefix, sub, is_pub, overwrite_glob, changed);
                }
            }
            UseTree::Glob => {
                // `use Enum::*;` (concrete or generic) or `use mod_path::*;`
                if let Some(ty) = self.resolve_type_path(prefix, mod_id, None)
                    && let TypeKind::Enum(e) = self.types.get(ty).clone()
                {
                    let evs = &mut self.modules[mod_id].enum_variants;
                    for (vi, v) in e.variants.iter().enumerate() {
                        if overwrite_glob {
                            if evs.get(&v.name) != Some(&(ty, vi)) {
                                evs.insert(v.name.clone(), (ty, vi));
                                *changed = true;
                            }
                        } else if !evs.contains_key(&v.name) {
                            evs.insert(v.name.clone(), (ty, vi));
                            *changed = true;
                        }
                    }
                    return;
                }
                if let Some(gid) = self.resolve_generic_type_path(prefix, mod_id)
                    && let GenericTypeKind::Enum(ed) =
                        self.generic_types[gid.0 as usize].kind.clone()
                {
                    let gevs = &mut self.modules[mod_id].generic_enum_variants;
                    for (vi, v) in ed.variants.iter().enumerate() {
                        if overwrite_glob {
                            if gevs.get(&v.name) != Some(&(gid, vi)) {
                                gevs.insert(v.name.clone(), (gid, vi));
                                *changed = true;
                            }
                        } else if !gevs.contains_key(&v.name) {
                            gevs.insert(v.name.clone(), (gid, vi));
                            *changed = true;
                        }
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
                if let Some(target_mod) = glob_target
                    && target_mod != mod_id
                {
                    let src_len = self.modules[target_mod].total_exported_len();
                    if !overwrite_glob
                        && self.glob_sync_lens.get(&(mod_id, target_mod, is_pub)) == Some(&src_len)
                    {
                        return;
                    }
                    let can_see_priv = self.is_descendant_mod(mod_id, target_mod);
                    let (src, dst) = if target_mod < mod_id {
                        let (l, r) = self.modules.split_at_mut(mod_id);
                        (&l[target_mod], &mut r[0])
                    } else {
                        let (l, r) = self.modules.split_at_mut(target_mod);
                        (&r[0], &mut l[mod_id])
                    };
                    for (k, &v) in &src.types {
                        if !can_see_priv && src.private_types.contains(k) {
                            continue;
                        }
                        if overwrite_glob
                            || (!dst.types.contains_key(k)
                                && !dst.explicit_generic_types.contains(k))
                        {
                            dst.types.insert(k.clone(), v);
                            if overwrite_glob {
                                dst.generic_types.remove(k);
                                dst.explicit_generic_types.remove(k);
                            }
                            if !is_pub {
                                dst.private_types.insert(k.clone());
                            }
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.fns {
                        if overwrite_glob || !dst.fns.contains_key(k) {
                            dst.fns.insert(k.clone(), v);
                            if overwrite_glob {
                                dst.generic_fns.remove(k);
                            }
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.extern_fns {
                        if overwrite_glob || !dst.extern_fns.contains_key(k) {
                            dst.extern_fns.insert(k.clone(), v);
                            *changed = true;
                        }
                    }
                    for (k, v) in &src.consts {
                        if !can_see_priv && src.private_consts.contains(k) {
                            continue;
                        }
                        if overwrite_glob || !dst.consts.contains_key(k) {
                            dst.consts.insert(k.clone(), v.clone());
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.statics {
                        if overwrite_glob || !dst.statics.contains_key(k) {
                            dst.statics.insert(k.clone(), v);
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.enum_variants {
                        if overwrite_glob || !dst.enum_variants.contains_key(k) {
                            dst.enum_variants.insert(k.clone(), v);
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.generic_types {
                        if !can_see_priv && src.private_generic_types.contains(k) {
                            continue;
                        }
                        if overwrite_glob
                            || (!dst.generic_types.contains_key(k)
                                && !dst.explicit_types.contains(k))
                        {
                            dst.generic_types.insert(k.clone(), v);
                            if overwrite_glob {
                                dst.types.remove(k);
                                dst.explicit_types.remove(k);
                            }
                            if !is_pub {
                                dst.private_generic_types.insert(k.clone());
                            }
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.generic_fns {
                        if overwrite_glob || !dst.generic_fns.contains_key(k) {
                            dst.generic_fns.insert(k.clone(), v);
                            if overwrite_glob {
                                dst.fns.remove(k);
                            }
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.generic_enum_variants {
                        if overwrite_glob || !dst.generic_enum_variants.contains_key(k) {
                            dst.generic_enum_variants.insert(k.clone(), v);
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.submodules {
                        if !can_see_priv && src.private_submodules.contains(k) {
                            continue;
                        }
                        if overwrite_glob || !dst.submodules.contains_key(k) {
                            dst.submodules.insert(k.clone(), v);
                            *changed = true;
                        }
                    }
                    for (k, &v) in &src.traits {
                        if k.starts_with("__anon_trait_") {
                            if can_see_priv && dst.traits.get(k) != Some(&v) {
                                dst.traits.insert(k.clone(), v);
                                *changed = true;
                            }
                            continue;
                        }
                        if k.starts_with("__pub_anon_trait_") {
                            let dst_key = if is_pub {
                                k.clone()
                            } else {
                                format!("__anon_trait_{}", v.0)
                            };
                            if dst.traits.get(&dst_key) != Some(&v) {
                                dst.traits.insert(dst_key, v);
                                *changed = true;
                            }
                            continue;
                        }
                        if overwrite_glob || !dst.traits.contains_key(k) {
                            dst.traits.insert(k.clone(), v);
                            *changed = true;
                        }
                    }
                    if !overwrite_glob {
                        self.glob_sync_lens
                            .insert((mod_id, target_mod, is_pub), src_len);
                    }
                }
            }
            UseTree::Name { name, alias } => {
                let pushed = name != "self";
                if pushed {
                    prefix.push(name.clone());
                }
                let bind_name = match alias {
                    Some(a) => a.as_str(),
                    None if name == "self" => {
                        prefix.last().map(String::as_str).unwrap_or(name.as_str())
                    }
                    None => name.as_str(),
                };
                if bind_name == "_" {
                    let full_len = prefix.len();
                    let last_is_special = full_len >= 2
                        && ((full_len == 2 && prefix[0].is_empty())
                            || prefix[full_len - 1] == "self"
                            || prefix[full_len - 1] == "super");
                    if full_len >= 2 && !last_is_special {
                        let parent_segs = &prefix[..full_len - 1];
                        let last = &prefix[full_len - 1];
                        if let Some(tm) = self.resolve_module_path(parent_segs, mod_id)
                            && let Some(v) = self.modules[tm].traits.get(last).copied()
                        {
                            let anon_key = if is_pub {
                                format!("__pub_anon_trait_{}", v.0)
                            } else {
                                format!("__anon_trait_{}", v.0)
                            };
                            let dst = &mut self.modules[mod_id];
                            if dst.traits.get(&anon_key) != Some(&v) {
                                dst.traits.insert(anon_key, v);
                                *changed = true;
                            }
                        }
                    }
                    if pushed {
                        prefix.pop();
                    }
                    return;
                }
                let full_len = prefix.len();
                let last_is_special = full_len >= 2
                    && ((full_len == 2 && prefix[0].is_empty())
                        || prefix[full_len - 1] == "self"
                        || prefix[full_len - 1] == "super");
                if full_len >= 2 && !last_is_special {
                    let parent_segs = &prefix[..full_len - 1];
                    let last = &prefix[full_len - 1];
                    if let Some(tm) = self.resolve_module_path(parent_segs, mod_id) {
                        let ty = self.modules[tm].types.get(last).copied();
                        let gid = self.modules[tm].generic_types.get(last).copied();
                        let tid = self.modules[tm].traits.get(last).copied();
                        let fid = self.modules[tm].fns.get(last).copied();
                        let gfid = self.modules[tm].generic_fns.get(last).copied();
                        let eid = self.modules[tm].extern_fns.get(last).copied();
                        let cv = self.modules[tm].consts.get(last).cloned();
                        let st = self.modules[tm]
                            .statics
                            .get(last)
                            .map(|&(sgid, _)| (sgid, self.globals[sgid.0 as usize].ty));
                        let ev = self.modules[tm].enum_variants.get(last).copied();
                        let gev = self.modules[tm].generic_enum_variants.get(last).copied();
                        let same_crate =
                            self.modules[tm].crate_root == self.modules[mod_id].crate_root;
                        let sub_m =
                            if same_crate || !self.modules[tm].private_submodules.contains(last) {
                                self.modules[tm].submodules.get(last).copied()
                            } else {
                                None
                            };
                        let dst = &mut self.modules[mod_id];
                        if let Some(v) = ty {
                            if gid.is_none() {
                                dst.explicit_types.insert(String::from(bind_name));
                                if dst.generic_types.remove(bind_name).is_some() {
                                    dst.private_generic_types.remove(bind_name);
                                    *changed = true;
                                }
                            }
                            if dst.types.get(bind_name) != Some(&v) {
                                dst.types.insert(String::from(bind_name), v);
                                if !is_pub {
                                    dst.private_types.insert(String::from(bind_name));
                                } else {
                                    dst.private_types.remove(bind_name);
                                }
                                *changed = true;
                            } else if is_pub && dst.private_types.remove(bind_name) {
                                *changed = true;
                            }
                        }
                        if let Some(v) = gid {
                            if ty.is_none() {
                                dst.explicit_generic_types.insert(String::from(bind_name));
                                if dst.types.remove(bind_name).is_some() {
                                    dst.private_types.remove(bind_name);
                                    *changed = true;
                                }
                            }
                            if dst.generic_types.get(bind_name) != Some(&v) {
                                dst.generic_types.insert(String::from(bind_name), v);
                                if !is_pub {
                                    dst.private_generic_types.insert(String::from(bind_name));
                                } else {
                                    dst.private_generic_types.remove(bind_name);
                                }
                                *changed = true;
                            } else if is_pub && dst.private_generic_types.remove(bind_name) {
                                *changed = true;
                            }
                        }
                        if let Some(v) = tid
                            && dst.traits.get(bind_name) != Some(&v)
                        {
                            dst.traits.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = fid
                            && dst.fns.get(bind_name) != Some(&v)
                        {
                            dst.fns.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = gfid
                            && dst.generic_fns.get(bind_name) != Some(&v)
                        {
                            dst.generic_fns.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = eid
                            && dst.extern_fns.get(bind_name) != Some(&v)
                        {
                            dst.extern_fns.insert(String::from(bind_name), v);
                            if fid.is_none() {
                                dst.fns.remove(bind_name);
                            }
                            if gfid.is_none() {
                                dst.generic_fns.remove(bind_name);
                            }
                            *changed = true;
                        }
                        if let Some(v) = cv
                            && !dst.consts.contains_key(bind_name)
                        {
                            dst.consts.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = st
                            && dst.statics.get(bind_name) != Some(&v)
                        {
                            dst.statics.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = ev
                            && dst.enum_variants.get(bind_name) != Some(&v)
                        {
                            dst.enum_variants.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = gev
                            && dst.generic_enum_variants.get(bind_name) != Some(&v)
                        {
                            dst.generic_enum_variants.insert(String::from(bind_name), v);
                            *changed = true;
                        }
                        if let Some(v) = sub_m {
                            if dst.submodules.get(bind_name) != Some(&v) {
                                dst.submodules.insert(String::from(bind_name), v);
                                if !is_pub {
                                    dst.private_submodules.insert(String::from(bind_name));
                                } else {
                                    dst.private_submodules.remove(bind_name);
                                }
                                *changed = true;
                            } else if is_pub && dst.private_submodules.remove(bind_name) {
                                *changed = true;
                            }
                        }
                    } else {
                        // Parent path is not a module; check enum/generic-enum variants,
                        // inherent consts/methods, and `char::*` items.
                        if let Some(ty) = self.resolve_type_path(parent_segs, mod_id, None) {
                            if let TypeKind::Enum(e) = self.types.get(ty)
                                && let Some(idx) = e.variants.iter().position(|v| v.name == *last)
                                && self.modules[mod_id].enum_variants.get(bind_name)
                                    != Some(&(ty, idx))
                            {
                                self.modules[mod_id]
                                    .enum_variants
                                    .insert(String::from(bind_name), (ty, idx));
                                *changed = true;
                            }
                            if let Some(fid) = self.get_inherent_method(ty, last)
                                && self.modules[mod_id].fns.get(bind_name) != Some(&fid)
                            {
                                self.modules[mod_id]
                                    .fns
                                    .insert(String::from(bind_name), fid);
                                *changed = true;
                            }
                            let cv = self.get_inherent_const(ty, last).cloned().or_else(|| {
                                super::resolve::builtin_type_const(&self.types, ty, last)
                            });
                            if let Some(cv) = cv
                                && !self.modules[mod_id].consts.contains_key(bind_name)
                            {
                                self.modules[mod_id]
                                    .consts
                                    .insert(String::from(bind_name), cv);
                                *changed = true;
                            }
                        }
                        if let Some(gid) = self.resolve_generic_type_path(parent_segs, mod_id)
                            && let GenericTypeKind::Enum(ed) =
                                &self.generic_types[gid.0 as usize].kind
                            && let Some(idx) = ed.variants.iter().position(|v| v.name == *last)
                            && self.modules[mod_id].generic_enum_variants.get(bind_name)
                                != Some(&(gid, idx))
                        {
                            self.modules[mod_id]
                                .generic_enum_variants
                                .insert(String::from(bind_name), (gid, idx));
                            *changed = true;
                        }
                        if full_len == 2
                            && prefix[0] == "char"
                            && let Some(cm) = self.core_mod_id
                            && let Some(&cmod) = self.modules[cm].submodules.get("char")
                        {
                            if let Some(&fid) = self.modules[cmod].fns.get(last)
                                && self.modules[mod_id].fns.get(bind_name) != Some(&fid)
                            {
                                self.modules[mod_id]
                                    .fns
                                    .insert(String::from(bind_name), fid);
                                *changed = true;
                            }
                            if let Some(cv) = self.modules[cmod].consts.get(last).cloned()
                                && !self.modules[mod_id].consts.contains_key(bind_name)
                            {
                                self.modules[mod_id]
                                    .consts
                                    .insert(String::from(bind_name), cv);
                                *changed = true;
                            }
                        }
                    }
                } else {
                    let croot = self.modules[mod_id].crate_root;
                    let croot_hit = full_len == 1
                        && croot != mod_id
                        && !matches!(prefix[0].as_str(), "" | "self" | "super" | "crate");
                    let ty = croot_hit
                        .then(|| self.modules[croot].types.get(&prefix[0]).copied())
                        .flatten()
                        .or_else(|| self.resolve_type_path(prefix, mod_id, None));
                    if let Some(ty) = ty
                        && self.modules[mod_id].types.get(bind_name) != Some(&ty)
                    {
                        self.modules[mod_id]
                            .types
                            .insert(String::from(bind_name), ty);
                        *changed = true;
                    }
                    let gid = croot_hit
                        .then(|| self.modules[croot].generic_types.get(&prefix[0]).copied())
                        .flatten()
                        .or_else(|| self.resolve_generic_type_path(prefix, mod_id));
                    if let Some(gid) = gid
                        && self.modules[mod_id].generic_types.get(bind_name) != Some(&gid)
                    {
                        self.modules[mod_id]
                            .generic_types
                            .insert(String::from(bind_name), gid);
                        *changed = true;
                    }
                    let tid = croot_hit
                        .then(|| self.modules[croot].traits.get(&prefix[0]).copied())
                        .flatten()
                        .or_else(|| self.resolve_trait_path(prefix, mod_id));
                    if let Some(tid) = tid
                        && self.modules[mod_id].traits.get(bind_name) != Some(&tid)
                    {
                        self.modules[mod_id]
                            .traits
                            .insert(String::from(bind_name), tid);
                        *changed = true;
                    }
                    if let Some(fid) = self.resolve_fn_path(prefix, mod_id, None)
                        && self.modules[mod_id].fns.get(bind_name) != Some(&fid)
                    {
                        self.modules[mod_id]
                            .fns
                            .insert(String::from(bind_name), fid);
                        *changed = true;
                    }
                    if let Some(gfid) = self.resolve_generic_fn_path(prefix, mod_id)
                        && self.modules[mod_id].generic_fns.get(bind_name) != Some(&gfid)
                    {
                        self.modules[mod_id]
                            .generic_fns
                            .insert(String::from(bind_name), gfid);
                        *changed = true;
                    }
                    if let Some(eid) = self.resolve_extern_fn_path(prefix, mod_id)
                        && self.modules[mod_id].extern_fns.get(bind_name) != Some(&eid)
                    {
                        self.modules[mod_id]
                            .extern_fns
                            .insert(String::from(bind_name), eid);
                        *changed = true;
                    }
                    if let Some(cv) = self.resolve_const_path(prefix, mod_id, None)
                        && !self.modules[mod_id].consts.contains_key(bind_name)
                    {
                        self.modules[mod_id]
                            .consts
                            .insert(String::from(bind_name), cv);
                        *changed = true;
                    }
                    if let Some(st) = self.resolve_static_path(prefix, mod_id)
                        && self.modules[mod_id].statics.get(bind_name) != Some(&st)
                    {
                        self.modules[mod_id]
                            .statics
                            .insert(String::from(bind_name), st);
                        *changed = true;
                    }
                    if let Some(ev) = self.resolve_enum_variant_path(prefix, mod_id, None)
                        && self.modules[mod_id].enum_variants.get(bind_name) != Some(&ev)
                    {
                        self.modules[mod_id]
                            .enum_variants
                            .insert(String::from(bind_name), ev);
                        *changed = true;
                    }
                    if let Some(gev) = self.resolve_generic_enum_variant_path(prefix, mod_id)
                        && self.modules[mod_id].generic_enum_variants.get(bind_name) != Some(&gev)
                    {
                        self.modules[mod_id]
                            .generic_enum_variants
                            .insert(String::from(bind_name), gev);
                        *changed = true;
                    }
                    if let Some(sub_m) = self.resolve_module_path(prefix, mod_id)
                        && self.modules[mod_id].submodules.get(bind_name) != Some(&sub_m)
                    {
                        self.modules[mod_id]
                            .submodules
                            .insert(String::from(bind_name), sub_m);
                        *changed = true;
                    }
                }
                if pushed {
                    prefix.pop();
                }
            }
        }
    }

    pub(super) fn resolve_type_aliases_prelim(&mut self) -> bool {
        fn collect_use_leaf_names(
            tree: &UseTree,
            mod_id: usize,
            modules: &[ModuleScope],
            out: &mut BTreeSet<(usize, String)>,
        ) {
            match tree {
                UseTree::Path { rest, .. } => collect_use_leaf_names(rest, mod_id, modules, out),
                UseTree::Group(list) => {
                    for sub in list {
                        collect_use_leaf_names(sub, mod_id, modules, out);
                    }
                }
                UseTree::Name { name, alias } => {
                    let local = alias.as_deref().unwrap_or(name.as_str());
                    let m = &modules[mod_id];
                    if !m.types.contains_key(local)
                        && !m.generic_types.contains_key(local)
                        && !m.submodules.contains_key(local)
                        && !m.traits.contains_key(local)
                        && !m.fns.contains_key(local)
                        && !m.generic_fns.contains_key(local)
                        && !m.consts.contains_key(local)
                        && !m.statics.contains_key(local)
                    {
                        out.insert((mod_id, local.to_string()));
                    }
                }
                UseTree::Glob => {}
            }
        }
        let mut remaining = core::mem::take(&mut self.pending_aliases);
        self.pending_alias_names.clear();
        for pa in &remaining {
            self.pending_alias_names
                .insert((pa.mod_id, pa.name.clone()));
        }
        let mut any_progress = false;
        let mut tried_consts = false;
        for _ in 0..16 {
            if remaining.is_empty() {
                break;
            }
            self.pending_use_names.clear();
            for u in &self.pending_uses {
                collect_use_leaf_names(
                    &u.tree,
                    u.mod_id,
                    &self.modules,
                    &mut self.pending_use_names,
                );
            }
            let mut next = Vec::new();
            let mut progress = false;
            for pa in remaining {
                let prev_tait = self.allow_tait;
                self.allow_tait = true;
                let res = self.resolve_type(&pa.ty, pa.mod_id, None);
                self.allow_tait = prev_tait;
                match res {
                    Ok(tid) => {
                        self.pending_alias_names
                            .remove(&(pa.mod_id, pa.name.clone()));
                        if pa.is_priv {
                            self.modules[pa.mod_id]
                                .private_types
                                .insert(pa.name.clone());
                        } else {
                            self.modules[pa.mod_id].private_types.remove(&pa.name);
                        }
                        self.modules[pa.mod_id].types.insert(pa.name, tid);
                        progress = true;
                        any_progress = true;
                    }
                    Err(_) => next.push(pa),
                }
            }
            remaining = next;
            if progress {
                self.pending_use_names.clear();
                self.resolve_uses();
            }
            if !remaining.is_empty() && (!tried_consts || progress) {
                tried_consts = true;
                self.pending_use_names.clear();
                let prev_consts = self.pending_consts.len();
                let prev_inh = self.inherent_consts.len();
                self.resolve_impl_consts_prelim();
                self.resolve_consts_prelim();
                if self.pending_consts.len() < prev_consts || self.inherent_consts.len() > prev_inh
                {
                    progress = true;
                    any_progress = true;
                    self.resolve_uses();
                }
            }
            if !progress {
                break;
            }
        }
        self.pending_use_names.clear();
        self.pending_aliases = remaining;
        any_progress
    }

    pub(super) fn resolve_type_aliases_finalize(&mut self) {
        let remaining = core::mem::take(&mut self.pending_aliases);
        self.pending_alias_names.clear();
        for pa in remaining {
            let prev_tait = self.allow_tait;
            self.allow_tait = true;
            let res = self.resolve_type(&pa.ty, pa.mod_id, None);
            self.allow_tait = prev_tait;
            match res {
                Ok(tid) => {
                    self.modules[pa.mod_id].types.insert(pa.name, tid);
                }
                Err(e) => self.errors.push(e),
            }
        }
    }

    pub(super) fn resolve_type_layouts(&mut self) {
        self.sync_generic_impl_index();
        // Compute struct/union/enum fields and layouts iteratively so structs/enums
        // referencing `size_of::<EarlierType>()` in array lengths or discriminants
        // resolve after earlier types have been laid out.
        let mut rem_structs = core::mem::take(&mut self.pending_structs);
        let mut rem_unions = core::mem::take(&mut self.pending_unions);
        let mut rem_enums = core::mem::take(&mut self.pending_enums);

        let mut struct_field_lists: Vec<(TypeId, Repr, FieldList)> = Vec::new();
        let mut union_field_lists: Vec<(TypeId, Repr, FieldList)> = Vec::new();
        let mut enum_variant_lists: Vec<(TypeId, Repr, Vec<VariantSpec>)> = Vec::new();

        for _round in 0..8 {
            let mut progress = false;
            let mut next_structs = Vec::new();
            for ps in rem_structs {
                let mut flist = Vec::new();
                let mut ok = true;
                match &ps.decl.kind {
                    StructKind::Unit => {}
                    StructKind::Tuple(tfs) => {
                        for (i, tf) in tfs.iter().enumerate() {
                            if let Ok(ft) = self.resolve_type(&tf.ty, ps.mod_id, Some(ps.ty_id)) {
                                flist.push((format!("{i}"), ft));
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    StructKind::Named(nfs) => {
                        for nf in nfs {
                            if let Ok(ft) = self.resolve_type(&nf.ty, ps.mod_id, Some(ps.ty_id)) {
                                flist.push((nf.name.clone(), ft));
                                if let Some(def) = &nf.default {
                                    self.struct_field_defaults.insert(
                                        (ps.ty_id, nf.name.clone()),
                                        (def.clone(), ps.mod_id),
                                    );
                                }
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                }
                if ok {
                    let (fields, size, align) = self.types.layout_fields(&flist, ps.repr);
                    if let TypeKind::Struct(st) = self.types.get_mut(ps.ty_id) {
                        let st = alloc::rc::Rc::make_mut(st);
                        st.fields = fields;
                        st.size = size;
                        st.align = align;
                    }
                    self.resolved_layouts.insert(ps.ty_id);
                    struct_field_lists.push((ps.ty_id, ps.repr, flist));
                    progress = true;
                } else {
                    next_structs.push(ps);
                }
            }
            rem_structs = next_structs;

            let mut next_unions = Vec::new();
            for pu in rem_unions {
                let mut flist = Vec::new();
                let mut ok = true;
                for nf in &pu.decl.fields {
                    if let Ok(ft) = self.resolve_type(&nf.ty, pu.mod_id, Some(pu.ty_id)) {
                        flist.push((nf.name.clone(), ft));
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    let (fields, size, align) = self.types.layout_union(&flist, pu.repr);
                    if let TypeKind::Union(ut) = self.types.get_mut(pu.ty_id) {
                        ut.fields = fields;
                        ut.size = size;
                        ut.align = align;
                    }
                    self.resolved_layouts.insert(pu.ty_id);
                    union_field_lists.push((pu.ty_id, pu.repr, flist));
                    progress = true;
                } else {
                    next_unions.push(pu);
                }
            }
            rem_unions = next_unions;

            let mut next_enums = Vec::new();
            for pe in rem_enums {
                let mut vlist = Vec::new();
                let mut next_disc: i128 = 0;
                let disc_ty = pe
                    .repr
                    .int_tag
                    .map(|k| self.types.int_type(k))
                    .unwrap_or(TY_ISIZE);
                let mut ok = true;
                if let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id) {
                    let et = alloc::rc::Rc::make_mut(et);
                    et.tag_ty = disc_ty;
                    et.variants.clear();
                }
                for v in &pe.decl.variants {
                    let disc = if let Some(dexpr) = &v.discriminant {
                        if let Ok((cv, _)) =
                            self.eval_const_expr(dexpr, Some(disc_ty), pe.mod_id, Some(pe.ty_id))
                        {
                            cv.as_i128().unwrap_or(next_disc)
                        } else {
                            ok = false;
                            break;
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
                                if let Ok(ft) = self.resolve_type(&tf.ty, pe.mod_id, Some(pe.ty_id))
                                {
                                    vfields.push((format!("{i}"), ft));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        StructKind::Named(nfs) => {
                            for nf in nfs {
                                if let Ok(ft) = self.resolve_type(&nf.ty, pe.mod_id, Some(pe.ty_id))
                                {
                                    vfields.push((nf.name.clone(), ft));
                                } else {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                    }
                    if !ok {
                        break;
                    }
                    if matches!(v.kind, StructKind::Unit)
                        && let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id)
                    {
                        alloc::rc::Rc::make_mut(et).variants.push(
                            crate::rust::types::EnumVariantInfo {
                                name: v.name.clone(),
                                discriminant: disc,
                                is_tuple: false,
                                fields: Vec::new(),
                                payload_size: 0,
                                payload_align: 1,
                            },
                        );
                    }
                    vlist.push((v.name.clone(), disc, is_tuple, vfields));
                }
                if !ok && let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id) {
                    alloc::rc::Rc::make_mut(et).variants.clear();
                }
                if ok {
                    let lay = self.layout_enum(pe.repr, &vlist);
                    if let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id) {
                        let et = alloc::rc::Rc::make_mut(et);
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
                    self.resolved_layouts.insert(pe.ty_id);
                    enum_variant_lists.push((pe.ty_id, pe.repr, vlist));
                    progress = true;
                } else {
                    next_enums.push(pe);
                }
            }
            rem_enums = next_enums;
            if progress {
                self.assoc_type_cache.1.retain(|_, v| v.is_some());
            }

            // Refresh newly resolved layouts to a fixed point so nested struct sizes
            // are consistent before `size_of::<T>()` or struct-typed consts evaluate.
            while self.types.recompute_all_aggregate_layouts() {}
            let has_pending_types = !rem_structs.is_empty()
                || !rem_unions.is_empty()
                || !rem_enums.is_empty()
                || !self.pending_aliases.is_empty();
            if has_pending_types
                && (!self.pending_aliases.is_empty() || !self.pending_consts.is_empty())
            {
                let prev_consts = self.pending_consts.len();
                let prev_inh = self.inherent_consts.len();
                self.resolve_impl_consts_prelim();
                self.resolve_consts_prelim();
                if self.pending_consts.len() < prev_consts {
                    self.resolve_uses();
                }
                let alias_prog = self.resolve_type_aliases_prelim();
                if alias_prog
                    || self.pending_consts.len() < prev_consts
                    || self.inherent_consts.len() > prev_inh
                {
                    progress = true;
                }
            }

            if (rem_structs.is_empty()
                && rem_unions.is_empty()
                && rem_enums.is_empty()
                && self.pending_aliases.is_empty())
                || !progress
            {
                break;
            }
        }
        self.resolve_type_aliases_finalize();

        // Emit diagnostics for any structs/unions/enums that still failed to resolve.
        for ps in &rem_structs {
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

        for pu in &rem_unions {
            let mut flist = Vec::new();
            for nf in &pu.decl.fields {
                match self.resolve_type(&nf.ty, pu.mod_id, Some(pu.ty_id)) {
                    Ok(ft) => flist.push((nf.name.clone(), ft)),
                    Err(e) => self.errors.push(e),
                }
            }
            union_field_lists.push((pu.ty_id, pu.repr, flist));
        }

        for pe in &rem_enums {
            let mut vlist = Vec::new();
            let mut next_disc: i128 = 0;
            let disc_ty = pe
                .repr
                .int_tag
                .map(|k| self.types.int_type(k))
                .unwrap_or(TY_ISIZE);
            if let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id) {
                let et = alloc::rc::Rc::make_mut(et);
                et.tag_ty = disc_ty;
                et.variants.clear();
            }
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
                if matches!(v.kind, StructKind::Unit)
                    && let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id)
                {
                    alloc::rc::Rc::make_mut(et).variants.push(
                        crate::rust::types::EnumVariantInfo {
                            name: v.name.clone(),
                            discriminant: disc,
                            is_tuple: false,
                            fields: Vec::new(),
                            payload_size: 0,
                            payload_align: 1,
                        },
                    );
                }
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
            if let TypeKind::Enum(et) = self.types.get_mut(pe.ty_id) {
                alloc::rc::Rc::make_mut(et).variants = vlist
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
                    let st = alloc::rc::Rc::make_mut(st);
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
                    let et = alloc::rc::Rc::make_mut(et);
                    if et.size != lay.size
                        || et.align != lay.align
                        || et.variants.len() != lay.variants.len()
                        || et.payload_offset != lay.payload_offset
                        || et.niche != lay.niche
                        || et.tagless_zst != lay.tagless_zst
                    {
                        changed = true;
                    }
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
        self.pending_impl_const_fns.clear();
        self.pending_impl_const_fns_len = 0;
        for imp in impls {
            if imp.block.is_negative {
                continue;
            }
            if let Some((ref tpath, _)) = imp.block.trait_path {
                let trait_id = self.resolve_trait_path(tpath, imp.mod_id);
                self.trait_impls.push(TraitImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    trait_id,
                    resolved_target: None,
                    block: alloc::rc::Rc::new(imp.block),
                });
            } else if !imp.block.generics.is_empty() {
                // Register generic inherent impls early so associated constants on
                // monomorphized generic type aliases (e.g. `ri8<-25, 25>::MAX`)
                // are available during Pass 2 (`resolve_type_aliases`).
                self.generic_impls.push(GenericImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    block: alloc::rc::Rc::new(imp.block),
                });
            } else {
                remaining.push(imp);
            }
        }
        // Prioritize specialized (non-default) trait impls ahead of `default` impls.
        self.trait_impls.sort_by_key(|ti| ti.block.is_default);
        self.pending_impls = remaining;
    }

    pub(super) fn resolve_impl_headers(&mut self) {
        let impls = core::mem::take(&mut self.pending_impls);
        self.pending_impl_const_fns.clear();
        self.pending_impl_const_fns_len = 0;
        let mut added_trait_impl = false;
        for imp in impls {
            if imp.block.is_negative {
                continue;
            }
            if let Some((ref tpath, _)) = imp.block.trait_path {
                let trait_id = self.resolve_trait_path(tpath, imp.mod_id);
                self.trait_impls.push(TraitImplTemplate {
                    mod_id: imp.mod_id,
                    file: imp.file,
                    trait_id,
                    resolved_target: None,
                    block: alloc::rc::Rc::new(imp.block),
                });
                added_trait_impl = true;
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
                        self.insert_inherent_method(target_ty, f.name.clone(), fid);
                    }
                    ItemKind::Const(c) => {
                        self.pending_consts.push(PendingConst {
                            mod_id: imp.mod_id,
                            file: imp.file,
                            self_ty: Some(target_ty),
                            decl: c.as_ref().clone(),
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
                        is_negative: false,
                        is_default: false,
                        generics: Vec::new(),
                        where_assoc_bounds: Vec::new(),
                        where_trait_bounds: Vec::new(),
                        trait_path: None,
                        target: imp.block.target,
                        items: generic_items,
                        span: imp.block.span,
                    }),
                });
            }
        }
        if added_trait_impl {
            self.trait_impls.sort_by_key(|ti| ti.block.is_default);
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
                    FnParam::Typed { pat, ty, .. } => {
                        match self.resolve_type(ty, mod_id, self_ty) {
                            Ok(pt) => {
                                if param_tys.is_empty()
                                    && self_param.is_none()
                                    && matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                                    && let Some(st) = self_ty
                                {
                                    if pt == st {
                                        self_param = Some((false, false));
                                    } else if let TypeKind::Ref { mutable, inner } =
                                        *self.types.get(pt)
                                        && inner == st
                                    {
                                        self_param = Some((true, mutable));
                                    }
                                }
                                param_tys.push(pt);
                            }
                            Err(e) => self.errors.push(e),
                        }
                    }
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
                    candidates.push((imp_mod, target_ty, c.as_ref().clone()));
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
                if !self.is_const_layout_known(ty) {
                    next.push((mod_id, target_ty, decl));
                    continue;
                }
                match self.eval_const_expr(&decl.init, Some(ty), mod_id, Some(target_ty)) {
                    Ok((cv, _)) => {
                        self.insert_inherent_const(target_ty, decl.name, (cv, ty));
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
        self.sync_generic_impl_index();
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
                if !self.is_const_layout_known(ty) {
                    next.push(pc);
                    continue;
                }
                match self.eval_const_expr(&pc.decl.init, Some(ty), pc.mod_id, pc.self_ty) {
                    Ok((cv, _)) => {
                        if let Some(st) = pc.self_ty {
                            self.insert_inherent_const(st, pc.decl.name.clone(), (cv, ty));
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
                            self.insert_inherent_const(st, pc.decl.name.clone(), (cv, ty));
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
