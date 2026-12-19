//! Parser for Fortran 90/77 specification and declaration statements.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::span::Span;
use crate::fortran::token::{Token, TokenKind};

use super::expr::{
    StmtCursor, find_matching_delim, find_top_level, find_top_level_in_delim, parse_expr,
    parse_postfix, try_parse_implied_do,
};

/// Try to parse a type specifier at the current cursor position (`INTEGER`, `REAL`,
/// `DOUBLE PRECISION`, `COMPLEX`, `DOUBLE COMPLEX`, `LOGICAL`, `CHARACTER`, `TYPE(name)`).
/// Restores `c.pos` if no valid type specifier matches.
pub(crate) fn try_parse_type_spec_prefix(c: &mut StmtCursor<'_>) -> Option<TypeSpec> {
    let saved = c.pos;
    let res = try_parse_type_spec_prefix_inner(c);
    if res.is_none() {
        c.pos = saved;
    }
    res
}

/// Parse an optional `type-spec ::` prefix inside an enclosing delimiter
/// (`[ real(8) :: ... ]`, `ALLOCATE(point :: ...)`, `DO CONCURRENT (integer :: ...)`).
/// Scans for a top-level `::` before parsing so nested constructors never backtrack.
pub(crate) fn parse_optional_delimited_type_spec(
    c: &mut StmtCursor<'_>,
    allow_bare_derived: bool,
) -> Result<Option<TypeSpec>, FortranError> {
    let Some(dc) = find_top_level_in_delim(&c.tokens[c.pos..], &TokenKind::DoubleColon) else {
        return Ok(None);
    };
    let prefix = &c.tokens[c.pos..c.pos + dc];
    let mut sub = c.sub(prefix);
    if let Some(ts) = try_parse_type_spec_prefix(&mut sub)
        && sub.is_eof()
    {
        c.pos += dc + 1;
        return Ok(Some(ts));
    }
    if allow_bare_derived
        && prefix.len() == 1
        && let TokenKind::Ident(name) = &prefix[0].kind
    {
        c.pos += dc + 1;
        return Ok(Some(TypeSpec::Derived(name.clone())));
    }
    Err(FortranError::new(
        Phase::Parse,
        c.cur_span(),
        "invalid type specifier before `::`",
    ))
}

