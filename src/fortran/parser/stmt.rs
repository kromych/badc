//! Executable statement parser (control flow, I/O, array constructs, assignments).

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::span::Span;
use crate::fortran::token::{LogicalStmt, Token, TokenKind};

use super::decl::{parse_data_groups, parse_dim_spec_list, parse_optional_delimited_type_spec};
use super::expr::{
    StmtCursor, find_matching_delim, find_top_level, parse_call_or_index_args, parse_expr,
    try_parse_implied_do,
};
use super::parse_subprogram_params_and_result;

/// Check whether `tokens` starts with `<ident> :` construct label.
pub(crate) fn strip_construct_name(tokens: &[Token]) -> (Option<String>, &[Token]) {
    if tokens.len() >= 3
        && let TokenKind::Ident(name) = &tokens[0].kind
        && tokens[1].kind == TokenKind::Colon
        && let Some(kw) = tokens[2].as_ident()
        && matches!(
            kw,
            "do" | "if" | "select" | "selectcase" | "where" | "forall" | "block" | "associate"
        )
    {
        return (Some(name.clone()), &tokens[2..]);
    }
    (None, tokens)
}

/// Check if a token slice is a DO statement (disambiguating `DO I = 1, N` and
/// `DO 10 I = 1, N` from assignment `DO = 1` or `DO10I = 1.5`).
pub(crate) fn is_do_stmt(tokens: &[Token]) -> bool {
    let (_, rest) = strip_construct_name(tokens);
    let Some(first) = rest.first() else {
        return false;
    };
    if !first.is_ident("do") {
        return false;
    }
    if rest.len() == 1 {
        return true; // infinite DO
    }
    // `DO = ...` is an assignment to variable `do`.
    if matches!(
        rest[1].kind,
        TokenKind::Assign | TokenKind::Arrow | TokenKind::Percent
    ) {
        return false;
    }
    let mut idx = 1usize;
    // Optional end label: `DO 10 ...`
    if matches!(rest[idx].kind, TokenKind::IntLit { .. }) {
        idx += 1;
    }
    // Optional comma: `DO , I = 1, 10` or `DO 10, I = 1, 10`
    if idx < rest.len() && rest[idx].kind == TokenKind::Comma {
        idx += 1;
    }
    if idx >= rest.len() {
        return true;
    }
    // `DO WHILE (...)` or F2008 `DO CONCURRENT (...)`
    if (rest[idx].is_ident("while") || rest[idx].is_ident("concurrent"))
        && rest
            .get(idx + 1)
            .is_some_and(|t| t.kind == TokenKind::LParen)
    {
        return true;
    }
    // `DO var = start, end [, step]` -> must have top-level `=` followed by top-level `,`.
    if matches!(rest[idx].kind, TokenKind::Ident(_))
        && rest
            .get(idx + 1)
            .is_some_and(|t| t.kind == TokenKind::Assign)
    {
        return find_top_level(&rest[idx + 2..], &TokenKind::Comma).is_some();
    }
    false
}

fn is_paren_construct(tokens: &[Token], kw: &str, require_tail: bool) -> bool {
    let (_, rest) = strip_construct_name(tokens);
    if !rest.first().is_some_and(|t| t.is_ident(kw)) {
        return false;
    }
    if !rest.get(1).is_some_and(|t| t.kind == TokenKind::LParen) {
        return false;
    }
    let Some(close) = find_matching_delim(rest, 1) else {
        return false;
    };
    match rest.get(close + 1) {
        None => !require_tail,
        Some(t) => !matches!(
            t.kind,
            TokenKind::Assign | TokenKind::Arrow | TokenKind::Percent | TokenKind::LParen
        ),
    }
}

pub(crate) fn is_if_stmt(tokens: &[Token]) -> bool {
    is_paren_construct(tokens, "if", true)
}

pub(crate) fn is_where_stmt(tokens: &[Token]) -> bool {
    is_paren_construct(tokens, "where", false)
}

pub(crate) fn is_forall_stmt(tokens: &[Token]) -> bool {
    is_paren_construct(tokens, "forall", false)
}

pub(crate) fn is_select_case_stmt(tokens: &[Token]) -> bool {
    let (_, rest) = strip_construct_name(tokens);
    let open_idx = if rest.first().is_some_and(|t| t.is_ident("selectcase"))
        && rest.get(1).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        1
    } else if rest.first().is_some_and(|t| t.is_ident("select"))
        && rest.get(1).is_some_and(|t| t.is_ident("case"))
        && rest.get(2).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        2
    } else {
        return false;
    };
    find_matching_delim(rest, open_idx).is_some_and(|close| close + 1 == rest.len())
}

pub(crate) fn is_block_stmt(tokens: &[Token]) -> bool {
    let (_, rest) = strip_construct_name(tokens);
    rest.len() == 1 && rest[0].is_ident("block")
}

pub(crate) fn is_associate_stmt(tokens: &[Token]) -> bool {
    is_paren_construct(tokens, "associate", false)
}

pub(crate) fn is_end_keyword(tokens: &[Token], kw: &str, joined: &str) -> bool {
    let Some(first) = tokens.first() else {
        return false;
    };
    let tail = if first.is_ident(joined) {
        &tokens[1..]
    } else if first.is_ident("end") && tokens.get(1).is_some_and(|t| t.is_ident(kw)) {
        &tokens[2..]
    } else {
        return false;
    };
    if tail.is_empty() {
        return true;
    }
    if matches!(
        tail[0].kind,
        TokenKind::Assign | TokenKind::Arrow | TokenKind::LParen | TokenKind::Percent
    ) {
        return false;
    }
    if kw == "interface" {
        return find_top_level(tail, &TokenKind::Assign).is_none();
    }
    tail.len() == 1 && matches!(tail[0].kind, TokenKind::Ident(_))
}

pub(crate) fn is_else_if_stmt(tokens: &[Token]) -> bool {
    let open = if tokens.first().is_some_and(|t| t.is_ident("elseif"))
        && tokens.get(1).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        1
    } else if tokens.first().is_some_and(|t| t.is_ident("else"))
        && tokens.get(1).is_some_and(|t| t.is_ident("if"))
        && tokens.get(2).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        2
    } else {
        return false;
    };
    let Some(close) = find_matching_delim(tokens, open) else {
        return false;
    };
    tokens.get(close + 1).is_some_and(|t| t.is_ident("then"))
}

pub(crate) fn is_else_stmt(tokens: &[Token]) -> bool {
    if !tokens.first().is_some_and(|t| t.is_ident("else")) {
        return false;
    }
    match tokens.get(1) {
        None => true,
        Some(t) => {
            tokens.len() == 2
                && matches!(t.kind, TokenKind::Ident(_))
                && !t.is_ident("if")
                && !t.is_ident("where")
        }
    }
}

