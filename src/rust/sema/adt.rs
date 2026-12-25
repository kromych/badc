//! Structs, unions, and enums: their declarations, and the fields of their types.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Sema;
use super::generics::{GenericTypeId, GenericTypeKind, GenericTypeTemplate};
use super::resolve::{has_attr, parse_repr_attrs};
use super::typeck::defs::{AdtKind, CtorKind, Res, Scope};
use super::typeck::ty::{AdtId, Args};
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
            GenericTypeKind::Alias(_) | GenericTypeKind::Foreign => Vec::new(),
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

    /// The type of the name `name` that this declares, whose parts are not known.
    pub(super) fn named_type(&self, name: String) -> TypeKind {
        let repr = self.repr;
        match &self.kind {
            GenericTypeKind::Adt {
                body: AdtBody::Union(_),
                ..
            } => TypeKind::Union(UnionType {
                name,
                repr,
                fields: Known::NOT_YET,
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
                variants: Known::NOT_YET,
                size: 0,
                align: 1,
                niche: None,
                tagless_zst: false,
            })),
            kind => {
                let is_tuple = matches!(kind, GenericTypeKind::Adt { body: AdtBody::Struct(d), .. }
                    if matches!(d, StructKind::Tuple(_)));
                TypeKind::named_struct(name, is_tuple, repr)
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
                name_span: decl.name_span,
                where_clause: decl.where_clause,
                body: decl.body,
            },
        };
        decl.repr.keeps_last = decl.has_open_tail();
        self.declare_nominal(Rc::new(decl), attrs, vis);
    }

    /// Declares a type of an extern block.
    pub(super) fn declare_foreign_type(
        &mut self,
        (mod_id, span): (usize, Span),
        ForeignTypeDecl { name }: ForeignTypeDecl,
        attrs: Vec<Attr>,
        vis: Vis,
    ) {
        let decl = GenericTypeTemplate {
            mod_id,
            span,
            name,
            generics: Vec::new(),
            repr: Repr::default(),
            kind: GenericTypeKind::Foreign,
        };
        self.declare_nominal(Rc::new(decl), attrs, vis);
    }

    /// Declares a type that differs from all others.
    fn declare_nominal(&mut self, decl: Rc<GenericTypeTemplate>, attrs: Vec<Attr>, vis: Vis) {
        let (id, target) = if decl.generics.is_empty() {
            let ty = self.types.declare(decl.named_type(decl.name.clone()));
            self.plain_types.insert(ty, Rc::clone(&decl));
            (AdtId::Plain(ty), Some(ty))
        } else {
            self.generic_types.push(Rc::clone(&decl));
            let id = GenericTypeId(self.generic_types.len() as u32 - 1);
            (AdtId::Generic(id), None)
        };
        if let AdtId::Generic(id) = id
            && has_attr(&attrs, "badc_allocator_parameter")
        {
            self.allocating.insert(id);
        }
        if has_attr(&attrs, "non_exhaustive") {
            self.non_exhaustive.insert(id);
        }
        self.declare_adt_name(decl.mod_id, &decl.name, id, vis);
        self.queue_derives(decl, attrs, target);
    }

    /// The declaration of the type `ty`, if it is a struct, union, or enum of the source.
    pub(crate) fn declaration(&self, ty: TypeId) -> Option<&Rc<GenericTypeTemplate>> {
        match self.mono_type_origin.get(&ty) {
            Some((gid, _)) => Some(&self.generic_types[gid.0 as usize]),
            None => self.plain_types.get(&ty),
        }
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

    /// The parts that the declaration `adt` gives its type `id` for the arguments `args`.
    pub(super) fn declared_parts(&mut self, id: TypeId, adt: AdtId, args: &Args) -> Res<Parts> {
        let (decl, info) = (self.adt_decl(adt)?, self.adt_info(adt)?);
        let is_enum = info.kind == AdtKind::Enum;
        let max = match self.types.int_kind(decl.discriminant_ty()) {
            Some(kind) if kind.bits() < 128 => kind.limits().1,
            _ => i128::MAX,
        };
        let mut variants = Vec::with_capacity(info.variants.len());
        let mut next: i128 = 0;
        for (v, variant) in decl.variants().into_iter().enumerate() {
            if let Some(e) = variant.discriminant {
                next = self.explicit_discriminant(id, v, e, &decl)?;
            } else if is_enum && next > max {
                let message = "enum discriminant overflowed";
                return Err(RustError::new(Phase::Sema, variant.span, message));
            }
            let mut fields = Vec::with_capacity(variant.fields.len());
            for (f, declared) in info.variants[v].fields.iter().zip(variant.fields) {
                let ty = self.instance_ty(f.ty, args)?;
                fields.push(field((declared.name, self.name_type(ty)?)));
            }
            variants.push(EnumVariantInfo {
                name: String::from(variant.name),
                discriminant: next,
                is_tuple: variant.ctor == CtorKind::Tuple,
                fields,
            });
            next = next.wrapping_add(1);
        }
        Ok(if is_enum {
            let is_windows = self.config.target.is_windows();
            Parts::Variants(tag_type(decl.repr, &variants, is_windows), variants)
        } else {
            Parts::Fields(variants.pop().map(|v| v.fields).unwrap_or_default())
        })
    }
}