fn try_parse_type_spec_prefix_inner(c: &mut StmtCursor<'_>) -> Option<TypeSpec> {
    let kw = c.peek()?.as_ident()?;
    match kw {
        "integer" => {
            c.pos += 1;
            let (kind, _) = parse_optional_kind_or_star(c).ok()?;
            Some(TypeSpec::Integer { kind })
        }
        "real" => {
            c.pos += 1;
            let (kind, _) = parse_optional_kind_or_star(c).ok()?;
            Some(TypeSpec::Real { kind })
        }
        "double" => {
            c.pos += 1;
            if c.eat_ident("precision") {
                Some(TypeSpec::DoublePrecision)
            } else if c.eat_ident("complex") {
                Some(TypeSpec::DoubleComplex)
            } else {
                None
            }
        }
        "doubleprecision" => {
            c.pos += 1;
            Some(TypeSpec::DoublePrecision)
        }
        "doublecomplex" => {
            c.pos += 1;
            Some(TypeSpec::DoubleComplex)
        }
        "complex" => {
            c.pos += 1;
            let (kind, is_byte_star) = parse_optional_kind_or_star(c).ok()?;
            Some(TypeSpec::Complex { kind, is_byte_star })
        }
        "logical" => {
            c.pos += 1;
            let (kind, _) = parse_optional_kind_or_star(c).ok()?;
            Some(TypeSpec::Logical { kind })
        }
        "character" => {
            c.pos += 1;
            let (len, kind) = parse_optional_char_selector(c).ok()?;
            Some(TypeSpec::Character { len, kind })
        }
        "type" => {
            if c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen) {
                c.pos += 2;
                let (name, _) = c.expect_ident().ok()?;
                if !c.eat(&TokenKind::RParen) {
                    return None;
                }
                Some(TypeSpec::Derived(name))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Parse optional `*n` or `( [KIND=] expr )` after INTEGER / REAL / COMPLEX / LOGICAL.
/// Returns `(expr, is_byte_star)`.
fn parse_optional_kind_or_star(
    c: &mut StmtCursor<'_>,
) -> Result<(Option<Box<Expr>>, bool), FortranError> {
    if c.eat(&TokenKind::Star) {
        // Legacy `INTEGER*4`, `REAL*8`, `COMPLEX*16`, `REAL*(8)`.
        if c.eat(&TokenKind::LParen) {
            let e = parse_expr(c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
            return Ok((Some(Box::new(e)), true));
        }
        let e = parse_star_int(c)?;
        return Ok((Some(Box::new(e)), true));
    }
    if c.eat(&TokenKind::LParen) {
        if c.peek().is_some_and(|t| t.is_ident("kind"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
        }
        let e = parse_expr(c)?;
        c.expect(&TokenKind::RParen, "`)`")?;
        return Ok((Some(Box::new(e)), false));
    }
    Ok((None, false))
}

fn parse_star_int(c: &mut StmtCursor<'_>) -> Result<Expr, FortranError> {
    let Some(tok) = c.peek() else {
        return Err(FortranError::new(
            Phase::Parse,
            c.cur_span(),
            "expected byte size after `*`",
        ));
    };
    if let TokenKind::IntLit { value, kind } = &tok.kind {
        let sp = tok.span;
        let e = Expr::new(
            ExprKind::IntLit {
                value: *value,
                kind: kind.clone(),
            },
            sp,
        );
        c.pos += 1;
        Ok(e)
    } else {
        Err(FortranError::new(
            Phase::Parse,
            tok.span,
            "expected integer byte width after `*`",
        ))
    }
}

/// Parse optional character selector: `*n`, `*(*)`, `*(expr)`, or `( [LEN=]len [, [KIND=]kind] )`.
fn parse_optional_char_selector(
    c: &mut StmtCursor<'_>,
) -> Result<(Option<CharLenSpec>, Option<Box<Expr>>), FortranError> {
    if c.eat(&TokenKind::Star) {
        let len = parse_char_star_len(c)?;
        return Ok((Some(len), None));
    }
    if !c.eat(&TokenKind::LParen) {
        return Ok((None, None));
    }
    let mut len = None;
    let mut kind = None;
    let mut positional = 0usize;
    if !c.peek().is_some_and(|t| t.kind == TokenKind::RParen) {
        loop {
            if c.peek().is_some_and(|t| t.is_ident("len"))
                && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
            {
                c.pos += 2;
                len = Some(parse_char_len_value(c)?);
            } else if c.peek().is_some_and(|t| t.is_ident("kind"))
                && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
            {
                c.pos += 2;
                kind = Some(Box::new(parse_expr(c)?));
            } else if positional == 0 {
                len = Some(parse_char_len_value(c)?);
            } else {
                kind = Some(Box::new(parse_expr(c)?));
            }
            positional += 1;
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
    }
    c.expect(&TokenKind::RParen, "`)`")?;
    Ok((len, kind))
}

fn parse_char_star_len(c: &mut StmtCursor<'_>) -> Result<CharLenSpec, FortranError> {
    if c.eat(&TokenKind::LParen) {
        let len = parse_char_len_value(c)?;
        c.expect(&TokenKind::RParen, "`)`")?;
        Ok(len)
    } else if c.eat(&TokenKind::Star) {
        Ok(CharLenSpec::Assumed)
    } else {
        Ok(CharLenSpec::Expr(Box::new(parse_star_int(c)?)))
    }
}

fn parse_char_len_value(c: &mut StmtCursor<'_>) -> Result<CharLenSpec, FortranError> {
    if c.eat(&TokenKind::Star) {
        Ok(CharLenSpec::Assumed)
    } else if c.eat(&TokenKind::Colon) {
        Ok(CharLenSpec::Deferred)
    } else {
        Ok(CharLenSpec::Expr(Box::new(parse_expr(c)?)))
    }
}

/// Parse a type declaration statement starting after the `TypeSpec` has been matched.
pub(crate) fn parse_type_decl_rest(
    c: &mut StmtCursor<'_>,
    ty: TypeSpec,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    let mut attrs = Vec::new();
    // Attribute specifiers require `::` (ISO 1539 R501). Without `::`, an optional
    // comma after `CHARACTER*len` introduces the F77 entity list directly.
    if find_top_level(&c.tokens[c.pos..], &TokenKind::DoubleColon).is_some() {
        while c.eat(&TokenKind::Comma) {
            if let Some(attr) = try_parse_attr_spec(c)? {
                attrs.push(attr);
            } else {
                return Err(FortranError::new(
                    Phase::Parse,
                    c.cur_span(),
                    "expected attribute specifier before `::`",
                ));
            }
        }
        c.expect(&TokenKind::DoubleColon, "`::`")?;
    } else {
        c.eat(&TokenKind::Comma);
    }
    let entities = parse_entity_decl_list(c)?;
    Ok(DeclStmt::TypeDecl {
        ty,
        attrs,
        entities,
        span,
    })
}

/// A coarray declaration (F2018 5.4.7, 8.5.6).
fn coarray_error(c: &StmtCursor<'_>) -> FortranError {
    FortranError::new(Phase::Parse, c.cur_span(), "coarrays are not supported")
}

fn try_parse_attr_spec(c: &mut StmtCursor<'_>) -> Result<Option<AttrSpec>, FortranError> {
    let Some(kw) = c.peek().and_then(Token::as_ident) else {
        return Ok(None);
    };
    match kw {
        "codimension" => Err(coarray_error(c)),
        "parameter" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Parameter))
        }
        "public" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Public))
        }
        "private" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Private))
        }
        "allocatable" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Allocatable))
        }
        "pointer" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Pointer))
        }
        "target" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Target))
        }
        "save" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Save))
        }
        "external" => {
            c.pos += 1;
            Ok(Some(AttrSpec::External))
        }
        "intrinsic" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Intrinsic))
        }
        "optional" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Optional))
        }
        "value" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Value))
        }
        "contiguous" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Contiguous))
        }
        "volatile" => {
            c.pos += 1;
            Ok(Some(AttrSpec::Volatile))
        }
        "dimension" => {
            c.pos += 1;
            c.expect(&TokenKind::LParen, "`(` after DIMENSION")?;
            let dims = parse_dim_spec_list(c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
            Ok(Some(AttrSpec::Dimension(dims)))
        }
        "intent" => {
            c.pos += 1;
            c.expect(&TokenKind::LParen, "`(` after INTENT")?;
            let intent = parse_intent_spec(c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
            Ok(Some(AttrSpec::Intent(intent)))
        }
        "bind" => {
            let bind_name = parse_bind_c(c)?;
            Ok(Some(AttrSpec::BindC(bind_name)))
        }
        _ => Ok(None),
    }
}

