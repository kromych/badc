//! How messages name places.

use alloc::format;
use alloc::string::String;

use super::super::body::BodyTypes;
use super::super::select::Cx;
use super::super::ty::*;
use super::*;
use crate::rust::names;

impl Overloaded {
    /// Names the target of what the method returns, in a message about a borrow or a move.
    pub fn describe(self, cx: &Cx<'_>, is_borrow: bool) -> String {
        match self {
            Overloaded::Deref(ty) => {
                if let TyKind::Adt(id, _) = cx.kind(ty) {
                    for (module, name) in [("rc", "Rc"), ("sync", "Arc")] {
                        if cx.sema.core_adt(module, name) == Some(id) {
                            return format!("an `{name}`");
                        }
                    }
                }
                format!("dereference of `{}`", cx.sema.show_ty(ty))
            }
            Overloaded::Index(ty) => {
                let article = if is_borrow { "an " } else { "" };
                format!("{article}index of `{}`", cx.sema.show_ty(ty))
            }
        }
    }

    /// Whether the type implements `DerefMut` or `IndexMut`.
    pub fn has_mutable(self, cx: &mut Cx<'_>) -> bool {
        let (ty, name) = match self {
            Overloaded::Deref(ty) => (ty, "DerefMut"),
            Overloaded::Index(ty) => (ty, "IndexMut"),
        };
        let Some(trait_id) = cx.sema.core_trait_id("ops", name) else {
            return false;
        };
        match cx.sema.head_of(ty) {
            Some(head) => {
                let impls = cx.sema.impls_for(trait_id, Some(head), false);
                !impls.is_empty()
            }
            // A bound tells it, which the type check has seen.
            None => true,
        }
    }
}

impl Place {
    /// The text that names a place, unless a value of an expression is in it.
    pub fn describe(&self, cx: &mut Cx<'_>, out: &BodyTypes) -> Option<String> {
        let mut text = match self.root {
            Root::Local(id) => String::from(names::written(&out.locals[id.0 as usize].name)),
            Root::Static(id) => cx.sema.globals[id.0 as usize].name.clone(),
            Root::Temp | Root::Slot(_) | Root::Returned(..) => return None,
        };
        for (i, (step, _)) in self.steps.iter().enumerate() {
            let is_last = self.steps[i + 1..]
                .iter()
                .all(|(s, _)| matches!(s, Step::Deref));
            match step {
                Step::Deref if is_last => text.insert(0, '*'),
                // The dot and the brackets look through pointers.
                Step::Deref | Step::Variant(_) => {}
                Step::Field(n) | Step::Overlap(n) => {
                    text.push('.');
                    text += &self.field_name(cx, i, *n);
                }
                Step::Element(..)
                | Step::Elements(..)
                | Step::FromEnd(..)
                | Step::Rest { .. }
                | Step::Index => text += "[_]",
            }
        }
        Some(text)
    }

    /// The name of the field `n` that the step `i` reaches.
    fn field_name(&self, cx: &mut Cx<'_>, i: usize, n: u32) -> String {
        let variant = match i.checked_sub(1).map(|i| self.steps[i].0) {
            Some(Step::Variant(v)) => v,
            _ => 0,
        };
        if let TyKind::Adt(id, _) = cx.kind(self.before(i))
            && let Ok(info) = cx.sema.adt_info(id)
            && let Some(v) = info.variants.get(variant as usize)
            && let Some(f) = v.fields.get(n as usize)
        {
            return cx.sema.tys.name(f.name).into();
        }
        format!("{n}")
    }
}
