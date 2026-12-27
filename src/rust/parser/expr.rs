//! Statement, block, and Pratt expression parsing with Rust operator precedence,
//! `no_struct_lit` tracking, and statement/expression macro expansion.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use super::expand::{CallSite, Invoked};
use super::item::{self, move_param};
use super::path::PathStyle;
use super::scan::scan_items;
use crate::rust::ast::*;
use crate::rust::builtin_attrs::Form;
use crate::rust::cursor::Mark;
use crate::rust::diag::{Phase, RustError};
use crate::rust::macro_names::Local;
use crate::rust::span::{Edition, Span};
use crate::rust::token::{Delim, FragGroup, Kw, TokenKind};
use crate::rust::unstable::Unstable;

/// The precedence of the comparison operators, of which none can follow another one.
const COMPARISON: u8 = 5;

const OR_IN_CHAIN: &str = "`||` operators are not supported in let chain conditions";

/// The statements of a block and, apart from them, the items that it declares.
#[derive(Default)]
struct BlockBody {
    stmts: Vec<Stmt>,
    items: Vec<Item>,
    /// An item, or a macro invocation with a `;`, follows the last statement.
    is_after_last: bool,
}

impl BlockBody {
    fn push(&mut self, kind: StmtKind, span: Span) {
        self.stmts.push(Stmt { kind, span });
        self.is_after_last = false;
    }

    fn push_items(&mut self, items: Vec<Item>) {
        self.is_after_last |= !items.is_empty();
        self.items.extend(items);
    }

    /// Puts a `;` after the last of the statements from `first` on.
    fn end_with_semi(&mut self, first: usize) {
        if !self.is_after_last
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
        if self.is_after_last {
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
        let outer = self.place.clone();
        self.enter_block();
        let res = self.nested(|p| p.parse_block_body(start));
        self.place = outer;
        res
    }

    fn parse_block_body(&mut self, start: Span) -> Result<Block, RustError> {
        let attrs = self.parse_inner_attrs()?.into();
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
            attrs,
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
        let start = self.cursor.mark();
        let (mut items, mut attrs) = (Vec::new(), None);
        // Paths and imports name them. Other macros are only in scope behind their definitions.
        let mut has_names = false;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let at = self.cursor.mark();
            if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
                attrs.get_or_insert(at);
                self.cursor.skip(1);
                self.cursor.skip_group();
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
            has_names |= is_item || self.at_macro_rules() && attrs.is_some();
            if is_item || self.at_macro_rules() {
                items.push(attrs.unwrap_or(at));
            }
            if !self.at_kw(Kw::Pub) {
                attrs = None;
            }
            match self.cur().kind.is_open_delim() {
                Some(_) => self.cursor.skip_group(),
                None => self.cursor.skip(1),
            }
        }
        self.cursor.reset(start);
        if has_names {
            self.place.module = self.env.names.borrow_mut().block(self.place.module);
            self.place.dirs = Rc::new(self.place.dirs.body());
            let rules = scan_items(self, &items);
            self.rules.extend(rules);
        }
    }