pub(crate) fn is_elsewhere_stmt(tokens: &[Token]) -> bool {
    let after = if tokens.first().is_some_and(|t| t.is_ident("elsewhere")) {
        1
    } else if tokens.first().is_some_and(|t| t.is_ident("else"))
        && tokens.get(1).is_some_and(|t| t.is_ident("where"))
    {
        2
    } else {
        return false;
    };
    match tokens.get(after) {
        None => true,
        Some(t) if t.kind == TokenKind::LParen => {
            let Some(close) = find_matching_delim(tokens, after) else {
                return false;
            };
            match tokens.get(close + 1) {
                None => true,
                Some(nt) => tokens.len() == close + 2 && matches!(nt.kind, TokenKind::Ident(_)),
            }
        }
        Some(t) => tokens.len() == after + 1 && matches!(t.kind, TokenKind::Ident(_)),
    }
}

pub(crate) fn is_case_stmt(tokens: &[Token]) -> bool {
    if !tokens.first().is_some_and(|t| t.is_ident("case")) {
        return false;
    }
    match tokens.get(1) {
        Some(t) if t.is_ident("default") => {
            tokens.len() == 2
                || (tokens.len() == 3 && matches!(tokens[2].kind, TokenKind::Ident(_)))
        }
        Some(t) if t.kind == TokenKind::LParen => {
            let Some(close) = find_matching_delim(tokens, 1) else {
                return false;
            };
            match tokens.get(close + 1) {
                None => true,
                Some(nt) => tokens.len() == close + 2 && matches!(nt.kind, TokenKind::Ident(_)),
            }
        }
        _ => false,
    }
}

pub(crate) const MAX_STMT_DEPTH: usize = 128;

/// Statement stream wrapper for parsing nested block constructs (`IF`, `DO`, `SELECT CASE`, `WHERE`, `FORALL`).
pub(crate) struct StmtStream<'a> {
    pub stmts: &'a [LogicalStmt],
    pub pos: usize,
    pub depth: usize,
}

impl<'a> StmtStream<'a> {
    pub fn new(stmts: &'a [LogicalStmt]) -> Self {
        Self {
            stmts,
            pos: 0,
            depth: 0,
        }
    }

    pub fn peek(&self) -> Option<&'a LogicalStmt> {
        self.stmts.get(self.pos)
    }

    pub fn advance(&mut self) -> Option<&'a LogicalStmt> {
        let s = self.stmts.get(self.pos)?;
        self.pos += 1;
        Some(s)
    }
}

/// Parse one executable statement (possibly a compound block construct).
/// Returns `(stmt, terminated_label)` where `terminated_label` propagates shared F77 DO end labels.
pub(crate) fn parse_exec_stmt(
    stream: &mut StmtStream<'_>,
) -> Result<(Stmt, Option<u32>), FortranError> {
    if stream.depth >= MAX_STMT_DEPTH {
        let sp = stream.peek().map_or(Span::DUMMY, |s| s.span);
        return Err(FortranError::new(
            Phase::Parse,
            sp,
            "block nesting depth exceeded",
        ));
    }
    let raw = stream
        .advance()
        .ok_or_else(|| FortranError::new(Phase::Parse, Span::DUMMY, "unexpected end of file"))?;
    let tokens = &raw.tokens;
    let label = raw.label;
    let span = raw.span;

    stream.depth += 1;
    let res = if is_if_stmt(tokens) {
        parse_if_construct(stream, label, tokens, span)
    } else if is_do_stmt(tokens) {
        parse_do_construct(stream, label, tokens, span)
    } else if is_select_case_stmt(tokens) {
        parse_select_case_construct(stream, label, tokens, span).map(|s| (s, None))
    } else if is_where_stmt(tokens) {
        parse_where_construct(Some(stream), label, tokens, span).map(|s| (s, None))
    } else if is_forall_stmt(tokens) {
        parse_forall_construct(Some(stream), label, tokens, span).map(|s| (s, None))
    } else if is_block_stmt(tokens) {
        parse_block_construct(stream, label, tokens, span).map(|s| (s, None))
    } else if is_associate_stmt(tokens) {
        parse_associate_construct(stream, label, tokens, span).map(|s| (s, None))
    } else {
        parse_simple_exec_stmt(tokens, span).map(|kind| (Stmt { label, kind, span }, label))
    };
    stream.depth -= 1;
    res
}

