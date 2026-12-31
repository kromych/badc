//! What the paths of expressions, struct literals, and patterns name.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::constant::ConstId;
use super::super::scope::{Space, TypeName, ValueName};
use super::body::*;
use super::defs::*;
use super::lower::{Given, Lower};
use super::method::Assoc;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::GlobalId;
use crate::rust::macro_names::is_in_prelude;
use crate::rust::names;
use crate::rust::span::Span;

impl Checker<'_> {
    /// The value that an expression path names, and its type.
    pub(super) fn value_path(
        &mut self,
        segs: &[String],
        args: &PathArgs,
        span: Span,
    ) -> Res<(Value, Ty)> {
        let found = self.named_value(segs, args, span)?;
        if let Value::Fn(def, args) = &found.0 {
            if segs.first().is_none_or(|s| s != names::LIBRARY) {
                self.check_feature(*def)?;
            }
            if self.lang.transmute == Some(self.sema.def(*def)) {
                self.transmutes.push((args.clone(), span));
            }
        }
        Ok(found)
    }

    fn named_value(&mut self, segs: &[String], args: &PathArgs, span: Span) -> Res<(Value, Ty)> {
        if let [name] = segs {
            if let Some(id) = self.find_local(name) {
                if !args.is_empty() {
                    return self.err("type arguments are not allowed on local variable");
                }
                let ty = self.out.locals[id.0 as usize].ty;
                return Ok((Value::Local(id), ty));
            }
            if let Some(v) = self.const_param(names::written(name))? {
                return Ok(v);
            }
            if name == "Self" {
                if !args.is_empty() {
                    return self.err("type arguments are not allowed on self constructor");
                }
                let ty = self.lower_with(|l| l.self_ty(span))?;
                let ty = self.normalize(ty);
                let TyKind::Adt(adt, args) = self.kind(ty) else {
                    return self.err("`Self` is not a struct");
                };
                return self.ctor(adt, 0, args.to_vec());
            }
        }
        let item = self.item_path(segs)?;
        if let Some(item) = item
            && !args.is_empty()
        {
            self.check_path_args(segs, item, args)?;
        }
        match item {
            Some(ValueName::Const(id)) => self.const_item(id),
            Some(ValueName::Static(id)) => self.static_item(id),
            Some(ValueName::Fn(def)) => {
                let def = self.sema.def_id(def);
                let info = self.sema.def_info(def)?;
                let list = self.fresh_args(&info.generics);
                self.complete_args(def, &list, args.ty_args())?;
                Ok(self.fn_value(def, list))
            }
            Some(ValueName::Ctor(adt, i)) => {
                let list = self.adt_args(adt, args.adt_args())?;
                let at = self.sema.sources.segment(span, segs.len() - 1);
                self.check_variant(adt, i, at)?;
                self.ctor(adt, i, list)
            }
            None => {
                let Some((name, owner)) = segs.split_last() else {
                    return self.err("an empty path");
                };
                if owner.is_empty() {
                    if self.call.is_some() && self.has_private_ctor(segs) {
                        let msg = "cannot initialize a tuple struct which contains private fields";
                        return self.err(msg);
                    }
                    if name == "_" {
                        return self.err(super::lower::MISPLACED_HOLE);
                    }
                    let (what, name) = (self.sought(name), names::written(name));
                    let message = alloc::format!("cannot find {what} `{name}` in this scope");
                    let error = RustError::new(Phase::Sema, self.span, message);
                    if let Some(help) = self.name_hint(name) {
                        return Err(error.with_note(Span::DUMMY, help));
                    }
                    let (from, locals) = (self.scope.mod_id, self.visible_locals());
                    let all: fn(ValueName) -> bool = |_| true;
                    return Err(self.sema.with_hint(error, name, from, (all, locals)));
                }
                self.assoc_path(owner, args.parent_ty_args(), name, args.ty_args(), span)
            }
        }
    }

    /// What the name `name`, which is not in scope, could be without an import: a macro, or a
    /// field or a method of `self`.
    fn name_hint(&mut self, name: &str) -> Option<String> {
        let is_call = self.call.is_some();
        if is_call && is_in_prelude(name) {
            return Some(alloc::format!("a macro is called with `!`: `{name}!(...)`"));
        }
        let this = self.find_local("self")?;
        let this = self.out.locals[this.0 as usize].ty;
        if is_call && matches!(self.probe(|s| s.find_method(this, name)), Ok(Some(_))) {
            return Some(alloc::format!(
                "`self` has a method with this name: `self.{name}(...)`"
            ));
        }
        let fields = self.usable_fields(this);
        let has_field = fields.iter().any(|field| field == name);
        has_field.then(|| alloc::format!("`self` has a field with this name: `self.{name}`"))
    }

    /// The error if the path of `item` has arguments where nothing takes them.
    pub(super) fn check_path_args(
        &mut self,
        segs: &[String],
        item: ValueName,
        args: &PathArgs,
    ) -> Res<()> {
        let [owner @ .., name] = segs else {
            return Ok(());
        };
        let what = match item {
            ValueName::Const(_) => Some("constant"),
            ValueName::Static(_) => Some("static"),
            _ => None,
        };
        if let Some(what) = what {
            let what = alloc::format!("{what} `{}`", names::written(name));
            super::lower::refuse_args(args.ty_args(), &what)?;
        }
        self.refuse_args_of_module(owner, args)
    }

    /// The error if a path has arguments after the module `owner`.
    fn refuse_args_of_module(&mut self, owner: &[String], args: &PathArgs) -> Res<()> {
        let given = args.parent_ty_args();
        let Some(name) = owner.last().filter(|_| !given.is_absent()) else {
            return Ok(());
        };
        match self.sema.name_if_usable::<TypeName>(owner, self.mod_id()) {
            Some(TypeName::Module(_)) => {
                let what = alloc::format!("module `{}`", names::written(name));
                super::lower::refuse_args(given, &what)
            }
            _ => Ok(()),
        }
    }

    /// Whether the path names a tuple struct whose constructor is not visible.
    pub(super) fn has_private_ctor(&mut self, segs: &[String]) -> bool {
        let found = self.sema.name_if_usable::<TypeName>(segs, self.mod_id());
        let Some(TypeName::Adt(id)) = found else {
            return false;
        };
        let is_tuple = self.sema.adt_info(id).is_ok_and(|info| {
            info.kind == AdtKind::Struct && info.variants[0].ctor == CtorKind::Tuple
        });
        is_tuple && matches!(self.item_path(segs), Ok(None))
    }

    /// What messages call the item that the path of an expression should name.
    fn sought(&self, name: &str) -> &'static str {
        match self.call.is_some() {
            true if name.starts_with(char::is_uppercase) => {
                "function, tuple struct or tuple variant"
            }
            true => "function",
            false => "value",
        }
    }

    fn static_item(&mut self, id: GlobalId) -> Res<(Value, Ty)> {
        let ty = self.sema.static_ty(id)?;
        Ok((Value::Static(id), self.normalize(ty)))
    }

    fn const_item(&mut self, id: ConstId) -> Res<(Value, Ty)> {
        let def = self.sema.def_id(Def::Const(id));
        let ty = self.sema.def_info(def)?.sig.ret;
        Ok((Value::Const(def, Args::default()), self.normalize(ty)))
    }

    fn const_param(&mut self, name: &str) -> Res<Option<(Value, Ty)>> {
        let symbol = self.sema.tys.symbol(name);
        let params = &self.scope.generics.params;
        let found = self.scope.find_param(symbol);
        let Some((i, ty)) = found.and_then(|i| Some((i, params[i].const_ty()?))) else {
            return Ok(None);
        };
        if let Some(why) = self.scope.bar(i) {
            return self.err(why);
        }
        Ok(Some((Value::ConstParam(i as u32), ty)))
    }

    /// The item that a path names without the help of a type.
    pub(super) fn item_path(&mut self, segs: &[String]) -> Res<Option<ValueName>> {
        if segs.len() > 1 && self.names_type(&segs[0]) {
            return Ok(None);
        }
        self.sema.meaning(segs, self.mod_id(), self.span)
    }

    /// Whether the name is `Self` or a type parameter.
    fn names_type(&mut self, name: &str) -> bool {
        let symbol = self.sema.tys.symbol(name);
        name == "Self" || self.scope.find_param(symbol).is_some()
    }

    /// The arguments of `adt` that a path gives, or variables.
    pub(super) fn adt_args(&mut self, adt: AdtId, given: &GenericArgs) -> Res<Vec<Arg>> {
        let info = self.sema.adt_info(adt)?;
        if given.is_empty() {
            return Ok(self.fresh_args(&info.generics));
        }
        let AdtId::Generic(g) = adt else {
            return self.err("the type has no generic parameters");
        };
        let at = self.span;
        let ty = self.lower_with(|l| l.nominal(g, Given::new(given, at)))?;
        self.well_formed(ty)?;
        let ty = self.normalize(ty);
        match self.kind(ty) {
            TyKind::Adt(_, args) => Ok(args.to_vec()),
            _ => self.err("expected a struct or an enum"),
        }
    }

    fn fn_value(&mut self, def: DefId, args: Vec<Arg>) -> (Value, Ty) {
        let args: Args = args.into();
        let ty = self.sema.tys.mk(TyKind::FnDef(def, Rc::clone(&args)));
        (Value::Fn(def, args), ty)
    }

    /// Whether the unit or tuple variant `v` can be named here as a value. The constructor of a
    /// struct is as private as its fields are.
    fn is_ctor_visible(&self, info: &AdtInfo, v: &VariantInfo) -> bool {
        let is_private = |f: &FieldInfo| self.is_private(info, f);
        !(v.is_open && self.is_foreign(info))
            && (info.kind != AdtKind::Struct || !v.fields.iter().any(is_private))
    }

    /// The value that a plain name in a pattern refers to. Functions, and constructors that are
    /// not visible, do not keep the name from being a new variable.
    pub(super) fn value_of_name(&mut self, name: &str) -> Res<Option<(Value, Ty)>> {
        match self.item_path(&[String::from(name)])? {
            Some(ValueName::Const(id)) => self.const_item(id).map(Some),
            Some(ValueName::Static(id)) => self.static_item(id).map(Some),
            Some(ValueName::Ctor(adt, index)) => {
                let info = self.sema.adt_info(adt)?;
                let v = &info.variants[index as usize];
                if v.ctor == CtorKind::Named || !self.is_ctor_visible(&info, v) {
                    return Ok(None);
                }
                let args = self.adt_args(adt, &GenericArgs::EMPTY)?;
                self.ctor(adt, index, args).map(Some)
            }
            Some(ValueName::Fn(_)) | None => Ok(None),
        }
    }

    /// Reports a variant of an enum whose constructor belongs to its crate. Its name is at `at`.
    fn check_variant(&mut self, id: AdtId, index: u32, at: Span) -> Res<()> {
        let info = self.sema.adt_info(id)?;
        let v = &info.variants[index as usize];
        if info.kind != AdtKind::Enum || v.ctor == CtorKind::Named || self.is_ctor_visible(&info, v)
        {
            return Ok(());
        }
        self.span = at;
        let (name, noun) = (self.sema.tys.name(v.name), v.ctor.noun());
        self.err(alloc::format!("{noun} variant `{name}` is private"))
    }

    /// The value of the constructor of a unit or tuple variant.
    fn ctor(&mut self, adt: AdtId, index: u32, args: Vec<Arg>) -> Res<(Value, Ty)> {
        let info = self.sema.adt_info(adt)?;
        let Some(v) = info.variants.get(index as usize) else {
            return self.err("the type has no constructor");
        };
        if v.ctor == CtorKind::Named {
            let found = self.owner_of_fields(&Variant { adt, index }, &info);
            let what = if info.kind == AdtKind::Enum {
                "struct "
            } else {
                ""
            };
            return self.err(alloc::format!("expected value, found {what}{found}"));
        }
        if !self.is_ctor_visible(&info, v) {
            let name = self.sema.name_of(Name::Adt(adt));
            return self.err(alloc::format!(
                "the constructor of struct `{name}` is private"
            ));
        }
        if v.ctor == CtorKind::Unit {
            return Ok((Value::Unit(adt, index), self.sema.tys.adt(adt, args)));
        }
        let def = self.sema.def_id(Def::Ctor(adt, index));
        let preds = self.sema.adt_preds(adt)?;
        self.require_all(&preds, &args);
        self.check_destructor(def)?;
        Ok(self.fn_value(def, args))
    }

    /// The last field of a struct can be unsized, but no parameter of its constructor can. A
    /// pattern names the constructor without a call.
    pub(super) fn require_sized_params(&mut self, value: &Value) -> Res<()> {
        if let Value::Fn(def, args) = value
            && let Def::Ctor(adt, _) = self.sema.def(*def)
            && let info = self.sema.adt_info(adt)?
            && info.kind == AdtKind::Struct
            && let Some(last) = info.variants[0].fields.last()
        {
            let ty = self.sema.tys.subst(last.ty, args);
            let ty = self.normalize(ty);
            self.cx.require_sized(ty);
        }
        Ok(())
    }

    /// What an error calls the item that a value names.
    pub(super) fn kind_of_value(&mut self, value: &Value) -> Res<&'static str> {
        let (adt, of_struct, of_enum) = match value {
            Value::Local(_) => return Ok("local variable"),
            Value::ConstParam(_) => return Ok("const parameter"),
            Value::Static(_) => return Ok("static"),
            Value::Const(..) => return Ok("constant"),
            Value::Unit(adt, _) => (*adt, "unit struct", "unit variant"),
            Value::Fn(def, _) => match self.sema.def(*def) {
                Def::Ctor(adt, _) => (adt, "tuple struct", "tuple variant"),
                _ => return Ok("function"),
            },
        };
        Ok(match self.sema.adt_info(adt)?.kind {
            AdtKind::Enum => of_enum,
            _ => of_struct,
        })
    }

    /// The tuple struct or variant that a pattern or an assignment takes apart. The path names a
    /// value, so a type parameter of the same name does not hide the constructor.
    pub(super) fn tuple_path(
        &mut self,
        segs: &[String],
        args: &PathArgs,
        span: Span,
    ) -> Res<(Variant, Vec<Arg>)> {
        if segs.len() == 1 && self.has_private_ctor(segs) {
            return self.err("cannot match against a tuple struct which contains private fields");
        }
        let (value, _) = self.value_path(segs, args, span)?;
        if let Value::Fn(def, args) = &value
            && let Def::Ctor(adt, index) = self.sema.def(*def)
        {
            let args = args.to_vec();
            let ty = self.sema.tys.adt(adt, args.clone());
            self.well_formed(ty)?;
            return Ok((Variant { adt, index }, args));
        }
        let (found, path) = (self.kind_of_value(&value)?, names::path(segs));
        self.err(alloc::format!(
            "expected tuple struct or tuple variant, found {found} `{path}`"
        ))
    }

    /// `owner::name`, where `owner` is a type or a trait.
    fn assoc_path(
        &mut self,
        owner: &[String],
        owner_args: &GenericArgs,
        name: &str,
        own: &GenericArgs,
        span: Span,
    ) -> Res<(Value, Ty)> {
        let mod_id = self.mod_id();
        let found = match owner.len() == 1 && self.names_type(&owner[0]) {
            true => None,
            false => self.sema.meaning::<TypeName>(owner, mod_id, span)?,
        };
        if let Some(TypeName::Module(_)) = found
            && (owner.len() > 1 || TypeName::primitive(self.sema, &owner[0]).is_none())
        {
            let what = self.sought(name);
            self.span = self.sema.sources.segment(span, owner.len());
            let owner = names::path(owner);
            return self.err(alloc::format!(
                "cannot find {what} `{name}` in module `{owner}`"
            ));
        }
        if let Some(TypeName::Trait(trait_id)) = found
            && self.sema.trait_item(trait_id, name).is_some()
        {
            let self_ty = self.fresh();
            let tr = self.lower_trait(self_ty, (Given::new(owner_args, span), true), |_| {
                Ok(trait_id)
            })?;
            let found = self.trait_assoc(&tr, name);
            return self.assoc_value(found, self_ty, name, own);
        }
        let ty = self.type_path(owner, owner_args, span)?;
        // The arguments of an enum can follow its variant, but not those of an alias.
        if let Some(TypeName::Alias(_)) = found
            && !own.is_absent()
        {
            let ty = self.structural(ty)?;
            if self.variant_of(ty, name)?.is_some() {
                super::lower::refuse_args(own, "this type")?;
            }
        }
        self.type_assoc(ty, name, own)
    }

    /// The trait that `find` gives for the type `ty`, with the arguments that the body writes.
    /// They can be left out if `is_open` is set.
    fn lower_trait(
        &mut self,
        ty: Ty,
        (given, is_open): (Given<'_>, bool),
        find: impl FnOnce(&mut Lower<'_>) -> Res<super::super::TraitId>,
    ) -> Res<TraitRef> {
        let (trait_id, args) = self.lower_with(|l| {
            l.in_expr = is_open;
            let trait_id = find(l)?;
            Ok((trait_id, l.trait_args(trait_id, (ty, &[]), given)?))
        })?;
        let args = self.normalize_args(&args).into();
        Ok(TraitRef { trait_id, args })
    }

    /// The type that the path names in an expression or a pattern.
    fn type_path(&mut self, segs: &[String], args: &GenericArgs, span: Span) -> Res<Ty> {
        let kind = TypeExprKind::Path {
            segs: segs.to_vec(),
            args: args.clone(),
        };
        let ty = self.lower_with(|l| {
            l.in_expr = true;
            l.ty(&TypeExpr { kind, span })
        });
        let ty = match (ty, segs) {
            (Err(error), [name]) if self.visible_locals().contains(name) => {
                let help = alloc::format!("`{name}` is a variable: `{name}.` calls its methods");
                return Err(error.with_note(Span::DUMMY, help));
            }
            (ty, _) => ty?,
        };
        if !args.is_empty() {
            self.well_formed(ty)?;
        }
        Ok(self.normalize(ty))
    }

    /// `<ty>::name`.
    pub(super) fn type_assoc(&mut self, ty: Ty, name: &str, own: &GenericArgs) -> Res<(Value, Ty)> {
        let ty = self.structural(ty)?;
        if let Some((adt, i, mut args)) = self.variant_of(ty, name)? {
            // `Enum::Variant::<Args>` gives the arguments of the enum.
            if !own.is_empty() {
                args = self.adt_args(adt, own)?;
            }
            let at = match own.is_empty() {
                true => self.span.end_of(name.len()),
                false => self.span,
            };
            self.check_variant(adt, i, at)?;
            return self.ctor(adt, i, args);
        }
        // An error is at the name, unless arguments follow it.
        let path = self.span;
        if own.is_empty() {
            self.span = path.end_of(name.len());
        }
        let found = self.find_assoc(ty, name)?;
        if found.is_some() {
            self.span = path;
        }
        self.assoc_value(found, ty, name, own)
    }

    /// The variant `name` of the enum type `ty`.
    pub(super) fn variant_of(&mut self, ty: Ty, name: &str) -> Res<Option<(AdtId, u32, Vec<Arg>)>> {
        let TyKind::Adt(adt, args) = self.kind(ty) else {
            return Ok(None);
        };
        // The types of the fields can depend on what is looked up.
        let i = self.sema.adt_decl(adt)?.variant(name);
        Ok(i.map(|i| (adt, i, args.to_vec())))
    }

    pub(super) fn assoc_value(
        &mut self,
        found: Option<Assoc>,
        ty: Ty,
        name: &str,
        own: &GenericArgs,
    ) -> Res<(Value, Ty)> {
        let Some(Assoc { def, args }) = found else {
            let what = match self.kind(ty) {
                TyKind::Adt(id, _) if self.sema.adt_info(id)?.kind == AdtKind::Enum => {
                    "variant, associated function, or constant"
                }
                _ => "associated function or constant",
            };
            return self.not_found(what, name, ty);
        };
        if !self.sema.is_constant(def) {
            self.complete_assoc(def, &args, own)?;
            self.check_destructor(def)?;
            return Ok(self.fn_value(def, args));
        }
        let args: Args = args.into();
        let info = self.sema.def_info(def)?;
        let ty = self.sema.tys.subst(info.sig.ret, &args);
        let ty = self.normalize(ty);
        if let Def::Trait(trait_id, _) = self.sema.def(def) {
            let args = Rc::clone(&args);
            self.require(Pred::Trait(TraitRef { trait_id, args }), 0);
        } else {
            self.require_all(&info.preds, &args);
        }
        Ok((Value::Const(def, args), ty))
    }

    /// The error that the type `ty` has no `name`, which is `what`.
    pub(super) fn not_found<T>(&mut self, what: &str, name: &str, ty: Ty) -> Res<T> {
        // A bound that does not hold can be the reason.
        self.meet_goals()?;
        if let Some(default) = self.default_of_literal(ty)
            && matches!(self.find_method(default, name), Ok(Some(_)))
        {
            let (ty, default) = (self.show(ty), self.show(default));
            let message =
                alloc::format!("can't call method `{name}` on ambiguous numeric type `{ty}`");
            let error = RustError::new(Phase::Sema, self.span, message);
            let help = alloc::format!("give the number a type, such as `{default}`");
            return Err(error.with_note(Span::DUMMY, help));
        }
        let kind = self.kind_of_ty(ty)?;
        let ty = self.show(ty);
        self.err(alloc::format!(
            "no {what} named `{name}` found for {kind} `{ty}` in the current scope"
        ))
    }

    /// What messages call the kind of the type `ty`.
    fn kind_of_ty(&mut self, ty: Ty) -> Res<&'static str> {
        Ok(match self.kind(ty) {
            TyKind::Never
            | TyKind::Bool
            | TyKind::Char
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::Str
            | TyKind::Var(_)
            | TyKind::Error => "type",
            TyKind::Tuple(ts) if ts.is_empty() => "unit type",
            TyKind::Tuple(_) => "tuple",
            TyKind::Adt(id, _) => self.sema.adt_info(id)?.kind.noun(),
            TyKind::Array(..) => "array",
            TyKind::Slice(_) => "slice",
            TyKind::Ptr(..) => "raw pointer",
            TyKind::Ref(true, _) => "mutable reference",
            TyKind::Ref(false, _) => "reference",
            TyKind::FnDef(def, _) => match self.sema.def(def) {
                Def::Ctor(adt, _) if self.sema.adt_info(adt)?.kind == AdtKind::Enum => {
                    "enum constructor"
                }
                Def::Ctor(..) => "struct constructor",
                _ => "fn item",
            },
            TyKind::FnPtr(_) => "fn pointer",
            TyKind::Dyn(_) => "trait object",
            TyKind::Closure(..) => "closure",
            TyKind::Coroutine(..) => "`async` block",
            TyKind::Proj(..) => "associated type",
            TyKind::Opaque(..) => "opaque type",
            TyKind::Param(..) => "type parameter",
        })
    }

    /// `<Type as Trait>::item` or `<Type>::item`.
    pub(super) fn qualified_path(&mut self, q: &QualifiedPathExpr, span: Span) -> Res<(Value, Ty)> {
        let found = self.qualified_value(q, span)?;
        if let Value::Fn(def, _) = &found.0 {
            self.check_feature(*def)?;
        }
        Ok(found)
    }

    fn qualified_value(&mut self, q: &QualifiedPathExpr, span: Span) -> Res<(Value, Ty)> {
        let ty = self.lower_ty(&q.self_ty)?;
        let Some(path) = &q.trait_path else {
            return self.type_assoc(ty, &q.item, &q.ty_args);
        };
        let given = Given::new(&q.trait_args, span);
        let tr = self.lower_trait(ty, (given, false), |l| l.trait_id(path, span))?;
        if self.sema.trait_item(tr.trait_id, &q.item).is_none() {
            let (item, name) = (&q.item, path.last().map_or("", |s| s.as_str()));
            if q.ty_args.is_empty() {
                self.span = self.span.end_of(item.len());
            }
            return self.err(alloc::format!(
                "cannot find method or associated constant `{item}` in trait `{name}`"
            ));
        }
        let found = self.trait_assoc(&tr, &q.item);
        self.assoc_value(found, ty, &q.item, &q.ty_args)
    }

    /// The struct, union, or variant that a literal or a pattern with this path has.
    pub(super) fn variant_path(
        &mut self,
        segs: &[String],
        given: &PathArgs,
        span: Span,
    ) -> Res<(Variant, Vec<Arg>)> {
        let (variant, args) = self.find_variant(segs, given, span)?;
        let ty = self.sema.tys.adt(variant.adt, args.clone());
        self.well_formed(ty)?;
        Ok((variant, args))
    }

    pub(super) fn find_variant(
        &mut self,
        segs: &[String],
        given: &PathArgs,
        span: Span,
    ) -> Res<(Variant, Vec<Arg>)> {
        let (name, owner) = segs.split_last().unwrap_or((&segs[0], &[]));
        self.refuse_args_of_module(owner, given)?;
        let given = given.adt_args();
        let found = match self.names_type(&segs[0]) {
            true => None,
            false => self.sema.meaning::<TypeName>(segs, self.mod_id(), span)?,
        };
        if let Some(TypeName::Variant(adt, index)) = found {
            let args = self.adt_args(adt, given)?;
            return Ok((Variant { adt, index }, args));
        }
        if owner.is_empty() || found.is_some() {
            let ty = self.type_path(segs, given, span)?;
            return self.only_variant(ty);
        }
        // `Alias::Variant` or `Self::Variant`; or the type `Self::Assoc`.
        if let Ok(ty) = self.type_path(owner, given, span)
            && let Some((adt, index, args)) = self.variant_of(ty, name)?
        {
            return Ok((Variant { adt, index }, args));
        }
        let ty = self.type_path(segs, given, span)?;
        self.only_variant(ty)
    }

    /// The struct or union `ty` as a variant.
    fn only_variant(&mut self, ty: Ty) -> Res<(Variant, Vec<Arg>)> {
        let found = match self.kind(ty) {
            TyKind::Adt(adt, args) => match self.sema.adt_info(adt)?.kind {
                AdtKind::Enum => "enum ",
                _ => return Ok((Variant { adt, index: 0 }, args.to_vec())),
            },
            TyKind::Param(..) => "type parameter ",
            _ => "",
        };
        let ty = self.show(ty);
        self.err(alloc::format!(
            "expected struct, variant or union type, found {found}`{ty}`"
        ))
    }
}
