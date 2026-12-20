//! Enum-to-union coercion: Zig's `coerceEnumToUnion`.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Sema;
use super::comptime_val::{ComptimeVal, int_value, no_possible_value, one_possible_value};
use crate::zig::span::Span;
use crate::zig::types::{FileId, TypeId, TypeKind};

/// What a value of an enum or an enum literal coerces to as a union.
pub enum EnumToUnion {
    /// The comptime-known value names this field, whose type has one value.
    Field(usize),
    /// A run-time value, which every field's type admits with one value.
    Runtime,
    /// The coercion is invalid and has been reported.
    Invalid,
}

impl Sema {
    /// The coercion of a value of `src_ty`, `val` when comptime-known, to the
    /// union `dst`: `dst` is tagged, the value is of its tag type or a
    /// literal naming a tag, and the fields the value can select have one
    /// value each; a run-time value also needs an exhaustive tag type.
    pub fn enum_to_union(
        &mut self,
        file: FileId,
        span: Span,
        (src_ty, val): (TypeId, Option<&ComptimeVal>),
        dst: TypeId,
    ) -> EnumToUnion {
        let TypeKind::Union(u) = self.types.get(dst).clone() else {
            return EnumToUnion::Invalid;
        };
        let (dn, sn) = (self.types.type_name(dst), self.types.type_name(src_ty));
        let union_note = || (dst, None, String::from("union declared here"));
        let Some(tag_ty) = u.tag_ty else {
            let cannot = (
                dst,
                Some(""),
                String::from("cannot coerce enum to untagged union"),
            );
            let msg = format!("expected type `{dn}`, found `{sn}`");
            self.err_with_decl_notes(file, span, &msg, [cannot, union_note()]);
            return EnumToUnion::Invalid;
        };
        let TypeKind::Enum(e) = self.types.get(tag_ty).clone() else {
            return EnumToUnion::Invalid;
        };
        let tn = self.types.type_name(tag_ty);
        if src_ty != tag_ty && src_ty != TypeId::ENUM_LITERAL {
            self.err_coercion(file, span, src_ty, tag_ty);
            return EnumToUnion::Invalid;
        }
        let tag = match val {
            Some(ComptimeVal::EnumLiteral(name)) => match e.fields.iter().find(|f| &f.name == name)
            {
                Some(f) => Some(f.value().clone()),
                None => {
                    let msg = format!("no field named `{name}` in enum `{tn}`");
                    let note = (tag_ty, None, String::from("enum declared here"));
                    self.err_with_decl_notes(file, span, &msg, [note]);
                    return EnumToUnion::Invalid;
                }
            },
            Some(v @ (ComptimeVal::Int(_) | ComptimeVal::BigInt(_))) => Some(v.clone()),
            _ => None,
        };
        if let Some(v) = tag {
            let Some(idx) = u.field_with_tag(&self.types, &v) else {
                let shown = int_value(&self.types, &v, e.backing_ty).map(|n| format!("{n}"));
                let shown = shown.unwrap_or_default();
                let msg = format!("union `{dn}` has no tag with value `@fromBackingInt({shown})`");
                self.err_with_decl_notes(file, span, &msg, [union_note()]);
                return EnumToUnion::Invalid;
            };
            let f = &u.fields[idx];
            if one_possible_value(&self.types, f.ty).is_some() {
                return EnumToUnion::Field(idx);
            }
            let ft = self.types.type_name(f.ty);
            let msg = match no_possible_value(&self.types, f.ty) {
                true => format!("cannot initialize union field with uninstantiable type `{ft}`"),
                false => format!(
                    "coercion from enum `{sn}` to union `{dn}` must initialize `{ft}` field `{}`",
                    f.name
                ),
            };
            let field = (
                dst,
                Some(f.name.as_str()),
                format!("field `{}` declared here", f.name),
            );
            self.err_with_decl_notes(file, span, &msg, [field, union_note()]);
            return EnumToUnion::Invalid;
        }
        if e.non_exhaustive {
            let msg = format!("runtime coercion to union `{dn}` from non-exhaustive enum");
            let note = (tag_ty, None, String::from("enum declared here"));
            self.err_with_decl_notes(file, span, &msg, [note]);
            return EnumToUnion::Invalid;
        }
        let notes: Vec<_> = (u.fields.iter())
            .filter(|f| one_possible_value(&self.types, f.ty).is_none())
            .map(|f| {
                let kind = match no_possible_value(&self.types, f.ty) {
                    true => "uninstantiable type",
                    false => "type",
                };
                let ft = self.types.type_name(f.ty);
                let text = format!("field `{}` has {kind} `{ft}`", f.name);
                (dst, Some(f.name.as_str()), text)
            })
            .chain([union_note()])
            .collect();
        if notes.len() == 1 {
            return EnumToUnion::Runtime;
        }
        let msg =
            format!("runtime coercion from enum `{tn}` to union `{dn}` which has non-void fields");
        self.err_with_decl_notes(file, span, &msg, notes);
        EnumToUnion::Invalid
    }
}
