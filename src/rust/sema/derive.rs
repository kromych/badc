//! Automatic `#[derive(...)]` trait impl synthesis (`Debug`, `Clone`, `Default`,
//! `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`) for concrete, generic, and
//! function-local structs and enums.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::generics::{GenericTypeKind, GenericTypeTemplate, TraitImplTemplate};
use super::resolve::{derive_of, derives_of};
use super::{Sema, has_derive, has_derive_const};
use crate::rust::ast::*;
use crate::rust::call_kind::CallKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;

#[derive(Debug, Clone)]
pub(crate) struct PendingDerive {
    pub mod_id: usize,
    pub attrs: Vec<Attr>,
    pub decl: Rc<GenericTypeTemplate>,
}

impl AdtBody {
    /// Whether it is an enum without variants.
    fn is_empty(&self) -> bool {
        matches!(self, AdtBody::Enum(variants) if variants.is_empty())
    }

    fn field_types(&self) -> Vec<&TypeExpr> {
        let of = |kind| match kind {
            &StructKind::Unit => Vec::new(),
            StructKind::Tuple(fs) => fs.iter().map(|f| &f.ty).collect(),
            StructKind::Named(fs) => fs.iter().map(|f| &f.ty).collect(),
        };
        match self {
            AdtBody::Struct(kind) => of(kind),
            AdtBody::Enum(variants) => variants.iter().flat_map(|v| of(&v.kind)).collect(),
            AdtBody::Union(fields) => fields.iter().map(|f| &f.ty).collect(),
        }
    }
}

/// The derivable traits with their modules and methods, in the order of expansion.
const DERIVABLE: [(&str, &str, Option<&str>); 9] = [
    ("marker", "Copy", None),
    ("fmt", "Debug", Some("fmt")),
    ("clone", "Clone", Some("clone")),
    ("default", "Default", Some("default")),
    ("cmp", "PartialEq", Some("eq")),
    ("cmp", "Eq", None),
    ("cmp", "PartialOrd", Some("partial_cmp")),
    ("cmp", "Ord", Some("cmp")),
    ("hash", "Hash", Some("hash")),
];

const D: Span = Span::DUMMY;

/// The segments of a path, which begins with `core` if it is one into the library.
fn full_path(segs: &[&str]) -> Vec<String> {
    match segs {
        ["core", path @ ..] => names::library(path),
        _ => segs.iter().map(|&s| String::from(s)).collect(),
    }
}

pub(super) fn path_expr(segs: &[&str]) -> Expr {
    let full = full_path(segs);
    Expr {
        kind: ExprKind::Path {
            segs: full,
            args: PathArgs::EMPTY,
        },
        span: D,
    }
}

pub(super) fn path_ty(segs: &[&str]) -> TypeExpr {
    let full = full_path(segs);
    TypeExpr {
        kind: TypeExprKind::Path {
            segs: full,
            args: GenericArgs::EMPTY,
        },
        span: D,
    }
}

pub(super) fn ref_expr(e: Expr) -> Expr {
    Expr {
        kind: ExprKind::Unary {
            op: UnaryOp::AddrOf,
            expr: Box::new(e),
        },
        span: D,
    }
}

fn field_expr(base: &str, field: FieldName) -> Expr {
    Expr {
        kind: ExprKind::Field {
            base: Box::new(path_expr(&[base])),
            field,
        },
        span: D,
    }
}

/// References to the fields of `base`. Those of a packed struct can be where no reference can
/// point to, so that these are references to copies.
fn field_refs(base: &str, kind: &StructKind, is_packed: bool) -> Vec<Expr> {
    let names: Vec<FieldName> = match kind {
        StructKind::Unit => Vec::new(),
        StructKind::Tuple(fields) => (0..fields.len() as u32).map(FieldName::Index).collect(),
        StructKind::Named(fields) => {
            let names = fields.iter().map(|f| FieldName::Named(f.name.clone()));
            names.collect()
        }
    };
    let refs = names.into_iter().map(|name| {
        let field = field_expr(base, name);
        ref_expr(match is_packed {
            true => Expr {
                kind: ExprKind::Block {
                    label: None,
                    block: Box::new(block_of(Vec::new(), Some(field))),
                    is_unsafe: false,
                },
                span: D,
            },
            false => field,
        })
    });
    refs.collect()
}

pub(super) fn call_expr(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr {
        kind: ExprKind::Call {
            callee: Box::new(callee),
            args,
        },
        span: D,
    }
}

fn method_expr(receiver: Expr, method: &str, args: Vec<Expr>) -> Expr {
    Expr {
        kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
            receiver: Box::new(receiver),
            method: String::from(method),
            span: D,
            ty_args: GenericArgs::EMPTY,
            args,
        })),
        span: D,
    }
}

