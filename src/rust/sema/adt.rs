//! Structs, unions, and enums: their declarations, and the fields of their types.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Sema;
use super::body::ast_util::type_expr_mentions_ident;
use super::generics::{GenericTypeId, GenericTypeKind, GenericTypeTemplate, MonoArg};
use super::resolve::{has_attr, has_derive, parse_repr_attrs};
use super::typeck::defs::{CtorKind, Res};
use super::typeck::ty::AdtId;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::types::*;

/// What a struct or union consists of, or a variant of an enum.
pub(crate) struct DeclaredVariant<'a> {
    pub name: &'a str,
    pub ctor: CtorKind,
    pub fields: Vec<DeclaredField<'a>>,
    pub discriminant: Option<&'a Expr>,
}

impl<'a> DeclaredVariant<'a> {
    fn new(name: &'a str, kind: &'a StructKind, discriminant: Option<&'a Expr>) -> Self {
        let ctor = match kind {
            StructKind::Unit => CtorKind::Unit,
            StructKind::Tuple(_) => CtorKind::Tuple,
            StructKind::Named(_) => CtorKind::Named,
        };
        let fields = kind.fields();
        Self {
            name,
            ctor,
            fields,
            discriminant,
        }
    }
}

impl GenericTypeTemplate {
    /// The variants of an enum, the only one of a struct or a union, none of an alias.
    pub(crate) fn variants(&self) -> Vec<DeclaredVariant<'_>> {
        match &self.kind {
            GenericTypeKind::Struct(d) => vec![DeclaredVariant::new(&d.name, &d.kind, None)],
            GenericTypeKind::Union(d) => vec![DeclaredVariant {
                name: &d.name,
                ctor: CtorKind::Named,
                fields: d.fields.iter().map(DeclaredField::from).collect(),
                discriminant: None,
            }],
            GenericTypeKind::Enum(d) => {
                let variants = d.variants.iter();
                let new = variants
                    .map(|v| DeclaredVariant::new(&v.name, &v.kind, v.discriminant.as_ref()));
                new.collect()
            }
            GenericTypeKind::Alias(_) | GenericTypeKind::OpaqueAlias(_) => Vec::new(),
        }
    }

    /// The type of the name `name` that this declares, without its fields.
    fn empty_type(&self, name: String) -> TypeKind {
        let repr = self.repr;
        match &self.kind {
            GenericTypeKind::Union(_) => TypeKind::Union(UnionType {
                name,
                repr,
                fields: Vec::new(),
                size: 0,
                align: 1,
            }),
            GenericTypeKind::Enum(_) => TypeKind::Enum(Rc::new(EnumType {
                name,
                repr,
                tag_ty: TY_UNIT,
                has_payload: self.variants().iter().any(|v| !v.fields.is_empty()),
                payload_offset: 0,
                variants: Vec::new(),
                size: 0,
                align: 1,
                niche: None,
                tagless_zst: false,
            })),
            kind => {
                let is_tuple = matches!(kind, GenericTypeKind::Struct(d)
                    if matches!(d.kind, StructKind::Tuple(_)));
                TypeKind::empty_struct(name, is_tuple, repr)
            }
        }
    }

    /// Whether the type of the last field depends on a type parameter, so that the field can
    /// be one without a size.
    fn has_open_tail(&self) -> bool {
        let GenericTypeKind::Struct(d) = &self.kind else {
            return false;
        };
        let fields = d.kind.fields();
        let depends = |g: &GenericParam| match (g, fields.last()) {
            (GenericParam::Type(p), Some(last)) => type_expr_mentions_ident(last.ty, &p.name),
            _ => false,
        };
        self.generics.iter().any(depends)
    }
}

