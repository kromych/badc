//! The macros of the standard library that the old checker gets as syntax trees. The library
//! defines them by rules for the new one.
//! TODO: remove with the old checker.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{IntSuffix, Kw, Token, TokenKind};

impl Parser<'_> {
    pub(super) fn eval_tree_macro(
        &self,
        name: &str,
        arg_tokens: Vec<Token>,
        span: Span,
    ) -> Result<Option<Expr>, RustError> {
        match name {
            "try" => {
                let mut sub = self.sub_parser(arg_tokens);
                let inner = sub.parse_expr()?;
                let _ = sub.eat(&TokenKind::Comma);
                Ok(Some(Expr {
                    kind: ExprKind::Try(Box::new(inner)),
                    span,
                }))
            }
            "ready" => {
                let mut sub = self.sub_parser(arg_tokens);
                let scrutinee = sub.parse_expr()?;
                let _ = sub.eat(&TokenKind::Comma);
                let t_name = String::from("__ready_val");
                let ready_pat = Pat {
                    kind: PatKind::tuple_struct(
                        vec![
                            String::from("core"),
                            String::from("task"),
                            String::from("Poll"),
                            String::from("Ready"),
                        ],
                        vec![Pat {
                            kind: PatKind::Ident {
                                by_ref: false,
                                is_mut: false,
                                name: t_name.clone(),
                                subpat: None,
                            },
                            span,
                        }],
                        None,
                    ),
                    span,
                };
                let pending_pat = Pat {
                    kind: PatKind::path(vec![
                        String::from("core"),
                        String::from("task"),
                        String::from("Poll"),
                        String::from("Pending"),
                    ]),
                    span,
                };
                let pending_expr = Expr {
                    kind: ExprKind::Path {
                        segs: vec![
                            String::from("core"),
                            String::from("task"),
                            String::from("Poll"),
                            String::from("Pending"),
                        ],
                        args: PathArgs::EMPTY,
                    },
                    span,
                };
                Ok(Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(scrutinee),
                        arms: vec![
                            MatchArm {
                                pat: ready_pat,
                                guard: None,
                                body: Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![t_name],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                },
                                span,
                            },
                            MatchArm {
                                pat: pending_pat,
                                guard: None,
                                body: Expr {
                                    kind: ExprKind::Return {
                                        value: Some(Box::new(pending_expr)),
                                    },
                                    span,
                                },
                                span,
                            },
                        ],
                    },
                    span,
                }))
            }
            "assert_matches" | "debug_assert_matches" => {
                let is_debug = name == "debug_assert_matches";
                let mut sub = self.sub_parser(arg_tokens);
                let scrutinee = sub.parse_expr()?;
                sub.expect(&TokenKind::Comma)?;
                let pat = sub.parse_pat()?;
                let guard = if sub.eat_kw(Kw::If) {
                    Some(sub.parse_expr()?)
                } else {
                    None
                };
                let (fmt, args) = if sub.eat(&TokenKind::Comma) && !sub.at_eof() {
                    let (f, a) = parse_fmt_args(&mut sub)?;
                    (Some(f), a)
                } else {
                    (
                        Some(String::from("assertion `left matches right` failed")),
                        Vec::new(),
                    )
                };
                if is_debug && !self.env.cfg.debug_assertions {
                    return Ok(Some(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span,
                    }));
                }
                Ok(Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(scrutinee),
                        arms: vec![
                            MatchArm {
                                pat,
                                guard,
                                body: Expr {
                                    kind: ExprKind::Tuple(Vec::new()),
                                    span,
                                },
                                span,
                            },
                            MatchArm {
                                pat: Pat {
                                    kind: PatKind::Wildcard,
                                    span,
                                },
                                guard: None,
                                body: Expr {
                                    kind: ExprKind::Panic(Box::new(PanicExpr { fmt, args })),
                                    span,
                                },
                                span,
                            },
                        ],
                    },
                    span,
                }))
            }
            "matches" => {
                let mut sub = self.sub_parser(arg_tokens);
                let scrutinee = sub.parse_expr()?;
                sub.expect(&TokenKind::Comma)?;
                let pat = sub.parse_pat()?;
                let guard = if sub.eat_kw(Kw::If) {
                    Some(sub.parse_expr()?)
                } else {
                    None
                };
                let _ = sub.eat(&TokenKind::Comma);
                Ok(Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(scrutinee),
                        arms: vec![
                            MatchArm {
                                pat,
                                guard,
                                body: Expr {
                                    kind: ExprKind::BoolLit(true),
                                    span,
                                },
                                span,
                            },
                            MatchArm {
                                pat: Pat {
                                    kind: PatKind::Wildcard,
                                    span,
                                },
                                guard: None,
                                body: Expr {
                                    kind: ExprKind::BoolLit(false),
                                    span,
                                },
                                span,
                            },
                        ],
                    },
                    span,
                }))
            }
            "assert" | "debug_assert" => {
                let is_debug = name == "debug_assert";
                let mut sub = self.sub_parser(arg_tokens);
                let cond = sub.parse_expr()?;
                let (fmt, args) = if sub.eat(&TokenKind::Comma) && !sub.at_eof() {
                    let (f, a) = parse_fmt_args(&mut sub)?;
                    (Some(f), a)
                } else {
                    (Some(String::from("assertion failed")), Vec::new())
                };
                if is_debug && !self.env.cfg.debug_assertions {
                    return Ok(Some(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span,
                    }));
                }
                Ok(Some(Expr {
                    kind: ExprKind::If {
                        cond: Box::new(Expr {
                            kind: ExprKind::Unary {
                                op: UnaryOp::Not,
                                expr: Box::new(cond),
                            },
                            span,
                        }),
                        then_blk: Box::new(Block {
                            items: None,
                            stmts: vec![Stmt {
                                kind: StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::Panic(Box::new(PanicExpr { fmt, args })),
                                        span,
                                    },
                                    has_semi: true,
                                },
                                span,
                            }],
                            tail: None,
                            span,
                        }),
                        else_expr: None,
                    },
                    span,
                }))
            }
            "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => {
                let is_debug = name.starts_with("debug_");
                let is_ne = name.ends_with("_ne");
                let mut sub = self.sub_parser(arg_tokens);
                let lhs = sub.parse_expr()?;
                sub.expect(&TokenKind::Comma)?;
                let rhs = sub.parse_expr()?;
                let msg = if sub.eat(&TokenKind::Comma) && !sub.at_eof() {
                    let (f, _) = parse_fmt_args(&mut sub)?;
                    Some(f)
                } else {
                    None
                };
                if is_debug && !self.env.cfg.debug_assertions {
                    return Ok(Some(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span,
                    }));
                }
                Ok(Some(Expr {
                    kind: ExprKind::AssertEq(Box::new(AssertEqExpr {
                        is_ne,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                        msg,
                    })),
                    span,
                }))
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => {
                let mut sub = self.sub_parser(arg_tokens);
                let (fmt, args) = if !sub.at_eof() {
                    let (f, a) = parse_fmt_args(&mut sub)?;
                    (Some(f), a)
                } else {
                    let default_msg = match name {
                        "unreachable" => "entered unreachable code",
                        "todo" => "not yet implemented",
                        "unimplemented" => "not implemented",
                        _ => "explicit panic",
                    };
                    (Some(String::from(default_msg)), Vec::new())
                };
                Ok(Some(Expr {
                    kind: ExprKind::Panic(Box::new(PanicExpr { fmt, args })),
                    span,
                }))
            }
            "println" | "print" | "eprintln" | "eprint" => {
                let stderr = name.starts_with('e');
                let newline = name.ends_with("ln");
                let mut sub = self.sub_parser(arg_tokens);
                let (fmt, args) = if sub.at_eof() {
                    (String::new(), Vec::new())
                } else {
                    parse_fmt_args(&mut sub)?
                };
                Ok(Some(Expr {
                    kind: ExprKind::FormatPrint(Box::new(FormatPrintExpr {
                        stderr,
                        newline,
                        fmt,
                        args,
                    })),
                    span,
                }))
            }
            "pin" => {
                let mut sub = self.sub_parser(arg_tokens);
                let val_expr = sub.parse_expr()?;
                let _ = sub.eat(&TokenKind::Comma);
                let val_span = val_expr.span;
                // Wrap `$value` in `{ $value }` and build `::core::pin::Pin { pointer: &mut { $value } }`
                // so `let p = pin!(x);` extends the temporary lifetime to the enclosing block.
                let val_blk = Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(Block {
                            items: None,
                            stmts: Vec::new(),
                            tail: Some(Box::new(val_expr)),
                            span: val_span,
                        }),
                    },
                    span: val_span,
                };
                let mut_ref = Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        expr: Box::new(val_blk),
                    },
                    span: val_span,
                };
                Ok(Some(Expr {
                    kind: ExprKind::StructLit(Box::new(StructLitExpr {
                        path: vec![
                            String::new(),
                            String::from("core"),
                            String::from("pin"),
                            String::from("Pin"),
                        ],
                        ty_args: Vec::new(),
                        fields: vec![(String::from("pointer"), mut_ref)],
                        base: None,
                        has_rest: false,
                    })),
                    span,
                }))
            }
            "format_args" => {
                let mut sub = self.sub_parser(arg_tokens);
                let (fmt, args) = if sub.at_eof() {
                    (String::new(), Vec::new())
                } else {
                    parse_fmt_args(&mut sub)?
                };
                let buf_ident = String::from("__fmt_args_buf");
                let init_buf = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Path {
                                segs: vec![
                                    String::new(),
                                    String::from("core"),
                                    String::from("string"),
                                    String::from("String"),
                                    String::from("new"),
                                ],
                                args: PathArgs::EMPTY,
                            },
                            span,
                        }),
                        args: Vec::new(),
                    },
                    span,
                };
                let static_lit = if args.is_empty() && !fmt.contains('{') && !fmt.contains('}') {
                    Some(fmt.clone())
                } else {
                    None
                };
                let write_expr = Expr {
                    kind: ExprKind::FormatWrite(Box::new(FormatWriteExpr {
                        is_method: false,
                        target: Box::new(Expr {
                            kind: ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr: Box::new(Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![buf_ident.clone()],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                }),
                            },
                            span,
                        }),
                        newline: false,
                        fmt,
                        args,
                    })),
                    span,
                };
                let lit_expr = match static_lit {
                    Some(s) => Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![
                                        String::new(),
                                        String::from("core"),
                                        String::from("option"),
                                        String::from("Option"),
                                        String::from("Some"),
                                    ],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            }),
                            args: vec![Expr {
                                kind: ExprKind::StrLit(s),
                                span,
                            }],
                        },
                        span,
                    },
                    None => Expr {
                        kind: ExprKind::Path {
                            segs: vec![
                                String::new(),
                                String::from("core"),
                                String::from("option"),
                                String::from("Option"),
                                String::from("None"),
                            ],
                            args: PathArgs::EMPTY,
                        },
                        span,
                    },
                };
                let args_lit = Expr {
                    kind: ExprKind::StructLit(Box::new(StructLitExpr {
                        path: vec![
                            String::new(),
                            String::from("core"),
                            String::from("fmt"),
                            String::from("Arguments"),
                        ],
                        ty_args: Vec::new(),
                        fields: vec![
                            (
                                String::from("fmt"),
                                Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![buf_ident.clone()],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                },
                            ),
                            (String::from("__lit"), lit_expr),
                            (
                                String::from("_marker"),
                                Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![
                                            String::new(),
                                            String::from("core"),
                                            String::from("marker"),
                                            String::from("PhantomData"),
                                        ],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                },
                            ),
                        ],
                        base: None,
                        has_rest: false,
                    })),
                    span,
                };
                Ok(Some(Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(Block {
                            items: None,
                            stmts: vec![
                                Stmt {
                                    kind: StmtKind::Let(Box::new(LetStmt {
                                        pat: Pat {
                                            kind: PatKind::Ident {
                                                is_mut: true,
                                                by_ref: false,
                                                name: buf_ident,
                                                subpat: None,
                                            },
                                            span,
                                        },
                                        ty: None,
                                        init: Some(init_buf),
                                        else_blk: None,
                                        is_super: false,
                                    })),
                                    span,
                                },
                                Stmt {
                                    kind: StmtKind::Expr {
                                        expr: write_expr,
                                        has_semi: true,
                                    },
                                    span,
                                },
                            ],
                            tail: Some(Box::new(args_lit)),
                            span,
                        }),
                    },
                    span,
                }))
            }
            "write" | "writeln" => {
                let newline = name == "writeln";
                let mut sub = self.sub_parser(arg_tokens);
                let target = sub.parse_expr()?;
                let (fmt, args) = if sub.eat(&TokenKind::Comma) && !sub.at_eof() {
                    parse_fmt_args(&mut sub)?
                } else {
                    (String::new(), Vec::new())
                };
                Ok(Some(Expr {
                    kind: ExprKind::FormatWrite(Box::new(FormatWriteExpr {
                        is_method: true,
                        target: Box::new(target),
                        newline,
                        fmt,
                        args,
                    })),
                    span,
                }))
            }
            "format" => {
                let mut sub = self.sub_parser(arg_tokens);
                let (fmt, args) = if sub.at_eof() {
                    (String::new(), Vec::new())
                } else {
                    parse_fmt_args(&mut sub)?
                };
                let buf_ident = String::from("__fmt_string_buf");
                let init_buf = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Path {
                                segs: vec![
                                    String::new(),
                                    String::from("core"),
                                    String::from("string"),
                                    String::from("String"),
                                    String::from("new"),
                                ],
                                args: PathArgs::EMPTY,
                            },
                            span,
                        }),
                        args: Vec::new(),
                    },
                    span,
                };
                let write_expr = Expr {
                    kind: ExprKind::FormatWrite(Box::new(FormatWriteExpr {
                        is_method: false,
                        target: Box::new(Expr {
                            kind: ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr: Box::new(Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![buf_ident.clone()],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                }),
                            },
                            span,
                        }),
                        newline: false,
                        fmt,
                        args,
                    })),
                    span,
                };
                Ok(Some(Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(Block {
                            items: None,
                            stmts: vec![
                                Stmt {
                                    kind: StmtKind::Let(Box::new(LetStmt {
                                        pat: Pat {
                                            kind: PatKind::Ident {
                                                name: buf_ident.clone(),
                                                is_mut: true,
                                                by_ref: false,
                                                subpat: None,
                                            },
                                            span,
                                        },
                                        ty: None,
                                        init: Some(init_buf),
                                        else_blk: None,
                                        is_super: false,
                                    })),
                                    span,
                                },
                                Stmt {
                                    kind: StmtKind::Let(Box::new(LetStmt {
                                        pat: Pat {
                                            kind: PatKind::Wildcard,
                                            span,
                                        },
                                        ty: None,
                                        init: Some(write_expr),
                                        else_blk: None,
                                        is_super: false,
                                    })),
                                    span,
                                },
                            ],
                            tail: Some(Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![buf_ident],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            })),
                            span,
                        }),
                    },
                    span,
                }))
            }
            "vec" => {
                let mut sub = self.sub_parser(arg_tokens);
                if sub.at_eof() {
                    return Ok(Some(Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![
                                        String::new(),
                                        String::from("core"),
                                        String::from("vec"),
                                        String::from("Vec"),
                                        String::from("new"),
                                    ],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            }),
                            args: Vec::new(),
                        },
                        span,
                    }));
                }
                let first_opt = sub.parse_elem_expr()?;
                if sub.eat(&TokenKind::Semi) {
                    let first = first_opt.unwrap_or(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span,
                    });
                    let count = sub.parse_expr()?;
                    let _ = sub.eat(&TokenKind::Comma);
                    let n_id = String::from("__vec_n");
                    let v_id = String::from("__vec_buf");
                    let val_id = String::from("__vec_val");
                    let i_id = String::from("__vec_i");
                    let path_var = |s: &str| Expr {
                        kind: ExprKind::Path {
                            segs: vec![String::from(s)],
                            args: PathArgs::EMPTY,
                        },
                        span,
                    };
                    let usize_ty = TypeExpr {
                        kind: TypeExprKind::Path {
                            segs: vec![String::from("usize")],
                            args: ThinVec::new(),
                        },
                        span,
                    };
                    let mk_vec = Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![
                                        String::new(),
                                        String::from("core"),
                                        String::from("vec"),
                                        String::from("Vec"),
                                        String::from("with_capacity"),
                                    ],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            }),
                            args: vec![path_var(&n_id)],
                        },
                        span,
                    };
                    let loop_blk = Block {
                        items: None,
                        stmts: vec![
                            Stmt {
                                kind: StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                                            receiver: Box::new(path_var(&v_id)),
                                            method: String::from("push"),
                                            span,
                                            ty_args: Vec::new(),
                                            args: vec![Expr {
                                                kind: ExprKind::MethodCall(Box::new(
                                                    MethodCallExpr {
                                                        receiver: Box::new(path_var(&val_id)),
                                                        method: String::from("clone"),
                                                        span,
                                                        ty_args: Vec::new(),
                                                        args: Vec::new(),
                                                    },
                                                )),
                                                span,
                                            }],
                                        })),
                                        span,
                                    },
                                    has_semi: true,
                                },
                                span,
                            },
                            Stmt {
                                kind: StmtKind::Expr {
                                    expr: Expr {
                                        kind: ExprKind::CompoundAssign {
                                            op: BinOpKind::Add,
                                            lhs: Box::new(path_var(&i_id)),
                                            rhs: Box::new(Expr {
                                                kind: ExprKind::IntLit {
                                                    value: IntLitVal::new(1),
                                                    suffix: Some(IntSuffix::Usize),
                                                },
                                                span,
                                            }),
                                        },
                                        span,
                                    },
                                    has_semi: true,
                                },
                                span,
                            },
                        ],
                        tail: None,
                        span,
                    };
                    let fill_if = Expr {
                        kind: ExprKind::If {
                            cond: Box::new(Expr {
                                kind: ExprKind::Binary {
                                    op: BinOpKind::Gt,
                                    lhs: Box::new(path_var(&n_id)),
                                    rhs: Box::new(Expr {
                                        kind: ExprKind::IntLit {
                                            value: IntLitVal::new(0),
                                            suffix: Some(IntSuffix::Usize),
                                        },
                                        span,
                                    }),
                                },
                                span,
                            }),
                            then_blk: Box::new(Block {
                                items: None,
                                stmts: vec![
                                    Stmt {
                                        kind: StmtKind::Let(Box::new(LetStmt {
                                            pat: Pat {
                                                kind: PatKind::Ident {
                                                    name: val_id.clone(),
                                                    is_mut: false,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                span,
                                            },
                                            ty: None,
                                            init: Some(first),
                                            else_blk: None,
                                            is_super: false,
                                        })),
                                        span,
                                    },
                                    Stmt {
                                        kind: StmtKind::Let(Box::new(LetStmt {
                                            pat: Pat {
                                                kind: PatKind::Ident {
                                                    name: i_id.clone(),
                                                    is_mut: true,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                span,
                                            },
                                            ty: Some(usize_ty.clone()),
                                            init: Some(Expr {
                                                kind: ExprKind::IntLit {
                                                    value: IntLitVal::new(1),
                                                    suffix: Some(IntSuffix::Usize),
                                                },
                                                span,
                                            }),
                                            else_blk: None,
                                            is_super: false,
                                        })),
                                        span,
                                    },
                                    Stmt {
                                        kind: StmtKind::Expr {
                                            expr: Expr {
                                                kind: ExprKind::While(Box::new(WhileExpr {
                                                    label: None,
                                                    cond: Box::new(Expr {
                                                        kind: ExprKind::Binary {
                                                            op: BinOpKind::Lt,
                                                            lhs: Box::new(path_var(&i_id)),
                                                            rhs: Box::new(path_var(&n_id)),
                                                        },
                                                        span,
                                                    }),
                                                    body: loop_blk,
                                                })),
                                                span,
                                            },
                                            has_semi: true,
                                        },
                                        span,
                                    },
                                    Stmt {
                                        kind: StmtKind::Expr {
                                            expr: Expr {
                                                kind: ExprKind::MethodCall(Box::new(
                                                    MethodCallExpr {
                                                        receiver: Box::new(path_var(&v_id)),
                                                        method: String::from("push"),
                                                        span,
                                                        ty_args: Vec::new(),
                                                        args: vec![path_var(&val_id)],
                                                    },
                                                )),
                                                span,
                                            },
                                            has_semi: true,
                                        },
                                        span,
                                    },
                                ],
                                tail: None,
                                span,
                            }),
                            else_expr: None,
                        },
                        span,
                    };
                    return Ok(Some(Expr {
                        kind: ExprKind::Block {
                            label: None,
                            is_unsafe: false,
                            block: Box::new(Block {
                                items: None,
                                stmts: vec![
                                    Stmt {
                                        kind: StmtKind::Let(Box::new(LetStmt {
                                            pat: Pat {
                                                kind: PatKind::Ident {
                                                    name: n_id.clone(),
                                                    is_mut: false,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                span,
                                            },
                                            ty: Some(usize_ty),
                                            init: Some(count),
                                            else_blk: None,
                                            is_super: false,
                                        })),
                                        span,
                                    },
                                    Stmt {
                                        kind: StmtKind::Let(Box::new(LetStmt {
                                            pat: Pat {
                                                kind: PatKind::Ident {
                                                    name: v_id.clone(),
                                                    is_mut: true,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                span,
                                            },
                                            ty: None,
                                            init: Some(mk_vec),
                                            else_blk: None,
                                            is_super: false,
                                        })),
                                        span,
                                    },
                                    Stmt {
                                        kind: StmtKind::Expr {
                                            expr: fill_if,
                                            has_semi: true,
                                        },
                                        span,
                                    },
                                ],
                                tail: Some(Box::new(path_var(&v_id))),
                                span,
                            }),
                        },
                        span,
                    }));
                }
                let mut elems = Vec::new();
                if let Some(first) = first_opt {
                    elems.push(first);
                }
                while sub.eat(&TokenKind::Comma) && !sub.at_eof() {
                    if let Some(el) = sub.parse_elem_expr()? {
                        elems.push(el);
                    }
                }
                if elems.is_empty() {
                    return Ok(Some(Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![
                                        String::new(),
                                        String::from("core"),
                                        String::from("vec"),
                                        String::from("Vec"),
                                        String::from("new"),
                                    ],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            }),
                            args: Vec::new(),
                        },
                        span,
                    }));
                }
                let v_id = String::from("__vec_lit");
                let mut stmts = vec![Stmt {
                    kind: StmtKind::Let(Box::new(LetStmt {
                        pat: Pat {
                            kind: PatKind::Ident {
                                name: v_id.clone(),
                                is_mut: true,
                                by_ref: false,
                                subpat: None,
                            },
                            span,
                        },
                        ty: None,
                        init: Some(Expr {
                            kind: ExprKind::Call {
                                callee: Box::new(Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![
                                            String::new(),
                                            String::from("core"),
                                            String::from("vec"),
                                            String::from("Vec"),
                                            String::from("with_capacity"),
                                        ],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                }),
                                args: vec![Expr {
                                    kind: ExprKind::IntLit {
                                        value: IntLitVal::new(elems.len() as u128),
                                        suffix: Some(IntSuffix::Usize),
                                    },
                                    span,
                                }],
                            },
                            span,
                        }),
                        else_blk: None,
                        is_super: false,
                    })),
                    span,
                }];
                for e in elems {
                    let esp = e.span;
                    stmts.push(Stmt {
                        kind: StmtKind::Expr {
                            expr: Expr {
                                kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                                    receiver: Box::new(Expr {
                                        kind: ExprKind::Path {
                                            segs: vec![v_id.clone()],
                                            args: PathArgs::EMPTY,
                                        },
                                        span: esp,
                                    }),
                                    method: String::from("push"),
                                    span,
                                    ty_args: Vec::new(),
                                    args: vec![e],
                                })),
                                span: esp,
                            },
                            has_semi: true,
                        },
                        span: esp,
                    });
                }
                Ok(Some(Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(Block {
                            items: None,
                            stmts,
                            tail: Some(Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: vec![v_id],
                                    args: PathArgs::EMPTY,
                                },
                                span,
                            })),
                            span,
                        }),
                    },
                    span,
                }))
            }
            "dbg" => {
                let mut sub = self.sub_parser(arg_tokens);
                if sub.at_eof() {
                    return Ok(Some(Expr {
                        kind: ExprKind::FormatPrint(Box::new(FormatPrintExpr {
                            stderr: true,
                            newline: true,
                            fmt: String::from("[dbg]"),
                            args: Vec::new(),
                        })),
                        span,
                    }));
                }
                let mut items = Vec::new();
                while !sub.at_eof() {
                    let e = sub.parse_expr()?;
                    let tmp = format!("__dbg_val_{}", items.len());
                    items.push(Expr {
                        kind: ExprKind::Block {
                            label: None,
                            is_unsafe: false,
                            block: Box::new(Block {
                                items: None,
                                stmts: vec![
                                    Stmt {
                                        kind: StmtKind::Let(Box::new(LetStmt {
                                            pat: Pat {
                                                kind: PatKind::Ident {
                                                    name: tmp.clone(),
                                                    is_mut: false,
                                                    by_ref: false,
                                                    subpat: None,
                                                },
                                                span: e.span,
                                            },
                                            ty: None,
                                            init: Some(e),
                                            else_blk: None,
                                            is_super: false,
                                        })),
                                        span,
                                    },
                                    Stmt {
                                        kind: StmtKind::Expr {
                                            expr: Expr {
                                                kind: ExprKind::FormatPrint(Box::new(
                                                    FormatPrintExpr {
                                                        stderr: true,
                                                        newline: true,
                                                        fmt: String::from("{:?}"),
                                                        args: vec![Expr {
                                                            kind: ExprKind::Path {
                                                                segs: vec![tmp.clone()],
                                                                args: PathArgs::EMPTY,
                                                            },
                                                            span,
                                                        }],
                                                    },
                                                )),
                                                span,
                                            },
                                            has_semi: true,
                                        },
                                        span,
                                    },
                                ],
                                tail: Some(Box::new(Expr {
                                    kind: ExprKind::Path {
                                        segs: vec![tmp],
                                        args: PathArgs::EMPTY,
                                    },
                                    span,
                                })),
                                span,
                            }),
                        },
                        span,
                    });
                    if !sub.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                if items.len() == 1 {
                    Ok(Some(items.pop().unwrap()))
                } else {
                    Ok(Some(Expr {
                        kind: ExprKind::Tuple(items),
                        span,
                    }))
                }
            }
            "addr_of" | "addr_of_mut" => {
                let mutable = name == "addr_of_mut";
                let mut sub = self.sub_parser(arg_tokens);
                let place = sub.parse_expr()?;
                Ok(Some(Expr {
                    kind: ExprKind::Unary {
                        op: if mutable {
                            UnaryOp::RawAddrOfMut
                        } else {
                            UnaryOp::RawAddrOfConst
                        },
                        expr: Box::new(place),
                    },
                    span,
                }))
            }
            _ => Ok(None),
        }
    }
}