fn ident_pat(name: &str) -> Pat {
    Pat {
        kind: PatKind::Ident {
            is_mut: false,
            by_ref: false,
            name: String::from(name),
            subpat: None,
        },
        span: D,
    }
}

pub(super) fn block_of(stmts: Vec<Stmt>, tail: Option<Expr>) -> Block {
    Block {
        items: None,
        stmts,
        tail: tail.map(Box::new),
        span: D,
    }
}

/// The declared parts of a derived impl.
#[derive(Clone)]
struct Header {
    generics: GenericParams,
    where_clause: WhereClause,
    target: TypeExpr,
    /// The types of fields that are associated types of a parameter, `T::Name`, with the
    /// lifetimes that binders around them have. The derived trait must hold for them and for the
    /// parameters.
    projections: Vec<(Binder, TypeExpr)>,
}

impl Header {
    /// None if `decl` is no struct, enum, or union.
    fn new(decl: &GenericTypeTemplate) -> Option<(Self, &AdtBody)> {
        let GenericTypeKind::Adt {
            name_span,
            where_clause,
            body,
            ..
        } = &decl.kind
        else {
            return None;
        };
        let (name, generics) = (&decl.name, &decl.generics);
        let mut generics = generics.clone();
        let mut args = Vec::with_capacity(generics.len());
        for g in generics.iter_mut() {
            args.push(match g {
                GenericParam::Type(p) => {
                    p.default = None;
                    GenericArg::Type(TypeExpr::ident(&p.name, D))
                }
                GenericParam::Const(p) => {
                    p.default = None;
                    GenericArg::Const(path_expr(&[&p.name]))
                }
            });
        }
        let is_param = |n: &String| {
            let mut params = generics.iter();
            params.any(|g| matches!(g, GenericParam::Type(p) if p.name == *n))
        };
        let mut projections = Vec::new();
        for ty in body.field_types() {
            ty.any(&mut |part| {
                if let TypePart::Type(t) = part
                    && let TypeExprKind::Path { segs, .. } = &t.kind
                    && segs.len() > 1
                    && is_param(&segs[0])
                {
                    projections.push((binder_around(t, &generics), t.clone()));
                }
                false
            });
        }
        let lifetimes = generics.lifetimes.iter().map(|p| p.lifetime.clone());
        let kind = TypeExprKind::Path {
            segs: vec![name.clone()],
            args: GenericArgs::new(lifetimes.collect(), args),
        };
        let header = Self {
            generics,
            where_clause: where_clause.clone(),
            target: TypeExpr {
                kind,
                span: *name_span,
            },
            projections,
        };
        Some((header, body))
    }

    fn has_type_params(&self) -> bool {
        let mut params = self.generics.iter();
        params.any(|g| matches!(g, GenericParam::Type(_)))
    }

    /// This header for an impl that requires `traits` of the parameters and of the projections.
    fn bounded(&self, traits: &[Vec<String>]) -> Self {
        let mut out = self.clone();
        let bounds: Vec<Bound> = traits.iter().cloned().map(trait_bound).collect();
        for g in out.generics.iter_mut() {
            if let GenericParam::Type(p) = g {
                p.bounds.extend_from_slice(&bounds);
            }
        }
        for (binder, ty) in &self.projections {
            out.where_clause.push(WherePredicate {
                binder: binder.clone(),
                ty: ty.clone(),
                bounds: bounds.clone(),
            });
        }
        out
    }
}

/// The lifetimes in the type `ty` that neither `generics` nor a binder inside of it declares.
fn binder_around(ty: &TypeExpr, generics: &GenericParams) -> Binder {
    let mut named: Vec<Lifetime> = Vec::new();
    let mut declared: Vec<Lifetime> = Vec::new();
    declared.extend(generics.lifetimes.iter().map(|p| p.lifetime.clone()));
    ty.any(&mut |part| {
        match part {
            TypePart::Lifetime(l) => named.push(l.clone()),
            TypePart::Type(t) => match &t.kind {
                TypeExprKind::FnPtr(p) => declared.extend(p.binder.iter().cloned()),
                TypeExprKind::Dyn(list) | TypeExprKind::Impl(list) => {
                    declared.extend(list.iter().flat_map(|b| b.binder()).cloned());
                }
                _ => {}
            },
            TypePart::Const(_) => {}
        }
        false
    });
    let mut binder = Binder::new();
    for l in named {
        let is_known = |known: &[Lifetime]| known.iter().any(|k| k.name == l.name);
        if matches!(l.name, LifetimeName::Named(_)) && !is_known(&declared) && !is_known(&binder) {
            binder.push(l);
        }
    }
    binder
}

