//! The items of a program. Names are bound once. What an item is, such as the signature of a
//! function, the fields of a type, or the value of a constant, is computed when something asks
//! for it.

use super::derive::{block_of, call_expr, path_expr, path_ty};
use super::generics::{GenericFnId, GenericFnTemplate};
use super::resolve::{attr_str, has_attr};
use super::typeck::defs::{Def, Res, Scope};
use super::typeck::lower::Lower;
use super::typeck::ty::{Arg, Args, TraitRef};
use super::*;

/// What the program needs a function for, whether or not another one refers to it.
#[derive(Debug, Clone)]
pub(crate) enum Role {
    PanicHandler,
    Test {
        name: String,
        should_panic: bool,
        ignored: bool,
    },
}

fn is_exported(attrs: &[Attr]) -> bool {
    has_attr(attrs, "no_mangle") || attr_str(attrs, "export_name").is_some()
}

impl Sema {
    /// Binds the names of the collected items, lays out the declared types, and makes the
    /// functions and statics that the program has in any case.
    pub(super) fn declare_program(&mut self) {
        self.resolve_uses();
        self.populate_core_ids();
        self.register_trait_impls();
        self.log_phase("names");
        while let Some(id) = self.pending_types.pop_first() {
            let errors = self.complete_type(id);
            self.errors.extend(errors);
        }
        self.types.lay_out_open();
        self.layouts_resolved = true;
        let mut endless = self.check_recursive_types();
        if endless.is_empty() {
            endless.extend(self.check_circles().err());
        }
        self.errors.extend(endless);
        self.log_phase("layouts");
        if self.errors.is_empty() {
            self.declare_extern_fns();
            let roots = self.instantiate_roots();
            self.errors.extend(roots.err());
        }
        self.log_phase("roots");
        self.lower_global_asms();
        self.resolve_global_allocator();
    }

    /// Gives the declared type `id` its fields.
    fn complete_type(&mut self, id: TypeId) -> Vec<RustError> {
        let (parts, errors) = self.plain_parts(id);
        self.types.complete(id, parts);
        errors
    }

    /// Makes sure that the layout of `ty` is known. It is not if it depends on the constant for
    /// which it is asked.
    pub(crate) fn demand_layout(&mut self, ty: TypeId, span: Span) -> Res<()> {
        while !self.types.lay_out(ty) {
            // The old checker completes the types in rounds.
            let part = self.types.unknown_part(ty).filter(|_| crate::rust::next());
            let Some(part) = part.filter(|part| self.pending_types.remove(part)) else {
                return Err(self.unknown_size(ty, span));
            };
            let mut errors = self.complete_type(part);
            if !errors.is_empty() {
                return Err(errors.swap_remove(0));
            }
        }
        Ok(())
    }

