//! Top-level Fortran 90/77 parser turning logical statements into a [`SourceFile`].

pub(crate) mod decl;
pub(crate) mod entry;
pub(crate) mod expr;
pub(crate) mod stmt;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::lexer::lex;
use crate::fortran::span::Span;
use crate::fortran::token::{LogicalStmt, SourceForm, Token, TokenKind};

use self::decl::{
    parse_access_stmt, parse_bind_c, parse_common_stmt, parse_data_groups, parse_dimension_stmt,
    parse_equivalence_stmt, parse_ident_list_decl, parse_implicit_stmt, parse_intent_spec,
    parse_named_dims_list, parse_namelist_stmt, parse_parameter_stmt, parse_save_stmt,
    parse_type_decl_rest, parse_use_stmt, try_parse_generic_op_or_assign,
    try_parse_type_spec_prefix,
};
use self::expr::{StmtCursor, find_matching_delim, find_top_level};
use self::stmt::{
    StmtStream, is_do_stmt, is_end_keyword, is_forall_stmt, is_if_stmt, is_select_case_stmt,
    is_where_stmt, parse_exec_stmt,
};

/// Parse a Fortran source string in the selected [`SourceForm`] into a [`SourceFile`].
pub fn parse(source: &str, form: SourceForm) -> Result<SourceFile, Vec<FortranError>> {
    let mut raw_stmts = lex(source, form)?;
    for s in &mut raw_stmts {
        if s.fixed_form {
            normalize_fixed_tokens(&mut s.tokens);
        }
    }
    let mut stream = StmtStream::new(&raw_stmts);
    let mut units = Vec::new();
    let mut errors = Vec::new();

    while stream.peek().is_some() {
        match parse_program_unit(&mut stream) {
            Ok(unit) => units.push(unit),
            Err(e) => {
                errors.push(e);
                // Advance past the next top-level END to attempt recovery.
                while let Some(s) = stream.advance() {
                    if is_unit_end(&s.tokens) {
                        break;
                    }
                }
            }
        }
    }

    let units = entry::split_entries(units, &mut errors);
    if errors.is_empty() {
        Ok(SourceFile { units })
    } else {
        Err(errors)
    }
}

fn split_fixed_prefix_token(s: &str) -> Option<(&'static str, &str)> {
    const PREFIXES: &[&str] = &[
        "recursive",
        "pure",
        "elemental",
        "impure",
        "module",
        "double",
    ];
    const FOLLOWERS: &[&str] = &[
        "subroutine",
        "function",
        "recursive",
        "pure",
        "elemental",
        "impure",
        "module",
        "double",
        "precision",
        "integer",
        "real",
        "complex",
        "logical",
        "character",
        "type",
    ];
    for &pfx in PREFIXES {
        if let Some(rest) = s.strip_prefix(pfx)
            && !rest.is_empty()
            && (FOLLOWERS.iter().any(|&f| rest == f || rest.starts_with(f)))
        {
            return Some((pfx, rest));
        }
    }
    None
}

