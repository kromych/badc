//! Expression parsing (precedence climbing) for the C3 frontend.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::c3c::ast::{
    AssignOp, BinaryOp, CallArg, Designator, Expr, ExprKind, FnBody, InitElem, TypeExpr, UnaryOp,
};
use crate::c3c::span::Span;
use crate::c3c::token::TokenKind;

impl Parser {
    pub(crate) fn parse_expr(&mut self) -> Expr {
        self.parse_assign()
    }

    fn parse_assign(&mut self) -> Expr {
        let lhs = self.parse_ternary();
        let op = match self.peek_kind() {
            TokenKind::Eq => Some(AssignOp::Assign),
            TokenKind::PlusEq => Some(AssignOp::AddAssign),
            TokenKind::MinusEq => Some(AssignOp::SubAssign),
            TokenKind::StarEq => Some(AssignOp::MulAssign),
            TokenKind::SlashEq => Some(AssignOp::DivAssign),
            TokenKind::PercentEq => Some(AssignOp::ModAssign),
            TokenKind::ShlEq => Some(AssignOp::ShlAssign),
            TokenKind::ShrEq => Some(AssignOp::ShrAssign),
            TokenKind::AmpEq => Some(AssignOp::BitAndAssign),
            TokenKind::PipeEq => Some(AssignOp::BitOrAssign),
            TokenKind::CaretEq => Some(AssignOp::BitXorAssign),
            TokenKind::CtConcatEq => Some(AssignOp::CtConcatEq),
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            let rhs = self.parse_assign();
            let span = lhs.span.merge(rhs.span);
            return Expr {
                kind: ExprKind::Assign {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        lhs
    }

    fn parse_ternary(&mut self) -> Expr {
        let cond = self.parse_optional_or();
        if self.eat(&TokenKind::Elvis) {
            let rhs = self.parse_ternary();
            let span = cond.span.merge(rhs.span);
            return Expr {
                kind: ExprKind::Elvis {
                    lhs: Box::new(cond),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        if self.eat(&TokenKind::CtTernary) {
            let then_expr = self.parse_expr();
            self.expect(&TokenKind::Colon, "`:`");
            let else_expr = self.parse_ternary();
            let span = cond.span.merge(else_expr.span);
            return Expr {
                kind: ExprKind::CtTernary {
                    cond: Box::new(cond),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                },
                span,
            };
        }
        if *self.peek_kind() == TokenKind::Question && !self.is_postfix_fault_question() {
            self.bump();
            let then_expr = self.parse_expr();
            self.expect(&TokenKind::Colon, "`:`");
            let else_expr = self.parse_ternary();
            let span = cond.span.merge(else_expr.span);
            return Expr {
                kind: ExprKind::Ternary {
                    cond: Box::new(cond),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                },
                span,
            };
        }
        cond
    }

    fn is_postfix_fault_question(&self) -> bool {
        matches!(
            self.peek_at(1),
            TokenKind::Semi
                | TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
                | TokenKind::Comma
                | TokenKind::QuestQuest
                | TokenKind::Bang
                | TokenKind::BangBang
        )
    }

    fn parse_optional_or(&mut self) -> Expr {
        let mut lhs = self.parse_log_or();
        while self.eat(&TokenKind::QuestQuest) {
            let rhs = self.parse_log_or();
            let span = lhs.span.merge(rhs.span);
            lhs = Expr {
                kind: ExprKind::OptionalOr {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        lhs
    }

    fn parse_log_or(&mut self) -> Expr {
        let mut lhs = self.parse_log_and();
        loop {
            let op = match self.peek_kind() {
                TokenKind::PipePipe => BinaryOp::LogOr,
                TokenKind::CtOr => BinaryOp::CtOr,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_log_and();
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
        lhs
    }

    fn parse_log_and(&mut self) -> Expr {
        let mut lhs = self.parse_equality();
        loop {
            let op = match self.peek_kind() {
                TokenKind::AmpAmp => BinaryOp::LogAnd,
                TokenKind::CtAnd => BinaryOp::CtAnd,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_equality();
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
        lhs
    }

    fn parse_equality(&mut self) -> Expr {
        let mut lhs = self.parse_relational();
        loop {
            let op = match self.peek_kind() {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::BangEq => BinaryOp::Ne,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_relational();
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
        lhs
    }

    fn parse_relational(&mut self) -> Expr {
        let mut lhs = self.parse_additive();
        loop {
            let op = match self.peek_kind() {
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::LtEq => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::GtEq => BinaryOp::Ge,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_additive();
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
        lhs
    }

    fn parse_additive(&mut self) -> Expr {
        let mut lhs = self.parse_bit_or();
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                TokenKind::CtConcat => BinaryOp::CtConcat,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_bit_or();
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
        lhs
    }

    // C3 gives bitwise ops higher precedence than `+`/`-` (closer to shift/mul).
    fn parse_bit_or(&mut self) -> Expr {
        let mut lhs = self.parse_bit_xor();
        while self.eat(&TokenKind::Pipe) {
            let rhs = self.parse_bit_xor();
            let span = lhs.span.merge(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::BitOr,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        lhs
    }

    fn parse_bit_xor(&mut self) -> Expr {
        let mut lhs = self.parse_bit_and();
        while self.eat(&TokenKind::Caret) {
            let rhs = self.parse_bit_and();
            let span = lhs.span.merge(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::BitXor,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        lhs
    }

    fn parse_bit_and(&mut self) -> Expr {
        let mut lhs = self.parse_shift();
        while self.eat(&TokenKind::Amp) {
            let rhs = self.parse_shift();
            let span = lhs.span.merge(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::BitAnd,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        lhs
    }

    fn parse_shift(&mut self) -> Expr {
        let mut lhs = self.parse_mul();
        loop {
            let op = match self.peek_kind() {
                TokenKind::Shl => BinaryOp::Shl,
                TokenKind::Shr => BinaryOp::Shr,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_mul();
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
        lhs
    }

    fn parse_mul(&mut self) -> Expr {
        let mut lhs = self.parse_unary();
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_unary();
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
        lhs
    }

    fn parse_unary(&mut self) -> Expr {
        let start = self.peek().span;
        if self.eat(&TokenKind::Try) {
            let e = self.parse_unary();
            let span = start.merge(e.span);
            return Expr {
                kind: ExprKind::Try(Box::new(e)),
                span,
            };
        }
        if self.eat(&TokenKind::Catch) {
            let e = self.parse_unary();
            let span = start.merge(e.span);
            return Expr {
                kind: ExprKind::Catch(Box::new(e)),
                span,
            };
        }
        if *self.peek_kind() == TokenKind::LParen && self.looks_like_cast_or_typed_init() {
            return self.parse_cast_or_typed_init(start);
        }
        let op = match self.peek_kind() {
            TokenKind::Minus => Some(UnaryOp::Neg),
            TokenKind::Plus => Some(UnaryOp::Pos),
            TokenKind::Bang => Some(UnaryOp::LogNot),
            TokenKind::Tilde => Some(UnaryOp::BitNot),
            TokenKind::Star => Some(UnaryOp::Deref),
            TokenKind::Amp => Some(UnaryOp::AddrOf),
            TokenKind::PlusPlus => Some(UnaryOp::PreInc),
            TokenKind::MinusMinus => Some(UnaryOp::PreDec),
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            let e = self.parse_unary();
            let span = start.merge(e.span);
            return Expr {
                kind: ExprKind::Unary {
                    op,
                    expr: Box::new(e),
                },
                span,
            };
        }
        self.parse_postfix()
    }

    fn looks_like_cast_or_typed_init(&self) -> bool {
        // Save/scan inside `(` ... `)` to see if it holds a type followed by an expr or `{`.
        if *self.peek_kind() != TokenKind::LParen {
            return false;
        }
        let mut idx = self.pos + 1;
        match self.tokens.get(idx).map(|t| &t.kind) {
            Some(k) if k.is_primitive_type() => idx += 1,
            Some(TokenKind::TypeIdent(_)) | Some(TokenKind::CtTypeIdent(_)) => {
                idx += 1;
                if matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::LBrace)
                ) {
                    let mut d = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && d > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBrace => d += 1,
                            TokenKind::RBrace => d -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
            }
            Some(TokenKind::Ident(_)) => {
                let mut moved = false;
                while matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::Ident(_))
                ) && matches!(
                    self.tokens.get(idx + 1).map(|t| &t.kind),
                    Some(TokenKind::Scope)
                ) {
                    idx += 2;
                    moved = true;
                }
                if !moved
                    || !matches!(
                        self.tokens.get(idx).map(|t| &t.kind),
                        Some(TokenKind::TypeIdent(_))
                    )
                {
                    return false;
                }
                idx += 1;
            }
            _ => return false,
        }
        // Suffixes inside parens: `*`, `[...]`, `[<...>]`, `?`
        loop {
            match self.tokens.get(idx).map(|t| &t.kind) {
                Some(TokenKind::Star | TokenKind::Question) => idx += 1,
                Some(TokenKind::LBracket) => {
                    let mut d = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && d > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBracket => d += 1,
                            TokenKind::RBracket => d -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
                Some(TokenKind::LVec) => {
                    idx += 1;
                    while idx < self.tokens.len() && self.tokens[idx].kind != TokenKind::RVec {
                        idx += 1;
                    }
                    if idx < self.tokens.len() {
                        idx += 1;
                    }
                }
                _ => break,
            }
        }
        if !matches!(
            self.tokens.get(idx).map(|t| &t.kind),
            Some(TokenKind::RParen)
        ) {
            return false;
        }
        // Must be followed by `{` (compound literal) or a unary/primary start (not `;`, `)`, `,`, binary-only op).
        let after = self.tokens.get(idx + 1).map(|t| &t.kind);
        matches!(
            after,
            Some(
                TokenKind::LBrace
                    | TokenKind::LParen
                    | TokenKind::LVec
                    | TokenKind::Ident(_)
                    | TokenKind::TypeIdent(_)
                    | TokenKind::ConstIdent(_)
                    | TokenKind::CtIdent(_)
                    | TokenKind::AtIdent(_)
                    | TokenKind::BuiltinIdent(_)
                    | TokenKind::IntLit(_, _)
                    | TokenKind::FloatLit(_, _)
                    | TokenKind::CharLit(_, _)
                    | TokenKind::StringLit(_)
                    | TokenKind::BytesLit(_)
                    | TokenKind::True
                    | TokenKind::False
                    | TokenKind::Null
                    | TokenKind::Minus
                    | TokenKind::Plus
                    | TokenKind::Bang
                    | TokenKind::Tilde
                    | TokenKind::Star
                    | TokenKind::Amp
                    | TokenKind::PlusPlus
                    | TokenKind::MinusMinus
                    | TokenKind::Lengthof
                    | TokenKind::CtSizeof
                    | TokenKind::CtAlignof
                    | TokenKind::Try
                    | TokenKind::Catch
            )
        )
    }

    fn parse_cast_or_typed_init(&mut self, start: Span) -> Expr {
        self.bump(); // `(`
        let ty = self.parse_type();
        self.expect(&TokenKind::RParen, "`)`");
        if *self.peek_kind() == TokenKind::LBrace {
            let (elems, end) = self.parse_init_list();
            let base = Expr {
                kind: ExprKind::TypedInit { ty, elems },
                span: start.merge(end),
            };
            return self.parse_postfix_on(base);
        }
        let expr = self.parse_unary();
        let span = start.merge(expr.span);
        Expr {
            kind: ExprKind::Cast {
                ty,
                expr: Box::new(expr),
            },
            span,
        }
    }

    fn parse_postfix(&mut self) -> Expr {
        let base = self.parse_primary();
        self.parse_postfix_on(base)
    }

    fn parse_postfix_on(&mut self, mut expr: Expr) -> Expr {
        loop {
            match self.peek_kind() {
                TokenKind::LParen => {
                    let (args, body_params, mut end) = self.parse_call_args();
                    let is_macro_callee = !body_params.is_empty()
                        || match &expr.kind {
                            ExprKind::Ident(s) => s.starts_with('@'),
                            ExprKind::Path { segments, .. } => {
                                segments.last().is_some_and(|s| s.starts_with('@'))
                            }
                            ExprKind::Field { name, .. } => name.starts_with('@'),
                            _ => false,
                        };
                    let trailing_body = if *self.peek_kind() == TokenKind::LBrace && is_macro_callee
                    {
                        let (stmts, bspan) = self.parse_block_stmts();
                        end = bspan;
                        Some((body_params, stmts))
                    } else {
                        None
                    };
                    let span = expr.span.merge(end);
                    expr = Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                            trailing_body,
                        },
                        span,
                    };
                }
                TokenKind::Dot => {
                    self.bump();
                    let is_at = matches!(self.peek_kind(), TokenKind::AtIdent(_));
                    let (name, nspan) = self.expect_any_ident("field or method name");
                    let name = if is_at { format!("@{name}") } else { name };
                    let span = expr.span.merge(nspan);
                    expr = Expr {
                        kind: ExprKind::Field {
                            base: Box::new(expr),
                            name,
                        },
                        span,
                    };
                }
                TokenKind::LBracket => {
                    expr = self.parse_index_or_slice(expr);
                }
                TokenKind::PlusPlus => {
                    let sp = self.bump().span;
                    let span = expr.span.merge(sp);
                    expr = Expr {
                        kind: ExprKind::Unary {
                            op: UnaryOp::PostInc,
                            expr: Box::new(expr),
                        },
                        span,
                    };
                }
                TokenKind::MinusMinus => {
                    let sp = self.bump().span;
                    let span = expr.span.merge(sp);
                    expr = Expr {
                        kind: ExprKind::Unary {
                            op: UnaryOp::PostDec,
                            expr: Box::new(expr),
                        },
                        span,
                    };
                }
                TokenKind::Bang => {
                    let sp = self.bump().span;
                    let span = expr.span.merge(sp);
                    expr = Expr {
                        kind: ExprKind::Rethrow(Box::new(expr)),
                        span,
                    };
                }
                TokenKind::BangBang => {
                    let sp = self.bump().span;
                    let span = expr.span.merge(sp);
                    expr = Expr {
                        kind: ExprKind::ForceUnwrap(Box::new(expr)),
                        span,
                    };
                }
                TokenKind::Question if self.is_postfix_fault_question() => {
                    let sp = self.bump().span;
                    let span = expr.span.merge(sp);
                    expr = Expr {
                        kind: ExprKind::OptionalFault(Box::new(expr)),
                        span,
                    };
                }
                _ => break,
            }
        }
        expr
    }

    fn parse_index_or_slice(&mut self, base: Expr) -> Expr {
        self.bump(); // `[`
        if self.eat(&TokenKind::DotDot) {
            if self.eat(&TokenKind::RBracket) {
                let span = base.span.merge(self.prev_span());
                return Expr {
                    kind: ExprKind::Slice {
                        base: Box::new(base),
                        start: None,
                        start_from_end: false,
                        end: None,
                        end_from_end: false,
                        is_len: false,
                    },
                    span,
                };
            }
            let end_from_end = self.eat(&TokenKind::Caret);
            let hi = self.parse_expr();
            let end_sp = self.expect(&TokenKind::RBracket, "`]`");
            let span = base.span.merge(end_sp);
            return Expr {
                kind: ExprKind::Slice {
                    base: Box::new(base),
                    start: None,
                    start_from_end: false,
                    end: Some(Box::new(hi)),
                    end_from_end,
                    is_len: false,
                },
                span,
            };
        }
        let start_from_end = self.eat(&TokenKind::Caret);
        let first = self.parse_expr();
        if self.eat(&TokenKind::DotDot) || self.eat(&TokenKind::Colon) {
            let is_len = self.tokens[self.pos - 1].kind == TokenKind::Colon;
            if self.eat(&TokenKind::RBracket) {
                let span = base.span.merge(self.prev_span());
                return Expr {
                    kind: ExprKind::Slice {
                        base: Box::new(base),
                        start: Some(Box::new(first)),
                        start_from_end,
                        end: None,
                        end_from_end: false,
                        is_len,
                    },
                    span,
                };
            }
            let end_from_end = self.eat(&TokenKind::Caret);
            let hi = self.parse_expr();
            let end_sp = self.expect(&TokenKind::RBracket, "`]`");
            let span = base.span.merge(end_sp);
            return Expr {
                kind: ExprKind::Slice {
                    base: Box::new(base),
                    start: Some(Box::new(first)),
                    start_from_end,
                    end: Some(Box::new(hi)),
                    end_from_end,
                    is_len,
                },
                span,
            };
        }
        let end_sp = self.expect(&TokenKind::RBracket, "`]`");
        let span = base.span.merge(end_sp);
        Expr {
            kind: ExprKind::Index {
                base: Box::new(base),
                index: Box::new(first),
                from_end: start_from_end,
            },
            span,
        }
    }

    fn parse_call_args(&mut self) -> (Vec<CallArg>, Vec<String>, Span) {
        self.expect(&TokenKind::LParen, "`(`");
        let mut args = Vec::new();
        let mut body_params = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
            if self.eat(&TokenKind::Semi) {
                while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                    let bp = if matches!(self.peek_kind(), TokenKind::Ident(_))
                        && matches!(self.peek_at(1), TokenKind::Comma | TokenKind::RParen)
                    {
                        self.expect_any_ident("body parameter").0
                    } else {
                        let _ty = self.parse_type();
                        self.expect_any_ident("body parameter").0
                    };
                    body_params.push(bp);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                break;
            }
            let astart = self.peek().span;
            let name = if matches!(self.peek_kind(), TokenKind::Ident(_))
                && *self.peek_at(1) == TokenKind::Colon
            {
                let (n, _) = self.expect_any_ident("argument name");
                self.bump(); // `:`
                Some(n)
            } else {
                None
            };
            let is_splat = self.eat(&TokenKind::Ellipsis);
            let value = self.parse_expr();
            let aend = value.span;
            args.push(CallArg {
                name,
                value,
                is_splat,
                span: astart.merge(aend),
            });
            if !self.eat(&TokenKind::Comma) && *self.peek_kind() != TokenKind::Semi {
                break;
            }
        }
        let end = self.expect(&TokenKind::RParen, "`)`");
        (args, body_params, end)
    }

    fn parse_primary(&mut self) -> Expr {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::IntLit(v, s) => {
                self.bump();
                Expr {
                    kind: ExprKind::IntLit(v, s),
                    span: tok.span,
                }
            }
            TokenKind::FloatLit(v, s) => {
                self.bump();
                Expr {
                    kind: ExprKind::FloatLit(v, s),
                    span: tok.span,
                }
            }
            TokenKind::True => {
                self.bump();
                Expr {
                    kind: ExprKind::BoolLit(true),
                    span: tok.span,
                }
            }
            TokenKind::False => {
                self.bump();
                Expr {
                    kind: ExprKind::BoolLit(false),
                    span: tok.span,
                }
            }
            TokenKind::Null => {
                self.bump();
                Expr {
                    kind: ExprKind::Null,
                    span: tok.span,
                }
            }
            TokenKind::CharLit(v, w) => {
                self.bump();
                Expr {
                    kind: ExprKind::CharLit(v, w),
                    span: tok.span,
                }
            }
            TokenKind::StringLit(mut bytes) => {
                self.bump();
                let mut span = tok.span;
                // Concatenate adjacent string literals as in C/C3.
                while let TokenKind::StringLit(more) = self.peek_kind().clone() {
                    let s2 = self.bump().span;
                    bytes.extend_from_slice(&more);
                    span = span.merge(s2);
                }
                Expr {
                    kind: ExprKind::StringLit(bytes),
                    span,
                }
            }
            TokenKind::BytesLit(bytes) => {
                self.bump();
                Expr {
                    kind: ExprKind::BytesLit(bytes),
                    span: tok.span,
                }
            }
            TokenKind::LParen => {
                self.bump();
                let e = self.parse_expr();
                self.expect(&TokenKind::RParen, "`)`");
                e
            }
            TokenKind::LBrace => {
                if *self.peek_at(1) == TokenKind::Pipe {
                    self.parse_stmt_expr(tok.span)
                } else {
                    let (elems, end) = self.parse_init_list();
                    Expr {
                        kind: ExprKind::InitList(elems),
                        span: tok.span.merge(end),
                    }
                }
            }
            TokenKind::LVec => {
                self.bump();
                let mut elems = Vec::new();
                while !self.at_eof() && *self.peek_kind() != TokenKind::RVec {
                    elems.push(self.parse_expr());
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RVec, "`>]`");
                Expr {
                    kind: ExprKind::VectorLit(elems),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::Fn => self.parse_lambda(tok.span),
            TokenKind::Lengthof => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::Lengthof(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtSizeof => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtSizeof(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtAlignof => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtAlignof(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtDefined => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtDefined(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtStringify => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtStringify(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtNameof | TokenKind::CtQnameof => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtNameof(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtExtNameof => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtExtNameof(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtEval => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtEval(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtFeature => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let (fname, _) = self.expect_any_ident("feature name");
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtFeature(fname),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtEmbed => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtEmbed(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtVacount => {
                self.bump();
                Expr {
                    kind: ExprKind::CtVacount,
                    span: tok.span,
                }
            }
            TokenKind::CtVaarg => {
                self.bump();
                self.expect(&TokenKind::LParen, "`(`");
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtVaarg(Box::new(e)),
                    span: tok.span.merge(end),
                }
            }
            TokenKind::CtVasplat => {
                self.bump();
                if self.eat(&TokenKind::LBracket) {
                    let lo = if *self.peek_kind() == TokenKind::DotDot {
                        None
                    } else {
                        Some(Box::new(self.parse_expr()))
                    };
                    let (hi, single) = if self.eat(&TokenKind::DotDot) {
                        if *self.peek_kind() == TokenKind::RBracket {
                            (None, false)
                        } else {
                            (Some(Box::new(self.parse_expr())), false)
                        }
                    } else {
                        (None, true)
                    };
                    let end = self.expect(&TokenKind::RBracket, "`]`");
                    Expr {
                        kind: ExprKind::CtVasplat(Some(crate::c3c::ast::VasplatRange {
                            lo,
                            hi,
                            single,
                        })),
                        span: tok.span.merge(end),
                    }
                } else {
                    Expr {
                        kind: ExprKind::CtVasplat(None),
                        span: tok.span,
                    }
                }
            }
            TokenKind::BuiltinIdent(name) => {
                self.bump();
                let mut args = Vec::new();
                let mut end = tok.span;
                if self.eat(&TokenKind::LParen) {
                    while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                        args.push(self.parse_expr());
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    end = self.expect(&TokenKind::RParen, "`)`");
                }
                Expr {
                    kind: ExprKind::BuiltinCall { name, args },
                    span: tok.span.merge(end),
                }
            }
            // Primitive type properties: `int.sizeof`, `int.max`, `double.min`, `int.typeid`
            ref k if k.is_primitive_type() => {
                let ty = self.parse_type();
                self.parse_type_prop_or_typed_init(ty)
            }
            TokenKind::TypeIdent(_) | TokenKind::CtTypeIdent(_) => {
                let ty = self.parse_type();
                self.parse_type_prop_or_typed_init(ty)
            }
            TokenKind::Ident(_)
            | TokenKind::ConstIdent(_)
            | TokenKind::CtIdent(_)
            | TokenKind::CtConstIdent(_)
            | TokenKind::HashIdent(_)
            | TokenKind::AtIdent(_) => self.parse_ident_or_path_expr(),
            _ => {
                self.err(
                    tok.span,
                    format!("expected expression, found `{:?}`", tok.kind),
                );
                self.bump();
                Expr {
                    kind: ExprKind::IntLit(0, crate::c3c::token::IntSuffix::None),
                    span: tok.span,
                }
            }
        }
    }

    fn parse_type_prop_or_typed_init(&mut self, ty: TypeExpr) -> Expr {
        if *self.peek_kind() == TokenKind::Dot {
            self.bump();
            let (prop, pspan) = if self.eat(&TokenKind::Typeid) {
                (String::from("typeid"), self.prev_span())
            } else {
                self.expect_any_ident("type property")
            };
            let span = ty.span.merge(pspan);
            return Expr {
                kind: ExprKind::TypeProp { ty, prop },
                span,
            };
        }
        // `Type.typeid` shorthand when bare type passed where typeid expected
        let span = ty.span;
        Expr {
            kind: ExprKind::TypeProp {
                ty,
                prop: String::from("typeid"),
            },
            span,
        }
    }

    fn parse_ident_or_path_expr(&mut self) -> Expr {
        let start = self.peek().span;
        let is_at = matches!(self.peek_kind(), TokenKind::AtIdent(_));
        let is_ct = matches!(
            self.peek_kind(),
            TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
        );
        let (first, first_span) = self.expect_any_ident("identifier");
        let first = if is_at {
            format!("@{first}")
        } else if is_ct {
            format!("${first}")
        } else {
            first
        };
        if *self.peek_kind() != TokenKind::Scope && *self.peek_kind() != TokenKind::LBrace {
            return Expr {
                kind: ExprKind::Ident(first),
                span: first_span,
            };
        }
        let mut segments = alloc::vec![first];
        let mut span = first_span;
        let mut generic_args = Vec::new();
        while self.eat(&TokenKind::Scope) {
            if matches!(self.peek_kind(), TokenKind::TypeIdent(_))
                && *self.peek_at(1) == TokenKind::Dot
            {
                let (tname, tspan) = self.expect_any_ident("type name");
                segments.push(tname);
                let ty = TypeExpr {
                    kind: crate::c3c::ast::TypeExprKind::Named {
                        path: segments,
                        generic_args,
                    },
                    span: span.merge(tspan),
                };
                return self.parse_type_prop_or_typed_init(ty);
            }
            let seg_is_at = matches!(self.peek_kind(), TokenKind::AtIdent(_));
            let (seg, seg_sp) = self.expect_any_ident("path segment");
            let seg = if seg_is_at { format!("@{seg}") } else { seg };
            segments.push(seg);
            span = span.merge(seg_sp);
            if *self.peek_kind() == TokenKind::LBrace && self.looks_like_generic_args() {
                let (args, end) = self.parse_generic_args();
                generic_args = args;
                span = span.merge(end);
            }
        }
        if generic_args.is_empty()
            && *self.peek_kind() == TokenKind::LBrace
            && self.looks_like_generic_args()
        {
            let (args, end) = self.parse_generic_args();
            generic_args = args;
            span = span.merge(end);
        }
        if segments.len() == 1 && generic_args.is_empty() {
            Expr {
                kind: ExprKind::Ident(segments.pop().unwrap()),
                span: start.merge(span),
            }
        } else {
            Expr {
                kind: ExprKind::Path {
                    segments,
                    generic_args,
                },
                span: start.merge(span),
            }
        }
    }

    fn parse_lambda(&mut self, start: Span) -> Expr {
        self.bump(); // `fn`
        let ret = if *self.peek_kind() != TokenKind::LParen {
            Some(self.parse_type())
        } else {
            None
        };
        let (params, _) = self.parse_param_list();
        let body = if self.eat(&TokenKind::Implies) {
            FnBody::Expr(self.parse_expr())
        } else {
            let (stmts, bspan) = self.parse_block_stmts();
            FnBody::Block(stmts, bspan)
        };
        let end = self.prev_span();
        Expr {
            kind: ExprKind::Lambda {
                ret,
                params,
                body: Box::new(body),
            },
            span: start.merge(end),
        }
    }

    fn parse_stmt_expr(&mut self, start: Span) -> Expr {
        self.bump(); // `{`
        self.bump(); // `|`
        let mut stmts = Vec::new();
        while !self.at_eof()
            && !(*self.peek_kind() == TokenKind::Pipe && *self.peek_at(1) == TokenKind::RBrace)
        {
            let before = self.pos;
            stmts.push(self.parse_stmt());
            if self.pos == before {
                self.bump();
            }
        }
        self.expect(&TokenKind::Pipe, "`|`");
        let end = self.expect(&TokenKind::RBrace, "`}`");
        Expr {
            kind: ExprKind::StmtExpr(stmts),
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_init_list(&mut self) -> (Vec<InitElem>, Span) {
        self.expect(&TokenKind::LBrace, "`{`");
        let mut elems = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            let estart = self.peek().span;
            let designator = if self.eat(&TokenKind::Dot) {
                let (fname, _) = self.expect_any_ident("field name");
                self.expect(&TokenKind::Eq, "`=`");
                Some(Designator::Field(fname))
            } else if self.eat(&TokenKind::LBracket) {
                let idx = self.parse_expr();
                let des = if self.eat(&TokenKind::DotDot) {
                    let hi = self.parse_expr();
                    Designator::IndexRange(idx, hi)
                } else {
                    Designator::Index(idx)
                };
                self.expect(&TokenKind::RBracket, "`]`");
                self.expect(&TokenKind::Eq, "`=`");
                Some(des)
            } else {
                None
            };
            let value = self.parse_expr();
            let eend = value.span;
            elems.push(InitElem {
                designator,
                value,
                span: estart.merge(eend),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace, "`}`");
        (elems, end)
    }
}