impl Sema {
    /// Declares the struct, union, or enum `item`.
    pub(super) fn declare_adt(&mut self, mod_id: usize, file: FileId, item: &Item) {
        let (name, generics, kind) = match &item.kind {
            ItemKind::Struct(d) => (&d.name, &d.generics, GenericTypeKind::Struct((**d).clone())),
            ItemKind::Union(d) => (&d.name, &d.generics, GenericTypeKind::Union((**d).clone())),
            ItemKind::Enum(d) => (&d.name, &d.generics, GenericTypeKind::Enum((**d).clone())),
            _ => return,
        };
        let mut decl = GenericTypeTemplate {
            mod_id,
            file,
            span: item.span,
            name: name.clone(),
            generics: generics.clone(),
            repr: parse_repr_attrs(&item.attrs),
            kind,
        };
        decl.repr.keeps_last = decl.has_open_tail();
        let decl = Rc::new(decl);
        let scope = &mut self.modules[mod_id];
        let (id, private) = if generics.is_empty() {
            let ty = self.types.declare(decl.empty_type(name.clone()));
            scope.types.insert(name.clone(), ty);
            if has_derive(&item.attrs, "PartialEq") || has_derive(&item.attrs, "Eq") {
                self.derived_partial_eq.insert(ty);
            }
            self.plain_types.insert(ty, decl);
            self.pending_types.push(ty);
            (AdtId::Plain(ty), &mut scope.private_types)
        } else {
            let gid = GenericTypeId(self.generic_types.len() as u32);
            self.generic_types.push(decl);
            scope.generic_types.insert(name.clone(), gid);
            (AdtId::Generic(gid), &mut scope.private_generic_types)
        };
        match item.vis {
            Vis::Private => private.insert(name.clone()),
            _ => private.remove(name),
        };
        if has_attr(&item.attrs, "non_exhaustive") {
            self.non_exhaustive.insert(id);
        }
        let target = match id {
            AdtId::Plain(ty) => Some(ty),
            AdtId::Generic(_) => None,
        };
        self.queue_derives(mod_id, file, item, target);
    }

    /// The declaration of the type `ty`, if it is a struct, union, or enum of the source.
    pub(crate) fn declaration(&self, ty: TypeId) -> Option<&Rc<GenericTypeTemplate>> {
        match self.mono_type_origin.get(&ty) {
            Some((gid, _)) => Some(&self.generic_types[gid.0 as usize]),
            None => self.plain_types.get(&ty),
        }
    }

    pub(crate) fn is_unit_struct(&self, ty: TypeId) -> bool {
        self.declaration(ty).is_some_and(
            |d| matches!(&d.kind, GenericTypeKind::Struct(s) if matches!(s.kind, StructKind::Unit)),
        )
    }

    /// The default value of a field of the variant `variant`, and the module that declares it.
    pub(crate) fn field_default(
        &self,
        ty: TypeId,
        variant: usize,
        name: &str,
    ) -> Option<(Expr, usize)> {
        let decl = self.declaration(ty)?;
        let variants = decl.variants();
        let mut fields = variants.get(variant)?.fields.iter();
        let value = fields.find(|f| f.name == name)?.default?;
        Some((value.clone(), decl.mod_id))
    }

    /// Gives the declared types their fields. The type of a field can depend on a constant, as
    /// the length of an array does, and the constant on the size of another type.
    pub(super) fn resolve_declared_types(&mut self) {
        self.sync_generic_impl_index();
        loop {
            let pending = core::mem::take(&mut self.pending_types);
            let mut progress = false;
            for id in pending {
                let (parts, errors) = self.plain_parts(id);
                if errors.is_empty() {
                    self.types.complete(id, parts);
                    progress = true;
                } else {
                    self.pending_types.push(id);
                }
            }
            self.types.lay_out_open();
            if progress {
                self.assoc_type_cache.1.retain(|_, v| v.is_some());
            }
            if self.pending_types.is_empty() && self.pending_aliases.is_empty() {
                break;
            }
            progress |= self.resolve_early_constants();
            if !progress {
                break;
            }
        }
        self.resolve_type_aliases_finalize();
        for id in core::mem::take(&mut self.pending_types) {
            let (parts, errors) = self.plain_parts(id);
            self.errors.extend(errors);
            self.types.complete(id, parts);
        }
    }

    /// Evaluates the constants and resolves the aliases that can be by now. Whether there were
    /// any.
    fn resolve_early_constants(&mut self) -> bool {
        let left = self.pending_consts.len();
        let found = self.inherent_consts.len();
        if left == 0 && self.pending_aliases.is_empty() {
            return false;
        }
        self.resolve_impl_consts_prelim();
        self.resolve_consts_prelim();
        if self.pending_consts.len() < left {
            self.resolve_uses();
        }
        self.resolve_type_aliases_prelim()
            || self.pending_consts.len() < left
            || self.inherent_consts.len() > found
    }

    fn plain_parts(&mut self, id: TypeId) -> (Parts, Vec<RustError>) {
        let decl = Rc::clone(&self.plain_types[&id]);
        self.declared_parts(id, &decl, |sema, _, ty| {
            sema.resolve_type(ty, decl.mod_id, Some(id))
        })
    }