pub(crate) fn parse_intent_spec(c: &mut StmtCursor<'_>) -> Result<IntentKind, FortranError> {
    if c.eat_ident("inout") {
        return Ok(IntentKind::InOut);
    }
    if c.eat_ident("in") {
        if c.eat_ident("out") {
            return Ok(IntentKind::InOut);
        }
        return Ok(IntentKind::In);
    }
    if c.eat_ident("out") {
        return Ok(IntentKind::Out);
    }
    Err(FortranError::new(
        Phase::Parse,
        c.cur_span(),
        "expected IN, OUT, or INOUT",
    ))
}

/// Parse `BIND(C [, NAME = "cname"])`.
pub(crate) fn parse_bind_c(c: &mut StmtCursor<'_>) -> Result<Option<String>, FortranError> {
    c.pos += 1; // consume `bind`
    c.expect(&TokenKind::LParen, "`(` after BIND")?;
    let (lang, sp) = c.expect_ident()?;
    if lang != "c" {
        return Err(FortranError::new(
            Phase::Parse,
            sp,
            format!("unsupported BIND language `{lang}`"),
        ));
    }
    let mut cname = None;
    if c.eat(&TokenKind::Comma) {
        if !c.eat_ident("name") {
            return Err(FortranError::new(
                Phase::Parse,
                c.cur_span(),
                "expected NAME in BIND(C, ...)",
            ));
        }
        c.expect(&TokenKind::Assign, "`=`")?;
        let e = parse_expr(c)?;
        if let ExprKind::StringLit { value, .. } = e.kind {
            cname = Some(value);
        } else {
            return Err(FortranError::new(
                Phase::Parse,
                e.span,
                "BIND(C, NAME=...) requires a string literal",
            ));
        }
    }
    c.expect(&TokenKind::RParen, "`)`")?;
    Ok(cname)
}

