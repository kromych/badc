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

pub(super) fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs.iter().any(|a| a.path.len() == 1 && a.path[0] == name)
}

/// The intrinsic that the function `name` declares with the attribute `rustc_intrinsic`, whose
/// value replaces the name.
pub(super) fn intrinsic_of(attrs: &[Attr], name: &str) -> Option<String> {
    let is_it = |a: &&Attr| a.path.len() == 1 && a.path[0] == "rustc_intrinsic";
    Some(match &attrs.iter().find(is_it)?.args {
        AttrArgs::EqStr(s) => s.clone(),
        _ => names::spelled(name).into_owned(),
    })
}

/// The unstable features that the attributes of a crate turn on.
pub(super) fn features_of(attrs: &[Attr]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for attr in attrs.iter().filter(|a| a.path == ["feature"]) {
        if let AttrArgs::List(list) = &attr.args {
            out.extend(list.iter().filter_map(|meta| match meta {
                AttrMeta::Word(name) => Some(name.clone()),
                _ => None,
            }));
        }
    }
    out
}

pub(super) fn is_test_attr(attrs: &[Attr]) -> bool {
    attrs.iter().any(|a| {
        (a.path.len() == 1 && a.path[0] == "test")
            || (a.path.last().is_some_and(|s| s == "test") && a.path.iter().any(|s| s == "prelude"))
    })
}

pub(super) fn attr_str(attrs: &[Attr], name: &str) -> Option<String> {
    for a in attrs {
        if a.path.len() == 1
            && a.path[0] == name
            && let AttrArgs::EqStr(s) = &a.args
        {
            return Some(s.clone());
        }
    }
    None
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
        match (name.as_str(), &a.args) {
            ("repr", AttrArgs::List(items)) => {
                for item in items {
                    let wrong = read_repr(item, &mut repr).err();
                    errors.extend(wrong.map(|message| error(a, message)));
                }
            }
            ("repr", _) => errors.push(error(a, MALFORMED_REPR)),
            ("lang", AttrArgs::EqStr(item)) => {
                repr.is_cell |= item == "unsafe_cell";
            }
            ("rustc_layout_scalar_valid_range_start", AttrArgs::List(items)) => {
                repr.first_value = first_int(items).map(|n| n as u128);
            }
            ("badc_range_arguments", _) => repr.has_range_arguments = true,
            ("badc_pass_by_address", _) => repr.is_passed_by_address = true,
            ("rustc_layout_scalar_valid_range_end", AttrArgs::List(items)) => {
                repr.last_value = first_int(items).map(|n| n as u128);
            }
            _ => {}
        }
    }
    (repr, errors)
}

const MALFORMED_REPR: &str = "malformed `repr` attribute input";

/// Reads a hint (Reference, `layout.repr`).
fn read_repr(item: &AttrMeta, repr: &mut Repr) -> Result<(), &'static str> {
    let (name, value) = match item {
        AttrMeta::Word(name) => (name.as_str(), None),
        AttrMeta::List { name, items } => match items[..] {
            [AttrMeta::Int(n)] => (name.as_str(), Some(u32::try_from(n).unwrap_or(u32::MAX))),
            _ => return Err(MALFORMED_REPR),
        },
        _ => return Err(MALFORMED_REPR),
    };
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

fn first_int(items: &[AttrMeta]) -> Option<i64> {
    match items.first() {
        Some(AttrMeta::Int(n)) => Some(*n),
        _ => None,
    }
}

/// What the attribute `inline` asks for.
pub(super) fn inline_of(attrs: &[Attr]) -> Inline {
    let Some(attr) = attrs.iter().rfind(|a| a.path == ["inline"]) else {
        return Inline::Auto;
    };
    match &attr.args {
        AttrArgs::List(items) => match &items[..] {
            [AttrMeta::Word(w)] if w == "always" => Inline::Always,
            [AttrMeta::Word(w)] if w == "never" => Inline::Never,
            _ => Inline::Hint,
        },
        _ => Inline::Hint,
    }
}

pub(super) fn extract_link_lib_and_kind(attrs: &[Attr]) -> Option<(String, Option<String>)> {
    extract_link_attrs(attrs).into_iter().next()
}

pub(super) fn extract_link_attrs(attrs: &[Attr]) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    for a in attrs {
        if a.path.len() == 1
            && a.path[0] == "link"
            && let AttrArgs::List(items) = &a.args
        {
            let mut name: Option<String> = None;
            let mut kind: Option<String> = None;
            for m in items {
                if let AttrMeta::NameValue { key, val } = m {
                    if key == "name" {
                        name = Some(val.clone());
                    } else if key == "kind" {
                        kind = Some(val.clone());
                    }
                }
            }
            if let Some(n) = name {
                out.push((n, kind));
            }
        }
    }
    out
}

pub(crate) fn type_expr_has_impl_trait(te: &TypeExpr) -> bool {
    te.any(&mut |part| matches!(part, TypePart::Type(t) if t.is_impl_trait()))
}

/// The attributes that derive the trait, each as often as it names that.
pub(crate) fn derives_of<'a>(
    attrs: &'a [Attr],
    trait_name: &str,
) -> impl Iterator<Item = &'a Attr> {
    let is_it = move |m: &AttrMeta| match m {
        AttrMeta::Word(w) => {
            let path = w.strip_suffix(trait_name);
            path.is_some_and(|path| path.is_empty() || path.ends_with("::"))
        }
        _ => false,
    };
    attrs.iter().flat_map(move |a| {
        let name = a.path.last().map(String::as_str);
        let is_derive = matches!(name, Some("derive" | "derive_const"));
        let items = match &a.args {
            AttrArgs::List(items) if is_derive => &items[..],
            _ => &[],
        };
        core::iter::repeat_n(a, items.iter().filter(|m| is_it(m)).count())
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
    for a in attrs {
        if a.path.last().map(String::as_str) == Some("derive_const")
            && let AttrArgs::List(items) = &a.args
        {
            for m in items {
                if let AttrMeta::Word(w) = m
                    && (w == trait_name
                        || w.strip_suffix(trait_name)
                            .is_some_and(|p| p.ends_with("::")))
                {
                    return true;
                }
            }
        }
    }
    false
}