fn trait_bound(path: Vec<String>) -> Bound {
    Bound::Trait(TraitBound {
        binder: Binder::new(),
        path,
        args: GenericArgs::EMPTY,
        assocs: Vec::new(),
        span: D,
    })
}

fn self_ref_param() -> FnParam {
    FnParam::SelfParam {
        by: SelfBy::Ref {
            lifetime: None,
            mutable: false,
        },
        span: D,
    }
}

fn other_ref_param() -> FnParam {
    FnParam::Typed {
        pat: ident_pat("other"),
        ty: TypeExpr {
            kind: TypeExprKind::Ref {
                lifetime: None,
                mutable: false,
                inner: Box::new(path_ty(&["Self"])),
            },
            span: D,
        },
        span: D,
    }
}

fn variant_pat(v: &VariantDecl, prefix: &str) -> (Pat, Vec<(String, String)>) {
    match &v.kind {
        StructKind::Unit => (
            Pat {
                kind: PatKind::path(vec![String::from("Self"), v.name.clone()]),
                span: D,
            },
            Vec::new(),
        ),
        StructKind::Tuple(tfs) => {
            let mut elems = Vec::with_capacity(tfs.len());
            let mut binds = Vec::with_capacity(tfs.len());
            for i in 0..tfs.len() {
                let b = format!("${prefix}{i}");
                elems.push(ident_pat(&b));
                binds.push((format!("{i}"), b));
            }
            (
                Pat {
                    kind: PatKind::tuple_struct(
                        vec![String::from("Self"), v.name.clone()],
                        elems,
                        None,
                    ),
                    span: D,
                },
                binds,
            )
        }
        StructKind::Named(nfs) => {
            let mut pfields = Vec::with_capacity(nfs.len());
            let mut binds = Vec::with_capacity(nfs.len());
            for (i, f) in nfs.iter().enumerate() {
                let b = format!("${prefix}{i}");
                pfields.push(FieldPat {
                    name: f.name.clone(),
                    pat: ident_pat(&b),
                    span: D,
                });
                binds.push((f.name.clone(), b));
            }
            (
                Pat {
                    kind: PatKind::Struct(Box::new(StructPat {
                        path: vec![String::from("Self"), v.name.clone()],
                        ty_args: GenericArgs::EMPTY,
                        fields: pfields,
                        rest: false,
                    })),
                    span: D,
                },
                binds,
            )
        }
    }
}

/// The type of the last field may be unsized, so that a reference to it cannot become
/// `&dyn Debug`, but a reference to the reference can.
fn sized(field: Expr, is_last: bool) -> Expr {
    if is_last { ref_expr(field) } else { field }
}

fn build_debug_body(name: &str, body: &AdtBody, is_packed: bool) -> Block {
    match body {
        AdtBody::Struct(kind) => {
            let expr = match kind {
                StructKind::Unit => method_expr(
                    path_expr(&["f"]),
                    "write_str",
                    vec![Expr {
                        kind: ExprKind::StrLit(name.into()),
                        span: D,
                    }],
                ),
                StructKind::Tuple(tfs) => {
                    let mut chain = method_expr(
                        path_expr(&["f"]),
                        "debug_tuple",
                        vec![Expr {
                            kind: ExprKind::StrLit(name.into()),
                            span: D,
                        }],
                    );
                    for (i, field) in field_refs("self", kind, is_packed).into_iter().enumerate() {
                        let field = sized(field, i + 1 == tfs.len());
                        chain = method_expr(chain, "field", vec![field]);
                    }
                    method_expr(chain, "finish", Vec::new())
                }
                StructKind::Named(nfs) => {
                    let mut chain = method_expr(
                        path_expr(&["f"]),
                        "debug_struct",
                        vec![Expr {
                            kind: ExprKind::StrLit(name.into()),
                            span: D,
                        }],
                    );
                    let fields = field_refs("self", kind, is_packed);
                    for (i, (f, field)) in nfs.iter().zip(fields).enumerate() {
                        let name = Expr {
                            kind: ExprKind::StrLit(f.name.clone()),
                            span: D,
                        };
                        let field = sized(field, i + 1 == nfs.len());
                        chain = method_expr(chain, "field", vec![name, field]);
                    }
                    method_expr(chain, "finish", Vec::new())
                }
            };
            block_of(Vec::new(), Some(expr))
        }
        AdtBody::Enum(variants) => {
            let mut arms = Vec::with_capacity(variants.len());
            for v in variants {
                let (pat, binds) = variant_pat(v, "f");
                let body = match &v.kind {
                    StructKind::Unit => method_expr(
                        path_expr(&["f"]),
                        "write_str",
                        vec![Expr {
                            kind: ExprKind::StrLit(v.name.clone()),
                            span: D,
                        }],
                    ),
                    StructKind::Tuple(_) => {
                        let mut chain = method_expr(
                            path_expr(&["f"]),
                            "debug_tuple",
                            vec![Expr {
                                kind: ExprKind::StrLit(v.name.clone()),
                                span: D,
                            }],
                        );
                        for (_, b) in &binds {
                            chain = method_expr(chain, "field", vec![path_expr(&[b])]);
                        }
                        method_expr(chain, "finish", Vec::new())
                    }
                    StructKind::Named(_) => {
                        let mut chain = method_expr(
                            path_expr(&["f"]),
                            "debug_struct",
                            vec![Expr {
                                kind: ExprKind::StrLit(v.name.clone()),
                                span: D,
                            }],
                        );
                        for (fname, b) in &binds {
                            chain = method_expr(
                                chain,
                                "field",
                                vec![
                                    Expr {
                                        kind: ExprKind::StrLit(fname.clone()),
                                        span: D,
                                    },
                                    path_expr(&[b]),
                                ],
                            );
                        }
                        method_expr(chain, "finish", Vec::new())
                    }
                };
                arms.push(MatchArm {
                    pat,
                    guard: None,
                    body,
                    span: D,
                });
            }
            block_of(
                Vec::new(),
                Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(path_expr(&["self"])),
                        arms,
                    },
                    span: D,
                }),
            )
        }
        AdtBody::Union(_) => block_of(
            Vec::new(),
            Some(method_expr(
                path_expr(&["f"]),
                "write_str",
                vec![Expr {
                    kind: ExprKind::StrLit(name.into()),
                    span: D,
                }],
            )),
        ),
    }
}

