//! Generic item templates, substitution environments, structural type
//! unification, and on-demand monomorphization for functions, methods,
//! structs, enums, unions, and type aliases.

mod traits;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::Sema;
use super::scope::TypeName;
use super::typeck::ty::AdtId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenericTypeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenericFnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraitId(pub u32);

#[derive(Debug, Clone)]
pub(crate) struct TraitTemplate {
    pub mod_id: usize,
    pub decl: Rc<TraitDecl>,
}

#[derive(Debug, Clone)]
pub(crate) struct TraitImplTemplate {
    pub mod_id: usize,
    /// The crate with which the impl becomes part of a program.
    pub krate: usize,
    pub trait_id: Option<TraitId>,
    pub block: Rc<ImplBlock>,
}

#[derive(Debug, Clone)]
pub(crate) enum GenericTypeKind {
    Adt {
        name_span: Span,
        where_clause: WhereClause,
        body: AdtBody,
        hints: Option<ReprAttr>,
    },
    Alias {
        ty: TypeExpr,
        /// Its bounds only tell which associated types short paths name.
        where_clause: WhereClause,
    },
    /// `type Name;` in an extern block
    Foreign,
}

impl GenericTypeKind {
    /// What messages call such an item.
    pub fn name(&self) -> &'static str {
        match self {
            GenericTypeKind::Adt { body, .. } => body.kind(),
            GenericTypeKind::Alias { .. } => "type alias",
            GenericTypeKind::Foreign => "foreign type",
        }
    }
}

/// The attribute with the representation of a type.
#[derive(Debug, Clone)]
pub(crate) struct ReprAttr {
    pub span: Span,
    pub errors: Vec<RustError>,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericTypeTemplate {
    pub mod_id: usize,
    pub span: Span,
    pub name: String,
    pub generics: GenericParams,
    pub repr: Repr,
    pub kind: GenericTypeKind,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericFnTemplate {
    pub mod_id: usize,
    pub name: String,
    pub decl: FnDecl,
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericImplTemplate {
    pub mod_id: usize,
    pub block: Rc<ImplBlock>,
}

pub(super) const MAX_MONO_INSTANCES: usize = 4_194_304;

impl Sema {
    pub(crate) fn resolve_generic_type_path(
        &self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<GenericTypeId> {
        match self.name_if_usable(segs, mod_id)? {
            TypeName::Adt(AdtId::Generic(id)) | TypeName::Alias(id) => Some(id),
            _ => None,
        }
    }

    pub(crate) fn resolve_trait_path(&self, segs: &[String], mod_id: usize) -> Option<TraitId> {
        match self.name_if_usable(segs, mod_id)? {
            TypeName::Trait(id) => Some(id),
            _ => None,
        }
    }

    pub(crate) fn format_mono_name(&self, base: &str, args: &[MonoArg]) -> String {
        if args.is_empty() {
            return String::from(base);
        }
        let parts: Vec<String> = args
            .iter()
            .map(|a| match a {
                MonoArg::Type(t) => self.types.type_name(*t),
                MonoArg::Const(v) => format!("{v}"),
            })
            .collect();
        format!("{base}<{}>", parts.join(", "))
    }
}