/// Parse a single (non-block) executable statement from `tokens`.
pub(crate) fn parse_simple_exec_stmt(
    tokens: &[Token],
    span: Span,
) -> Result<StmtKind, FortranError> {
    if tokens.is_empty() {
        return Ok(StmtKind::Continue);
    }

    // Check top-level pointer assignment `lhs => rhs` and ordinary assignment `lhs = rhs`.
    // Handle `ASSIGN label TO var` before assignment checks (no `=` anyway).
    if let Some(arrow_pos) = find_top_level(tokens, &TokenKind::Arrow) {
        let mut lc = StmtCursor::new(&tokens[..arrow_pos], span);
        let lhs = parse_expr(&mut lc)?;
        lc.expect_eof()?;
        let mut rc = StmtCursor::new(&tokens[arrow_pos + 1..], span);
        let rhs = parse_expr(&mut rc)?;
        rc.expect_eof()?;
        return Ok(StmtKind::PointerAssign { lhs, rhs });
    }
    let is_stop_with_kw = (tokens[0].is_ident("stop")
        && tokens.get(1).is_some_and(|t| {
            !matches!(
                t.kind,
                TokenKind::Assign | TokenKind::Arrow | TokenKind::Percent | TokenKind::LParen
            )
        }))
        || (tokens[0].is_ident("error") && tokens.get(1).is_some_and(|t| t.is_ident("stop")));
    if !is_stop_with_kw && let Some(eq_pos) = find_top_level(tokens, &TokenKind::Assign) {
        let mut lc = StmtCursor::new(&tokens[..eq_pos], span);
        let lhs = parse_expr(&mut lc)?;
        lc.expect_eof()?;
        let mut rc = StmtCursor::new(&tokens[eq_pos + 1..], span);
        let rhs = parse_expr(&mut rc)?;
        rc.expect_eof()?;
        return Ok(StmtKind::Assign { lhs, rhs });
    }

    let mut c = StmtCursor::new(tokens, span);
    let Some(kw) = c.peek().and_then(Token::as_ident) else {
        return Err(FortranError::new(
            Phase::Parse,
            span,
            "unexpected statement",
        ));
    };

    let stmt = match kw {
        "continue" => {
            c.pos += 1;
            StmtKind::Continue
        }
        "call" => {
            c.pos += 1;
            let (name, _) = c.expect_ident()?;
            let args = if c.eat(&TokenKind::LParen) {
                let a = parse_call_or_index_args(&mut c)?;
                c.expect(&TokenKind::RParen, "`)`")?;
                a
            } else {
                Vec::new()
            };
            StmtKind::Call { name, args }
        }
        "return" => {
            c.pos += 1;
            let alt = if !c.is_eof() {
                Some(parse_expr(&mut c)?)
            } else {
                None
            };
            StmtKind::Return { alt }
        }
        "stop" => {
            c.pos += 1;
            let code = if !c.is_eof() && !c.peek().is_some_and(|t| t.kind == TokenKind::Comma) {
                Some(parse_expr(&mut c)?)
            } else {
                None
            };
            if c.eat(&TokenKind::Comma) {
                if c.eat_ident("quiet") {
                    c.expect(&TokenKind::Assign, "`=` after QUIET")?;
                    let _ = parse_expr(&mut c)?;
                } else {
                    return Err(FortranError::new(
                        Phase::Parse,
                        c.cur_span(),
                        "expected `QUIET=` after `,` in STOP statement",
                    ));
                }
            }
            StmtKind::Stop {
                code,
                is_error: false,
            }
        }
        "error" if c.peek_n(1).is_some_and(|t| t.is_ident("stop")) => {
            c.pos += 2;
            let code = if !c.is_eof() && !c.peek().is_some_and(|t| t.kind == TokenKind::Comma) {
                Some(parse_expr(&mut c)?)
            } else {
                None
            };
            if c.eat(&TokenKind::Comma) {
                if c.eat_ident("quiet") {
                    c.expect(&TokenKind::Assign, "`=` after QUIET")?;
                    let _ = parse_expr(&mut c)?;
                } else {
                    return Err(FortranError::new(
                        Phase::Parse,
                        c.cur_span(),
                        "expected `QUIET=` after `,` in ERROR STOP statement",
                    ));
                }
            }
            StmtKind::Stop {
                code,
                is_error: true,
            }
        }
        "pause" => {
            c.pos += 1;
            if !c.is_eof() {
                let _ = parse_expr(&mut c)?;
            }
            StmtKind::Continue
        }
        "exit" => {
            c.pos += 1;
            let construct_name = if !c.is_eof() {
                Some(c.expect_ident()?.0)
            } else {
                None
            };
            StmtKind::Exit { construct_name }
        }
        "cycle" => {
            c.pos += 1;
            let construct_name = if !c.is_eof() {
                Some(c.expect_ident()?.0)
            } else {
                None
            };
            StmtKind::Cycle { construct_name }
        }
        "goto" => {
            c.pos += 1;
            parse_goto_rest(&mut c)?
        }
        "go" if c.peek_n(1).is_some_and(|t| t.is_ident("to")) => {
            c.pos += 2;
            parse_goto_rest(&mut c)?
        }
        "assign" => {
            c.pos += 1;
            let label = c.expect_int_label()?;
            if !c.eat_ident("to") {
                return Err(FortranError::new(
                    Phase::Parse,
                    c.cur_span(),
                    "expected TO in ASSIGN statement",
                ));
            }
            let (var, _) = c.expect_ident()?;
            StmtKind::AssignLabel { label, var }
        }
        "allocate" => parse_allocate_stmt(&mut c)?,
        "deallocate" => parse_deallocate_stmt(&mut c)?,
        "nullify" => {
            c.pos += 1;
            c.expect(&TokenKind::LParen, "`(` after NULLIFY")?;
            let mut objects = Vec::new();
            loop {
                objects.push(parse_expr(&mut c)?);
                if !c.eat(&TokenKind::Comma) {
                    break;
                }
            }
            c.expect(&TokenKind::RParen, "`)`")?;
            StmtKind::Nullify { objects }
        }
        "print" => parse_print_stmt(&mut c)?,
        "write" => parse_write_stmt(&mut c)?,
        "read" => parse_read_stmt(&mut c)?,
        "open" => StmtKind::Open {
            controls: parse_io_control_stmt(&mut c)?,
        },
        "close" => StmtKind::Close {
            controls: parse_io_control_stmt(&mut c)?,
        },
        "rewind" => StmtKind::Rewind {
            controls: parse_file_pos_stmt(&mut c)?,
        },
        "backspace" => StmtKind::Backspace {
            controls: parse_file_pos_stmt(&mut c)?,
        },
        "endfile" => StmtKind::Endfile {
            controls: parse_file_pos_stmt(&mut c)?,
        },
        "flush" => StmtKind::Flush {
            controls: parse_file_pos_stmt(&mut c)?,
        },
        "end" if c.peek_n(1).is_some_and(|t| t.is_ident("file")) => {
            c.pos += 1;
            StmtKind::Endfile {
                controls: parse_file_pos_stmt(&mut c)?,
            }
        }
        "inquire" => StmtKind::Inquire {
            controls: parse_io_control_stmt(&mut c)?,
        },
        "format" => {
            c.pos += 1;
            if let Some(tok) = c.advance()
                && let TokenKind::FormatSpec(spec) = &tok.kind
            {
                StmtKind::Format { spec: spec.clone() }
            } else {
                return Err(FortranError::new(
                    Phase::Parse,
                    span,
                    "malformed FORMAT specification",
                ));
            }
        }
        "data" => StmtKind::Data(parse_data_groups(&mut c)?),
        "entry" => {
            c.pos += 1;
            let (name, _) = c.expect_ident()?;
            let (params, result_name, _) = parse_subprogram_params_and_result(&mut c)?;
            StmtKind::Entry {
                name,
                params,
                result_name,
            }
        }
        _ => {
            let msg = super::unsupported_statement(tokens).map_or_else(
                || format!("unrecognized statement starting with `{kw}`"),
                String::from,
            );
            return Err(FortranError::new(Phase::Parse, span, msg));
        }
    };
    c.expect_eof()?;
    Ok(stmt)
}

