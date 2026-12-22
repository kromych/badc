//! Statement, block, and Pratt expression parsing with Rust operator precedence,
//! `no_struct_lit` tracking, and statement/expression macro expansion.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::macros;
use crate::rust::span::Span;
use crate::rust::token::{Delim, FragGroup, Kw, TokenKind};

impl<'a> Parser<'a> {
    pub(crate) fn parse_block(&mut self) -> Result<Block, RustError> {
        let start = self.expect(&TokenKind::LBrace)?;
        self.enter_nesting(start)?;
        self.push_macro_scope();
        let res = self.parse_block_body(start);
        self.pop_macro_scope();
        self.leave_nesting();
        res
    }

    fn parse_block_body(&mut self, start: Span) -> Result<Block, RustError> {
        let _ = self.parse_inner_attrs()?;
        let (stmts, tail) = self.parse_block_stmts_until(true)?;
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(Block {
            stmts,
            tail,
            span: start.merge(end),
        })
    }

    fn parse_block_stmts_until(
        &mut self,
        stop_at_rbrace: bool,
    ) -> Result<(Vec<Stmt>, Option<Box<Expr>>), RustError> {
        let mut stmts = Vec::new();
        let mut tail = None;

        while (!stop_at_rbrace || !self.at(&TokenKind::RBrace)) && !self.at_eof() {
            if self.eat(&TokenKind::Semi) {
                continue;
            }
            // Local `macro_rules!`.
            if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
                && self.peek(1).kind == TokenKind::Bang
            {
                let mstart = self.bump().span;
                self.bump(); // `!`
                let (name, _) = self.expect_ident()?;
                let (delim, body_toks, body_span) = self.parse_delim_group()?;
                if delim != Delim::Brace {
                    self.expect(&TokenKind::Semi)?;
                }
                let mut def =
                    macros::parse_macro_rules_body(name, &body_toks, mstart.merge(body_span))?;
                def.origin_crate = self.crate_name.map(String::from);
                self.define_macro(def);
                continue;
            }

            // Parse optional outer attributes (`#[cfg(...)]`, `#[allow(...)]`, `#[bitfield(...)]`)
            // before any statement (`let`, local item, or expression).
            let stmt_attrs = self.parse_outer_attrs()?;
            let stmt_enabled = !self.skip_macros && self.cfg.attrs_enabled(&stmt_attrs);
            let prev_skip = self.skip_macros;
            if !stmt_enabled {
                self.skip_macros = true;
            }

            // Local `#[macro_export] macro_rules!` or `#[allow(...)] macro_rules!`.
            if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
                && self.peek(1).kind == TokenKind::Bang
            {
                self.skip_macros = prev_skip;
                let mstart = self.bump().span;
                self.bump(); // `!`
                let (name, _) = self.expect_ident()?;
                let (delim, body_toks, body_span) = self.parse_delim_group()?;
                if delim != Delim::Brace {
                    self.expect(&TokenKind::Semi)?;
                }
                if stmt_enabled {
                    let mut def =
                        macros::parse_macro_rules_body(name, &body_toks, mstart.merge(body_span))?;
                    def.origin_crate = self.crate_name.map(String::from);
                    let is_exported = stmt_attrs
                        .iter()
                        .any(|a| a.path.last().map(String::as_str) == Some("macro_export"));
                    self.define_macro(def.clone());
                    if is_exported {
                        alloc::rc::Rc::make_mut(&mut self.exported_macros)
                            .insert(def.name.clone(), def);
                    }
                }
                continue;
            }

            // `let` binding statement (with optional `else { ... }`).
            if self.at_kw(Kw::Let) {
                let st = self.parse_let_stmt(true);
                self.skip_macros = prev_skip;
                let st = st?;
                if stmt_enabled {
                    stmts.push(st);
                }
                continue;
            }

            // Local item declaration (`fn`, `struct`, `enum`, `union`, `type`, `const`, `static`, `trait`, `impl`, `mod`, `use`, `extern`).
            if self.is_stmt_item_start() {
                let items = self.parse_items_with_attrs(stmt_attrs);
                self.skip_macros = prev_skip;
                let items = items?;
                if stmt_enabled {
                    for it in items {
                        let sp = it.span;
                        stmts.push(Stmt {
                            kind: StmtKind::Item(Box::new(it)),
                            span: sp,
                        });
                    }
                }
                continue;
            }

            // User-defined (simple or path-qualified) macro invocation at statement position
            // that may expand to multiple statements, items, or `let` bindings.
            if self.is_path_start() {
                let save = self.pos;
                if let Ok((segs, mspan)) = self.parse_simple_path()
                    && self.at(&TokenKind::Bang)
                {
                    if !stmt_enabled {
                        self.bump(); // `!`
                        if let Ok((delim, _, _)) = self.parse_delim_group() {
                            let continues_expr = if delim == Delim::Brace {
                                self.is_block_stmt_continuation()
                            } else {
                                self.is_expr_continuation()
                            };
                            if !continues_expr {
                                let _ = self.eat(&TokenKind::Semi);
                                self.skip_macros = prev_skip;
                                continue;
                            }
                        }
                    } else if Self::is_builtin_macro_path(&segs)
                        && segs.last().map(String::as_str) == Some("cfg_select")
                    {
                        self.bump(); // `!`
                        if let Ok((_delim, arg_toks, grp_span)) = self.parse_delim_group() {
                            let has_semi = self.eat(&TokenKind::Semi);
                            let full_span = mspan.merge(grp_span);
                            self.skip_macros = prev_skip;
                            let selected = self.eval_cfg_select_tokens(arg_toks, full_span)?;
                            if !selected.is_empty() {
                                let mut sub = self.sub_parser(selected, self.macro_depth + 1);
                                let (sub_stmts, sub_tail) = sub.parse_block_stmts_until(false)?;
                                stmts.extend(sub_stmts);
                                if let Some(t) = sub_tail {
                                    let at_end = if stop_at_rbrace {
                                        self.at(&TokenKind::RBrace)
                                    } else {
                                        self.at_eof()
                                    };
                                    if !has_semi && at_end {
                                        tail = Some(t);
                                        break;
                                    }
                                    let sp = t.span;
                                    stmts.push(Stmt {
                                        kind: StmtKind::Expr {
                                            expr: *t,
                                            has_semi: true,
                                        },
                                        span: sp,
                                    });
                                }
                            }
                            continue;
                        }
                    } else if segs.last().map(String::as_str) == Some("thread_local")
                        && (Self::is_builtin_macro_path(&segs)
                            || self.lookup_macro_path(&segs).is_none())
                    {
                        self.bump(); // `!`
                        if let Ok((delim, arg_toks, grp_span)) = self.parse_delim_group() {
                            if delim != Delim::Brace {
                                let _ = self.eat(&TokenKind::Semi);
                            }
                            let full_span = mspan.merge(grp_span);
                            self.skip_macros = prev_skip;
                            let items = self.expand_thread_local_macro(arg_toks, full_span)?;
                            for it in items {
                                let sp = it.span;
                                stmts.push(Stmt {
                                    kind: StmtKind::Item(Box::new(it)),
                                    span: sp,
                                });
                            }
                            continue;
                        }
                    } else if let Some(def) = self.lookup_macro_path(&segs) {
                        self.bump(); // `!`
                        if let Ok((delim, arg_toks, grp_span)) = self.parse_delim_group() {
                            let continues_expr = if delim == Delim::Brace {
                                self.is_block_stmt_continuation()
                            } else {
                                self.is_expr_continuation()
                            };
                            if !continues_expr {
                                let has_semi = self.eat(&TokenKind::Semi);
                                let full_span = mspan.merge(grp_span);
                                self.skip_macros = prev_skip;
                                let expanded =
                                    self.expand_user_macro(&def, &arg_toks, full_span)?;
                                if expanded.is_empty() {
                                    continue;
                                }
                                let mut sub = self.sub_parser_for_macro(expanded, &def);
                                let (sub_stmts, sub_tail) = sub.parse_block_stmts_until(false)?;
                                self.merge_sub_macros(sub);
                                stmts.extend(sub_stmts);
                                if let Some(te) = sub_tail {
                                    let at_end = if stop_at_rbrace {
                                        self.at(&TokenKind::RBrace)
                                    } else {
                                        self.at_eof()
                                    };
                                    if !has_semi && at_end {
                                        tail = Some(te);
                                        break;
                                    } else {
                                        let sp = te.span;
                                        stmts.push(Stmt {
                                            kind: StmtKind::Expr {
                                                expr: *te,
                                                has_semi,
                                            },
                                            span: sp,
                                        });
                                    }
                                }
                                continue;
                            }
                        }
                    } else if self.proc_macro_expander.is_some()
                        && !Self::is_builtin_macro_path(&segs)
                    {
                        self.bump(); // `!`
                        if let Ok((delim, arg_toks, grp_span)) = self.parse_delim_group() {
                            let continues_expr = if delim == Delim::Brace {
                                self.is_block_stmt_continuation()
                            } else {
                                self.is_expr_continuation()
                            };
                            if !continues_expr {
                                let has_semi = self.eat(&TokenKind::Semi);
                                let full_span = mspan.merge(grp_span);
                                if let Some(expanded) =
                                    self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                                {
                                    self.skip_macros = prev_skip;
                                    if expanded.is_empty() {
                                        continue;
                                    }
                                    let mut sub = self.sub_parser_for_proc_macro(expanded);
                                    let (sub_stmts, sub_tail) =
                                        sub.parse_block_stmts_until(false)?;
                                    self.merge_sub_macros(sub);
                                    stmts.extend(sub_stmts);
                                    if let Some(te) = sub_tail {
                                        let at_end = if stop_at_rbrace {
                                            self.at(&TokenKind::RBrace)
                                        } else {
                                            self.at_eof()
                                        };
                                        if !has_semi && at_end {
                                            tail = Some(te);
                                            break;
                                        } else {
                                            let sp = te.span;
                                            stmts.push(Stmt {
                                                kind: StmtKind::Expr {
                                                    expr: *te,
                                                    has_semi,
                                                },
                                                span: sp,
                                            });
                                        }
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                }
                self.pos = save;
            }

            // Expression statement or tail expression.
            let expr = self.parse_expr_in_block();
            self.skip_macros = prev_skip;
            let expr = expr?;
            let block_like = is_block_like_expr(&expr);
            let at_end = if stop_at_rbrace {
                self.at(&TokenKind::RBrace)
            } else {
                self.at_eof()
            };
            if self.eat(&TokenKind::Semi) {
                if stmt_enabled {
                    let sp = expr.span;
                    stmts.push(Stmt {
                        kind: StmtKind::Expr {
                            expr,
                            has_semi: true,
                        },
                        span: sp,
                    });
                }
            } else if at_end {
                if stmt_enabled {
                    tail = Some(Box::new(expr));
                }
                break;
            } else if block_like {
                if stmt_enabled {
                    let sp = expr.span;
                    stmts.push(Stmt {
                        kind: StmtKind::Expr {
                            expr,
                            has_semi: false,
                        },
                        span: sp,
                    });
                }
            } else {
                return Err(RustError::new(
                    Phase::Parse,
                    self.cur().span,
                    format!(
                        "expected `;` or `}}` after expression, found `{}`",
                        self.cur().kind.to_source_string()
                    ),
                ));
            }
        }

        if tail.is_none()
            && matches!(
                stmts.last().map(|s| &s.kind),
                Some(StmtKind::Expr {
                    has_semi: false,
                    ..
                })
            )
            && let Some(Stmt {
                kind: StmtKind::Expr { expr, .. },
                ..
            }) = stmts.pop()
        {
            tail = Some(Box::new(expr));
        }

        Ok((stmts, tail))
    }

    /// Parse a single statement fragment for `macro_rules!` `$s:stmt` probing
    /// (does not consume a trailing `;`).
    pub(crate) fn parse_stmt_fragment(&mut self) -> Result<Stmt, RustError> {
        if self.at_kw(Kw::Let) {
            return self.parse_let_stmt(false);
        }
        if self.is_stmt_item_start() {
            let it = self.parse_item()?;
            let sp = it.span;
            return Ok(Stmt {
                kind: StmtKind::Item(Box::new(it)),
                span: sp,
            });
        }
        let expr = self.parse_expr()?;
        let sp = expr.span;
        Ok(Stmt {
            kind: StmtKind::Expr {
                expr,
                has_semi: false,
            },
            span: sp,
        })
    }

    fn parse_let_stmt(&mut self, require_semi: bool) -> Result<Stmt, RustError> {
        let start = self.expect_kw(Kw::Let)?;
        let pat = self.parse_pat()?;
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let (init, else_blk) = if self.eat(&TokenKind::Eq) {
            let init_expr = self.parse_expr()?;
            let eb = if self.eat_kw(Kw::Else) {
                Some(self.parse_block()?)
            } else {
                None
            };
            (Some(init_expr), eb)
        } else {
            (None, None)
        };
        let end = if require_semi {
            self.expect(&TokenKind::Semi)?
        } else {
            self.tokens[self.pos.saturating_sub(1)].span
        };
        Ok(Stmt {
            kind: StmtKind::Let(Box::new(LetStmt {
                pat,
                ty,
                init,
                else_blk,
            })),
            span: start.merge(end),
        })
    }

    fn is_stmt_item_start(&self) -> bool {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::Kw(Kw::Pub) {
            return true;
        }
        if self.peek(idx).kind == TokenKind::Kw(Kw::Const) {
            return self.peek(idx + 1).kind != TokenKind::LBrace;
        }
        if self.peek(idx).kind == TokenKind::Kw(Kw::Unsafe) {
            idx += 1;
            if matches!(&self.peek(idx).kind, TokenKind::Ident(s) if s == "async")
                && self.peek(idx + 1).kind == TokenKind::Kw(Kw::Fn)
            {
                return true;
            }
            return matches!(
                self.peek(idx).kind,
                TokenKind::Kw(Kw::Fn | Kw::Extern | Kw::Impl | Kw::Trait)
            );
        }
        if matches!(&self.peek(idx).kind, TokenKind::Ident(s) if s == "async")
            && (self.peek(idx + 1).kind == TokenKind::Kw(Kw::Fn)
                || (self.peek(idx + 1).kind == TokenKind::Kw(Kw::Unsafe)
                    && self.peek(idx + 2).kind == TokenKind::Kw(Kw::Fn)))
        {
            return true;
        }
        if matches!(&self.peek(idx).kind, TokenKind::Ident(s) if s == "union" || s == "macro")
            && matches!(self.peek(idx + 1).kind, TokenKind::Ident(_))
        {
            return true;
        }
        matches!(
            self.peek(idx).kind,
            TokenKind::Kw(
                Kw::Fn
                    | Kw::Struct
                    | Kw::Enum
                    | Kw::Type
                    | Kw::Static
                    | Kw::Trait
                    | Kw::Impl
                    | Kw::Mod
                    | Kw::Use
                    | Kw::Extern
            )
        )
    }

    fn is_expr_continuation(&self) -> bool {
        matches!(
            self.cur().kind,
            TokenKind::Dot
                | TokenKind::Question
                | TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::Kw(Kw::As)
                | TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::Star
                | TokenKind::Slash
                | TokenKind::Percent
                | TokenKind::And
                | TokenKind::Or
                | TokenKind::Caret
                | TokenKind::Shl
                | TokenKind::Shr
                | TokenKind::EqEq
                | TokenKind::Ne
                | TokenKind::Lt
                | TokenKind::Le
                | TokenKind::Gt
                | TokenKind::Ge
                | TokenKind::AndAnd
                | TokenKind::OrOr
                | TokenKind::Eq
                | TokenKind::PlusEq
                | TokenKind::MinusEq
                | TokenKind::StarEq
                | TokenKind::SlashEq
                | TokenKind::PercentEq
                | TokenKind::AndEq
                | TokenKind::OrEq
                | TokenKind::CaretEq
                | TokenKind::ShlEq
                | TokenKind::ShrEq
                | TokenKind::DotDot
                | TokenKind::DotDotEq
        )
    }

    /// Continuation tokens after an `ExpressionWithBlock` in statement position.
    /// Tokens that can start a new statement (`-`, `(`, `[`, `*`, `&`, `|`, `||`, `..`, `..=`, `<`, `<<`)
    /// MUST NOT continue the preceding block expression (e.g., `if ... { ... }\n -1` or
    /// `mac! { ... }\n <_ as Trait>::f(x)`).
    fn is_block_stmt_continuation(&self) -> bool {
        matches!(
            self.cur().kind,
            TokenKind::Dot
                | TokenKind::Question
                | TokenKind::Kw(Kw::As)
                | TokenKind::Plus
                | TokenKind::Slash
                | TokenKind::Percent
                | TokenKind::Caret
                | TokenKind::Shr
                | TokenKind::EqEq
                | TokenKind::Ne
                | TokenKind::Le
                | TokenKind::Gt
                | TokenKind::Ge
                | TokenKind::AndAnd
                | TokenKind::Eq
                | TokenKind::PlusEq
                | TokenKind::MinusEq
                | TokenKind::StarEq
                | TokenKind::SlashEq
                | TokenKind::PercentEq
                | TokenKind::AndEq
                | TokenKind::OrEq
                | TokenKind::CaretEq
                | TokenKind::ShlEq
                | TokenKind::ShrEq
        )
    }

    /// Parse an expression in statement position inside a block: if a block-like
    /// expression (`if`, `match`, `loop`, `while`, `for`, `{}`) is NOT followed by
    /// an unambiguous continuation operator, stop right after its closing `}`.
    fn parse_expr_in_block(&mut self) -> Result<Expr, RustError> {
        if self.starts_block_like_expr() {
            let expr = self.parse_primary_expr(true)?;
            if !self.is_block_stmt_continuation() {
                return Ok(expr);
            }
            let lhs = self.parse_postfix_from(expr, true)?;
            return self.parse_pratt_rhs(lhs, 1, true);
        }
        self.parse_expr_with(true)
    }

    /// Parse a match-arm body expression: after an `ExpressionWithBlock`, only `.` or `?`
    /// continues the arm expression; otherwise stop so the next arm's pattern (e.g. `(2, _)`)
    /// is never consumed as a postfix call or binary operator.
    fn parse_expr_in_match_arm(&mut self) -> Result<Expr, RustError> {
        if self.starts_block_like_expr() {
            let expr = self.parse_primary_expr(true)?;
            if !matches!(self.cur().kind, TokenKind::Dot | TokenKind::Question) {
                return Ok(expr);
            }
            let lhs = self.parse_postfix_from(expr, true)?;
            return self.parse_pratt_rhs(lhs, 1, true);
        }
        self.parse_expr_with(true)
    }

    fn starts_block_like_expr(&self) -> bool {
        matches!(
            self.cur().kind,
            TokenKind::Kw(Kw::If | Kw::Match | Kw::Loop | Kw::While | Kw::For) | TokenKind::LBrace
        ) || (self.at_kw(Kw::Unsafe) && self.peek(1).kind == TokenKind::LBrace)
            || (self.at_kw(Kw::Const) && self.peek(1).kind == TokenKind::LBrace)
            || (matches!(self.cur().kind, TokenKind::Lifetime(_))
                && self.peek(1).kind == TokenKind::Colon)
    }

    pub(crate) fn parse_expr(&mut self) -> Result<Expr, RustError> {
        self.parse_expr_with(true)
    }

    pub(crate) fn parse_expr_no_struct(&mut self) -> Result<Expr, RustError> {
        self.parse_expr_with(false)
    }

    fn parse_expr_with(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;
        self.enter_nesting(start)?;
        let res = self.parse_pratt(1, allow_struct);
        self.leave_nesting();
        res
    }

    fn parse_pratt(&mut self, min_prec: u8, allow_struct: bool) -> Result<Expr, RustError> {
        // `let <pat> = <expr>` expression (valid in `if`/`while` let-chains and match guards).
        if self.at_kw(Kw::Let) {
            let start = self.bump().span;
            let pat = self.parse_pat()?;
            self.expect(&TokenKind::Eq)?;
            let scrutinee = self.parse_pratt(5, allow_struct)?;
            let span = start.merge(scrutinee.span);
            let lhs = Expr {
                kind: ExprKind::Let {
                    pat: Box::new(pat),
                    scrutinee: Box::new(scrutinee),
                },
                span,
            };
            return self.parse_pratt_rhs(lhs, min_prec, allow_struct);
        }
        // Prefix range `..end`, `..=end`, or bare `..`.
        if self.at(&TokenKind::DotDot) || self.at(&TokenKind::DotDotEq) {
            let start = self.cur().span;
            let inclusive = self.at(&TokenKind::DotDotEq);
            self.bump();
            let (end_expr, end_span) =
                if self.can_start_expr() && (allow_struct || !self.at(&TokenKind::LBrace)) {
                    let e = self.parse_pratt(3, allow_struct)?;
                    let sp = e.span;
                    (Some(Box::new(e)), sp)
                } else {
                    (None, start)
                };
            return Ok(Expr {
                kind: ExprKind::Range {
                    start: None,
                    end: end_expr,
                    inclusive,
                },
                span: start.merge(end_span),
            });
        }

        let lhs = self.parse_prefix_expr(allow_struct)?;
        self.parse_pratt_rhs(lhs, min_prec, allow_struct)
    }

    fn parse_pratt_rhs(
        &mut self,
        mut lhs: Expr,
        min_prec: u8,
        allow_struct: bool,
    ) -> Result<Expr, RustError> {
        loop {
            // `expr as Type` (precedence 12).
            if self.at_kw(Kw::As) && 12 >= min_prec {
                self.bump();
                let prev_cast = self.in_cast_type;
                self.in_cast_type = true;
                let ty_res = self.parse_type();
                self.in_cast_type = prev_cast;
                let ty = ty_res?;
                let span = lhs.span.merge(ty.span);
                lhs = Expr {
                    kind: ExprKind::Cast {
                        expr: Box::new(lhs),
                        ty: Box::new(ty),
                    },
                    span,
                };
                continue;
            }

            // Assignment and compound assignment (precedence 1, right-associative).
            if min_prec <= 1
                && let Some(assign_op) = self.peek_assign_op()
            {
                self.bump();
                let rhs = self.parse_pratt(1, allow_struct)?;
                let span = lhs.span.merge(rhs.span);
                lhs = match assign_op {
                    None => Expr {
                        kind: ExprKind::Assign {
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                        },
                        span,
                    },
                    Some(op) => Expr {
                        kind: ExprKind::CompoundAssign {
                            op,
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                        },
                        span,
                    },
                };
                continue;
            }

            // Range `start..end`, `start..=end`, `start..` (precedence 2).
            if min_prec <= 2 && (self.at(&TokenKind::DotDot) || self.at(&TokenKind::DotDotEq)) {
                let inclusive = self.at(&TokenKind::DotDotEq);
                let op_span = self.bump().span;
                let (end_expr, end_span) =
                    if self.can_start_expr() && (allow_struct || !self.at(&TokenKind::LBrace)) {
                        let e = self.parse_pratt(3, allow_struct)?;
                        let sp = e.span;
                        (Some(Box::new(e)), sp)
                    } else {
                        (None, op_span)
                    };
                let span = lhs.span.merge(end_span);
                lhs = Expr {
                    kind: ExprKind::Range {
                        start: Some(Box::new(lhs)),
                        end: end_expr,
                        inclusive,
                    },
                    span,
                };
                continue;
            }

            let Some((op, prec)) = self.peek_binop() else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.bump();
            let rhs = self.parse_pratt(prec + 1, allow_struct)?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        Ok(lhs)
    }

    fn peek_assign_op(&self) -> Option<Option<BinOpKind>> {
        Some(match self.cur().kind {
            TokenKind::Eq => None,
            TokenKind::PlusEq => Some(BinOpKind::Add),
            TokenKind::MinusEq => Some(BinOpKind::Sub),
            TokenKind::StarEq => Some(BinOpKind::Mul),
            TokenKind::SlashEq => Some(BinOpKind::Div),
            TokenKind::PercentEq => Some(BinOpKind::Rem),
            TokenKind::AndEq => Some(BinOpKind::BitAnd),
            TokenKind::OrEq => Some(BinOpKind::BitOr),
            TokenKind::CaretEq => Some(BinOpKind::BitXor),
            TokenKind::ShlEq => Some(BinOpKind::Shl),
            TokenKind::ShrEq => Some(BinOpKind::Shr),
            _ => return None,
        })
    }

    fn peek_binop(&self) -> Option<(BinOpKind, u8)> {
        Some(match self.cur().kind {
            TokenKind::OrOr => (BinOpKind::LogOr, 3),
            TokenKind::AndAnd => (BinOpKind::LogAnd, 4),
            TokenKind::EqEq => (BinOpKind::Eq, 5),
            TokenKind::Ne => (BinOpKind::Ne, 5),
            TokenKind::Lt => (BinOpKind::Lt, 5),
            TokenKind::Le => (BinOpKind::Le, 5),
            TokenKind::Gt => (BinOpKind::Gt, 5),
            TokenKind::Ge => (BinOpKind::Ge, 5),
            TokenKind::Or => (BinOpKind::BitOr, 6),
            TokenKind::Caret => (BinOpKind::BitXor, 7),
            TokenKind::And => (BinOpKind::BitAnd, 8),
            TokenKind::Shl => (BinOpKind::Shl, 9),
            TokenKind::Shr => (BinOpKind::Shr, 9),
            TokenKind::Plus => (BinOpKind::Add, 10),
            TokenKind::Minus => (BinOpKind::Sub, 10),
            TokenKind::Star => (BinOpKind::Mul, 11),
            TokenKind::Slash => (BinOpKind::Div, 11),
            TokenKind::Percent => (BinOpKind::Rem, 11),
            _ => return None,
        })
    }

    fn parse_prefix_expr(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;
        match self.cur().kind {
            TokenKind::Minus => {
                self.bump();
                let inner = self.parse_prefix_expr(allow_struct)?;
                let span = start.merge(inner.span);
                Ok(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Bang => {
                self.bump();
                let inner = self.parse_prefix_expr(allow_struct)?;
                let span = start.merge(inner.span);
                Ok(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Not,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::Star => {
                self.bump();
                let inner = self.parse_prefix_expr(allow_struct)?;
                let span = start.merge(inner.span);
                Ok(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::And => {
                self.bump();
                let op = if self.eat_kw(Kw::Mut) {
                    UnaryOp::AddrOfMut
                } else {
                    // `&raw const expr` / `&raw mut expr` produce `*const T` / `*mut T`.
                    if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "raw")
                        && matches!(self.peek(1).kind, TokenKind::Kw(Kw::Const | Kw::Mut))
                    {
                        self.bump();
                        if self.eat_kw(Kw::Mut) {
                            UnaryOp::RawAddrOfMut
                        } else {
                            let _ = self.eat_kw(Kw::Const);
                            UnaryOp::RawAddrOfConst
                        }
                    } else {
                        UnaryOp::AddrOf
                    }
                };
                let inner = self.parse_prefix_expr(allow_struct)?;
                let span = start.merge(inner.span);
                Ok(Expr {
                    kind: ExprKind::Unary {
                        op,
                        expr: Box::new(inner),
                    },
                    span,
                })
            }
            TokenKind::AndAnd => {
                self.bump();
                let inner_op = if self.eat_kw(Kw::Mut) {
                    UnaryOp::AddrOfMut
                } else {
                    UnaryOp::AddrOf
                };
                let inner = self.parse_prefix_expr(allow_struct)?;
                let span = start.merge(inner.span);
                let first = Expr {
                    kind: ExprKind::Unary {
                        op: inner_op,
                        expr: Box::new(inner),
                    },
                    span,
                };
                Ok(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        expr: Box::new(first),
                    },
                    span,
                })
            }
            _ => {
                let primary = self.parse_primary_expr(allow_struct)?;
                self.parse_postfix_from(primary, allow_struct)
            }
        }
    }

    fn parse_postfix_from(
        &mut self,
        mut base: Expr,
        _allow_struct: bool,
    ) -> Result<Expr, RustError> {
        loop {
            if self.eat(&TokenKind::Question) {
                let qspan = self.tokens[self.pos.saturating_sub(1)].span;
                let span = base.span.merge(qspan);
                base = Expr {
                    kind: ExprKind::Try(Box::new(base)),
                    span,
                };
                continue;
            }
            if self.eat(&TokenKind::LParen) {
                let mut args = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    let aattrs = self.parse_outer_attrs()?;
                    let enabled = self.cfg.attrs_enabled(&aattrs);
                    let prev_skip = self.skip_macros;
                    if !enabled {
                        self.skip_macros = true;
                    }
                    let arg = self.parse_expr();
                    self.skip_macros = prev_skip;
                    let arg = arg?;
                    if enabled {
                        args.push(arg);
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RParen)?;
                let span = base.span.merge(end);
                base = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(base),
                        args,
                    },
                    span,
                };
                continue;
            }
            if self.eat(&TokenKind::LBracket) {
                let index = self.parse_expr()?;
                let end = self.expect(&TokenKind::RBracket)?;
                let span = base.span.merge(end);
                base = Expr {
                    kind: ExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(index),
                    },
                    span,
                };
                continue;
            }
            if self.eat(&TokenKind::Dot) {
                if let TokenKind::IntLit {
                    value,
                    suffix: None,
                    ..
                } = self.cur().kind
                {
                    let sp = self.bump().span;
                    let span = base.span.merge(sp);
                    base = Expr {
                        kind: ExprKind::Field {
                            base: Box::new(base),
                            field: FieldName::Index(value as u32),
                        },
                        span,
                    };
                    continue;
                }
                let (name, fspan) = self.expect_ident()?;
                let ty_args = if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    self.parse_turbofish()?
                } else {
                    Vec::new()
                };
                if self.eat(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RParen) && !self.at_eof() {
                        let aattrs = self.parse_outer_attrs()?;
                        let enabled = self.cfg.attrs_enabled(&aattrs);
                        let prev_skip = self.skip_macros;
                        if !enabled {
                            self.skip_macros = true;
                        }
                        let arg = self.parse_expr();
                        self.skip_macros = prev_skip;
                        let arg = arg?;
                        if enabled {
                            args.push(arg);
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(&TokenKind::RParen)?;
                    let span = base.span.merge(end);
                    base = Expr {
                        kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                            receiver: Box::new(base),
                            method: name,
                            ty_args,
                            args,
                        })),
                        span,
                    };
                    continue;
                }
                let span = base.span.merge(fspan);
                base = Expr {
                    kind: ExprKind::Field {
                        base: Box::new(base),
                        field: FieldName::Named(name),
                    },
                    span,
                };
                continue;
            }
            break;
        }
        Ok(base)
    }

    /// Parse an expression element in a comma-delimited list (such as `[...]`),
    /// returning `Ok(None)` when a direct or macro-expanded outer `#[cfg(...)]`
    /// attribute evaluates to false.
    pub(super) fn parse_cfg_elem_expr(&mut self) -> Result<Option<Expr>, RustError> {
        let mut frag_look = 0usize;
        while self.peek(frag_look).kind == TokenKind::FragOpen(FragGroup::Expr) {
            frag_look += 1;
        }
        if frag_look > 0
            && self.peek(frag_look).kind == TokenKind::Pound
            && self.eat(&TokenKind::FragOpen(FragGroup::Expr))
        {
            let eattrs = self.parse_outer_attrs()?;
            if !self.cfg.attrs_enabled(&eattrs) {
                let mut depth = 1usize;
                while depth > 0 && !self.at_eof() {
                    if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
                        depth += 1;
                    } else if self.eat(&TokenKind::FragClose(FragGroup::Expr)) {
                        depth -= 1;
                    } else {
                        self.pos += 1;
                    }
                }
                return Ok(None);
            }
            let e = self.parse_cfg_elem_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(e);
        }
        let eattrs = self.parse_outer_attrs()?;
        if !self.cfg.attrs_enabled(&eattrs) {
            let prev = self.skip_macros;
            self.skip_macros = true;
            let res = self.parse_expr();
            self.skip_macros = prev;
            let _ = res?;
            return Ok(None);
        }
        // If this element is a standalone macro invocation `path!(...)`, expand it
        // first so macro-emitted outer `#[cfg(...)]` attributes (e.g. `bitflags!`)
        // are properly evaluated and can omit the element.
        if !self.skip_macros && self.is_path_start() {
            let save = self.pos;
            if let Ok((segs, pspan)) = self.parse_simple_path()
                && self.eat(&TokenKind::Bang)
                && let Ok((_delim, arg_toks, grp_span)) = self.parse_delim_group()
                && matches!(
                    self.cur().kind,
                    TokenKind::Comma | TokenKind::RBracket | TokenKind::RParen | TokenKind::Eof
                )
            {
                let full_span = pspan.merge(grp_span);
                let trimmed_len = if segs.first().is_some_and(String::is_empty) {
                    segs.len().saturating_sub(1)
                } else {
                    segs.len()
                };
                if trimmed_len >= 3
                    && !Self::is_builtin_macro_path(&segs)
                    && let Some(expanded) =
                        self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                {
                    if expanded.is_empty() {
                        return Ok(None);
                    }
                    let mut sub = self.sub_parser_for_proc_macro(expanded);
                    return sub.parse_cfg_elem_expr();
                }
                if let Some(def) = self.lookup_macro_path(&segs) {
                    let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                    if expanded.is_empty() {
                        return Ok(None);
                    }
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    return sub.parse_cfg_elem_expr();
                }
                if let Some(expanded) =
                    self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                {
                    if expanded.is_empty() {
                        return Ok(None);
                    }
                    let mut sub = self.sub_parser_for_proc_macro(expanded);
                    return sub.parse_cfg_elem_expr();
                }
            }
            self.pos = save;
        }
        self.parse_expr().map(Some)
    }

    fn parse_turbofish(&mut self) -> Result<Vec<GenericArg>, RustError> {
        self.expect(&TokenKind::ColonColon)?;
        self.parse_type_generic_args()
    }

    fn parse_primary_expr(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;

        // Synthetic invisible fragment wrapper from `macro_rules!` `$x:expr`.
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            let e = self.parse_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(e);
        }

        // Synthetic invisible fragment wrapper from `macro_rules!` `$t:ty` in expression position
        // (e.g. `$t::new()`, `$t::Variant { ... }`, `$t { ... }`, or path `$t`).
        if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
            let ty = self.parse_type()?;
            let close_sp = self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
            if self.at(&TokenKind::ColonColon) && matches!(self.peek(1).kind, TokenKind::Ident(_)) {
                self.bump();
                let (item, mut end) = self.expect_ident()?;
                let mut ty_args = Vec::new();
                if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    ty_args = self.parse_turbofish()?;
                    end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                let mut expr = Expr {
                    kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                        self_ty: Box::new(ty),
                        trait_path: None,
                        trait_args: Vec::new(),
                        item,
                        ty_args,
                    })),
                    span: start.merge(end),
                };
                while self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Ident(_))
                {
                    self.bump();
                    let (next_item, nend) = self.expect_ident()?;
                    let mut next_ty_args = Vec::new();
                    end = nend;
                    if self.at(&TokenKind::ColonColon)
                        && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                    {
                        next_ty_args = self.parse_turbofish()?;
                        end = self.tokens[self.pos.saturating_sub(1)].span;
                    }
                    let prev_span = expr.span;
                    let prev_as_ty = match expr.kind {
                        ExprKind::QualifiedPath(__qe) => {
                            let QualifiedPathExpr {
                                self_ty,
                                trait_path,
                                trait_args,
                                item: assoc,
                                ty_args,
                            } = *__qe;
                            TypeExpr {
                                kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                                    self_ty,
                                    trait_path,
                                    trait_args,
                                    assoc,
                                    args: ty_args,
                                })),
                                span: prev_span,
                            }
                        }
                        _ => unreachable!(),
                    };
                    expr = Expr {
                        kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                            self_ty: Box::new(prev_as_ty),
                            trait_path: None,
                            trait_args: Vec::new(),
                            item: next_item,
                            ty_args: next_ty_args,
                        })),
                        span: start.merge(end),
                    };
                }
                if allow_struct
                    && self.at(&TokenKind::LBrace)
                    && self.looks_like_struct_lit()
                    && let ExprKind::QualifiedPath(__qe) = &expr.kind
                    && let QualifiedPathExpr {
                        self_ty,
                        trait_path: None,
                        item,
                        ty_args,
                        ..
                    } = __qe.as_ref()
                    && let TypeExprKind::Path { segs, args } = &self_ty.kind
                    && ty_args.is_empty()
                {
                    let mut path = segs.clone();
                    path.push(item.clone());
                    let s_ty_args = args.to_vec();
                    return self.parse_struct_lit_after_path(path, s_ty_args, Vec::new(), start);
                }
                return Ok(expr);
            }
            if let TypeExprKind::Path { segs, args } = ty.kind {
                if allow_struct && self.at(&TokenKind::LBrace) && self.looks_like_struct_lit() {
                    return self.parse_struct_lit_after_path(
                        segs,
                        args.into_vec(),
                        Vec::new(),
                        start,
                    );
                }
                return Ok(Expr {
                    kind: ExprKind::Path {
                        segs,
                        args: PathArgs::new(Vec::new(), args.into_vec()),
                    },
                    span: start.merge(close_sp),
                });
            }
            return Err(RustError::new(
                Phase::Parse,
                start.merge(close_sp),
                "expected `::` after type fragment in expression position",
            ));
        }

        // Optional outer attributes on expressions (e.g. `#[allow(...)] { ... }`).
        if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let _ = self.parse_outer_attrs()?;
        }

        // Qualified path expression: `<Self as Trait>::item` or `<<A as B>::C as D>::item`.
        if self.eat_opening_angle() {
            let self_ty = self.parse_type()?;
            let mut trait_args = Vec::new();
            let trait_path = if self.eat_kw(Kw::As) {
                let wrapped_ty = self.eat(&TokenKind::FragOpen(FragGroup::Ty));
                let (segs, _) = self.parse_simple_path()?;
                if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    self.bump();
                }
                if self.at_opening_angle() {
                    trait_args = self.parse_type_generic_args()?;
                }
                if wrapped_ty {
                    self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                }
                Some(segs)
            } else {
                None
            };
            self.expect_closing_angle()?;
            self.expect(&TokenKind::ColonColon)?;
            let (item, mut end) = self.expect_ident()?;
            let mut ty_args = Vec::new();
            if self.at(&TokenKind::ColonColon)
                && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
            {
                ty_args = self.parse_turbofish()?;
                end = self.tokens[self.pos.saturating_sub(1)].span;
            }
            let mut expr = Expr {
                kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                    self_ty: Box::new(self_ty),
                    trait_path,
                    trait_args,
                    item,
                    ty_args,
                })),
                span: start.merge(end),
            };
            while self.at(&TokenKind::ColonColon)
                && matches!(self.peek(1).kind, TokenKind::Ident(_))
            {
                self.bump();
                let (next_item, nend) = self.expect_ident()?;
                let mut next_ty_args = Vec::new();
                end = nend;
                if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    next_ty_args = self.parse_turbofish()?;
                    end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                let prev_span = expr.span;
                let prev_as_ty = match expr.kind {
                    ExprKind::QualifiedPath(__qe) => {
                        let QualifiedPathExpr {
                            self_ty,
                            trait_path,
                            trait_args,
                            item: assoc,
                            ty_args,
                        } = *__qe;
                        TypeExpr {
                            kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                                self_ty,
                                trait_path,
                                trait_args,
                                assoc,
                                args: ty_args,
                            })),
                            span: prev_span,
                        }
                    }
                    _ => unreachable!(),
                };
                expr = Expr {
                    kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                        self_ty: Box::new(prev_as_ty),
                        trait_path: None,
                        trait_args: Vec::new(),
                        item: next_item,
                        ty_args: next_ty_args,
                    })),
                    span: start.merge(end),
                };
            }
            return Ok(expr);
        }

        // Contextual `try { ... }` and `try bikeshed <Ty> { ... }` blocks (`#![feature(try_blocks)]`).
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "try")
            && (self.peek(1).kind == TokenKind::LBrace
                || matches!(&self.peek(1).kind, TokenKind::Ident(b) if b == "bikeshed"))
        {
            self.bump();
            let ty = if matches!(&self.cur().kind, TokenKind::Ident(b) if b == "bikeshed") {
                self.bump();
                Some(Box::new(self.parse_type()?))
            } else {
                None
            };
            let body = self.parse_block()?;
            let sp = start.merge(body.span);
            return Ok(Expr {
                kind: ExprKind::TryBlock(Box::new(TryBlockExpr { ty, body })),
                span: sp,
            });
        }

        // Contextual `do yeet [expr]` (`#![feature(yeet_expr)]`).
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "do")
            && matches!(&self.peek(1).kind, TokenKind::Ident(y) if y == "yeet")
        {
            self.bump();
            let yeet_tok = self.bump();
            if matches!(
                self.cur().kind,
                TokenKind::Semi
                    | TokenKind::RBrace
                    | TokenKind::Comma
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::FatArrow
            ) {
                let sp = start.merge(yeet_tok.span);
                return Ok(Expr {
                    kind: ExprKind::Try(Box::new(Expr {
                        kind: ExprKind::Path {
                            segs: alloc::vec![
                                String::new(),
                                String::from("core"),
                                String::from("option"),
                                String::from("Option"),
                                String::from("None"),
                            ],
                            args: PathArgs::new(
                                alloc::vec![GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::Tuple(Vec::new()),
                                    span: sp,
                                })],
                                Vec::new(),
                            ),
                        },
                        span: sp,
                    })),
                    span: sp,
                });
            }
            let val = self.parse_expr_with(allow_struct)?;
            let sp = start.merge(val.span);
            return Ok(Expr {
                kind: ExprKind::Try(Box::new(Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Path {
                                segs: alloc::vec![
                                    String::new(),
                                    String::from("core"),
                                    String::from("result"),
                                    String::from("Result"),
                                    String::from("Err"),
                                ],
                                args: PathArgs::EMPTY,
                            },
                            span: sp,
                        }),
                        args: alloc::vec![val],
                    },
                    span: sp,
                })),
                span: sp,
            });
        }

        // Contextual `gen { ... }` / `gen move { ... }` iterator generator block.
        if allow_struct
            && matches!(&self.cur().kind, TokenKind::Ident(s) if s == "gen")
            && (self.peek(1).kind == TokenKind::LBrace
                || (self.peek(1).kind == TokenKind::Kw(Kw::Move)
                    && self.peek(2).kind == TokenKind::LBrace))
        {
            self.bump();
            let _is_move = self.eat_kw(Kw::Move);
            let buf_name = alloc::format!("__badc_gen_buf_{}", start.start);
            let prev_gen = self.gen_buf_name.replace(buf_name.clone());
            let blk_res = self.parse_block();
            self.gen_buf_name = prev_gen;
            let blk = blk_res?;
            let sp = start.merge(blk.span);
            return Ok(self.wrap_gen_body(blk, sp, buf_name));
        }

        // Contextual `yield [expr]` inside `gen { ... }` or `std::iter::iter!(...)`.
        if let Some(buf_name) = self.gen_buf_name.clone()
            && matches!(&self.cur().kind, TokenKind::Ident(s) if s == "yield")
            && !matches!(
                self.peek(1).kind,
                TokenKind::Dot
                    | TokenKind::ColonColon
                    | TokenKind::Colon
                    | TokenKind::Eq
                    | TokenKind::LParen
                    | TokenKind::Bang
            )
        {
            self.bump();
            let val = if matches!(
                self.cur().kind,
                TokenKind::Semi | TokenKind::RBrace | TokenKind::Comma | TokenKind::RParen
            ) {
                Expr {
                    kind: ExprKind::Tuple(Vec::new()),
                    span: start,
                }
            } else {
                self.parse_expr_with(allow_struct)?
            };
            let sp = start.merge(val.span);
            return Ok(Expr {
                kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                    receiver: Box::new(Expr {
                        kind: ExprKind::Path {
                            segs: vec![buf_name],
                            args: PathArgs::EMPTY,
                        },
                        span: start,
                    }),
                    method: String::from("push"),
                    ty_args: Vec::new(),
                    args: vec![val],
                })),
                span: sp,
            });
        }

        // Contextual `async { ... }` / `async move { ... }` block expression, and
        // Edition 2024 `async [move] |...| ...` async closure expression.
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "async")
            && (self.peek(1).kind == TokenKind::LBrace
                || (self.peek(1).kind == TokenKind::Kw(Kw::Move)
                    && self.peek(2).kind == TokenKind::LBrace))
        {
            self.bump();
            let is_move = self.eat_kw(Kw::Move);
            let blk = self.parse_block()?;
            let sp = start.merge(blk.span);
            return Ok(Expr {
                kind: ExprKind::Async(Box::new(AsyncExpr {
                    is_move,
                    ret: None,
                    body: blk,
                    capture_all_locals: false,
                })),
                span: sp,
            });
        }
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "async")
            && (matches!(self.peek(1).kind, TokenKind::Or | TokenKind::OrOr)
                || (self.peek(1).kind == TokenKind::Kw(Kw::Move)
                    && matches!(self.peek(2).kind, TokenKind::Or | TokenKind::OrOr)))
        {
            self.bump();
            let is_move = self.eat_kw(Kw::Move);
            let mut cl = self.parse_closure_expr(is_move, allow_struct)?;
            if let ExprKind::Closure {
                is_move: cl_move,
                params,
                ret,
                body,
            } = cl.kind
            {
                let bspan = body.span;
                let async_body = match body.kind {
                    ExprKind::Block { block, .. } => *block,
                    _ => Block {
                        stmts: Vec::new(),
                        tail: Some(body),
                        span: bspan,
                    },
                };
                let async_expr = Expr {
                    kind: ExprKind::Async(Box::new(AsyncExpr {
                        is_move: cl_move,
                        ret,
                        body: async_body,
                        capture_all_locals: true,
                    })),
                    span: bspan,
                };
                cl = Expr {
                    kind: ExprKind::Closure {
                        is_move: cl_move,
                        params,
                        ret: None,
                        body: Box::new(async_expr),
                    },
                    span: start.merge(bspan),
                };
            }
            return Ok(cl);
        }

        // Labeled block / loop / while / for: `'label: loop { ... }`.
        if let TokenKind::Lifetime(lbl) = self.cur().kind.clone()
            && self.peek(1).kind == TokenKind::Colon
        {
            self.bump();
            self.bump();
            return self.parse_labeled_expr(lbl, start);
        }

        match self.cur().kind.clone() {
            TokenKind::IntLit { value, suffix, .. } => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::IntLit {
                        value: IntLitVal::new(value),
                        suffix,
                    },
                    span: start,
                })
            }
            TokenKind::FloatLit { value, suffix, raw } => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::FloatLit(Box::new(FloatLitExpr { value, suffix, raw })),
                    span: start,
                })
            }
            TokenKind::UnknownSuffixedLit(raw) => {
                self.bump();
                Err(RustError::new(
                    Phase::Parse,
                    start,
                    format!("unknown numeric suffix in literal `{raw}`"),
                ))
            }
            TokenKind::Kw(Kw::True) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::BoolLit(true),
                    span: start,
                })
            }
            TokenKind::Kw(Kw::False) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::BoolLit(false),
                    span: start,
                })
            }
            TokenKind::CharLit(c) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::CharLit(c),
                    span: start,
                })
            }
            TokenKind::ByteLit(b) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::ByteLit(b),
                    span: start,
                })
            }
            TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::StrLit(s),
                    span: start,
                })
            }
            TokenKind::ByteStrLit(b) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::ByteStrLit(b),
                    span: start,
                })
            }
            TokenKind::CStrLit(b) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::CStrLit(b),
                    span: start,
                })
            }
            TokenKind::LParen => {
                self.bump();
                if self.at(&TokenKind::RParen) {
                    let end = self.bump().span;
                    return Ok(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: start.merge(end),
                    });
                }
                let first_opt = if self.at(&TokenKind::Pound) {
                    self.parse_cfg_elem_expr()?
                } else {
                    Some(self.parse_expr()?)
                };
                if self.eat(&TokenKind::Comma) {
                    let mut elems = Vec::new();
                    if let Some(first) = first_opt {
                        elems.push(first);
                    }
                    while !self.at(&TokenKind::RParen) && !self.at_eof() {
                        let el_opt = if self.at(&TokenKind::Pound) {
                            self.parse_cfg_elem_expr()?
                        } else {
                            Some(self.parse_expr()?)
                        };
                        if let Some(el) = el_opt {
                            elems.push(el);
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let end = self.expect(&TokenKind::RParen)?;
                    return Ok(Expr {
                        kind: ExprKind::Tuple(elems),
                        span: start.merge(end),
                    });
                }
                let end = self.expect(&TokenKind::RParen)?;
                if let Some(first) = first_opt {
                    Ok(Expr {
                        kind: first.kind,
                        span: start.merge(end),
                    })
                } else {
                    Ok(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: start.merge(end),
                    })
                }
            }
            TokenKind::LBracket => {
                self.bump();
                if self.at(&TokenKind::RBracket) {
                    let end = self.bump().span;
                    return Ok(Expr {
                        kind: ExprKind::Array(Vec::new()),
                        span: start.merge(end),
                    });
                }
                let mut elems = Vec::new();
                let mut repeat_pair: Option<(Expr, Expr)> = None;
                while !self.at(&TokenKind::RBracket) && !self.at_eof() {
                    let elem_opt = self.parse_cfg_elem_expr()?;
                    if elems.is_empty() && self.eat(&TokenKind::Semi) {
                        let count = self.parse_expr()?;
                        if let Some(elem) = elem_opt {
                            repeat_pair = Some((elem, count));
                        }
                        break;
                    }
                    if let Some(elem) = elem_opt {
                        elems.push(elem);
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RBracket)?;
                if let Some((val, count)) = repeat_pair {
                    return Ok(Expr {
                        kind: ExprKind::ArrayRepeat {
                            value: Box::new(val),
                            count: Box::new(count),
                        },
                        span: start.merge(end),
                    });
                }
                Ok(Expr {
                    kind: ExprKind::Array(elems),
                    span: start.merge(end),
                })
            }
            TokenKind::LBrace => {
                let blk = self.parse_block()?;
                let sp = blk.span;
                Ok(Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(blk),
                    },
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::Const) if self.peek(1).kind == TokenKind::LBrace => {
                self.bump();
                let blk = self.parse_block()?;
                let sp = start.merge(blk.span);
                Ok(Expr {
                    kind: ExprKind::ConstBlock(Box::new(blk)),
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::Unsafe) => {
                self.bump();
                let blk = self.parse_block()?;
                let sp = start.merge(blk.span);
                Ok(Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: true,
                        block: Box::new(blk),
                    },
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::If) => self.parse_if_expr(),
            TokenKind::Kw(Kw::Match) => self.parse_match_expr(),
            TokenKind::Kw(Kw::Loop) => {
                self.bump();
                let body = self.parse_block()?;
                let sp = start.merge(body.span);
                Ok(Expr {
                    kind: ExprKind::Loop {
                        label: None,
                        body: Box::new(body),
                    },
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::While) => self.parse_while_expr(None, start),
            TokenKind::Kw(Kw::For) => self.parse_for_expr(None, start),
            TokenKind::Kw(Kw::Break) => {
                self.bump();
                let label = if let TokenKind::Lifetime(lbl) = self.cur().kind.clone() {
                    self.bump();
                    Some(lbl)
                } else {
                    None
                };
                let (value, end) =
                    if self.can_start_expr() && (allow_struct || !self.at(&TokenKind::LBrace)) {
                        let e = self.parse_expr_with(allow_struct)?;
                        let sp = e.span;
                        (Some(Box::new(e)), sp)
                    } else {
                        (None, start)
                    };
                Ok(Expr {
                    kind: ExprKind::Break { label, value },
                    span: start.merge(end),
                })
            }
            TokenKind::Kw(Kw::Continue) => {
                self.bump();
                let (label, end) = if let TokenKind::Lifetime(lbl) = self.cur().kind.clone() {
                    let sp = self.bump().span;
                    (Some(lbl), sp)
                } else {
                    (None, start)
                };
                Ok(Expr {
                    kind: ExprKind::Continue { label },
                    span: start.merge(end),
                })
            }
            TokenKind::Kw(Kw::Return) => {
                self.bump();
                let (value, end) = if self.can_start_expr() {
                    let e = self.parse_expr_with(allow_struct)?;
                    let sp = e.span;
                    (Some(Box::new(e)), sp)
                } else {
                    (None, start)
                };
                Ok(Expr {
                    kind: ExprKind::Return { value },
                    span: start.merge(end),
                })
            }
            TokenKind::Or | TokenKind::OrOr => self.parse_closure_expr(false, allow_struct),
            TokenKind::Kw(Kw::Move)
                if matches!(self.peek(1).kind, TokenKind::Or | TokenKind::OrOr) =>
            {
                self.bump();
                self.parse_closure_expr(true, allow_struct)
            }
            _ if self.is_path_start() => self.parse_path_or_struct_or_macro(allow_struct),
            _ => Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected expression, found `{}`",
                    self.cur().kind.to_source_string()
                ),
            )),
        }
    }

    fn parse_labeled_expr(&mut self, label: String, start: Span) -> Result<Expr, RustError> {
        if self.at_kw(Kw::Loop) {
            self.bump();
            let body = self.parse_block()?;
            let sp = start.merge(body.span);
            Ok(Expr {
                kind: ExprKind::Loop {
                    label: Some(label),
                    body: Box::new(body),
                },
                span: sp,
            })
        } else if self.at_kw(Kw::While) {
            self.parse_while_expr(Some(label), start)
        } else if self.at_kw(Kw::For) {
            self.parse_for_expr(Some(label), start)
        } else if self.at(&TokenKind::LBrace) {
            let block = self.parse_block()?;
            let sp = start.merge(block.span);
            Ok(Expr {
                kind: ExprKind::Block {
                    label: Some(label),
                    is_unsafe: false,
                    block: Box::new(block),
                },
                span: sp,
            })
        } else {
            Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                "expected `loop`, `while`, `for`, or block after label",
            ))
        }
    }

    fn parse_if_expr(&mut self) -> Result<Expr, RustError> {
        let start = self.expect_kw(Kw::If)?;
        if self.eat_kw(Kw::Let) {
            let pat = self.parse_pat()?;
            self.expect(&TokenKind::Eq)?;
            let scrutinee = self.parse_pratt(5, false)?;
            if self.at(&TokenKind::AndAnd) {
                let let_span = start.merge(scrutinee.span);
                let let_expr = Expr {
                    kind: ExprKind::Let {
                        pat: Box::new(pat),
                        scrutinee: Box::new(scrutinee),
                    },
                    span: let_span,
                };
                let cond = self.parse_pratt_rhs(let_expr, 1, false)?;
                let then_blk = self.parse_block()?;
                let mut end = then_blk.span;
                let else_expr = if self.eat_kw(Kw::Else) {
                    let e = if self.at_kw(Kw::If) {
                        self.parse_if_expr()?
                    } else {
                        let b = self.parse_block()?;
                        let sp = b.span;
                        Expr {
                            kind: ExprKind::Block {
                                label: None,
                                is_unsafe: false,
                                block: Box::new(b),
                            },
                            span: sp,
                        }
                    };
                    end = e.span;
                    Some(Box::new(e))
                } else {
                    None
                };
                return Ok(Expr {
                    kind: ExprKind::If {
                        cond: Box::new(cond),
                        then_blk: Box::new(then_blk),
                        else_expr,
                    },
                    span: start.merge(end),
                });
            }
            let then_blk = self.parse_block()?;
            let mut end = then_blk.span;
            let else_expr = if self.eat_kw(Kw::Else) {
                let e = if self.at_kw(Kw::If) {
                    self.parse_if_expr()?
                } else {
                    let b = self.parse_block()?;
                    let sp = b.span;
                    Expr {
                        kind: ExprKind::Block {
                            label: None,
                            is_unsafe: false,
                            block: Box::new(b),
                        },
                        span: sp,
                    }
                };
                end = e.span;
                Some(Box::new(e))
            } else {
                None
            };
            return Ok(Expr {
                kind: ExprKind::IfLet(Box::new(IfLetExpr {
                    pat,
                    scrutinee: Box::new(scrutinee),
                    then_blk,
                    else_expr,
                })),
                span: start.merge(end),
            });
        }

        let cond = self.parse_expr_no_struct()?;
        let then_blk = self.parse_block()?;
        let mut end = then_blk.span;
        let else_expr = if self.eat_kw(Kw::Else) {
            let e = if self.at_kw(Kw::If) {
                self.parse_if_expr()?
            } else {
                let b = self.parse_block()?;
                let sp = b.span;
                Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(b),
                    },
                    span: sp,
                }
            };
            end = e.span;
            Some(Box::new(e))
        } else {
            None
        };
        Ok(Expr {
            kind: ExprKind::If {
                cond: Box::new(cond),
                then_blk: Box::new(then_blk),
                else_expr,
            },
            span: start.merge(end),
        })
    }

    fn parse_while_expr(&mut self, label: Option<String>, start: Span) -> Result<Expr, RustError> {
        self.expect_kw(Kw::While)?;
        if self.eat_kw(Kw::Let) {
            let pat = self.parse_pat()?;
            self.expect(&TokenKind::Eq)?;
            let scrutinee = self.parse_pratt(5, false)?;
            if self.at(&TokenKind::AndAnd) {
                let let_span = start.merge(scrutinee.span);
                let let_expr = Expr {
                    kind: ExprKind::Let {
                        pat: Box::new(pat),
                        scrutinee: Box::new(scrutinee),
                    },
                    span: let_span,
                };
                let cond = self.parse_pratt_rhs(let_expr, 1, false)?;
                let body = self.parse_block()?;
                let sp = start.merge(body.span);
                return Ok(Expr {
                    kind: ExprKind::While(Box::new(WhileExpr {
                        label,
                        cond: Box::new(cond),
                        body,
                    })),
                    span: sp,
                });
            }
            let body = self.parse_block()?;
            let sp = start.merge(body.span);
            return Ok(Expr {
                kind: ExprKind::WhileLet(Box::new(WhileLetExpr {
                    label,
                    pat,
                    scrutinee: Box::new(scrutinee),
                    body,
                })),
                span: sp,
            });
        }
        let cond = self.parse_expr_no_struct()?;
        let body = self.parse_block()?;
        let sp = start.merge(body.span);
        Ok(Expr {
            kind: ExprKind::While(Box::new(WhileExpr {
                label,
                cond: Box::new(cond),
                body,
            })),
            span: sp,
        })
    }

    fn parse_for_expr(&mut self, label: Option<String>, start: Span) -> Result<Expr, RustError> {
        self.expect_kw(Kw::For)?;
        let pat = self.parse_pat()?;
        self.expect_kw(Kw::In)?;
        let iter = self.parse_expr_no_struct()?;
        let body = self.parse_block()?;
        let sp = start.merge(body.span);
        Ok(Expr {
            kind: ExprKind::For(Box::new(ForExpr {
                label,
                pat,
                iter: Box::new(iter),
                body,
            })),
            span: sp,
        })
    }

    fn parse_match_expr(&mut self) -> Result<Expr, RustError> {
        let start = self.expect_kw(Kw::Match)?;
        let scrutinee = self.parse_expr_no_struct()?;
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let arm_attrs = self.parse_outer_attrs()?;
            let arm_enabled = !self.skip_macros && self.cfg.attrs_enabled(&arm_attrs);
            let prev_skip = self.skip_macros;
            if !arm_enabled {
                self.skip_macros = true;
            }
            let astart = self.cur().span;
            let arm_res = (|| -> Result<(Pat, Option<Expr>, Expr), RustError> {
                let pat = self.parse_pat()?;
                let guard = if self.eat_kw(Kw::If) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.expect(&TokenKind::FatArrow)?;
                let body = self.parse_expr_in_match_arm()?;
                Ok((pat, guard, body))
            })();
            self.skip_macros = prev_skip;
            let (pat, guard, body) = arm_res?;
            let block_like = is_block_like_expr(&body);
            let aend = body.span;
            if arm_enabled {
                arms.push(MatchArm {
                    pat,
                    guard,
                    body,
                    span: astart.merge(aend),
                });
            }
            if !self.eat(&TokenKind::Comma) && !block_like && !self.at(&TokenKind::RBrace) {
                return Err(RustError::new(
                    Phase::Parse,
                    self.cur().span,
                    "expected `,` or `}` after match arm",
                ));
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            span: start.merge(end),
        })
    }

    fn parse_closure_expr(&mut self, is_move: bool, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;
        let mut params = Vec::new();
        if self.eat(&TokenKind::OrOr) {
            // Zero-parameter closure `|| ...`.
        } else {
            self.expect(&TokenKind::Or)?;
            while !self.at(&TokenKind::Or) && !self.at_eof() {
                let pstart = self.cur().span;
                let pat = self.parse_pat_no_or()?;
                let mut pend = pat.span;
                let ty = if self.eat(&TokenKind::Colon) {
                    let t = self.parse_type()?;
                    pend = t.span;
                    Some(t)
                } else {
                    None
                };
                params.push(ClosureParam {
                    pat,
                    ty,
                    span: pstart.merge(pend),
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Or)?;
        }
        let (ret, body) = if self.eat(&TokenKind::Arrow) {
            let rty = self.parse_type()?;
            let blk = self.parse_block()?;
            let bspan = blk.span;
            (
                Some(Box::new(rty)),
                Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(blk),
                    },
                    span: bspan,
                },
            )
        } else {
            (None, self.parse_expr_with(allow_struct)?)
        };
        let end = body.span;
        Ok(Expr {
            kind: ExprKind::Closure {
                is_move,
                params: params.into(),
                ret,
                body: Box::new(body),
            },
            span: start.merge(end),
        })
    }

    fn parse_path_or_struct_or_macro(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let (mut segs, mut pspan) = self.parse_simple_path()?;

        // Macro call `ident!(...)` or path-qualified `a::b::mac!(...)`.
        if self.at(&TokenKind::Bang) {
            self.bump();
            let (delim, arg_toks, grp_span) = self.parse_delim_group()?;
            let full_span = pspan.merge(grp_span);
            if self.skip_macros {
                return Ok(Expr {
                    kind: ExprKind::Tuple(Vec::new()),
                    span: full_span,
                });
            }
            let trimmed_len = if segs.first().is_some_and(String::is_empty) {
                segs.len().saturating_sub(1)
            } else {
                segs.len()
            };
            if trimmed_len >= 3
                && !Self::is_builtin_macro_path(&segs)
                && let Some(expanded) =
                    self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
            {
                if expanded.is_empty() {
                    return Ok(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: full_span,
                    });
                }
                let mut sub = self.sub_parser_for_proc_macro(expanded);
                return sub.parse_expr();
            }
            if let Some(def) = self.lookup_macro_path(&segs) {
                let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                if expanded.is_empty() {
                    return Ok(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: full_span,
                    });
                }
                let mut sub = self.sub_parser_for_macro(expanded, &def);
                return sub.parse_expr();
            }
            let mname = segs.last().map(String::as_str).unwrap_or("");
            if let Some(mut builtin) =
                self.eval_builtin_macro_expr(mname, arg_toks.clone(), full_span)?
            {
                if let ExprKind::InlineAsm(ia) = &mut builtin.kind {
                    ia.brace_delim = delim == Delim::Brace;
                }
                return Ok(builtin);
            }
            if let Some(expanded) = self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)? {
                if expanded.is_empty() {
                    return Ok(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: full_span,
                    });
                }
                let mut sub = self.sub_parser_for_proc_macro(expanded);
                return sub.parse_expr();
            }
            return Err(RustError::new(
                Phase::Macro,
                full_span,
                format!("unknown macro `{}!`", segs.join("::")),
            ));
        }

        // Turbofish path segments: `Option::<i32>::Some`, `Pair::<i32>::new::<u8>`, `size_of::<T>`.
        let mut parent_ty_args: Vec<GenericArg> = Vec::new();
        let mut ty_args: Vec<GenericArg> = Vec::new();
        while self.at(&TokenKind::ColonColon)
            && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
        {
            let turbo = self.parse_turbofish()?;
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            pspan = pspan.merge(end);
            if self.at(&TokenKind::ColonColon)
                && !matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                && matches!(
                    self.peek(1).kind,
                    TokenKind::Ident(_)
                        | TokenKind::Kw(Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate)
                )
            {
                parent_ty_args = turbo;
                self.bump(); // `::`
                let (next_seg, nspan) = self.expect_path_seg()?;
                segs.push(next_seg);
                pspan = pspan.merge(nspan);
                while self.at(&TokenKind::ColonColon)
                    && !matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    self.bump();
                    let (more, mspan) = self.expect_path_seg()?;
                    segs.push(more);
                    pspan = pspan.merge(mspan);
                }
            } else {
                ty_args = turbo;
                break;
            }
        }

        // Struct / struct-variant literal `Point { x: 1, y, ..base }` or `Pair::<i32> { a: 1, b: 2 }`.
        if allow_struct && self.at(&TokenKind::LBrace) && self.looks_like_struct_lit() {
            return self.parse_struct_lit_after_path(segs, parent_ty_args, ty_args, pspan);
        }

        Ok(Expr {
            kind: ExprKind::Path {
                segs,
                args: PathArgs::new(parent_ty_args, ty_args),
            },
            span: pspan,
        })
    }

    fn parse_struct_lit_after_path(
        &mut self,
        segs: Vec<String>,
        parent_ty_args: Vec<GenericArg>,
        ty_args: Vec<GenericArg>,
        pspan: Span,
    ) -> Result<Expr, RustError> {
        self.bump(); // `{`
        let mut fields = Vec::new();
        let mut base = None;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let fattrs = self.parse_outer_attrs()?;
            if self.eat(&TokenKind::DotDot) {
                if !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Comma) {
                    base = Some(Box::new(self.parse_expr()?));
                }
                let _ = self.eat(&TokenKind::Comma);
                break;
            }
            let (fname, fspan) = if let TokenKind::IntLit {
                value,
                suffix: None,
                ..
            } = &self.cur().kind
            {
                let v = *value;
                let sp = self.bump().span;
                (format!("{v}"), sp)
            } else {
                self.expect_ident()?
            };
            let val = if self.eat(&TokenKind::Colon) {
                self.parse_expr()?
            } else {
                Expr {
                    kind: ExprKind::Path {
                        segs: vec![fname.clone()],
                        args: PathArgs::EMPTY,
                    },
                    span: fspan,
                }
            };
            if self.cfg.attrs_enabled(&fattrs) {
                fields.push((fname, val));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        let lit_ty_args = if !parent_ty_args.is_empty() {
            parent_ty_args
        } else {
            ty_args
        };
        Ok(Expr {
            kind: ExprKind::StructLit(Box::new(StructLitExpr {
                path: segs,
                ty_args: lit_ty_args,
                fields,
                base,
            })),
            span: pspan.merge(end),
        })
    }

    fn looks_like_struct_lit(&self) -> bool {
        debug_assert!(self.at(&TokenKind::LBrace));
        let mut idx = 1usize;
        while self.peek(idx).kind == TokenKind::Pound
            && self.peek(idx + 1).kind == TokenKind::LBracket
        {
            idx += 2;
            let mut depth = 1usize;
            while depth > 0 {
                match self.peek(idx).kind {
                    TokenKind::LBracket => depth += 1,
                    TokenKind::RBracket => depth -= 1,
                    TokenKind::Eof => return false,
                    _ => {}
                }
                idx += 1;
            }
        }
        match &self.peek(idx).kind {
            TokenKind::RBrace | TokenKind::DotDot => true,
            TokenKind::Ident(_) => matches!(
                self.peek(idx + 1).kind,
                TokenKind::Colon | TokenKind::Comma | TokenKind::RBrace
            ),
            TokenKind::IntLit { suffix: None, .. } => self.peek(idx + 1).kind == TokenKind::Colon,
            _ => false,
        }
    }

    fn can_start_expr(&self) -> bool {
        matches!(
            self.cur().kind,
            TokenKind::IntLit { .. }
                | TokenKind::FloatLit { .. }
                | TokenKind::CharLit(_)
                | TokenKind::ByteLit(_)
                | TokenKind::StrLit(_)
                | TokenKind::RawStrLit(_, _)
                | TokenKind::ByteStrLit(_)
                | TokenKind::CStrLit(_)
                | TokenKind::Ident(_)
                | TokenKind::Lifetime(_)
                | TokenKind::ColonColon
                | TokenKind::Lt
                | TokenKind::Shl
                | TokenKind::Pound
                | TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace
                | TokenKind::Minus
                | TokenKind::Bang
                | TokenKind::Star
                | TokenKind::And
                | TokenKind::AndAnd
                | TokenKind::Or
                | TokenKind::OrOr
                | TokenKind::DotDot
                | TokenKind::DotDotEq
                | TokenKind::FragOpen(FragGroup::Expr | FragGroup::Ty)
                | TokenKind::Kw(
                    Kw::True
                        | Kw::False
                        | Kw::Move
                        | Kw::SelfLower
                        | Kw::SelfUpper
                        | Kw::Super
                        | Kw::Crate
                        | Kw::If
                        | Kw::Match
                        | Kw::Loop
                        | Kw::While
                        | Kw::For
                        | Kw::Break
                        | Kw::Continue
                        | Kw::Return
                        | Kw::Unsafe
                        | Kw::Const
                )
        )
    }

    pub(crate) fn wrap_gen_body(&self, blk: Block, span: Span, buf_name: String) -> Expr {
        let init_buf = Expr {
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
        };
        let let_stmt = Stmt {
            kind: StmtKind::Let(Box::new(LetStmt {
                pat: Pat {
                    kind: PatKind::Ident {
                        is_mut: true,
                        by_ref: false,
                        name: buf_name.clone(),
                        subpat: None,
                    },
                    span,
                },
                ty: None,
                init: Some(init_buf),
                else_blk: None,
            })),
            span,
        };
        let run_stmt = Stmt {
            kind: StmtKind::Expr {
                expr: Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(blk),
                    },
                    span,
                },
                has_semi: true,
            },
            span,
        };
        let tail = Expr {
            kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                receiver: Box::new(Expr {
                    kind: ExprKind::Path {
                        segs: vec![buf_name],
                        args: PathArgs::EMPTY,
                    },
                    span,
                }),
                method: String::from("into_iter"),
                ty_args: Vec::new(),
                args: Vec::new(),
            })),
            span,
        };
        Expr {
            kind: ExprKind::Block {
                label: None,
                is_unsafe: false,
                block: Box::new(Block {
                    stmts: vec![let_stmt, run_stmt],
                    tail: Some(Box::new(tail)),
                    span,
                }),
            },
            span,
        }
    }
}

fn is_block_like_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Block { .. }
        | ExprKind::ConstBlock(_)
        | ExprKind::If { .. }
        | ExprKind::IfLet(_)
        | ExprKind::Match { .. }
        | ExprKind::Loop { .. }
        | ExprKind::While(_)
        | ExprKind::WhileLet(_)
        | ExprKind::For(_) => true,
        ExprKind::InlineAsm(ia) => ia.brace_delim,
        _ => false,
    }
}