    /// The type that the declaration `key.0` gives for the arguments `key.1`. The types of its
    /// fields come from `field_ty`, which gets the type, the indices of the variant and the
    /// field, and what the declaration says.
    pub(super) fn new_instance(
        &mut self,
        key: (GenericTypeId, Vec<MonoArg>),
        name: String,
        mut field_ty: impl FnMut(&mut Self, TypeId, (usize, usize), &TypeExpr) -> Res<TypeId>,
    ) -> Res<TypeId> {
        let decl = Rc::clone(&self.generic_types[key.0.0 as usize]);
        // Registered before its fields, which can point to the type itself.
        let id = self.types.declare(decl.empty_type(name));
        self.mono_types.insert(key.clone(), id);
        self.mono_type_origin.insert(id, key.clone());
        let (parts, errors) =
            self.declared_parts(id, &decl, |sema, at, ty| field_ty(sema, id, at, ty));
        if let Some(e) = errors.into_iter().next() {
            self.types.abandon(id);
            self.mono_types.remove(&key);
            self.mono_type_origin.remove(&id);
            return Err(e);
        }
        self.types.complete(id, parts);
        // `resolve_declared_types` looks for circles after it has completed all types.
        if self.layouts_resolved
            && let Err(e) = self.check_circles()
        {
            self.errors.push(e.clone());
            return Err(e);
        }
        Ok(id)
    }

    /// An error if types were found that contain one another by value.
    pub(super) fn check_circles(&mut self) -> Res<()> {
        let circles = self.types.take_endless();
        let mut types = circles.iter().flatten();
        let Some((ty, decl)) = types.find_map(|&ty| Some((ty, self.declaration(ty)?))) else {
            return Ok(());
        };
        let name = self.types.type_name(ty);
        let msg = format!("cycle detected when computing layout of `{name}`");
        let path = self.files[decl.file.0 as usize].path.clone();
        Err(RustError::new(Phase::Sema, decl.span, msg).with_file(path))
    }

    /// The fields that `decl` gives its type `id`, without those that cannot be resolved.
    fn declared_parts(
        &mut self,
        id: TypeId,
        decl: &GenericTypeTemplate,
        mut field_ty: impl FnMut(&mut Self, (usize, usize), &TypeExpr) -> Res<TypeId>,
    ) -> (Parts, Vec<RustError>) {
        let is_enum = matches!(decl.kind, GenericTypeKind::Enum(_));
        let value_ty = decl.repr.int_tag.map_or(TY_ISIZE, int_type);
        let (mut errors, mut variants) = (Vec::new(), Vec::new());
        let mut next: i128 = 0;
        if is_enum {
            self.types.known_variants(id).clear();
        }
        for (v, variant) in decl.variants().into_iter().enumerate() {
            if let Some(e) = variant.discriminant {
                match self.eval_const_expr(e, Some(value_ty), decl.mod_id, Some(id)) {
                    Ok((value, _)) => next = value.as_i128().unwrap_or(next),
                    Err(e) => errors.push(e),
                }
            }
            let mut info = EnumVariantInfo {
                name: String::from(variant.name),
                discriminant: next,
                is_tuple: variant.ctor == CtorKind::Tuple,
                fields: Vec::new(),
            };
            next = next.wrapping_add(1);
            if is_enum {
                self.types.known_variants(id).push(info.clone());
            }
            let count = variant.fields.len();
            for (f, declared) in variant.fields.into_iter().enumerate() {
                match field_ty(self, (v, f), declared.ty) {
                    Ok(ty) if f + 1 == count => {
                        self.types.set_last_field(id, ty);
                        info.fields.push(field((declared.name, ty)));
                    }
                    Ok(ty) => info.fields.push(field((declared.name, ty))),
                    Err(e) => errors.push(e),
                }
            }
            variants.push(info);
        }
        let path = &self.files[decl.file.0 as usize].path;
        let errors: Vec<_> = errors.into_iter().map(|e| e.or_in(path)).collect();
        if is_enum && !errors.is_empty() {
            self.types.known_variants(id).clear();
        }
        let parts = if is_enum {
            let is_windows = self.config.target.is_windows();
            Parts::Variants(tag_type(decl.repr, &variants, is_windows), variants)
        } else {
            Parts::Fields(variants.pop().map(|v| v.fields).unwrap_or_default())
        };
        (parts, errors)
    }
}
