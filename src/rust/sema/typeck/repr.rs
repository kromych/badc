//! What the attribute `repr` demands of the layout of a type (Reference, `layout.repr`), and
//! what is known of a layout whatever the arguments of the item around it are.

use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::{GenericTypeKind, GenericTypeTemplate};
use super::defs::{AdtInfo, AdtKind};
use super::select::Cx;
use super::ty::*;
use crate::hash::HashSet;
use crate::rust::diag::{Phase, RustError};
use crate::rust::types::TY_USIZE;

/// The layout of a type with more parts is taken for one that depends on arguments.
const MAX_PARTS: usize = 4096;

#[derive(Debug, Clone, Copy)]
pub(super) struct Extent {
    pub align: u64,
    pub has_size: bool,
}

/// A part of a type.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Part {
    ty: Ty,
    /// The least packing of the structs and unions that it is in.
    packing: Option<u32>,
    /// Whether it is the element of an array without elements.
    is_absent: bool,
}

impl Cx<'_> {
    /// The extent of a type, unless it depends on the arguments of the item or on the value.
    pub(super) fn extent(&mut self, ty: Ty) -> Option<Extent> {
        let mut out = Extent {
            align: 1,
            has_size: false,
        };
        let mut seen = HashSet::default();
        let mut parts = alloc::vec![Part {
            ty,
            packing: None,
            is_absent: false,
        }];
        while let Some(part) = parts.pop() {
            if !seen.insert(part) {
                continue;
            }
            if seen.len() > MAX_PARTS {
                return None;
            }
            let own = self.own_extent(part, &mut parts);
            // Where nothing is aligned, it does not matter what the type is.
            let own = own.or((part.packing == Some(1)).then_some(Extent {
                align: 1,
                has_size: true,
            }))?;
            let most = part.packing.map_or(u64::MAX, u64::from);
            out.align = out.align.max(own.align.min(most));
            out.has_size |= own.has_size && !part.is_absent;
        }
        Some(out)
    }

    /// The extent that the type has apart from its own parts, which are added to `parts`.
    fn own_extent(&mut self, part: Part, parts: &mut Vec<Part>) -> Option<Extent> {
        let ty = self.normalize(part.ty);
        let of_parts = |align| {
            Some(Extent {
                align,
                has_size: false,
            })
        };
        match self.kind(ty) {
            TyKind::Array(ty, len) => {
                let is_absent = part.is_absent || len == Const::Value(0);
                parts.push(Part {
                    ty,
                    is_absent,
                    ..part
                });
                return of_parts(1);
            }
            TyKind::Slice(ty) => {
                parts.push(Part { ty, ..part });
                return Some(Extent {
                    align: 1,
                    has_size: true,
                });
            }
            TyKind::Tuple(ts) => {
                parts.extend(ts.iter().map(|&ty| Part { ty, ..part }));
                return of_parts(1);
            }
            TyKind::Adt(id, args) => {
                let info = self.sema.adt_info(id).ok()?;
                let repr = self.sema.adt_decl(id).ok()?.repr;
                let is_open = matches!(info.kind, AdtKind::Struct | AdtKind::Union);
                if info.kind == AdtKind::Foreign {
                    return None;
                }
                if is_open && !repr.is_simd {
                    let packing = part.packing.into_iter().chain(repr.packed).min();
                    for f in info.variants.iter().flat_map(|v| &v.fields) {
                        let ty = self.sema.tys.subst(f.ty, &args);
                        parts.push(Part {
                            ty,
                            packing,
                            ..part
                        });
                    }
                    return of_parts(repr.align.map_or(1, u64::from));
                }
            }
            TyKind::Str => {
                return Some(Extent {
                    align: 1,
                    has_size: true,
                });
            }
            TyKind::Ref(..) | TyKind::Ptr(..) | TyKind::FnPtr(_) => {
                return Some(Extent {
                    align: self.sema.types.align_of(TY_USIZE),
                    has_size: true,
                });
            }
            TyKind::Dyn(_) => return None,
            _ => {}
        }
        let depends = HAS_PARAM | HAS_PROJ | HAS_OPAQUE | HAS_LOCAL | HAS_VAR;
        if self.sema.tys.has(ty, depends) {
            return None;
        }
        let id = self.sema.type_id_of(ty).ok()?;
        Some(Extent {
            align: self.sema.types.align_of(id),
            has_size: self.sema.types.size_of(id) > 0,
        })
    }
}

