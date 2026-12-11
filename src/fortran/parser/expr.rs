//! Expression parser with Fortran 90 operator precedence, array constructors,
//! complex literals, array sections, substrings, and component references.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::span::Span;
use crate::fortran::token::{Token, TokenKind};

use super::decl::parse_optional_delimited_type_spec;

const MAX_EXPR_DEPTH: usize = 128;

/// Token cursor over a single logical statement.
pub(crate) struct StmtCursor<'a> {
    pub tokens: &'a [Token],
    pub pos: usize,
    pub stmt_span: Span,
    pub depth: usize,
}

impl<'a> StmtCursor<'a> {
    pub fn new(tokens: &'a [Token], stmt_span: Span) -> Self {
        Self {
            tokens,
            pos: 0,
            stmt_span,
            depth: 0,
        }
    }

    pub fn sub(&self, tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            pos: 0,
            stmt_span: self.stmt_span,
            depth: self.depth + 1,
        }
    }

    pub fn expect_eof(&self) -> Result<(), FortranError> {
        if let Some(tok) = self.peek() {
            return Err(FortranError::new(
                Phase::Parse,
                tok.span,
                format!("unexpected trailing token `{:?}`", tok.kind),
            ));
        }
        Ok(())
    }

    pub fn enter_depth(&mut self) -> Result<(), FortranError> {
        self.depth += 1;
        if self.depth > MAX_EXPR_DEPTH {
            return Err(FortranError::new(
                Phase::Parse,
                self.cur_span(),
                "expression nesting depth exceeded",
            ));
        }
        Ok(())
    }

    pub fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub fn is_eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    pub fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.pos)
    }

    pub fn peek_n(&self, n: usize) -> Option<&'a Token> {
        self.tokens.get(self.pos + n)
    }

    pub fn cur_span(&self) -> Span {
        self.peek()
            .map(|t| t.span)
            .or_else(|| self.tokens.last().map(|t| t.span))
            .unwrap_or(self.stmt_span)
    }

    pub fn advance(&mut self) -> Option<&'a Token> {
        let tok = self.tokens.get(self.pos)?;
        self.pos += 1;
        Some(tok)
    }

    pub fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.peek().is_some_and(|t| &t.kind == kind) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub fn eat_ident(&mut self, kw: &str) -> bool {
        if self.peek().is_some_and(|t| t.is_ident(kw)) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub fn expect(&mut self, kind: &TokenKind, what: &str) -> Result<Span, FortranError> {
        if let Some(tok) = self.peek()
            && &tok.kind == kind
        {
            let sp = tok.span;
            self.pos += 1;
            return Ok(sp);
        }
        Err(FortranError::new(
            Phase::Parse,
            self.cur_span(),
            format!("expected {what}"),
        ))
    }

    pub fn expect_ident(&mut self) -> Result<(String, Span), FortranError> {
        if let Some(tok) = self.peek()
            && let TokenKind::Ident(s) = &tok.kind
        {
            let sp = tok.span;
            let name = s.clone();
            self.pos += 1;
            return Ok((name, sp));
        }
        Err(FortranError::new(
            Phase::Parse,
            self.cur_span(),
            "expected identifier",
        ))
    }

    pub fn expect_int_label(&mut self) -> Result<u32, FortranError> {
        if let Some(tok) = self.peek()
            && let TokenKind::IntLit { value, kind: None } = &tok.kind
            && *value >= 0
            && *value <= u32::MAX as i128
        {
            let v = *value as u32;
            self.pos += 1;
            return Ok(v);
        }
        Err(FortranError::new(
            Phase::Parse,
            self.cur_span(),
            "expected statement label",
        ))
    }
}

/// Find the index of a matching `)` or `]` starting from the open delimiter at `open_idx`.
pub(crate) fn find_matching_delim(tokens: &[Token], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, tok) in tokens.iter().enumerate().skip(open_idx) {
        match tok.kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::ArrayOpen => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::ArrayClose => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Check if a token slice contains a top-level `=` (outside parentheses/brackets).
pub(crate) fn find_top_level(tokens: &[Token], target: &TokenKind) -> Option<usize> {
    let mut depth = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        match &tok.kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::ArrayOpen => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::ArrayClose => {
                depth = depth.saturating_sub(1);
            }
            k if depth == 0 && k == target => return Some(i),
            _ => {}
        }
    }
    None
}

