//! The fields that struct literals, struct patterns, and assignments to struct literals name.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::super::scope::hints::nearest;
use super::body::*;
use super::coerce::Derefs;
use super::defs::*;
use super::ty::*;
use crate::rust::ast::FieldName;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// What follows the fields of a struct literal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rest {
    None,
    /// `..`: the other fields have their default values.
    Defaults,
    /// `..value`
    Base,
}

/// A field that a literal or a pattern names.
#[derive(Clone, Copy)]
pub(super) struct FieldUse<'a> {
    name: &'a str,
    /// The place of its value or pattern.
    value: Span,
}

impl<'a> FieldUse<'a> {
    pub fn new(name: &'a str, value: Span) -> Self {
        Self { name, value }
    }
}

/// What a type itself has under the name of a field.
pub(super) enum OwnField {
    /// The index and the type of the field.
    Yes(u32, Ty),
    /// The message about a field that cannot be used here.
    Private(String),
    No,
}

impl Checker<'_> {
    /// The field `field` of the type `ty`, not of what it dereferences to.
    pub(super) fn own_field(&mut self, ty: Ty, field: &FieldName) -> Res<OwnField> {
        let (id, args) = match self.kind(ty) {
            TyKind::Adt(id, args) => (id, args),
            TyKind::Tuple(ts) => {
                let FieldName::Index(i) = field else {
                    return Ok(OwnField::No);
                };
                let ty = ts.get(*i as usize);
                return Ok(ty.map_or(OwnField::No, |&t| OwnField::Yes(*i, t)));
            }
            _ => return Ok(OwnField::No),
        };
        let info = self.sema.adt_info(id)?;
        let variant = info.variants.first();
        let Some(v) = variant.filter(|_| info.kind != AdtKind::Enum) else {
            return Ok(OwnField::No);
        };
        let name = field.to_string();
        let symbol = self.sema.tys.symbol(&name);
        let Some(i) = v.fields.iter().position(|f| f.name == symbol) else {
            return Ok(OwnField::No);
        };
        if self.is_private(&info, &v.fields[i]) {
            let owner = self.owner_of_fields(&Variant { adt: id, index: 0 }, &info);
            let message = format!("field `{name}` of {owner} is private");
            return Ok(OwnField::Private(message));
        }
        let ty = self.sema.tys.subst(v.fields[i].ty, &args);
        Ok(OwnField::Yes(i as u32, self.normalize(ty)))
    }

    pub(super) fn no_field<T>(&mut self, ty: Ty, field: &FieldName, at: Span) -> Res<T> {
        let (name, shown) = (field.to_string(), self.show(ty));
        if let Ok(Some(_)) = self.probe(|s| s.find_method(ty, &name)) {
            let message = format!("attempted to take value of method `{name}` on type `{shown}`");
            let error = RustError::new(Phase::Sema, at, message);
            return Err(error.with_note(Span::DUMMY, format!("`{name}()` calls the method")));
        }
        let message = format!("no field `{name}` on type `{shown}`");
        let error = RustError::new(Phase::Sema, at, message);
        Err(match nearest(&name, self.usable_fields(ty)) {
            Some(near) => {
                error.with_note(Span::DUMMY, format!("there is a similar name: `{near}`"))
            }
            None => error,
        })
    }

    /// The names of the fields that `x.name` can mean for an `x` of the type `ty`.
    pub(super) fn usable_fields(&mut self, ty: Ty) -> Vec<String> {
        let mut names = Vec::new();
        let mut derefs = Derefs::new(ty);
        while let Some((_, ty)) = derefs.next(self) {
            let TyKind::Adt(id, _) = self.kind(ty) else {
                continue;
            };
            let Ok(info) = self.sema.adt_info(id) else {
                continue;
            };
            let is_enum = info.kind == AdtKind::Enum;
            for f in info
                .variants
                .iter()
                .take(1)
                .filter(|_| !is_enum)
                .flat_map(|v| &v.fields)
            {
                if !self.is_private(&info, f) {
                    names.push(self.sema.tys.name(f.name).into());
                }
            }
        }
        names
    }

    /// The indices of the fields that `offset_of!` names, each in the type of the one before.
    pub(super) fn field_path(&mut self, mut ty: Ty, fields: &[(FieldName, Span)]) -> Res<Vec<u32>> {
        let mut path = Vec::with_capacity(fields.len());
        for (field, at) in fields {
            ty = self.known(ty)?;
            match self.own_field(ty, field)? {
                OwnField::Yes(i, t) => {
                    path.push(i);
                    // The offset of another field can depend on the value.
                    self.cx.sized.push((t, *at));
                    ty = t;
                }
                OwnField::Private(message) => {
                    return Err(RustError::new(Phase::Sema, *at, message));
                }
                OwnField::No => return self.no_field(ty, field, *at),
            }
        }
        Ok(path)
    }

    /// Finds the fields `names` in the literal of a variant. `ty` is the type of the literal.
    pub(super) fn literal_fields(
        &mut self,
        v: &Variant,
        ty: Ty,
        names: &[FieldUse<'_>],
        rest: Rest,
    ) -> Res<Vec<usize>> {
        let given = self.find_fields(v, names, "has no field", "specified more than once")?;
        let info = self.sema.adt_info(v.adt)?;
        let fields = &info.variants[v.index as usize].fields;
        if info.kind == AdtKind::Union && given.len() != 1 {
            return self.err("union expressions should have exactly one field");
        }
        if self.is_open_here(v, &info) {
            let noun = info.kind.noun_of_variant();
            return self.err(format!(
                "cannot create non-exhaustive {noun} using struct expression"
            ));
        }
        if rest == Rest::Base && info.kind != AdtKind::Struct {
            return self.err("functional record update syntax requires a struct");
        }
        self.reject_private((v, &info), &given, names)?;
        let missing: Vec<usize> = (0..fields.len()).filter(|i| !given.contains(i)).collect();
        match rest {
            Rest::None if info.kind == AdtKind::Union || missing.is_empty() => {}
            Rest::None => {
                let ty = self.show(ty);
                if missing.iter().any(|&i| self.is_private(&info, &fields[i])) {
                    return self.err(format!(
                        "cannot construct `{ty}` with struct literal syntax due to private fields"
                    ));
                }
                let mut names = self.field_names(fields, &missing);
                names.sort();
                let more = names.split_off(names.len().min(3)).len();
                let names = match more {
                    0 => listed(&names),
                    1 => format!("{} and 1 other field", names.join(", ")),
                    n => format!("{} and {n} other fields", names.join(", ")),
                };
                let s = if missing.len() == 1 { "" } else { "s" };
                return self.err(format!("missing field{s} {names} in initializer of `{ty}`"));
            }
            Rest::Defaults => {
                if fields.is_empty() {
                    let ty = self.show(ty);
                    return self.err(format!(
                        "`{ty}` has no fields, `..` needs at least one default field in the struct \
                         definition"
                    ));
                }
                let unset = missing.iter().copied();
                let unset: Vec<usize> = unset.filter(|&i| !fields[i].has_default).collect();
                if !unset.is_empty() {
                    let s = if unset.len() == 1 { "" } else { "s" };
                    let names = listed(&self.field_names(fields, &unset));
                    return self.err(format!("missing field{s} {names} in initializer"));
                }
                self.reject_private((v, &info), &missing, &[])?;
            }
            Rest::Base => self.reject_private((v, &info), &missing, &[])?,
        }
        Ok(given)
    }

    /// Finds the fields `names` in a pattern for a variant, or in the literal that a value is
    /// assigned to. `has_rest` stands for `..` at the end.
    pub(super) fn pattern_fields(
        &mut self,
        v: &Variant,
        names: &[FieldUse<'_>],
        has_rest: bool,
    ) -> Res<Vec<usize>> {
        let repeated = "bound multiple times in the pattern";
        let given = self.find_fields(v, names, "does not have a field", repeated)?;
        let info = self.sema.adt_info(v.adt)?;
        let fields = &info.variants[v.index as usize].fields;
        self.reject_private((v, &info), &given, names)?;
        if info.kind == AdtKind::Union {
            return match (given.len(), has_rest) {
                (1, false) => Ok(given),
                (1, true) => self.err("`..` cannot be used in union patterns"),
                _ => self.err("union patterns should have exactly one field"),
            };
        }
        if has_rest {
            return Ok(given);
        }
        if self.is_open_here(v, &info) {
            let noun = info.kind.noun_of_variant();
            return self.err(format!(
                "`..` required with {noun} marked as non-exhaustive"
            ));
        }
        let missing = (0..fields.len()).filter(|i| !given.contains(i));
        let (private, visible): (Vec<usize>, Vec<usize>) =
            missing.partition(|&i| self.is_private(&info, &fields[i]));
        if visible.is_empty() && private.is_empty() {
            return Ok(given);
        }
        if visible.is_empty() {
            return self.err("pattern requires `..` due to inaccessible fields");
        }
        let s = if visible.len() == 1 { "" } else { "s" };
        let names = self.field_names(fields, &visible).join(", ");
        let others = match private.is_empty() {
            true => "",
            false => " and inaccessible fields",
        };
        self.err(format!("pattern does not mention field{s} {names}{others}"))
    }

    /// The fields that have been found. After an error, which is noted, they are those of the
    /// `names` that exist.
    pub(super) fn or_known_fields(
        &mut self,
        found: Res<Vec<usize>>,
        v: &Variant,
        names: &[FieldUse<'_>],
    ) -> Res<Vec<Option<usize>>> {
        match found {
            Ok(given) => Ok(given.into_iter().map(Some).collect()),
            Err(error) => {
                self.note(error)?;
                let info = self.sema.adt_info(v.adt)?;
                let fields = &info.variants[v.index as usize].fields;
                let names = names.iter().map(|f| self.sema.tys.symbol(f.name));
                let index = |name| fields.iter().position(|f| f.name == name);
                Ok(names.map(index).collect())
            }
        }
    }

    fn find_fields(
        &mut self,
        v: &Variant,
        names: &[FieldUse<'_>],
        unknown: &str,
        repeated: &str,
    ) -> Res<Vec<usize>> {
        let info = self.sema.adt_info(v.adt)?;
        let fields = &info.variants[v.index as usize].fields;
        let mut found = Vec::with_capacity(names.len());
        for of @ FieldUse { name, .. } in names {
            let symbol = self.sema.tys.symbol(name);
            let Some(i) = fields.iter().position(|f| f.name == symbol) else {
                let owner = self.owner_of_fields(v, &info);
                return self.err_of(of, format!("{owner} {unknown} named `{name}`"));
            };
            if found.contains(&i) {
                return self.err_of(of, format!("field `{name}` {repeated}"));
            }
            found.push(i);
        }
        Ok(found)
    }

    /// The error `message` at the name of a field.
    fn err_of<R>(&self, of: &FieldUse<'_>, message: String) -> Res<R> {
        let at = self.sema.sources.name_of_field(of.value);
        Err(RustError::new(Phase::Sema, at, message))
    }

    /// Refuses the fields `used`, which have the `names` if the source names them, if one is
    /// private.
    fn reject_private(
        &mut self,
        (v, info): (&Variant, &AdtInfo),
        used: &[usize],
        names: &[FieldUse<'_>],
    ) -> Res<()> {
        let fields = &info.variants[v.index as usize].fields;
        let is_private = |&i: &usize| self.is_private(info, &fields[i]);
        let Some(at) = used.iter().position(is_private) else {
            return Ok(());
        };
        let name = self.sema.tys.name(fields[used[at]].name);
        let message = format!(
            "field `{name}` of {} is private",
            self.owner_of_fields(v, info)
        );
        match names.get(at) {
            Some(of) => self.err_of(of, message),
            None => self.err(message),
        }
    }

    pub(super) fn is_private(&self, info: &AdtInfo, f: &FieldInfo) -> bool {
        let use_mod = self.mod_id();
        !self.sema.is_vis_accessible(f.vis, info.mod_id, use_mod)
    }

    /// Whether the struct or variant is `#[non_exhaustive]` and belongs to another crate.
    pub(super) fn is_open_here(&self, v: &Variant, info: &AdtInfo) -> bool {
        info.variants[v.index as usize].is_open && self.is_foreign(info)
    }

    /// Whether the type belongs to another crate.
    pub(super) fn is_foreign(&self, info: &AdtInfo) -> bool {
        let root = |m: usize| self.sema.modules[m].crate_root;
        root(info.mod_id) != root(self.mod_id())
    }

    pub(super) fn owner_of_fields(&self, v: &Variant, info: &AdtInfo) -> String {
        let adt = self.sema.name_of(Name::Adt(v.adt));
        match info.kind {
            AdtKind::Struct => format!("struct `{adt}`"),
            AdtKind::Union => format!("union `{adt}`"),
            AdtKind::Foreign => format!("extern type `{adt}`"),
            AdtKind::Enum => {
                let variant = info.variants[v.index as usize].name;
                format!("variant `{adt}::{}`", self.sema.tys.name(variant))
            }
        }
    }

    /// The names of `fields[at]` in backquotes.
    fn field_names(&self, fields: &[FieldInfo], at: &[usize]) -> Vec<String> {
        let name = |i: &usize| format!("`{}`", self.sema.tys.name(fields[*i].name));
        at.iter().map(name).collect()
    }
}

/// `a`, `b` and `c`
pub(super) fn listed(names: &[String]) -> String {
    match names {
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
        [] => String::new(),
    }
}