fn build_clone_body(body: &AdtBody, is_packed: bool) -> Block {
    let clone_fn = || path_expr(&["core", "clone", "Clone", "clone"]);
    match body {
        AdtBody::Struct(kind) => {
            let fields = field_refs("self", kind, is_packed).into_iter();
            let clones = fields.map(|field| call_expr(clone_fn(), vec![field]));
            let expr = match kind {
                StructKind::Unit => path_expr(&["Self"]),
                StructKind::Tuple(_) => call_expr(path_expr(&["Self"]), clones.collect()),
                StructKind::Named(nfs) => {
                    let names = nfs.iter().map(|f| f.name.clone());
                    let fields = names.zip(clones).collect();
                    Expr {
                        kind: ExprKind::StructLit(Box::new(StructLitExpr {
                            path: vec![String::from("Self")],
                            ty_args: GenericArgs::EMPTY,
                            fields,
                            base: None,
                            has_rest: false,
                        })),
                        span: D,
                    }
                }
            };
            block_of(Vec::new(), Some(expr))
        }
        AdtBody::Enum(variants) => {
            let mut arms = Vec::with_capacity(variants.len());
            for v in variants {
                let (pat, binds) = variant_pat(v, "c");
                let body = match &v.kind {
                    StructKind::Unit => Expr {
                        kind: ExprKind::Path {
                            segs: vec![String::from("Self"), v.name.clone()],
                            args: PathArgs::EMPTY,
                        },
                        span: D,
                    },
                    StructKind::Tuple(_) => {
                        let args = binds
                            .iter()
                            .map(|(_, b)| call_expr(clone_fn(), vec![path_expr(&[b])]))
                            .collect();
                        call_expr(
                            Expr {
                                kind: ExprKind::Path {
                                    segs: vec![String::from("Self"), v.name.clone()],
                                    args: PathArgs::EMPTY,
                                },
                                span: D,
                            },
                            args,
                        )
                    }
                    StructKind::Named(_) => {
                        let fields = binds
                            .iter()
                            .map(|(fname, b)| {
                                (fname.clone(), call_expr(clone_fn(), vec![path_expr(&[b])]))
                            })
                            .collect();
                        Expr {
                            kind: ExprKind::StructLit(Box::new(StructLitExpr {
                                path: vec![String::from("Self"), v.name.clone()],
                                ty_args: GenericArgs::EMPTY,
                                fields,
                                base: None,
                                has_rest: false,
                            })),
                            span: D,
                        }
                    }
                };
                arms.push(MatchArm {
                    pat,
                    guard: None,
                    body,
                    span: D,
                });
            }
            block_of(
                Vec::new(),
                Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(path_expr(&["self"])),
                        arms,
                    },
                    span: D,
                }),
            )
        }
        AdtBody::Union(_) => block_of(
            Vec::new(),
            Some(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(path_expr(&["self"])),
                },
                span: D,
            }),
        ),
    }
}