/// Split common fixed-form fused keywords (`GOTO10`, `DO10I=1,N`, `CALLFOO(...)`,
/// `RECURSIVESUBROUTINE`, `DOUBLEPRECISION`) and rejoin blank-split identifiers
/// inside parenthesized clauses (e.g. `PARAMETER ( er 1 = ... )`).
fn normalize_fixed_tokens(tokens: &mut Vec<Token>) {
    if tokens.is_empty() {
        return;
    }

    // Rejoin fixed-form blank-separated identifier+digits inside parens (e.g. `er 1` -> `er1`).
    let mut depth: i32 = 0;
    let mut idx = 0usize;
    while idx < tokens.len() {
        match &tokens[idx].kind {
            TokenKind::LParen | TokenKind::LBracket => depth += 1,
            TokenKind::RParen | TokenKind::RBracket => depth = (depth - 1).max(0),
            TokenKind::Ident(id)
                if depth > 0
                    && idx + 1 < tokens.len()
                    && matches!(
                        tokens[idx + 1].kind,
                        TokenKind::IntLit { value, kind: None } if value >= 0
                    ) =>
            {
                if let TokenKind::IntLit { value, .. } = tokens[idx + 1].kind {
                    let merged = format!("{id}{value}");
                    let sp = tokens[idx].span.merge(tokens[idx + 1].span);
                    tokens[idx] = Token::new(TokenKind::Ident(merged), sp);
                    tokens.remove(idx + 1);
                    continue;
                }
            }
            _ => {}
        }
        idx += 1;
    }

    // Split fused fixed-form procedure/type header prefixes when not an assignment or `::` decl.
    if find_top_level(tokens, &TokenKind::Assign).is_none()
        && find_top_level(tokens, &TokenKind::DoubleColon).is_none()
    {
        let mut head = 0usize;
        while head < tokens.len() {
            let split = if let TokenKind::Ident(ref cur) = tokens[head].kind {
                split_fixed_prefix_token(cur).map(|(p, r)| (p, String::from(r), tokens[head].span))
            } else {
                None
            };
            let Some((pfx, rest, sp)) = split else {
                break;
            };
            tokens[head] = Token::new(TokenKind::Ident(String::from(pfx)), sp);
            tokens.insert(head + 1, Token::new(TokenKind::Ident(rest), sp));
            head += 1;
        }
    }

    let TokenKind::Ident(first) = &tokens[0].kind else {
        return;
    };
    let span = tokens[0].span;
    let s = first.clone();

    // `GOTO<digits>` (standalone statement token only).
    if tokens.len() == 1
        && let Some(rest) = s.strip_prefix("goto")
        && !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
        && let Ok(v) = rest.parse::<i128>()
    {
        tokens[0] = Token::new(TokenKind::Ident(String::from("goto")), span);
        tokens.insert(
            1,
            Token::new(
                TokenKind::IntLit {
                    value: v,
                    kind: None,
                },
                span,
            ),
        );
        return;
    }

    // `IF (cond) <action>`: normalize fused keywords in single-line logical IF tail.
    if s == "if"
        && tokens.get(1).is_some_and(|t| t.kind == TokenKind::LParen)
        && let Some(close) = find_matching_delim(tokens, 1)
        && close + 1 < tokens.len()
    {
        let tail = &tokens[close + 1..];
        let is_block_if = tail.len() == 1 && tail[0].is_ident("then");
        let is_arith_if = matches!(
            tail.first().map(|t| &t.kind),
            Some(TokenKind::IntLit { .. })
        );
        if !is_block_if && !is_arith_if && !tail[0].is_ident("if") {
            let mut norm_tail = tail.to_vec();
            normalize_fixed_tokens(&mut norm_tail);
            tokens.splice(close + 1.., norm_tail);
        }
        return;
    }

    // `DO<label> <var> = start, end` and `DO<label><var> = start, end`.
    if let Some(rest) = s.strip_prefix("do")
        && !rest.is_empty()
        && let Some(eq_idx) = find_top_level(tokens, &TokenKind::Assign)
    {
        if eq_idx == 2
            && matches!(tokens.get(1).map(|t| &t.kind), Some(TokenKind::Ident(_)))
            && rest.bytes().all(|b| b.is_ascii_digit())
            && find_top_level(&tokens[3..], &TokenKind::Comma).is_some()
            && let Ok(v) = rest.parse::<i128>()
        {
            tokens[0] = Token::new(TokenKind::Ident(String::from("do")), span);
            tokens.insert(
                1,
                Token::new(
                    TokenKind::IntLit {
                        value: v,
                        kind: None,
                    },
                    span,
                ),
            );
            return;
        }
        if eq_idx == 1 && find_top_level(&tokens[2..], &TokenKind::Comma).is_some() {
            let digits_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
            let var_part = &rest[digits_len..];
            if !var_part.is_empty() && var_part.as_bytes()[0].is_ascii_alphabetic() {
                let mut repl = Vec::new();
                repl.push(Token::new(TokenKind::Ident(String::from("do")), span));
                if digits_len > 0
                    && let Ok(v) = rest[..digits_len].parse::<i128>()
                {
                    repl.push(Token::new(
                        TokenKind::IntLit {
                            value: v,
                            kind: None,
                        },
                        span,
                    ));
                }
                repl.push(Token::new(TokenKind::Ident(String::from(var_part)), span));
                tokens.splice(0..1, repl);
                return;
            }
        }
    }

    // `CALL<name>(...)` (must end at matching `)`, with no top-level `=` or `=>`).
    if let Some(rest) = s.strip_prefix("call")
        && !rest.is_empty()
        && rest.as_bytes()[0].is_ascii_alphabetic()
        && tokens.len() >= 2
        && tokens[1].kind == TokenKind::LParen
        && find_matching_delim(tokens, 1) == Some(tokens.len() - 1)
        && find_top_level(tokens, &TokenKind::Assign).is_none()
        && find_top_level(tokens, &TokenKind::Arrow).is_none()
    {
        tokens[0] = Token::new(TokenKind::Ident(String::from("call")), span);
        tokens.insert(1, Token::new(TokenKind::Ident(String::from(rest)), span));
    }
}

fn is_unit_end(tokens: &[Token]) -> bool {
    let Some(first) = tokens.first() else {
        return false;
    };
    let tail = if first.is_ident("end") {
        if tokens.len() == 1 {
            return true;
        }
        if tokens[1].is_ident("block") && tokens.get(2).is_some_and(|t| t.is_ident("data")) {
            &tokens[3..]
        } else if tokens[1].as_ident().is_some_and(|kw| {
            matches!(
                kw,
                "program"
                    | "subroutine"
                    | "function"
                    | "module"
                    | "submodule"
                    | "procedure"
                    | "blockdata"
            )
        }) {
            &tokens[2..]
        } else {
            return false;
        }
    } else if first.as_ident().is_some_and(|kw| {
        matches!(
            kw,
            "endprogram"
                | "endsubroutine"
                | "endfunction"
                | "endmodule"
                | "endsubmodule"
                | "endprocedure"
                | "endblockdata"
        )
    }) {
        &tokens[1..]
    } else {
        return false;
    };
    tail.is_empty() || (tail.len() == 1 && matches!(tail[0].kind, TokenKind::Ident(_)))
}

