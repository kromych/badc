//! Type, path, and core-type resolution, enum layout calculation, and attribute
//! parsing helpers.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use super::Sema;
use super::generics::*;
use super::scope::TypeName;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::names;
use crate::rust::token::IntSuffix;
use crate::rust::types::*;

impl Sema {
    pub(crate) fn int_suffix_to_type(&self, s: IntSuffix) -> TypeId {
        match s {
            IntSuffix::I8 => TY_I8,
            IntSuffix::I16 => TY_I16,
            IntSuffix::I32 => TY_I32,
            IntSuffix::I64 => TY_I64,
            IntSuffix::I128 => TY_I128,
            IntSuffix::Isize => TY_ISIZE,
            IntSuffix::U8 => TY_U8,
            IntSuffix::U16 => TY_U16,
            IntSuffix::U32 => TY_U32,
            IntSuffix::U64 => TY_U64,
            IntSuffix::U128 => TY_U128,
            IntSuffix::Usize => TY_USIZE,
        }
    }

    pub(crate) fn core_trait_id(&self, module: &str, name: &str) -> Option<TraitId> {
        match self.library_name(module, name)? {
            TypeName::Trait(id) => Some(id),
            _ => None,
        }
    }
}

pub(in crate::rust::sema) fn primitive_type(name: &str) -> Option<TypeId> {
    Some(match name {
        "bool" => TY_BOOL,
        "char" => TY_CHAR,
        "i8" => TY_I8,
        "i16" => TY_I16,
        "i32" => TY_I32,
        "i64" => TY_I64,
        "i128" => TY_I128,
        "isize" => TY_ISIZE,
        "u8" => TY_U8,
        "u16" => TY_U16,
        "u32" => TY_U32,
        "u64" => TY_U64,
        "u128" => TY_U128,
        "usize" => TY_USIZE,
        "f32" => TY_F32,
        "f64" => TY_F64,
        "str" => TY_STR,
        _ => return None,
    })
}

/// The intrinsic that the function `name` declares with the attribute `rustc_intrinsic`, whose
/// value replaces the name.
pub(super) fn intrinsic_of(attrs: &[Attr], name: &str) -> Option<String> {
    let is_it = |a: &&Attr| a.path.len() == 1 && a.path[0] == "rustc_intrinsic";
    let named = attrs.iter().find(is_it)?.args.text();
    Some(named.map_or_else(|| names::spelled(name).into_owned(), String::from))
}

/// The unstable features that the attributes of a crate turn on.
pub(super) fn features_of(attrs: &[Attr]) -> BTreeSet<String> {
    let attrs = attrs.iter().filter(|a| a.path == ["feature"]);
    attrs.flat_map(|a| a.args.words()).collect()
}

pub(super) fn is_test_attr(attrs: &[Attr]) -> bool {
    attrs.iter().any(|a| {
        (a.path.len() == 1 && a.path[0] == "test")
            || (a.path.last().is_some_and(|s| s == "test") && a.path.iter().any(|s| s == "prelude"))
    })
}

pub(super) fn attr_str(attrs: &[Attr], name: &str) -> Option<String> {
    let mut attrs = attrs.iter().filter(|a| a.path == [name]);
    attrs.find_map(|a| a.args.text().map(String::from))
}

/// What the attributes of a type say about its layout, and the errors in that.
pub(super) fn parse_repr_attrs(attrs: &[Attr]) -> (Repr, Vec<RustError>) {
    let mut repr = Repr::default();
    let mut errors = Vec::new();
    let error = |at: &Attr, message| RustError::new(Phase::Sema, at.span, message);
    for a in attrs {
        let [name] = &a.path[..] else {
            continue;
        };
        let value = || a.args.numbers().next();
        match name.as_str() {
            "repr" => {
                let items = a.args.items().ok();
                let items = items.filter(|_| matches!(a.args, AttrArgs::Group(..)));
                let Some(items) = items else {
                    errors.push(error(a, MALFORMED_REPR));
                    continue;
                };
                for item in items {
                    let wrong = read_repr(&item, &mut repr).err();
                    errors.extend(wrong.map(|message| error(a, message)));
                }
            }
            "lang" => repr.is_cell |= a.args.text() == Some("unsafe_cell"),
            "rustc_layout_scalar_valid_range_start" => repr.first_value = value(),
            "rustc_layout_scalar_valid_range_end" => repr.last_value = value(),
            "badc_range_arguments" => repr.has_range_arguments = true,
            "badc_pass_by_address" => repr.is_passed_by_address = true,
            _ => {}
        }
    }
    (repr, errors)
}

