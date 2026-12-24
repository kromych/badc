//! Statement, block, and Pratt expression parsing with Rust operator precedence,
//! `no_struct_lit` tracking, and statement/expression macro expansion.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use super::expand::Invoked;
use super::path::PathStyle;
use super::scan::scan_items;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::macro_names::Local;
use crate::rust::span::Span;
use crate::rust::token::{Delim, FragGroup, Kw, TokenKind};

/// The statements of a block and, apart from them, the items that it declares.
#[derive(Default)]
struct BlockBody {
    stmts: Vec<Stmt>,
    items: Vec<Item>,
    /// An item follows the last statement.
    ends_with_item: bool,
}

impl BlockBody {
    fn push(&mut self, kind: StmtKind, span: Span) {
        self.stmts.push(Stmt { kind, span });
        self.ends_with_item = false;
    }

    fn push_items(&mut self, items: Vec<Item>) {
        self.ends_with_item |= !items.is_empty();
        self.items.extend(items);
    }

    /// Puts a `;` after the last of the statements from `first` on.
    fn end_with_semi(&mut self, first: usize) {
        if !self.ends_with_item
            && let Some(last) = self.stmts[first..].last_mut()
            && let StmtKind::Expr { has_semi, .. } = &mut last.kind
        {
            *has_semi = true;
        }
    }

    /// Removes the last expression without `;`, which is the value of the block.
    fn take_value(&mut self) -> Option<Box<Expr>> {
        let is_value = |st: &mut Stmt| {
            let kind = &st.kind;
            matches!(kind, StmtKind::Expr { has_semi, .. } if !has_semi)
        };
        if self.ends_with_item {
            return None;
        }
        match self.stmts.pop_if(is_value)?.kind {
            StmtKind::Expr { expr, .. } => Some(Box::new(expr)),
            StmtKind::Let(_) => None,
        }
    }
}

impl<'a> Parser<'a> {
    pub(crate) fn parse_block(&mut self) -> Result<Block, RustError> {
        let start = self.expect(&TokenKind::LBrace)?;
        self.enter_nesting(start)?;
        let outer = self.place.clone();
        self.enter_block();
        let res = self.parse_block_body(start);
        self.place = outer;
        self.leave_nesting();
        res
    }

    fn parse_block_body(&mut self, start: Span) -> Result<Block, RustError> {
        let _ = self.parse_inner_attrs()?;
        let outer = self.blocks.borrow().len();
        let mut body = BlockBody::default();
        self.parse_stmts(&mut body)?;
        let end = self.expect(&TokenKind::RBrace)?;
        let tail = body.take_value();
        // The items of a disabled block do not exist.
        let items = (!body.items.is_empty() && !self.skip_macros).then(BlockId::fresh);
        if let Some(id) = items {
            let mut blocks = self.blocks.borrow_mut();
            let inner = blocks.split_off(outer);
            blocks.push(BlockItems {
                id,
                items: body.items,
                blocks: inner,
            });
        }
        Ok(Block {
            stmts: body.stmts,
            tail,
            items,
            span: start.merge(end),
        })
    }