fn parse_program_unit(stream: &mut StmtStream<'_>) -> Result<ProgramUnit, FortranError> {
    let first = stream
        .peek()
        .ok_or_else(|| FortranError::new(Phase::Parse, Span::DUMMY, "expected program unit"))?;
    let tokens = &first.tokens;

    if is_module_header(tokens) {
        return Ok(ProgramUnit::Module(parse_module(stream)?));
    }
    if is_submodule_header(tokens) {
        return Ok(ProgramUnit::Module(parse_submodule(stream)?));
    }
    if is_block_data_header(tokens) {
        return Ok(ProgramUnit::BlockData(parse_block_data(stream)?));
    }
    if is_subprogram_header(tokens) {
        return Ok(ProgramUnit::Subprogram(parse_subprogram(stream)?));
    }
    Ok(ProgramUnit::MainProgram(parse_main_program(stream)?))
}

fn is_module_header(tokens: &[Token]) -> bool {
    // `MODULE name` (not `MODULE PROCEDURE ...`, not `MODULE = ...`).
    tokens.len() == 2
        && tokens[0].is_ident("module")
        && matches!(tokens[1].kind, TokenKind::Ident(ref s) if s != "procedure")
}

fn is_submodule_header(tokens: &[Token]) -> bool {
    tokens.first().is_some_and(|t| t.is_ident("submodule"))
        && tokens.get(1).is_some_and(|t| t.kind == TokenKind::LParen)
        && find_top_level(tokens, &TokenKind::Assign).is_none()
}

fn is_block_data_header(tokens: &[Token]) -> bool {
    if tokens.first().is_some_and(|t| t.is_ident("blockdata")) {
        return find_top_level(tokens, &TokenKind::Assign).is_none();
    }
    tokens.first().is_some_and(|t| t.is_ident("block"))
        && tokens.get(1).is_some_and(|t| t.is_ident("data"))
        && find_top_level(tokens, &TokenKind::Assign).is_none()
}

fn is_program_header(tokens: &[Token]) -> bool {
    tokens.len() == 2
        && tokens[0].is_ident("program")
        && matches!(tokens[1].kind, TokenKind::Ident(_))
}

/// Detect `[prefixes...] SUBROUTINE name ...` or `[prefixes...] [type] FUNCTION name ...`.
fn is_subprogram_header(tokens: &[Token]) -> bool {
    if find_top_level(tokens, &TokenKind::DoubleColon).is_some() {
        return false;
    }
    // `BIND(C, NAME="...")` has its `=` inside parentheses, never at the top level.
    if find_top_level(tokens, &TokenKind::Assign).is_some() {
        return false;
    }
    let mut c = StmtCursor::new(tokens, Span::DUMMY);
    // Scan optional prefixes (`RECURSIVE`, `PURE`, `ELEMENTAL`, `IMPURE`, `MODULE`) and optional TypeSpec.
    loop {
        if let Some(kw) = c.peek().and_then(Token::as_ident) {
            match kw {
                "subroutine" => {
                    return c
                        .peek_n(1)
                        .is_some_and(|t| matches!(t.kind, TokenKind::Ident(_)));
                }
                "function" => {
                    return c
                        .peek_n(1)
                        .is_some_and(|t| matches!(t.kind, TokenKind::Ident(_)));
                }
                "recursive" | "pure" | "elemental" | "impure" | "module" => {
                    c.pos += 1;
                    continue;
                }
                _ => {}
            }
        }
        if try_parse_type_spec_prefix(&mut c).is_some() {
            continue;
        }
        return false;
    }
}

fn parse_main_program(stream: &mut StmtStream<'_>) -> Result<MainProgram, FortranError> {
    let start_span = stream.peek().map_or(Span::DUMMY, |s| s.span);
    let name = if stream.peek().is_some_and(|s| is_program_header(&s.tokens)) {
        let hdr = stream.advance().expect("peeked");
        hdr.tokens[1].as_ident().map(String::from)
    } else {
        None
    };

    let (uses, decls, body, contains, end_label, end_span) = parse_unit_body(stream, false)?;
    Ok(MainProgram {
        name,
        uses,
        decls,
        body,
        contains,
        end_label,
        span: start_span.merge(end_span),
    })
}

fn parse_module(stream: &mut StmtStream<'_>) -> Result<ModuleUnit, FortranError> {
    let hdr = stream.advance().expect("module header");
    let start_span = hdr.span;
    let name = hdr.tokens[1]
        .as_ident()
        .map(String::from)
        .unwrap_or_default();

    let (uses, decls, body, contains, _, end_span) = parse_unit_body(stream, true)?;
    if let Some(first_exec) = body.first() {
        return Err(FortranError::new(
            Phase::Parse,
            first_exec.span,
            "executable statement is not allowed in MODULE specification part",
        ));
    }
    Ok(ModuleUnit {
        name,
        parent_module: None,
        uses,
        decls,
        contains,
        span: start_span.merge(end_span),
    })
}