const MALFORMED_REPR: &str = "malformed `repr` attribute input";

/// Reads a hint (Reference, `layout.repr`).
fn read_repr(item: &MetaItem, repr: &mut Repr) -> Result<(), &'static str> {
    let MetaItem::Path(meta) = item else {
        return Err(MALFORMED_REPR);
    };
    let value = match &meta.args {
        AttrArgs::Empty => None,
        args => match args.items().as_deref() {
            Ok([MetaItem::Literal(MetaValue::Int(n), _)]) => {
                Some(u32::try_from(*n).unwrap_or(u32::MAX))
            }
            _ => return Err(MALFORMED_REPR),
        },
    };
    let [name] = &meta.path[..] else {
        return Err(MALFORMED_REPR);
    };
    let name = name.as_str();
    if let Some(value) = value.filter(|_| matches!(name, "packed" | "align")) {
        if !value.is_power_of_two() {
            return Err("invalid alignment value: not a power of two");
        }
        if value > 1 << 29 {
            return Err("invalid alignment value: larger than 2^29");
        }
    }
    let before = *repr;
    match (name, value) {
        ("Rust", None) => repr.is_rust = true,
        ("C", None) => repr.is_c = true,
        ("transparent", None) => repr.is_transparent = true,
        ("simd", None) => repr.is_simd = true,
        ("packed", _) => {
            let to = value.unwrap_or(1);
            repr.packed = Some(before.packed.map_or(to, |p| p.min(to)));
            if before.packed.is_some_and(|other| other != to) {
                return Err("type has conflicting packed representation hints");
            }
        }
        ("align", Some(_)) => repr.align = before.align.max(value),
        (name, None) => {
            let kind = IntKind::from_repr_name(name).ok_or(MALFORMED_REPR)?;
            repr.int_tag = Some(kind);
        }
        (_, Some(_)) => return Err(MALFORMED_REPR),
    }
    let has_other_tag = before.int_tag.is_some() && before.int_tag != repr.int_tag;
    if has_other_tag || repr.is_rust && (repr.is_c || repr.int_tag.is_some()) {
        return Err("conflicting representation hints");
    }
    Ok(())
}

/// What the attribute `inline` asks for.
pub(super) fn inline_of(attrs: &[Attr]) -> Inline {
    let Some(attr) = attrs.iter().rfind(|a| a.path == ["inline"]) else {
        return Inline::Auto;
    };
    match attr.args.words().next().as_deref() {
        Some("always") => Inline::Always,
        Some("never") => Inline::Never,
        _ => Inline::Hint,
    }
}

pub(super) fn extract_link_lib_and_kind(attrs: &[Attr]) -> Option<(String, Option<String>)> {
    extract_link_attrs(attrs).into_iter().next()
}

pub(super) fn extract_link_attrs(attrs: &[Attr]) -> Vec<(String, Option<String>)> {
    let links = attrs.iter().filter(|a| a.path == ["link"]);
    let links = links.filter_map(|a| Some((a.args.value_of("name")?, a.args.value_of("kind"))));
    links.collect()
}

pub(crate) fn type_expr_has_impl_trait(te: &TypeExpr) -> bool {
    te.any(&mut |part| matches!(part, TypePart::Type(t) if t.is_impl_trait()))
}

/// The attributes that derive the trait, each as often as it names that.
pub(crate) fn derives_of<'a>(
    attrs: &'a [Attr],
    trait_name: &str,
) -> impl Iterator<Item = &'a Attr> {
    attrs.iter().flat_map(move |a| {
        let traits = match &a.args {
            AttrArgs::Traits(traits) => &traits[..],
            _ => &[],
        };
        core::iter::repeat_n(a, traits.iter().filter(|t| **t == trait_name).count())
    })
}

/// The attribute that derives the trait.
pub(crate) fn derive_of<'a>(attrs: &'a [Attr], trait_name: &str) -> Option<&'a Attr> {
    derives_of(attrs, trait_name).next()
}

pub(crate) fn has_derive(attrs: &[Attr], trait_name: &str) -> bool {
    derive_of(attrs, trait_name).is_some()
}

pub(crate) fn has_derive_const(attrs: &[Attr], trait_name: &str) -> bool {
    let is_const = |a: &Attr| a.path.last().map(String::as_str) == Some("derive_const");
    derives_of(attrs, trait_name).any(is_const)
}
