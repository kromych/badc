//! What the paths of expressions, struct literals, and patterns name.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::GenericTypeKind;
use super::super::resolve::builtin_type_const;
use super::body::*;
use super::defs::*;
use super::method::{Assoc, AssocItem};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::names;
use crate::rust::span::Span;

/// A name in the value namespace of a module.
pub(super) enum Item {
    Value(Value, Ty),
    Fn(Def),
    Ctor(AdtId, u32),
}

impl Sema {
    /// Whether the items of the module `m` itself declare the value `name`.
    pub(super) fn declares_value(&self, m: usize, name: &str) -> bool {
        let s = &self.modules[m];
        s.consts.contains_key(name)
            || s.statics.contains_key(name)
            || s.fns.contains_key(name)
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
        if let Some((v, t)) = s.consts.get(name) {
            let (v, t) = (v.clone(), *t);
            let ty = self.ty_of(t);
            return Some(Item::Value(Value::Const(v, t), ty));
        }
        if let Some(&(g, _)) = s.statics.get(name) {
            let ty = self.globals[g.0 as usize].ty;
            let ty = self.ty_of(ty);
            return Some(Item::Value(Value::Static(g), ty));
        }
        if let Some(&f) = s.fns.get(name) {
            return Some(Item::Fn(Def::Fn(f)));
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
            Some(Item::Value(v, ty)) => Ok((v, ty)),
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
            Some(Item::Value(v, ty)) => Ok(Some((v, ty))),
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
            Value::Const(..) | Value::TraitConst(..) | Value::ImplConst(..) => {
                return Ok("constant");
            }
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
        {
            let self_ty = self.fresh();
            let args = self.lower_with(|l| {
                l.in_expr = true;
                l.trait_args(trait_id, self_ty, owner_args)
            })?;
            let tr = TraitRef { trait_id, args };
            let found = self.trait_assoc(&tr, name)?;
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
        let ty = self.known(ty)?;
        if let Some((adt, i, mut args)) = self.variant_of(ty, name)? {
            // `Enum::Variant::<Args>` gives the arguments of the enum.
            if !own.is_empty() {
                args = self.adt_args(adt, own)?;
            }
            return self.ctor(adt, i, args);
        }
        let found = self.find_assoc(ty, name)?;
        self.assoc_value(found, ty, name, own)
    }

    /// The variant `name` of the enum type `ty`.
    pub(super) fn variant_of(&mut self, ty: Ty, name: &str) -> Res<Option<(AdtId, u32, Vec<Arg>)>> {
        let TyKind::Adt(adt, args) = self.kind(ty) else {
            return Ok(None);
        };
        let info = self.sema.adt_info(adt)?;
        if info.kind != AdtKind::Enum {
            return Ok(None);
        }
        let symbol = self.sema.tys.symbol(name);
        let i = info.variants.iter().position(|v| v.name == symbol);
        Ok(i.map(|i| (adt, i as u32, args.to_vec())))
    }

    pub(super) fn assoc_value(
        &mut self,
        found: Option<Assoc>,
        ty: Ty,
        name: &str,
        own: &[GenericArg],
    ) -> Res<(Value, Ty)> {
        let Some(Assoc { item, args }) = found else {
            if let Ok(id) = self.sema.type_id_of(ty)
                && let Some((v, t)) = builtin_type_const(&self.sema.types, id, name)
            {
                let ty = self.sema.ty_of(t);
                return Ok((Value::Const(v, t), ty));
            }
            let ty = self.show(ty);
            return self.err(alloc::format!("no associated item `{name}` for `{ty}`"));
        };
        match item {
            AssocItem::Fn(def) => {
                self.complete_assoc(def, &args, own)?;
                Ok(self.fn_value(def, args))
            }
            AssocItem::PlainConst(of) => {
                let Some((v, t)) = self.sema.get_inherent_const(of, name).cloned() else {
                    return self.err("the constant has no value");
                };
                let ty = self.sema.ty_of(t);
                Ok((Value::Const(v, t), ty))
            }
            AssocItem::ImplConst(idx, i) => {
                let imp = self.sema.inherent_impl(idx);
                let block = Rc::clone(&self.sema.generic_impls[idx].block);
                let (Some(imp), ItemKind::Const(c)) = (imp, &block.items[i as usize].kind) else {
                    return self.err("the constant cannot be resolved");
                };
                let ty = super::lower::Lower::new(self.cx.sema, &imp.scope).ty(&c.ty)?;
                let ty = self.sema.tys.subst(ty, &args);
                let ty = self.normalize(ty);
                Ok((Value::ImplConst(idx, i, args.into()), ty))
            }
            AssocItem::TraitConst(trait_id, i) => {
                let info = self.sema.trait_info(trait_id)?;
                let decl = Rc::clone(&self.sema.traits[trait_id.0 as usize].decl);
                let TraitItem::Const { ty: te, .. } = &decl.items[i as usize] else {
                    return self.err("the constant cannot be resolved");
                };
                let ty = super::lower::Lower::new(self.cx.sema, &info.scope).ty(te)?;
                let ty = self.sema.tys.subst(ty, &args);
                let ty = self.normalize(ty);
                let args: Args = args.into();
                let tr = TraitRef { trait_id, args };
                self.require(Pred::Trait(tr.clone()), 0);
                Ok((Value::TraitConst(tr, i), ty))
            }
        }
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
        let found = self.trait_assoc(&tr, &q.item)?;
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