fn build_default_body(body: &AdtBody) -> Option<Block> {
    let def_call = || {
        call_expr(
            path_expr(&["core", "default", "Default", "default"]),
            Vec::new(),
        )
    };
    match body {
        AdtBody::Struct(kind) => {
            let expr = match kind {
                StructKind::Unit => path_expr(&["Self"]),
                StructKind::Tuple(tfs) => {
                    let args = (0..tfs.len()).map(|_| def_call()).collect();
                    call_expr(path_expr(&["Self"]), args)
                }
                StructKind::Named(nfs) => {
                    let fields = nfs
                        .iter()
                        .map(|f| (f.name.clone(), f.default.clone().unwrap_or_else(def_call)))
                        .collect();
                    Expr {
                        kind: ExprKind::StructLit(Box::new(StructLitExpr {
                            path: vec![String::from("Self")],
                            ty_args: GenericArgs::EMPTY,
                            fields,
                            base: None,
                            has_rest: false,
                        })),
                        span: D,
                    }
                }
            };
            Some(block_of(Vec::new(), Some(expr)))
        }
        AdtBody::Enum(variants) => {
            let v = variants.iter().find(|v| v.is_default)?;
            let expr = match &v.kind {
                StructKind::Unit => Expr {
                    kind: ExprKind::Path {
                        segs: vec![String::from("Self"), v.name.clone()],
                        args: PathArgs::EMPTY,
                    },
                    span: D,
                },
                StructKind::Tuple(tfs) => {
                    let args = (0..tfs.len()).map(|_| def_call()).collect();
                    call_expr(
                        Expr {
                            kind: ExprKind::Path {
                                segs: vec![String::from("Self"), v.name.clone()],
                                args: PathArgs::EMPTY,
                            },
                            span: D,
                        },
                        args,
                    )
                }
                StructKind::Named(nfs) => {
                    let fields = nfs
                        .iter()
                        .map(|f| (f.name.clone(), f.default.clone().unwrap_or_else(def_call)))
                        .collect();
                    Expr {
                        kind: ExprKind::StructLit(Box::new(StructLitExpr {
                            path: vec![String::from("Self"), v.name.clone()],
                            ty_args: GenericArgs::EMPTY,
                            fields,
                            base: None,
                            has_rest: false,
                        })),
                        span: D,
                    }
                }
            };
            Some(block_of(Vec::new(), Some(expr)))
        }
        AdtBody::Union(_) => None,
    }
}

fn chain_eq_pairs(pairs: Vec<(Expr, Expr)>) -> Expr {
    let mut it = pairs
        .into_iter()
        .map(|(a, b)| call_expr(path_expr(&["core", "cmp", "PartialEq", "eq"]), vec![a, b]));
    let Some(mut acc) = it.next() else {
        return Expr {
            kind: ExprKind::BoolLit(true),
            span: D,
        };
    };
    for next in it {
        acc = Expr {
            kind: ExprKind::Binary {
                op: BinOpKind::LogAnd,
                lhs: Box::new(acc),
                rhs: Box::new(next),
            },
            span: D,
        };
    }
    acc
}

fn build_partial_eq_body(body: &AdtBody, is_packed: bool) -> Block {
    match body {
        AdtBody::Struct(kind) => {
            let [own, others] =
                ["self", "other"].map(|base| field_refs(base, kind, is_packed).into_iter());
            let pairs = own.zip(others).collect();
            block_of(Vec::new(), Some(chain_eq_pairs(pairs)))
        }
        AdtBody::Enum(variants) => {
            let mut arms = Vec::with_capacity(variants.len() + 1);
            for v in variants {
                let (pa, ba) = variant_pat(v, "a");
                let (pb, bb) = variant_pat(v, "b");
                let pairs = ba
                    .iter()
                    .zip(bb.iter())
                    .map(|((_, a), (_, b))| (path_expr(&[a]), path_expr(&[b])))
                    .collect();
                arms.push(MatchArm {
                    pat: Pat {
                        kind: PatKind::Tuple {
                            elems: vec![pa, pb],
                            rest_pos: None,
                        },
                        span: D,
                    },
                    guard: None,
                    body: chain_eq_pairs(pairs),
                    span: D,
                });
            }
            if variants.len() > 1 {
                arms.push(MatchArm {
                    pat: Pat {
                        kind: PatKind::Wildcard,
                        span: D,
                    },
                    guard: None,
                    body: Expr {
                        kind: ExprKind::BoolLit(false),
                        span: D,
                    },
                    span: D,
                });
            }
            block_of(
                Vec::new(),
                Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(Expr {
                            kind: ExprKind::Tuple(vec![
                                path_expr(&["self"]),
                                path_expr(&["other"]),
                            ]),
                            span: D,
                        }),
                        arms,
                    },
                    span: D,
                }),
            )
        }
        AdtBody::Union(_) => block_of(
            Vec::new(),
            Some(Expr {
                kind: ExprKind::BoolLit(false),
                span: D,
            }),
        ),
    }
}

