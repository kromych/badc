//! The items of a program. Names are bound once. What an item is, such as the signature of a
//! function, the fields of a type, or the value of a constant, is computed when something asks
//! for it.

use super::derive::{block_of, call_expr, path_expr, path_ty};
use super::generics::{GenericFnId, GenericFnTemplate};
use super::resolve::attr_str;
use super::scope::ValueName;
use super::testing::TestCase;
use super::typeck::defs::{Def, DefId, Res};
use super::typeck::instance::FnSource;
use super::typeck::ty::{AdtId, Arg, Args, TraitRef, TyKind};
use super::*;
use crate::rust::call_kind::CallKind;
use crate::rust::macro_names::MacroKind;
use crate::rust::target_features::TargetFeatures;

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
        self.errors.extend(self.import_errors(true));
        self.register_trait_impls();
        self.log_phase("names");
        let endless = self.check_recursive_types();
        self.errors.extend(endless);
        if self.errors.is_empty() {
            self.declare_extern_fns();
            let roots = self.instantiate_roots();
            self.errors.extend(roots.err());
        }
        self.log_phase("roots");
        self.lower_global_asms();
        let allocator = self.check_allocator();
        self.errors.extend(allocator.err());
    }

    /// Notes a static with `#[global_allocator]`. That of the library is for programs without one.
    pub(super) fn declare_allocator(&mut self, id: GlobalId, span: Span) {
        let is_library = |s: &Self, id: GlobalId| {
            let span = s.globals[id.0 as usize].span;
            s.sources.origin(span) == Origin::Library
        };
        match self.allocator {
            Some(first) if !is_library(self, first) => {
                if !is_library(self, id) {
                    let message = "cannot define multiple global allocators";
                    self.errors.push(RustError::new(Phase::Sema, span, message));
                }
            }
            _ => self.allocator = Some(id),
        }
    }

    /// The type of the allocator has to implement `GlobalAlloc`.
    fn check_allocator(&mut self) -> Res<()> {
        let Some(id) = self.allocator else {
            return Ok(());
        };
        self.use_static(id)?;
        let ty = self.globals[id.0 as usize].ty;
        let method = self.core_method_of(("alloc", "GlobalAlloc", "alloc"), ty);
        let at = self.constants.static_item(id).1.ty.span;
        method.map(|_| ()).map_err(|e| RustError { span: at, ..e })
    }

    /// Makes sure that the layout of `ty` is known. The parts of types get computed for it as
    /// far as it depends on them. It has none if it depends on the constant that asks for it.
    /// A future that the type contains has its function lowered, which tells what the future
    /// keeps while it waits.
    pub(crate) fn demand_layout(&mut self, ty: TypeId, span: Span) -> Res<()> {
        self.find_missing(ty, span, true)?;
        self.check_size(ty, span)
    }

    /// Makes sure that the parts of `ty` are known, and those of the types that it contains by
    /// value. Its size is not known if it contains a future.
    pub(crate) fn demand_parts(&mut self, ty: TypeId, span: Span) -> Res<()> {
        match self.types.has_parts(ty) {
            true => Ok(()),
            false => self.find_missing(ty, span, false),
        }
    }

    /// The error for a value or a place of a type that is too big. Pointers to one, and other
    /// uses of its name, are allowed.
    pub(crate) fn check_size(&self, ty: TypeId, span: Span) -> Res<()> {
        if !self.types.is_too_big(ty) {
            return Ok(());
        }
        let name = self.types.type_name(ty);
        let message =
            format!("values of the type `{name}` are too big for the target architecture");
        Err(RustError::new(Phase::Sema, span, message))
    }

    fn find_missing(&mut self, ty: TypeId, span: Span, needs_size: bool) -> Res<()> {
        while let Err(missing) = self.types.lay_out(ty) {
            match missing {
                Missing::Metadata(of) => {
                    let of_ty = self.ty_of(of);
                    let metadata = self.in_instance(|cx| cx.metadata(of_ty))?;
                    self.types.set_metadata(of, metadata);
                }
                Missing::Frame(of) if needs_size => {
                    self.find_frame(of).map_err(|e| e.or_at(span))?;
                }
                Missing::Frame(_) => break,
                Missing::Parts(of) => {
                    let cycle = |s: &Self| {
                        let name = s.types.type_name(ty);
                        let message = format!(
                            "cycle detected when evaluating type-level constant: the size of `{name}` depends on it"
                        );
                        RustError::new(Phase::Sema, span, message)
                    };
                    let complete = |s: &mut Self| {
                        let parts = s.parts_of(of)?;
                        s.types.complete(of, parts);
                        Ok(())
                    };
                    self.query(|s| &mut s.type_parts, of, cycle, complete)?;
                }
            }
        }
        self.check_circles()
    }

    /// Lays out the types of this crate that have no parameters, used or not. Those of other
    /// crates get their layouts when something needs them.
    pub(crate) fn lay_out_own_types(&mut self) -> Vec<RustError> {
        let mut own: Vec<TypeId> = self.plain_types.keys().copied().collect();
        own.retain(|&id| self.is_own(AdtId::Plain(id)));
        own.sort_unstable();
        let lay_out = |id| {
            // The bounds of a type with lifetimes need not hold, if nothing uses the type.
            let preds = self.adt_preds(AdtId::Plain(id))?;
            match self.can_hold(&preds, &[])? {
                true => self.find_missing(id, Span::DUMMY, true),
                false => Ok(()),
            }
        };
        let results = own.into_iter().map(lay_out);
        results.filter_map(Result::err).collect()
    }

    /// Lays out the types that are only named, which gives others their names. What follows can
    /// then rely on the layout of every type of which the program has a value.
    pub(super) fn lay_out_named_types(&mut self) {
        let first = self.types.len();
        // The type for which each later one got its name.
        let mut named_by: Vec<TypeId> = Vec::new();
        let mut next = 0;
        while next < self.types.len() {
            let id = TypeId(next as u32);
            next += 1;
            let above = core::iter::successors(Some(id), |id| {
                let later = (id.0 as usize).checked_sub(first)?;
                named_by.get(later).copied()
            });
            if !self.is_endless(&above.collect::<Vec<_>>()) {
                let _ = self.find_missing(id, Span::DUMMY, false);
            }
            named_by.resize(self.types.len() - first, id);
        }
    }

    /// Whether the first of `types`, each of which leads to the one before it, is a larger
    /// instance of an item than another one of them. Then larger ones can follow without end.
    fn is_endless(&mut self, types: &[TypeId]) -> bool {
        let Some(&(item, _)) = self.mono_type_origin.get(&types[0]) else {
            return false;
        };
        let own = self.ty_of(types[0]);
        let nesting = self.tys.nesting(own);
        types[1..].iter().any(|&of| {
            let is_same = matches!(self.mono_type_origin.get(&of), Some((i, _)) if *i == item);
            let of = self.ty_of(of);
            is_same && self.tys.nesting(of) < nesting
        })
    }

    fn declare_extern_fns(&mut self) {
        for i in 0..self.extern_decls.len() {
            let def = self.def_id(Def::Extern(ExternFnId(i as u32)));
            match self.fn_types(def, &Args::default()) {
                Ok((mut params, ret)) => {
                    if self.extern_fns[i].is_tracked {
                        params.push(self.location_ref());
                    }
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
        let Some(FnSource::Item(def, _)) = self.defs.instances.sources.get(&id) else {
            return false;
        };
        self.is_library_item(*def, module, name)
    }

    /// Whether `def` is the function `name` of the module `module` of the library.
    pub(crate) fn is_library_item(&self, def: DefId, module: &str, name: &str) -> bool {
        self.library_name(module, name) == Some(ValueName::Fn(self.def(def)))
    }

    fn instantiate_roots(&mut self) -> Res<()> {
        let mut tests = Vec::new();
        for (f, role) in core::mem::take(&mut self.roles) {
            match role {
                Role::PanicHandler => self.declare_panic_handler(f)?,
                Role::Test(test) => tests.push((f, test)),
            }
        }
        self.check_macro_functions()?;
        match self.config.test_mode {
            true => self.declare_test_main(tests)?,
            false => self.declare_main()?,
        }
        for def in self.functions_without_users() {
            // Nothing can call one whose bounds do not hold.
            let id = self.def_id(def);
            if self
                .def_info(id)
                .is_ok_and(|info| self.all_hold(&info.preds))
            {
                let f = self.plain_instance(def)?;
                self.requests.without_users.push(f);
            }
        }
        for check in Check::ALL {
            if let Some(id) = self.library_fn("panicking", check.function().0)? {
                self.checks.insert(check, id);
            }
        }
        self.unwind = self.unwind_fns()?;
        self.frames = self.frame_fns()?;
        let of_env = |name: &str| match self.library_name("env", name) {
            Some(ValueName::Static(id)) => Some(id),
            _ => None,
        };
        self.args = of_env("$badc_rs_argc")
            .zip(of_env("$badc_rs_argv"))
            .map(<[_; 2]>::from);
        let roots = self.statics_without_users().into_iter();
        let mut roots = roots.chain(self.args.into_iter().flatten());
        roots.try_for_each(|id| self.use_static(id))
    }

    /// Makes `f` the function that panics call (Reference, `panic.panic_handler`).
    fn declare_panic_handler(&mut self, f: GenericFnId) -> Res<()> {
        let id = self.def_id(Def::Free(f));
        let decl = &self.generic_fns[f.0 as usize].decl;
        let (span, is_generic) = (decl.span, !decl.generics.is_empty());
        let error = |message: &str| Err(RustError::new(Phase::Sema, span, message));
        if self.panic_handler.is_some() || self.has_std {
            return error("found duplicate lang item `panic_impl`");
        }
        if is_generic {
            return error("`#[panic_handler]` function should have no type parameters");
        }
        let Some(ValueName::Fn(of_core)) = self.library_name("panicking", "$handler") else {
            return error("missing the type of a panic handler");
        };
        let of_core = self.def_id(of_core);
        // The runtime vouches for the calls of an `unsafe` one.
        let [own, wanted] = [id, of_core].map(|def| {
            let item = self.tys.mk(TyKind::FnDef(def, Args::default()));
            let pointer = self.in_instance(|cx| Ok(cx.fn_ptr_of(item))).ok()??;
            let TyKind::FnPtr(pointer) = self.tys.kind(pointer) else {
                return None;
            };
            let mut pointer = Rc::clone(pointer);
            Rc::make_mut(&mut pointer).call.is_unsafe = false;
            Some(self.tys.mk(TyKind::FnPtr(pointer)))
        });
        match (own, wanted) {
            (Some(own), Some(wanted)) if own.is(wanted) => {
                self.panic_handler = Some(self.plain_instance(Def::Free(f))?);
                Ok(())
            }
            _ => error("`#[panic_handler]` function has wrong type"),
        }
    }

    /// The functions of the library for panics that run cleanups, if the program has them. Only
    /// the handler of `std` unwinds.
    fn unwind_fns(&mut self) -> Res<Option<HirUnwind>> {
        if !self.config.unwinds || self.panic_handler.is_some() {
            return Ok(None);
        }
        let mut of = |module, name| self.library_fn(module, name);
        let (enter, resume) = (of("$unwind", "enter")?, of("$unwind", "resume")?);
        let cannot_unwind = of("panicking", "panic_cannot_unwind")?;
        let all = enter.zip(resume).zip(cannot_unwind);
        Ok(all.map(|((enter, resume), cannot_unwind)| HirUnwind {
            enter,
            resume,
            cannot_unwind,
        }))
    }

    /// The functions of the library that find the frames of the program, if it has them.
    fn frame_fns(&mut self) -> Res<Option<HirFrames>> {
        let table = self.library_fn("$frames", "table")?;
        let save = self.library_fn("$frames", "save")?;
        Ok(table.zip(save).map(|(table, save)| HirFrames {
            table,
            save,
            names: BTreeMap::new(),
        }))
    }

    /// Whether nothing starts the crate, so that other programs use its functions and statics.
    fn has_no_entry(&self) -> bool {
        self.entry_fn.is_none()
            && !self.config.test_mode
            && !self.config.freestanding
            && self.panic_handler.is_none()
    }

    /// The statics that the program has although nothing in it refers to them: the exported ones,
    /// those with `#[used]`, and all of the crate if that is a library.
    fn statics_without_users(&self) -> Vec<GlobalId> {
        let is_library = self.has_no_entry();
        let is_own = |id| {
            let module = self.constants.module_of_static(id);
            module.is_some_and(|m| self.modules[m].crate_root == 0)
        };
        let found = self.globals.iter();
        let found = found.filter(|g| g.is_root() || is_library && !g.is_extern() && is_own(g.id));
        found.map(|g| g.id).collect()
    }

    /// The functions that the program has although nothing in it refers to them: the exported
    /// ones, and all of the crate if that is a library.
    fn functions_without_users(&self) -> Vec<Def> {
        let is_library = self.has_no_entry();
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

    /// Makes a function that passes `main` to `lang_start` the entry: `main` takes nothing and may
    /// return any type that implements `Termination` (Reference, `crate.main.restriction`). An
    /// exported `main` is the entry itself.
    fn declare_main(&mut self) -> Res<()> {
        let path = ["crate", "main"].map(String::from);
        let Some(ValueName::Fn(Def::Free(main))) = self.name_if_usable(&path, 0) else {
            return Ok(());
        };
        if self.crates.get(&0).is_some_and(|krate| krate.is_no_main) {
            return Ok(());
        }
        let f = &self.generic_fns[main.0 as usize];
        let generics = &f.decl.generics;
        let excess = if !generics.is_empty() || !generics.lifetimes.is_empty() {
            Some("generic parameters")
        } else if !f.decl.where_clause.is_empty() {
            Some("a `where` clause")
        } else if !f.decl.features.is_empty() {
            Some("`#[target_feature]`")
        } else {
            None
        };
        if let Some(what) = excess {
            let message = format!("`main` function is not allowed to have {what}");
            return Err(RustError::new(Phase::Sema, f.decl.span, message));
        }
        if let Some(attr) = f.attrs.iter().find(|a| a.path == ["track_caller"]) {
            let message = "`main` function is not allowed to be `#[track_caller]`";
            return Err(RustError::new(Phase::Sema, attr.span, message));
        }
        let (mod_id, name, span) = (f.mod_id, f.decl.name.clone(), f.decl.span);
        self.entry_fn = Some(if is_exported(&f.attrs) {
            self.plain_instance(Def::Free(main))?
        } else if !f.decl.params.is_empty() || f.decl.call != CallKind::default() {
            let message = format!("`{name}` function has wrong type");
            return Err(RustError::new(Phase::Sema, span, message));
        } else {
            self.check_termination(main)?;
            let mut path = path_expr(&["self", &name]);
            path.span = span;
            let name = format!("{}start_{name}", crate::rust::names::MARK);
            self.started(mod_id, name, path)?
        });
        Ok(())
    }

    /// The function of a macro takes and returns the token streams that its kind has (Reference,
    /// `macro.proc`).
    fn check_macro_functions(&mut self) -> Res<()> {
        let is_macro = |f: &GenericFnTemplate| f.attrs.iter().find_map(MacroKind::of_function);
        let macros = self.generic_fns.iter().enumerate();
        let macros = macros.filter_map(|(i, f)| Some((GenericFnId(i as u32), is_macro(f)?)));
        let macros: Vec<(GenericFnId, MacroKind)> = macros.collect();
        if macros.is_empty() {
            return Ok(());
        }
        let Some(stream) = self.core_adt("proc_macro", "TokenStream") else {
            return Ok(());
        };
        for (f, kind) in macros {
            let (what, takes) = match kind {
                MacroKind::Bang => ("function-like", "TokenStream"),
                MacroKind::Derive => ("derive", "TokenStream"),
                MacroKind::Attr => ("attribute", "TokenStream, TokenStream"),
            };
            let def = self.def_id(Def::Free(f));
            let is_plain = self.def_info(def)?.sig.call == CallKind::default();
            let stream = self.tys.adt(stream, Vec::new());
            let params = vec![stream; takes.split(',').count()];
            if !(is_plain && self.has_instance(def, &params, stream)?) {
                let decl = &self.generic_fns[f.0 as usize].decl;
                let message = format!(
                    "{what} proc macro has incorrect signature: its type has to be \
                     `fn({takes}) -> TokenStream`"
                );
                let error = RustError::new(Phase::Sema, decl.span, message);
                self.errors.push(error);
            }
        }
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
            generics: GenericParams::default(),
            where_clause: WhereClause::default(),
            call: CallKind::default(),
            is_const: false,
            params: Rc::new([]),
            ret: Some(path_ty(&["i32"])),
            body: Some(block_of(Vec::new(), Some(call)).into()),
            span,
            unstable: None,
            unstable_in_constants: None,
            features: TargetFeatures::default(),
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
