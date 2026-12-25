//! The items of a program. Names are bound once. What an item is, such as the signature of a
//! function, the fields of a type, or the value of a constant, is computed when something asks
//! for it.

use super::derive::{block_of, call_expr, path_expr, path_ty};
use super::generics::{GenericFnId, GenericFnTemplate};
use super::resolve::{attr_str, has_attr};
use super::scope::ValueName;
use super::testing::TestCase;
use super::typeck::defs::{Def, Res, Scope};
use super::typeck::lower::Lower;
use super::typeck::ty::{AdtId, Arg, Args, TraitRef};
use super::*;

/// What the program needs a function for, whether or not another one refers to it.
#[derive(Debug, Clone)]
pub(crate) enum Role {
    PanicHandler,
    Test(TestCase),
}

fn is_exported(attrs: &[Attr]) -> bool {
    has_attr(attrs, "no_mangle") || attr_str(attrs, "export_name").is_some()
}

impl Sema {
    /// Binds the names of the collected items, lays out the declared types, and makes the
    /// functions and statics that the program has in any case.
    pub(super) fn declare_program(&mut self) {
        self.resolve_imports();
        self.register_trait_impls();
        self.log_phase("names");
        // Those of other crates get their fields when something needs them.
        let mut own = self.pending_types.clone();
        own.retain(|&id| self.is_own(AdtId::Plain(id)));
        for id in own {
            let result = self.demand_type(id);
            self.errors.extend(result.err());
        }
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
        let allocator = self.resolve_global_allocator();
        self.errors.extend(allocator.err());
    }

    /// Gives the declared type `id` its fields if it does not have them.
    pub(crate) fn demand_type(&mut self, id: TypeId) -> Res<()> {
        if !self.pending_types.remove(&id) {
            return Ok(());
        }
        self.types.expect(id);
        let (parts, mut errors) = self.plain_parts(id);
        self.types.complete(id, parts);
        // One error is enough for a type that something needs.
        let first = (!errors.is_empty()).then(|| errors.swap_remove(0));
        self.errors.extend(errors);
        match first {
            Some(e) => Err(e),
            None if self.layouts_resolved => self.check_circles(),
            None => Ok(()),
        }
    }

    /// Makes sure that the layout of `ty` is known. It is not if it depends on the constant for
    /// which it is asked.
    pub(crate) fn demand_layout(&mut self, ty: TypeId, span: Span) -> Res<()> {
        while !self.types.lay_out(ty) {
            let part = self.types.unknown_part(ty);
            let Some(part) = part.filter(|part| self.pending_types.contains(part)) else {
                let name = self.types.type_name(ty);
                let message = format!(
                    "cycle detected when evaluating type-level constant: the size of `{name}` depends on it"
                );
                return Err(RustError::new(Phase::Sema, span, message));
            };
            self.demand_type(part)?;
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
        match self.library_name(module, name) {
            Some(ValueName::Fn(def)) => self.plain_instance(def).map(Some),
            _ => Ok(None),
        }
    }

    /// Whether `id` is the function `name` of the module `module` of the library.
    pub(crate) fn is_library_fn(&self, id: FnId, module: &str, name: &str) -> bool {
        let Some((def, _)) = self.defs.instances.keys.get(&id) else {
            return false;
        };
        self.library_name(module, name) == Some(ValueName::Fn(self.def(*def)))
    }

    fn instantiate_roots(&mut self) -> Res<()> {
        let mut tests = Vec::new();
        for (f, role) in core::mem::take(&mut self.roles) {
            match role {
                Role::PanicHandler => {
                    self.panic_handler = Some(self.plain_instance(Def::Free(f))?);
                }
                Role::Test(test) => tests.push((f, test)),
            }
        }
        match self.config.test_mode {
            true => self.declare_test_main(tests)?,
            false => self.declare_main()?,
        }
        for def in self.functions_without_users() {
            self.plain_instance(def)?;
        }
        for check in Check::ALL {
            if let Some(id) = self.library_fn("panicking", check.function().0)? {
                self.checks.insert(check, id);
            }
        }
        self.try_unwind = self.library_fn("panic", "$badc_try_unwind")?;
        let of_env = |name: &str| match self.library_name("env", name) {
            Some(ValueName::Static(id)) => Some(id),
            _ => None,
        };
        self.args = of_env("$badc_rs_argc")
            .zip(of_env("$badc_rs_argv"))
            .map(<[_; 2]>::from);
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
        let path = ["crate", "main"].map(String::from);
        let Some(ValueName::Fn(Def::Free(main))) = self.name_if_usable(&path, 0) else {
            return Ok(());
        };
        let f = &self.generic_fns[main.0 as usize];
        if !f.decl.generics.is_empty() {
            let message = "`main` function is not allowed to have generic parameters";
            return Err(RustError::new(Phase::Sema, f.decl.span, message));
        }
        let (mod_id, name, span) = (f.mod_id, f.decl.name.clone(), f.decl.span);
        self.entry_fn = if is_exported(&f.attrs) {
            Some(self.plain_instance(Def::Free(main))?)
        } else if f.decl.params.is_empty() {
            self.check_termination(main)?;
            let mut path = path_expr(&["self", &name]);
            path.span = span;
            Some(self.started(mod_id, format!("start_{name}"), path)?)
        } else {
            None
        };
        Ok(())
    }

    /// The program can end with what the function `f` returns.
    pub(super) fn check_termination(&mut self, f: GenericFnId) -> Res<()> {
        let def = self.def_id(Def::Free(f));
        let ret = self.def_info(def)?.sig.ret;
        let Some(trait_id) = self.core_trait_id("process", "Termination") else {
            return Ok(());
        };
        let args = Rc::new([Arg::Ty(ret)]);
        if self.provider(&TraitRef { trait_id, args }).is_ok() {
            return Ok(());
        }
        let ret = self.show_ty(ret);
        let decl = &self.generic_fns[f.0 as usize].decl;
        let message = format!("`{}` has invalid return type `{ret}`", decl.name);
        Err(RustError::new(Phase::Sema, decl.span, message))
    }

    /// `fn name() -> i32 { lang_start(main) }` in the module `mod_id`.
    pub(super) fn started(&mut self, mod_id: usize, name: String, main: Expr) -> Res<FnId> {
        let span = main.span;
        let mut start = path_expr(&["core", "rt", "lang_start"]);
        start.span = span;
        let mut call = call_expr(start, vec![main]);
        call.span = span;
        let decl = FnDecl {
            name,
            name_span: span,
            generics: Vec::new(),
            where_clause: Vec::new(),
            is_unsafe: false,
            is_const: false,
            abi: None,
            params: Rc::new([]),
            is_variadic: false,
            ret: Some(path_ty(&["i32"])),
            body: Some(Rc::new(block_of(Vec::new(), Some(call)))),
            span,
            unstable: None,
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