fn chain_cmp_pairs(pairs: Vec<(Expr, Expr)>, is_partial: bool) -> Expr {
    let mut acc = if is_partial {
        call_expr(
            path_expr(&["core", "option", "Option", "Some"]),
            vec![path_expr(&["core", "cmp", "Ordering", "Equal"])],
        )
    } else {
        path_expr(&["core", "cmp", "Ordering", "Equal"])
    };
    let equal = Pat {
        kind: PatKind::path(full_path(&["core", "cmp", "Ordering", "Equal"])),
        span: D,
    };
    let eq_pat = match is_partial {
        true => {
            let some = full_path(&["core", "option", "Option", "Some"]);
            Pat {
                kind: PatKind::tuple_struct(some, vec![equal], None),
                span: D,
            }
        }
        false => equal,
    };
    for (a, b) in pairs.into_iter().rev() {
        let cmp_call = if is_partial {
            call_expr(
                path_expr(&["core", "cmp", "PartialOrd", "partial_cmp"]),
                vec![a, b],
            )
        } else {
            call_expr(path_expr(&["core", "cmp", "Ord", "cmp"]), vec![a, b])
        };
        acc = Expr {
            kind: ExprKind::Match {
                scrutinee: Box::new(cmp_call),
                arms: vec![
                    MatchArm {
                        pat: eq_pat.clone(),
                        guard: None,
                        body: acc,
                        span: D,
                    },
                    MatchArm {
                        pat: ident_pat("$ord"),
                        guard: None,
                        body: path_expr(&["$ord"]),
                        span: D,
                    },
                ],
            },
            span: D,
        };
    }
    acc
}

/// The discriminant of the enum behind the reference `scrutinee`.
fn variant_disc_expr(scrutinee: &str) -> Expr {
    let function = path_expr(&["core", "intrinsics", "discriminant_value"]);
    call_expr(function, vec![path_expr(&[scrutinee])])
}

fn build_ord_body(body: &AdtBody, is_partial: bool, is_packed: bool) -> Block {
    match body {
        AdtBody::Struct(kind) => {
            let [own, others] =
                ["self", "other"].map(|base| field_refs(base, kind, is_packed).into_iter());
            let pairs = own.zip(others).collect();
            block_of(Vec::new(), Some(chain_cmp_pairs(pairs, is_partial)))
        }
        AdtBody::Enum(variants) => {
            let mut arms = Vec::with_capacity(variants.len() + 1);
            for v in variants {
                let (pa, ba) = variant_pat(v, "a");
                let (pb, bb) = variant_pat(v, "b");
                let pairs = ba
                    .iter()
                    .zip(bb.iter())
                    .map(|((_, a), (_, b))| (path_expr(&[a]), path_expr(&[b])))
                    .collect();
                arms.push(MatchArm {
                    pat: Pat {
                        kind: PatKind::Tuple {
                            elems: vec![pa, pb],
                            rest_pos: None,
                        },
                        span: D,
                    },
                    guard: None,
                    body: chain_cmp_pairs(pairs, is_partial),
                    span: D,
                });
            }
            if variants.len() > 1 {
                let d1 = variant_disc_expr("self");
                let d2 = variant_disc_expr("other");
                let cmp_disc = if is_partial {
                    call_expr(
                        path_expr(&["core", "cmp", "PartialOrd", "partial_cmp"]),
                        vec![ref_expr(d1), ref_expr(d2)],
                    )
                } else {
                    call_expr(
                        path_expr(&["core", "cmp", "Ord", "cmp"]),
                        vec![ref_expr(d1), ref_expr(d2)],
                    )
                };
                arms.push(MatchArm {
                    pat: Pat {
                        kind: PatKind::Wildcard,
                        span: D,
                    },
                    guard: None,
                    body: cmp_disc,
                    span: D,
                });
            }
            block_of(
                Vec::new(),
                Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(Expr {
                            kind: ExprKind::Tuple(vec![
                                path_expr(&["self"]),
                                path_expr(&["other"]),
                            ]),
                            span: D,
                        }),
                        arms,
                    },
                    span: D,
                }),
            )
        }
        AdtBody::Union(_) => block_of(Vec::new(), Some(chain_cmp_pairs(Vec::new(), is_partial))),
    }
}

