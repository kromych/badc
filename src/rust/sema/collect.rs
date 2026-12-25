//! Module item collection, `use` import resolution, and top-level signature,
//! layout, constant, and static declaration passes.

use alloc::format;
use alloc::rc::Rc;
use alloc::vec::Vec;

use super::declare::Role;
use super::generics::*;
use super::resolve::{
    attr_str, extract_link_attrs, extract_link_lib_and_kind, has_attr, link_name,
    normalize_extern_link_name, normalize_link_section,
};
use super::scope::{TypeName, ValueName};
use super::typeck::defs::Def;
use super::{ExternFnSig, ModuleScope, PendingGlobalAsm, PendingImpl, Sema};
use crate::rust::ast::*;
use crate::rust::hir::*;
use crate::rust::names;
use crate::rust::span::Origin;
use crate::rust::types::*;

impl Sema {
    /// Collects the items of `blocks`, each into a scope of its own inside `mod_id`.
    fn collect_blocks(&mut self, mod_id: usize, blocks: &[BlockItems]) {
        for block in blocks {
            let scope = self.modules.len();
            let outer = &self.modules[mod_id];
            let path_prefix = match outer.path_prefix.as_str() {
                "" => format!("$block_{scope}"),
                prefix => format!("{prefix}::$block_{scope}"),
            };
            self.modules.push(ModuleScope {
                path_prefix,
                crate_root: outer.crate_root,
                parent: Some(mod_id),
                is_transparent_scope: true,
                ..Default::default()
            });
            self.block_mods.insert((mod_id, block.id), scope);
            self.collect_module_items(scope, &block.items);
            self.collect_blocks(scope, &block.blocks);
        }
    }

    /// The scope of names in `block`, which is in the scope `mod_id`.
    pub(crate) fn block_scope(&self, mod_id: usize, block: &Block) -> usize {
        match block.items {
            Some(id) => self.block_mods[&(mod_id, id)],
            None => mod_id,
        }
    }