/// Find a top-level `target` token before the first unmatched closing delimiter.
pub(crate) fn find_top_level_in_delim(tokens: &[Token], target: &TokenKind) -> Option<usize> {
    let mut depth = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        match &tok.kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::ArrayOpen => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::ArrayClose => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            k if depth == 0 && k == target => return Some(i),
            _ => {}
        }
    }
    None
}

/// Parse a full Fortran expression (lowest precedence: defined binary operator).
pub(crate) fn parse_expr(c: &mut StmtCursor<'_>) -> Result<Expr, FortranError> {
    parse_prec(c, 1)
}

fn binary_op_prec(kind: &TokenKind) -> Option<(u8, bool)> {
    match kind {
        TokenKind::DefinedOp(_) => Some((1, false)),
        TokenKind::Eqv | TokenKind::Neqv => Some((2, false)),
        TokenKind::Or => Some((3, false)),
        TokenKind::And => Some((4, false)),
        TokenKind::Eq
        | TokenKind::Ne
        | TokenKind::Lt
        | TokenKind::Le
        | TokenKind::Gt
        | TokenKind::Ge => Some((6, false)),
        TokenKind::Concat => Some((7, false)),
        TokenKind::Plus | TokenKind::Minus => Some((8, false)),
        TokenKind::Star | TokenKind::Slash => Some((9, false)),
        TokenKind::Power => Some((10, true)),
        _ => None,
    }
}

fn token_to_binary_op(kind: &TokenKind) -> BinaryOp {
    match kind {
        TokenKind::DefinedOp(op) => BinaryOp::Defined(op.clone()),
        TokenKind::Eqv => BinaryOp::Eqv,
        TokenKind::Neqv => BinaryOp::Neqv,
        TokenKind::Or => BinaryOp::Or,
        TokenKind::And => BinaryOp::And,
        TokenKind::Eq => BinaryOp::Eq,
        TokenKind::Ne => BinaryOp::Ne,
        TokenKind::Lt => BinaryOp::Lt,
        TokenKind::Le => BinaryOp::Le,
        TokenKind::Gt => BinaryOp::Gt,
        TokenKind::Ge => BinaryOp::Ge,
        TokenKind::Concat => BinaryOp::Concat,
        TokenKind::Plus => BinaryOp::Add,
        TokenKind::Minus => BinaryOp::Sub,
        TokenKind::Star => BinaryOp::Mul,
        TokenKind::Slash => BinaryOp::Div,
        TokenKind::Power => BinaryOp::Power,
        _ => unreachable!(),
    }
}

/// Precedence-climbing expression parser implementing ISO Fortran 90 operator
/// precedence (1: defined binary, 2: eqv/neqv, 3: or, 4: and, 5: not,
/// 6: relational, 7: concat, 8: add/sub, 9: mul/div, 10: right-assoc power,
/// 11: defined unary).
fn parse_prec(c: &mut StmtCursor<'_>, min_prec: u8) -> Result<Expr, FortranError> {
    c.enter_depth()?;
    let res = parse_prec_inner(c, min_prec);
    c.leave_depth();
    res
}