fn build_hash_body(body: &AdtBody, is_packed: bool) -> Block {
    let hash_field = |e: Expr| Stmt {
        kind: StmtKind::Expr {
            expr: call_expr(
                path_expr(&["core", "hash", "Hash", "hash"]),
                vec![e, path_expr(&["$state"])],
            ),
            has_semi: true,
        },
        span: D,
    };
    match body {
        AdtBody::Struct(kind) => {
            let fields = field_refs("self", kind, is_packed);
            block_of(fields.into_iter().map(hash_field).collect(), None)
        }
        AdtBody::Enum(variants) => {
            let mut arms = Vec::with_capacity(variants.len());
            for v in variants {
                let (pat, binds) = variant_pat(v, "h");
                let mut stmts = Vec::with_capacity(binds.len());
                for (_, b) in &binds {
                    stmts.push(hash_field(path_expr(&[b])));
                }
                arms.push(MatchArm {
                    pat,
                    guard: None,
                    body: Expr {
                        kind: ExprKind::Block {
                            label: None,
                            block: Box::new(block_of(stmts, None)),
                            is_unsafe: false,
                        },
                        span: D,
                    },
                    span: D,
                });
            }
            // The value of the discriminant, in its type, comes first.
            let mut first = Vec::new();
            if variants.len() > 1 {
                let function = path_expr(&["core", "intrinsics", "discriminant_value"]);
                let value = call_expr(function, vec![path_expr(&["self"])]);
                first.push(hash_field(ref_expr(value)));
            }
            block_of(
                first,
                Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(path_expr(&["self"])),
                        arms,
                    },
                    span: D,
                }),
            )
        }
        AdtBody::Union(_) => block_of(Vec::new(), None),
    }
}

/// `&mut` of a type of the core library.
fn mut_ref_param(name: &str, ty: &[&str]) -> FnParam {
    FnParam::Typed {
        pat: ident_pat(name),
        ty: TypeExpr {
            kind: TypeExprKind::Ref {
                lifetime: None,
                mutable: true,
                inner: Box::new(path_ty(ty)),
            },
            span: D,
        },
        span: D,
    }
}

/// The parameters and the return type of the method of a derived trait.
fn signature(name: &str) -> (Vec<FnParam>, Option<TypeExpr>) {
    let two = || vec![self_ref_param(), other_ref_param()];
    let this = || Some(path_ty(&["Self"]));
    let ordering = path_ty(&["core", "cmp", "Ordering"]);
    match name {
        "fmt" => (
            vec![
                self_ref_param(),
                mut_ref_param("f", &["core", "fmt", "Formatter"]),
            ],
            Some(path_ty(&["core", "fmt", "Result"])),
        ),
        "hash" => (
            vec![self_ref_param(), mut_ref_param("$state", &["$H"])],
            None,
        ),
        "clone" => (vec![self_ref_param()], this()),
        "default" => (Vec::new(), this()),
        "eq" => (two(), Some(path_ty(&["bool"]))),
        "cmp" => (two(), Some(ordering)),
        _ => {
            let mut option = path_ty(&["core", "option", "Option"]);
            if let TypeExprKind::Path { args, .. } = &mut option.kind {
                *args = vec![GenericArg::Type(ordering)].into();
            }
            (two(), Some(option))
        }
    }
}

impl Sema {
    /// Records the traits to derive for the type of the declaration `decl`.
    pub(super) fn queue_derives(&mut self, decl: Rc<GenericTypeTemplate>, attrs: Vec<Attr>) {
        let mut traits = DERIVABLE.iter();
        if traits.any(|(_, name, _)| has_derive(&attrs, name)) {
            self.pending_derives.push(PendingDerive {
                mod_id: decl.mod_id,
                attrs,
                decl,
            });
        }
    }

    pub(crate) fn synthesize_all_derived_impls(&mut self) {
        for pd in core::mem::take(&mut self.pending_derives) {
            let Some((header, body)) = Header::new(&pd.decl) else {
                continue;
            };
            for (module, name, method) in DERIVABLE {
                let mut derives = derives_of(&pd.attrs, name);
                if derives.next().is_some() {
                    self.derive_impl(&pd, body, &header, (module, name), method);
                }
                if let Some(second) = derives.next() {
                    let message = format!(
                        "conflicting implementations of trait `{name}` for type `{}`",
                        pd.decl.name
                    );
                    self.errors
                        .push(RustError::new(Phase::Sema, second.span, message));
                }
            }
        }
    }