    /// The type that `te` writes in a declaration without type parameters.
    pub(crate) fn declared_type(
        &mut self,
        te: &TypeExpr,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Res<TypeId> {
        let scope = Rc::new(Scope {
            mod_id,
            self_ty: self_ty.map(|t| self.ty_of(t)),
            ..Scope::default()
        });
        let ty = Lower::new(self, &scope).ty(te)?;
        let ty = self.concrete(ty)?;
        self.type_id_of(ty).map_err(|e| e.or_at(te.span))
    }

    fn declare_extern_fns(&mut self) {
        for i in 0..self.extern_decls.len() {
            let def = self.def_id(Def::Extern(ExternFnId(i as u32)));
            match self.fn_types(def, &Args::default()) {
                Ok((params, ret)) => {
                    let sig = &mut self.extern_fns[i];
                    (sig.params, sig.ret) = (params, ret);
                }
                Err(e) => {
                    let span = self.extern_decls[i].1.span;
                    self.errors.push(e.or_at(span));
                }
            }
        }
    }

    /// The function `def`, which has no type parameters.
    fn plain_instance(&mut self, def: Def) -> Res<FnId> {
        let id = self.def_id(def);
        let made = self.fn_instance(id, &Args::default());
        made.map_err(|e| e.or_at(self.item_name(def).1))
    }

    /// The function `name` of the module `module` of the library.
    pub(crate) fn library_fn(&mut self, module: &str, name: &str) -> Res<Option<FnId>> {
        let module = self.core_module(module).map(|m| &self.modules[m]);
        let found = module.and_then(|m| m.generic_fns.get(name).copied());
        found.map(|f| self.plain_instance(Def::Free(f))).transpose()
    }

    /// Whether `id` is the function `name` of the module `module` of the library.
    pub(crate) fn is_library_fn(&self, id: FnId, module: &str, name: &str) -> bool {
        let Some((def, _)) = self.defs.instances.keys.get(&id) else {
            return false;
        };
        let module = self.core_module(module).map(|m| &self.modules[m]);
        let found = module.and_then(|m| m.generic_fns.get(name).copied());
        found.is_some_and(|f| self.def(*def) == Def::Free(f))
    }

    fn instantiate_roots(&mut self) -> Res<()> {
        for (f, role) in core::mem::take(&mut self.roles) {
            let id = self.plain_instance(Def::Free(f))?;
            match role {
                Role::PanicHandler => self.panic_handler = Some(id),
                Role::Test {
                    name,
                    should_panic,
                    ignored,
                } => {
                    let fn_id = match self.fn_sigs[id.0 as usize].ret {
                        TY_UNIT => id,
                        _ => self.start_of(f)?,
                    };
                    self.tests.push(HirTest {
                        name,
                        fn_id,
                        should_panic,
                        ignored,
                    });
                }
            }
        }
        self.declare_main()?;
        for def in self.functions_without_users() {
            self.plain_instance(def)?;
        }
        for check in Check::ALL {
            if let Some(id) = self.library_fn("panicking", check.function().0)? {
                self.checks.insert(check, id);
            }
        }
        self.try_unwind = self.library_fn("panic", "$badc_try_unwind")?;
        let env = self.core_module("env").map(|m| &self.modules[m].statics);
        self.args = env.and_then(|s| {
            let id = |name: &str| s.get(name).map(|&(id, _)| id);
            Some([id("$badc_rs_argc")?, id("$badc_rs_argv")?])
        });
        let roots = self.globals.iter().filter(|g| g.is_root()).map(|g| g.id);
        let roots: Vec<GlobalId> = roots.chain(self.args.into_iter().flatten()).collect();
        roots.into_iter().try_for_each(|id| self.use_static(id))
    }

    /// The functions that the program has although nothing in it refers to them: the exported
    /// ones, and all of the crate if that is a library.
    fn functions_without_users(&self) -> Vec<Def> {
        let is_library = self.entry_fn.is_none()
            && !self.config.test_mode
            && !self.config.freestanding
            && self.panic_handler.is_none();
        let is_root = |mod_id: usize, attrs: &[Attr]| {
            is_exported(attrs) || is_library && self.modules[mod_id].crate_root == 0
        };
        let is_plain = |f: &FnDecl| f.generics.is_empty() && f.body.is_some();
        let mut found = Vec::new();
        for (i, f) in self.generic_fns.iter().enumerate() {
            if is_plain(&f.decl) && is_root(f.mod_id, &f.attrs) {
                found.push(Def::Free(GenericFnId(i as u32)));
            }
        }
        let mut of_impl = |mod_id, block: &ImplBlock, def: &dyn Fn(u32) -> Def| {
            for (k, item) in block.items.iter().enumerate() {
                if let ItemKind::Fn(f) = &item.kind
                    && block.generics.is_empty()
                    && is_plain(f)
                    && is_root(mod_id, &item.attrs)
                {
                    found.push(def(k as u32));
                }
            }
        };
        for (i, imp) in self.generic_impls.iter().enumerate() {
            of_impl(imp.mod_id, &imp.block, &|k| Def::Inherent(i, k));
        }
        for (i, imp) in self.trait_impls.iter().enumerate() {
            of_impl(imp.mod_id, &imp.block, &|k| Def::ImplItem(i, k));
        }
        found
    }

    /// Makes a function that passes `main` to `lang_start` the entry: `main` may return any type
    /// that implements `Termination`. An exported `main` is the entry itself.
    fn declare_main(&mut self) -> Res<()> {
        let Some(&main) = self.modules[0].generic_fns.get("main") else {
            return Ok(());
        };
        let f = &self.generic_fns[main.0 as usize];
        if !f.decl.generics.is_empty() {
            let message = "`main` function is not allowed to have generic parameters";
            return Err(RustError::new(Phase::Sema, f.decl.span, message));
        }
        let is_entry = self.config.test_mode || is_exported(&f.attrs);
        self.entry_fn = if is_entry {
            Some(self.plain_instance(Def::Free(main))?)
        } else if f.decl.params.is_empty() {
            Some(self.start_of(main)?)
        } else {
            None
        };
        Ok(())
    }

    /// `fn() -> i32 { lang_start(f) }`
    fn start_of(&mut self, f: GenericFnId) -> Res<FnId> {
        let def = self.def_id(Def::Free(f));
        let ret = self.def_info(def)?.sig.ret;
        let GenericFnTemplate { mod_id, decl, .. } = self.generic_fns[f.0 as usize].clone();
        let (name, span) = (decl.name, decl.span);
        if let Some(trait_id) = self.core_trait_id("process", "Termination") {
            let args = Rc::new([Arg::Ty(ret)]);
            if self.provider(&TraitRef { trait_id, args }).is_err() {
                let ret = self.show_ty(ret);
                let message = format!("`{name}` has invalid return type `{ret}`");
                return Err(RustError::new(Phase::Sema, span, message));
            }
        }
        let mut start = path_expr(&["", "core", "rt", "lang_start"]);
        let mut argument = path_expr(&["self", &name]);
        (start.span, argument.span) = (span, span);
        let mut call = call_expr(start, vec![argument]);
        call.span = span;
        let decl = FnDecl {
            name: format!("start_{name}"),
            generics: Vec::new(),
            where_clause: Vec::new(),
            where_assoc_bounds: Vec::new(),
            where_trait_bounds: Vec::new(),
            is_unsafe: false,
            is_const: false,
            abi: None,
            params: Rc::new([]),
            is_variadic: false,
            ret: Some(path_ty(&["i32"])),
            body: Some(Rc::new(block_of(Vec::new(), Some(call)))),
            span,
        };
        let id = GenericFnId(self.generic_fns.len() as u32);
        self.generic_fns.push(GenericFnTemplate {
            mod_id,
            name: decl.name.clone(),
            decl,
            attrs: Vec::new(),
        });
        self.plain_instance(Def::Free(id))
    }
}
