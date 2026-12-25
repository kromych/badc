//! What the old type checker reads in another form: the bounds in several lists, which are empty
//! in the new mode, `do yeet` as a `?`, and const parameters that a call gives as values.
//!
//! TODO: remove this module and the fields that it fills with the old type checker.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;

/// The bounds after `:` or `impl`.
#[derive(Default)]
pub(super) struct OldBounds {
    pub fn_bound: Option<FnBound>,
    /// Every trait, with and without arguments.
    pub traits: Vec<Vec<String>>,
    /// The traits with arguments.
    pub trait_args: Vec<(Vec<String>, Vec<GenericArg>)>,
    pub assocs: Vec<(Vec<String>, String, TypeExpr)>,
}

impl OldBounds {
    /// The bounds `list` of `subject`. Those of its associated types join `implied`.
    pub fn new(subject: &TypeExpr, list: &[Bound], implied: &mut WhereBounds) -> Self {
        let mut out = Self::default();
        return out;
        for bound in list {
            let bound = match bound {
                Bound::Trait(t) => t,
                Bound::Fn(f) => {
                    out.fn_bound.get_or_insert_with(|| FnBound::clone(f));
                    continue;
                }
                Bound::MaybeUnsized => {
                    out.traits.push(alloc::vec![String::from("?Sized")]);
                    continue;
                }
            };
            if !bound.args.is_empty() {
                out.trait_args
                    .push((bound.path.clone(), bound.args.clone()));
            }
            for a in &bound.assocs {
                let list = match &a.kind {
                    AssocConstraintKind::Is(ty) => {
                        out.assocs
                            .push((bound.path.clone(), a.name.clone(), ty.clone()));
                        continue;
                    }
                    AssocConstraintKind::Bounds(list) => list,
                };
                let projection = TypeExpr {
                    kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                        self_ty: Box::new(subject.clone()),
                        trait_path: Some(bound.path.clone()),
                        trait_args: bound.args.clone(),
                        assoc: a.name.clone(),
                        args: Vec::new(),
                    })),
                    span: a.span,
                };
                let bounds = Self::new(&projection, list, implied);
                bounds.join(&projection, implied);
            }
            out.traits.push(bound.path.clone());
        }
        out
    }

    /// Adds the bounds, which are those of `ty`, to a where clause.
    fn join(self, ty: &TypeExpr, to: &mut WhereBounds) {
        if let Some(fb) = self.fn_bound {
            let sig = TypeExpr {
                kind: TypeExprKind::ImplFn(Box::new(fb)),
                span: ty.span,
            };
            let path = alloc::vec![String::from("$fn")];
            let args = alloc::vec![GenericArg::Type(sig)];
            to.traits.push((ty.clone(), path, args));
        }
        for path in self.traits {
            if !self.trait_args.iter().any(|(p, _)| *p == path) {
                to.traits.push((ty.clone(), path, Vec::new()));
            }
        }
        for (path, args) in self.trait_args {
            to.traits.push((ty.clone(), path, args));
        }
        for (path, name, bound) in self.assocs {
            to.assocs.push((ty.clone(), path, name, bound));
        }
    }

    /// The parameter `name` with these bounds.
    pub fn param(
        self,
        name: String,
        bounds: Vec<Bound>,
        default: Option<TypeExpr>,
        span: Span,
    ) -> GenericParam {
        GenericParam::Type(Box::new(TypeGenericParam {
            name,
            bounds,
            fn_bound: self.fn_bound,
            trait_bounds: self.traits,
            trait_bound_args: self.trait_args,
            assoc_bounds: self.assocs,
            default,
            span,
        }))
    }
}

/// The bounds of a where clause, of which those of a parameter in `generics` join it. `implied`
/// has the bounds of associated types in the declaration before the where clause.
pub(super) fn where_bounds(
    list: &[WherePredicate],
    generics: &mut [GenericParam],
    mut implied: WhereBounds,
) -> WhereBounds {
    return implied;
    for WherePredicate { ty, bounds } in list {
        let bounds = OldBounds::new(ty, bounds, &mut implied);
        let param = generics.iter_mut().find_map(|gp| match gp {
            GenericParam::Type(tp) if ty.as_ident() == Some(&tp.name) => Some(tp),
            _ => None,
        });
        let Some(tp) = param else {
            bounds.join(ty, &mut implied);
            continue;
        };
        if tp.fn_bound.is_none() {
            tp.fn_bound = bounds.fn_bound;
        }
        tp.trait_bounds.extend(bounds.traits);
        tp.trait_bound_args.extend(bounds.trait_args);
        tp.assoc_bounds.extend(bounds.assocs);
    }
    implied
}

/// The bounds of supertraits, with those of `Self` in the where clause.
pub(super) fn supertraits(
    list: &[Bound],
    start: Span,
    where_bounds: &mut WhereBounds,
) -> OldBounds {
    let subject = TypeExpr::ident("Self", start);
    let mut supers = OldBounds::new(&subject, list, where_bounds);
    let is_self = |ty: &TypeExpr| ty.as_ident() == Some("Self");
    for (_, path, args) in where_bounds.traits.extract_if(.., |b| is_self(&b.0)) {
        if !args.is_empty() {
            supers.trait_args.push((path.clone(), args));
        }
        supers.traits.push(path);
    }
    for (_, path, name, ty) in where_bounds.assocs.extract_if(.., |b| is_self(&b.0)) {
        supers.assocs.push((path, name, ty));
    }
    supers
}

/// Makes the const parameters of a function with `rustc_legacy_const_generics` parameters at the
/// positions of the attribute, as most callers write them.
pub(super) fn legacy_consts(f: &mut FnDecl, attrs: &[Attr]) {
    let positions = legacy_const_positions(attrs);
    if true {
        return;
    }
    let mut params = f.params.to_vec();
    let mut positions = positions.into_iter();
    f.generics.retain(|gp| {
        let GenericParam::Const(c) = gp else {
            return true;
        };
        let Some(i) = positions.next().filter(|&i| i <= params.len()) else {
            return true;
        };
        let kind = PatKind::Ident {
            is_mut: false,
            by_ref: false,
            name: c.name.clone(),
            subpat: None,
        };
        let (pat, ty, span) = (Pat { kind, span: c.span }, c.ty.clone(), c.span);
        params.insert(i, FnParam::Typed { pat, ty, span });
        false
    });
    f.params = params.into();
}
