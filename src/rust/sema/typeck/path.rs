//! What the paths of expressions, struct literals, and patterns name.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::constant::ConstId;
use super::super::generics::GenericTypeKind;
use super::super::{GlobalId, Sema};
use super::body::*;
use super::defs::*;
use super::method::Assoc;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::names;
use crate::rust::span::Span;

/// A name in the value namespace of a module.
pub(super) enum Item {
    Const(ConstId),
    Static(GlobalId),
    Fn(Def),
    Ctor(AdtId, u32),
}

impl Sema {
    /// Whether the items of the module `m` itself declare the value `name`.
    pub(super) fn declares_value(&self, m: usize, name: &str) -> bool {
        let s = &self.modules[m];
        s.const_items.contains_key(name)
            || s.statics.contains_key(name)
            || s.generic_fns.contains_key(name)
            || s.extern_fns.contains_key(name)
            || s.enum_variants.contains_key(name)
            || s.generic_enum_variants.contains_key(name)
            || s.types
                .get(name)
                .is_some_and(|t| self.has_ctor(AdtId::Plain(*t)))
            || s.generic_types
                .get(name)
                .is_some_and(|g| self.has_ctor(AdtId::Generic(*g)))
    }

    /// Whether the name of the struct is also a value.
    fn has_ctor(&self, id: AdtId) -> bool {
        match id {
            AdtId::Plain(t) => match self.types.get(t) {
                crate::rust::types::TypeKind::Struct(s) => s.is_tuple || self.is_unit_struct(t),
                _ => false,
            },
            AdtId::Generic(g) => match &self.generic_types[g.0 as usize].kind {
                GenericTypeKind::Struct(d) => !matches!(d.kind, StructKind::Named(_)),
                _ => false,
            },
        }
    }

    pub(super) fn module_value(&mut self, m: usize, name: &str) -> Option<Item> {
        let s = &self.modules[m];
        if let Some(&id) = s.const_items.get(name) {
            return Some(Item::Const(id));
        }
        if let Some(&(id, _)) = s.statics.get(name) {
            return Some(Item::Static(id));
        }
        if let Some(&f) = s.generic_fns.get(name) {
            return Some(Item::Fn(Def::Free(f)));
        }
        if let Some(&f) = s.extern_fns.get(name) {
            return Some(Item::Fn(Def::Extern(f)));
        }
        if let Some(&(t, i)) = s.enum_variants.get(name) {
            return Some(match self.ty_of_adt(t) {
                Some(id) => Item::Ctor(id, i as u32),
                None => Item::Ctor(AdtId::Plain(t), i as u32),
            });
        }
        if let Some(&(g, i)) = s.generic_enum_variants.get(name) {
            return Some(Item::Ctor(AdtId::Generic(g), i as u32));
        }
        if let Some(&t) = s.types.get(name)
            && self.has_ctor(AdtId::Plain(t))
        {
            return Some(Item::Ctor(AdtId::Plain(t), 0));
        }
        if let Some(&g) = s.generic_types.get(name)
            && self.has_ctor(AdtId::Generic(g))
        {
            return Some(Item::Ctor(AdtId::Generic(g), 0));
        }
        None
    }

    fn ty_of_adt(&mut self, t: crate::rust::types::TypeId) -> Option<AdtId> {
        let ty = self.ty_of(t);
        match self.tys.kind(ty) {
            TyKind::Adt(id, _) => Some(*id),
            _ => None,
        }
    }

    /// The variant that `name` means in the type namespace of the module `m`. An error is a type
    /// of that name.
    fn module_variant(&mut self, m: usize, name: &str) -> Option<Result<(AdtId, u32), ()>> {
        let s = &self.modules[m];
        let is_type = s.types.contains_key(name) || s.generic_types.contains_key(name);
        let plain = s.enum_variants.get(name).copied();
        let generic = s.generic_enum_variants.get(name).copied();
        let is_variant = plain.is_some() || generic.is_some();
        let wins = is_variant && s.glob_types.contains(name) && !s.glob_variants.contains(name);
        if is_type && !wins {
            return Some(Err(()));
        }
        if let Some((t, i)) = plain {
            let id = self.ty_of_adt(t).unwrap_or(AdtId::Plain(t));
            return Some(Ok((id, i as u32)));
        }
        generic.map(|(g, i)| Ok((AdtId::Generic(g), i as u32)))
    }

    /// The first result of `f` among the scopes in which a plain name in the module `m` is
    /// looked up: the blocks around it, the module, and the prelude.
    fn lexical<T>(
        &mut self,
        mut m: usize,
        mut f: impl FnMut(&mut Self, usize) -> Option<T>,
    ) -> Option<T> {
        loop {
            if let Some(found) = f(self, m) {
                return Some(found);
            }
            if !self.modules[m].is_transparent_scope {
                break;
            }
            m = self.modules[m].parent?;
        }
        let prelude = self.prelude_mod_id?;
        f(self, prelude)
    }
}

