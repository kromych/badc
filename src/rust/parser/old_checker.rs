//! What the old type checker reads in another form: the bounds in several lists, which are empty
//! in the new mode, `do yeet` as a `?`, and const parameters that a call gives as values.
//!
//! TODO: remove this module and the fields that it fills with the old type checker.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;

/// The path segment by which the bounds of an `impl Trait` type name that type.
const OPAQUE_SELF: &str = "$self";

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
        if crate::rust::next() {
            return out;
        }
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
    if crate::rust::next() {
        return implied;
    }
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

/// The type `impl list`.
pub(super) fn impl_type(list: &[Bound], span: Span) -> TypeExprKind {
    let mut where_bounds = WhereBounds::default();
    let subject = TypeExpr::ident(OPAQUE_SELF, span);
    let bounds = OldBounds::new(&subject, list, &mut where_bounds);
    match bounds.fn_bound {
        Some(bound) => TypeExprKind::ImplFn(Box::new(bound)),
        None => TypeExprKind::ImplTrait(Box::new(ImplTraitTypeExpr {
            bounds: bounds.traits,
            bound_args: bounds.trait_args,
            assoc_bounds: bounds.assocs,
            where_bounds,
        })),
    }
}

/// The type `dyn list`. Its principal trait is the one that is not an auto trait.
pub(super) fn dyn_type(list: &[Bound], span: Span) -> TypeExprKind {
    let subject = TypeExpr::ident(OPAQUE_SELF, span);
    let bounds = OldBounds::new(&subject, list, &mut WhereBounds::default());
    let is_auto = |p: &[String]| {
        let name = p.last().map(String::as_str);
        matches!(name, Some("Send" | "Sync" | "Unpin" | "Sized" | "?Sized"))
    };
    let dyn_ty = match bounds.fn_bound {
        Some(fb) => DynTraitTypeExpr {
            path: alloc::vec![String::from(fb.kind.trait_name())],
            args: Vec::new(),
            assoc_bindings: Vec::new(),
            fn_bound: Some(fb),
        },
        None => {
            let traits = &bounds.traits;
            let principal = traits.iter().find(|p| !is_auto(p)).or(traits.first());
            let path = principal.cloned().unwrap_or_default();
            let of_path = |p: &Vec<String>| *p == path;
            let args = bounds.trait_args.into_iter().find(|(p, _)| of_path(p));
            let assocs = bounds.assocs.into_iter().filter(|(p, ..)| of_path(p));
            DynTraitTypeExpr {
                args: args.map(|(_, a)| a).unwrap_or_default(),
                assoc_bindings: assocs.map(|(_, name, ty)| (name, ty)).collect(),
                path,
                fn_bound: None,
            }
        }
    };
    TypeExprKind::DynTrait(Box::new(dyn_ty))
}

