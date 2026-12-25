//! Automatic `#[derive(...)]` trait impl synthesis (`Debug`, `Clone`, `Default`,
//! `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`) for concrete, generic, and
//! function-local structs and enums.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::generics::TraitImplTemplate;
use super::{Sema, has_derive, has_derive_const};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::types::TypeId;

#[derive(Debug, Clone)]
pub(crate) enum DeriveDecl {
    Struct(StructDecl),
    Enum(EnumDecl),
    Union(UnionDecl),
}

#[derive(Debug, Clone)]
pub(crate) struct PendingDerive {
    pub mod_id: usize,
    pub attrs: Vec<Attr>,
    pub decl: DeriveDecl,
    pub resolved_target: Option<TypeId>,
}

impl DeriveDecl {
    fn span(&self) -> Span {
        match self {
            DeriveDecl::Struct(s) => s.span,
            DeriveDecl::Enum(e) => e.span,
            DeriveDecl::Union(u) => u.span,
        }
    }

    /// Whether it is an enum without variants.
    fn is_empty(&self) -> bool {
        matches!(self, DeriveDecl::Enum(e) if e.variants.is_empty())
    }

    fn field_types(&self) -> Vec<&TypeExpr> {
        let of = |kind| match kind {
            &StructKind::Unit => Vec::new(),
            StructKind::Tuple(fs) => fs.iter().map(|f| &f.ty).collect(),
            StructKind::Named(fs) => fs.iter().map(|f| &f.ty).collect(),
        };
        match self {
            DeriveDecl::Struct(s) => of(&s.kind),
            DeriveDecl::Enum(e) => e.variants.iter().flat_map(|v| of(&v.kind)).collect(),
            DeriveDecl::Union(u) => u.fields.iter().map(|f| &f.ty).collect(),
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

pub(super) fn path_expr(segs: &[&str]) -> Expr {
    let mut full = Vec::with_capacity(segs.len() + 1);
    if segs.first() == Some(&"core") {
        full.push(String::new());
    }
    full.extend(segs.iter().map(|&s| String::from(s)));
    Expr {
        kind: ExprKind::Path {
            segs: full,
            args: PathArgs::EMPTY,
        },
        span: D,
    }
}

pub(super) fn path_ty(segs: &[&str]) -> TypeExpr {
    let mut full = Vec::with_capacity(segs.len() + 1);
    if segs.first() == Some(&"core") {
        full.push(String::new());
    }
    full.extend(segs.iter().map(|&s| String::from(s)));
    TypeExpr {
        kind: TypeExprKind::Path {
            segs: full,
            args: ThinVec::new(),
        },
        span: D,
    }
}

fn ref_expr(e: Expr) -> Expr {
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

fn named_field(base: &str, name: &str) -> Expr {
    field_expr(base, FieldName::Named(String::from(name)))
}

fn index_field(base: &str, idx: usize) -> Expr {
    field_expr(base, FieldName::Index(idx as u32))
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
            ty_args: Vec::new(),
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
    generics: Vec<GenericParam>,
    where_clause: Vec<WherePredicate>,
    where_bounds: WhereBounds,
    target: TypeExpr,
    /// The types of fields that are associated types of a parameter, `T::Name`. The derived
    /// trait must hold for them and for the parameters.
    projections: Vec<TypeExpr>,
}

impl Header {
    fn new(decl: &DeriveDecl) -> Self {
        let (name, generics, where_clause, where_bounds) = match decl {
            DeriveDecl::Struct(s) => (&s.name, &s.generics, &s.where_clause, &s.where_bounds),
            DeriveDecl::Enum(e) => (&e.name, &e.generics, &e.where_clause, &e.where_bounds),
            DeriveDecl::Union(u) => (&u.name, &u.generics, &u.where_clause, &u.where_bounds),
        };
        let mut generics = generics.clone();
        let mut args = Vec::with_capacity(generics.len());
        for g in &mut generics {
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
        for ty in decl.field_types() {
            ty.any(&mut |part| {
                if let TypePart::Type(t) = part
                    && let TypeExprKind::Path { segs, .. } = &t.kind
                    && segs.len() > 1
                    && is_param(&segs[0])
                {
                    projections.push(t.clone());
                }
                false
            });
        }
        let kind = TypeExprKind::Path {
            segs: vec![name.clone()],
            args: args.into(),
        };
        Self {
            generics,
            where_clause: where_clause.clone(),
            where_bounds: where_bounds.clone(),
            target: TypeExpr { kind, span: D },
            projections,
        }
    }

    fn has_type_params(&self) -> bool {
        let mut params = self.generics.iter();
        params.any(|g| matches!(g, GenericParam::Type(_)))
    }

    /// This header for an impl that requires `traits` of the parameters and of the projections.
    fn bounded(&self, traits: &[Vec<String>]) -> Self {
        let mut out = self.clone();
        let bounds: Vec<Bound> = traits.iter().cloned().map(trait_bound).collect();
        for g in &mut out.generics {
            if let GenericParam::Type(p) = g {
                p.bounds.extend_from_slice(&bounds);
                p.trait_bounds.extend_from_slice(traits);
            }
        }
        for ty in &self.projections {
            out.where_clause.push(WherePredicate {
                ty: ty.clone(),
                bounds: bounds.clone(),
            });
        }
        for t in traits {
            let own = self.projections.iter();
            let own = own.map(|p| (p.clone(), t.clone(), Vec::new()));
            out.where_bounds.traits.extend(own);
        }
        out
    }
}

fn trait_bound(path: Vec<String>) -> Bound {
    Bound::Trait(TraitBound {
        path,
        args: Vec::new(),
        assocs: Vec::new(),
        span: D,
    })
}

fn self_ref_param() -> FnParam {
    FnParam::SelfParam {
        is_ref: true,
        is_mut: false,
        span: D,
    }
}

fn other_ref_param() -> FnParam {
    FnParam::Typed {
        pat: ident_pat("other"),
        ty: TypeExpr {
            kind: TypeExprKind::Ref {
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
                        ty_args: Vec::new(),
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

fn variant_wildcard_pat(v: &VariantDecl) -> Pat {
    match &v.kind {
        StructKind::Unit => Pat {
            kind: PatKind::path(vec![String::from("Self"), v.name.clone()]),
            span: D,
        },
        StructKind::Tuple(_) => Pat {
            kind: PatKind::tuple_struct(
                vec![String::from("Self"), v.name.clone()],
                Vec::new(),
                Some(0),
            ),
            span: D,
        },
        StructKind::Named(_) => Pat {
            kind: PatKind::Struct(Box::new(StructPat {
                path: vec![String::from("Self"), v.name.clone()],
                ty_args: Vec::new(),
                fields: Vec::new(),
                rest: true,
            })),
            span: D,
        },
    }
}

/// The type of the last field may be unsized, so that a reference to it cannot become
/// `&dyn Debug`, but a reference to the reference can.
fn sized(field: Expr, is_last: bool) -> Expr {
    if is_last { ref_expr(field) } else { field }
}

fn build_debug_body(decl: &DeriveDecl) -> Block {
    match decl {
        DeriveDecl::Struct(s) => {
            let expr = match &s.kind {
                StructKind::Unit => method_expr(
                    path_expr(&["f"]),
                    "write_str",
                    vec![Expr {
                        kind: ExprKind::StrLit(s.name.clone()),
                        span: D,
                    }],
                ),
                StructKind::Tuple(tfs) => {
                    let mut chain = method_expr(
                        path_expr(&["f"]),
                        "debug_tuple",
                        vec![Expr {
                            kind: ExprKind::StrLit(s.name.clone()),
                            span: D,
                        }],
                    );
                    for i in 0..tfs.len() {
                        let field = sized(ref_expr(index_field("self", i)), i + 1 == tfs.len());
                        chain = method_expr(chain, "field", vec![field]);
                    }
                    method_expr(chain, "finish", Vec::new())
                }
                StructKind::Named(nfs) => {
                    let mut chain = method_expr(
                        path_expr(&["f"]),
                        "debug_struct",
                        vec![Expr {
                            kind: ExprKind::StrLit(s.name.clone()),
                            span: D,
                        }],
                    );
                    for (i, f) in nfs.iter().enumerate() {
                        let name = Expr {
                            kind: ExprKind::StrLit(f.name.clone()),
                            span: D,
                        };
                        let field = ref_expr(named_field("self", &f.name));
                        let field = sized(field, i + 1 == nfs.len());
                        chain = method_expr(chain, "field", vec![name, field]);
                    }
                    method_expr(chain, "finish", Vec::new())
                }
            };
            block_of(Vec::new(), Some(expr))
        }
        DeriveDecl::Enum(e) => {
            let mut arms = Vec::with_capacity(e.variants.len());
            for v in &e.variants {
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
        DeriveDecl::Union(u) => block_of(
            Vec::new(),
            Some(method_expr(
                path_expr(&["f"]),
                "write_str",
                vec![Expr {
                    kind: ExprKind::StrLit(u.name.clone()),
                    span: D,
                }],
            )),
        ),
    }
}

fn build_clone_body(decl: &DeriveDecl) -> Block {
    let clone_fn = || path_expr(&["core", "clone", "Clone", "clone"]);
    match decl {
        DeriveDecl::Struct(s) => {
            let expr = match &s.kind {
                StructKind::Unit => path_expr(&["Self"]),
                StructKind::Tuple(tfs) => {
                    let args = (0..tfs.len())
                        .map(|i| call_expr(clone_fn(), vec![ref_expr(index_field("self", i))]))
                        .collect();
                    call_expr(path_expr(&["Self"]), args)
                }
                StructKind::Named(nfs) => {
                    let fields = nfs
                        .iter()
                        .map(|f| {
                            (
                                f.name.clone(),
                                call_expr(clone_fn(), vec![ref_expr(named_field("self", &f.name))]),
                            )
                        })
                        .collect();
                    Expr {
                        kind: ExprKind::StructLit(Box::new(StructLitExpr {
                            path: vec![String::from("Self")],
                            ty_args: Vec::new(),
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
        DeriveDecl::Enum(e) => {
            let mut arms = Vec::with_capacity(e.variants.len());
            for v in &e.variants {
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
                                ty_args: Vec::new(),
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
        DeriveDecl::Union(_) => block_of(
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

fn build_default_body(decl: &DeriveDecl) -> Option<Block> {
    let def_call = || {
        call_expr(
            path_expr(&["core", "default", "Default", "default"]),
            Vec::new(),
        )
    };
    match decl {
        DeriveDecl::Struct(s) => {
            let expr = match &s.kind {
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
                            ty_args: Vec::new(),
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
        DeriveDecl::Enum(e) => {
            let v = e.variants.iter().find(|v| v.is_default)?;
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
                            ty_args: Vec::new(),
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
        DeriveDecl::Union(_) => None,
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

fn build_partial_eq_body(decl: &DeriveDecl) -> Block {
    match decl {
        DeriveDecl::Struct(s) => {
            let pairs = match &s.kind {
                StructKind::Unit => Vec::new(),
                StructKind::Tuple(tfs) => (0..tfs.len())
                    .map(|i| {
                        (
                            ref_expr(index_field("self", i)),
                            ref_expr(index_field("other", i)),
                        )
                    })
                    .collect(),
                StructKind::Named(nfs) => nfs
                    .iter()
                    .map(|f| {
                        (
                            ref_expr(named_field("self", &f.name)),
                            ref_expr(named_field("other", &f.name)),
                        )
                    })
                    .collect(),
            };
            block_of(Vec::new(), Some(chain_eq_pairs(pairs)))
        }
        DeriveDecl::Enum(e) => {
            let mut arms = Vec::with_capacity(e.variants.len() + 1);
            for v in &e.variants {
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
            if e.variants.len() > 1 {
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
        DeriveDecl::Union(_) => block_of(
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
    let eq_pat = if is_partial {
        Pat {
            kind: PatKind::tuple_struct(
                vec![
                    String::new(),
                    String::from("core"),
                    String::from("option"),
                    String::from("Option"),
                    String::from("Some"),
                ],
                vec![Pat {
                    kind: PatKind::path(vec![
                        String::new(),
                        String::from("core"),
                        String::from("cmp"),
                        String::from("Ordering"),
                        String::from("Equal"),
                    ]),
                    span: D,
                }],
                None,
            ),
            span: D,
        }
    } else {
        Pat {
            kind: PatKind::path(vec![
                String::new(),
                String::from("core"),
                String::from("cmp"),
                String::from("Ordering"),
                String::from("Equal"),
            ]),
            span: D,
        }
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

fn enum_repr_int_name(attrs: &[Attr]) -> &'static str {
    match super::parse_repr_attrs(attrs).int_tag {
        Some(crate::rust::types::IntKind::I8) => "i8",
        Some(crate::rust::types::IntKind::I16) => "i16",
        Some(crate::rust::types::IntKind::I32) => "i32",
        Some(crate::rust::types::IntKind::I64) => "i64",
        Some(crate::rust::types::IntKind::I128) => "i128",
        Some(crate::rust::types::IntKind::Isize) => "isize",
        Some(crate::rust::types::IntKind::U8) => "u8",
        Some(crate::rust::types::IntKind::U16) => "u16",
        Some(crate::rust::types::IntKind::U32) => "u32",
        Some(crate::rust::types::IntKind::U64) => "u64",
        Some(crate::rust::types::IntKind::U128) => "u128",
        Some(crate::rust::types::IntKind::Usize) => "usize",
        None => "isize",
    }
}

/// The discriminant of the enum behind the reference `scrutinee`.
fn variant_disc_expr(scrutinee: &str, e: &EnumDecl, attrs: &[Attr]) -> Expr {
    if crate::rust::next() {
        let function = path_expr(&["core", "intrinsics", "discriminant_value"]);
        return call_expr(function, vec![path_expr(&[scrutinee])]);
    }
    let is_c_like = e
        .variants
        .iter()
        .all(|v| matches!(v.kind, StructKind::Unit));
    if is_c_like {
        let repr_ty = enum_repr_int_name(attrs);
        return Expr {
            kind: ExprKind::Cast {
                expr: Box::new(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(path_expr(&[scrutinee])),
                    },
                    span: D,
                }),
                ty: Box::new(path_ty(&[repr_ty])),
            },
            span: D,
        };
    }
    let arms = e
        .variants
        .iter()
        .enumerate()
        .map(|(idx, v)| MatchArm {
            pat: variant_wildcard_pat(v),
            guard: None,
            body: Expr {
                kind: ExprKind::IntLit {
                    value: IntLitVal::new(idx as u128),
                    suffix: Some(crate::rust::token::IntSuffix::Usize),
                },
                span: D,
            },
            span: D,
        })
        .collect();
    Expr {
        kind: ExprKind::Match {
            scrutinee: Box::new(path_expr(&[scrutinee])),
            arms,
        },
        span: D,
    }
}

fn build_ord_body(decl: &DeriveDecl, attrs: &[Attr], is_partial: bool) -> Block {
    match decl {
        DeriveDecl::Struct(s) => {
            let pairs = match &s.kind {
                StructKind::Unit => Vec::new(),
                StructKind::Tuple(tfs) => (0..tfs.len())
                    .map(|i| {
                        (
                            ref_expr(index_field("self", i)),
                            ref_expr(index_field("other", i)),
                        )
                    })
                    .collect(),
                StructKind::Named(nfs) => nfs
                    .iter()
                    .map(|f| {
                        (
                            ref_expr(named_field("self", &f.name)),
                            ref_expr(named_field("other", &f.name)),
                        )
                    })
                    .collect(),
            };
            block_of(Vec::new(), Some(chain_cmp_pairs(pairs, is_partial)))
        }
        DeriveDecl::Enum(e) => {
            let mut arms = Vec::with_capacity(e.variants.len() + 1);
            for v in &e.variants {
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
            if e.variants.len() > 1 {
                let d1 = variant_disc_expr("self", e, attrs);
                let d2 = variant_disc_expr("other", e, attrs);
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
        DeriveDecl::Union(_) => block_of(Vec::new(), Some(chain_cmp_pairs(Vec::new(), is_partial))),
    }
}

fn build_hash_body(decl: &DeriveDecl) -> Block {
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
    match decl {
        DeriveDecl::Struct(s) => {
            let stmts = match &s.kind {
                StructKind::Unit => Vec::new(),
                StructKind::Tuple(tfs) => (0..tfs.len())
                    .map(|i| hash_field(ref_expr(index_field("self", i))))
                    .collect(),
                StructKind::Named(nfs) => nfs
                    .iter()
                    .map(|f| hash_field(ref_expr(named_field("self", &f.name))))
                    .collect(),
            };
            block_of(stmts, None)
        }
        DeriveDecl::Enum(e) => {
            let mut arms = Vec::with_capacity(e.variants.len());
            for (idx, v) in e.variants.iter().enumerate() {
                let (pat, binds) = variant_pat(v, "h");
                let mut stmts = Vec::with_capacity(binds.len() + 1);
                if e.variants.len() > 1 {
                    stmts.push(Stmt {
                        kind: StmtKind::Expr {
                            expr: call_expr(
                                path_expr(&["core", "hash", "Hasher", "write_usize"]),
                                vec![
                                    path_expr(&["$state"]),
                                    Expr {
                                        kind: ExprKind::IntLit {
                                            value: IntLitVal::new(idx as u128),
                                            suffix: Some(crate::rust::token::IntSuffix::Usize),
                                        },
                                        span: D,
                                    },
                                ],
                            ),
                            has_semi: true,
                        },
                        span: D,
                    });
                }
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
        DeriveDecl::Union(_) => block_of(Vec::new(), None),
    }
}

/// `&mut` of a type of the core library.
fn mut_ref_param(name: &str, ty: &[&str]) -> FnParam {
    FnParam::Typed {
        pat: ident_pat(name),
        ty: TypeExpr {
            kind: TypeExprKind::Ref {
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
    /// Records the traits to derive for the type that `item` declares, which is `target` unless
    /// it has generics.
    pub(crate) fn queue_derives(&mut self, mod_id: usize, item: &Item, target: Option<TypeId>) {
        let mut traits = DERIVABLE.iter();
        if !traits.any(|(_, name, _)| has_derive(&item.attrs, name)) {
            return;
        }
        let decl = match &item.kind {
            ItemKind::Struct(d) => DeriveDecl::Struct(d.as_ref().clone()),
            ItemKind::Enum(d) => DeriveDecl::Enum(d.as_ref().clone()),
            ItemKind::Union(d) => DeriveDecl::Union(d.as_ref().clone()),
            _ => return,
        };
        self.pending_derives.push(PendingDerive {
            mod_id,
            attrs: item.attrs.clone(),
            decl,
            resolved_target: target,
        });
    }

    pub(crate) fn synthesize_all_derived_impls(&mut self) {
        for pd in core::mem::take(&mut self.pending_derives) {
            let header = Header::new(&pd.decl);
            for (module, name, method) in DERIVABLE {
                if has_derive(&pd.attrs, name) {
                    self.derive_impl(&pd, &header, (module, name), method);
                }
            }
        }
    }

    /// Adds the impl of the trait `name` that `pd` derives. The bounds of its parameters are the
    /// declared ones and the trait itself.
    fn derive_impl(
        &mut self,
        pd: &PendingDerive,
        header: &Header,
        (module, name): (&str, &str),
        method: Option<&str>,
    ) {
        let Some(trait_id) = self.core_trait_id(module, name) else {
            return;
        };
        let decl = &pd.decl;
        let mut reject = |message: String| {
            let error = RustError::new(Phase::Sema, decl.span(), message);
            self.errors.push(error);
        };
        let is_union = matches!(decl, DeriveDecl::Union(_));
        // A `Copy` type without type parameters is cloned by copying it.
        let by_copy = is_union || has_derive(&pd.attrs, "Copy") && !header.has_type_params();
        let this = || {
            let expr = Box::new(path_expr(&["self"]));
            let op = UnaryOp::Deref;
            let kind = ExprKind::Unary { op, expr };
            Expr { kind, span: D }
        };
        let value = |e: Expr| block_of(Vec::new(), Some(e));
        let body = match name {
            _ if method.is_none() => None,
            "Clone" if by_copy => Some(value(this())),
            _ if is_union => {
                return reject(format!("`{name}` cannot be derived for unions"));
            }
            "Default" => match build_default_body(decl) {
                Some(body) => Some(body),
                None => return reject(String::from("no variant is the `#[default]`")),
            },
            _ if decl.is_empty() => {
                let scrutinee = Box::new(this());
                let arms = Vec::new();
                let kind = ExprKind::Match { scrutinee, arms };
                Some(value(Expr { kind, span: D }))
            }
            "Clone" => Some(build_clone_body(decl)),
            "Debug" => Some(build_debug_body(decl)),
            "PartialEq" => Some(build_partial_eq_body(decl)),
            "PartialOrd" => Some(build_ord_body(decl, &pd.attrs, true)),
            "Ord" => Some(build_ord_body(decl, &pd.attrs, false)),
            _ => Some(build_hash_body(decl)),
        };
        let path = |module: &str, name: &str| -> Vec<String> {
            let segs = ["", "core", module, name];
            segs.iter().map(|&s| String::from(s)).collect()
        };
        let own = path(module, name);
        let header = match name {
            // The default variant of an enum has no fields.
            "Default" if matches!(decl, DeriveDecl::Enum(_)) => header.bounded(&[]),
            "Clone" if is_union => header.bounded(&[own.clone(), path("marker", "Copy")]),
            _ => header.bounded(core::slice::from_ref(&own)),
        };
        let items = method.zip(body).map(|(method, body)| {
            let (params, ret) = signature(method);
            let mut generics = Vec::new();
            if method == "hash" {
                generics.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name: String::from("$H"),
                    bounds: vec![trait_bound(path("hash", "Hasher"))],
                    trait_bounds: vec![path("hash", "Hasher")],
                    trait_bound_args: Vec::new(),
                    assoc_bounds: Vec::new(),
                    fn_bound: None,
                    default: None,
                    span: D,
                })));
            }
            let decl = FnDecl {
                name: String::from(method),
                generics,
                where_clause: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: has_derive_const(&pd.attrs, name),
                abi: None,
                params: params.into(),
                is_variadic: false,
                ret,
                body: Some(alloc::rc::Rc::new(body)),
                span: D,
                unstable: None,
            };
            let inline = Attr {
                path: vec![String::from("inline")],
                args: AttrArgs::Empty,
                span: D,
            };
            Item {
                blocks: ThinVec::new(),
                attrs: if name == "Clone" && by_copy {
                    vec![inline]
                } else {
                    Vec::new()
                },
                vis: Vis::Private,
                is_default: false,
                kind: ItemKind::Fn(Box::new(decl)),
                span: D,
            }
        });
        self.trait_impls.push(TraitImplTemplate {
            mod_id: pd.mod_id,
            trait_id: Some(trait_id),
            resolved_target: pd.resolved_target,
            block: alloc::rc::Rc::new(ImplBlock {
                is_negative: false,
                is_default: false,
                generics: header.generics,
                where_clause: header.where_clause,
                where_assoc_bounds: header.where_bounds.assocs,
                where_trait_bounds: header.where_bounds.traits,
                trait_path: Some((own, Vec::new())),
                trait_span: Span::DUMMY,
                target: header.target,
                items: items.into_iter().collect(),
                span: D,
            }),
            is_derived: true,
        });
    }
}