fn parse_goto_rest(c: &mut StmtCursor<'_>) -> Result<StmtKind, FortranError> {
    // Computed GO TO: `GO TO (l1, l2, ...) [,] expr`
    if c.eat(&TokenKind::LParen) {
        let mut labels = Vec::new();
        loop {
            labels.push(c.expect_int_label()?);
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
        c.expect(&TokenKind::RParen, "`)`")?;
        c.eat(&TokenKind::Comma);
        let expr = parse_expr(c)?;
        return Ok(StmtKind::ComputedGoto { labels, expr });
    }
    // Unconditional GO TO: `GO TO label`
    if c.peek()
        .is_some_and(|t| matches!(t.kind, TokenKind::IntLit { .. }))
    {
        let lbl = c.expect_int_label()?;
        return Ok(StmtKind::Goto(lbl));
    }
    // Assigned GO TO: `GO TO var [[,] (l1, l2, ...)]`
    let (var, _) = c.expect_ident()?;
    let mut labels = Vec::new();
    c.eat(&TokenKind::Comma);
    if c.eat(&TokenKind::LParen) {
        loop {
            labels.push(c.expect_int_label()?);
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
        c.expect(&TokenKind::RParen, "`)`")?;
    }
    Ok(StmtKind::AssignedGoto { var, labels })
}

fn parse_if_construct(
    stream: &mut StmtStream<'_>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<(Stmt, Option<u32>), FortranError> {
    let (construct_name, rest) = strip_construct_name(tokens);
    let close = find_matching_delim(rest, 1)
        .ok_or_else(|| FortranError::new(Phase::Parse, span, "unmatched `(` in IF statement"))?;
    let mut cond_c = StmtCursor::new(&rest[2..close], span);
    let cond = parse_expr(&mut cond_c)?;
    cond_c.expect_eof()?;
    let tail = &rest[close + 1..];

    // Block IF: `IF (cond) THEN`
    if tail.len() == 1 && tail[0].is_ident("then") {
        let mut then_body = Vec::new();
        let mut else_ifs = Vec::new();
        let mut else_body = Vec::new();
        enum Branch {
            Then,
            ElseIf(usize),
            Else,
        }
        let mut branch = Branch::Then;
        let end_label;

        loop {
            let Some(next) = stream.peek() else {
                return Err(FortranError::new(
                    Phase::Parse,
                    span,
                    "unterminated IF ... THEN block (missing END IF)",
                ));
            };
            if is_end_keyword(&next.tokens, "if", "endif") {
                end_label = next.label;
                stream.advance();
                break;
            }
            if is_else_if_stmt(&next.tokens) {
                if matches!(branch, Branch::Else) {
                    return Err(FortranError::new(
                        Phase::Parse,
                        next.span,
                        "ELSE IF is not allowed after ELSE",
                    ));
                }
                let elif_raw = stream.advance().expect("peeked");
                let start_p = if elif_raw.tokens[0].is_ident("elseif") {
                    1
                } else {
                    2
                };
                let c_close = find_matching_delim(&elif_raw.tokens, start_p).ok_or_else(|| {
                    FortranError::new(Phase::Parse, elif_raw.span, "unmatched `(` in ELSE IF")
                })?;
                let mut ec = StmtCursor::new(&elif_raw.tokens[start_p + 1..c_close], elif_raw.span);
                let econd = parse_expr(&mut ec)?;
                ec.expect_eof()?;
                let after_then = &elif_raw.tokens[c_close + 2..];
                if after_then.len() > 1
                    || (after_then.len() == 1 && !matches!(after_then[0].kind, TokenKind::Ident(_)))
                {
                    return Err(FortranError::new(
                        Phase::Parse,
                        elif_raw.span,
                        "unexpected tokens after ELSE IF (...) THEN",
                    ));
                }
                let idx = else_ifs.len();
                else_ifs.push((econd, Vec::new()));
                branch = Branch::ElseIf(idx);
                continue;
            }
            if is_else_stmt(&next.tokens) {
                if matches!(branch, Branch::Else) {
                    return Err(FortranError::new(
                        Phase::Parse,
                        next.span,
                        "duplicate ELSE clause in IF construct",
                    ));
                }
                stream.advance();
                branch = Branch::Else;
                continue;
            }
            let (s, _) = parse_exec_stmt(stream)?;
            match branch {
                Branch::Then => then_body.push(s),
                Branch::ElseIf(idx) => else_ifs[idx].1.push(s),
                Branch::Else => else_body.push(s),
            }
        }

        return Ok((
            Stmt {
                label,
                kind: StmtKind::If {
                    construct_name,
                    cond,
                    then_body,
                    else_ifs,
                    else_body,
                    end_label,
                },
                span,
            },
            end_label,
        ));
    }

    // Arithmetic IF: `IF (expr) neg_lbl, zero_lbl, pos_lbl`
    if tail.len() == 5
        && matches!(tail[0].kind, TokenKind::IntLit { .. })
        && tail[1].kind == TokenKind::Comma
        && matches!(tail[2].kind, TokenKind::IntLit { .. })
        && tail[3].kind == TokenKind::Comma
        && matches!(tail[4].kind, TokenKind::IntLit { .. })
    {
        let mut tc = StmtCursor::new(tail, span);
        let neg_label = tc.expect_int_label()?;
        tc.expect(&TokenKind::Comma, "`,`")?;
        let zero_label = tc.expect_int_label()?;
        tc.expect(&TokenKind::Comma, "`,`")?;
        let pos_label = tc.expect_int_label()?;
        return Ok((
            Stmt {
                label,
                kind: StmtKind::ArithmeticIf {
                    cond,
                    neg_label,
                    zero_label,
                    pos_label,
                },
                span,
            },
            label,
        ));
    }

    // Single-line logical IF: `IF (cond) action_stmt` (including single-line WHERE / FORALL).
    let inner_stmt = if is_where_stmt(tail) {
        parse_where_construct(None, None, tail, span)?
    } else if is_forall_stmt(tail) {
        parse_forall_construct(None, None, tail, span)?
    } else {
        let inner_kind = parse_simple_exec_stmt(tail, span)?;
        Stmt {
            label: None,
            kind: inner_kind,
            span,
        }
    };
    Ok((
        Stmt {
            label,
            kind: StmtKind::If {
                construct_name,
                cond,
                then_body: alloc::vec![inner_stmt],
                else_ifs: Vec::new(),
                else_body: Vec::new(),
                end_label: None,
            },
            span,
        },
        label,
    ))
}

#[allow(clippy::type_complexity)]
fn parse_concurrent_header(
    c: &mut StmtCursor<'_>,
) -> Result<(Option<TypeSpec>, Vec<ForallTriplet>, Option<Expr>), FortranError> {
    let ts_span = c.cur_span();
    let type_spec = parse_optional_delimited_type_spec(c, false)?;
    if let Some(ref ts) = type_spec
        && !matches!(ts, TypeSpec::Integer { .. })
    {
        return Err(FortranError::new(
            Phase::Parse,
            ts_span,
            "concurrent header type-spec must be INTEGER",
        ));
    }
    let mut triplets = Vec::new();
    let mut mask = None;
    loop {
        if c.peek()
            .is_some_and(|t| matches!(t.kind, TokenKind::Ident(_)))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            let (var, _) = c.expect_ident()?;
            c.expect(&TokenKind::Assign, "`=`")?;
            let start = parse_expr(c)?;
            c.expect(&TokenKind::Colon, "`:`")?;
            let end = parse_expr(c)?;
            let step = if c.eat(&TokenKind::Colon) {
                Some(parse_expr(c)?)
            } else {
                None
            };
            triplets.push(ForallTriplet {
                var,
                start,
                end,
                step,
            });
        } else {
            mask = Some(parse_expr(c)?);
            break;
        }
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    if triplets.is_empty() {
        return Err(FortranError::new(
            Phase::Parse,
            c.cur_span(),
            "expected at least one index triplet in concurrent header",
        ));
    }
    Ok((type_spec, triplets, mask))
}

fn parse_do_construct(
    stream: &mut StmtStream<'_>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<(Stmt, Option<u32>), FortranError> {
    let (construct_name, rest) = strip_construct_name(tokens);
    let mut c = StmtCursor::new(rest, span);
    c.pos += 1; // `do`

    let end_label = if c
        .peek()
        .is_some_and(|t| matches!(t.kind, TokenKind::IntLit { .. }))
    {
        Some(c.expect_int_label()?)
    } else {
        None
    };
    c.eat(&TokenKind::Comma);

    if c.peek().is_some_and(|t| t.is_ident("concurrent"))
        && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        c.pos += 1;
        c.expect(&TokenKind::LParen, "`(` after CONCURRENT")?;
        let (type_spec, specs, mask) = parse_concurrent_header(&mut c)?;
        c.expect(&TokenKind::RParen, "`)` after DO CONCURRENT")?;
        c.expect_eof()?;
        let (mut inner_body, term_lbl) = parse_do_body(stream, end_label, span)?;
        validate_do_concurrent_body(
            &inner_body,
            construct_name.as_deref(),
            false,
            &mut Vec::new(),
        )?;
        if let Some(m) = mask {
            inner_body = alloc::vec![Stmt {
                label: None,
                kind: StmtKind::If {
                    construct_name: None,
                    cond: m,
                    then_body: inner_body,
                    else_ifs: Vec::new(),
                    else_body: Vec::new(),
                    end_label: None,
                },
                span,
            }];
        }
        let last = specs.len().saturating_sub(1);
        let mut cur_body = inner_body;
        for (i, t) in specs.into_iter().enumerate().rev() {
            let is_outer = i == 0;
            let st = Stmt {
                label: if is_outer { label } else { None },
                kind: StmtKind::Do {
                    construct_name: if i == last {
                        construct_name.clone()
                    } else {
                        None
                    },
                    end_label: if i == last {
                        term_lbl.or(end_label)
                    } else {
                        None
                    },
                    header: DoHeader::Range {
                        var: t.var,
                        start: t.start,
                        end: t.end,
                        step: t.step,
                        local_type: type_spec.clone(),
                    },
                    body: cur_body,
                },
                span,
            };
            cur_body = alloc::vec![st];
        }
        let outer = cur_body.into_iter().next().unwrap_or(Stmt {
            label,
            kind: StmtKind::Continue,
            span,
        });
        return Ok((outer, term_lbl));
    }

    let header = if c.is_eof() {
        DoHeader::Infinite
    } else if c.peek().is_some_and(|t| t.is_ident("while"))
        && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen)
    {
        c.pos += 1;
        c.expect(&TokenKind::LParen, "`(` after WHILE")?;
        let cond = parse_expr(&mut c)?;
        c.expect(&TokenKind::RParen, "`)`")?;
        DoHeader::While(cond)
    } else {
        let (var, _) = c.expect_ident()?;
        c.expect(&TokenKind::Assign, "`=` in DO")?;
        let start = parse_expr(&mut c)?;
        c.expect(&TokenKind::Comma, "`,` in DO")?;
        let end = parse_expr(&mut c)?;
        let step = if c.eat(&TokenKind::Comma) {
            Some(parse_expr(&mut c)?)
        } else {
            None
        };
        DoHeader::Range {
            var,
            start,
            end,
            step,
            local_type: None,
        }
    };
    c.expect_eof()?;

    let (body, terminated_label) = parse_do_body(stream, end_label, span)?;

    Ok((
        Stmt {
            label,
            kind: StmtKind::Do {
                construct_name,
                end_label: terminated_label.or(end_label),
                header,
                body,
            },
            span,
        },
        terminated_label,
    ))
}