fn parse_fmt_args(sub: &mut Parser<'_>) -> Result<(String, Vec<Expr>), RustError> {
    let is_frag = |i: &usize| matches!(sub.peek(*i).kind, TokenKind::FragOpen(_));
    let context = sub.peek((0..).take_while(is_frag).count()).context;
    let first = sub.parse_expr()?;
    let fmt_span = first.span;
    let raw_fmt = match first.kind {
        ExprKind::StrLit(s) => s,
        _ => {
            return Err(RustError::new(
                Phase::Macro,
                first.span,
                "format argument must be a string literal",
            ));
        }
    };
    let mut pos_args: Vec<Expr> = Vec::new();
    let mut named_args: BTreeMap<String, Expr> = BTreeMap::new();
    while sub.eat(&TokenKind::Comma) && !sub.at_eof() {
        let named_key = match &sub.cur().kind {
            TokenKind::Ident(n) => Some(n.clone()),
            TokenKind::Kw(k) => Some(String::from(k.as_str())),
            _ => None,
        };
        if let Some(n) = named_key
            && sub.peek(1).kind == TokenKind::Eq
        {
            sub.bump();
            sub.bump();
            named_args.insert(n, sub.parse_expr()?);
        } else {
            pos_args.push(sub.parse_expr()?);
        }
    }

    let mut out_fmt = String::with_capacity(raw_fmt.len());
    let mut out_args = Vec::new();
    let mut next_pos = 0usize;
    let bytes = raw_fmt.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                out_fmt.push_str("{{");
                i += 2;
                continue;
            }
            let start_inner = i + 1;
            let mut j = start_inner;
            while j < bytes.len() && bytes[j] != b'}' {
                j += 1;
            }
            let inner = &raw_fmt[start_inner..j];
            let (raw_arg_part, raw_spec_part) = match inner.find(':') {
                Some(colon) => (&inner[..colon], &inner[colon..]),
                None => (inner, ""),
            };
            let arg_part = raw_arg_part.trim_end_matches(char::is_whitespace);
            if !arg_part.is_empty() && arg_part.starts_with(char::is_whitespace) {
                return Err(RustError::new(
                    Phase::Macro,
                    fmt_span,
                    "invalid format string: unexpected whitespace before format argument",
                ));
            }
            let spec_part = raw_spec_part.trim_end_matches(char::is_whitespace);
            let resolve_arg = |name: &str,
                               pos_args: &[Expr],
                               named_args: &BTreeMap<String, Expr>,
                               next_pos: &mut usize|
             -> Expr {
                if name.is_empty() {
                    let e = pos_args.get(*next_pos).cloned().unwrap_or(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: fmt_span,
                    });
                    *next_pos += 1;
                    e
                } else if let Ok(idx) = name.parse::<usize>() {
                    pos_args.get(idx).cloned().unwrap_or(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: fmt_span,
                    })
                } else if let Some(e) = named_args.get(name) {
                    e.clone()
                } else {
                    Expr {
                        kind: ExprKind::Path {
                            segs: vec![sub.variable(name, context)],
                            args: PathArgs::EMPTY,
                        },
                        span: fmt_span,
                    }
                }
            };
            let mut width_expr: Option<Expr> = None;
            let mut prec_expr: Option<Expr> = None;
            let mut rewritten_spec = String::new();
            let mut star_prec_before_val = false;
            if let Some(after_colon) = spec_part.strip_prefix(':') {
                let body_no_type =
                    after_colon.trim_end_matches(['?', 'x', 'X', 'o', 'b', 'p', 'e', 'E']);
                let type_suffix = &after_colon[body_no_type.len()..];
                let (before_dot, after_dot) = match body_no_type.split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (body_no_type, None),
                };
                // Parse optional alignment/fill + flags + width before `.`.
                let mut rest = before_dot;
                let mut prefix = String::new();
                let mut chars = rest.chars();
                let fc = chars.next();
                let sc = chars.next();
                if let (Some(c1), Some(c2 @ ('<' | '>' | '^'))) = (fc, sc) {
                    prefix.push(c1);
                    prefix.push(c2);
                    rest = chars.as_str();
                } else if let Some(c1 @ ('<' | '>' | '^')) = fc {
                    prefix.push(c1);
                    rest = &rest[c1.len_utf8()..];
                }
                while let Some(c) = rest.chars().next() {
                    if matches!(c, '#' | '+' | '-' | ' ') {
                        prefix.push(c);
                        rest = &rest[c.len_utf8()..];
                    } else {
                        break;
                    }
                }
                if let Some(after0) = rest.strip_prefix('0') {
                    prefix.push('0');
                    rest = after0;
                }
                rewritten_spec.push(':');
                rewritten_spec.push_str(&prefix);
                if let Some(wname) = rest.strip_suffix('$') {
                    width_expr = Some(resolve_arg(wname, &pos_args, &named_args, &mut next_pos));
                    rewritten_spec.push('*');
                } else {
                    rewritten_spec.push_str(rest);
                }
                if let Some(pstr) = after_dot {
                    rewritten_spec.push('.');
                    if pstr == "*" {
                        star_prec_before_val = true;
                        rewritten_spec.push('*');
                    } else if let Some(pname) = pstr.strip_suffix('$') {
                        prec_expr = Some(resolve_arg(pname, &pos_args, &named_args, &mut next_pos));
                        rewritten_spec.push('*');
                    } else {
                        rewritten_spec.push_str(pstr);
                    }
                }
                rewritten_spec.push_str(type_suffix);
            }
            if star_prec_before_val {
                prec_expr = Some(resolve_arg("", &pos_args, &named_args, &mut next_pos));
            }
            let expr = resolve_arg(arg_part, &pos_args, &named_args, &mut next_pos);
            out_fmt.push('{');
            out_fmt.push_str(&rewritten_spec);
            out_fmt.push('}');
            out_args.push(expr);
            if let Some(we) = width_expr {
                out_args.push(we);
            }
            if let Some(pe) = prec_expr {
                out_args.push(pe);
            }
            i = if j < bytes.len() { j + 1 } else { j };
        } else if bytes[i] == b'}' && i + 1 < bytes.len() && bytes[i + 1] == b'}' {
            out_fmt.push_str("}}");
            i += 2;
        } else {
            let ch = raw_fmt[i..].chars().next().unwrap();
            out_fmt.push(ch);
            i += ch.len_utf8();
        }
    }
    Ok((out_fmt, out_args))
}
