//! Structs, unions, and enums: their declarations, and the fields of their types.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Sema;
use super::generics::{GenericTypeId, GenericTypeKind, GenericTypeTemplate, MonoArg};
use super::resolve::{has_attr, parse_repr_attrs};
use super::typeck::defs::{CtorKind, Res, Scope};
use super::typeck::ty::AdtId;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::types::*;

/// What a struct or union consists of, or a variant of an enum.
pub(crate) struct DeclaredVariant<'a> {
    pub name: &'a str,
    pub ctor: CtorKind,
    pub fields: Vec<DeclaredField<'a>>,
    pub discriminant: Option<&'a Expr>,
    pub span: Span,
}

impl<'a> DeclaredVariant<'a> {
    fn new(name: &'a str, kind: &'a StructKind) -> Self {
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
            discriminant: None,
            span: Span::DUMMY,
        }
    }
}

impl GenericTypeTemplate {
    /// The variants of an enum, the only one of a struct or a union, none of an alias.
    pub(crate) fn variants(&self) -> Vec<DeclaredVariant<'_>> {
        match &self.kind {
            GenericTypeKind::Adt {
                body: AdtBody::Struct(d),
                ..
            } => {
                vec![DeclaredVariant::new(&self.name, d)]
            }
            GenericTypeKind::Adt {
                body: AdtBody::Union(d),
                ..
            } => vec![DeclaredVariant {
                name: &self.name,
                ctor: CtorKind::Named,
                fields: d.iter().map(DeclaredField::from).collect(),
                discriminant: None,
                span: self.span,
            }],
            GenericTypeKind::Adt {
                body: AdtBody::Enum(d),
                ..
            } => {
                let variants = d.iter();
                let new = variants.map(|v| DeclaredVariant {
                    discriminant: v.discriminant.as_ref(),
                    span: v.span,
                    ..DeclaredVariant::new(&v.name, &v.kind)
                });
                new.collect()
            }
            GenericTypeKind::Alias(_) => Vec::new(),
        }
    }

    /// The index of the variant `name` of an enum.
    pub(crate) fn variant(&self, name: &str) -> Option<u32> {
        let GenericTypeKind::Adt {
            body: AdtBody::Enum(d),
            ..
        } = &self.kind
        else {
            return None;
        };
        let index = d.iter().position(|v| v.name == name);
        index.map(|i| i as u32)
    }

    /// The type of the discriminants of an enum.
    pub(crate) fn discriminant_ty(&self) -> TypeId {
        self.repr.int_tag.map_or(TY_ISIZE, int_type)
    }

    /// The type of the name `name` that this declares, without its fields.
    fn empty_type(&self, name: String) -> TypeKind {
        let repr = self.repr;
        match &self.kind {
            GenericTypeKind::Adt {
                body: AdtBody::Union(_),
                ..
            } => TypeKind::Union(UnionType {
                name,
                repr,
                fields: Vec::new(),
                size: 0,
                align: 1,
            }),
            GenericTypeKind::Adt {
                body: AdtBody::Enum(_),
                ..
            } => TypeKind::Enum(Rc::new(EnumType {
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
                let is_tuple = matches!(kind, GenericTypeKind::Adt { body: AdtBody::Struct(d), .. }
                    if matches!(d, StructKind::Tuple(_)));
                TypeKind::empty_struct(name, is_tuple, repr)
            }
        }
    }

    /// Whether the type of the last field depends on a type parameter, so that the field can
    /// be one without a size.
    fn has_open_tail(&self) -> bool {
        let GenericTypeKind::Adt {
            body: AdtBody::Struct(d),
            ..
        } = &self.kind
        else {
            return false;
        };
        let fields = d.fields();
        let depends = |g: &GenericParam| match (g, fields.last()) {
            (GenericParam::Type(p), Some(last)) => last.ty.any(&mut |part| match part {
                TypePart::Type(t) => matches!(&t.kind, TypeExprKind::Path { segs, .. }
                    if segs.first() == Some(&p.name)),
                TypePart::Const(_) => false,
            }),
            _ => false,
        };
        self.generics.iter().any(depends)
    }
}

impl Sema {
    /// Declares a struct, union, or enum with the visibility `vis`.
    pub(super) fn declare_adt(
        &mut self,
        mod_id: usize,
        decl: AdtDecl,
        attrs: Vec<Attr>,
        vis: Vis,
        span: Span,
    ) {
        let mut decl = GenericTypeTemplate {
            mod_id,
            span,
            name: decl.name,
            generics: decl.generics,
            repr: parse_repr_attrs(&attrs),
            kind: GenericTypeKind::Adt {
                where_clause: decl.where_clause,
                body: decl.body,
            },
        };
        decl.repr.keeps_last = decl.has_open_tail();
        let decl = Rc::new(decl);
        let (id, target) = if decl.generics.is_empty() {
            let ty = self.types.declare(decl.empty_type(decl.name.clone()));
            self.plain_types.insert(ty, Rc::clone(&decl));
            self.pending_types.insert(ty);
            (AdtId::Plain(ty), Some(ty))
        } else {
            self.generic_types.push(Rc::clone(&decl));
            let id = GenericTypeId(self.generic_types.len() as u32 - 1);
            (AdtId::Generic(id), None)
        };
        if has_attr(&attrs, "non_exhaustive") {
            self.non_exhaustive.insert(id);
        }
        self.declare_adt_name(mod_id, &decl.name, id, vis);
        self.queue_derives(decl, attrs, target);
    }

    /// The declaration of the type `ty`, if it is a struct, union, or enum of the source.
    pub(crate) fn declaration(&self, ty: TypeId) -> Option<&Rc<GenericTypeTemplate>> {
        match self.mono_type_origin.get(&ty) {
            Some((gid, _)) => Some(&self.generic_types[gid.0 as usize]),
            None => self.plain_types.get(&ty),
        }
    }

    pub(super) fn plain_parts(&mut self, id: TypeId) -> (Parts, Vec<RustError>) {
        let decl = Rc::clone(&self.plain_types[&id]);
        self.declared_parts(id, &decl, |sema, _, ty| {
            sema.declared_type(ty, decl.mod_id, Some(id))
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
        self.types.expect(id);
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
        Err(RustError::new(Phase::Sema, decl.span, msg))
    }

    /// The value of the discriminant that the variant `index` of the enum `id` declares.
    fn explicit_discriminant(
        &mut self,
        id: TypeId,
        index: usize,
        value: &Expr,
        decl: &GenericTypeTemplate,
    ) -> Res<i128> {
        let ty = decl.discriminant_ty();
        let evaluate = |s: &mut Self| {
            let scope = Rc::new(Scope {
                mod_id: decl.mod_id,
                self_ty: Some(s.ty_of(id)),
                ..Scope::default()
            });
            Ok(s.expr_value(value, ty, scope)?
                .as_i128()
                .unwrap_or_default())
        };

        let cycle = |_: &Self| {
            let message = format!(
                "cycle detected when evaluating a discriminant of `{}`",
                decl.name
            );
            RustError::new(Phase::Sema, value.span, message)
        };
        self.query(|s| &mut s.discriminants, (id, index), cycle, evaluate)
    }

    /// The discriminant of a variant of the enum `id`, whose layout need not be known.
    pub(crate) fn discriminant(&mut self, id: TypeId, index: usize) -> Res<i128> {
        let Some(decl) = self.declaration(id).cloned() else {
            return Ok(index as i128);
        };
        let variants = decl.variants();
        let explicit = |v: &(usize, &DeclaredVariant<'_>)| v.1.discriminant.is_some();
        let known = variants.iter().enumerate().take(index + 1).rfind(explicit);
        let Some((at, value)) = known.and_then(|(i, v)| Some((i, v.discriminant?))) else {
            return Ok(index as i128);
        };
        let first = self.explicit_discriminant(id, at, value, &decl)?;
        Ok(first.wrapping_add((index - at) as i128))
    }

    /// The fields that `decl` gives its type `id`, without those that cannot be resolved.
    fn declared_parts(
        &mut self,
        id: TypeId,
        decl: &GenericTypeTemplate,
        mut field_ty: impl FnMut(&mut Self, (usize, usize), &TypeExpr) -> Res<TypeId>,
    ) -> (Parts, Vec<RustError>) {
        let is_enum = matches!(
            decl.kind,
            GenericTypeKind::Adt {
                body: AdtBody::Enum(_),
                ..
            }
        );
        let (mut errors, mut variants) = (Vec::new(), Vec::new());
        let mut next: i128 = 0;
        let max = match self.types.int_kind(decl.discriminant_ty()) {
            Some(kind) if kind.bits() < 128 => kind.limits().1,
            _ => i128::MAX,
        };
        if is_enum {
            self.types.known_variants(id).clear();
        }
        for (v, variant) in decl.variants().into_iter().enumerate() {
            if let Some(e) = variant.discriminant {
                match self.explicit_discriminant(id, v, e, decl) {
                    Ok(value) => next = value,
                    Err(e) => errors.push(e),
                }
            } else if is_enum && next > max {
                let message = "enum discriminant overflowed";
                errors.push(RustError::new(Phase::Sema, variant.span, message));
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
            // The last field decides whether pointers to the type are wide. The types of the
            // others can depend on the size of such a pointer.
            let mut declared = variant.fields.into_iter().enumerate();
            let last = declared.next_back().map(|(f, last)| {
                let ty = field_ty(self, (v, f), last.ty);
                if let Ok(ty) = ty {
                    self.types.set_last_field(id, ty);
                }
                (last.name, ty)
            });
            for (f, declared) in declared {
                match field_ty(self, (v, f), declared.ty) {
                    Ok(ty) => info.fields.push(field((declared.name, ty))),
                    Err(e) => errors.push(e),
                }
            }
            if let Some((name, ty)) = last {
                match ty {
                    Ok(ty) => info.fields.push(field((name, ty))),
                    Err(e) => errors.push(e),
                }
            }
            variants.push(info);
        }
        let at = |e: RustError| e.or_at(decl.span);
        let errors: Vec<_> = errors.into_iter().map(at).collect();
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