fn parse_prec_inner(c: &mut StmtCursor<'_>, min_prec: u8) -> Result<Expr, FortranError> {
    let mut lhs = match c.peek() {
        Some(tok) if tok.kind == TokenKind::Not && min_prec <= 5 => {
            let start = tok.span;
            c.pos += 1;
            let inner = parse_prec(c, 5)?;
            let sp = start.merge(inner.span);
            Expr::new(
                ExprKind::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(inner),
                },
                sp,
            )
        }
        Some(tok) if matches!(tok.kind, TokenKind::Plus | TokenKind::Minus) => {
            let start = tok.span;
            let op = if tok.kind == TokenKind::Plus {
                UnaryOp::Plus
            } else {
                UnaryOp::Minus
            };
            c.pos += 1;
            let inner = parse_prec(c, min_prec.max(9))?;
            let sp = start.merge(inner.span);
            Expr::new(
                ExprKind::Unary {
                    op,
                    expr: Box::new(inner),
                },
                sp,
            )
        }
        Some(tok) if matches!(tok.kind, TokenKind::DefinedOp(_)) => {
            let start = tok.span;
            let TokenKind::DefinedOp(op) = &tok.kind else {
                unreachable!()
            };
            let op = op.clone();
            c.pos += 1;
            let inner = parse_prec(c, 11)?;
            let sp = start.merge(inner.span);
            Expr::new(
                ExprKind::Unary {
                    op: UnaryOp::Defined(op),
                    expr: Box::new(inner),
                },
                sp,
            )
        }
        _ => parse_postfix(c)?,
    };

    while let Some(tok) = c.peek() {
        let Some((prec, right_assoc)) = binary_op_prec(&tok.kind) else {
            break;
        };
        if prec < min_prec {
            break;
        }
        let op = token_to_binary_op(&tok.kind);
        c.pos += 1;
        let next_min = if right_assoc { prec } else { prec + 1 };
        let rhs = parse_prec(c, next_min)?;
        let sp = lhs.span.merge(rhs.span);
        lhs = Expr::new(
            ExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            sp,
        );
    }
    Ok(lhs)
}

pub(crate) fn parse_postfix(c: &mut StmtCursor<'_>) -> Result<Expr, FortranError> {
    let mut expr = parse_primary(c)?;
    loop {
        if c.eat(&TokenKind::Percent) {
            let (field, fspan) = c.expect_ident()?;
            let sp = expr.span.merge(fspan);
            expr = Expr::new(
                ExprKind::Member {
                    base: Box::new(expr),
                    field,
                },
                sp,
            );
        } else if c.eat(&TokenKind::LParen) {
            let args = parse_call_or_index_args(c)?;
            let end_sp = c.expect(&TokenKind::RParen, "`)`")?;
            let sp = expr.span.merge(end_sp);
            // If `expr` is already a CallOrIndex or StringLit and `args` is a single
            // colon triplet without stride, record as explicit `Substring`.
            if matches!(
                expr.kind,
                ExprKind::CallOrIndex { .. } | ExprKind::StringLit { .. }
            ) && args.len() == 1
                && let CallArg::Triplet {
                    start,
                    end,
                    stride: None,
                } = &args[0]
            {
                expr = Expr::new(
                    ExprKind::Substring {
                        base: Box::new(expr),
                        start: start.clone(),
                        end: end.clone(),
                    },
                    sp,
                );
            } else {
                expr = Expr::new(
                    ExprKind::CallOrIndex {
                        base: Box::new(expr),
                        args,
                    },
                    sp,
                );
            }
        } else {
            break;
        }
    }
    Ok(expr)
}

