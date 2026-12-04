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
        if !self.enter_depth() {
            return Expr {
                kind: ExprKind::IntLit(0, crate::c3c::token::IntSuffix::None),
                span: self.peek().span,
            };
        }
        let res = self.parse_assign_inner();
        self.leave_depth();
        res
    }

    fn parse_assign_inner(&mut self) -> Expr {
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

    pub(crate) fn parse_log_or(&mut self) -> Expr {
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

    pub(crate) fn parse_equality(&mut self) -> Expr {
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
            self.check_binary_precedence(op, &lhs, &rhs, span);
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
            self.check_binary_precedence(op, &lhs, &rhs, span);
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
            self.check_binary_precedence(BinaryOp::BitOr, &lhs, &rhs, span);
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
            self.check_binary_precedence(BinaryOp::BitXor, &lhs, &rhs, span);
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
            self.check_binary_precedence(BinaryOp::BitAnd, &lhs, &rhs, span);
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
            self.check_binary_precedence(op, &lhs, &rhs, span);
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

    fn check_binary_precedence(&mut self, op: BinaryOp, lhs: &Expr, rhs: &Expr, span: Span) {
        let is_bit =
            |o: BinaryOp| matches!(o, BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::BitAnd);
        let is_cmp = |o: BinaryOp| {
            matches!(
                o,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            )
        };
        let is_sh = |o: BinaryOp| matches!(o, BinaryOp::Shl | BinaryOp::Shr);
        let bad_child = |child: &Expr| -> bool {
            if self.grouped_spans.contains(&child.span) {
                return false;
            }
            let ExprKind::Binary { op: cop, .. } = child.kind else {
                return false;
            };
            (is_bit(op) && is_bit(cop) && cop != op)
                || (is_cmp(op) && is_cmp(cop))
                || (is_sh(op) && is_sh(cop))
        };
        if bad_child(lhs) || bad_child(rhs) {
            self.err(
                span,
                "You need to add explicit parentheses to clarify precedence.",
            );
        }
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
        if !self.enter_depth() {
            return Expr {
                kind: ExprKind::IntLit(0, crate::c3c::token::IntSuffix::None),
                span: self.peek().span,
            };
        }
        let res = self.parse_unary_inner();
        self.leave_depth();
        res
    }

    fn parse_unary_inner(&mut self) -> Expr {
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
        if *self.peek_kind() == TokenKind::BangBang {
            self.bump();
            let e = self.parse_unary();
            let span = start.merge(e.span);
            let inner = Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::LogNot,
                    expr: Box::new(e),
                },
                span,
            };
            return Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::LogNot,
                    expr: Box::new(inner),
                },
                span,
            };
        }
        let op = match self.peek_kind() {
            TokenKind::Minus => Some(UnaryOp::Neg),
            TokenKind::Plus => Some(UnaryOp::Pos),
            TokenKind::Bang => Some(UnaryOp::LogNot),
            TokenKind::Tilde => Some(UnaryOp::BitNot),
            TokenKind::Star => Some(UnaryOp::Deref),
            TokenKind::Amp => Some(UnaryOp::AddrOf),
            TokenKind::AmpAmp => Some(UnaryOp::TempAddrOf),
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
            Some(TokenKind::CtTypeof | TokenKind::CtTypefrom | TokenKind::CtEvalType) => {
                idx += 1;
                if matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::LParen)
                ) {
                    let mut d = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && d > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LParen => d += 1,
                            TokenKind::RParen => d -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
            }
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
                Some(TokenKind::AtIdent(s)) if s == "simd" => idx += 1,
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
        if after.is_some_and(|k| k.is_primitive_type()) {
            return true;
        }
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
                    | TokenKind::CtConstIdent(_)
                    | TokenKind::CtTypeIdent(_)
                    | TokenKind::HashIdent(_)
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
                    | TokenKind::AmpAmp
                    | TokenKind::PlusPlus
                    | TokenKind::MinusMinus
                    | TokenKind::Lengthof
                    | TokenKind::CtSizeof
                    | TokenKind::CtAlignof
                    | TokenKind::CtVaarg
                    | TokenKind::CtVacount
                    | TokenKind::CtVasplat
                    | TokenKind::CtEval
                    | TokenKind::CtFeature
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
                    let (args, body_params, body_param_types, mut end) = self.parse_call_args();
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
                        Some(crate::c3c::ast::TrailingBody {
                            params: body_params,
                            param_types: body_param_types,
                            stmts,
                        })
                    } else {
                        None
                    };
                    let mut is_pure_call = false;
                    if trailing_body.is_none() {
                        let mut saw_inline = false;
                        let mut saw_noinline = false;
                        while let TokenKind::AtIdent(s) = self.peek_kind().clone() {
                            if !matches!(s.as_str(), "inline" | "noinline" | "pure") {
                                break;
                            }
                            let at_tok = self.bump();
                            end = at_tok.span;
                            match s.as_str() {
                                "pure" => is_pure_call = true,
                                "inline" => saw_inline = true,
                                "noinline" => saw_noinline = true,
                                _ => {}
                            }
                            if saw_inline && saw_noinline {
                                self.err(
                                    at_tok.span,
                                    "'@inline' and '@noinline' cannot be combined.",
                                );
                            }
                        }
                    }
                    let span = expr.span.merge(end);
                    expr = Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                            trailing_body,
                            is_pure_call,
                        },
                        span,
                    };
                }
                TokenKind::Dot => {
                    self.bump();
                    if *self.peek_kind() == TokenKind::LBracket {
                        let dspan = expr.span;
                        let deref = Expr {
                            kind: ExprKind::Unary {
                                op: UnaryOp::MaybeDeref,
                                expr: Box::new(expr),
                            },
                            span: dspan,
                        };
                        expr = self.parse_index_or_slice(deref);
                        continue;
                    }
                    if self.eat(&TokenKind::CtEval) {
                        self.expect(&TokenKind::LParen, "`(`");
                        let name_expr = self.parse_expr();
                        let end = self.expect(&TokenKind::RParen, "`)`");
                        let span = expr.span.merge(end);
                        expr = Expr {
                            kind: ExprKind::FieldEval {
                                base: Box::new(expr),
                                name_expr: Box::new(name_expr),
                            },
                            span,
                        };
                        continue;
                    }
                    let is_at = matches!(self.peek_kind(), TokenKind::AtIdent(_));
                    let is_ct = matches!(self.peek_kind(), TokenKind::CtIdent(_));
                    let (name, nspan) = self.expect_any_ident("field or method name");
                    let name = if is_at {
                        format!("@{name}")
                    } else if is_ct {
                        format!("${name}")
                    } else {
                        name
                    };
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
                TokenKind::Tilde => {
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
        if self.eat(&TokenKind::Colon) {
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
                    is_len: true,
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

    fn parse_call_args(
        &mut self,
    ) -> (
        Vec<CallArg>,
        Vec<String>,
        Vec<Option<crate::c3c::ast::TypeExpr>>,
        Span,
    ) {
        self.expect(&TokenKind::LParen, "`(`");
        let mut args = Vec::new();
        let mut body_params = Vec::new();
        let mut body_param_types = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
            if self.eat(&TokenKind::Semi) {
                while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                    let (bty, bp) = self.parse_body_param_item(false);
                    body_param_types.push(bty);
                    body_params.push(bp);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                break;
            }
            let astart = self.peek().span;
            let mut name_expr = None;
            let name = if matches!(
                self.peek_kind(),
                TokenKind::Ident(_)
                    | TokenKind::CtIdent(_)
                    | TokenKind::CtConstIdent(_)
                    | TokenKind::CtTypeIdent(_)
                    | TokenKind::HashIdent(_)
            ) && *self.peek_at(1) == TokenKind::Colon
            {
                let is_ct = matches!(
                    self.peek_kind(),
                    TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
                );
                let (n, _) = self.expect_any_ident("argument name");
                self.bump(); // `:`
                Some(if is_ct { format!("${n}") } else { n })
            } else if *self.peek_kind() == TokenKind::CtEval && self.looks_like_ct_eval_named_arg()
            {
                self.bump(); // `$eval`
                self.expect(&TokenKind::LParen, "`(`");
                let ne = self.parse_expr();
                self.expect(&TokenKind::RParen, "`)`");
                self.expect(&TokenKind::Colon, "`:`");
                name_expr = Some(ne);
                None
            } else {
                None
            };
            let is_splat = self.eat(&TokenKind::Ellipsis);
            let value = self.parse_expr();
            let aend = value.span;
            args.push(CallArg {
                name,
                name_expr,
                value,
                is_splat,
                span: astart.merge(aend),
            });
            if !self.eat(&TokenKind::Comma) && *self.peek_kind() != TokenKind::Semi {
                break;
            }
        }
        let end = self.expect(&TokenKind::RParen, "`)`");
        (args, body_params, body_param_types, end)
    }

    fn looks_like_ct_eval_named_arg(&self) -> bool {
        if *self.peek_at(1) != TokenKind::LParen {
            return false;
        }
        let mut depth = 1usize;
        let mut idx = 2usize;
        while depth > 0 && !matches!(self.peek_at(idx), TokenKind::Eof) {
            match self.peek_at(idx) {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => depth -= 1,
                _ => {}
            }
            idx += 1;
        }
        *self.peek_at(idx) == TokenKind::Colon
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
            TokenKind::BytesLit(mut bytes) => {
                self.bump();
                let mut span = tok.span;
                while let TokenKind::BytesLit(more) = self.peek_kind().clone() {
                    let s2 = self.bump().span;
                    bytes.extend_from_slice(&more);
                    span = span.merge(s2);
                }
                Expr {
                    kind: ExprKind::BytesLit(bytes),
                    span,
                }
            }
            TokenKind::LParen => {
                self.bump();
                let mut e = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                e.span = tok.span.merge(end);
                self.grouped_spans.insert(e.span);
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
                let mut exprs = Vec::new();
                while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                    if self.looks_like_typed_var_bind() {
                        let ty = self.parse_type();
                        let (vname, vsp) = self.expect_any_ident("variable name");
                        let init = if self.eat(&TokenKind::Eq) {
                            Some(self.parse_expr())
                        } else {
                            None
                        };
                        let end_sp = init.as_ref().map(|e| e.span).unwrap_or(vsp);
                        let vd_span = ty.span.merge(end_sp);
                        exprs.push(Expr {
                            kind: ExprKind::StmtExpr(alloc::vec![crate::c3c::ast::Stmt {
                                kind: crate::c3c::ast::StmtKind::VarDecl(
                                    crate::c3c::ast::VarDecl {
                                        ty: Some(ty),
                                        name: vname,
                                        init,
                                        is_const: false,
                                        is_static: false,
                                        is_tlocal: false,
                                        is_extern: false,
                                        no_init: false,
                                        attrs: Vec::new(),
                                        span: vd_span,
                                    }
                                ),
                                span: vd_span,
                            }]),
                            span: vd_span,
                        });
                    } else {
                        exprs.push(self.parse_expr());
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtDefined(exprs),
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
                let mut feat_e = self.parse_expr();
                while self.eat(&TokenKind::Comma) {
                    let rhs = self.parse_expr();
                    let sp = feat_e.span.merge(rhs.span);
                    feat_e = Expr {
                        kind: ExprKind::Binary {
                            op: BinaryOp::BitOr,
                            lhs: Box::new(feat_e),
                            rhs: Box::new(rhs),
                        },
                        span: sp,
                    };
                }
                let end = self.expect(&TokenKind::RParen, "`)`");
                Expr {
                    kind: ExprKind::CtFeature(Box::new(feat_e)),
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
            TokenKind::CtVaarg => self.parse_ct_vaarg_expr(tok.span),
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
                if name != "FUNCTION" && self.eat(&TokenKind::LParen) {
                    while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                        let _is_splat = self.eat(&TokenKind::Ellipsis);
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
            // Primitive and compile-time type properties: `int::max`, `int.sizeof`, `$Typeof(x)::kind`
            ref k if k.is_primitive_type() => {
                let ty = self.parse_type();
                self.parse_type_prop_or_typed_init(ty)
            }
            TokenKind::TypeIdent(_)
            | TokenKind::CtTypeIdent(_)
            | TokenKind::CtTypeof
            | TokenKind::CtTypefrom
            | TokenKind::CtEvalType => {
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

    fn parse_ct_vaarg_expr(&mut self, span: Span) -> Expr {
        self.bump();
        if self.eat(&TokenKind::LParen) {
            let e = self.parse_expr();
            let end = self.expect(&TokenKind::RParen, "`)`");
            return Expr {
                kind: ExprKind::CtVaarg(Box::new(e)),
                span: span.merge(end),
            };
        }
        if !self.eat(&TokenKind::LBracket) {
            return Expr {
                kind: ExprKind::CtVasplat(None),
                span,
            };
        }
        if self.eat(&TokenKind::DotDot) || self.eat(&TokenKind::Colon) {
            let is_len = self.tokens[self.pos - 1].kind == TokenKind::Colon;
            let hi = if *self.peek_kind() == TokenKind::RBracket {
                None
            } else {
                let _from_end = self.eat(&TokenKind::Caret);
                let h = self.parse_expr();
                Some(Box::new(if is_len {
                    Expr {
                        kind: ExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(h),
                            rhs: Box::new(Expr {
                                kind: ExprKind::IntLit(1, crate::c3c::token::IntSuffix::None),
                                span,
                            }),
                        },
                        span,
                    }
                } else {
                    h
                }))
            };
            let end = self.expect(&TokenKind::RBracket, "`]`");
            return Expr {
                kind: ExprKind::CtVasplat(Some(crate::c3c::ast::VasplatRange {
                    lo: None,
                    hi,
                    single: false,
                })),
                span: span.merge(end),
            };
        }
        let lo_from_end = self.eat(&TokenKind::Caret);
        let lo = self.parse_expr();
        let lo = if lo_from_end {
            Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(Expr {
                        kind: ExprKind::CtVacount,
                        span: lo.span,
                    }),
                    rhs: Box::new(lo),
                },
                span,
            }
        } else {
            lo
        };
        if self.eat(&TokenKind::DotDot) || self.eat(&TokenKind::Colon) {
            let is_len = self.tokens[self.pos - 1].kind == TokenKind::Colon;
            let hi = if *self.peek_kind() == TokenKind::RBracket {
                None
            } else {
                let hi_from_end = self.eat(&TokenKind::Caret);
                let h = self.parse_expr();
                let h = if hi_from_end {
                    Expr {
                        kind: ExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(Expr {
                                kind: ExprKind::CtVacount,
                                span: h.span,
                            }),
                            rhs: Box::new(h),
                        },
                        span,
                    }
                } else if is_len {
                    Expr {
                        kind: ExprKind::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(Expr {
                                kind: ExprKind::Binary {
                                    op: BinaryOp::Add,
                                    lhs: Box::new(lo.clone()),
                                    rhs: Box::new(h),
                                },
                                span,
                            }),
                            rhs: Box::new(Expr {
                                kind: ExprKind::IntLit(1, crate::c3c::token::IntSuffix::None),
                                span,
                            }),
                        },
                        span,
                    }
                } else {
                    h
                };
                Some(Box::new(h))
            };
            let end = self.expect(&TokenKind::RBracket, "`]`");
            Expr {
                kind: ExprKind::CtVasplat(Some(crate::c3c::ast::VasplatRange {
                    lo: Some(Box::new(lo)),
                    hi,
                    single: false,
                })),
                span: span.merge(end),
            }
        } else {
            let end = self.expect(&TokenKind::RBracket, "`]`");
            Expr {
                kind: ExprKind::CtVaarg(Box::new(lo)),
                span: span.merge(end),
            }
        }
    }

    fn parse_type_prop_or_typed_init(&mut self, ty: TypeExpr) -> Expr {
        if matches!(self.peek_kind(), TokenKind::Dot | TokenKind::Scope) {
            self.bump();
            if self.eat(&TokenKind::CtEval) {
                self.expect(&TokenKind::LParen, "`(`");
                let prop_expr = self.parse_expr();
                let end = self.expect(&TokenKind::RParen, "`)`");
                let span = ty.span.merge(end);
                return Expr {
                    kind: ExprKind::TypePropEval {
                        ty,
                        prop_expr: Box::new(prop_expr),
                    },
                    span,
                };
            }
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
        let is_hash = matches!(self.peek_kind(), TokenKind::HashIdent(_));
        let (first, first_span) = self.expect_any_ident("identifier");
        let first = if is_at {
            format!("@{first}")
        } else if is_ct {
            format!("${first}")
        } else if is_hash {
            format!("#{first}")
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
                && matches!(self.peek_at(1), TokenKind::Dot | TokenKind::Scope)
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
        let (params, is_variadic) = self.parse_param_list();
        self.validate_fn_params(&params, is_variadic, false, false, false, true, start);
        let attrs = self.parse_attributes();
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
                attrs,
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
            let is_splat = self.eat(&TokenKind::Ellipsis);
            let (designator, value) =
                if !is_splat && matches!(self.peek_kind(), TokenKind::Dot | TokenKind::LBracket) {
                    let mut parts = Vec::new();
                    while matches!(self.peek_kind(), TokenKind::Dot | TokenKind::LBracket) {
                        if self.eat(&TokenKind::Dot) {
                            if self.eat(&TokenKind::CtEval) {
                                self.expect(&TokenKind::LParen, "`(`");
                                let fe = self.parse_expr();
                                self.expect(&TokenKind::RParen, "`)`");
                                parts.push(Designator::FieldEval(fe));
                            } else if matches!(
                                self.peek_kind(),
                                TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
                            ) {
                                let (n, sp) = self.expect_any_ident("field name");
                                parts.push(Designator::FieldEval(Expr {
                                    kind: ExprKind::Ident(format!("${n}")),
                                    span: sp,
                                }));
                            } else {
                                let (fname, _) = self.expect_any_ident("field name");
                                parts.push(Designator::Field(fname));
                            }
                        } else if self.eat(&TokenKind::LBracket) {
                            let idx = self.parse_expr();
                            let des = if self.eat(&TokenKind::DotDot) {
                                let hi = self.parse_expr();
                                Designator::IndexRange(idx, hi)
                            } else {
                                Designator::Index(idx)
                            };
                            self.expect(&TokenKind::RBracket, "`]`");
                            parts.push(des);
                        }
                    }
                    let des = if parts.len() == 1 {
                        Some(parts.pop().unwrap())
                    } else {
                        Some(Designator::Nested(parts))
                    };
                    if self.eat(&TokenKind::Eq) {
                        (des, self.parse_expr())
                    } else {
                        // C3 boolean shorthand `{ .flag }` means `{ .flag = true }`.
                        (
                            des,
                            Expr {
                                kind: ExprKind::BoolLit(true),
                                span: self.prev_span(),
                            },
                        )
                    }
                } else {
                    (None, self.parse_expr())
                };
            let eend = value.span;
            elems.push(InitElem {
                designator,
                is_splat,
                value,
                span: estart.merge(eend),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace, "`}`");
        let mut has_designated = false;
        let mut has_unnamed = false;
        let mut reported_dup = false;
        for (i, el) in elems.iter().enumerate() {
            if el.is_splat || matches!(el.value.kind, ExprKind::CtVasplat(_)) {
                continue;
            }
            if let Some(ref des) = el.designator {
                if has_unnamed {
                    self.err(
                        el.span,
                        "Cannot mix named/indexed designators and unnamed values in the same initializer.",
                    );
                    break;
                }
                has_designated = true;
                if !reported_dup
                    && elems[..i].iter().any(|prev| {
                        !prev.is_splat
                            && prev
                                .designator
                                .as_ref()
                                .is_some_and(|pd| designators_syntactic_match(des, pd))
                    })
                {
                    self.err(
                        el.span,
                        "This element is assigned twice in the same initializer.",
                    );
                    reported_dup = true;
                }
            } else {
                if has_designated {
                    self.err(
                        el.span,
                        "Cannot mix named/indexed designators and unnamed values in the same initializer.",
                    );
                    break;
                }
                has_unnamed = true;
            }
        }
        (elems, end)
    }
}

fn designators_syntactic_match(a: &Designator, b: &Designator) -> bool {
    let pa: &[Designator] = match a {
        Designator::Nested(v) => v.as_slice(),
        s => core::slice::from_ref(s),
    };
    let pb: &[Designator] = match b {
        Designator::Nested(v) => v.as_slice(),
        s => core::slice::from_ref(s),
    };
    if pa.len() != pb.len() {
        return false;
    }
    pa.iter().zip(pb.iter()).all(|(x, y)| match (x, y) {
        (Designator::Field(f1), Designator::Field(f2)) => f1 == f2,
        (Designator::Index(e1), Designator::Index(e2)) => const_int_lit_eq(e1, e2),
        (Designator::IndexRange(l1, h1), Designator::IndexRange(l2, h2)) => {
            const_int_lit_eq(l1, l2) && const_int_lit_eq(h1, h2)
        }
        _ => false,
    })
}

fn const_int_lit_eq(a: &Expr, b: &Expr) -> bool {
    matches!((&a.kind, &b.kind), (ExprKind::IntLit(v1, _), ExprKind::IntLit(v2, _)) if v1 == v2)
}