fn parse_entity_decl_list(c: &mut StmtCursor<'_>) -> Result<Vec<EntityDecl>, FortranError> {
    let mut entities = Vec::new();
    loop {
        let (name, nspan) = c.expect_ident()?;
        let mut dims = Vec::new();
        let mut char_len = None;
        // Entity may have `*len` before or after `(dims)`: `A*10(5)` or `A(5)*10`.
        if c.eat(&TokenKind::Star) {
            char_len = Some(parse_char_star_len(c)?);
        }
        if c.eat(&TokenKind::LParen) {
            dims = parse_dim_spec_list(c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
        }
        if char_len.is_none() && c.eat(&TokenKind::Star) {
            char_len = Some(parse_char_star_len(c)?);
        }
        if c.peek().is_some_and(|t| t.kind == TokenKind::LBracket) {
            return Err(coarray_error(c));
        }
        let init = if c.eat(&TokenKind::Assign) {
            Some(EntityInit::Value(parse_expr(c)?))
        } else if c.eat(&TokenKind::Arrow) {
            Some(EntityInit::Pointer(parse_expr(c)?))
        } else if c.eat(&TokenKind::Slash) {
            let vals = parse_data_val_list(c)?;
            c.expect(&TokenKind::Slash, "`/`")?;
            Some(EntityInit::DataVals(vals))
        } else {
            None
        };
        entities.push(EntityDecl {
            name,
            dims,
            char_len,
            init,
            span: nspan,
        });
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect_eof()?;
    Ok(entities)
}

/// Parse a comma-separated list of array dimension specs inside `(...)`.
pub(crate) fn parse_dim_spec_list(c: &mut StmtCursor<'_>) -> Result<Vec<DimSpec>, FortranError> {
    let mut dims = Vec::new();
    loop {
        dims.push(parse_one_dim_spec(c)?);
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    Ok(dims)
}

pub(crate) fn parse_one_dim_spec(c: &mut StmtCursor<'_>) -> Result<DimSpec, FortranError> {
    if c.eat(&TokenKind::DotDot) {
        return Ok(DimSpec::AssumedRank);
    }
    if c.eat(&TokenKind::Star) {
        return Ok(DimSpec::AssumedSize { lower: None });
    }
    if c.eat(&TokenKind::Colon) {
        return Ok(DimSpec::Deferred { lower: None });
    }
    let first = parse_expr(c)?;
    if c.eat(&TokenKind::Colon) {
        if c.eat(&TokenKind::Star) {
            Ok(DimSpec::AssumedSize { lower: Some(first) })
        } else if matches!(
            c.peek().map(|t| &t.kind),
            None | Some(TokenKind::Comma | TokenKind::RParen)
        ) {
            Ok(DimSpec::Deferred { lower: Some(first) })
        } else {
            let upper = parse_expr(c)?;
            Ok(DimSpec::Explicit {
                lower: Some(first),
                upper,
            })
        }
    } else {
        Ok(DimSpec::Explicit {
            lower: None,
            upper: first,
        })
    }
}

/// Parse `USE [, INTRINSIC | NON_INTRINSIC] [::] modname [, ONLY: ...] [, local => remote ...]`.
pub(crate) fn parse_use_stmt(c: &mut StmtCursor<'_>, span: Span) -> Result<UseStmt, FortranError> {
    c.pos += 1; // `use`
    let mut is_intrinsic = false;
    if c.eat(&TokenKind::Comma) {
        if c.eat_ident("intrinsic") {
            is_intrinsic = true;
        } else if c.eat_ident("non_intrinsic") {
            is_intrinsic = false;
        } else {
            return Err(FortranError::new(
                Phase::Parse,
                c.cur_span(),
                "expected INTRINSIC or NON_INTRINSIC after `USE,`",
            ));
        }
        c.eat(&TokenKind::DoubleColon);
    } else {
        c.eat(&TokenKind::DoubleColon);
    }
    let (module_name, _) = c.expect_ident()?;
    let mut only = false;
    let mut items = Vec::new();
    if c.eat(&TokenKind::Comma) {
        if c.peek().is_some_and(|t| t.is_ident("only"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Colon)
        {
            only = true;
            c.pos += 2;
        }
        if !c.is_eof() {
            loop {
                if let Some(gs) = try_parse_generic_op_or_assign(c)? {
                    items.push(UseItem::Generic(gs));
                } else {
                    let (first, _) = c.expect_ident()?;
                    if c.eat(&TokenKind::Arrow) {
                        let (remote, _) = c.expect_ident()?;
                        items.push(UseItem::Rename {
                            local: first,
                            remote,
                        });
                    } else {
                        items.push(UseItem::Rename {
                            local: first.clone(),
                            remote: first,
                        });
                    }
                }
                if !c.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
    }
    c.expect_eof()?;
    Ok(UseStmt {
        module_name,
        is_intrinsic,
        only,
        items,
        span,
    })
}

/// Parse `OPERATOR(op)` or `ASSIGNMENT(=)`.
pub(crate) fn try_parse_generic_op_or_assign(
    c: &mut StmtCursor<'_>,
) -> Result<Option<GenericSpec>, FortranError> {
    if c.peek().is_some_and(|t| t.is_ident("operator")) {
        if c.peek_n(1).is_some_and(|t| t.kind == TokenKind::ArrayOpen) {
            // Lexer tokenizes `(/` as `ArrayOpen` and `/)` as `ArrayClose`.
            if c.peek_n(2).is_some_and(|t| t.kind == TokenKind::RParen) {
                c.pos += 3;
                return Ok(Some(GenericSpec::Operator(String::from("/"))));
            }
            if c.peek_n(2).is_some_and(|t| t.kind == TokenKind::Assign)
                && c.peek_n(3).is_some_and(|t| t.kind == TokenKind::RParen)
            {
                c.pos += 4;
                return Ok(Some(GenericSpec::Operator(String::from("/="))));
            }
            if c.peek_n(2).is_some_and(|t| t.kind == TokenKind::ArrayClose) {
                c.pos += 3;
                return Ok(Some(GenericSpec::Operator(String::from("//"))));
            }
            if c.peek_n(2).is_some_and(|t| t.kind == TokenKind::Slash)
                && c.peek_n(3).is_some_and(|t| t.kind == TokenKind::RParen)
            {
                c.pos += 4;
                return Ok(Some(GenericSpec::Operator(String::from("//"))));
            }
        }
        if c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen) {
            if c.peek_n(2).is_some_and(|t| t.kind == TokenKind::ArrayClose) {
                c.pos += 3;
                return Ok(Some(GenericSpec::Operator(String::from("/"))));
            }
            c.pos += 2;
            let op = parse_operator_name(c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
            return Ok(Some(GenericSpec::Operator(op)));
        }
    }
    if c.peek().is_some_and(|t| t.is_ident("assignment"))
        && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        c.pos += 2;
        c.expect(&TokenKind::Assign, "`=`")?;
        c.expect(&TokenKind::RParen, "`)`")?;
        return Ok(Some(GenericSpec::Assignment));
    }
    Ok(None)
}

pub(crate) fn parse_operator_name(c: &mut StmtCursor<'_>) -> Result<String, FortranError> {
    let Some(tok) = c.advance() else {
        return Err(FortranError::new(
            Phase::Parse,
            c.cur_span(),
            "expected operator",
        ));
    };
    let name = match &tok.kind {
        TokenKind::Plus => "+",
        TokenKind::Minus => "-",
        TokenKind::Star => "*",
        TokenKind::Slash => "/",
        TokenKind::Power => "**",
        TokenKind::Concat => "//",
        TokenKind::Eq => "==",
        TokenKind::Ne => "/=",
        TokenKind::Lt => "<",
        TokenKind::Le => "<=",
        TokenKind::Gt => ">",
        TokenKind::Ge => ">=",
        TokenKind::Not => ".not.",
        TokenKind::And => ".and.",
        TokenKind::Or => ".or.",
        TokenKind::Eqv => ".eqv.",
        TokenKind::Neqv => ".neqv.",
        TokenKind::DefinedOp(s) => return Ok(format!(".{s}.")),
        _ => {
            return Err(FortranError::new(
                Phase::Parse,
                tok.span,
                "invalid operator in OPERATOR(...)",
            ));
        }
    };
    Ok(String::from(name))
}

fn try_parse_implicit_type_spec(c: &mut StmtCursor<'_>) -> Option<TypeSpec> {
    if let Some(kw) = c.peek().and_then(|t| t.as_ident())
        && matches!(kw, "integer" | "real" | "complex" | "logical" | "character")
        && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        let followed_by_letter_list = find_matching_delim(c.tokens, c.pos + 1)
            .and_then(|close| c.tokens.get(close + 1))
            .is_some_and(|t| t.kind == TokenKind::LParen);
        if !followed_by_letter_list {
            c.pos += 1;
            return Some(match kw {
                "integer" => TypeSpec::Integer { kind: None },
                "real" => TypeSpec::Real { kind: None },
                "complex" => TypeSpec::Complex {
                    kind: None,
                    is_byte_star: false,
                },
                "logical" => TypeSpec::Logical { kind: None },
                _ => TypeSpec::Character {
                    len: None,
                    kind: None,
                },
            });
        }
    }
    try_parse_type_spec_prefix(c)
}

/// Parse `IMPLICIT NONE` or `IMPLICIT type (a-z, ...), ...`.
pub(crate) fn parse_implicit_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1; // `implicit`
    if c.eat_ident("none") {
        // Skip optional F2018 `(type, external)` list.
        if c.eat(&TokenKind::LParen) {
            while !c.is_eof() && !c.eat(&TokenKind::RParen) {
                c.pos += 1;
            }
        }
        c.expect_eof()?;
        return Ok(DeclStmt::ImplicitNone { span });
    }
    let mut rules = Vec::new();
    loop {
        let Some(ty) = try_parse_implicit_type_spec(c) else {
            return Err(FortranError::new(
                Phase::Parse,
                c.cur_span(),
                "expected type specifier in IMPLICIT",
            ));
        };
        c.expect(&TokenKind::LParen, "`(` in IMPLICIT")?;
        let mut ranges = Vec::new();
        loop {
            let (a, sp) = c.expect_ident()?;
            let lo = single_letter(&a, sp)?;
            let hi = if c.eat(&TokenKind::Minus) {
                let (b, bsp) = c.expect_ident()?;
                single_letter(&b, bsp)?
            } else {
                lo
            };
            ranges.push((lo, hi));
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
        c.expect(&TokenKind::RParen, "`)`")?;
        rules.push(ImplicitRule { ty, ranges });
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect_eof()?;
    Ok(DeclStmt::Implicit { rules, span })
}

fn single_letter(s: &str, sp: Span) -> Result<u8, FortranError> {
    let b = s.as_bytes();
    if b.len() == 1 && b[0].is_ascii_alphabetic() {
        Ok(b[0].to_ascii_lowercase())
    } else {
        Err(FortranError::new(
            Phase::Parse,
            sp,
            format!("expected single letter in IMPLICIT range, got `{s}`"),
        ))
    }
}

/// Parse F77 `PARAMETER (name = expr, ...)`.
pub(crate) fn parse_parameter_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1; // `parameter`
    c.expect(&TokenKind::LParen, "`(` after PARAMETER")?;
    let mut items = Vec::new();
    loop {
        let (name, _) = c.expect_ident()?;
        c.expect(&TokenKind::Assign, "`=` in PARAMETER")?;
        let val = parse_expr(c)?;
        items.push((name, val));
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect(&TokenKind::RParen, "`)`")?;
    c.expect_eof()?;
    Ok(DeclStmt::Parameter { items, span })
}

/// Parse `DIMENSION [::] a(dims), b(dims)`.
pub(crate) fn parse_dimension_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1;
    c.eat(&TokenKind::DoubleColon);
    let items = parse_named_dims_list(c, true)?;
    Ok(DeclStmt::Dimension { items, span })
}

pub(crate) fn parse_named_dims_list(
    c: &mut StmtCursor<'_>,
    require_dims: bool,
) -> Result<Vec<(String, Vec<DimSpec>)>, FortranError> {
    let mut items = Vec::new();
    loop {
        let (name, _) = c.expect_ident()?;
        let dims = if c.eat(&TokenKind::LParen) {
            let d = parse_dim_spec_list(c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
            d
        } else if require_dims {
            return Err(FortranError::new(
                Phase::Parse,
                c.cur_span(),
                "expected dimension bounds `(...)`",
            ));
        } else {
            Vec::new()
        };
        items.push((name, dims));
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect_eof()?;
    Ok(items)
}

/// Parse `COMMON [/name/] v1, v2 [/name2/] v3`.
pub(crate) fn parse_common_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1; // `common`
    let mut blocks = Vec::new();
    while !c.is_eof() {
        let name = if c.eat(&TokenKind::Concat) {
            // Blank common `//`.
            None
        } else if c.eat(&TokenKind::Slash) {
            if c.eat(&TokenKind::Slash) {
                None
            } else {
                let (bn, _) = c.expect_ident()?;
                c.expect(&TokenKind::Slash, "`/`")?;
                Some(bn)
            }
        } else if blocks.is_empty() {
            None
        } else {
            return Err(FortranError::new(
                Phase::Parse,
                c.cur_span(),
                "expected `,` or `/block/` in COMMON",
            ));
        };
        let mut items = Vec::new();
        loop {
            if c.is_eof()
                || matches!(
                    c.peek().map(|t| &t.kind),
                    Some(TokenKind::Slash | TokenKind::Concat)
                )
            {
                break;
            }
            let (vname, _) = c.expect_ident()?;
            let dims = if c.eat(&TokenKind::LParen) {
                let d = parse_dim_spec_list(c)?;
                c.expect(&TokenKind::RParen, "`)`")?;
                d
            } else {
                Vec::new()
            };
            items.push((vname, dims));
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
        blocks.push(CommonBlock { name, items });
    }
    Ok(DeclStmt::Common { blocks, span })
}

/// Parse `EQUIVALENCE (a, b), (c, d)`.
pub(crate) fn parse_equivalence_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1;
    let mut groups = Vec::new();
    loop {
        c.expect(&TokenKind::LParen, "`(` in EQUIVALENCE")?;
        let mut grp = Vec::new();
        loop {
            grp.push(parse_expr(c)?);
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
        c.expect(&TokenKind::RParen, "`)`")?;
        groups.push(grp);
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect_eof()?;
    Ok(DeclStmt::Equivalence { groups, span })
}

/// Parse `DATA targets / vals / [[,] targets / vals / ...]`.
pub(crate) fn parse_data_groups(c: &mut StmtCursor<'_>) -> Result<Vec<DataGroup>, FortranError> {
    c.pos += 1; // `data`
    let mut groups = Vec::new();
    while !c.is_eof() {
        let mut targets = Vec::new();
        loop {
            targets.push(parse_data_target(c)?);
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
        c.expect(&TokenKind::Slash, "`/` in DATA")?;
        let values = parse_data_val_list(c)?;
        c.expect(&TokenKind::Slash, "closing `/` in DATA")?;
        groups.push(DataGroup { targets, values });
        c.eat(&TokenKind::Comma);
    }
    Ok(groups)
}

fn parse_data_target(c: &mut StmtCursor<'_>) -> Result<DataTarget, FortranError> {
    if let Some(imp) =
        try_parse_implied_do(c, parse_data_target, |items, var, start, end, step| {
            DataTarget::ImpliedDo {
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
    // Slice up to the next top-level `,` or `/` so `/` is never parsed as division.
    let start = c.pos;
    let mut depth = 0usize;
    let mut end = start;
    while end < c.tokens.len() {
        match &c.tokens[end].kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::ArrayOpen => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::ArrayClose => {
                depth = depth.saturating_sub(1);
            }
            TokenKind::Comma | TokenKind::Slash if depth == 0 => break,
            _ => {}
        }
        end += 1;
    }
    let mut sub = c.sub(&c.tokens[start..end]);
    let expr = parse_expr(&mut sub)?;
    sub.expect_eof()?;
    c.pos = end;
    Ok(DataTarget::Expr(expr))
}

pub(crate) fn parse_data_val_list(c: &mut StmtCursor<'_>) -> Result<Vec<DataVal>, FortranError> {
    let mut vals = Vec::new();
    loop {
        let first = parse_data_atom(c)?;
        if c.eat(&TokenKind::Star) {
            let val = parse_data_atom(c)?;
            vals.push(DataVal {
                repeat: Some(first),
                value: val,
            });
        } else {
            vals.push(DataVal {
                repeat: None,
                value: first,
            });
        }
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    Ok(vals)
}

/// Parse one value in a `DATA` list without consuming `*` (repeat) or `/` (delimiter).
fn parse_data_atom(c: &mut StmtCursor<'_>) -> Result<Expr, FortranError> {
    if let Some(tok) = c.peek()
        && matches!(tok.kind, TokenKind::Plus | TokenKind::Minus)
    {
        let start = tok.span;
        let op = if tok.kind == TokenKind::Plus {
            UnaryOp::Plus
        } else {
            UnaryOp::Minus
        };
        c.pos += 1;
        c.enter_depth()?;
        let inner = parse_data_atom(c);
        c.leave_depth();
        let inner = inner?;
        let sp = start.merge(inner.span);
        return Ok(Expr::new(
            ExprKind::Unary {
                op,
                expr: Box::new(inner),
            },
            sp,
        ));
    }
    parse_postfix(c)
}

/// Parse `SAVE [[::] item, ...]` where `item` is `var` or `/common/`.
pub(crate) fn parse_save_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1;
    c.eat(&TokenKind::DoubleColon);
    let mut items = Vec::new();
    if !c.is_eof() {
        loop {
            if c.eat(&TokenKind::Slash) {
                let (name, _) = c.expect_ident()?;
                c.expect(&TokenKind::Slash, "`/`")?;
                items.push(SaveItem::Common(name));
            } else {
                let (name, _) = c.expect_ident()?;
                items.push(SaveItem::Var(name));
            }
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
    }
    c.expect_eof()?;
    Ok(DeclStmt::Save { items, span })
}

pub(crate) fn parse_ident_list_decl(c: &mut StmtCursor<'_>) -> Result<Vec<String>, FortranError> {
    c.eat(&TokenKind::DoubleColon);
    let mut names = Vec::new();
    loop {
        let (name, _) = c.expect_ident()?;
        names.push(name);
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect_eof()?;
    Ok(names)
}

pub(crate) fn parse_access_stmt(
    c: &mut StmtCursor<'_>,
    is_public: bool,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1;
    c.eat(&TokenKind::DoubleColon);
    let mut items = Vec::new();
    if !c.is_eof() {
        loop {
            if let Some(gs) = try_parse_generic_op_or_assign(c)? {
                items.push(gs);
            } else {
                let (name, _) = c.expect_ident()?;
                items.push(GenericSpec::Name(name));
            }
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
    }
    c.expect_eof()?;
    Ok(DeclStmt::Access {
        is_public,
        items,
        span,
    })
}

pub(crate) fn parse_namelist_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1;
    let mut groups = Vec::new();
    while c.eat(&TokenKind::Slash) {
        let (gname, _) = c.expect_ident()?;
        c.expect(&TokenKind::Slash, "`/`")?;
        let mut vars = Vec::new();
        loop {
            let (v, _) = c.expect_ident()?;
            vars.push(v);
            if !c.eat(&TokenKind::Comma) {
                break;
            }
            if c.peek().is_some_and(|t| t.kind == TokenKind::Slash) {
                break;
            }
        }
        groups.push((gname, vars));
    }
    c.expect_eof()?;
    Ok(DeclStmt::Namelist { groups, span })
}

/// Parse F2003 `PROCEDURE ( [interface_or_type] ) [, attr ...] [::] entity_list`.
pub(crate) fn parse_procedure_decl_stmt(
    c: &mut StmtCursor<'_>,
    span: Span,
) -> Result<DeclStmt, FortranError> {
    c.pos += 1; // `procedure`
    c.expect(&TokenKind::LParen, "`(` after PROCEDURE")?;
    let mut interface = None;
    let mut ret_type = None;
    if !c.eat(&TokenKind::RParen) {
        if let Some(ts) = try_parse_type_spec_prefix(c) {
            ret_type = Some(ts);
        } else {
            let (iname, _) = c.expect_ident()?;
            interface = Some(iname);
        }
        c.expect(&TokenKind::RParen, "`)` after PROCEDURE interface")?;
    }
    let mut attrs = Vec::new();
    while c.eat(&TokenKind::Comma) {
        if let Some(a) = try_parse_attr_spec(c)? {
            attrs.push(a);
        } else {
            return Err(FortranError::new(
                Phase::Parse,
                c.cur_span(),
                "expected attribute specifier in PROCEDURE declaration",
            ));
        }
    }
    c.eat(&TokenKind::DoubleColon);
    let entities = parse_entity_decl_list(c)?;
    Ok(DeclStmt::Procedure {
        interface,
        ret_type,
        attrs,
        entities,
        span,
    })
}