    /// Parses statements up to the end of the block or of an expansion.
    fn parse_stmts(&mut self, body: &mut BlockBody) -> Result<(), RustError> {
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            if self.eat(&TokenKind::Semi) {
                continue;
            }
            let first = self.cursor.mark();
            // A substituted statement has no `;`.
            let needs_semi = !self.cursor.starts(FragGroup::Stmt);
            let attrs = self.parse_outer_attrs()?;
            if self.at_macro_rules() || self.is_stmt_item_start() {
                let items = self.parse_items_with_attrs(attrs, first)?;
                body.push_items(items);
                continue;
            }
            let form = match self.at_kw(Kw::Let) || self.at_super_let() {
                true => Form::Statement,
                false => self.form_of_expr(),
            };
            let is_enabled = !self.skip_macros && self.is_active(&attrs, form)?;
            let before = (body.stmts.len(), body.is_after_last);
            let outer = core::mem::replace(&mut self.skip_macros, !is_enabled);
            self.whole_expr = Some((self.cursor.mark(), attrs.first().map(|a| a.span)));
            let parsed = self.parse_stmt(body, needs_semi);
            self.skip_macros = outer;
            parsed?;
            if !is_enabled {
                body.stmts.truncate(before.0);
                body.is_after_last = before.1;
            }
        }
        Ok(())
    }

    fn parse_stmt(&mut self, body: &mut BlockBody, needs_semi: bool) -> Result<(), RustError> {
        if self.at_kw(Kw::Let) || self.at_super_let() {
            let stmt = self.parse_let_stmt(needs_semi)?;
            body.push(stmt.kind, stmt.span);
            return Ok(());
        }
        if self.at_macro_call() && self.parse_macro_stmt(body)? {
            return Ok(());
        }
        let outer = self.blocks.borrow().len();
        let (expr, ends_by) = self.parse_stmt_expr()?;
        let has_semi = self.eat(&TokenKind::Semi);
        let is_last = self.at(&TokenKind::RBrace) || self.at_eof();
        if !has_semi && !is_last && ends_by == EndsBy::Separator {
            return Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected `;` or `}}` after expression, found `{}`",
                    self.cur().kind.to_source_string()
                ),
            ));
        }
        if !self.is_enabled(expr.inner_attrs())? {
            self.blocks.borrow_mut().truncate(outer);
            return Ok(());
        }
        let span = expr.span;
        body.push(StmtKind::Expr { expr, has_semi }, span);
        Ok(())
    }

    /// Parses a macro invocation that is a statement. Returns false, at its start, if it is
    /// only the first operand of an expression.
    fn parse_macro_stmt(&mut self, body: &mut BlockBody) -> Result<bool, RustError> {
        let save = self.cursor.mark();
        let call = self.parse_macro_call()?;
        let has_braces = call.delim == Delim::Brace;
        let is_last = self.at(&TokenKind::RBrace);
        let is_stmt = match self.cur().kind {
            TokenKind::Dot | TokenKind::Question => false,
            TokenKind::Semi | TokenKind::Eof => true,
            _ => has_braces || is_last,
        };
        if !is_stmt {
            self.cursor.reset(save);
            return Ok(false);
        }
        if self.skip_macros {
            return Ok(true);
        }
        let first = body.stmts.len();
        let value = match self.invoke_macro(&call)? {
            Invoked::Std(name) => Some(self.eval_std_macro(name, call.args, call.site.span)?),
            // Without braces, the last one is an expression.
            Invoked::Expansion(sub) if is_last && !has_braces => {
                sub.parse_optional_expansion(&call.path)?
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
            body.is_after_last |= body.stmts.len() == first;
        }
        Ok(true)
    }

    /// Parse a single statement fragment for `macro_rules!` `$s:stmt` probing
    /// (does not consume a trailing `;`).
    pub(crate) fn parse_stmt_fragment(&mut self) -> Result<(), RustError> {
        self.parse_outer_attrs()?;
        if self.at_kw(Kw::Let) || self.at_super_let() {
            self.parse_let_stmt(false)?;
        } else if self.at_macro_rules() || self.is_stmt_item_start() {
            self.skip_item()?;
        } else {
            self.parse_stmt_expr()?;
        }
        Ok(())
    }

    fn at_super_let(&self) -> bool {
        self.at_kw(Kw::Super) && self.peek(1).kind == TokenKind::Kw(Kw::Let)
    }

    fn parse_let_stmt(&mut self, require_semi: bool) -> Result<Stmt, RustError> {
        if self.at_kw(Kw::Super) {
            self.gate(Unstable::SuperLet)?;
        }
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
            if self.at_kw(Kw::Else) {
                self.check_before_else(&init_expr)?;
            }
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

    /// Reports a value that cannot come before the `else` of a `let` (Reference,
    /// `statement.let.syntax`).
    fn check_before_else(&self, value: &Expr) -> Result<(), RustError> {
        let is_open = self.cursor.is_after(&TokenKind::RBrace);
        let (span, message) = match &value.kind {
            _ if is_open => (
                self.prev_span(),
                String::from(
                    "right curly brace `}` before `else` in a `let...else` statement not allowed",
                ),
            ),
            ExprKind::Binary { op, .. } if !self.cursor.is_after(&TokenKind::RParen) => {
                let op = match op {
                    BinOpKind::LogAnd => "&&",
                    BinOpKind::LogOr => "||",
                    _ => return Ok(()),
                };
                let message =
                    format!("a `{op}` expression cannot be directly assigned in `let...else`");
                (value.span, message)
            }
            _ => return Ok(()),
        };
        Err(RustError::new(Phase::Parse, span, message))
    }

    /// Reports an `else` after the loop that `what` begins.
    fn expect_no_else(&self, what: &str) -> Result<(), RustError> {
        if !self.at_kw(Kw::Else) {
            return Ok(());
        }
        let message = format!("`{what}...else` loops are not supported");
        Err(RustError::new(Phase::Parse, self.cur().span, message))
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

    /// An expression where a statement or the body of a match arm begins. One with a block ends
    /// after it, whatever follows (Reference, `statement.expr.restriction-semicolon`), except for
    /// a method call, a field, and `?`.
    fn parse_stmt_expr(&mut self) -> Result<(Expr, EndsBy), RustError> {
        let is_fragment = self.at(&TokenKind::FragOpen(FragGroup::Expr));
        if !is_fragment && !self.starts_block_like_expr() {
            return Ok((self.parse_pratt(1, true)?, EndsBy::Separator));
        }
        let expr = self.parse_primary_expr(true)?;
        let has_block = !is_fragment || is_block_like_expr(&expr);
        if has_block && !matches!(self.cur().kind, TokenKind::Dot | TokenKind::Question) {
            return Ok((expr, EndsBy::Block));
        }
        let lhs = self.parse_postfix_from(expr, true)?;
        Ok((self.parse_pratt_rhs(lhs, 1, true)?, EndsBy::Separator))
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
        self.parse_pratt(1, true)
    }

    pub(crate) fn parse_expr_no_struct(&mut self) -> Result<Expr, RustError> {
        self.parse_pratt(1, false)
    }

    fn parse_pratt(&mut self, min_prec: u8, allow_struct: bool) -> Result<Expr, RustError> {
        self.nested(|p| p.parse_operand(min_prec, allow_struct))
    }

    /// An expression up to an operator that binds less than `min_prec`.
    fn parse_operand(&mut self, min_prec: u8, allow_struct: bool) -> Result<Expr, RustError> {
        if self.at(&TokenKind::DotDot) || self.at(&TokenKind::DotDotEq) {
            return self.parse_range_to(allow_struct);
        }

        let at_start = |w: &(Mark, _)| w.0 == self.cursor.mark();
        let attribute = self.whole_expr.filter(at_start).and_then(|w| w.1);
        let lhs = self.parse_prefix_expr(allow_struct)?;
        let end = self.cursor.mark();
        let whole = self.parse_pratt_rhs(lhs, min_prec, allow_struct)?;
        // Attributes before an operand are for that alone (Reference, `expr.attr.never-before`).
        match attribute.filter(|_| self.cursor.mark() != end) {
            Some(attribute) => self.expect_no_attrs(attribute).map(|()| whole),
            None => Ok(whole),
        }
    }

    /// Reports the attribute at `span` on an expression that cannot have one.
    fn expect_no_attrs(&self, span: Span) -> Result<(), RustError> {
        if self.skip_macros || self.has_feature("stmt_expr_attributes") {
            return Ok(());
        }
        let message = "attributes on expressions are experimental";
        Err(RustError::new(Phase::Parse, span, message))
    }

    /// Takes attributes before a `let`, which only the grammar allows in a condition.
    fn eat_attrs_of_let(&mut self) -> Result<bool, RustError> {
        if !self.at(&TokenKind::Pound) {
            return Ok(false);
        }
        let (start, span) = (self.cursor.mark(), self.cur().span);
        self.parse_outer_attrs()?;
        if !self.at_kw(Kw::Let) {
            self.cursor.reset(start);
            return Ok(false);
        }
        self.expect_no_attrs(span).map(|()| true)
    }

    /// The condition of an `if`, a `while`, or a match arm: an expression, or a chain of
    /// expressions and `let`s (Reference, `expr.if.chains`). `head` is the `if` or `while`.
    fn parse_condition(
        &mut self,
        head: Option<Span>,
        allow_struct: bool,
    ) -> Result<Expr, RustError> {
        let mut found: Option<Expr> = None;
        let mut first_let: Option<Span> = None;
        loop {
            let operand = match self.at_kw(Kw::Let) || self.eat_attrs_of_let()? {
                true => self.nested(|p| p.parse_let(allow_struct))?,
                false => self.parse_pratt(COMPARISON, allow_struct)?,
            };
            if let ExprKind::Let { .. } = operand.kind {
                first_let = first_let.or(Some(operand.span));
            }
            found = Some(match found {
                Some(lhs) => {
                    self.wrap(lhs.span)?;
                    let span = lhs.span.merge(operand.span);
                    let (lhs, rhs) = (Box::new(lhs), Box::new(operand));
                    let op = BinOpKind::LogAnd;
                    let kind = ExprKind::Binary { op, lhs, rhs };
                    Expr { kind, span }
                }
                None => operand,
            });
            if !self.eat(&TokenKind::AndAnd) {
                break;
            }
        }
        let Some(found) = found else {
            return self.parse_pratt(1, allow_struct);
        };
        let Some(at) = first_let else {
            return self.parse_pratt_rhs(found, 1, allow_struct);
        };
        if self.at(&TokenKind::OrOr) {
            return Err(RustError::new(Phase::Parse, self.cur().span, OR_IN_CHAIN));
        }
        let is_chain = !matches!(found.kind, ExprKind::Let { .. });
        if is_chain && head.is_some_and(|head| head.edition() < Edition::E2024) {
            let message = "let chains are only allowed in Rust 2024 or later";
            return Err(RustError::new(Phase::Parse, at, message));
        }
        Ok(found)
    }

    /// `let pattern = scrutinee` in a condition.
    fn parse_let(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.expect_kw(Kw::Let)?;
        let (pat, bound) = self.parse_binding_pat()?;
        self.expect(&TokenKind::Eq)?;
        let scrutinee = self.parse_pratt(COMPARISON, allow_struct)?;
        // The variables are in scope up to the end of the `if`, `while`, or match arm.
        self.declare(bound);
        let span = start.merge(scrutinee.span);
        let (pat, scrutinee) = (Box::new(pat), Box::new(scrutinee));
        let kind = ExprKind::Let { pat, scrutinee };
        Ok(Expr { kind, span })
    }

    /// `..`, `..end`, or `..=end`.
    fn parse_range_to(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let mut span = self.cur().span;
        let inclusive = self.at(&TokenKind::DotDotEq);
        self.advance();
        let has_end = self.can_start_expr() && (allow_struct || !self.at(&TokenKind::LBrace));
        if inclusive && !has_end {
            return Err(endless(span));
        }
        let end = match has_end {
            true => Some(Box::new(self.parse_pratt(3, allow_struct)?)),
            false => None,
        };
        if let Some(end) = &end {
            span = span.merge(end.span);
        }
        let kind = ExprKind::Range {
            in_parens: false,
            start: None,
            end,
            inclusive,
        };
        Ok(Expr { kind, span })
    }

    fn parse_pratt_rhs(
        &mut self,
        mut lhs: Expr,
        min_prec: u8,
        allow_struct: bool,
    ) -> Result<Expr, RustError> {
        // The operator of `lhs`, if the loop has read it.
        let mut last: Option<(u8, Span)> = None;
        for links in 0.. {
            if links > 0 {
                self.wrap(lhs.span)?;
            }
            // `expr as Type` (precedence 12).
            if self.at_kw(Kw::As) && 12 >= min_prec {
                self.advance();
                let ty = self.parse_type_no_bounds()?;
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
                self.advance();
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
            if min_prec <= 2
                && last.is_none_or(|(prec, _)| prec > 2)
                && (self.at(&TokenKind::DotDot) || self.at(&TokenKind::DotDotEq))
            {
                let inclusive = self.at(&TokenKind::DotDotEq);
                let op_span = self.advance();
                last = Some((2, op_span));
                let (end_expr, end_span) =
                    if self.can_start_expr() && (allow_struct || !self.at(&TokenKind::LBrace)) {
                        let e = self.parse_pratt(3, allow_struct)?;
                        let sp = e.span;
                        (Some(Box::new(e)), sp)
                    } else if inclusive {
                        return Err(endless(op_span));
                    } else {
                        (None, op_span)
                    };
                let span = lhs.span.merge(end_span);
                lhs = Expr {
                    kind: ExprKind::Range {
                        start: Some(Box::new(lhs)),
                        end: end_expr,
                        inclusive,
                        in_parens: false,
                    },
                    span,
                };
                continue;
            }

            let Some((op, prec)) = self.peek_binop() else {
                break;
            };
            if prec < min_prec || last.is_some_and(|(last, _)| last < prec) {
                break;
            }
            if let Some((COMPARISON, first)) = last
                && prec == COMPARISON
            {
                let message = "comparison operators cannot be chained";
                return Err(RustError::new(Phase::Parse, first, message));
            }
            let op_span = self.advance();
            last = Some((prec, op_span));
            if op == BinOpKind::LogOr && self.at_kw(Kw::Let) {
                return Err(RustError::new(Phase::Parse, op_span, OR_IN_CHAIN));
            }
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
            TokenKind::EqEq => (BinOpKind::Eq, COMPARISON),
            TokenKind::Ne => (BinOpKind::Ne, COMPARISON),
            TokenKind::Lt => (BinOpKind::Lt, COMPARISON),
            TokenKind::Le => (BinOpKind::Le, COMPARISON),
            TokenKind::Gt => (BinOpKind::Gt, COMPARISON),
            TokenKind::Ge => (BinOpKind::Ge, COMPARISON),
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
        // A substituted literal is a unit with its sign.
        if self.at(&TokenKind::Minus) && self.cursor.starts(FragGroup::Literal) {
            self.advance();
            let expr = Box::new(self.parse_primary_expr(false)?);
            let kind = ExprKind::Unary {
                op: UnaryOp::Neg,
                expr,
            };
            let span = start.merge(self.prev_span());
            return self.parse_postfix_from(Expr { kind, span }, allow_struct);
        }
        let op = match self.cur().kind {
            TokenKind::Minus => UnaryOp::Neg,
            TokenKind::Bang => UnaryOp::Not,
            TokenKind::Star => UnaryOp::Deref,
            TokenKind::And | TokenKind::AndAnd => UnaryOp::AddrOf,
            _ => {
                let primary = self.parse_primary_expr(allow_struct)?;
                return self.parse_postfix_from(primary, allow_struct);
            }
        };
        let op = match op {
            UnaryOp::AddrOf => {
                self.eat_first(&TokenKind::And);
                self.parse_borrow_op()
            }
            _ => {
                self.advance();
                op
            }
        };
        let operand = match self.at(&TokenKind::DotDot) || self.at(&TokenKind::DotDotEq) {
            true => self.parse_range_to(allow_struct)?,
            false => self.nested(|p| p.parse_prefix_expr(allow_struct))?,
        };
        let span = start.merge(operand.span);
        let expr = Box::new(operand);
        let kind = ExprKind::Unary { op, expr };
        Ok(Expr { kind, span })
    }

    /// The rest of `&`, `&mut`, `&raw const`, or `&raw mut` after the `&`.
    fn parse_borrow_op(&mut self) -> UnaryOp {
        if self.eat_kw(Kw::Mut) {
            return UnaryOp::AddrOfMut;
        }
        let is_raw = matches!(&self.cur().kind, TokenKind::Ident(s) if s == "raw")
            && matches!(self.peek(1).kind, TokenKind::Kw(Kw::Const | Kw::Mut));
        if !is_raw {
            return UnaryOp::AddrOf;
        }
        self.advance();
        let is_mut = self.at_kw(Kw::Mut);
        self.advance();
        match is_mut {
            true => UnaryOp::RawAddrOfMut,
            false => UnaryOp::RawAddrOfConst,
        }
    }

    fn parse_postfix_from(
        &mut self,
        mut base: Expr,
        _allow_struct: bool,
    ) -> Result<Expr, RustError> {
        for links in 0.. {
            if links > 0 {
                self.wrap(base.span)?;
            }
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
            if self.at(&TokenKind::LBracket) {
                let open = self.advance();
                let index = self.parse_expr()?;
                let end = self.expect(&TokenKind::RBracket)?;
                let span = base.span.merge(end);
                base = Expr {
                    kind: ExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(index),
                        brackets: open.merge(end),
                    },
                    span,
                };
                continue;
            }
            if self.eat(&TokenKind::Dot) {
                let mut is_at_name = true;
                while is_at_name {
                    let (indexes, is_dot_last) = self.eat_field_indexes();
                    if indexes.is_empty() {
                        break;
                    }
                    for (index, at) in indexes {
                        let span = base.span.merge(at);
                        base = Expr {
                            kind: ExprKind::Field {
                                base: Box::new(base),
                                field: FieldName::Index(index),
                            },
                            span,
                        };
                    }
                    is_at_name = is_dot_last;
                }
                if !is_at_name {
                    continue;
                }
                let (name, fspan) = match &self.cur().kind {
                    TokenKind::Ident(name) if name == "await" => {
                        (String::from("await"), self.advance())
                    }
                    _ => self.expect_ident()?,
                };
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

    /// The current token as the number of a field, which has no leading zeros, no underscores, and
    /// no suffix (Reference, `lex.token.literal.int.tuple-field`).
    pub(super) fn field_index(&self) -> Option<u128> {
        match self.cur().kind {
            TokenKind::IntLit {
                value,
                suffix: None,
                is_plain,
            } if is_plain || self.skip_macros => Some(value),
            _ => None,
        }
    }

    /// The positions of fields that the number after a dot consists of, and whether it ends with
    /// a dot: `x.0.1` has the tokens `x`, `.`, and `0.1`.
    pub(super) fn eat_field_indexes(&mut self) -> (Vec<(u32, Span)>, bool) {
        let at = self.cur().span;
        let mut found = Vec::new();
        let mut is_dot_last = false;
        if let Some(index) = self.field_index() {
            found.push((index as u32, at));
        }
        if let TokenKind::FloatLit {
            raw, suffix: None, ..
        } = &self.cur().kind
        {
            let mut start = 0;
            for digits in raw.split('.') {
                let end = start + digits.len();
                is_dot_last = digits.is_empty();
                match digits.parse::<u32>() {
                    Ok(index) if index.to_string() == digits || self.skip_macros => {
                        found.push((index, at.part(start, end)));
                    }
                    Ok(_) => return (Vec::new(), false),
                    Err(_) if is_dot_last => {}
                    // `1e1`, which only removed code can have there.
                    Err(_) if self.skip_macros => found.push((0, at)),
                    Err(_) => return (Vec::new(), false),
                }
                start = end + 1;
            }
        }
        if !found.is_empty() {
            self.advance();
        }
        (found, is_dot_last)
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
            self.advance();
            let elem = self.parse_elem_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(elem);
        }
        let attrs = self.parse_outer_attrs()?;
        let form = self.form_of_expr();
        if !self.is_active(&attrs, form)? {
            return self.without_macros(Self::parse_expr).map(|_| None);
        }
        if !self.skip_macros && self.at_macro_call() {
            let save = self.cursor.mark();
            let call = self.parse_macro_call()?;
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
                let elem = match self.invoke_macro(&call)? {
                    Invoked::Std(name) => {
                        Some(self.eval_std_macro(name, call.args, call.site.span)?)
                    }
                    Invoked::Expansion(sub) => sub.parse_optional_expansion(&call.path)?,
                };
                return Ok(elem.map(|e| e.with_attrs(attrs)));
            }
            self.cursor.reset(save);
        }
        self.whole_expr = Some((self.cursor.mark(), attrs.first().map(|a| a.span)));
        Ok(Some(self.parse_expr()?.with_attrs(attrs)))
    }

    /// Parses an expansion in the place of an expression that `#[cfg]` can disable.
    fn parse_optional_expansion(self, segs: &[String]) -> Result<Option<Expr>, RustError> {
        self.parse_expansion(segs, true, Self::parse_elem_expr)
    }

    /// Skips an expression in the place of a statement. Returns whether it needs no `;`.
    pub(super) fn skip_stmt_expr(&mut self) -> Result<bool, RustError> {
        Ok(self.parse_stmt_expr()?.1 == EndsBy::Block)
    }

    /// What the attributes before the expression here are on.
    fn form_of_expr(&self) -> Form {
        let is_start = |kind: &TokenKind| match kind {
            TokenKind::Or | TokenKind::OrOr | TokenKind::Kw(Kw::Move) => true,
            TokenKind::Ident(word) => word == "async",
            _ => false,
        };
        match &self.cur().kind {
            _ if self.at_macro_call() => Form::MacroCall,
            kind if is_start(kind) => Form::Closure,
            _ => Form::Expression,
        }
    }

    pub(super) fn parse_primary_expr(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;

        // Synthetic invisible fragment wrapper from `macro_rules!` `$x:expr`.
        let whole = self.whole_expr.filter(|(at, _)| *at == self.cursor.mark());
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            if whole.is_some() {
                self.whole_expr = Some((self.cursor.mark(), None));
            }
            let e = self.parse_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(e);
        }

        if self.at(&TokenKind::FragOpen(FragGroup::Ty)) {
            return Err(self.misplaced_type("expression"));
        }
        if self.at_kw(Kw::Let) {
            let message = "expected expression, found `let` statement";
            return Err(RustError::new(Phase::Parse, start, message));
        }

        // Optional outer attributes on expressions (e.g. `#[allow(...)] { ... }`).
        if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let attrs = self.parse_outer_attrs()?;
            if whole.is_none() {
                self.expect_no_attrs(start)?;
            }
            self.check_attrs(&attrs, self.form_of_expr())?;
            return Ok(self.parse_primary_expr(allow_struct)?.with_attrs(attrs));
        }

        if let Some(q) = self.parse_qualified_expr()? {
            return Ok(Expr {
                kind: ExprKind::QualifiedPath(q),
                span: start.merge(self.prev_span()),
            });
        }

        // What an assignment discards, or an array length that the context tells.
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "_") {
            let segs = vec![String::from("_")];
            let args = PathArgs::EMPTY;
            let kind = ExprKind::Path { segs, args };
            let span = self.advance();
            return Ok(Expr { kind, span });
        }

        // Contextual `try { ... }` and `try bikeshed <Ty> { ... }` blocks (`#![feature(try_blocks)]`).
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "try")
            && self.cur().span.edition() >= Edition::E2018
            && (self.peek(1).kind == TokenKind::LBrace
                || matches!(&self.peek(1).kind, TokenKind::Ident(b) if b == "bikeshed"))
        {
            self.gate(match self.peek(1).kind {
                TokenKind::LBrace => Unstable::Try,
                _ => Unstable::TryBikeshed,
            })?;
            self.advance();
            let ty = if matches!(&self.cur().kind, TokenKind::Ident(b) if b == "bikeshed") {
                self.advance();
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
            self.gate(Unstable::Yeet)?;
            self.advance();
            let mut span = start.merge(self.advance());
            let has_value = !matches!(
                self.cur().kind,
                TokenKind::Semi
                    | TokenKind::RBrace
                    | TokenKind::Comma
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::FatArrow
            );
            let mut value = None;
            if has_value {
                let e = self.parse_pratt(1, allow_struct)?;
                span = start.merge(e.span);
                value = Some(Box::new(e));
            }
            return Ok(Expr {
                kind: ExprKind::Yeet(value),
                span,
            });
        }

        // Contextual `gen { ... }` / `gen move { ... }` iterator generator block.
        if allow_struct
            && matches!(&self.cur().kind, TokenKind::Ident(s) if s == "gen")
            && self.cur().span.edition() >= Edition::E2024
            && !self.cur().is_raw
            && (self.peek(1).kind == TokenKind::LBrace
                || (self.peek(1).kind == TokenKind::Kw(Kw::Move)
                    && self.peek(2).kind == TokenKind::LBrace))
        {
            self.gate(Unstable::GenBlock)?;
            self.advance();
            let _is_move = self.eat_kw(Kw::Move);
            let buf_name = alloc::format!("$gen_buf_{}", start.start());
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
            self.advance();
            let val = if matches!(
                self.cur().kind,
                TokenKind::Semi | TokenKind::RBrace | TokenKind::Comma | TokenKind::RParen
            ) {
                Expr {
                    kind: ExprKind::Tuple(Vec::new()),
                    span: start,
                }
            } else {
                self.parse_pratt(1, allow_struct)?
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
                    ty_args: GenericArgs::EMPTY,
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
            self.advance();
            let is_move = self.eat_kw(Kw::Move);
            let blk = self.parse_block()?;
            let sp = start.merge(blk.span);
            return Ok(Expr {
                kind: ExprKind::Async(Rc::new(AsyncExpr {
                    of: AsyncOf::Block { is_move },
                    ret: None,
                    body: blk,
                })),
                span: sp,
            });
        }
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "async")
            && (matches!(self.peek(1).kind, TokenKind::Or | TokenKind::OrOr)
                || (self.peek(1).kind == TokenKind::Kw(Kw::Move)
                    && matches!(self.peek(2).kind, TokenKind::Or | TokenKind::OrOr)))
        {
            self.advance();
            let is_move = self.eat_kw(Kw::Move);
            let mut closure = self.parse_closure(is_move, allow_struct)?;
            let span = closure.body.span;
            let body = closure.body;
            let mut moved = Vec::new();
            for (i, p) in closure.params.iter_mut().enumerate() {
                move_param(i, &mut p.pat, p.span, &mut moved);
            }
            let body = match body.kind {
                ExprKind::Block {
                    label: None,
                    is_unsafe: false,
                    block,
                } => *block,
                _ => Block {
                    attrs: ThinVec::new(),
                    items: None,
                    stmts: Vec::new(),
                    tail: Some(Box::new(body)),
                    span,
                },
            };
            let kind = ExprKind::Async(Rc::new(AsyncExpr {
                of: AsyncOf::Closure,
                ret: closure.ret.take(),
                body: item::async_body(moved, body),
            }));
            closure.body = Expr { kind, span };
            return Ok(Expr {
                kind: ExprKind::Closure(Rc::new(closure)),
                span: start.merge(span),
            });
        }

        // Labeled block / loop / while / for: `'label: loop { ... }`.
        if matches!(self.cur().kind, TokenKind::Lifetime(_))
            && self.peek(1).kind == TokenKind::Colon
        {
            return self.parse_labeled_expr(start);
        }

        match self.cur().kind.clone() {
            TokenKind::IntLit { value, suffix, .. } => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::IntLit {
                        value: IntLitVal::new(value),
                        suffix,
                    },
                    span: start,
                })
            }
            TokenKind::FloatLit { value, suffix, raw } => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::FloatLit(Box::new(FloatLitExpr { value, suffix, raw })),
                    span: start,
                })
            }
            TokenKind::InvalidLit { reason, .. } => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::InvalidLit(reason),
                    span: start,
                })
            }
            TokenKind::Kw(Kw::True) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::BoolLit(true),
                    span: start,
                })
            }
            TokenKind::Kw(Kw::False) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::BoolLit(false),
                    span: start,
                })
            }
            TokenKind::CharLit(c) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::CharLit(c),
                    span: start,
                })
            }
            TokenKind::ByteLit(b) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::ByteLit(b),
                    span: start,
                })
            }
            TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::StrLit(s),
                    span: start,
                })
            }
            TokenKind::ByteStrLit(b) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::ByteStrLit(b),
                    span: start,
                })
            }
            TokenKind::CStrLit(b) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::CStrLit(b),
                    span: start,
                })
            }
            TokenKind::LParen => {
                self.advance();
                if self.at(&TokenKind::RParen) {
                    let end = self.advance();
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
                    Some(mut first) => {
                        if let ExprKind::Range {
                            start: None,
                            end: None,
                            in_parens,
                            ..
                        } = &mut first.kind
                        {
                            *in_parens = true;
                        }
                        Ok(Expr { span, ..first })
                    }
                    None => Err(RustError::new(
                        Phase::Parse,
                        span,
                        "removing an expression is not supported in this position",
                    )),
                }
            }
            TokenKind::LBracket => {
                self.advance();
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
                self.advance();
                let blk = self.parse_block()?;
                let sp = start.merge(blk.span);
                Ok(Expr {
                    kind: ExprKind::ConstBlock(Box::new(blk)),
                    span: sp,
                })
            }
            TokenKind::Kw(Kw::Unsafe) => {
                self.advance();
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
            TokenKind::Kw(Kw::Loop) => self.parse_loop_expr(None, start),
            TokenKind::Kw(Kw::While) => self.parse_while_expr(None, start),
            // `for<'a> |x: &'a T| ...`, an unstable part of the language.
            TokenKind::Kw(Kw::For)
                if self.peek(1).kind == TokenKind::Lt
                    && matches!(self.peek(2).kind, TokenKind::Gt | TokenKind::Lifetime(_)) =>
            {
                self.parse_binder()?;
                let span = start.merge(self.prev_span());
                let message = "`for<...>` binders for closures are experimental";
                Err(RustError::new(Phase::Parse, span, message))
            }
            TokenKind::Kw(Kw::For) => self.parse_for_expr(None, start),
            TokenKind::Kw(Kw::Break) => {
                self.advance();
                let label = self.eat_label();
                let (value, end) =
                    if self.can_start_expr() && (allow_struct || !self.at(&TokenKind::LBrace)) {
                        let e = self.parse_pratt(1, allow_struct)?;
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
                self.advance();
                let label = self.eat_label();
                Ok(Expr {
                    kind: ExprKind::Continue { label },
                    span: start.merge(self.prev_span()),
                })
            }
            TokenKind::Kw(Kw::Return) => {
                self.advance();
                let (value, end) = if self.can_start_expr() {
                    let e = self.parse_pratt(1, allow_struct)?;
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
            TokenKind::Or | TokenKind::OrOr => self.parse_closure_expr(start, false, allow_struct),
            TokenKind::Kw(Kw::Move)
                if matches!(self.peek(1).kind, TokenKind::Or | TokenKind::OrOr) =>
            {
                self.advance();
                self.parse_closure_expr(start, true, allow_struct)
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
        self.check_lifetime_name("labels");
        let TokenKind::Lifetime(name) = &self.cur().kind else {
            return None;
        };
        let label = self.label(name, self.cur().context);
        self.cursor.skip(1);
        Some(label)
    }

    /// `'label: loop { ... }` and the like.
    fn parse_labeled_expr(&mut self, start: Span) -> Result<Expr, RustError> {
        let outer = self.place.text.clone();
        self.check_lifetime_name("labels");
        let label = self.bump();
        let TokenKind::Lifetime(name) = &label.kind else {
            return self.parse_expr();
        };
        let label = self.declare_label(name, label.context);
        self.expect(&TokenKind::Colon)?;
        let kind = match self.cur().kind {
            TokenKind::Kw(Kw::Loop) => self.parse_loop_expr(Some(label), start)?.kind,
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
        let cond = self.parse_condition(Some(start), false)?;
        let then_blk = self.parse_branch()?;
        self.place.text = outer;
        let else_expr = match self.eat_kw(Kw::Else) {
            true if self.at_kw(Kw::If) => Some(self.nested(Self::parse_if_expr)?),
            true => {
                let block = Box::new(self.parse_branch()?);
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

    /// The block of an `if` or an `else`, which has no attributes inside (Reference,
    /// `expr.block.attributes.inner-attributes`).
    fn parse_branch(&mut self) -> Result<Block, RustError> {
        let block = self.parse_block()?;
        if let Some(a) = block.attrs.first() {
            let message = "an inner attribute is not permitted in this context";
            return Err(RustError::new(Phase::Parse, a.span, message));
        }
        Ok(block)
    }

    fn parse_loop_expr(&mut self, label: Option<String>, start: Span) -> Result<Expr, RustError> {
        self.expect_kw(Kw::Loop)?;
        let body = Box::new(self.parse_block()?);
        self.expect_no_else("loop")?;
        let kind = ExprKind::Loop { label, body };
        let span = start.merge(self.prev_span());
        Ok(Expr { kind, span })
    }

    fn parse_while_expr(&mut self, label: Option<String>, start: Span) -> Result<Expr, RustError> {
        self.expect_kw(Kw::While)?;
        let outer = self.place.text.clone();
        let cond = self.parse_condition(Some(start), false)?;
        let body = self.parse_block()?;
        self.expect_no_else("while")?;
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
        self.expect_no_else("for")?;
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
        let attrs = self.parse_inner_attrs()?.into();
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let arm_attrs = self.parse_outer_attrs()?;
            let arm_enabled = !self.skip_macros && self.is_active(&arm_attrs, Form::Arm)?;
            let prev_skip = self.skip_macros;
            if !arm_enabled {
                self.skip_macros = true;
            }
            let astart = self.cur().span;
            let outer = self.place.text.clone();
            let arm_res = (|| -> Result<_, RustError> {
                let (pat, bound) = self.parse_binding_pat()?;
                self.declare(bound);
                let guard = if self.eat_kw(Kw::If) {
                    Some(self.parse_condition(None, true)?)
                } else {
                    None
                };
                self.expect(&TokenKind::FatArrow)?;
                Ok((pat, guard, self.parse_stmt_expr()?))
            })();
            self.place.text = outer;
            self.skip_macros = prev_skip;
            let (pat, guard, (body, ends_by)) = arm_res?;
            let aend = body.span;
            if arm_enabled {
                arms.push(MatchArm {
                    pat,
                    guard,
                    body,
                    span: astart.merge(aend),
                });
            }
            let is_last = self.at(&TokenKind::RBrace);
            if !self.eat(&TokenKind::Comma) && !is_last && ends_by == EndsBy::Separator {
                let message = "expected `,` following `match` arm";
                return Err(RustError::new(Phase::Parse, self.cur().span, message));
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::Match {
                attrs,
                scrutinee: Box::new(scrutinee),
                arms: arms.into(),
            },
            span: start.merge(end),
        })
    }

    /// Parses a closure, of which the keywords before the parameters are at `start`.
    fn parse_closure_expr(
        &mut self,
        start: Span,
        is_move: bool,
        allow_struct: bool,
    ) -> Result<Expr, RustError> {
        let closure = self.parse_closure(is_move, allow_struct)?;
        let span = start.merge(closure.body.span);
        let kind = ExprKind::Closure(Rc::new(closure));
        Ok(Expr { kind, span })
    }

    fn parse_closure_param(&mut self) -> Result<ClosureParam, RustError> {
        let start = self.cur().span;
        let pat = self.parse_pat_no_or()?;
        let ty = match self.eat(&TokenKind::Colon) {
            true => Some(self.parse_type()?),
            false => None,
        };
        let span = start.merge(self.prev_span());
        Ok(ClosureParam { pat, ty, span })
    }

    fn parse_closure(
        &mut self,
        is_move: bool,
        allow_struct: bool,
    ) -> Result<ClosureExpr, RustError> {
        let outer = (self.place.text.clone(), core::mem::take(&mut self.bound));
        let mut params = Vec::new();
        self.expect_first(&TokenKind::Or)?;
        while !self.at_first(&TokenKind::Or) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let is_enabled = self.is_active(&attrs, Form::Param)?;
            let skips = self.skip_macros;
            self.skip_macros |= !is_enabled;
            let param = self.parse_closure_param();
            self.skip_macros = skips;
            let param = param?;
            if is_enabled {
                params.push(param);
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_first(&TokenKind::Or)?;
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
            (None, self.parse_pratt(1, allow_struct)?)
        };
        (self.place.text, self.bound) = outer;
        Ok(ClosureExpr {
            attrs: ThinVec::default(),
            is_move,
            params: params.into(),
            ret,
            body,
        })
    }

    fn parse_path_or_struct_or_macro(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let (context, style) = (self.cur().context, self.path_style());
        let (mut segs, mut pspan) = self.parse_simple_path()?;

        if self.at(&TokenKind::Bang) && self.peek(1).kind.is_open_delim().is_some() {
            let span = pspan;
            let call = self.finish_macro_call(segs, CallSite { span, context })?;
            let span = call.site.span;
            if self.skip_macros {
                let kind = ExprKind::Tuple(Vec::new());
                return Ok(Expr { kind, span });
            }
            return match self.invoke_macro(&call)? {
                Invoked::Std(name) => self.eval_std_macro(name, call.args, span),
                Invoked::Expansion(sub) => sub.parse_expansion(&call.path, true, Self::parse_expr),
            };
        }

        let args = self.parse_path_args(&mut segs, style)?;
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
        self.advance(); // `{`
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
            let index = self
                .field_index()
                .filter(|_| self.peek(1).kind == TokenKind::Colon);
            let (fname, fspan) = match index {
                Some(index) => (format!("{index}"), self.advance()),
                None => self.expect_ident()?,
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
            if self.is_active(&fattrs, Form::FieldValue)? {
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
                | TokenKind::InvalidLit { .. }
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
                        | Kw::DollarCrate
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
                ty_args: GenericArgs::EMPTY,
                args: Vec::new(),
            })),
            span,
        };
        Expr {
            kind: ExprKind::Block {
                label: None,
                is_unsafe: false,
                block: Box::new(Block {
                    attrs: ThinVec::new(),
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

fn endless(span: Span) -> RustError {
    RustError::new(Phase::Parse, span, "inclusive range with no end")
}

/// What ends an expression where a statement or the body of a match arm begins.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EndsBy {
    /// Its own block.
    Block,
    /// `;` or `,`, except at the end of the list.
    Separator,
}

fn is_block_like_expr(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Block { .. }
            | ExprKind::ConstBlock(_)
            | ExprKind::If { .. }
            | ExprKind::IfLet(_)
            | ExprKind::Match { .. }
            | ExprKind::Loop { .. }
            | ExprKind::While(_)
            | ExprKind::WhileLet(_)
            | ExprKind::For(_)
    )
}