fn parse_submodule(stream: &mut StmtStream<'_>) -> Result<ModuleUnit, FortranError> {
    let hdr = stream.advance().expect("submodule header");
    let start_span = hdr.span;
    let mut c = StmtCursor::new(&hdr.tokens, hdr.span);
    c.pos += 1; // `submodule`
    c.expect(&TokenKind::LParen, "`(` after SUBMODULE")?;
    let (ancestor, _) = c.expect_ident()?;
    // Optional `:parent_submodule`--use the root ancestor module for link/scope resolution.
    if c.eat(&TokenKind::Colon) {
        let _ = c.expect_ident()?;
    }
    c.expect(&TokenKind::RParen, "`)` after SUBMODULE parent")?;
    let (name, _) = c.expect_ident()?;
    c.expect_eof()?;

    let (uses, decls, body, contains, _, end_span) = parse_unit_body(stream, true)?;
    if let Some(first_exec) = body.first() {
        return Err(FortranError::new(
            Phase::Parse,
            first_exec.span,
            "executable statement is not allowed in SUBMODULE specification part",
        ));
    }
    Ok(ModuleUnit {
        name,
        parent_module: Some(ancestor),
        uses,
        decls,
        contains,
        span: start_span.merge(end_span),
    })
}

fn parse_block_data(stream: &mut StmtStream<'_>) -> Result<BlockDataUnit, FortranError> {
    let hdr = stream.advance().expect("block data header");
    let start_span = hdr.span;
    let mut c = StmtCursor::new(&hdr.tokens, hdr.span);
    if !c.eat_ident("blockdata") {
        c.pos += 2; // `block`, `data`
    }
    let name = if !c.is_eof() {
        Some(c.expect_ident()?.0)
    } else {
        None
    };
    c.expect_eof()?;
    let (uses, decls, body, contains, _, end_span) = parse_unit_body(stream, true)?;
    if let Some(first_exec) = body.first() {
        return Err(FortranError::new(
            Phase::Parse,
            first_exec.span,
            "executable statement is not allowed in BLOCK DATA",
        ));
    }
    if !contains.is_empty() {
        return Err(FortranError::new(
            Phase::Parse,
            start_span,
            "CONTAINS is not allowed in BLOCK DATA",
        ));
    }
    Ok(BlockDataUnit {
        name,
        uses,
        decls,
        span: start_span.merge(end_span),
    })
}

fn parse_subprogram(stream: &mut StmtStream<'_>) -> Result<Subprogram, FortranError> {
    let hdr = stream.advance().expect("subprogram header");
    let start_span = hdr.span;
    let mut c = StmtCursor::new(&hdr.tokens, hdr.span);

    let mut is_recursive = false;
    let mut is_pure = false;
    let mut explicit_impure = false;
    let mut is_elemental = false;
    let mut is_module_proc = false;
    let mut is_separate_module_proc = false;
    let mut return_type = None;
    let kind;

    loop {
        if let Some(kw) = c.peek().and_then(Token::as_ident) {
            match kw {
                "recursive" => {
                    is_recursive = true;
                    c.pos += 1;
                    continue;
                }
                "pure" => {
                    is_pure = true;
                    c.pos += 1;
                    continue;
                }
                "elemental" => {
                    is_elemental = true;
                    if !explicit_impure {
                        is_pure = true;
                    }
                    c.pos += 1;
                    continue;
                }
                "impure" => {
                    explicit_impure = true;
                    is_pure = false;
                    c.pos += 1;
                    continue;
                }
                "module" => {
                    is_module_proc = true;
                    c.pos += 1;
                    continue;
                }
                "subroutine" => {
                    kind = SubprogramKind::Subroutine;
                    c.pos += 1;
                    break;
                }
                "function" => {
                    kind = SubprogramKind::Function;
                    c.pos += 1;
                    break;
                }
                "procedure" if is_module_proc => {
                    kind = SubprogramKind::Subroutine;
                    is_separate_module_proc = true;
                    c.pos += 1;
                    break;
                }
                _ => {}
            }
        }
        if let Some(ts) = try_parse_type_spec_prefix(&mut c) {
            return_type = Some(ts);
            continue;
        }
        return Err(FortranError::new(
            Phase::Parse,
            c.cur_span(),
            "expected SUBROUTINE or FUNCTION header",
        ));
    }

    let (name, _) = c.expect_ident()?;
    let (params, result_name, bind_c) = parse_subprogram_params_and_result(&mut c)?;
    c.expect_eof()?;
    let (uses, decls, body, contains, end_label, end_span) = parse_unit_body(stream, false)?;

    Ok(Subprogram {
        kind,
        name,
        params,
        return_type,
        result_name,
        is_recursive,
        is_pure,
        is_elemental,
        is_module_proc,
        is_separate_module_proc,
        bind_c,
        uses,
        decls,
        body,
        contains,
        end_label,
        span: start_span.merge(end_span),
        entry: None,
    })
}

