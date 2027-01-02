//! Module item collection, `use` import resolution, and top-level signature,
//! layout, constant, and static declaration passes.

use alloc::format;
use alloc::rc::Rc;
use alloc::sync::Arc;
use alloc::vec::Vec;

use super::declare::Role;
use super::generics::*;
use super::scope::{TypeName, ValueName};
use super::typeck::defs::Def;
use super::{BlockOwner, ModuleScope, PendingGlobalAsm, PendingImpl, Sema};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::expansions::ExpansionId;
use crate::rust::hir::*;
use crate::rust::links::Import;
use crate::rust::parser::has_std;
use crate::rust::span::{Edition, Origin, Span};
use crate::rust::types::*;

impl Sema {
    /// Collects the items of `blocks`, each into a scope of its own inside `mod_id`.
    fn collect_blocks(
        &mut self,
        mod_id: usize,
        owner: &BlockOwner,
        blocks: impl IntoIterator<Item = BlockItems>,
    ) {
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
                has_no_prelude: outer.has_no_prelude,
                owner: owner.clone(),
                ..Default::default()
            });
            self.block_mods.insert((mod_id, block.id), scope);
            self.collect_module_items(scope, block.items);
            self.collect_blocks(scope, &BlockOwner::Nothing, block.blocks);
        }
    }

    /// The scope of names in `block`, which is in the scope `mod_id`.
    pub(crate) fn block_scope(&self, mod_id: usize, block: &Block) -> usize {
        match block.items {
            Some(id) => self.block_mods[&(mod_id, id)],
            None => mod_id,
        }
    }

    pub(super) fn collect_module_items(&mut self, mod_id: usize, items: Vec<Item>) {
        for item in items {
            let by = self.declared(mod_id, &item.attrs, item.decl());
            let name = item.kind.name().map(String::from);
            let owner = name.map_or(BlockOwner::Nothing, BlockOwner::Item);
            self.collect_blocks(mod_id, &owner, item.blocks);
            match item.kind {
                ItemKind::Derives(decl) => {
                    self.derive_from((mod_id, item.span), *decl, item.attrs.into_vec());
                }
                ItemKind::Adt(decl) => {
                    self.declare_adt((mod_id, item.span), *decl, item.attrs.into_vec(), by);
                }
                ItemKind::TypeAlias(alias) => {
                    let gid = GenericTypeId(self.generic_types.len() as u32);
                    self.declare_name(mod_id, &alias.name, TypeName::Alias(gid), by);
                    self.generic_types.push(Rc::new(GenericTypeTemplate {
                        mod_id,
                        span: item.span,
                        name: alias.name,
                        generics: alias.generics,
                        repr: Repr::default(),
                        kind: GenericTypeKind::Alias {
                            ty: alias.ty,
                            where_clause: alias.where_clause,
                        },
                    }));
                }
                ItemKind::Const(c) => {
                    let name = c.name.clone();
                    let id = self.constants.declare(mod_id, *c);
                    if name != "_" {
                        self.declare_name(mod_id, &name, ValueName::Const(id), by);
                    }
                }
                ItemKind::Static(s) => {
                    let gid = GlobalId(self.globals.len() as u32);
                    let placement = self.placement(&item.attrs, s.span);
                    let placement = placement.unwrap_or_else(|e| {
                        self.errors.push(e);
                        Placement::Data
                    });
                    let path = &self.modules[mod_id].path_prefix;
                    let def = HirGlobalDef::Here {
                        link_name: self.link_name(path, &s.name, &item.attrs),
                        is_used: has_attr(&item.attrs, "used"),
                        placement,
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
                    self.declare_name(mod_id, &s.name, ValueName::Static(gid), by);
                    self.constants.declare_static(gid, mod_id, *s);
                    for _ in item.attrs.iter().filter(|a| a.path == ["global_allocator"]) {
                        self.declare_allocator(gid, item.span);
                    }
                }
                ItemKind::Fn(f) => {
                    let gid = GenericFnId(self.generic_fns.len() as u32);
                    let role = self.role_of(mod_id, &f, &item.attrs);
                    self.roles.extend(role.map(|role| (gid, role)));
                    let to = ValueName::Fn(Def::Free(gid));
                    self.declare_name(mod_id, &f.name, to, by);
                    self.generic_fns.push(GenericFnTemplate {
                        mod_id,
                        name: f.name.clone(),
                        decl: *f,
                        attrs: item.attrs.into_vec(),
                    });
                }
                ItemKind::ExternBlock(eb) => {
                    self.check_extern_block(&eb);
                    self.collect_extern_block(mod_id, *eb);
                }
                ItemKind::Trait(tr) => {
                    let id = TraitId(self.traits.len() as u32);
                    self.declare_name(mod_id, &tr.name, TypeName::Trait(id), by);
                    if by.is_restricted() && self.sources.origin(item.span) != Origin::Library {
                        self.tys.hidden.traits.insert(id);
                    }
                    let decl = Rc::from(tr);
                    self.traits.push(TraitTemplate { mod_id, decl });
                }
                ItemKind::ExternCrate(ec) => {
                    let ExternCrateDecl { name, alias } = &*ec;
                    let bind = String::from(ec.binds());
                    let is_root = mod_id == self.modules[mod_id].crate_root;
                    let is_made = item.within != ExpansionId::default();
                    if is_root && is_made && alias.is_some() && self.knows_crate(&bind, mod_id) {
                        let message = "macro-expanded `extern crate` items cannot shadow names \
                                       passed with `--extern`";
                        self.errors
                            .push(RustError::new(Phase::Sema, item.span, message));
                    }
                    if name == "std" && !has_std(self.config.target) {
                        let of = Rc::clone(self.crate_of(mod_id));
                        self.errors.push(self.missing_std(item.span, &of.name));
                        continue;
                    }
                    self.has_std |= name == "std";
                    let std = ["core", "alloc", "std"].contains(&name.as_str());
                    let found = match name.as_str() {
                        "self" => Some(self.modules[mod_id].crate_root),
                        _ => self.resolve_extern_crate(mod_id, name),
                    };
                    let Some(em) = found.or(self.core_mod_id.filter(|_| std)) else {
                        continue;
                    };
                    if is_root {
                        let names = self.extern_names.entry(mod_id).or_default();
                        names.roots.insert(bind.clone(), em);
                    }
                    self.declare_name(mod_id, &bind, TypeName::Module(em), by);
                }
                ItemKind::Impl(mut imp) => {
                    let ty = imp.target.head_text();
                    let of_trait = imp.trait_path.as_ref().map(|(path, _)| path.clone());
                    for member in &mut imp.items {
                        let blocks = core::mem::take(&mut member.blocks);
                        let (ty, of_trait) = (ty.clone(), of_trait.clone());
                        let name = member.kind.name().unwrap_or_default().into();
                        let owner = BlockOwner::Method { ty, of_trait, name };
                        self.collect_blocks(mod_id, &owner, blocks);
                    }
                    let block = *imp;
                    self.pending_impls.push(PendingImpl { mod_id, block });
                }
                ItemKind::Mod(m) => {
                    let ModDecl { name, items } = *m;
                    let prefix = if self.modules[mod_id].path_prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{}::{name}", self.modules[mod_id].path_prefix)
                    };
                    let sub_id = self.modules.len();
                    let outer = &self.modules[mod_id];
                    let (crate_root, has_no_prelude) = (outer.crate_root, outer.has_no_prelude);
                    self.modules.push(ModuleScope {
                        path_prefix: prefix,
                        crate_root,
                        parent: Some(mod_id),
                        has_no_prelude: has_no_prelude
                            || has_attr(&item.attrs, "no_implicit_prelude"),
                        ..Default::default()
                    });
                    self.declare_name(mod_id, &name, TypeName::Module(sub_id), by);
                    self.collect_module_items(sub_id, items);
                }
                ItemKind::Use(tree) => {
                    self.declare_imports(mod_id, &tree, by);
                }
                ItemKind::GlobalAsm(asm) => {
                    self.pending_global_asms.push(PendingGlobalAsm {
                        mod_id,
                        asm: Rc::from(asm),
                    });
                }
            }
        }
    }

    /// Declares the items of an `extern` block. The first library is the one they are looked for in.
    fn collect_extern_block(&mut self, mod_id: usize, block: ExternBlock) {
        let krate = self.modules[mod_id].crate_root;
        let links = block.links.into_iter();
        let is_std = self.sources.origin(block.span) == Origin::Library;
        let links = links.map(|link| match is_std {
            true => self.native_links.of_std(link),
            false => self.native_links.of_attribute(krate, link),
        });
        let links: Vec<_> = links.collect();
        let wasm_module: Option<Arc<str>> = block.wasm_module.map(Arc::from);
        for item in block.items {
            let by = self.declared(mod_id, &item.attrs, item.decl);
            let import = |name: &str| Import {
                symbol: self.foreign_symbol(name, &item.attrs),
                library: links.first().cloned(),
                wasm_module: wasm_module.clone(),
                ordinal: item.ordinal,
            };
            match item.kind {
                ForeignKind::Fn(f) => {
                    let id = ExternFnId(self.extern_fns.len() as u32);
                    self.extern_fns.push(HirExternFn {
                        id,
                        name: f.name.clone(),
                        import: import(&f.name),
                        params: Vec::new(),
                        ret: TY_UNIT,
                        call: f.call,
                        is_tracked: has_attr(&item.attrs, "track_caller"),
                        is_system: self.sources.origin(f.span) == Origin::Library,
                    });
                    let to = ValueName::Fn(Def::Extern(id));
                    self.declare_name(mod_id, &f.name, to, by);
                    self.extern_decls.push((mod_id, Rc::new(*f)));
                }
                ForeignKind::Static(s) => {
                    let id = GlobalId(self.globals.len() as u32);
                    let import = import(&s.name);
                    self.globals.push(HirGlobal {
                        id,
                        name: s.name.clone(),
                        ty: TY_UNIT,
                        is_mut: s.is_mut,
                        is_thread_local: has_attr(&item.attrs, "thread_local"),
                        is_made: false,
                        def: HirGlobalDef::Extern(import),
                        span: s.span,
                    });
                    self.declare_name(mod_id, &s.name, ValueName::Static(id), by);
                    self.constants.declare_static(id, mod_id, *s);
                }
                ForeignKind::Type(name) => {
                    let at = (mod_id, item.span);
                    self.declare_foreign_type(at, name, item.attrs.into_vec(), by);
                }
            }
        }
    }

    /// Whoever writes an `extern` block vouches for it with `unsafe` (Reference,
    /// `items.extern.edition2024`).
    fn check_extern_block(&mut self, block: &ExternBlock) {
        if block.is_unsafe {
            return;
        }
        let mut error = |span: Span, message: &str| {
            self.errors.push(RustError::new(Phase::Sema, span, message));
        };
        if block.span.edition() >= Edition::E2024 {
            error(block.span, "extern blocks must be unsafe");
        }
        for span in block
            .items
            .iter()
            .filter(|i| i.is_qualified)
            .map(|i| i.span)
        {
            let message = "items in `extern` blocks without an `unsafe` qualifier cannot have \
                           safety qualifiers";
            error(span, message);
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
                krate: self.crate_with(mod_id),
                trait_id,
                block: Rc::new(block),
            });
        }
        self.synthesize_all_derived_impls();
    }
}