fn validate_do_concurrent_body(
    stmts: &[Stmt],
    self_name: Option<&str>,
    in_inner_do: bool,
    inner_names: &mut Vec<(String, bool)>,
) -> Result<(), FortranError> {
    fn with_named_scope<F>(
        inner_names: &mut Vec<(String, bool)>,
        name: Option<&String>,
        is_do: bool,
        f: F,
    ) -> Result<(), FortranError>
    where
        F: FnOnce(&mut Vec<(String, bool)>) -> Result<(), FortranError>,
    {
        if let Some(n) = name {
            inner_names.push((n.clone(), is_do));
        }
        let res = f(inner_names);
        if name.is_some() {
            inner_names.pop();
        }
        res
    }
    for st in stmts {
        match &st.kind {
            StmtKind::Return { .. } => {
                return Err(FortranError::new(
                    Phase::Parse,
                    st.span,
                    "RETURN statement is not permitted inside DO CONCURRENT",
                ));
            }
            StmtKind::Exit {
                construct_name: None,
            } if !in_inner_do => {
                return Err(FortranError::new(
                    Phase::Parse,
                    st.span,
                    "EXIT statement cannot leave a DO CONCURRENT construct",
                ));
            }
            StmtKind::Exit {
                construct_name: Some(name),
            } if !inner_names.iter().any(|(n, _)| n == name) => {
                return Err(FortranError::new(
                    Phase::Parse,
                    st.span,
                    format!("EXIT {name} cannot leave a DO CONCURRENT construct"),
                ));
            }
            StmtKind::Cycle {
                construct_name: Some(name),
            } if self_name != Some(name.as_str())
                && !inner_names.iter().any(|(n, is_do)| *is_do && n == name) =>
            {
                return Err(FortranError::new(
                    Phase::Parse,
                    st.span,
                    format!("CYCLE {name} cannot transfer out of a DO CONCURRENT construct"),
                ));
            }
            StmtKind::Do {
                construct_name,
                body,
                ..
            } => with_named_scope(inner_names, construct_name.as_ref(), true, |names| {
                validate_do_concurrent_body(body, self_name, true, names)
            })?,
            StmtKind::Block {
                construct_name,
                body,
                ..
            } => with_named_scope(inner_names, construct_name.as_ref(), false, |names| {
                validate_do_concurrent_body(body, self_name, in_inner_do, names)
            })?,
            StmtKind::If {
                construct_name,
                then_body,
                else_ifs,
                else_body,
                ..
            } => with_named_scope(inner_names, construct_name.as_ref(), false, |names| {
                validate_do_concurrent_body(then_body, self_name, in_inner_do, names)?;
                for (_, eb) in else_ifs {
                    validate_do_concurrent_body(eb, self_name, in_inner_do, names)?;
                }
                validate_do_concurrent_body(else_body, self_name, in_inner_do, names)
            })?,
            StmtKind::SelectCase {
                construct_name,
                cases,
                ..
            } => with_named_scope(inner_names, construct_name.as_ref(), false, |names| {
                for c in cases {
                    validate_do_concurrent_body(&c.body, self_name, in_inner_do, names)?;
                }
                Ok(())
            })?,
            StmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => {
                validate_do_concurrent_body(then_body, self_name, in_inner_do, inner_names)?;
                for (_, ew) in else_wheres {
                    validate_do_concurrent_body(ew, self_name, in_inner_do, inner_names)?;
                }
            }
            StmtKind::Forall { body, .. } => {
                validate_do_concurrent_body(body, self_name, in_inner_do, inner_names)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_do_body(
    stream: &mut StmtStream<'_>,
    end_label: Option<u32>,
    span: Span,
) -> Result<(Vec<Stmt>, Option<u32>), FortranError> {
    let mut body = Vec::new();
    let terminated_label;
    if let Some(target_lbl) = end_label {
        loop {
            let Some(next) = stream.peek() else {
                return Err(FortranError::new(
                    Phase::Parse,
                    span,
                    format!("unterminated DO {target_lbl} loop"),
                ));
            };
            // Labeled DO terminated by `END DO` with matching label.
            if next.label == Some(target_lbl) && is_end_keyword(&next.tokens, "do", "enddo") {
                stream.advance();
                terminated_label = Some(target_lbl);
                break;
            }
            let (s, inner_term) = parse_exec_stmt(stream)?;
            let hit = s.label == Some(target_lbl) || inner_term == Some(target_lbl);
            body.push(s);
            if hit {
                terminated_label = Some(target_lbl);
                break;
            }
        }
    } else {
        loop {
            let Some(next) = stream.peek() else {
                return Err(FortranError::new(
                    Phase::Parse,
                    span,
                    "unterminated DO block (missing END DO)",
                ));
            };
            if is_end_keyword(&next.tokens, "do", "enddo") {
                terminated_label = next.label;
                stream.advance();
                break;
            }
            let (s, _) = parse_exec_stmt(stream)?;
            body.push(s);
        }
    }
    Ok((body, terminated_label))
}

fn parse_block_construct(
    stream: &mut StmtStream<'_>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<Stmt, FortranError> {
    let (construct_name, _) = strip_construct_name(tokens);
    let mut decls = Vec::new();
    let mut body = Vec::new();
    let mut in_exec = false;
    let end_label;
    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                span,
                "unterminated BLOCK construct (missing END BLOCK)",
            ));
        };
        if is_end_keyword(&next.tokens, "block", "endblock") {
            end_label = next.label;
            stream.advance();
            break;
        }
        if !in_exec && let Some(decl) = super::try_parse_spec_decl(stream)? {
            decls.push(decl);
            continue;
        }
        in_exec = true;
        let (s, _) = parse_exec_stmt(stream)?;
        body.push(s);
    }
    Ok(Stmt {
        label,
        kind: StmtKind::Block {
            construct_name,
            decls,
            body,
            end_label,
        },
        span,
    })
}