/// Parse optional `(p1, p2, *)`, optional `RESULT(r)` and optional `BIND(C [, NAME="..."])` in either order.
#[allow(clippy::type_complexity)]
pub(crate) fn parse_subprogram_params_and_result(
    c: &mut StmtCursor<'_>,
) -> Result<(Vec<DummyParam>, Option<String>, Option<Option<String>>), FortranError> {
    let mut params = Vec::new();
    if c.eat(&TokenKind::LParen) {
        if !c.peek().is_some_and(|t| t.kind == TokenKind::RParen) {
            loop {
                if c.eat(&TokenKind::Star) {
                    params.push(DummyParam::AltReturn);
                } else {
                    let (p, _) = c.expect_ident()?;
                    params.push(DummyParam::Name(p));
                }
                if !c.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        c.expect(&TokenKind::RParen, "`)`")?;
    }

    let mut result_name = None;
    let mut bind_c = None;
    loop {
        if c.eat_ident("result") {
            c.expect(&TokenKind::LParen, "`(` after RESULT")?;
            let (r, _) = c.expect_ident()?;
            c.expect(&TokenKind::RParen, "`)`")?;
            result_name = Some(r);
        } else if c.peek().is_some_and(|t| t.is_ident("bind")) {
            let cname = parse_bind_c(c)?;
            bind_c = Some(cname);
        } else {
            break;
        }
    }
    Ok((params, result_name, bind_c))
}

/// Parse the specification part, execution part, optional `CONTAINS` internal/module
/// subprograms, and closing `END [...]` statement of a program unit.
#[allow(clippy::type_complexity)]
fn parse_unit_body(
    stream: &mut StmtStream<'_>,
    spec_only: bool,
) -> Result<
    (
        Vec<UseStmt>,
        Vec<DeclStmt>,
        Vec<Stmt>,
        Vec<Subprogram>,
        Option<u32>,
        Span,
    ),
    FortranError,
> {
    let start_span = stream.peek().map_or(Span::DUMMY, |s| s.span);
    if stream.depth >= stmt::MAX_STMT_DEPTH {
        return Err(FortranError::new(
            Phase::Parse,
            start_span,
            "program unit nesting exceeds maximum depth",
        ));
    }
    stream.depth += 1;
    let res = parse_unit_body_inner(stream, spec_only, start_span);
    stream.depth -= 1;
    res
}

#[allow(clippy::type_complexity)]
fn parse_unit_body_inner(
    stream: &mut StmtStream<'_>,
    spec_only: bool,
    start_span: Span,
) -> Result<
    (
        Vec<UseStmt>,
        Vec<DeclStmt>,
        Vec<Stmt>,
        Vec<Subprogram>,
        Option<u32>,
        Span,
    ),
    FortranError,
> {
    let mut uses = Vec::new();
    let mut decls = Vec::new();
    let mut body = Vec::new();
    let mut contains = Vec::new();
    let mut in_exec = false;

    while let Some(next) = stream.peek() {
        if is_unit_end(&next.tokens) {
            let end_label = next.label;
            let end_span = next.span;
            stream.advance();
            return Ok((uses, decls, body, contains, end_label, end_span));
        }

        if next.tokens.len() == 1 && next.tokens[0].is_ident("contains") {
            let contains_span = next.span;
            stream.advance();
            while let Some(sub_next) = stream.peek() {
                if is_unit_end(&sub_next.tokens) {
                    let end_label = sub_next.label;
                    let end_span = sub_next.span;
                    stream.advance();
                    return Ok((uses, decls, body, contains, end_label, end_span));
                }
                contains.push(parse_subprogram(stream)?);
            }
            return Err(FortranError::new(
                Phase::Parse,
                contains_span,
                "missing END after CONTAINS",
            ));
        }

        if !in_exec {
            if is_use_stmt(&next.tokens) {
                let raw = stream.advance().expect("peeked");
                let mut c = StmtCursor::new(&raw.tokens, raw.span);
                uses.push(parse_use_stmt(&mut c, raw.span)?);
                continue;
            }
            if let Some(decl) = try_parse_spec_decl(stream)? {
                decls.push(decl);
                continue;
            }
            if !spec_only {
                in_exec = true;
            }
        } else if !spec_only
            && body.iter().all(|s| {
                matches!(
                    s.kind,
                    StmtKind::Assign {
                        lhs: Expr {
                            kind: ExprKind::CallOrIndex { .. },
                            ..
                        },
                        ..
                    }
                )
            })
            && let Some(decl) = try_parse_spec_decl(stream)?
        {
            decls.push(decl);
            continue;
        }

        let (stmt, _) = parse_exec_stmt(stream)?;
        body.push(stmt);
    }

    Err(FortranError::new(
        Phase::Parse,
        start_span,
        "missing END statement at end of program unit",
    ))
}

fn is_use_stmt(tokens: &[Token]) -> bool {
    if !tokens.first().is_some_and(|t| t.is_ident("use")) {
        return false;
    }
    if find_top_level(tokens, &TokenKind::Assign).is_some() {
        return false;
    }
    tokens.len() >= 2
        && !matches!(
            tokens[1].kind,
            TokenKind::LParen | TokenKind::Percent | TokenKind::Arrow | TokenKind::Colon
        )
}

fn is_type_def_header(tokens: &[Token]) -> bool {
    if !tokens.first().is_some_and(|t| t.is_ident("type")) {
        return false;
    }
    if tokens.len() < 2 {
        return false;
    }
    // `TYPE(name)` is a type declaration, NOT a derived type definition.
    if tokens[1].kind == TokenKind::LParen {
        return false;
    }
    if matches!(
        tokens[1].kind,
        TokenKind::Assign | TokenKind::Arrow | TokenKind::Percent | TokenKind::Colon
    ) {
        return false;
    }
    // `TYPE [, PUBLIC|PRIVATE|BIND(C)] [::] name`
    find_top_level(tokens, &TokenKind::Assign).is_none()
}

fn parse_derived_type_def(stream: &mut StmtStream<'_>) -> Result<DerivedTypeDef, FortranError> {
    let hdr = stream.advance().expect("type header");
    let start_span = hdr.span;
    let mut c = StmtCursor::new(&hdr.tokens, hdr.span);
    c.pos += 1; // `type`

    let mut is_public = None;
    let mut bind_c = false;
    while c.eat(&TokenKind::Comma) {
        if c.eat_ident("public") {
            is_public = Some(true);
        } else if c.eat_ident("private") {
            is_public = Some(false);
        } else if c.peek().is_some_and(|t| t.is_ident("bind")) {
            let _ = parse_bind_c(&mut c)?;
            bind_c = true;
        } else {
            // F2018 7.5.7: type extension.
            let what = match c.peek() {
                Some(t) if t.is_ident("abstract") || t.is_ident("extends") => {
                    "type extension (ABSTRACT, EXTENDS) is not supported"
                }
                _ => "invalid attribute on TYPE definition",
            };
            return Err(FortranError::new(Phase::Parse, c.cur_span(), what));
        }
    }
    c.eat(&TokenKind::DoubleColon);
    let (name, _) = c.expect_ident()?;
    if c.peek().is_some_and(|t| t.kind == TokenKind::LParen) {
        // F2018 7.5.3.
        let msg = "parameterized derived types are not supported";
        return Err(FortranError::new(Phase::Parse, c.cur_span(), msg));
    }
    c.expect_eof()?;

    let mut is_sequence = false;
    let mut is_private_components = false;
    let mut components = Vec::new();
    let end_span;

    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                start_span,
                format!("unterminated TYPE `{name}` (missing END TYPE)"),
            ));
        };
        if is_end_keyword(&next.tokens, "type", "endtype") {
            end_span = next.span;
            stream.advance();
            break;
        }
        let raw = stream.advance().expect("peeked");
        if raw.tokens.len() == 1 && raw.tokens[0].is_ident("sequence") {
            is_sequence = true;
            continue;
        }
        if raw.tokens.len() == 1 && raw.tokens[0].is_ident("private") {
            is_private_components = true;
            continue;
        }
        if raw.tokens.len() == 1 && raw.tokens[0].is_ident("contains") {
            // F2018 7.5.5.
            let msg = "type-bound procedures are not supported";
            return Err(FortranError::new(Phase::Parse, raw.span, msg));
        }
        if let Some(decl) = try_parse_decl_stmt(raw)? {
            components.push(decl);
        } else {
            return Err(FortranError::new(
                Phase::Parse,
                raw.span,
                format!("expected component declaration inside TYPE `{name}`"),
            ));
        }
    }

    Ok(DerivedTypeDef {
        name,
        is_public,
        is_sequence,
        is_private_components,
        bind_c,
        components,
        span: start_span.merge(end_span),
    })
}

