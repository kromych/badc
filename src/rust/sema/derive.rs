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
use crate::rust::FileId;
use crate::rust::ast::*;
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
    pub file: FileId,
    pub attrs: Vec<Attr>,
    pub decl: DeriveDecl,
    pub resolved_target: Option<TypeId>,
}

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

fn strip_impl_generics(generics: &[GenericParam]) -> (Vec<GenericParam>, Vec<GenericArg>) {
    let mut impl_gens = Vec::with_capacity(generics.len());
    let mut target_args = Vec::with_capacity(generics.len());
    for g in generics {
        match g {
            GenericParam::Type(__tp) => {
                let TypeGenericParam { name, span, .. } = __tp.as_ref();
                impl_gens.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name: name.clone(),
                    trait_bounds: Vec::new(),
                    trait_bound_args: Vec::new(),
                    assoc_bounds: Vec::new(),
                    fn_bound: None,
                    default: None,
                    span: *span,
                })));
                target_args.push(GenericArg::Type(TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: vec![name.clone()],
                        args: ThinVec::new(),
                    },
                    span: D,
                }));
            }
            GenericParam::Const(__cp) => {
                let ConstGenericParam { name, ty, span, .. } = __cp.as_ref();
                impl_gens.push(GenericParam::Const(Box::new(ConstGenericParam {
                    name: name.clone(),
                    ty: ty.clone(),
                    default: None,
                    span: *span,
                })));
                target_args.push(GenericArg::Const(Expr {
                    kind: ExprKind::Path {
                        segs: vec![name.clone()],
                        args: PathArgs::EMPTY,
                    },
                    span: D,
                }));
            }
        }
    }
    (impl_gens, target_args)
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
                kind: PatKind::Path(vec![String::from("Self"), v.name.clone()]),
                span: D,
            },
            Vec::new(),
        ),
        StructKind::Tuple(tfs) => {
            let mut elems = Vec::with_capacity(tfs.len());
            let mut binds = Vec::with_capacity(tfs.len());
            for i in 0..tfs.len() {
                let b = format!("__{prefix}{i}");
                elems.push(ident_pat(&b));
                binds.push((format!("{i}"), b));
            }
            (
                Pat {
                    kind: PatKind::TupleStruct(Box::new(TupleStructPat {
                        path: vec![String::from("Self"), v.name.clone()],
                        elems,
                        rest_pos: None,
                    })),
                    span: D,
                },
                binds,
            )
        }
        StructKind::Named(nfs) => {
            let mut pfields = Vec::with_capacity(nfs.len());
            let mut binds = Vec::with_capacity(nfs.len());
            for (i, f) in nfs.iter().enumerate() {
                let b = format!("__{prefix}{i}");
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
            kind: PatKind::Path(vec![String::from("Self"), v.name.clone()]),
            span: D,
        },
        StructKind::Tuple(_) => Pat {
            kind: PatKind::TupleStruct(Box::new(TupleStructPat {
                path: vec![String::from("Self"), v.name.clone()],
                elems: Vec::new(),
                rest_pos: Some(0),
            })),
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
                        chain = method_expr(chain, "field", vec![ref_expr(index_field("self", i))]);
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
                    for f in nfs {
                        chain = method_expr(
                            chain,
                            "field",
                            vec![
                                Expr {
                                    kind: ExprKind::StrLit(f.name.clone()),
                                    span: D,
                                },
                                ref_expr(named_field("self", &f.name)),
                            ],
                        );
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
            if e.variants.is_empty() {
                return block_of(
                    Vec::new(),
                    Some(Expr {
                        kind: ExprKind::Match {
                            scrutinee: Box::new(path_expr(&["self"])),
                            arms: Vec::new(),
                        },
                        span: D,
                    }),
                );
            }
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
            kind: PatKind::TupleStruct(Box::new(TupleStructPat {
                path: vec![
                    String::new(),
                    String::from("core"),
                    String::from("option"),
                    String::from("Option"),
                    String::from("Some"),
                ],
                elems: vec![Pat {
                    kind: PatKind::Path(vec![
                        String::new(),
                        String::from("core"),
                        String::from("cmp"),
                        String::from("Ordering"),
                        String::from("Equal"),
                    ]),
                    span: D,
                }],
                rest_pos: None,
            })),
            span: D,
        }
    } else {
        Pat {
            kind: PatKind::Path(vec![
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
                        pat: ident_pat("__ord"),
                        guard: None,
                        body: path_expr(&["__ord"]),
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

fn variant_disc_expr(scrutinee: &str, e: &EnumDecl, attrs: &[Attr]) -> Expr {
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
            if e.variants.is_empty() {
                return block_of(
                    Vec::new(),
                    Some(Expr {
                        kind: ExprKind::Match {
                            scrutinee: Box::new(path_expr(&["self"])),
                            arms: Vec::new(),
                        },
                        span: D,
                    }),
                );
            }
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
                vec![e, path_expr(&["__state"])],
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
                                    path_expr(&["__state"]),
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

impl Sema {
    pub(crate) fn synthesize_all_derived_impls(&mut self) {
        let pending = core::mem::take(&mut self.pending_derives);
        for pd in pending {
            self.synthesize_derives_for(
                pd.mod_id,
                pd.file,
                &pd.attrs,
                &pd.decl,
                pd.resolved_target,
            );
        }
    }

    pub(crate) fn synthesize_derives_for(
        &mut self,
        mod_id: usize,
        file: FileId,
        attrs: &[Attr],
        decl: &DeriveDecl,
        resolved_target: Option<TypeId>,
    ) {
        let Some(core_mod) = self.core_mod_id else {
            return;
        };
        let (type_name, raw_generics) = match decl {
            DeriveDecl::Struct(s) => (s.name.clone(), &s.generics[..]),
            DeriveDecl::Enum(e) => (e.name.clone(), &e.generics[..]),
            DeriveDecl::Union(u) => (u.name.clone(), &u.generics[..]),
        };
        let (impl_gens, target_args) = strip_impl_generics(raw_generics);
        let target_ty_expr = TypeExpr {
            kind: TypeExprKind::Path {
                segs: vec![type_name],
                args: target_args.into(),
            },
            span: D,
        };

        let push_impl = |this: &mut Sema, trait_path: &[&str], items: Vec<Item>| {
            let tpath_vec: Vec<String> = trait_path.iter().map(|&s| String::from(s)).collect();
            let Some(tid) = this.resolve_trait_path(&tpath_vec, core_mod) else {
                return;
            };
            if let Some(rt) = resolved_target {
                let already = match trait_path.last().copied() {
                    Some("PartialEq") => this
                        .find_trait_impl_method_with_trait_args(rt, "eq", Some(tid), &[rt])
                        .is_some(),
                    Some("PartialOrd") => this
                        .find_trait_impl_method_with_trait_args(rt, "partial_cmp", Some(tid), &[rt])
                        .is_some(),
                    _ => this.type_implements_trait(rt, tid),
                };
                if already {
                    return;
                }
            }
            let mut stored_tpath = Vec::with_capacity(tpath_vec.len() + 1);
            if trait_path.first() == Some(&"core") {
                stored_tpath.push(String::new());
            }
            stored_tpath.extend(tpath_vec);
            this.trait_impls.push(TraitImplTemplate {
                mod_id,
                file,
                trait_id: Some(tid),
                resolved_target,
                block: alloc::rc::Rc::new(ImplBlock {
                    is_negative: false,
                    is_default: false,
                    generics: impl_gens.clone(),
                    where_assoc_bounds: Vec::new(),
                    where_trait_bounds: Vec::new(),
                    trait_path: Some((stored_tpath, Vec::new())),
                    target: target_ty_expr.clone(),
                    items,
                    span: D,
                }),
            });
        };

        if matches!(decl, DeriveDecl::Union(_)) {
            if has_derive(attrs, "Clone") {
                let clone_fn = FnDecl {
                    name: String::from("clone"),
                    generics: Vec::new(),
                    where_assoc_bounds: Vec::new(),
                    where_trait_bounds: Vec::new(),
                    is_unsafe: false,
                    is_const: false,
                    abi: None,
                    params: vec![self_ref_param()],
                    is_variadic: false,
                    ret: Some(path_ty(&["Self"])),
                    body: Some(alloc::rc::Rc::new(build_clone_body(decl))),
                    span: D,
                };
                let before = self.trait_impls.len();
                push_impl(
                    self,
                    &["core", "clone", "Clone"],
                    vec![Item {
                        blocks: ThinVec::new(),
                        attrs: vec![Attr {
                            path: vec![String::from("inline")],
                            args: AttrArgs::Empty,
                            span: D,
                        }],
                        vis: Vis::Private,
                        is_default: false,
                        kind: ItemKind::Fn(Box::new(clone_fn)),
                        span: D,
                    }],
                );
                if self.trait_impls.len() > before {
                    self.derived_clone_impls.insert(before);
                }
            }
            return;
        }

        if has_derive(attrs, "Debug") {
            let fmt_fn = FnDecl {
                name: String::from("fmt"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: false,
                abi: None,
                params: vec![
                    self_ref_param(),
                    FnParam::Typed {
                        pat: ident_pat("f"),
                        ty: TypeExpr {
                            kind: TypeExprKind::Ref {
                                mutable: true,
                                inner: Box::new(path_ty(&["core", "fmt", "Formatter"])),
                            },
                            span: D,
                        },
                        span: D,
                    },
                ],
                is_variadic: false,
                ret: Some(path_ty(&["core", "fmt", "Result"])),
                body: Some(alloc::rc::Rc::new(build_debug_body(decl))),
                span: D,
            };
            push_impl(
                self,
                &["core", "fmt", "Debug"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: Vec::new(),
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(fmt_fn)),
                    span: D,
                }],
            );
        }

        if has_derive(attrs, "Clone") {
            let is_copy_non_generic = has_derive(attrs, "Copy") && impl_gens.is_empty();
            let clone_body = if is_copy_non_generic {
                block_of(
                    Vec::new(),
                    Some(Expr {
                        kind: ExprKind::Unary {
                            op: UnaryOp::Deref,
                            expr: Box::new(path_expr(&["self"])),
                        },
                        span: D,
                    }),
                )
            } else {
                build_clone_body(decl)
            };
            let clone_attrs = if is_copy_non_generic {
                vec![Attr {
                    path: vec![String::from("inline")],
                    args: AttrArgs::Empty,
                    span: D,
                }]
            } else {
                Vec::new()
            };
            let clone_fn = FnDecl {
                name: String::from("clone"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: has_derive_const(attrs, "Clone"),
                abi: None,
                params: vec![self_ref_param()],
                is_variadic: false,
                ret: Some(path_ty(&["Self"])),
                body: Some(alloc::rc::Rc::new(clone_body)),
                span: D,
            };
            let before = self.trait_impls.len();
            push_impl(
                self,
                &["core", "clone", "Clone"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: clone_attrs,
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(clone_fn)),
                    span: D,
                }],
            );
            if self.trait_impls.len() > before {
                self.derived_clone_impls.insert(before);
            }
        }

        if has_derive(attrs, "Default")
            && let Some(body) = build_default_body(decl)
        {
            let def_fn = FnDecl {
                name: String::from("default"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: has_derive_const(attrs, "Default"),
                abi: None,
                params: Vec::new(),
                is_variadic: false,
                ret: Some(path_ty(&["Self"])),
                body: Some(alloc::rc::Rc::new(body)),
                span: D,
            };
            push_impl(
                self,
                &["core", "default", "Default"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: Vec::new(),
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(def_fn)),
                    span: D,
                }],
            );
        }

        if has_derive(attrs, "PartialEq") {
            let eq_fn = FnDecl {
                name: String::from("eq"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: has_derive_const(attrs, "PartialEq"),
                abi: None,
                params: vec![self_ref_param(), other_ref_param()],
                is_variadic: false,
                ret: Some(path_ty(&["bool"])),
                body: Some(alloc::rc::Rc::new(build_partial_eq_body(decl))),
                span: D,
            };
            push_impl(
                self,
                &["core", "cmp", "PartialEq"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: Vec::new(),
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(eq_fn)),
                    span: D,
                }],
            );
        }

        if has_derive(attrs, "Eq") {
            push_impl(self, &["core", "cmp", "Eq"], Vec::new());
        }

        if has_derive(attrs, "PartialOrd") {
            let pcmp_fn = FnDecl {
                name: String::from("partial_cmp"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: has_derive_const(attrs, "PartialOrd"),
                abi: None,
                params: vec![self_ref_param(), other_ref_param()],
                is_variadic: false,
                ret: Some(TypeExpr {
                    kind: TypeExprKind::Path {
                        segs: vec![
                            String::new(),
                            String::from("core"),
                            String::from("option"),
                            String::from("Option"),
                        ],
                        args: vec![GenericArg::Type(path_ty(&["core", "cmp", "Ordering"]))].into(),
                    },
                    span: D,
                }),
                body: Some(alloc::rc::Rc::new(build_ord_body(decl, attrs, true))),
                span: D,
            };
            push_impl(
                self,
                &["core", "cmp", "PartialOrd"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: Vec::new(),
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(pcmp_fn)),
                    span: D,
                }],
            );
        }

        if has_derive(attrs, "Ord") {
            let cmp_fn = FnDecl {
                name: String::from("cmp"),
                generics: Vec::new(),
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: has_derive_const(attrs, "Ord"),
                abi: None,
                params: vec![self_ref_param(), other_ref_param()],
                is_variadic: false,
                ret: Some(path_ty(&["core", "cmp", "Ordering"])),
                body: Some(alloc::rc::Rc::new(build_ord_body(decl, attrs, false))),
                span: D,
            };
            push_impl(
                self,
                &["core", "cmp", "Ord"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: Vec::new(),
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(cmp_fn)),
                    span: D,
                }],
            );
        }

        if has_derive(attrs, "Hash") {
            let hash_fn = FnDecl {
                name: String::from("hash"),
                generics: vec![GenericParam::Type(Box::new(TypeGenericParam {
                    name: String::from("__H"),
                    trait_bounds: vec![vec![
                        String::new(),
                        String::from("core"),
                        String::from("hash"),
                        String::from("Hasher"),
                    ]],
                    trait_bound_args: Vec::new(),
                    assoc_bounds: Vec::new(),
                    fn_bound: None,
                    default: None,
                    span: D,
                }))],
                where_assoc_bounds: Vec::new(),
                where_trait_bounds: Vec::new(),
                is_unsafe: false,
                is_const: false,
                abi: None,
                params: vec![
                    self_ref_param(),
                    FnParam::Typed {
                        pat: ident_pat("__state"),
                        ty: TypeExpr {
                            kind: TypeExprKind::Ref {
                                mutable: true,
                                inner: Box::new(path_ty(&["__H"])),
                            },
                            span: D,
                        },
                        span: D,
                    },
                ],
                is_variadic: false,
                ret: None,
                body: Some(alloc::rc::Rc::new(build_hash_body(decl))),
                span: D,
            };
            push_impl(
                self,
                &["core", "hash", "Hash"],
                vec![Item {
                    blocks: ThinVec::new(),
                    attrs: Vec::new(),
                    vis: Vis::Private,
                    is_default: false,
                    kind: ItemKind::Fn(Box::new(hash_fn)),
                    span: D,
                }],
            );
        }
    }
}
