//! What the attribute `repr` demands of the layout of a type (Reference, `layout.repr`), and
//! what is known of a layout whatever the arguments of the item around it are.

use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::{GenericTypeKind, GenericTypeTemplate};
use super::defs::{AdtInfo, AdtKind, CtorKind};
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

impl Extent {
    /// Whether nothing shows that the type is a part of another one.
    pub fn is_trivial(self) -> bool {
        self.align == 1 && !self.has_size
    }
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

/// What is known of the size of a type for all arguments of the item around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Size {
    Is(u64),
    /// It is a pointer to something that ends in the type `tail`, which can have a size or not.
    Pointer {
        tail: Ty,
        can_be_null: bool,
    },
    Depends,
    /// Something decides that is not complete here, such as a closure of the body.
    Later,
}

pub(crate) const OTHER_SIZE: &str =
    "cannot transmute between types of different sizes, or dependently-sized types";

impl Size {
    /// Whether nothing speaks against the sizes being the same.
    pub fn can_be(self, other: Self) -> bool {
        match (self, other) {
            (Self::Later, _) | (_, Self::Later) => true,
            (Self::Pointer { tail: a, .. }, Self::Pointer { tail: b, .. }) => a == b,
            (Self::Is(a), Self::Is(b)) => a == b,
            _ => false,
        }
    }
}

impl Cx<'_> {
    pub(super) fn size(&mut self, ty: Ty) -> Size {
        self.size_inside(ty, 0)
    }

    /// The same for a type that is inside of `depth` others.
    fn size_inside(&mut self, ty: Ty, depth: usize) -> Size {
        const DEPENDS: u8 = HAS_PARAM | HAS_PROJ;
        // A type that contains itself is an error of its own.
        if !self.limit().allows(depth) {
            return Size::Depends;
        }
        let mut ty = self.normalize(ty);
        if self.sema.tys.has(ty, HAS_LOCAL | HAS_OPAQUE | HAS_VAR) {
            return Size::Later;
        }
        // Without parameters, no other impl can change what an associated type is.
        if self.sema.tys.has(ty, HAS_PROJ) && !self.sema.tys.has(ty, HAS_PARAM) {
            ty = self.sema.instance_ty(ty, &[]).unwrap_or(ty);
        }
        let is_open = self.sema.tys.has(ty, DEPENDS);
        match self.kind(ty) {
            TyKind::Ref(_, to) if is_open => return self.size_of_pointer(to, false),
            TyKind::Ptr(_, to) if is_open => return self.size_of_pointer(to, true),
            TyKind::FnPtr(_) if is_open => return self.pointers(1),
            TyKind::Adt(id, args) if is_open => {
                if let Some(pointer) = self.only_pointer(id, &args, depth) {
                    return pointer;
                }
            }
            _ => {}
        }
        if is_open && self.has_dependent_part(ty) {
            return Size::Depends;
        }
        // The arguments have no part in the size, so that any will do.
        let mut params = Vec::new();
        self.sema.tys.params_of(ty, &mut params);
        let count = params.iter().max().map_or(0, |i| i + 1);
        let unit = Arg::Ty(self.sema.tys.unit);
        let any = alloc::vec![unit; count as usize];
        let ty = self.sema.tys.subst(ty, &any);
        match self.sema.type_id_of(ty) {
            Ok(id) if !self.sema.types.holds_state(id) => Size::Is(self.sema.types.size_of(id)),
            _ => Size::Later,
        }
    }

    fn pointers(&self, count: u64) -> Size {
        Size::Is(count * self.sema.types.size_of(TY_USIZE))
    }

    fn size_of_pointer(&mut self, to: Ty, can_be_null: bool) -> Size {
        let Some(tail) = self.unsized_part(to) else {
            return self.pointers(1);
        };
        match self.kind(tail) {
            TyKind::Slice(_) | TyKind::Str | TyKind::Dyn(_) => self.pointers(2),
            TyKind::Adt(..) => self.pointers(1),
            _ => Size::Pointer { tail, can_be_null },
        }
    }

    /// The size of a struct that has nothing but a pointer of which the size is not known, or of
    /// an enum with a variant for null besides it.
    fn only_pointer(&mut self, id: AdtId, args: &Args, depth: usize) -> Option<Size> {
        let info = self.sema.adt_info(id).ok()?;
        let is_enum = info.kind == AdtKind::Enum;
        if info.variants.len() > 2 || !is_enum && info.kind != AdtKind::Struct {
            return None;
        }
        let mut found = None;
        for field in info.variants.iter().flat_map(|v| &v.fields) {
            let ty = self.sema.tys.subst(field.ty, args);
            if self.extent(ty).is_some_and(|e| e.is_trivial()) {
                continue;
            }
            match self.size_inside(ty, depth + 1) {
                Size::Pointer { tail, can_be_null } if found.is_none() => {
                    found = Some((tail, can_be_null));
                }
                _ => return None,
            }
        }
        let (tail, can_be_null) = found?;
        let first = self.sema.adt_decl(id).ok()?.repr.first_value;
        let can_be_null = can_be_null && first.unwrap_or(0) == 0;
        match info.variants.len() {
            1 => Some(Size::Pointer { tail, can_be_null }),
            _ => (!can_be_null).then_some(Size::Pointer {
                tail,
                can_be_null: true,
            }),
        }
    }

    /// Whether an argument of the item around the type decides how a part of it looks.
    fn has_dependent_part(&mut self, ty: Ty) -> bool {
        let mut seen = HashSet::default();
        let mut parts = alloc::vec![ty];
        while let Some(ty) = parts.pop() {
            let ty = self.normalize(ty);
            if !seen.insert(ty) {
                continue;
            }
            if seen.len() > MAX_PARTS {
                return true;
            }
            match self.kind(ty) {
                TyKind::Param(..) | TyKind::Proj(..) | TyKind::Opaque(..) => return true,
                TyKind::Array(ty, len) => {
                    if !matches!(len, Const::Value(_)) {
                        return true;
                    }
                    parts.push(ty);
                }
                TyKind::Slice(ty) => parts.push(ty),
                TyKind::Tuple(ts) => parts.extend(ts.iter()),
                TyKind::Adt(id, args) => {
                    let Ok(info) = self.sema.adt_info(id) else {
                        continue;
                    };
                    for f in info.variants.iter().flat_map(|v| &v.fields) {
                        parts.push(self.sema.tys.subst(f.ty, &args));
                    }
                }
                _ => {}
            }
        }
        false
    }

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
            TyKind::Closure(id, args) if !self.closures.contains_key(&id) => {
                let fields = self.sema.fields_of_closure(id, &args).ok()?;
                parts.extend(fields.iter().map(|&ty| Part { ty, ..part }));
                return of_parts(1);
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
            // An enum of unit variants cannot combine the two (Reference, `items.enum.unit-only`).
            (AdtKind::Enum, Some(_)) if repr.is_c => {
                let is_unit_only = info.variants.iter().all(|v| v.ctor == CtorKind::Unit);
                return is_unit_only.then(|| "conflicting representation hints".into());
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
        let mut has_layout = |ty| !cx.extent(ty).is_some_and(Extent::is_trivial);
        let count = variant.fields.iter().filter(|f| has_layout(f.ty)).count();
        (count > 1).then(|| {
            alloc::format!(
                "transparent {kind} needs at most one non-trivial field, but has {count}"
            )
        })
    }
}