    /// Adds the impl of the trait `name` that `pd` derives. The bounds of its parameters are the
    /// declared ones and the trait itself.
    fn derive_impl(
        &mut self,
        pd: &PendingDerive,
        body: &AdtBody,
        original: &Header,
        (module, name): (&str, &str),
        method: Option<&str>,
    ) {
        let Some(trait_id) = self.core_trait_id(module, name) else {
            return;
        };
        let mut reject = |message: String| {
            let error = RustError::new(Phase::Sema, pd.decl.span, message);
            self.errors.push(error);
        };
        let is_union = matches!(body, AdtBody::Union(_));
        let is_packed = pd.decl.repr.packed.is_some();
        // A `Copy` type without type parameters is cloned by copying it.
        let by_copy = is_union || has_derive(&pd.attrs, "Copy") && !original.has_type_params();
        let this = || {
            let expr = Box::new(path_expr(&["self"]));
            let op = UnaryOp::Deref;
            let kind = ExprKind::Unary { op, expr };
            Expr { kind, span: D }
        };
        let value = |e: Expr| block_of(Vec::new(), Some(e));
        let block = match name {
            _ if method.is_none() => None,
            "Clone" if by_copy => Some(value(this())),
            _ if is_union => {
                return reject(format!("`{name}` cannot be derived for unions"));
            }
            "Default" => match build_default_body(body) {
                Some(block) => Some(block),
                None => return reject(String::from("no variant is the `#[default]`")),
            },
            _ if body.is_empty() => {
                let scrutinee = Box::new(this());
                let arms = Vec::new();
                let kind = ExprKind::Match { scrutinee, arms };
                Some(value(Expr { kind, span: D }))
            }
            "Clone" => Some(build_clone_body(body, is_packed)),
            "Debug" => Some(build_debug_body(&pd.decl.name, body, is_packed)),
            "PartialEq" => Some(build_partial_eq_body(body, is_packed)),
            "PartialOrd" => Some(build_ord_body(body, true, is_packed)),
            "Ord" => Some(build_ord_body(body, false, is_packed)),
            _ => Some(build_hash_body(body, is_packed)),
        };
        let path = |module: &str, name: &str| -> Vec<String> { names::library(&[module, name]) };
        let own = path(module, name);
        let header = match name {
            // The default variant of an enum has no fields.
            "Default" if matches!(body, AdtBody::Enum(_)) => original.bounded(&[]),
            "Clone" | "TrivialClone" if is_union => {
                original.bounded(&[path("clone", "Clone"), path("marker", "Copy")])
            }
            // The method copies the fields, as nothing can refer to them.
            _ if is_packed && method.is_some() && name != "Default" => {
                original.bounded(&[own.clone(), path("marker", "Copy")])
            }
            _ => original.bounded(core::slice::from_ref(&own)),
        };
        let items = method.zip(block).map(|(method, block)| {
            let (params, ret) = signature(method);
            let mut generics = GenericParams::default();
            if method == "hash" {
                generics.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name: String::from("$H"),
                    is_implicit: false,
                    bounds: vec![trait_bound(path("hash", "Hasher"))],
                    default: None,
                    may_dangle: false,
                    span: D,
                })));
            }
            let decl = FnDecl {
                name_span: D,
                name: String::from(method),
                generics,
                where_clause: WhereClause::default(),
                call: CallKind::default(),
                is_const: has_derive_const(&pd.attrs, name),
                params: params.into(),
                ret,
                body: Some(alloc::rc::Rc::new(block)),
                span: D,
                unstable: None,
            };
            let inline = Attr {
                path: vec![String::from("inline")],
                args: AttrArgs::Empty,
                is_unsafe: false,
                span: D,
                at: D,
            };
            Item {
                blocks: ThinVec::new(),
                attrs: if name == "Clone" && by_copy {
                    vec![inline]
                } else {
                    Vec::new()
                },
                vis: Vis::PRIVATE,
                is_default: false,
                kind: ItemKind::Fn(Box::new(decl)),
                span: D,
            }
        });
        if name == "Clone" && by_copy {
            self.derive_impl(pd, body, original, ("clone", "TrivialClone"), None);
        }
        self.trait_impls.push(TraitImplTemplate {
            mod_id: pd.mod_id,
            trait_id: Some(trait_id),
            block: alloc::rc::Rc::new(ImplBlock {
                is_unsafe: self.traits[trait_id.0 as usize].decl.is_unsafe,
                is_negative: false,
                is_default: false,
                is_derived: true,
                generics: header.generics,
                where_clause: header.where_clause,
                trait_path: Some((own, GenericArgs::EMPTY)),
                trait_span: derive_of(&pd.attrs, name).map_or(D, |a| a.span),
                target: header.target,
                items: items.into_iter().collect(),
                span: D,
            }),
        });
    }
}