fn parse_associate_construct(
    stream: &mut StmtStream<'_>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<Stmt, FortranError> {
    let (construct_name, rest) = strip_construct_name(tokens);
    let mut c = StmtCursor::new(rest, span);
    c.pos += 1; // `associate`
    c.expect(&TokenKind::LParen, "`(` after ASSOCIATE")?;
    let mut bindings = Vec::new();
    loop {
        let (alias, _) = c.expect_ident()?;
        c.expect(&TokenKind::Arrow, "`=>` in ASSOCIATE binding")?;
        let selector = parse_expr(&mut c)?;
        bindings.push((alias, selector));
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect(&TokenKind::RParen, "`)` after ASSOCIATE bindings")?;
    c.expect_eof()?;

    let mut body = Vec::new();
    let end_label;
    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                span,
                "unterminated ASSOCIATE construct (missing END ASSOCIATE)",
            ));
        };
        if is_end_keyword(&next.tokens, "associate", "endassociate") {
            end_label = next.label;
            stream.advance();
            break;
        }
        let (s, _) = parse_exec_stmt(stream)?;
        body.push(s);
    }
    Ok(Stmt {
        label,
        kind: StmtKind::Associate {
            construct_name,
            bindings,
            body,
            end_label,
        },
        span,
    })
}

fn parse_select_case_construct(
    stream: &mut StmtStream<'_>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<Stmt, FortranError> {
    let (construct_name, rest) = strip_construct_name(tokens);
    let mut c = StmtCursor::new(rest, span);
    if !c.eat_ident("selectcase") {
        c.pos += 2; // `select`, `case`
    }
    c.expect(&TokenKind::LParen, "`(` after SELECT CASE")?;
    let expr = parse_expr(&mut c)?;
    c.expect(&TokenKind::RParen, "`)`")?;
    c.expect_eof()?;

    let mut cases: Vec<CaseArm> = Vec::new();
    let end_label;
    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                span,
                "unterminated SELECT CASE (missing END SELECT)",
            ));
        };
        if is_end_keyword(&next.tokens, "select", "endselect") {
            end_label = next.label;
            stream.advance();
            break;
        }
        if is_case_stmt(&next.tokens) {
            let case_raw = stream.advance().expect("peeked");
            let mut cc = StmtCursor::new(&case_raw.tokens, case_raw.span);
            cc.pos += 1; // `case`
            let selectors = if cc.eat_ident("default") {
                None
            } else {
                cc.expect(&TokenKind::LParen, "`(` after CASE")?;
                let mut sels = Vec::new();
                loop {
                    if cc.eat(&TokenKind::Colon) {
                        let hi = parse_expr(&mut cc)?;
                        sels.push(CaseSelector::Range {
                            lo: None,
                            hi: Some(hi),
                        });
                    } else {
                        let first = parse_expr(&mut cc)?;
                        if cc.eat(&TokenKind::Colon) {
                            let hi = if !matches!(
                                cc.peek().map(|t| &t.kind),
                                None | Some(TokenKind::Comma | TokenKind::RParen)
                            ) {
                                Some(parse_expr(&mut cc)?)
                            } else {
                                None
                            };
                            sels.push(CaseSelector::Range {
                                lo: Some(first),
                                hi,
                            });
                        } else {
                            sels.push(CaseSelector::Single(first));
                        }
                    }
                    if !cc.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                cc.expect(&TokenKind::RParen, "`)`")?;
                Some(sels)
            };
            cases.push(CaseArm {
                selectors,
                body: Vec::new(),
                span: case_raw.span,
            });
            continue;
        }
        let (s, _) = parse_exec_stmt(stream)?;
        if let Some(arm) = cases.last_mut() {
            arm.body.push(s);
        } else {
            return Err(FortranError::new(
                Phase::Parse,
                s.span,
                "statement inside SELECT CASE before first CASE arm",
            ));
        }
    }

    Ok(Stmt {
        label,
        kind: StmtKind::SelectCase {
            construct_name,
            expr,
            cases,
            end_label,
        },
        span,
    })
}

