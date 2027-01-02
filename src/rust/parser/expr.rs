//! Statement, block, and Pratt expression parsing with Rust operator precedence,
//! `no_struct_lit` tracking, and statement/expression macro expansion.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use super::builtin_macros::unit;
use super::expand::{CallSite, Invoked};
use super::item::{self, block_expr, move_param};
use super::path::PathStyle;
use super::scan::scan_items;
use crate::rust::ast::*;
use crate::rust::builtin_attrs::Form;
use crate::rust::cursor::Mark;
use crate::rust::diag::{Phase, RustError};
use crate::rust::macro_names::Local;
use crate::rust::names;
use crate::rust::span::{Edition, Span};
use crate::rust::token::{Delim, FloatLit, FragGroup, Kw, TokenKind};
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
        let items = (!body.items.is_empty() && !self.is_dry()).then(BlockId::fresh);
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
        if self.is_dry() {
            return;
        }
        self.place.is_in_block = true;
        let start = self.cursor.mark();
        let (mut items, mut attrs) = (Vec::new(), None);
        // Paths and imports name them. Other macros are only in scope behind their definitions.
        let mut has_names = false;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let at = self.cursor.mark();
            if self.at(&TokenKind::Pound) && matches!(self.peek(1).kind, TokenKind::LBracket) {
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
            scan_items(self, &items);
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
            let is_there = self.is_active(&attrs, form)?;
            let before = (body.stmts.len(), body.is_after_last);
            self.whole_expr = Some((self.cursor.mark(), attrs.first().map(|a| a.span)));
            let parse = |p: &mut Self| p.parse_stmt(body, needs_semi);
            if self.parse_configured(first, is_there, parse)?.is_none() {
                body.stmts.truncate(before.0);
                body.is_after_last = before.1;
            }
        }
        Ok(())
    }

    /// Parses a statement that is no item. Gives nothing if attributes inside remove it.
    fn parse_stmt(
        &mut self,
        body: &mut BlockBody,
        needs_semi: bool,
    ) -> Result<Option<()>, RustError> {
        if self.at_kw(Kw::Let) || self.at_super_let() {
            let stmt = self.parse_let_stmt(needs_semi)?;
            body.push(stmt.kind, stmt.span);
            return Ok(Some(()));
        }
        self.no_other_let()?;
        if self.at_macro_call() && self.parse_macro_stmt(body)? {
            return Ok(Some(()));
        }
        let outer = self.blocks.borrow().len();
        let (expr, ends_by) = self.parse_stmt_expr()?;
        let has_semi = self.eat(&TokenKind::Semi);
        let is_last = self.at(&TokenKind::RBrace) || self.at_eof();
        if !has_semi && !is_last && ends_by == EndsBy::Separator {
            return Err(self.missing_semi());
        }
        if !self.is_enabled(expr.inner_attrs())? {
            self.blocks.borrow_mut().truncate(outer);
            return Ok(None);
        }
        let span = expr.span;
        body.push(StmtKind::Expr { expr, has_semi }, span);
        Ok(Some(()))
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
        if self.is_dry() {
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
        // The empty statement (Reference, `statement.syntax`).
        if self.eat(&TokenKind::Semi) {
            return Ok(());
        }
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

    /// Reports statements that declare a variable as other languages do.
    fn no_other_let(&self) -> Result<(), RustError> {
        let (first, next) = (self.cur(), self.peek(1));
        let is_name = matches!(next.kind, TokenKind::Ident(_));
        let (span, help) = match first.kind {
            TokenKind::Kw(Kw::Mut) if next.kind == TokenKind::Kw(Kw::Let) => (
                first.span.merge(next.span),
                "switch the order of `mut` and `let`",
            ),
            TokenKind::Kw(Kw::Mut) if is_name => (first.span, "write `let mut`"),
            _ if is_name && (first.is_word("var") || first.is_word("auto")) => {
                (first.span, "write `let` to declare a variable")
            }
            _ => return Ok(()),
        };
        let error = RustError::new(Phase::Parse, span, "invalid variable declaration");
        Err(error.with_note(Span::DUMMY, help))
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
        let fragment = TokenKind::FragClose(FragGroup::Expr);
        let is_delimited =
            self.cursor.is_after(&TokenKind::RParen) || self.cursor.is_after(&fragment);
        let (span, message) = match &value.kind {
            _ if is_open => (
                self.prev_span(),
                String::from(
                    "right curly brace `}` before `else` in a `let...else` statement not allowed",
                ),
            ),
            ExprKind::Binary { op, .. } if !is_delimited => {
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
        let idx = 0;
        if self.at_kw(Kw::Pub) || self.is_fn_start() {
            return true;
        }
        let next = self.peek(1);
        if self.at_kw(Kw::Const) {
            return next.kind != TokenKind::LBrace;
        }
        if self.at_kw(Kw::Unsafe) {
            let is_item = matches!(next.kind, TokenKind::Kw(Kw::Extern | Kw::Impl | Kw::Trait));
            return is_item || next.is_word("auto");
        }
        if (self.peek(idx).is_word("union") || self.peek(idx).is_word("macro"))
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
        if self.is_dry() || self.has_feature("stmt_expr_attributes") {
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

            // Assignment and compound assignment (precedence 1, right-associative). A range is no
            // left side.
            if min_prec <= 1
                && last.is_none_or(|(prec, _)| prec > 2)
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
                self.no_word_as_operator()?;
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
            self.no_increment(op_span, false)?;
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

    /// Whether what follows is a statement, an element of a list, or a fragment as a whole.
    fn is_whole_expr(&self) -> bool {
        self.whole_expr
            .is_some_and(|(at, _)| at == self.cursor.mark())
    }

    /// An operand with its prefix operators and what follows it. The attributes before them are
    /// on all of that (Reference, `expr.attr`).
    fn parse_prefix_expr(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;
        if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let is_whole = self.is_whole_expr();
            let attrs = self.parse_outer_attrs()?;
            if !is_whole {
                self.expect_no_attrs(start)?;
            }
            self.check_attrs(&attrs, self.form_of_expr())?;
            return Ok(self.parse_prefix_expr(allow_struct)?.with_attrs(attrs));
        }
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
        let is_raw =
            self.at_word("raw") && matches!(self.peek(1).kind, TokenKind::Kw(Kw::Const | Kw::Mut));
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
                if self.at_await() {
                    let span = base.span.merge(self.advance());
                    let (future, pause) = (Box::new(base), Pause::Await);
                    let kind = ExprKind::Await { future, pause };
                    base = Expr { kind, span };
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

    /// Whether the keyword `await` comes next, which is a name before the edition of 2018.
    fn at_await(&self) -> bool {
        self.cur().is_word_since("await", Edition::E2018)
    }

    /// The current token as the number of a field, which has no leading zeros, no underscores, and
    /// no suffix (Reference, `lex.token.literal.int.tuple-field`).
    pub(super) fn field_index(&self) -> Option<u128> {
        match self.cur().kind {
            TokenKind::IntLit {
                value,
                suffix: None,
                is_plain,
            } if is_plain || self.is_dry() => Some(value.get()),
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
        if let TokenKind::FloatLit(lit) = &self.cur().kind
            && let FloatLit {
                raw, suffix: None, ..
            } = &**lit
        {
            let mut start = 0;
            for digits in raw.split('.') {
                let end = start + digits.len();
                is_dot_last = digits.is_empty();
                match digits.parse::<u32>() {
                    Ok(index) if index.to_string() == digits || self.is_dry() => {
                        found.push((index, at.part(start, end)));
                    }
                    Ok(_) => return (Vec::new(), false),
                    Err(_) if is_dot_last => {}
                    // `1e1`, which only removed code can have there.
                    Err(_) if self.is_dry() => found.push((0, at)),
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
            if !self.eat_separator(close)? {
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
            let first = self.cursor.mark();
            self.advance();
            let elem = self.parse_elem_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            if elem.is_none() {
                self.leave_out(first);
            }
            return Ok(elem);
        }
        let elem = self.parse_form(Self::form_of_expr, Self::parse_elem_after_attrs)?;
        Ok(elem.flatten())
    }

    fn parse_elem_after_attrs(&mut self, attrs: Vec<Attr>) -> Result<Option<Expr>, RustError> {
        if !self.is_dry() && self.at_macro_call() {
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
        match &self.cur().kind {
            _ if self.at_macro_call() => Form::MacroCall,
            TokenKind::Or | TokenKind::OrOr | TokenKind::Kw(Kw::Move) => Form::Closure,
            _ if self.cur().is_word_since("async", Edition::E2018) => Form::Closure,
            _ => Form::Expression,
        }
    }

    pub(super) fn parse_primary_expr(&mut self, allow_struct: bool) -> Result<Expr, RustError> {
        let start = self.cur().span;

        // Synthetic invisible fragment wrapper from `macro_rules!` `$x:expr`.
        let is_whole = self.is_whole_expr();
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            if is_whole {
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
        if self.at_word("try")
            && self.cur().span.edition() >= Edition::E2018
            && (self.peek(1).kind == TokenKind::LBrace || self.peek(1).is_word("bikeshed"))
        {
            self.gate(match self.peek(1).kind {
                TokenKind::LBrace => Unstable::Try,
                _ => Unstable::TryBikeshed,
            })?;
            self.advance();
            let ty = if self.at_word("bikeshed") {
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
        if self.at_word("do") && self.peek(1).is_word("yeet") {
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

        if allow_struct && self.at_gen_block() {
            self.gate(Unstable::GenBlock)?;
            self.advance();
            let is_move = self.eat_kw(Kw::Move);
            let owns_params = false;
            let of = AsyncOf::Gen {
                is_move,
                owns_params,
            };
            return self.parse_gen_body(start, of, Vec::new());
        }
        if let Some(out) = &self.yields_to
            && self.at_word("yield")
        {
            let out = out.clone();
            self.advance();
            let value = match self.can_start_expr() {
                true => self.parse_pratt(1, allow_struct)?,
                false => unit(start),
            };
            let span = start.merge(value.span);
            let future = call_method(&out, "put", vec![value], span);
            let (future, pause) = (Box::new(future), Pause::Yield);
            let kind = ExprKind::Await { future, pause };
            return Ok(Expr { kind, span });
        }

        let is_async = self.cur().is_word_since("async", Edition::E2018);
        let after_move = 1 + usize::from(self.peek(1).kind == TokenKind::Kw(Kw::Move));
        if self.at_word("async") && !is_async && after_move > 1 {
            let message = "`async move` blocks are only allowed in Rust 2018 or later";
            return Err(RustError::new(Phase::Parse, start, message));
        }
        if is_async && self.peek(after_move).kind == TokenKind::LBrace {
            self.advance();
            let is_move = self.eat_kw(Kw::Move);
            let blk = self.yielding_to(None, Self::parse_block)?;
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
        if is_async && matches!(self.peek(after_move).kind, TokenKind::Or | TokenKind::OrOr) {
            self.advance();
            let is_move = self.eat_kw(Kw::Move);
            let mut closure = self.yielding_to(None, |p| p.parse_closure(is_move, allow_struct))?;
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
                        value: IntLitVal::new(value.get()),
                        suffix,
                    },
                    span: start,
                })
            }
            TokenKind::FloatLit(lit) => {
                self.advance();
                let FloatLit { value, suffix, raw } = *lit;
                Ok(Expr {
                    kind: ExprKind::FloatLit(Box::new(FloatLitExpr { value, suffix, raw })),
                    span: start,
                })
            }
            TokenKind::InvalidLit(lit) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::InvalidLit(lit.reason),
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
                    kind: ExprKind::StrLit(String::from(&s)),
                    span: start,
                })
            }
            TokenKind::ByteStrLit(b) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::ByteStrLit(b.to_vec()),
                    span: start,
                })
            }
            TokenKind::CStrLit(b) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::CStrLit(b.to_vec()),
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
            TokenKind::Plus => {
                let span = self.advance();
                self.no_increment(span, true)?;
                let message = "leading `+` is not supported";
                Err(RustError::new(Phase::Parse, span, message))
            }
            _ => Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!("expected expression, found {}", self.cur().description()),
            )),
        }
    }

    /// Reports `and` and `or` between two operands.
    fn no_word_as_operator(&self) -> Result<(), RustError> {
        let words = [("and", "&&"), ("or", "||")];
        let word = words.into_iter().find(|(word, _)| self.at_word(word));
        match word {
            Some((word, op)) if !self.is_dry() && self.peek(1).kind.starts_operand() => {
                let message = format!("`{word}` is not a logical operator");
                let error = RustError::new(Phase::Parse, self.cur().span, message);
                Err(error.with_note(Span::DUMMY, format!("the operator is `{op}`")))
            }
            _ => Ok(()),
        }
    }

    /// Reports `++` and `--`, of which the first character was just read. `a--b` is `a - (-b)`.
    fn no_increment(&self, first: Span, is_prefix: bool) -> Result<(), RustError> {
        let next = self.cur();
        let (name, op) = match next.kind {
            _ if next.span.start() != first.end() => return Ok(()),
            TokenKind::Plus if self.cursor.is_after(&TokenKind::Plus) => ("increment", '+'),
            TokenKind::Minus
                if self.cursor.is_after(&TokenKind::Minus)
                    && !self.peek(1).kind.starts_operand() =>
            {
                ("decrement", '-')
            }
            _ => return Ok(()),
        };
        let place = if is_prefix { "prefix" } else { "postfix" };
        let message = format!("Rust has no {place} {name} operator");
        let error = RustError::new(Phase::Parse, first.merge(next.span), message);
        Err(error.with_note(Span::DUMMY, format!("use `{op}= 1` instead")))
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
            let mut ends_by = EndsBy::Separator;
            let outer = self.place.text.clone();
            let arm = self.parse_form(
                |_| Form::Arm,
                |p, _| {
                    let start = p.cur().span;
                    let (pat, bound) = p.parse_binding_pat()?;
                    p.declare(bound);
                    let guard = match p.eat_kw(Kw::If) {
                        true => Some(p.parse_condition(None, true)?),
                        false => None,
                    };
                    p.expect(&TokenKind::FatArrow)?;
                    let body;
                    (body, ends_by) = p.parse_stmt_expr()?;
                    let span = start.merge(body.span);
                    Ok(MatchArm {
                        pat,
                        guard,
                        body,
                        span,
                    })
                },
            );
            self.place.text = outer;
            let arm = arm?;
            let body = arm.as_ref().map(|a| a.body.span);
            arms.extend(arm);
            let is_last = self.at(&TokenKind::RBrace);
            if !self.eat(&TokenKind::Comma) && !is_last && ends_by == EndsBy::Separator {
                if let (Some(body), true) = (body, self.at(&TokenKind::Semi)) {
                    let message = "`match` arm body without braces";
                    let error = RustError::new(Phase::Parse, body, message);
                    return Err(error.with_note(Span::DUMMY, "statements need `{ ... }` around"));
                }
                let mut error = self.missing("`,`");
                error.message = String::from("expected `,` following `match` arm");
                return Err(error);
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
        let closure = self.yielding_to(None, |p| p.parse_closure(is_move, allow_struct))?;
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
        self.closure_with(is_move, |p, _| {
            if !p.eat(&TokenKind::Arrow) {
                return Ok((None, p.parse_pratt(1, allow_struct)?));
            }
            let ret = p.parse_type()?;
            Ok((Some(Box::new(ret)), block_expr(p.parse_block()?)))
        })
    }

    /// The closure of `iter!`. A call gives an iterator over what its body yields.
    pub(super) fn parse_gen_closure(&mut self, is_move: bool) -> Result<ClosureExpr, RustError> {
        self.closure_with(is_move, |p, params| {
            let mut moved = Vec::new();
            for (i, param) in params.iter_mut().enumerate() {
                move_param(i, &mut param.pat, param.span, &mut moved);
            }
            let start = p.cur().span;
            let owns_params = true;
            let of = AsyncOf::Gen {
                is_move,
                owns_params,
            };
            Ok((None, p.parse_gen_body(start, of, moved)?))
        })
    }

    /// Parses the parameters of a closure, and its result type and body by `parse`.
    fn closure_with(
        &mut self,
        is_move: bool,
        parse: impl FnOnce(&mut Self, &mut [ClosureParam]) -> Result<ClosureBody, RustError>,
    ) -> Result<ClosureExpr, RustError> {
        let outer = (self.place.text.clone(), core::mem::take(&mut self.bound));
        self.expect_first(&TokenKind::Or)?;
        let mut params = self.parse_forms(
            &TokenKind::Or,
            |_| Form::Param,
            |p, _| p.parse_closure_param(),
        )?;
        self.expect_first(&TokenKind::Or)?;
        self.declare_bound();
        let (ret, body) = parse(self, &mut params)?;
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
            if self.is_dry() {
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
        // No block begins with a name and `:` or `,`.
        if self.at(&TokenKind::LBrace)
            && matches!(self.peek(1).kind, TokenKind::Ident(_))
            && matches!(self.peek(2).kind, TokenKind::Colon | TokenKind::Comma)
        {
            let literal = self.parse_struct_lit_after_path(segs, args, pspan)?;
            let message = "struct literals are not allowed here";
            let error = RustError::new(Phase::Parse, literal.span, message);
            let help = "surround the struct literal with parentheses";
            return Err(error.with_note(Span::DUMMY, help));
        }

        if let [name] = &mut segs[..] {
            *name = self.variable(name, context);
        }
        Ok(Expr {
            kind: ExprKind::Path { segs, args },
            span: pspan,
        })
    }

    /// The name of a field, and the value that a struct expression gives it.
    fn parse_field_value(&mut self) -> Result<(String, Expr), RustError> {
        let context = self.cur().context;
        let index = self
            .field_index()
            .filter(|_| self.peek(1).kind == TokenKind::Colon);
        let (name, span) = match index {
            Some(index) => (format!("{index}"), self.advance()),
            None => self.expect_ident()?,
        };
        let value = match self.eat(&TokenKind::Colon) {
            true => self.parse_expr()?,
            false => Expr {
                kind: ExprKind::Path {
                    segs: vec![self.variable(&name, context)],
                    args: PathArgs::EMPTY,
                },
                span,
            },
        };
        Ok((name, value))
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
            fields.extend(self.parse_form(|_| Form::FieldValue, |p, _| p.parse_field_value())?);
            if !self.eat_separator(&TokenKind::RBrace)? {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(Expr {
            kind: ExprKind::StructLit(Box::new(StructLitExpr {
                path: segs,
                args,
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

    /// Whether an expression that can be left out is here. `_` is none.
    fn can_start_expr(&self) -> bool {
        self.cur().kind.starts_operand() && !self.at_word("_")
    }

    fn at_gen_block(&self) -> bool {
        let is_move = self.peek(1).kind == TokenKind::Kw(Kw::Move);
        self.cur().is_word_since("gen", Edition::E2024)
            && self.peek(1 + usize::from(is_move)).kind == TokenKind::LBrace
    }

    /// Runs `parse` where `yield` gives its values to the variable `out`, if to any.
    pub(super) fn yielding_to<T>(
        &mut self,
        out: Option<String>,
        parse: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let outer = core::mem::replace(&mut self.yields_to, out);
        let parsed = parse(self);
        self.yields_to = outer;
        parsed
    }

    /// Parses the block of `gen`, or another body with `yield`, which runs after `moved`.
    fn parse_gen_body(
        &mut self,
        start: Span,
        of: AsyncOf,
        moved: Vec<Stmt>,
    ) -> Result<Expr, RustError> {
        let out = self.unique_name("out");
        let body = self
            .yielding_to(Some(out.clone()), Self::parse_stmt_expr)?
            .0;
        let span = start.merge(body.span);
        Ok(iterator_over(&out, of, moved, body, span))
    }
}

/// The iterator over the values that `body` gives to `out`. It is one of the library over a
/// coroutine that first runs `moved`:
/// `{ let out = Out::new(); Gen::new(out.item(), async { let out = out; moved; body }) }`
pub(super) fn iterator_over(
    out: &str,
    of: AsyncOf,
    mut moved: Vec<Stmt>,
    body: Expr,
    span: Span,
) -> Expr {
    let library = |name: &str| {
        let segs = names::library(&["iter", "$gen", name, "new"]);
        let args = PathArgs::EMPTY;
        let kind = ExprKind::Path { segs, args };
        Box::new(Expr { kind, span })
    };
    let call = |name, args| {
        let callee = library(name);
        let kind = ExprKind::Call { callee, args };
        Expr { kind, span }
    };
    let declare = |init: Expr| {
        let kind = PatKind::Ident {
            is_mut: false,
            by_ref: false,
            name: out.into(),
            subpat: None,
        };
        let pat = Pat { kind, span };
        let kind = StmtKind::Let(Box::new(LetStmt {
            pat,
            ty: None,
            init: Some(init),
            else_blk: None,
            is_super: false,
        }));
        Stmt { kind, span }
    };
    let block_of = |stmts, tail| Block {
        attrs: ThinVec::new(),
        items: None,
        stmts,
        tail: Some(Box::new(tail)),
        span,
    };
    moved.insert(0, declare(variable(out, span)));
    let coroutine = AsyncExpr {
        of,
        ret: None,
        body: block_of(moved, body),
    };
    let kind = ExprKind::Async(Rc::new(coroutine));
    let item = call_method(out, "item", Vec::new(), span);
    let values = call("Gen", vec![item, Expr { kind, span }]);
    let made = declare(call("Out", Vec::new()));
    Expr {
        span,
        ..block_expr(block_of(vec![made], values))
    }
}

/// The result type and the body of a closure.
type ClosureBody = (Option<Box<TypeExpr>>, Expr);

fn variable(name: &str, span: Span) -> Expr {
    let (segs, args) = (vec![String::from(name)], PathArgs::EMPTY);
    let kind = ExprKind::Path { segs, args };
    Expr { kind, span }
}

/// `receiver.method(args)` for a variable.
fn call_method(receiver: &str, method: &str, args: Vec<Expr>, span: Span) -> Expr {
    let call = MethodCallExpr {
        receiver: Box::new(variable(receiver, span)),
        method: method.into(),
        span,
        ty_args: GenericArgs::EMPTY,
        args,
    };
    let kind = ExprKind::MethodCall(Box::new(call));
    Expr { kind, span }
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