fn parse_primary(c: &mut StmtCursor<'_>) -> Result<Expr, FortranError> {
    let Some(tok) = c.peek() else {
        return Err(FortranError::new(
            Phase::Parse,
            c.cur_span(),
            "expected expression",
        ));
    };
    let sp = tok.span;
    match &tok.kind {
        TokenKind::IntLit { value, kind } => {
            let e = Expr::new(
                ExprKind::IntLit {
                    value: *value,
                    kind: kind.clone(),
                },
                sp,
            );
            c.pos += 1;
            Ok(e)
        }
        TokenKind::RealLit {
            text,
            is_double,
            kind,
        } => {
            let e = Expr::new(
                ExprKind::RealLit {
                    text: text.clone(),
                    is_double: *is_double,
                    kind: kind.clone(),
                },
                sp,
            );
            c.pos += 1;
            Ok(e)
        }
        TokenKind::BozLit { radix, digits } => {
            let e = Expr::new(
                ExprKind::BozLit {
                    radix: *radix,
                    digits: digits.clone(),
                },
                sp,
            );
            c.pos += 1;
            Ok(e)
        }
        TokenKind::StringLit { value, kind } => {
            let e = Expr::new(
                ExprKind::StringLit {
                    value: value.clone(),
                    kind: kind.clone(),
                },
                sp,
            );
            c.pos += 1;
            Ok(e)
        }
        TokenKind::LogicalLit { value, kind } => {
            let e = Expr::new(
                ExprKind::LogicalLit {
                    value: *value,
                    kind: kind.clone(),
                },
                sp,
            );
            c.pos += 1;
            Ok(e)
        }
        TokenKind::Ident(name) => {
            let e = Expr::new(ExprKind::Var(name.clone()), sp);
            c.pos += 1;
            Ok(e)
        }
        TokenKind::LParen => {
            c.pos += 1;
            let first = parse_expr(c)?;
            if c.eat(&TokenKind::Comma) {
                // Complex literal `(re, im)`.
                let im = parse_expr(c)?;
                let end_sp = c.expect(&TokenKind::RParen, "`)`")?;
                Ok(Expr::new(
                    ExprKind::ComplexLit {
                        re: Box::new(first),
                        im: Box::new(im),
                    },
                    sp.merge(end_sp),
                ))
            } else {
                let end_sp = c.expect(&TokenKind::RParen, "`)`")?;
                Ok(Expr::new(
                    ExprKind::Paren(Box::new(first)),
                    sp.merge(end_sp),
                ))
            }
        }
        TokenKind::ArrayOpen => {
            c.pos += 1;
            parse_array_ctor(c, sp, TokenKind::ArrayClose)
        }
        TokenKind::LBracket => {
            c.pos += 1;
            parse_array_ctor(c, sp, TokenKind::RBracket)
        }
        _ => Err(FortranError::new(
            Phase::Parse,
            sp,
            format!("unexpected token in expression: {:?}", tok.kind),
        )),
    }
}

fn parse_array_ctor(
    c: &mut StmtCursor<'_>,
    start_sp: Span,
    close: TokenKind,
) -> Result<Expr, FortranError> {
    // Optional F2003 type-spec prefix `[ real(8) :: ... ]` or `[ point :: ... ]`.
    let type_spec = parse_optional_delimited_type_spec(c, true)?;

    let mut items = Vec::new();
    if !c.peek().is_some_and(|t| t.kind == close) {
        loop {
            items.push(parse_array_ctor_item(c)?);
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
    }
    let end_sp = c.expect(&close, "closing array constructor delimiter")?;
    Ok(Expr::new(
        ExprKind::ArrayCtor { type_spec, items },
        start_sp.merge(end_sp),
    ))
}

fn parse_array_ctor_item(c: &mut StmtCursor<'_>) -> Result<ArrayCtorItem, FortranError> {
    if let Some(imp) =
        try_parse_implied_do(c, parse_array_ctor_item, |items, var, start, end, step| {
            ArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            }
        })?
    {
        return Ok(imp);
    }
    Ok(ArrayCtorItem::Expr(parse_expr(c)?))
}