fn is_interface_header(tokens: &[Token]) -> bool {
    if find_top_level(tokens, &TokenKind::Assign).is_some() {
        return false;
    }
    if tokens.first().is_some_and(|t| t.is_ident("abstract"))
        && tokens.get(1).is_some_and(|t| t.is_ident("interface"))
    {
        return true;
    }
    tokens.first().is_some_and(|t| t.is_ident("interface"))
        && !tokens.get(1).is_some_and(|t| {
            matches!(
                t.kind,
                TokenKind::LParen | TokenKind::Percent | TokenKind::Arrow | TokenKind::Colon
            )
        })
}

fn parse_interface_block(stream: &mut StmtStream<'_>) -> Result<InterfaceBlock, FortranError> {
    let hdr = stream.advance().expect("interface header");
    let start_span = hdr.span;
    let mut c = StmtCursor::new(&hdr.tokens, hdr.span);
    let is_abstract = c.eat_ident("abstract");
    c.pos += 1; // `interface`

    let spec = if c.is_eof() {
        None
    } else if let Some(gs) = try_parse_generic_op_or_assign(&mut c)? {
        Some(gs)
    } else {
        let (name, span) = c.expect_ident()?;
        if matches!(name.as_str(), "read" | "write")
            && c.peek().is_some_and(|t| t.kind == TokenKind::LParen)
        {
            return Err(FortranError::new(
                Phase::Parse,
                span,
                "defined derived-type input/output is not supported",
            ));
        }
        Some(GenericSpec::Name(name))
    };
    c.expect_eof()?;

    let mut module_procedures = Vec::new();
    let mut bodies = Vec::new();
    let end_span;

    loop {
        let Some(next) = stream.peek() else {
            return Err(FortranError::new(
                Phase::Parse,
                start_span,
                "unterminated INTERFACE block (missing END INTERFACE)",
            ));
        };
        if is_end_keyword(&next.tokens, "interface", "endinterface") {
            end_span = next.span;
            stream.advance();
            break;
        }
        // `MODULE PROCEDURE [::] p1, p2, ...` or F2003 `PROCEDURE [::] p1, p2, ...`
        if (next.tokens.first().is_some_and(|t| t.is_ident("module"))
            && next.tokens.get(1).is_some_and(|t| t.is_ident("procedure")))
            || next.tokens.first().is_some_and(|t| t.is_ident("procedure"))
        {
            let raw = stream.advance().expect("peeked");
            let mut pc = StmtCursor::new(&raw.tokens, raw.span);
            pc.eat_ident("module");
            pc.pos += 1; // `procedure`
            pc.eat(&TokenKind::DoubleColon);
            loop {
                let (pname, _) = pc.expect_ident()?;
                module_procedures.push(pname);
                if !pc.eat(&TokenKind::Comma) {
                    break;
                }
            }
            pc.expect_eof()?;
            continue;
        }
        if is_subprogram_header(&next.tokens) {
            bodies.push(parse_subprogram(stream)?);
            continue;
        }
        return Err(FortranError::new(
            Phase::Parse,
            next.span,
            "unexpected statement inside INTERFACE block",
        ));
    }

    Ok(InterfaceBlock {
        spec,
        is_abstract,
        module_procedures,
        bodies,
        span: start_span.merge(end_span),
    })
}