fn parse_where_construct(
    stream: Option<&mut StmtStream<'_>>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<Stmt, FortranError> {
    let (_, rest) = strip_construct_name(tokens);
    let close = find_matching_delim(rest, 1)
        .ok_or_else(|| FortranError::new(Phase::Parse, span, "unmatched `(` in WHERE"))?;
    let mut mc = StmtCursor::new(&rest[2..close], span);
    let mask = parse_expr(&mut mc)?;
    mc.expect_eof()?;
    let tail = &rest[close + 1..];

    if !tail.is_empty() {
        let inner = parse_simple_exec_stmt(tail, span)?;
        return Ok(Stmt {
            label,
            kind: StmtKind::Where {
                mask,
                then_body: alloc::vec![Stmt {
                    label: None,
                    kind: inner,
                    span,
                }],
                else_wheres: Vec::new(),
            },
            span,
        });
    }

    let Some(stream) = stream else {
        return Err(FortranError::new(
            Phase::Parse,
            span,
            "block WHERE is not allowed as single-line IF action statement",
        ));
    };

    let mut then_body = Vec::new();
    let mut else_wheres: Vec<(Option<Expr>, Vec<Stmt>)> = Vec::new();
    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                span,
                "unterminated WHERE block (missing END WHERE)",
            ));
        };
        if is_end_keyword(&next.tokens, "where", "endwhere") {
            stream.advance();
            break;
        }
        if is_elsewhere_stmt(&next.tokens) {
            if else_wheres.last().is_some_and(|(m, _)| m.is_none()) {
                return Err(FortranError::new(
                    Phase::Parse,
                    next.span,
                    "ELSEWHERE is not allowed after unmasked ELSEWHERE",
                ));
            }
            let ew = stream.advance().expect("peeked");
            let mut ec = StmtCursor::new(&ew.tokens, ew.span);
            if !ec.eat_ident("elsewhere") {
                ec.pos += 2; // `else`, `where`
            }
            let ew_mask = if ec.eat(&TokenKind::LParen) {
                let m = parse_expr(&mut ec)?;
                ec.expect(&TokenKind::RParen, "`)`")?;
                Some(m)
            } else {
                None
            };
            else_wheres.push((ew_mask, Vec::new()));
            continue;
        }
        let (s, _) = parse_exec_stmt(stream)?;
        if let Some((_, body)) = else_wheres.last_mut() {
            body.push(s);
        } else {
            then_body.push(s);
        }
    }

    Ok(Stmt {
        label,
        kind: StmtKind::Where {
            mask,
            then_body,
            else_wheres,
        },
        span,
    })
}

fn parse_forall_construct(
    stream: Option<&mut StmtStream<'_>>,
    label: Option<u32>,
    tokens: &[Token],
    span: Span,
) -> Result<Stmt, FortranError> {
    let (_, rest) = strip_construct_name(tokens);
    let close = find_matching_delim(rest, 1)
        .ok_or_else(|| FortranError::new(Phase::Parse, span, "unmatched `(` in FORALL"))?;
    let mut hc = StmtCursor::new(&rest[2..close], span);
    let (type_spec, headers, mask) = parse_concurrent_header(&mut hc)?;
    hc.expect_eof()?;

    let tail = &rest[close + 1..];
    if !tail.is_empty() {
        let inner = parse_simple_exec_stmt(tail, span)?;
        return Ok(Stmt {
            label,
            kind: StmtKind::Forall {
                type_spec,
                headers,
                mask,
                body: alloc::vec![Stmt {
                    label: None,
                    kind: inner,
                    span,
                }],
            },
            span,
        });
    }

    let Some(stream) = stream else {
        return Err(FortranError::new(
            Phase::Parse,
            span,
            "block FORALL is not allowed as single-line IF action statement",
        ));
    };

    let mut body = Vec::new();
    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                span,
                "unterminated FORALL block (missing END FORALL)",
            ));
        };
        if is_end_keyword(&next.tokens, "forall", "endforall") {
            stream.advance();
            break;
        }
        let (s, _) = parse_exec_stmt(stream)?;
        body.push(s);
    }

    Ok(Stmt {
        label,
        kind: StmtKind::Forall {
            type_spec,
            headers,
            mask,
            body,
        },
        span,
    })
}