impl Sema {
    /// What is wrong with the layout that the attributes of the type `id` demand.
    pub(super) fn wrong_layout(
        &mut self,
        decl: &GenericTypeTemplate,
        id: AdtId,
        preds: &[Pred],
    ) -> Vec<RustError> {
        let GenericTypeKind::Adt {
            hints: Some(hints), ..
        } = &decl.kind
        else {
            return Vec::new();
        };
        if !hints.errors.is_empty() {
            return hints.errors.clone();
        }
        let wrong = self.wrong_hint(decl, id);
        let wrong = wrong.map(|message| (hints.span, message));
        let wrong = wrong.or_else(|| Some((decl.span, self.wrong_parts(decl, id, preds)?)));
        let error = wrong.map(|(at, message)| RustError::new(Phase::Sema, at, message));
        error.into_iter().collect()
    }

    /// Why a type of this kind cannot have its hints.
    fn wrong_hint(&mut self, decl: &GenericTypeTemplate, id: AdtId) -> Option<String> {
        let repr = decl.repr;
        let info = self.adt_info(id).ok()?;
        let kind = info.kind.noun();
        let is_foreign = repr.is_c || repr.int_tag.is_some();
        let is_alone = !repr.is_rust && !is_foreign;
        if repr.is_transparent && (!is_alone || repr.packed.is_some() || repr.align.is_some()) {
            return Some(alloc::format!(
                "transparent {kind} cannot have other repr hints"
            ));
        }
        let hint = match (info.kind, repr.int_tag) {
            (AdtKind::Enum, _) if repr.packed.is_some() => "packed",
            (AdtKind::Enum, _) if is_foreign && info.variants.is_empty() => {
                return Some("unsupported representation for zero-variant enum".into());
            }
            // Only an enum with fields can combine the two.
            (AdtKind::Enum, Some(_)) if repr.is_c => {
                let has_fields = info.variants.iter().any(|v| !v.fields.is_empty());
                return (!has_fields).then(|| "conflicting representation hints".into());
            }
            (AdtKind::Struct | AdtKind::Union, Some(tag)) => tag.name(),
            _ => return None,
        };
        Some(alloc::format!(
            "the `repr({hint})` attribute cannot be used on {kind}s"
        ))
    }

    /// Why the parts of a type do not allow its layout.
    fn wrong_parts(
        &mut self,
        decl: &GenericTypeTemplate,
        id: AdtId,
        preds: &[Pred],
    ) -> Option<String> {
        let repr = decl.repr;
        if repr.is_transparent {
            let info = self.adt_info(id).ok()?;
            return self.wrong_transparent(&info, preds);
        }
        repr.packed?;
        if repr.align.is_some() {
            return Some("type has conflicting packed and align representation hints".into());
        }
        // Only the C representation says where fields are.
        let has_aligned = repr.is_c && self.has_aligned_part(id);
        let message = "packed type cannot transitively contain a `#[repr(align)]` type";
        has_aligned.then(|| message.into())
    }

    /// Whether the type with the C representation has a part with it that states its alignment.
    fn has_aligned_part(&mut self, id: AdtId) -> bool {
        let mut seen = alloc::vec![id];
        let mut next = 0;
        while let Some(&id) = seen.get(next) {
            next += 1;
            let Ok(info) = self.adt_info(id) else {
                continue;
            };
            for f in info.variants.iter().flat_map(|v| &v.fields) {
                let TyKind::Adt(part, _) = *self.tys.kind(f.ty) else {
                    continue;
                };
                let Ok(repr) = self.adt_decl(part).map(|d| d.repr) else {
                    continue;
                };
                if repr.is_c && repr.align.is_some() {
                    return true;
                }
                if repr.is_c && !seen.contains(&part) {
                    seen.push(part);
                }
            }
        }
        false
    }

    /// The same for a type with the layout of its only field that has a size or an alignment
    /// (Reference, `layout.repr.transparent`).
    fn wrong_transparent(&mut self, info: &AdtInfo, preds: &[Pred]) -> Option<String> {
        let kind = info.kind.noun();
        let [variant] = &info.variants[..] else {
            let count = info.variants.len();
            return Some(alloc::format!(
                "transparent {kind} needs exactly one variant, but has {count}"
            ));
        };
        let mut cx = Cx::new(self, preds);
        let mut has_layout = |ty| {
            let extent = cx.extent(ty);
            extent.is_none_or(|e| e.has_size || e.align > 1)
        };
        let count = variant.fields.iter().filter(|f| has_layout(f.ty)).count();
        (count > 1).then(|| {
            alloc::format!(
                "transparent {kind} needs at most one non-trivial field, but has {count}"
            )
        })
    }
}