impl Checker<'_> {
    /// The value that an expression path names, and its type.
    pub(super) fn value_path(
        &mut self,
        segs: &[String],
        args: &PathArgs,
        span: Span,
    ) -> Res<(Value, Ty)> {
        if let [name] = segs {
            if let Some(id) = self.find_local(name) {
                let ty = self.out.locals[id.0 as usize].ty;
                return Ok((Value::Local(id), ty));
            }
            if let Some(v) = self.const_param(names::written(name)) {
                return Ok(v);
            }
            if name == "Self" {
                let ty = self.lower_with(|l| l.self_ty(span))?;
                let TyKind::Adt(adt, args) = self.kind(ty) else {
                    return self.err("`Self` is not a struct");
                };
                return self.ctor(adt, 0, args.to_vec());
            }
        }
        match self.item_path(segs)? {
            Some(Item::Const(id)) => self.const_item(id),
            Some(Item::Static(id)) => Ok((Value::Static(id), self.sema.static_ty(id)?)),
            Some(Item::Fn(def)) => {
                let def = self.sema.def_id(def);
                let info = self.sema.def_info(def)?;
                let list = self.fresh_args(&info.generics);
                self.complete_args(def, &list, args.ty_args())?;
                Ok(self.fn_value(def, list))
            }
            Some(Item::Ctor(adt, i)) => {
                let list = self.adt_args(adt, args.adt_args())?;
                self.ctor(adt, i, list)
            }
            None => {
                let Some((name, owner)) = segs.split_last() else {
                    return self.err("an empty path");
                };
                if owner.is_empty() {
                    let name = names::written(name);
                    return self.err(alloc::format!("cannot find value `{name}` in this scope"));
                }
                self.assoc_path(owner, args.parent_ty_args(), name, args.ty_args(), span)
            }
        }
    }

    fn const_item(&mut self, id: ConstId) -> Res<(Value, Ty)> {
        let def = self.sema.def_id(Def::Const(id));
        let ty = self.sema.def_info(def)?.sig.ret;
        Ok((Value::Const(def, Args::default()), self.normalize(ty)))
    }

    fn const_param(&mut self, name: &str) -> Option<(Value, Ty)> {
        let symbol = self.sema.tys.symbol(name);
        let params = &self.scope.generics.params;
        let i = params.iter().rposition(|p| p.name == symbol)?;
        let ty = params[i].konst?;
        Some((Value::ConstParam(i as u32), ty))
    }

    /// The item that a path names without the help of a type.
    pub(super) fn item_path(&mut self, segs: &[String]) -> Res<Option<Item>> {
        let mod_id = self.mod_id();
        let Some((name, owner)) = segs.split_last() else {
            return Ok(None);
        };
        if owner.is_empty() {
            let name = names::written(name);
            return Ok(self.sema.lexical(mod_id, |s, m| s.module_value(m, name)));
        }
        if owner.len() == 1 && self.names_type(&owner[0]) {
            return Ok(None);
        }
        Ok(self
            .sema
            .resolve_module_path(owner, mod_id)
            .and_then(|m| self.sema.module_value(m, name)))
    }

    /// Whether the name is `Self` or a type parameter.
    fn names_type(&mut self, name: &str) -> bool {
        name == "Self"
            || self
                .lower_with(|l| Ok(l.find_param(name).is_some()))
                .unwrap_or(false)
    }

    /// The arguments of `adt` that a path gives, or variables.
    pub(super) fn adt_args(&mut self, adt: AdtId, given: &[GenericArg]) -> Res<Vec<Arg>> {
        let info = self.sema.adt_info(adt)?;
        if given.is_empty() {
            return Ok(self.fresh_args(&info.generics));
        }
        let AdtId::Generic(g) = adt else {
            return self.err("the type has no generic parameters");
        };
        let ty = self.lower_with(|l| l.nominal(g, given))?;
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
        info.kind != AdtKind::Struct
            || !self.is_open_here(info) && !v.fields.iter().any(|f| self.is_private(info, f))
    }

    /// The value that a plain name in a pattern refers to. Functions, and constructors that are
    /// not visible, do not keep the name from being a new variable.
    pub(super) fn value_of_name(&mut self, name: &str) -> Res<Option<(Value, Ty)>> {
        match self.item_path(&[String::from(name)])? {
            Some(Item::Const(id)) => self.const_item(id).map(Some),
            Some(Item::Static(id)) => {
                let ty = self.sema.static_ty(id)?;
                Ok(Some((Value::Static(id), ty)))
            }
            Some(Item::Ctor(adt, index)) => {
                let info = self.sema.adt_info(adt)?;
                let v = &info.variants[index as usize];
                if v.ctor == CtorKind::Named || !self.is_ctor_visible(&info, v) {
                    return Ok(None);
                }
                let args = self.adt_args(adt, &[])?;
                self.ctor(adt, index, args).map(Some)
            }
            Some(Item::Fn(_)) | None => Ok(None),
        }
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
        Ok(self.fn_value(def, args))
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
        let (value, _) = self.value_path(segs, args, span)?;
        if let Value::Fn(def, args) = &value
            && let Def::Ctor(adt, index) = self.sema.def(*def)
        {
            let args = args.to_vec();
            let ty = self.sema.tys.adt(adt, args.clone());
            self.well_formed(ty)?;
            return Ok((Variant { adt, index }, args));
        }
        let (found, path) = (self.kind_of_value(&value)?, segs.join("::"));
        self.err(alloc::format!(
            "expected tuple struct or tuple variant, found {found} `{path}`"
        ))
    }

    /// `owner::name`, where `owner` is a type or a trait.
    fn assoc_path(
        &mut self,
        owner: &[String],
        owner_args: &[GenericArg],
        name: &str,
        own: &[GenericArg],
        span: Span,
    ) -> Res<(Value, Ty)> {
        let mod_id = self.mod_id();
        let is_type = owner.len() == 1 && self.names_type(&owner[0]);
        let types = &self.sema;
        if !is_type
            && types.resolve_type_path(owner, mod_id, None).is_none()
            && types.resolve_generic_type_path(owner, mod_id).is_none()
            && let Some(trait_id) = types.resolve_trait_path(owner, mod_id)
            && types.trait_item(trait_id, name).is_some()
        {
            let self_ty = self.fresh();
            let args = self.lower_with(|l| {
                l.in_expr = true;
                l.trait_args(trait_id, self_ty, owner_args)
            })?;
            let tr = TraitRef { trait_id, args };
            let found = self.trait_assoc(&tr, name);
            return self.assoc_value(found, self_ty, name, own);
        }
        let ty = self.type_path(owner, owner_args, span)?;
        self.type_assoc(ty, name, own)
    }

    /// The type that the path names in an expression or a pattern.
    fn type_path(&mut self, segs: &[String], args: &[GenericArg], span: Span) -> Res<Ty> {
        let kind = TypeExprKind::Path {
            segs: segs.to_vec(),
            args: args.to_vec().into(),
        };
        let ty = self.lower_with(|l| {
            l.in_expr = true;
            l.ty(&TypeExpr { kind, span })
        })?;
        Ok(self.normalize(ty))
    }

    /// `<ty>::name`.
    pub(super) fn type_assoc(
        &mut self,
        ty: Ty,
        name: &str,
        own: &[GenericArg],
    ) -> Res<(Value, Ty)> {
        let ty = self.structural(ty)?;
        if let Some((adt, i, mut args)) = self.variant_of(ty, name)? {
            // `Enum::Variant::<Args>` gives the arguments of the enum.
            if !own.is_empty() {
                args = self.adt_args(adt, own)?;
            }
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
        own: &[GenericArg],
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
            return Ok(self.fn_value(def, args));
        }
        let args: Args = args.into();
        let ty = self.sema.def_info(def)?.sig.ret;
        let ty = self.sema.tys.subst(ty, &args);
        let ty = self.normalize(ty);
        if let Def::Trait(trait_id, _) = self.sema.def(def) {
            let args = Rc::clone(&args);
            self.require(Pred::Trait(TraitRef { trait_id, args }), 0);
        }
        Ok((Value::Const(def, args), ty))
    }

    /// The error that the type `ty` has no `name`, which is `what`.
    pub(super) fn not_found<T>(&mut self, what: &str, name: &str, ty: Ty) -> Res<T> {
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
            TyKind::Adt(id, _) => match self.sema.adt_info(id)?.kind {
                AdtKind::Struct => "struct",
                AdtKind::Enum => "enum",
                AdtKind::Union => "union",
            },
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
        let ty = self.lower_ty(&q.self_ty)?;
        let Some(path) = &q.trait_path else {
            return self.type_assoc(ty, &q.item, &q.ty_args);
        };
        let tr = self.lower_with(|l| {
            let trait_id = l.trait_id(path, span)?;
            let args = l.trait_args(trait_id, ty, &q.trait_args)?;
            Ok(TraitRef { trait_id, args })
        })?;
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
        given: &[GenericArg],
        span: Span,
    ) -> Res<(Variant, Vec<Arg>)> {
        let (variant, args) = self.find_variant(segs, given, span)?;
        let ty = self.sema.tys.adt(variant.adt, args.clone());
        self.well_formed(ty)?;
        Ok((variant, args))
    }

    fn find_variant(
        &mut self,
        segs: &[String],
        given: &[GenericArg],
        span: Span,
    ) -> Res<(Variant, Vec<Arg>)> {
        let mod_id = self.mod_id();
        let (name, owner) = segs.split_last().unwrap_or((&segs[0], &[]));
        let is_type = self.names_type(&segs[0]);
        let found = match owner {
            [] if !is_type => self.sema.lexical(mod_id, |s, m| s.module_variant(m, name)),
            [] => None,
            [_] if is_type => None,
            _ => {
                let owner = self.sema.resolve_module_path(owner, mod_id);
                owner.and_then(|m| self.sema.module_variant(m, name))
            }
        };
        if let Some(Ok((adt, index))) = found {
            let args = self.adt_args(adt, given)?;
            return Ok((Variant { adt, index }, args));
        }
        if owner.is_empty() || matches!(found, Some(Err(()))) {
            let ty = self.type_path(segs, given, span)?;
            return self.only_variant(ty);
        }
        // `Enum::Variant`, `Alias::Variant`, or `Self::Variant`; or the type `Self::Assoc`.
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