fn parse_allocate_stmt(c: &mut StmtCursor<'_>) -> Result<StmtKind, FortranError> {
    c.pos += 1; // `allocate`
    c.expect(&TokenKind::LParen, "`(` after ALLOCATE")?;
    let type_spec = parse_optional_delimited_type_spec(c, true)?;
    let mut objects = Vec::new();
    let mut stat = None;
    let mut source = None;
    let mut mold = None;
    loop {
        if c.peek().is_some_and(|t| t.is_ident("stat"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
            stat = Some(parse_expr(c)?);
        } else if c.peek().is_some_and(|t| t.is_ident("source"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
            source = Some(parse_expr(c)?);
        } else if c.peek().is_some_and(|t| t.is_ident("mold"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
            mold = Some(parse_expr(c)?);
        } else if c.peek().is_some_and(|t| t.is_ident("errmsg"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
            let _ = parse_expr(c)?;
        } else {
            // Parse target object (`x` or `a%b`) with optional `(dim-spec-list)`.
            let (name, nsp) = c.expect_ident()?;
            let mut target = Expr::new(ExprKind::Var(name), nsp);
            let mut bounds = Vec::new();
            loop {
                if c.eat(&TokenKind::Percent) {
                    let (f, fsp) = c.expect_ident()?;
                    let sp = target.span.merge(fsp);
                    target = Expr::new(
                        ExprKind::Member {
                            base: Box::new(target),
                            field: f,
                        },
                        sp,
                    );
                } else if c.eat(&TokenKind::LParen) {
                    let d = parse_dim_spec_list(c)?;
                    let end = c.expect(&TokenKind::RParen, "`)`")?;
                    if c.peek().is_some_and(|t| t.kind == TokenKind::Percent) {
                        // Intermediate indexed component `arr(i)%comp(1:n)`.
                        let args = d
                            .into_iter()
                            .map(|ds| match ds {
                                DimSpec::Explicit { lower: None, upper } => CallArg::Value {
                                    keyword: None,
                                    expr: upper,
                                },
                                DimSpec::Explicit {
                                    lower: Some(lo),
                                    upper,
                                } => CallArg::Triplet {
                                    start: Some(Box::new(lo)),
                                    end: Some(Box::new(upper)),
                                    stride: None,
                                },
                                _ => CallArg::Triplet {
                                    start: None,
                                    end: None,
                                    stride: None,
                                },
                            })
                            .collect();
                        let sp = target.span.merge(end);
                        target = Expr::new(
                            ExprKind::CallOrIndex {
                                base: Box::new(target),
                                args,
                            },
                            sp,
                        );
                    } else {
                        bounds = d;
                        break;
                    }
                } else {
                    break;
                }
            }
            objects.push(AllocObject { target, bounds });
        }
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect(&TokenKind::RParen, "`)`")?;
    Ok(StmtKind::Allocate {
        type_spec,
        objects,
        stat,
        source,
        mold,
    })
}

fn parse_deallocate_stmt(c: &mut StmtCursor<'_>) -> Result<StmtKind, FortranError> {
    c.pos += 1;
    c.expect(&TokenKind::LParen, "`(` after DEALLOCATE")?;
    let mut objects = Vec::new();
    let mut stat = None;
    loop {
        if c.peek().is_some_and(|t| t.is_ident("stat"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
            stat = Some(parse_expr(c)?);
        } else if c.peek().is_some_and(|t| t.is_ident("errmsg"))
            && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
        {
            c.pos += 2;
            let _ = parse_expr(c)?;
        } else {
            objects.push(parse_expr(c)?);
        }
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    c.expect(&TokenKind::RParen, "`)`")?;
    Ok(StmtKind::Deallocate { objects, stat })
}

fn parse_print_stmt(c: &mut StmtCursor<'_>) -> Result<StmtKind, FortranError> {
    c.pos += 1; // `print`
    let fmt = if c.eat(&TokenKind::Star) {
        IoFmt::ListDirected
    } else {
        IoFmt::Expr(parse_expr(c)?)
    };
    let items = if c.eat(&TokenKind::Comma) && !c.is_eof() {
        parse_io_item_list(c)?
    } else {
        Vec::new()
    };
    Ok(StmtKind::Print { fmt, items })
}

fn parse_write_stmt(c: &mut StmtCursor<'_>) -> Result<StmtKind, FortranError> {
    c.pos += 1; // `write`
    let controls = parse_io_control_list(c)?;
    c.eat(&TokenKind::Comma);
    let items = if !c.is_eof() {
        parse_io_item_list(c)?
    } else {
        Vec::new()
    };
    Ok(StmtKind::Write { controls, items })
}

fn parse_read_stmt(c: &mut StmtCursor<'_>) -> Result<StmtKind, FortranError> {
    c.pos += 1; // `read`
    if c.peek().is_some_and(|t| t.kind == TokenKind::LParen) {
        let controls = parse_io_control_list(c)?;
        c.eat(&TokenKind::Comma);
        let items = if !c.is_eof() {
            parse_io_item_list(c)?
        } else {
            Vec::new()
        };
        Ok(StmtKind::Read { controls, items })
    } else {
        // Short form `READ *, x, y` or `READ 100, x` or `READ '(I5)', x`.
        let fmt_val = if c.eat(&TokenKind::Star) {
            IoControlVal::Star
        } else {
            IoControlVal::Expr(parse_expr(c)?)
        };
        let controls = alloc::vec![
            IoControl {
                keyword: Some(String::from("unit")),
                value: IoControlVal::Star,
            },
            IoControl {
                keyword: Some(String::from("fmt")),
                value: fmt_val,
            },
        ];
        let items = if c.eat(&TokenKind::Comma) && !c.is_eof() {
            parse_io_item_list(c)?
        } else {
            Vec::new()
        };
        Ok(StmtKind::Read { controls, items })
    }
}

fn parse_io_control_stmt(c: &mut StmtCursor<'_>) -> Result<Vec<IoControl>, FortranError> {
    c.pos += 1;
    parse_io_control_list(c)
}

fn parse_file_pos_stmt(c: &mut StmtCursor<'_>) -> Result<Vec<IoControl>, FortranError> {
    c.pos += 1;
    if c.peek().is_some_and(|t| t.kind == TokenKind::LParen) {
        parse_io_control_list(c)
    } else {
        let unit = parse_expr(c)?;
        Ok(alloc::vec![IoControl {
            keyword: Some(String::from("unit")),
            value: IoControlVal::Expr(unit),
        }])
    }
}

fn parse_io_control_list(c: &mut StmtCursor<'_>) -> Result<Vec<IoControl>, FortranError> {
    c.expect(&TokenKind::LParen, "`(` in I/O control list")?;
    let mut controls = Vec::new();
    if !c.peek().is_some_and(|t| t.kind == TokenKind::RParen) {
        loop {
            let keyword = if let Some(t0) = c.peek()
                && let TokenKind::Ident(kw) = &t0.kind
                && c.peek_n(1).is_some_and(|t| t.kind == TokenKind::Assign)
            {
                let kw = kw.clone();
                c.pos += 2;
                Some(kw)
            } else {
                None
            };
            let value = if c.eat(&TokenKind::Star) {
                IoControlVal::Star
            } else {
                IoControlVal::Expr(parse_expr(c)?)
            };
            controls.push(IoControl { keyword, value });
            if !c.eat(&TokenKind::Comma) {
                break;
            }
        }
    }
    c.expect(&TokenKind::RParen, "`)`")?;
    Ok(controls)
}

fn parse_io_item_list(c: &mut StmtCursor<'_>) -> Result<Vec<IoItem>, FortranError> {
    let mut items = Vec::new();
    loop {
        items.push(parse_io_item(c)?);
        if !c.eat(&TokenKind::Comma) {
            break;
        }
    }
    Ok(items)
}

fn parse_io_item(c: &mut StmtCursor<'_>) -> Result<IoItem, FortranError> {
    if let Some(imp) = try_parse_implied_do(c, parse_io_item, |items, var, start, end, step| {
        IoItem::ImpliedDo {
            items,
            var,
            start,
            end,
            step,
        }
    })? {
        return Ok(imp);
    }
    Ok(IoItem::Expr(parse_expr(c)?))
}