    /// Declares the macros, imports, and modules of the block or expansion that starts here: all
    /// of its statements see them.
    fn enter_block(&mut self) {
        if self.skip_macros {
            return;
        }
        let start = self.pos;
        let (mut items, mut attrs) = (Vec::new(), None);
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let at = self.pos;
            if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
                attrs.get_or_insert(at);
                self.pos += 1;
                self.skip_delimited_group();
                continue;
            }
            let next = &self.peek(1).kind;
            let is_item = match self.cur().kind {
                // `use<'a>` is a part of a type.
                TokenKind::Kw(Kw::Use) => *next != TokenKind::Lt,
                TokenKind::Kw(Kw::Mod) => matches!(next, TokenKind::Ident(_)),
                TokenKind::Kw(Kw::Extern) => *next == TokenKind::Kw(Kw::Crate),
                _ => self.at_decl_macro(),
            };
            if is_item {
                items.push(attrs.unwrap_or(at));
            }
            if !self.at_kw(Kw::Pub) {
                attrs = None;
            }
            match self.cur().kind.is_open_delim() {
                Some(_) => self.skip_delimited_group(),
                None => self.pos += 1,
            }
        }
        self.pos = start;
        if !items.is_empty() {
            self.place.module = self.env.names.borrow_mut().block(self.place.module);
            self.place.dirs = Rc::new(self.place.dirs.body());
            scan_items(self, &items);
        }
    }

    /// Parses statements up to the end of the block or of an expansion.
    fn parse_stmts(&mut self, body: &mut BlockBody) -> Result<(), RustError> {
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            if self.eat(&TokenKind::Semi) {
                continue;
            }
            let first = self.pos;
            let attrs = self.parse_outer_attrs()?;
            if self.at_macro_rules() || self.is_stmt_item_start() {
                let items = self.parse_items_with_attrs(attrs, first)?;
                body.push_items(items);
                continue;
            }
            let is_enabled = !self.skip_macros && self.env.cfg.attrs_enabled(&attrs);
            let before = (body.stmts.len(), body.ends_with_item);
            let outer = core::mem::replace(&mut self.skip_macros, !is_enabled);
            let parsed = self.parse_stmt(body);
            self.skip_macros = outer;
            parsed?;
            if !is_enabled {
                body.stmts.truncate(before.0);
                body.ends_with_item = before.1;
            }
        }
        Ok(())
    }

    fn parse_stmt(&mut self, body: &mut BlockBody) -> Result<(), RustError> {
        if self.at_kw(Kw::Let) || self.at_super_let() {
            let stmt = self.parse_let_stmt(true)?;
            body.push(stmt.kind, stmt.span);
            return Ok(());
        }
        if self.at_macro_call() && self.parse_macro_stmt(body)? {
            return Ok(());
        }
        let expr = self.parse_expr_in_block()?;
        let has_semi = self.eat(&TokenKind::Semi);
        let is_last = self.at(&TokenKind::RBrace) || self.at_eof();
        if !has_semi && !is_last && !is_block_like_expr(&expr) {
            return Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected `;` or `}}` after expression, found `{}`",
                    self.cur().kind.to_source_string()
                ),
            ));
        }
        let span = expr.span;
        body.push(StmtKind::Expr { expr, has_semi }, span);
        Ok(())
    }

    /// Parses a macro invocation that is a statement. Returns false, at its start, if it is
    /// only the first operand of an expression.
    fn parse_macro_stmt(&mut self, body: &mut BlockBody) -> Result<bool, RustError> {
        let save = self.pos;
        let (segs, start) = self.parse_simple_path()?;
        self.expect(&TokenKind::Bang)?;
        let (delim, args, end) = self.parse_delim_group()?;
        let has_braces = delim == Delim::Brace;
        let is_last = self.at(&TokenKind::RBrace);
        let is_stmt = match self.cur().kind {
            TokenKind::Dot | TokenKind::Question => false,
            TokenKind::Semi | TokenKind::Eof => true,
            _ => has_braces || is_last,
        };
        if !is_stmt {
            self.pos = save;
            return Ok(false);
        }
        if self.skip_macros {
            return Ok(true);
        }
        let span = start.merge(end);
        let first = body.stmts.len();
        let value = match self.invoke_macro(&segs, args, span)? {
            Invoked::Std(name, args) => Some(self.eval_std_macro(name, args, span)?),
            // Without braces, the last one is an expression.
            Invoked::Expansion(sub) if is_last && !has_braces => {
                sub.parse_optional_expansion(&segs)?
            }
            Invoked::Expansion(mut sub) => {
                sub.enter_block();
                sub.parse_stmts(body)?;
                (self.place.text, self.place.module) = (sub.place.text, sub.place.module);
                None
            }
        };
        if let Some(expr) = value {
            let (span, has_semi) = (expr.span, false);
            body.push(StmtKind::Expr { expr, has_semi }, span);
        }
        if self.eat(&TokenKind::Semi) {
            body.end_with_semi(first);
        }
        Ok(true)
    }

    /// Parse a single statement fragment for `macro_rules!` `$s:stmt` probing
    /// (does not consume a trailing `;`).
    pub(crate) fn parse_stmt_fragment(&mut self) -> Result<(), RustError> {
        self.parse_outer_attrs()?;
        if self.at_kw(Kw::Let) || self.at_super_let() {
            self.parse_let_stmt(false)?;
        } else if self.is_stmt_item_start() {
            self.skip_item()?;
        } else {
            self.parse_expr_in_block()?;
        }
        Ok(())
    }

    fn at_super_let(&self) -> bool {
        self.at_kw(Kw::Super) && self.peek(1).kind == TokenKind::Kw(Kw::Let)
    }

    fn parse_let_stmt(&mut self, require_semi: bool) -> Result<Stmt, RustError> {
        let is_super = self.eat_kw(Kw::Super);
        let start = self.expect_kw(Kw::Let)?;
        let (pat, bound) = self.parse_binding_pat()?;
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
        self.declare(bound);
        let end = if require_semi {
            self.expect(&TokenKind::Semi)?
        } else {
            self.prev_span()
        };
        Ok(Stmt {
            kind: StmtKind::Let(Box::new(LetStmt {
                pat,
                ty,
                init,
                else_blk,
                is_super,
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
            let (pat, bound) = self.parse_binding_pat()?;
            self.expect(&TokenKind::Eq)?;
            let scrutinee = self.parse_pratt(5, allow_struct)?;
            // The variables are in scope up to the end of the `if`, `while`, or match arm.
            self.declare(bound);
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
                let ty = self.parse_type_no_bare_plus()?;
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
                let qspan = self.prev_span();
                let span = base.span.merge(qspan);
                base = Expr {
                    kind: ExprKind::Try(Box::new(base)),
                    span,
                };
                continue;
            }
            if self.eat(&TokenKind::LParen) {
                let (args, end) = self.parse_expr_list(&TokenKind::RParen)?;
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
                let ty_args = self.parse_segment_args(PathStyle::Expr)?;
                if self.eat(&TokenKind::LParen) {
                    let (args, end) = self.parse_expr_list(&TokenKind::RParen)?;
                    let span = base.span.merge(end);
                    base = Expr {
                        kind: ExprKind::MethodCall(Box::new(MethodCallExpr {
                            receiver: Box::new(base),
                            method: name,
                            span: fspan.merge(end),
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

    /// The expressions separated by commas up to `close`, and the place of `close`.
    fn parse_expr_list(&mut self, close: &TokenKind) -> Result<(Vec<Expr>, Span), RustError> {
        let mut list = Vec::new();
        while !self.at(close) && !self.at_eof() {
            list.extend(self.parse_elem_expr()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok((list, self.expect(close)?))
    }

    /// Parses an element of a list of expressions: `None` if `#[cfg]` disables it.
    pub(super) fn parse_elem_expr(&mut self) -> Result<Option<Expr>, RustError> {
        // The attributes of a substituted `$e:expr` apply to the element.
        let mut depth = 0;
        while self.peek(depth).kind == TokenKind::FragOpen(FragGroup::Expr) {
            depth += 1;
        }
        if depth > 0 && self.peek(depth).kind == TokenKind::Pound {
            self.bump();
            let elem = self.parse_elem_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(elem);
        }
        let attrs = self.parse_outer_attrs()?;
        if !self.env.cfg.attrs_enabled(&attrs) {
            let outer = core::mem::replace(&mut self.skip_macros, true);
            let skipped = self.parse_expr();
            self.skip_macros = outer;
            return skipped.map(|_| None);
        }
        if !self.skip_macros && self.at_macro_call() {
            let save = self.pos;
            let (segs, start) = self.parse_simple_path()?;
            self.expect(&TokenKind::Bang)?;
            let (_, args, end) = self.parse_delim_group()?;
            let is_whole = matches!(
                self.cur().kind,
                TokenKind::Comma
                    | TokenKind::Semi
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::Eof
                    | TokenKind::FragClose(FragGroup::Expr)
            );
            if is_whole {
                let span = start.merge(end);
                let elem = match self.invoke_macro(&segs, args, span)? {
                    Invoked::Std(name, args) => Some(self.eval_std_macro(name, args, span)?),
                    Invoked::Expansion(sub) => sub.parse_optional_expansion(&segs)?,
                };
                return Ok(elem.map(|e| e.with_attrs(attrs)));
            }
            self.pos = save;
        }
        Ok(Some(self.parse_expr()?.with_attrs(attrs)))
    }

    /// Parses an expansion in the place of an expression that `#[cfg]` can disable.
    fn parse_optional_expansion(self, segs: &[String]) -> Result<Option<Expr>, RustError> {
        self.parse_expansion(segs, Self::parse_elem_expr)
    }

    /// Skips an expression in the place of a statement. Returns whether it needs no `;`.
    pub(super) fn skip_stmt_expr(&mut self) -> Result<bool, RustError> {
        Ok(is_block_like_expr(&self.parse_expr_in_block()?))
    }

    fn parse_primary_expr(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;

        // Synthetic invisible fragment wrapper from `macro_rules!` `$x:expr`.
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            let e = self.parse_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(e);
        }

        if self.at(&TokenKind::FragOpen(FragGroup::Ty)) {
            return Err(self.misplaced_type("expression"));
        }

        // Optional outer attributes on expressions (e.g. `#[allow(...)] { ... }`).
        if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let attrs = self.parse_outer_attrs()?;
            return Ok(self.parse_primary_expr(allow_struct)?.with_attrs(attrs));
        }

        if let Some(q) = self.parse_qualified_expr()? {
            return Ok(Expr {
                kind: ExprKind::QualifiedPath(q),
                span: start.merge(self.prev_span()),
            });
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
                                args: PathArgs::new(
                                    [TypeExprKind::Never, TypeExprKind::Infer]
                                        .map(|kind| GenericArg::Type(TypeExpr { kind, span: sp }))
                                        .into(),
                                    Vec::new(),
                                ),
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
                    span: sp,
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
                attrs,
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
                        items: None,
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
                        attrs,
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
        if matches!(self.cur().kind, TokenKind::Lifetime(_))
            && self.peek(1).kind == TokenKind::Colon
        {
            return self.parse_labeled_expr(start);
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
                let first = self.parse_elem_expr()?;
                if self.eat(&TokenKind::Comma) {
                    let (rest, end) = self.parse_expr_list(&TokenKind::RParen)?;
                    return Ok(Expr {
                        kind: ExprKind::Tuple(first.into_iter().chain(rest).collect()),
                        span: start.merge(end),
                    });
                }
                let span = start.merge(self.expect(&TokenKind::RParen)?);
                match first {
                    Some(first) => Ok(Expr {
                        kind: first.kind,
                        span,
                    }),
                    None => Err(RustError::new(
                        Phase::Parse,
                        span,
                        "removing an expression is not supported in this position",
                    )),
                }
            }
            TokenKind::LBracket => {
                self.bump();
                let mut elems = Vec::new();
                if !self.at(&TokenKind::RBracket) {
                    let first = self.parse_elem_expr()?;
                    if self.eat(&TokenKind::Semi) {
                        let count = self.parse_expr()?;
                        let end = self.expect(&TokenKind::RBracket)?;
                        let span = start.merge(end);
                        let Some(value) = first else {
                            let msg = "removing an expression is not supported in this position";
                            return Err(RustError::new(Phase::Parse, span, msg));
                        };
                        return Ok(Expr {
                            kind: ExprKind::ArrayRepeat {
                                value: Box::new(value),
                                count: Box::new(count),
                            },
                            span,
                        });
                    }
                    elems.extend(first);
                    if !self.at(&TokenKind::RBracket) {
                        self.expect(&TokenKind::Comma)?;
                    }
                }
                let (rest, end) = self.parse_expr_list(&TokenKind::RBracket)?;
                elems.extend(rest);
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
                let label = self.eat_label();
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
                let label = self.eat_label();
                Ok(Expr {
                    kind: ExprKind::Continue { label },
                    span: start.merge(self.prev_span()),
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

    /// The label after `break` or `continue`.
    fn eat_label(&mut self) -> Option<String> {
        let TokenKind::Lifetime(name) = &self.cur().kind else {
            return None;
        };
        let label = self.label(name, self.cur().context);
        self.pos += 1;
        Some(label)
    }

    /// `'label: loop { ... }` and the like.
    fn parse_labeled_expr(&mut self, start: Span) -> Result<Expr, RustError> {
        let outer = self.place.text.clone();
        let label = self.bump();
        let TokenKind::Lifetime(name) = &label.kind else {
            return self.parse_expr();
        };
        let label = self.declare_label(name, label.context);
        self.expect(&TokenKind::Colon)?;
        let kind = match self.cur().kind {
            TokenKind::Kw(Kw::Loop) => {
                self.bump();
                let body = Box::new(self.parse_block()?);
                let label = Some(label);
                ExprKind::Loop { label, body }
            }
            TokenKind::Kw(Kw::While) => self.parse_while_expr(Some(label), start)?.kind,
            TokenKind::Kw(Kw::For) => self.parse_for_expr(Some(label), start)?.kind,
            TokenKind::LBrace => ExprKind::Block {
                label: Some(label),
                is_unsafe: false,
                block: Box::new(self.parse_block()?),
            },
            _ => {
                let message = "expected `loop`, `while`, `for`, or block after label";
                return Err(RustError::new(Phase::Parse, self.cur().span, message));
            }
        };
        self.place.text = outer;
        let span = start.merge(self.prev_span());
        Ok(Expr { kind, span })
    }

    /// A pattern and the variables that it binds, which are not in scope yet.
    fn parse_binding_pat(&mut self) -> Result<(Pat, Vec<Local>), RustError> {
        let outer = core::mem::take(&mut self.bound);
        let pat = self.parse_pat();
        let bound = core::mem::replace(&mut self.bound, outer);
        Ok((pat?, bound))
    }

    fn parse_if_expr(&mut self) -> Result<Expr, RustError> {
        let start = self.expect_kw(Kw::If)?;
        let outer = self.place.text.clone();
        let cond = self.parse_expr_no_struct()?;
        let then_blk = self.parse_block()?;
        self.place.text = outer;
        let else_expr = match self.eat_kw(Kw::Else) {
            true if self.at_kw(Kw::If) => Some(self.parse_if_expr()?),
            true => {
                let block = Box::new(self.parse_block()?);
                let span = block.span;
                let (label, is_unsafe) = (None, false);
                let kind = ExprKind::Block {
                    label,
                    is_unsafe,
                    block,
                };
                Some(Expr { kind, span })
            }
            false => None,
        };
        let else_expr = else_expr.map(Box::new);
        let kind = match cond.kind {
            ExprKind::Let { pat, scrutinee } => ExprKind::IfLet(Box::new(IfLetExpr {
                pat: *pat,
                scrutinee,
                then_blk,
                else_expr,
            })),
            _ => ExprKind::If {
                cond: Box::new(cond),
                then_blk: Box::new(then_blk),
                else_expr,
            },
        };
        let span = start.merge(self.prev_span());
        Ok(Expr { kind, span })
    }

    fn parse_while_expr(&mut self, label: Option<String>, start: Span) -> Result<Expr, RustError> {
        self.expect_kw(Kw::While)?;
        let outer = self.place.text.clone();
        let cond = self.parse_expr_no_struct()?;
        let body = self.parse_block()?;
        self.place.text = outer;
        let kind = match cond.kind {
            ExprKind::Let { pat, scrutinee } => ExprKind::WhileLet(Box::new(WhileLetExpr {
                label,
                pat: *pat,
                scrutinee,
                body,
            })),
            _ => ExprKind::While(Box::new(WhileExpr {
                label,
                cond: Box::new(cond),
                body,
            })),
        };
        let span = start.merge(self.prev_span());
        Ok(Expr { kind, span })
    }

    fn parse_for_expr(&mut self, label: Option<String>, start: Span) -> Result<Expr, RustError> {
        self.expect_kw(Kw::For)?;
        let (pat, bound) = self.parse_binding_pat()?;
        self.expect_kw(Kw::In)?;
        let iter = Box::new(self.parse_expr_no_struct()?);
        let outer = self.place.text.clone();
        self.declare(bound);
        let body = self.parse_block()?;
        self.place.text = outer;
        let kind = ExprKind::For(Box::new(ForExpr {
            label,
            pat,
            iter,
            body,
        }));
        let span = start.merge(self.prev_span());
        Ok(Expr { kind, span })
    }

    fn parse_match_expr(&mut self) -> Result<Expr, RustError> {
        let start = self.expect_kw(Kw::Match)?;
        let scrutinee = self.parse_expr_no_struct()?;
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let arm_attrs = self.parse_outer_attrs()?;
            let arm_enabled = !self.skip_macros && self.env.cfg.attrs_enabled(&arm_attrs);
            let prev_skip = self.skip_macros;
            if !arm_enabled {
                self.skip_macros = true;
            }
            let astart = self.cur().span;
            let outer = self.place.text.clone();
            let arm_res = (|| -> Result<(Pat, Option<Expr>, Expr), RustError> {
                let (pat, bound) = self.parse_binding_pat()?;
                self.declare(bound);
                let guard = if self.eat_kw(Kw::If) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.expect(&TokenKind::FatArrow)?;
                let body = self.parse_expr_in_match_arm()?;
                Ok((pat, guard, body))
            })();
            self.place.text = outer;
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
        let outer = (self.place.text.clone(), core::mem::take(&mut self.bound));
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
        self.declare_bound();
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
        (self.place.text, self.bound) = outer;
        let end = body.span;
        Ok(Expr {
            kind: ExprKind::Closure {
                attrs: ThinVec::default(),
                is_move,
                params: params.into(),
                ret,
                body: Box::new(body),
            },
            span: start.merge(end),
        })
    }

    fn parse_path_or_struct_or_macro(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let context = self.cur().context;
        let (mut segs, mut pspan) = self.parse_simple_path()?;

        if self.at(&TokenKind::Bang) && self.peek(1).kind.is_open_delim().is_some() {
            self.bump();
            let (_, args, end) = self.parse_delim_group()?;
            let span = pspan.merge(end);
            if self.skip_macros {
                let kind = ExprKind::Tuple(Vec::new());
                return Ok(Expr { kind, span });
            }
            return match self.invoke_macro(&segs, args, span)? {
                Invoked::Std(name, args) => self.eval_std_macro(name, args, span),
                Invoked::Expansion(sub) => sub.parse_expansion(&segs, Self::parse_expr),
            };
        }

        let args = self.parse_path_args(&mut segs)?;
        pspan = pspan.merge(self.prev_span());

        // Struct / struct-variant literal `Point { x: 1, y, ..base }` or `Pair::<i32> { a: 1, b: 2 }`.
        if allow_struct && self.at(&TokenKind::LBrace) && self.looks_like_struct_lit() {
            return self.parse_struct_lit_after_path(segs, args, pspan);
        }

        if let [name] = &mut segs[..] {
            *name = self.variable(name, context);
        }
        Ok(Expr {
            kind: ExprKind::Path { segs, args },
            span: pspan,
        })
    }

    fn parse_struct_lit_after_path(
        &mut self,
        segs: Vec<String>,
        args: PathArgs,
        pspan: Span,
    ) -> Result<Expr, RustError> {
        self.bump(); // `{`
        let mut fields = Vec::new();
        let mut base = None;
        let mut has_rest = false;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let fattrs = self.parse_outer_attrs()?;
            if self.eat(&TokenKind::DotDot) {
                has_rest = self.at(&TokenKind::RBrace);
                if !has_rest {
                    base = Some(Box::new(self.parse_expr()?));
                }
                if self.at(&TokenKind::Comma) {
                    let msg = "cannot use a comma after the base struct";
                    return Err(RustError::new(Phase::Parse, self.cur().span, msg));
                }
                break;
            }
            let context = self.cur().context;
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
                        segs: vec![self.variable(&fname, context)],
                        args: PathArgs::EMPTY,
                    },
                    span: fspan,
                }
            };
            if self.env.cfg.attrs_enabled(&fattrs) {
                fields.push((fname, val));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::StructLit(Box::new(StructLitExpr {
                path: segs,
                ty_args: args.into_adt_args(),
                fields,
                base,
                has_rest,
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
                is_super: false,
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
                span,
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
                    items: None,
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
        _ => false,
    }
}