/// Try to parse a single specification statement. Returns `Ok(None)` when the
/// statement is executable rather than a specification statement.
pub(crate) fn try_parse_spec_decl(
    stream: &mut StmtStream<'_>,
) -> Result<Option<DeclStmt>, FortranError> {
    let Some(next) = stream.peek() else {
        return Ok(None);
    };
    if is_type_def_header(&next.tokens) {
        return Ok(Some(DeclStmt::TypeDef(parse_derived_type_def(stream)?)));
    }
    if is_interface_header(&next.tokens) {
        return Ok(Some(DeclStmt::Interface(parse_interface_block(stream)?)));
    }
    if let Some(decl) = try_parse_decl_stmt(next)? {
        stream.advance();
        return Ok(Some(decl));
    }
    Ok(None)
}

/// The diagnostic for a statement of a construct the front end does not implement, which is
/// not an assignment: CLASS (F2018 7.3.2.3), ENUM (7.6), SELECT RANK and SELECT TYPE
/// (11.1.10, 11.1.11), and the image control statements of coarrays (11.6, 11.1.6).
pub(crate) fn unsupported_statement(mut tokens: &[Token]) -> Option<&'static str> {
    if tokens.get(1).is_some_and(|t| t.kind == TokenKind::Colon) {
        tokens = &tokens[2..]; // A construct name.
    }
    let kw = tokens.first()?.as_ident()?;
    let next = tokens.get(1);
    let next_is = |w: &str| next.is_some_and(|t| t.is_ident(w));
    Some(match kw {
        "class" if next.is_some_and(|t| t.kind == TokenKind::LParen) => {
            "polymorphic entities (CLASS) are not supported"
        }
        "enum" | "enumerator" => "enumerations (ENUM) are not supported",
        "selectrank" => "SELECT RANK is not supported",
        "select" if next_is("rank") => "SELECT RANK is not supported",
        "selecttype" => "SELECT TYPE is not supported",
        "select" if next_is("type") => "SELECT TYPE is not supported",
        "syncall" | "syncimages" | "syncmemory" | "critical" | "lock" | "unlock" => {
            "coarrays are not supported"
        }
        "sync" if next_is("all") || next_is("images") || next_is("memory") => {
            "coarrays are not supported"
        }
        _ => return None,
    })
}

