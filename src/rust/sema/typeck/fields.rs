//! The fields that struct literals, struct patterns, and assignments to struct literals name.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::body::*;
use super::defs::*;
use super::ty::*;

/// What follows the fields of a struct literal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rest {
    None,
    /// `..`: the other fields have their default values.
    Defaults,
    /// `..value`
    Base,
}

impl Checker<'_> {
    /// Finds the fields `names` in the literal of a variant. `ty` is the type of the literal.
    pub(super) fn literal_fields(
        &mut self,
        v: &Variant,
        ty: Ty,
        names: &[&str],
        rest: Rest,
    ) -> Res<Vec<usize>> {
        let given = self.find_fields(v, names, "has no field", "specified more than once")?;
        let info = self.sema.adt_info(v.adt)?;
        let fields = &info.variants[v.index as usize].fields;
        if info.kind == AdtKind::Union && given.len() != 1 {
            return self.err("union expressions should have exactly one field");
        }
        if info.kind == AdtKind::Struct && self.is_open_here(&info) {
            return self.err("cannot create non-exhaustive struct using struct expression");
        }
        if rest == Rest::Base && info.kind != AdtKind::Struct {
            return self.err("functional record update syntax requires a struct");
        }
        self.reject_private(v, &info, &given)?;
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
                self.reject_private(v, &info, &missing)?;
            }
            Rest::Base => self.reject_private(v, &info, &missing)?,
        }
        Ok(given)
    }

    /// Finds the fields `names` in a pattern for a variant, or in the literal that a value is
    /// assigned to. `has_rest` stands for `..` at the end.
    pub(super) fn pattern_fields(
        &mut self,
        v: &Variant,
        names: &[&str],
        has_rest: bool,
    ) -> Res<Vec<usize>> {
        let repeated = "bound multiple times in the pattern";
        let given = self.find_fields(v, names, "does not have a field", repeated)?;
        let info = self.sema.adt_info(v.adt)?;
        let fields = &info.variants[v.index as usize].fields;
        self.reject_private(v, &info, &given)?;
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
        if info.kind == AdtKind::Struct && self.is_open_here(&info) {
            return self.err("`..` required with struct marked as non-exhaustive");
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

    fn find_fields(
        &mut self,
        v: &Variant,
        names: &[&str],
        unknown: &str,
        repeated: &str,
    ) -> Res<Vec<usize>> {
        let info = self.sema.adt_info(v.adt)?;
        let fields = &info.variants[v.index as usize].fields;
        let mut found = Vec::with_capacity(names.len());
        for name in names {
            let symbol = self.sema.tys.symbol(name);
            let Some(i) = fields.iter().position(|f| f.name == symbol) else {
                let owner = self.owner_of_fields(v, &info);
                return self.err(format!("{owner} {unknown} named `{name}`"));
            };
            if found.contains(&i) {
                return self.err(format!("field `{name}` {repeated}"));
            }
            found.push(i);
        }
        Ok(found)
    }

    fn reject_private(&mut self, v: &Variant, info: &AdtInfo, used: &[usize]) -> Res<()> {
        let fields = &info.variants[v.index as usize].fields;
        match used.iter().find(|&&i| self.is_private(info, &fields[i])) {
            Some(&i) => {
                let name = String::from(self.sema.tys.name(fields[i].name));
                let owner = self.owner_of_fields(v, info);
                self.err(format!("field `{name}` of {owner} is private"))
            }
            None => Ok(()),
        }
    }

    pub(super) fn is_private(&self, info: &AdtInfo, f: &FieldInfo) -> bool {
        let use_mod = self.mod_id();
        !self.sema.is_vis_accessible(&f.vis, info.mod_id, use_mod)
    }

    /// Whether the type is `#[non_exhaustive]` and belongs to another crate.
    pub(super) fn is_open_here(&self, info: &AdtInfo) -> bool {
        let root = |m: usize| self.sema.modules[m].crate_root;
        info.is_open && root(info.mod_id) != root(self.mod_id())
    }

    pub(super) fn owner_of_fields(&self, v: &Variant, info: &AdtInfo) -> String {
        let adt = self.sema.name_of(Name::Adt(v.adt));
        match info.kind {
            AdtKind::Struct => format!("struct `{adt}`"),
            AdtKind::Union => format!("union `{adt}`"),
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