/// Parse a parenthesized implied-DO `( item_list , var = lo , hi [, step] )` when present.
/// Returns `Ok(None)` without advancing when `(...)` has no top-level `, ident =`;
/// commits and propagates errors once matched to prevent exponential backtracking.
pub(crate) fn try_parse_implied_do<T>(
    c: &mut StmtCursor<'_>,
    parse_item: fn(&mut StmtCursor<'_>) -> Result<T, FortranError>,
    build: fn(Vec<T>, String, Expr, Expr, Option<Expr>) -> T,
) -> Result<Option<T>, FortranError> {
    if !c.peek().is_some_and(|t| t.kind == TokenKind::LParen) {
        return Ok(None);
    }
    let open = c.pos;
    let Some(close) = find_matching_delim(c.tokens, open) else {
        return Ok(None);
    };
    let inner = &c.tokens[open + 1..close];
    let Some(eq_rel) = find_top_level(inner, &TokenKind::Assign) else {
        return Ok(None);
    };
    if eq_rel < 2
        || inner[eq_rel - 2].kind != TokenKind::Comma
        || !matches!(inner[eq_rel - 1].kind, TokenKind::Ident(_))
    {
        return Ok(None);
    }
    c.enter_depth()?;
    let res = (|| -> Result<T, FortranError> {
        c.pos = open + 1;
        let split_comma = open + 1 + eq_rel - 2;
        let mut items = Vec::new();
        let mut sub = c.sub(&c.tokens[c.pos..split_comma]);
        while !sub.is_eof() {
            items.push(parse_item(&mut sub)?);
            if !sub.eat(&TokenKind::Comma) {
                break;
            }
        }
        sub.expect_eof()?;
        c.pos = split_comma + 1;
        let (var, _) = c.expect_ident()?;
        c.expect(&TokenKind::Assign, "`=`")?;
        let start = parse_expr(c)?;
        c.expect(&TokenKind::Comma, "`,`")?;
        let end = parse_expr(c)?;
        let step = if c.eat(&TokenKind::Comma) {
            Some(parse_expr(c)?)
        } else {
            None
        };
        c.expect(&TokenKind::RParen, "`)`")?;
        Ok(build(items, var, start, end, step))
    })();
    c.leave_depth();
    res.map(Some)
}

/// Parse arguments inside `(...)` for calls, array subscripts, and array sections.
pub(crate) fn parse_call_or_index_args(
    c: &mut StmtCursor<'_>,
) -> Result<Vec<CallArg>, FortranError> {
    let mut args = Vec::new();
    if c.peek().is_some_and(|t| t.kind == TokenKind::RParen) {
        return Ok(args);
    }
    loop {
        args.push(parse_one_call_arg(c)?);
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    Ok(args)
}

fn try_parse_triplet_tail(
    c: &mut StmtCursor<'_>,
    start: Option<Box<Expr>>,
) -> Result<Option<CallArg>, FortranError> {
    if c.eat(&TokenKind::Colon) {
        let end = if !matches!(
            c.peek().map(|t| &t.kind),
            None | Some(TokenKind::Comma | TokenKind::RParen | TokenKind::Colon)
        ) {
            Some(Box::new(parse_expr(c)?))
        } else {
            None
        };
        let stride = if c.eat(&TokenKind::Colon) {
            Some(Box::new(parse_expr(c)?))
        } else {
            None
        };
        Ok(Some(CallArg::Triplet { start, end, stride }))
    } else if c.eat(&TokenKind::DoubleColon) {
        let stride = Some(Box::new(parse_expr(c)?));
        Ok(Some(CallArg::Triplet {
            start,
            end: None,
            stride,
        }))
    } else {
        Ok(None)
    }
}

pub(crate) fn parse_one_call_arg(c: &mut StmtCursor<'_>) -> Result<CallArg, FortranError> {
    // Alternate return actual argument `*100`.
    if c.peek().is_some_and(|t| t.kind == TokenKind::Star)
        && c.peek_n(1)
            .is_some_and(|t| matches!(t.kind, TokenKind::IntLit { .. }))
    {
        c.pos += 1;
        let lbl = c.expect_int_label()?;
        return Ok(CallArg::AltReturn(lbl));
    }
    // Leading `:` or `::` -> triplet `:`, `:hi`, `:hi:step`, `::step`.
    if let Some(tri) = try_parse_triplet_tail(c, None)? {
        return Ok(tri);
    }

    // Keyword argument `ident = expr` (or `ident = *label`).
    if let Some(t0) = c.peek()
        && let TokenKind::Ident(kw) = &t0.kind
        && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
    {
        let kw = kw.clone();
        c.pos += 2;
        let expr = parse_expr(c)?;
        return Ok(CallArg::Value {
            keyword: Some(kw),
            expr,
        });
    }

    let first = parse_expr(c)?;
    if matches!(
        c.peek().map(|t| &t.kind),
        Some(TokenKind::Colon | TokenKind::DoubleColon)
    ) {
        return Ok(try_parse_triplet_tail(c, Some(Box::new(first)))?
            .expect("leading colon produces triplet"));
    }
    Ok(CallArg::Value {
        keyword: None,
        expr: first,
    })
}