pub(crate) fn try_parse_decl_stmt(raw: &LogicalStmt) -> Result<Option<DeclStmt>, FortranError> {
    let tokens = &raw.tokens;
    let span = raw.span;
    if tokens.is_empty() {
        return Ok(None);
    }

    // Statements that start with control-flow constructs are executable.
    if is_if_stmt(tokens)
        || is_do_stmt(tokens)
        || is_select_case_stmt(tokens)
        || is_where_stmt(tokens)
        || is_forall_stmt(tokens)
        || stmt::is_block_stmt(tokens)
        || stmt::is_associate_stmt(tokens)
    {
        return Ok(None);
    }

    let has_dc = find_top_level(tokens, &TokenKind::DoubleColon).is_some();
    let has_assign = find_top_level(tokens, &TokenKind::Assign).is_some();
    let has_arrow = find_top_level(tokens, &TokenKind::Arrow).is_some();

    // Without `::`, a top-level `=` or `=>` marks an executable assignment (or statement function).
    if !has_dc && (has_assign || has_arrow) {
        return Ok(None);
    }
    if let Some(msg) = unsupported_statement(tokens) {
        return Err(FortranError::new(Phase::Parse, span, msg));
    }

    // Try a type declaration statement (`INTEGER`, `REAL`, `DOUBLE PRECISION`, `COMPLEX`,
    // `LOGICAL`, `CHARACTER`, `TYPE(name)`).
    {
        let mut tc = StmtCursor::new(tokens, span);
        if let Some(ty) = try_parse_type_spec_prefix(&mut tc) {
            // Guard against `REAL(x)` function call or invalid empty tail:
            // there must be at least one token following the type spec.
            if !tc.is_eof() {
                return Ok(Some(parse_type_decl_rest(&mut tc, ty, span)?));
            }
        }
    }

    let mut c = StmtCursor::new(tokens, span);
    let Some(kw) = c.peek().and_then(Token::as_ident) else {
        return Ok(None);
    };

    match kw {
        "implicit" => Ok(Some(parse_implicit_stmt(&mut c, span)?)),
        "implicitnone" => {
            c.pos += 1;
            c.expect_eof()?;
            Ok(Some(DeclStmt::ImplicitNone { span }))
        }
        "parameter" if c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen) => {
            Ok(Some(parse_parameter_stmt(&mut c, span)?))
        }
        "procedure" if c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen) => {
            Ok(Some(decl::parse_procedure_decl_stmt(&mut c, span)?))
        }
        "dimension" => Ok(Some(parse_dimension_stmt(&mut c, span)?)),
        "common" => Ok(Some(parse_common_stmt(&mut c, span)?)),
        "equivalence" => Ok(Some(parse_equivalence_stmt(&mut c, span)?)),
        "data" => Ok(Some(DeclStmt::Data {
            groups: parse_data_groups(&mut c)?,
            span,
        })),
        "save" => Ok(Some(parse_save_stmt(&mut c, span)?)),
        "external" => {
            c.pos += 1;
            Ok(Some(DeclStmt::External {
                names: parse_ident_list_decl(&mut c)?,
                span,
            }))
        }
        "intrinsic" => {
            c.pos += 1;
            Ok(Some(DeclStmt::Intrinsic {
                names: parse_ident_list_decl(&mut c)?,
                span,
            }))
        }
        "intent" if c.peek_n(1).is_some_and(|t| t.kind == TokenKind::LParen) => {
            c.pos += 2;
            let intent = parse_intent_spec(&mut c)?;
            c.expect(&TokenKind::RParen, "`)`")?;
            let names = parse_ident_list_decl(&mut c)?;
            Ok(Some(DeclStmt::Intent {
                intent,
                names,
                span,
            }))
        }
        "optional" => {
            c.pos += 1;
            Ok(Some(DeclStmt::Optional {
                names: parse_ident_list_decl(&mut c)?,
                span,
            }))
        }
        "allocatable" => {
            c.pos += 1;
            c.eat(&TokenKind::DoubleColon);
            Ok(Some(DeclStmt::Allocatable {
                items: parse_named_dims_list(&mut c, false)?,
                span,
            }))
        }
        "pointer" => {
            c.pos += 1;
            c.eat(&TokenKind::DoubleColon);
            Ok(Some(DeclStmt::Pointer {
                items: parse_named_dims_list(&mut c, false)?,
                span,
            }))
        }
        "target" => {
            c.pos += 1;
            c.eat(&TokenKind::DoubleColon);
            Ok(Some(DeclStmt::Target {
                items: parse_named_dims_list(&mut c, false)?,
                span,
            }))
        }
        "value" => {
            c.pos += 1;
            Ok(Some(DeclStmt::Value {
                names: parse_ident_list_decl(&mut c)?,
                span,
            }))
        }
        "public" => Ok(Some(parse_access_stmt(&mut c, true, span)?)),
        "private" => Ok(Some(parse_access_stmt(&mut c, false, span)?)),
        "namelist" => Ok(Some(parse_namelist_stmt(&mut c, span)?)),
        "import" => {
            c.pos += 1;
            let names = if c.is_eof() {
                Vec::new()
            } else {
                parse_ident_list_decl(&mut c)?
            };
            Ok(Some(DeclStmt::Import { names, span }))
        }
        "format" => {
            if let Some(tok) = tokens.get(1)
                && let TokenKind::FormatSpec(spec) = &tok.kind
                && tokens.len() == 2
            {
                Ok(Some(DeclStmt::Format {
                    label: raw.label,
                    spec: spec.clone(),
                    span,
                }))
            } else {
                Err(FortranError::new(
                    Phase::Parse,
                    span,
                    "malformed FORMAT specification",
                ))
            }
        }
        _ => Ok(None),
    }
}