    pub(super) fn collect_module_items(&mut self, mod_id: usize, items: &[Item]) {
        for item in items {
            self.collect_blocks(mod_id, &item.blocks);
            match &item.kind {
                ItemKind::Struct(_) | ItemKind::Union(_) | ItemKind::Enum(_) => {
                    self.declare_adt(mod_id, item);
                }
                ItemKind::TypeAlias(__ta) => {
                    let TypeAliasDecl {
                        name, generics, ty, ..
                    } = __ta.as_ref();
                    let gid = GenericTypeId(self.generic_types.len() as u32);
                    let kind = GenericTypeKind::Alias(ty.clone());
                    self.generic_types
                        .push(alloc::rc::Rc::new(GenericTypeTemplate {
                            mod_id,
                            span: item.span,
                            name: name.clone(),
                            generics: generics.clone(),
                            repr: Repr::default(),
                            kind,
                        }));
                    let reach = self.reach_of(mod_id, item.vis);
                    self.declare_name(mod_id, name, TypeName::Alias(gid), reach);
                }
                ItemKind::Const(c) => {
                    let id = self.constants.declare(mod_id, c);
                    if c.name != "_" {
                        let reach = self.reach_of(mod_id, item.vis);
                        self.declare_name(mod_id, &c.name, ValueName::Const(id), reach);
                    }
                }
                ItemKind::Static(s) => {
                    let gid = GlobalId(self.globals.len() as u32);
                    let path = &self.modules[mod_id].path_prefix;
                    let section = attr_str(&item.attrs, "link_section");
                    let def = HirGlobalDef::Here {
                        link_name: link_name(path, &s.name, &item.attrs),
                        is_used: has_attr(&item.attrs, "used"),
                        link_section: section.map(normalize_link_section),
                        init: HirGlobalInit::Missing,
                    };
                    self.globals.push(HirGlobal {
                        id: gid,
                        name: s.name.clone(),
                        ty: TY_UNIT,
                        is_mut: s.is_mut,
                        is_thread_local: has_attr(&item.attrs, "thread_local"),
                        is_made: false,
                        def,
                        span: s.span,
                    });
                    let reach = self.reach_of(mod_id, item.vis);
                    self.declare_name(mod_id, &s.name, ValueName::Static(gid), reach);
                    self.constants.declare_static(gid, mod_id, s);
                    if has_attr(&item.attrs, "global_allocator") {
                        self.global_allocator_static = Some(gid);
                    }
                }
                ItemKind::Fn(f) => {
                    let gid = GenericFnId(self.generic_fns.len() as u32);
                    self.roles
                        .extend(self.role_of(mod_id, f, &item.attrs).map(|r| (gid, r)));
                    self.generic_fns.push(GenericFnTemplate {
                        mod_id,
                        name: f.name.clone(),
                        decl: f.as_ref().clone(),
                        attrs: item.attrs.clone(),
                    });
                    let reach = self.reach_of(mod_id, item.vis);
                    let to = ValueName::Fn(Def::Free(gid));
                    self.declare_name(mod_id, &f.name, to, reach);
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
                                    .unwrap_or_else(|| names::spelled(&ef.name).into_owned());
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
                                    is_system: self.sources.origin(ef.span) == Origin::Library,
                                });
                                let reach = self.reach_of(mod_id, eitem.vis);
                                let to = ValueName::Fn(Def::Extern(eid));
                                self.declare_name(mod_id, &ef.name, to, reach);
                                let decl = Rc::new(ef.as_ref().clone());
                                self.extern_decls.push((mod_id, decl));
                            }
                            ItemKind::Static(es) => {
                                let gid = GlobalId(self.globals.len() as u32);
                                let link_name = attr_str(&eitem.attrs, "link_name")
                                    .map(normalize_extern_link_name)
                                    .unwrap_or_else(|| names::spelled(&es.name).into_owned());
                                self.globals.push(HirGlobal {
                                    id: gid,
                                    name: es.name.clone(),
                                    ty: TY_UNIT,
                                    is_mut: es.is_mut,
                                    is_thread_local: has_attr(&eitem.attrs, "thread_local"),
                                    is_made: false,
                                    def: HirGlobalDef::Extern(link_name),
                                    span: es.span,
                                });
                                let reach = self.reach_of(mod_id, eitem.vis);
                                let to = ValueName::Static(gid);
                                self.declare_name(mod_id, &es.name, to, reach);
                                self.constants.declare_static(gid, mod_id, es);
                            }
                            // TODO: an extern type has no size.
                            ItemKind::Struct(_) => {
                                self.declare_adt(mod_id, eitem);
                            }
                            _ => {}
                        }
                    }
                }
                ItemKind::Trait(tr) => {
                    let tid = TraitId(self.traits.len() as u32);
                    self.traits.push(TraitTemplate {
                        mod_id,
                        decl: alloc::rc::Rc::new(tr.as_ref().clone()),
                    });
                    let reach = self.reach_of(mod_id, item.vis);
                    self.declare_name(mod_id, &tr.name, TypeName::Trait(tid), reach);
                }
                ItemKind::ExternCrate(__ec) => {
                    let ExternCrateDecl { name, alias } = __ec.as_ref();
                    let bind = alias.clone().unwrap_or_else(|| name.clone());
                    let std = ["core", "alloc", "std"].contains(&name.as_str());
                    let found = match name.as_str() {
                        "self" => Some(self.modules[mod_id].crate_root),
                        _ => self.resolve_extern_crate(mod_id, name),
                    };
                    let Some(em) = found.or(self.core_mod_id.filter(|_| std)) else {
                        continue;
                    };
                    // The library has its own names in every crate.
                    if (found.is_some() || alias.is_some())
                        && mod_id == self.modules[mod_id].crate_root
                    {
                        let names = self.extern_names.entry(mod_id).or_default();
                        names.roots.insert(bind.clone(), em);
                    }
                    let reach = self.reach_of(mod_id, item.vis);
                    self.declare_name(mod_id, &bind, TypeName::Module(em), reach);
                }
                ItemKind::Impl(imp) => {
                    for member in &imp.items {
                        self.collect_blocks(mod_id, &member.blocks);
                    }
                    self.pending_impls.push(PendingImpl {
                        mod_id,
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
                    let sub_id = self.modules.len();
                    let crate_root = self.modules[mod_id].crate_root;
                    self.modules.push(ModuleScope {
                        path_prefix: prefix,
                        crate_root,
                        parent: Some(mod_id),
                        ..Default::default()
                    });
                    let reach = self.reach_of(mod_id, item.vis);
                    self.declare_name(mod_id, name, TypeName::Module(sub_id), reach);
                    self.collect_module_items(sub_id, sub);
                }
                ItemKind::Use(tree) => {
                    self.declare_imports(mod_id, tree, item.vis);
                }
                ItemKind::GlobalAsm(asm) => {
                    self.pending_global_asms.push(PendingGlobalAsm {
                        mod_id,
                        asm: asm.as_ref().clone(),
                        span: item.span,
                    });
                }
            }
        }
    }

    /// What the program needs the function for, if its attributes say so.
    fn role_of(&self, mod_id: usize, f: &FnDecl, attrs: &[Attr]) -> Option<Role> {
        if has_attr(attrs, "panic_handler") {
            return Some(Role::PanicHandler);
        }
        self.test_case(mod_id, f, attrs).map(Role::Test)
    }

    pub(super) fn register_trait_impls(&mut self) {
        for PendingImpl { mod_id, block } in core::mem::take(&mut self.pending_impls) {
            let Some((path, _)) = &block.trait_path else {
                let block = Rc::new(block);
                self.generic_impls
                    .push(GenericImplTemplate { mod_id, block });
                continue;
            };
            let trait_id = self.resolve_trait_path(path, mod_id);
            self.trait_impls.push(TraitImplTemplate {
                mod_id,
                trait_id,
                resolved_target: None,
                block: Rc::new(block),
            });
        }
        self.synthesize_all_derived_impls();
        // A specialized impl comes before one with `default`.
        self.trait_impls.sort_by_key(|ti| ti.block.is_default);
    }
}