/// Makes each `impl Trait` in the type of a parameter a type parameter of the function.
pub(super) fn desugar_arg_impl_trait(
    ty: TypeExpr,
    generics: &mut Vec<GenericParam>,
    counter: &mut usize,
    implied: &mut WhereBounds,
) -> TypeExpr {
    let span = ty.span;
    match ty.kind {
        TypeExprKind::ImplFn(fb) => {
            let gname = format!("$impl_fn_{}", *counter);
            *counter += 1;
            generics.push(GenericParam::Type(Box::new(TypeGenericParam {
                name: gname.clone(),
                bounds: Vec::new(),
                fn_bound: Some(*fb),
                trait_bounds: Vec::new(),
                trait_bound_args: Vec::new(),
                assoc_bounds: Vec::new(),
                default: None,
                span,
            })));
            TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![gname],
                    args: ThinVec::new(),
                },
                span,
            }
        }
        TypeExprKind::ImplTrait(__it) => {
            let ImplTraitTypeExpr {
                bounds,
                bound_args,
                assoc_bounds,
                mut where_bounds,
            } = *__it;
            let bound_args = bound_args
                .into_iter()
                .map(|(p, args)| {
                    (
                        p,
                        args.into_iter()
                            .map(|a| match a {
                                GenericArg::Type(t) => GenericArg::Type(desugar_arg_impl_trait(
                                    t, generics, counter, implied,
                                )),
                                other => other,
                            })
                            .collect(),
                    )
                })
                .collect();
            let assoc_bounds = assoc_bounds
                .into_iter()
                .map(|(p, n, t)| (p, n, desugar_arg_impl_trait(t, generics, counter, implied)))
                .collect();
            let gname = format!("$impl_tr_{}", *counter);
            *counter += 1;
            let subjects = where_bounds.assocs.iter_mut().map(|b| &mut b.0);
            for ty in subjects.chain(where_bounds.traits.iter_mut().map(|b| &mut b.0)) {
                name_opaque_self(ty, &gname);
            }
            implied.assocs.append(&mut where_bounds.assocs);
            implied.traits.append(&mut where_bounds.traits);
            generics.push(GenericParam::Type(Box::new(TypeGenericParam {
                name: gname.clone(),
                bounds: Vec::new(),
                fn_bound: None,
                trait_bounds: bounds,
                trait_bound_args: bound_args,
                assoc_bounds,
                default: None,
                span,
            })));
            TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![gname],
                    args: ThinVec::new(),
                },
                span,
            }
        }
        TypeExprKind::DynTrait(__dt) => {
            let DynTraitTypeExpr {
                path,
                args,
                assoc_bindings,
                fn_bound,
            } = *__dt;
            TypeExpr {
                kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                    path,
                    args: args
                        .into_iter()
                        .map(|a| match a {
                            GenericArg::Type(t) => GenericArg::Type(desugar_arg_impl_trait(
                                t, generics, counter, implied,
                            )),
                            other => other,
                        })
                        .collect(),
                    assoc_bindings: assoc_bindings
                        .into_iter()
                        .map(|(n, t)| (n, desugar_arg_impl_trait(t, generics, counter, implied)))
                        .collect(),
                    fn_bound,
                })),
                span,
            }
        }
        TypeExprKind::Ref { mutable, inner } => TypeExpr {
            kind: TypeExprKind::Ref {
                mutable,
                inner: Box::new(desugar_arg_impl_trait(*inner, generics, counter, implied)),
            },
            span,
        },
        TypeExprKind::Ptr { mutable, inner } => TypeExpr {
            kind: TypeExprKind::Ptr {
                mutable,
                inner: Box::new(desugar_arg_impl_trait(*inner, generics, counter, implied)),
            },
            span,
        },
        TypeExprKind::Tuple(elems) => TypeExpr {
            kind: TypeExprKind::Tuple(
                elems
                    .into_iter()
                    .map(|e| desugar_arg_impl_trait(e, generics, counter, implied))
                    .collect(),
            ),
            span,
        },
        TypeExprKind::Slice(inner) => TypeExpr {
            kind: TypeExprKind::Slice(Box::new(desugar_arg_impl_trait(
                *inner, generics, counter, implied,
            ))),
            span,
        },
        TypeExprKind::Array(inner, len) => TypeExpr {
            kind: TypeExprKind::Array(
                Box::new(desugar_arg_impl_trait(*inner, generics, counter, implied)),
                len,
            ),
            span,
        },
        TypeExprKind::Path { segs, args } => TypeExpr {
            kind: TypeExprKind::Path {
                segs,
                args: args
                    .into_iter()
                    .map(|a| match a {
                        GenericArg::Type(t) => {
                            GenericArg::Type(desugar_arg_impl_trait(t, generics, counter, implied))
                        }
                        other => other,
                    })
                    .collect(),
            },
            span,
        },
        other => TypeExpr { kind: other, span },
    }
}

/// Replaces the type that `ty`, a projection, names by [`OPAQUE_SELF`] with the parameter `name`.
fn name_opaque_self(ty: &mut TypeExpr, name: &str) {
    match &mut ty.kind {
        TypeExprKind::Qualified(q) => name_opaque_self(&mut q.self_ty, name),
        TypeExprKind::Path { segs, .. } if segs[0] == OPAQUE_SELF => segs[0] = String::from(name),
        _ => {}
    }
}

/// `do yeet value` as `None::<()>?` or `Err::<!, _>(value)?`.
pub(super) fn yeet(value: Option<Box<Expr>>, span: Span) -> Expr {
    let path = |names: [&str; 4], args: Vec<TypeExprKind>| {
        let segs = core::iter::once("").chain(names).map(String::from);
        let args = args.into_iter();
        let args = args.map(|kind| GenericArg::Type(TypeExpr { kind, span }));
        let kind = ExprKind::Path {
            segs: segs.collect(),
            args: PathArgs::new(args.collect(), Vec::new()),
        };
        Box::new(Expr { kind, span })
    };
    let tried = match value {
        None => path(
            ["core", "option", "Option", "None"],
            alloc::vec![TypeExprKind::Tuple(Vec::new())],
        ),
        Some(value) => {
            let callee = path(
                ["core", "result", "Result", "Err"],
                alloc::vec![TypeExprKind::Never, TypeExprKind::Infer],
            );
            let args = alloc::vec![*value];
            let kind = ExprKind::Call { callee, args };
            Box::new(Expr { kind, span })
        }
    };
    Expr {
        kind: ExprKind::Try(tried),
        span,
    }
}

/// Makes the const parameters of a function with `rustc_legacy_const_generics` parameters at the
/// positions of the attribute, as most callers write them.
pub(super) fn legacy_consts(f: &mut FnDecl, attrs: &[Attr]) {
    let positions = legacy_const_positions(attrs);
    if crate::rust::next() || positions.is_empty() {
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
