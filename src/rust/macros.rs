//! Declarative `macro_rules!` definition, pattern matching, and transcription.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::OnceCell;

use super::diag::{Phase, RustError};
use super::lexer;
use super::span::Span;
use super::token::{Delim, FragGroup, Kw, Token, TokenKind};

pub const MAX_MACRO_DEPTH: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragSpec {
    Ident,
    Expr,
    Ty,
    Pat,
    PatParam,
    Stmt,
    Block,
    Item,
    Literal,
    Tt,
    Path,
    Vis,
    Meta,
    Lifetime,
}

impl FragSpec {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "ident" => FragSpec::Ident,
            "expr" | "expr_2021" => FragSpec::Expr,
            "ty" => FragSpec::Ty,
            "pat" => FragSpec::Pat,
            "pat_param" => FragSpec::PatParam,
            "stmt" => FragSpec::Stmt,
            "block" => FragSpec::Block,
            "item" => FragSpec::Item,
            "literal" => FragSpec::Literal,
            "tt" => FragSpec::Tt,
            "path" => FragSpec::Path,
            "vis" => FragSpec::Vis,
            "meta" => FragSpec::Meta,
            "lifetime" => FragSpec::Lifetime,
            _ => return None,
        })
    }

    pub fn group_tag(self) -> Option<FragGroup> {
        match self {
            FragSpec::Expr => Some(FragGroup::Expr),
            FragSpec::Ty => Some(FragGroup::Ty),
            FragSpec::Pat | FragSpec::PatParam => Some(FragGroup::Pat),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepKind {
    ZeroOrMore,
    OneOrMore,
    ZeroOrOne,
}

#[derive(Debug, Clone)]
pub enum MatcherItem {
    Token(TokenKind),
    Group(Delim, Vec<MatcherItem>),
    MetaVar {
        name: String,
        frag: FragSpec,
    },
    Repeat {
        items: Vec<MatcherItem>,
        sep: Option<TokenKind>,
        kind: RepKind,
    },
}

#[derive(Debug, Clone)]
pub enum ConcatArg {
    Ident(String),
    Literal(String),
    MetaVar(String, Span),
}

#[derive(Debug, Clone)]
pub enum MetaVarExpr {
    Ignore(String),
    Index(usize),
    Len(usize),
    Count(String, Option<usize>),
    Concat { args: Vec<ConcatArg>, as_str: bool },
}

#[derive(Debug, Clone)]
pub enum TemplateItem {
    Token(Token),
    /// The flags are `Token::is_joint` of the two delimiters.
    Group(Delim, (bool, bool), Vec<TemplateItem>),
    MetaVar(String, TokenKind, Span),
    MetaVarExpr {
        expr: MetaVarExpr,
        raw: Vec<Token>,
        span: Span,
    },
    Repeat {
        items: Vec<TemplateItem>,
        sep: Option<Token>,
        kind: RepKind,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct MacroRule {
    pub matcher: Vec<MatcherItem>,
    pub template: Vec<TemplateItem>,
}

#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: String,
    pub origin_crate: Option<String>,
    pub local_inner_macros: bool,
    pub is_macro_derive: bool,
    pub def_imports: alloc::rc::Rc<BTreeMap<String, Vec<String>>>,
    pub rules: alloc::rc::Rc<Vec<MacroRule>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
enum Binding {
    Single { tokens: Vec<Token>, frag: FragSpec },
    Seq(Vec<Binding>),
}

type Bindings = BTreeMap<String, Binding>;

/// Parse the body of `macro_rules! name { rule1; rule2; ... }` from the tokens
/// *inside* the outer delimiters.
pub fn parse_macro_rules_body(
    name: String,
    tokens: &[Token],
    span: Span,
) -> Result<MacroDef, RustError> {
    let mut rules = Vec::new();
    let mut is_macro_derive = false;
    let mut i = 0;
    while i < tokens.len() {
        // `#![feature(macro_derive)]` / `#![feature(macro_attr)]`: optional
        // `derive(...)` or `attr(...)` rule header before the matcher delimiters.
        if matches!(&tokens[i].kind, TokenKind::Ident(s) if s == "derive" || s == "attr")
            && i + 1 < tokens.len()
            && let Some(hdr_delim) = tokens[i + 1].kind.is_open_delim()
        {
            if matches!(&tokens[i].kind, TokenKind::Ident(s) if s == "derive") {
                is_macro_derive = true;
            }
            let (_, after_hdr) = slice_balanced(tokens, i + 1, hdr_delim)?;
            i = after_hdr;
            if i >= tokens.len() {
                break;
            }
        }
        let Some(open_delim) = tokens[i].kind.is_open_delim() else {
            return Err(RustError::new(
                Phase::Macro,
                tokens[i].span,
                format!(
                    "expected macro rule matcher delimiter, found `{}`",
                    tokens[i].kind.to_source_string()
                ),
            ));
        };
        let (m_slice, next_i) = slice_balanced(tokens, i, open_delim)?;
        let matcher = parse_matcher(m_slice)?;
        i = next_i;

        if i >= tokens.len() || tokens[i].kind != TokenKind::FatArrow {
            let sp = tokens.get(i).map_or(span, |t| t.span);
            return Err(RustError::new(
                Phase::Macro,
                sp,
                "expected `=>` after macro matcher",
            ));
        }
        i += 1;

        if i >= tokens.len() {
            return Err(RustError::new(
                Phase::Macro,
                span,
                "expected macro transcriber after `=>`",
            ));
        }
        let Some(t_delim) = tokens[i].kind.is_open_delim() else {
            return Err(RustError::new(
                Phase::Macro,
                tokens[i].span,
                "expected delimiter for macro transcriber",
            ));
        };
        let (t_slice, next_i) = slice_balanced(tokens, i, t_delim)?;
        let template = parse_template(t_slice)?;
        i = next_i;

        rules.push(MacroRule { matcher, template });

        if i < tokens.len() {
            if tokens[i].kind == TokenKind::Semi || tokens[i].kind == TokenKind::Comma {
                i += 1;
            } else if t_delim != Delim::Brace {
                return Err(RustError::new(
                    Phase::Macro,
                    tokens[i].span,
                    "expected `;` between macro rules",
                ));
            }
        }
    }
    Ok(MacroDef {
        name,
        origin_crate: None,
        local_inner_macros: false,
        is_macro_derive,
        def_imports: alloc::rc::Rc::new(BTreeMap::new()),
        rules: alloc::rc::Rc::new(rules),
        span,
    })
}

/// The macros of the standard library that are defined by rules.
#[derive(Debug)]
pub struct StdMacros {
    source: Rc<str>,
    table: OnceCell<Result<BTreeMap<String, MacroDef>, RustError>>,
}

impl Default for StdMacros {
    fn default() -> Self {
        Self::new(super::sema::core_prelude::MACROS.into())
    }
}

impl StdMacros {
    pub fn new(source: Rc<str>) -> Self {
        let table = OnceCell::new();
        Self { source, table }
    }

    pub fn get(&self, name: &str) -> Result<Option<MacroDef>, RustError> {
        let table = self.table.get_or_init(|| parse_macro_items(&self.source));
        match table {
            Ok(table) => Ok(table.get(name).cloned()),
            Err(e) => Err(e.clone()),
        }
    }
}

/// Parses a text that consists of `macro_rules! name { rules }`.
fn parse_macro_items(source: &str) -> Result<BTreeMap<String, MacroDef>, RustError> {
    let in_file = |e: RustError| e.with_file("<macros>");
    let tokens = lexer::lex(source).map_err(|mut errors| in_file(errors.remove(0)))?;
    let mut defs = BTreeMap::new();
    let mut at = 0;
    while let [_, _, name, open, ..] = &tokens[at..] {
        // Without the prefix of a raw identifier.
        let name = name.kind.to_source_string();
        let Some(delim) = open.kind.is_open_delim() else {
            let msg = "expected the rules of a macro";
            return Err(in_file(RustError::new(Phase::Macro, open.span, msg)));
        };
        let (rules, next) = slice_balanced(&tokens, at + 3, delim).map_err(in_file)?;
        let mut def = parse_macro_rules_body(name, rules, open.span).map_err(in_file)?;
        def.origin_crate = Some(String::from("core"));
        defs.insert(def.name.clone(), def);
        at = next;
    }
    Ok(defs)
}

/// Parse a single-arm declarative macro `macro name(matcher) { transcriber }`.
pub fn parse_decl_macro_single_arm(
    name: String,
    matcher_tokens: &[Token],
    template_tokens: &[Token],
    span: Span,
) -> Result<MacroDef, RustError> {
    let matcher = parse_matcher(matcher_tokens)?;
    let template = parse_template(template_tokens)?;
    Ok(MacroDef {
        name,
        origin_crate: None,
        local_inner_macros: false,
        is_macro_derive: false,
        def_imports: alloc::rc::Rc::new(BTreeMap::new()),
        rules: alloc::rc::Rc::new(alloc::vec![MacroRule { matcher, template }]),
        span,
    })
}

fn slice_balanced(
    tokens: &[Token],
    open_idx: usize,
    delim: Delim,
) -> Result<(&[Token], usize), RustError> {
    let mut depth = 0usize;
    let mut i = open_idx;
    while i < tokens.len() {
        if tokens[i].kind.is_open_delim() == Some(delim) {
            depth += 1;
        } else if tokens[i].kind.is_close_delim() == Some(delim) {
            depth -= 1;
            if depth == 0 {
                return Ok((&tokens[open_idx + 1..i], i + 1));
            }
        }
        i += 1;
    }
    Err(RustError::new(
        Phase::Macro,
        tokens[open_idx].span,
        "unclosed delimiter in macro definition",
    ))
}

fn parse_matcher(tokens: &[Token]) -> Result<Vec<MatcherItem>, RustError> {
    let mut items = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].kind == TokenKind::Dollar {
            let dspan = tokens[i].span;
            if i + 1 >= tokens.len()
                || !matches!(
                    tokens[i + 1].kind,
                    TokenKind::LParen | TokenKind::Ident(_) | TokenKind::Kw(_)
                )
            {
                items.push(MatcherItem::Token(TokenKind::Dollar));
                i += 1;
                continue;
            }
            i += 1;
            if tokens[i].kind == TokenKind::LParen {
                let (inner, next_i) = slice_balanced(tokens, i, Delim::Paren)?;
                let sub_items = parse_matcher(inner)?;
                i = next_i;
                if i >= tokens.len() {
                    return Err(RustError::new(
                        Phase::Macro,
                        dspan,
                        "expected repetition operator `*`, `+`, or `?` after `$(...)`",
                    ));
                }
                let (sep, kind) = parse_rep_op(tokens, &mut i, dspan)?;
                items.push(MatcherItem::Repeat {
                    items: sub_items,
                    sep,
                    kind,
                });
                continue;
            }
            let name = match &tokens[i].kind {
                TokenKind::Ident(s) => s.clone(),
                TokenKind::Kw(k) => String::from(k.as_str()),
                _ => {
                    return Err(RustError::new(
                        Phase::Macro,
                        tokens[i].span,
                        "expected metavariable name after `$`",
                    ));
                }
            };
            i += 1;
            if i >= tokens.len() || tokens[i].kind != TokenKind::Colon {
                let sp = tokens.get(i).map_or(dspan, |t| t.span);
                return Err(RustError::new(
                    Phase::Macro,
                    sp,
                    format!("expected `:` and fragment specifier after `${name}`"),
                ));
            }
            i += 1;
            let frag_name = match tokens.get(i).map(|t| &t.kind) {
                Some(TokenKind::Ident(s)) => s.as_str(),
                Some(TokenKind::Kw(k)) => k.as_str(),
                _ => {
                    let sp = tokens.get(i).map_or(dspan, |t| t.span);
                    return Err(RustError::new(
                        Phase::Macro,
                        sp,
                        "expected fragment specifier after `:`",
                    ));
                }
            };
            let frag = FragSpec::parse(frag_name).ok_or_else(|| {
                RustError::new(
                    Phase::Macro,
                    tokens[i].span,
                    format!("unknown macro fragment specifier `{frag_name}`"),
                )
            })?;
            i += 1;
            items.push(MatcherItem::MetaVar { name, frag });
            continue;
        }
        if let Some(delim) = tokens[i].kind.is_open_delim() {
            let (inner, next_i) = slice_balanced(tokens, i, delim)?;
            items.push(MatcherItem::Group(delim, parse_matcher(inner)?));
            i = next_i;
            continue;
        }
        items.push(MatcherItem::Token(tokens[i].kind.clone()));
        i += 1;
    }
    Ok(items)
}

fn parse_rep_op(
    tokens: &[Token],
    i: &mut usize,
    span: Span,
) -> Result<(Option<TokenKind>, RepKind), RustError> {
    if let Some(kind) = token_to_rep_kind(&tokens[*i].kind) {
        *i += 1;
        return Ok((None, kind));
    }
    let sep = tokens[*i].kind.clone();
    *i += 1;
    if *i >= tokens.len() {
        return Err(RustError::new(
            Phase::Macro,
            span,
            "expected `*`, `+`, or `?` after repetition separator",
        ));
    }
    let kind = token_to_rep_kind(&tokens[*i].kind).ok_or_else(|| {
        RustError::new(
            Phase::Macro,
            tokens[*i].span,
            format!(
                "expected `*`, `+`, or `?` in macro repetition, found `{}`",
                tokens[*i].kind.to_source_string()
            ),
        )
    })?;
    *i += 1;
    Ok((Some(sep), kind))
}

fn token_to_rep_kind(kind: &TokenKind) -> Option<RepKind> {
    match kind {
        TokenKind::Star => Some(RepKind::ZeroOrMore),
        TokenKind::Plus => Some(RepKind::OneOrMore),
        TokenKind::Question => Some(RepKind::ZeroOrOne),
        _ => None,
    }
}

fn parse_template(tokens: &[Token]) -> Result<Vec<TemplateItem>, RustError> {
    let mut items = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].kind == TokenKind::Dollar {
            let dspan = tokens[i].span;
            if i + 1 < tokens.len() && tokens[i + 1].kind == TokenKind::Dollar {
                // `$$` escapes a literal `$` inside a macro transcriber.
                items.push(TemplateItem::Token(tokens[i + 1].clone()));
                i += 2;
                continue;
            }
            i += 1;
            if i >= tokens.len() {
                items.push(TemplateItem::Token(tokens[i - 1].clone()));
                break;
            }
            if tokens[i].kind == TokenKind::LParen {
                let (inner, next_i) = slice_balanced(tokens, i, Delim::Paren)?;
                let sub = parse_template(inner)?;
                i = next_i;
                if i >= tokens.len() {
                    return Err(RustError::new(
                        Phase::Macro,
                        dspan,
                        "expected repetition operator after `$(...)` in transcriber",
                    ));
                }
                let (sep, kind) = if let Some(k) = token_to_rep_kind(&tokens[i].kind) {
                    i += 1;
                    (None, k)
                } else {
                    let sep_tok = tokens[i].clone();
                    i += 1;
                    if i >= tokens.len() {
                        return Err(RustError::new(
                            Phase::Macro,
                            dspan,
                            "expected `*`, `+`, or `?` after transcriber separator",
                        ));
                    }
                    let k = token_to_rep_kind(&tokens[i].kind).ok_or_else(|| {
                        RustError::new(
                            Phase::Macro,
                            tokens[i].span,
                            "expected `*`, `+`, or `?` in transcriber repetition",
                        )
                    })?;
                    i += 1;
                    (Some(sep_tok), k)
                };
                items.push(TemplateItem::Repeat {
                    items: sub,
                    sep,
                    kind,
                    span: dspan,
                });
                continue;
            }
            if tokens[i].kind == TokenKind::LBrace {
                let (inner, next_i) = slice_balanced(tokens, i, Delim::Brace)?;
                let mspan = dspan.merge(tokens[next_i - 1].span);
                let expr = parse_metavar_expr(inner, mspan)?;
                items.push(TemplateItem::MetaVarExpr {
                    expr,
                    raw: inner.to_vec(),
                    span: mspan,
                });
                i = next_i;
                continue;
            }
            let (name, raw_kind) = match &tokens[i].kind {
                TokenKind::Ident(s) => (s.clone(), tokens[i].kind.clone()),
                TokenKind::Kw(k) => (String::from(k.as_str()), tokens[i].kind.clone()),
                _ => {
                    return Err(RustError::new(
                        Phase::Macro,
                        tokens[i].span,
                        "expected metavariable name after `$` in transcriber",
                    ));
                }
            };
            let mspan = dspan.merge(tokens[i].span);
            i += 1;
            items.push(TemplateItem::MetaVar(name, raw_kind, mspan));
            continue;
        }
        if let Some(delim) = tokens[i].kind.is_open_delim() {
            let (inner, next_i) = slice_balanced(tokens, i, delim)?;
            // rustc does not keep the spacing after a bracket.
            let ends_joint = delim != Delim::Bracket && tokens[next_i - 1].is_joint;
            items.push(TemplateItem::Group(
                delim,
                (tokens[i].is_joint, ends_joint),
                parse_template(inner)?,
            ));
            i = next_i;
            continue;
        }
        items.push(TemplateItem::Token(tokens[i].clone()));
        i += 1;
    }
    Ok(items)
}

fn parse_metavar_name_arg(tokens: &[Token], span: Span) -> Result<(String, usize), RustError> {
    let mut pos = 0;
    if pos < tokens.len() && tokens[pos].kind == TokenKind::Dollar {
        pos += 1;
    }
    if pos >= tokens.len() {
        return Err(RustError::new(
            Phase::Macro,
            span,
            "expected metavariable name in metavariable expression",
        ));
    }
    let name = match &tokens[pos].kind {
        TokenKind::Ident(s) => s.clone(),
        TokenKind::Kw(k) => String::from(k.as_str()),
        _ => {
            return Err(RustError::new(
                Phase::Macro,
                tokens[pos].span,
                "expected identifier in metavariable expression",
            ));
        }
    };
    Ok((name, pos + 1))
}

fn parse_metavar_expr(inner: &[Token], span: Span) -> Result<MetaVarExpr, RustError> {
    if inner.len() < 2 {
        return Err(RustError::new(
            Phase::Macro,
            span,
            "expected metavariable expression inside `${...}`",
        ));
    }
    let op = match &inner[0].kind {
        TokenKind::Ident(s) => s.as_str(),
        TokenKind::Kw(k) => k.as_str(),
        _ => {
            return Err(RustError::new(
                Phase::Macro,
                inner[0].span,
                "expected metavariable expression name after `${`",
            ));
        }
    };
    if inner[1].kind != TokenKind::LParen {
        return Err(RustError::new(
            Phase::Macro,
            inner[1].span,
            format!("expected `(` after `${{{op}`"),
        ));
    }
    let (args_toks, after_paren) = slice_balanced(inner, 1, Delim::Paren)?;
    if after_paren != inner.len() {
        return Err(RustError::new(
            Phase::Macro,
            inner[after_paren].span,
            "unexpected trailing tokens in metavariable expression",
        ));
    }
    match op {
        "ignore" => {
            let (name, mut pos) = parse_metavar_name_arg(args_toks, span)?;
            if pos < args_toks.len() && args_toks[pos].kind == TokenKind::Comma {
                pos += 1;
            }
            if pos != args_toks.len() {
                return Err(RustError::new(
                    Phase::Macro,
                    args_toks[pos].span,
                    "unexpected trailing tokens in `${ignore(...)}`",
                ));
            }
            Ok(MetaVarExpr::Ignore(name))
        }
        "index" | "len" => {
            let depth = if args_toks.is_empty() {
                0usize
            } else {
                let mut pos = 0;
                let d = match &args_toks[pos].kind {
                    TokenKind::IntLit {
                        value,
                        suffix: None,
                        ..
                    } => *value as usize,
                    _ => {
                        return Err(RustError::new(
                            Phase::Macro,
                            args_toks[pos].span,
                            format!("expected unsigned integer depth in `${{{op}(...)}}`"),
                        ));
                    }
                };
                pos += 1;
                if pos < args_toks.len() && args_toks[pos].kind == TokenKind::Comma {
                    pos += 1;
                }
                if pos != args_toks.len() {
                    return Err(RustError::new(
                        Phase::Macro,
                        args_toks[pos].span,
                        format!("unexpected trailing tokens in `${{{op}(...)}}`"),
                    ));
                }
                d
            };
            if op == "index" {
                Ok(MetaVarExpr::Index(depth))
            } else {
                Ok(MetaVarExpr::Len(depth))
            }
        }
        "count" => {
            let (name, mut pos) = parse_metavar_name_arg(args_toks, span)?;
            let mut depth = None;
            if pos < args_toks.len() && args_toks[pos].kind == TokenKind::Comma {
                pos += 1;
                if pos < args_toks.len() {
                    match &args_toks[pos].kind {
                        TokenKind::IntLit {
                            value,
                            suffix: None,
                            ..
                        } => {
                            depth = Some(*value as usize);
                            pos += 1;
                        }
                        _ => {
                            return Err(RustError::new(
                                Phase::Macro,
                                args_toks[pos].span,
                                "expected unsigned integer depth in `${count(...)}`",
                            ));
                        }
                    }
                    if pos < args_toks.len() && args_toks[pos].kind == TokenKind::Comma {
                        pos += 1;
                    }
                }
            }
            if pos != args_toks.len() {
                return Err(RustError::new(
                    Phase::Macro,
                    args_toks[pos].span,
                    "unexpected trailing tokens in `${count(...)}`",
                ));
            }
            Ok(MetaVarExpr::Count(name, depth))
        }
        "concat" | "concat_str" => {
            let mut args = Vec::new();
            let mut pos = 0;
            while pos < args_toks.len() {
                let arg = if args_toks[pos].kind == TokenKind::Dollar {
                    let dspan = args_toks[pos].span;
                    pos += 1;
                    if pos >= args_toks.len() {
                        return Err(RustError::new(
                            Phase::Macro,
                            dspan,
                            "expected metavariable name after `$` in `${concat(...)}`",
                        ));
                    }
                    let name = match &args_toks[pos].kind {
                        TokenKind::Ident(s) => s.clone(),
                        TokenKind::Kw(k) => String::from(k.as_str()),
                        _ => {
                            return Err(RustError::new(
                                Phase::Macro,
                                args_toks[pos].span,
                                "expected metavariable name after `$` in `${concat(...)}`",
                            ));
                        }
                    };
                    let mspan = dspan.merge(args_toks[pos].span);
                    pos += 1;
                    ConcatArg::MetaVar(name, mspan)
                } else {
                    let tok = &args_toks[pos];
                    let a = match &tok.kind {
                        TokenKind::Ident(s) => ConcatArg::Ident(s.clone()),
                        TokenKind::Kw(k) => ConcatArg::Ident(String::from(k.as_str())),
                        TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                            ConcatArg::Literal(s.clone())
                        }
                        TokenKind::CharLit(c) => ConcatArg::Literal(format!("{c}")),
                        TokenKind::IntLit { suffix: None, .. } => {
                            ConcatArg::Literal(tok.to_source_string())
                        }
                        _ => {
                            return Err(RustError::new(
                                Phase::Macro,
                                tok.span,
                                "unsupported argument in `${concat(...)}`",
                            ));
                        }
                    };
                    pos += 1;
                    a
                };
                args.push(arg);
                if pos < args_toks.len() {
                    if args_toks[pos].kind == TokenKind::Comma {
                        pos += 1;
                    } else {
                        return Err(RustError::new(
                            Phase::Macro,
                            args_toks[pos].span,
                            "expected `,` in `${concat(...)}`",
                        ));
                    }
                }
            }
            Ok(MetaVarExpr::Concat {
                args,
                as_str: op == "concat_str",
            })
        }
        _ => Err(RustError::new(
            Phase::Macro,
            inner[0].span,
            format!("unknown metavariable expression `{op}`"),
        )),
    }
}

/// Callback that probes whether `tokens[pos..]` starts with a valid fragment
/// of kind `frag`, returning the index immediately past the fragment if so.
pub type FragmentProber<'a> = &'a dyn Fn(&[Token], usize, FragSpec) -> Option<usize>;

/// Expand a `macro_rules!` invocation over `arg_tokens` (the tokens inside the
/// invocation's delimiters).
pub fn expand_macro(
    def: &MacroDef,
    arg_tokens: &[Token],
    call_span: Span,
    probe: FragmentProber<'_>,
) -> Result<Vec<Token>, RustError> {
    expand_macro_in_crate(def, arg_tokens, call_span, None, probe)
}

/// Expand a `macro_rules!` invocation over `arg_tokens`, resolving `$crate`
/// against `def.origin_crate` when it differs from `caller_crate`.
pub fn expand_macro_in_crate(
    def: &MacroDef,
    arg_tokens: &[Token],
    call_span: Span,
    caller_crate: Option<&str>,
    probe: FragmentProber<'_>,
) -> Result<Vec<Token>, RustError> {
    let effective_origin = def
        .origin_crate
        .as_deref()
        .filter(|&c| caller_crate != Some(c));
    for rule in def.rules.iter() {
        let mut bindings = Bindings::new();
        if let Some(end) = match_seq(&rule.matcher, arg_tokens, 0, &mut bindings, probe)
            && end == arg_tokens.len()
        {
            let hygiene = HygieneRenames::collect(&rule.template, &bindings);
            let mut out = Vec::new();
            transcribe_seq(
                &rule.template,
                &bindings,
                &[],
                &[],
                effective_origin,
                &def.def_imports,
                false,
                false,
                false,
                call_span,
                &hygiene,
                &mut out,
            )?;
            return Ok(out);
        }
    }
    Err(RustError::new(
        Phase::Macro,
        call_span,
        format!("no rules expected the tokens in macro `{}!`", def.name),
    ))
}

fn match_seq(
    pattern: &[MatcherItem],
    tokens: &[Token],
    mut pos: usize,
    bindings: &mut Bindings,
    probe: FragmentProber<'_>,
) -> Option<usize> {
    let mut shr_split_at: Option<usize> = None;
    for (idx, item) in pattern.iter().enumerate() {
        match item {
            MatcherItem::Token(expected) => {
                // Skip closing fragment markers, but keep `FragOpen(FragGroup::Ty)` opaque
                // so a captured `:ty` metavariable only matches `:ty`/`:tt` (Rust macro_rules! spec).
                while pos < tokens.len()
                    && matches!(
                        tokens[pos].kind,
                        TokenKind::FragClose(_)
                            | TokenKind::FragOpen(FragGroup::Expr | FragGroup::Pat)
                    )
                {
                    pos += 1;
                }
                if *expected == TokenKind::Gt && shr_split_at == Some(pos) {
                    shr_split_at = None;
                    pos += 1;
                    continue;
                }
                if pos >= tokens.len() || tokens[pos].kind != *expected {
                    return None;
                }
                pos += 1;
            }
            MatcherItem::Group(delim, sub_pat) => {
                while pos < tokens.len()
                    && matches!(
                        tokens[pos].kind,
                        TokenKind::FragOpen(_) | TokenKind::FragClose(_)
                    )
                {
                    pos += 1;
                }
                if pos >= tokens.len() || tokens[pos].kind.is_open_delim() != Some(*delim) {
                    return None;
                }
                let (inner, next_pos) = slice_balanced(tokens, pos, *delim).ok()?;
                let end = match_seq(sub_pat, inner, 0, bindings, probe)?;
                if end != inner.len() {
                    return None;
                }
                pos = next_pos;
            }
            MatcherItem::MetaVar { name, frag } => {
                // When `:pat` is directly followed by `|` in the matcher, match a single
                // non-or pattern (`pat_param`) so `($a:pat | $b:pat)` and `$($p:pat)|+` split on `|`.
                let eff_frag = if *frag == FragSpec::Pat
                    && matches!(
                        pattern.get(idx + 1),
                        Some(MatcherItem::Token(TokenKind::Or))
                    ) {
                    FragSpec::PatParam
                } else {
                    *frag
                };
                let end = match_fragment(tokens, pos, eff_frag, probe)?;
                let mut captured = tokens[pos..end].to_vec();
                if matches!(eff_frag, FragSpec::Ty | FragSpec::Path)
                    && end < tokens.len()
                    && tokens[end].kind == TokenKind::Shr
                    && matches!(
                        pattern.get(idx + 1),
                        Some(MatcherItem::Token(TokenKind::Gt))
                    )
                    && has_unclosed_angle(&captured)
                {
                    captured.push(Token::new(TokenKind::Gt, tokens[end].span));
                    shr_split_at = Some(end);
                }
                bindings.insert(
                    name.clone(),
                    Binding::Single {
                        tokens: captured,
                        frag: eff_frag,
                    },
                );
                pos = end;
            }
            MatcherItem::Repeat { items, sep, kind } => {
                let rest_pat = &pattern[idx + 1..];
                return match_repeat(
                    items,
                    sep.as_ref(),
                    *kind,
                    rest_pat,
                    tokens,
                    pos,
                    bindings,
                    probe,
                );
            }
        }
    }
    while pos < tokens.len() && matches!(tokens[pos].kind, TokenKind::FragClose(_)) {
        pos += 1;
    }
    Some(pos)
}

#[allow(clippy::too_many_arguments)]
fn match_repeat(
    rep_items: &[MatcherItem],
    sep: Option<&TokenKind>,
    kind: RepKind,
    rest_pat: &[MatcherItem],
    tokens: &[Token],
    start_pos: usize,
    bindings: &mut Bindings,
    probe: FragmentProber<'_>,
) -> Option<usize> {
    let mut vars = Vec::new();
    collect_matcher_vars(rep_items, &mut vars);

    // Collect greedy sequence of iterations, saving lightweight (pos, len) snapshots
    // so we can backtrack if the tail of the pattern needs an earlier stop.
    let mut snapshots: Vec<(usize, usize)> = Vec::new();
    let mut iters: Vec<Bindings> = Vec::new();
    let mut pos = start_pos;

    if matches!(kind, RepKind::ZeroOrMore | RepKind::ZeroOrOne) {
        snapshots.push((pos, 0));
    }

    let max_iters = if kind == RepKind::ZeroOrOne {
        1
    } else {
        usize::MAX
    };

    while iters.len() < max_iters {
        let mut iter_pos = pos;
        if !iters.is_empty()
            && let Some(sep_tok) = sep
        {
            while iter_pos < tokens.len()
                && matches!(
                    tokens[iter_pos].kind,
                    TokenKind::FragOpen(_) | TokenKind::FragClose(_)
                )
            {
                iter_pos += 1;
            }
            if iter_pos >= tokens.len() || tokens[iter_pos].kind != *sep_tok {
                break;
            }
            iter_pos += 1;
        }
        let mut iter_bindings = Bindings::new();
        // If a repetition uses `|` as separator and ends with `:pat`, pass a synthetic trailing
        // `|` hint so `:pat` stops before the separator.
        let eff_rep: Vec<MatcherItem>;
        let rep_slice = if sep == Some(&TokenKind::Or)
            && matches!(
                rep_items.last(),
                Some(MatcherItem::MetaVar {
                    frag: FragSpec::Pat,
                    ..
                })
            ) {
            eff_rep = rep_items
                .iter()
                .enumerate()
                .map(|(i, it)| {
                    if i + 1 == rep_items.len()
                        && let MatcherItem::MetaVar { name, .. } = it
                    {
                        MatcherItem::MetaVar {
                            name: name.clone(),
                            frag: FragSpec::PatParam,
                        }
                    } else {
                        it.clone()
                    }
                })
                .collect();
            &eff_rep[..]
        } else {
            rep_items
        };
        let Some(next_pos) = match_seq(rep_slice, tokens, iter_pos, &mut iter_bindings, probe)
        else {
            break;
        };
        // Guard against zero-width infinite loops in `*`/`+`.
        if next_pos == pos {
            break;
        }
        iters.push(iter_bindings);
        pos = next_pos;
        if kind != RepKind::OneOrMore || !iters.is_empty() {
            snapshots.push((pos, iters.len()));
        }
    }

    // Try from longest match down to shortest (greedy with backtracking).
    for (snap_pos, snap_len) in snapshots.into_iter().rev() {
        let mut trial = bindings.clone();
        for v in &vars {
            let seq: Vec<Binding> = iters[..snap_len]
                .iter()
                .filter_map(|ib| ib.get(v).cloned())
                .collect();
            trial.insert(v.clone(), Binding::Seq(seq));
        }
        if let Some(final_pos) = match_seq(rest_pat, tokens, snap_pos, &mut trial, probe) {
            *bindings = trial;
            return Some(final_pos);
        }
    }
    None
}

fn collect_matcher_vars(items: &[MatcherItem], out: &mut Vec<String>) {
    for it in items {
        match it {
            MatcherItem::MetaVar { name, .. } => {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
            MatcherItem::Group(_, sub) | MatcherItem::Repeat { items: sub, .. } => {
                collect_matcher_vars(sub, out);
            }
            MatcherItem::Token(_) => {}
        }
    }
}

fn match_fragment(
    tokens: &[Token],
    pos: usize,
    frag: FragSpec,
    probe: FragmentProber<'_>,
) -> Option<usize> {
    if pos >= tokens.len() {
        return match frag {
            FragSpec::Vis => Some(pos),
            _ => None,
        };
    }
    // If the input starts with a matching invisible fragment wrapper, consume it whole.
    if let TokenKind::FragOpen(fg) = tokens[pos].kind {
        let end = find_frag_close(tokens, pos)?;
        let matches = matches!(
            (fg, frag),
            (FragGroup::Ty, FragSpec::Ty) | (FragGroup::Pat, FragSpec::Pat | FragSpec::PatParam)
        );
        if matches || frag == FragSpec::Tt {
            return Some(end);
        }
        if fg == FragGroup::Ty {
            if frag == FragSpec::Path {
                let inner = &tokens[pos + 1..end - 1];
                if !inner.is_empty() && probe(inner, 0, FragSpec::Path) == Some(inner.len()) {
                    return Some(end);
                }
            }
            return None;
        }
        if fg == FragGroup::Expr && frag == FragSpec::Literal {
            let inner = &tokens[pos + 1..end - 1];
            if !inner.is_empty()
                && match_fragment(inner, 0, FragSpec::Literal, probe) == Some(inner.len())
            {
                return Some(end);
            }
        }
    }
    match frag {
        FragSpec::Ident => match &tokens[pos].kind {
            TokenKind::Ident(s) if s != "_" => Some(pos + 1),
            TokenKind::Kw(_) => Some(pos + 1),
            _ => None,
        },
        FragSpec::Lifetime => match &tokens[pos].kind {
            TokenKind::Lifetime(_) => Some(pos + 1),
            _ => None,
        },
        FragSpec::Literal => {
            let mut p = pos;
            if tokens[p].kind == TokenKind::Minus {
                p += 1;
                if p >= tokens.len() {
                    return None;
                }
                if matches!(
                    tokens[p].kind,
                    TokenKind::IntLit { .. }
                        | TokenKind::FloatLit { .. }
                        | TokenKind::UnknownSuffixedLit(_)
                        | TokenKind::Kw(Kw::True | Kw::False)
                ) {
                    return Some(p + 1);
                }
                return None;
            }
            match &tokens[p].kind {
                TokenKind::IntLit { .. }
                | TokenKind::FloatLit { .. }
                | TokenKind::UnknownSuffixedLit(_)
                | TokenKind::CharLit(_)
                | TokenKind::ByteLit(_)
                | TokenKind::StrLit(_)
                | TokenKind::RawStrLit(_, _)
                | TokenKind::ByteStrLit(_)
                | TokenKind::CStrLit(_)
                | TokenKind::Kw(Kw::True | Kw::False) => Some(p + 1),
                _ => None,
            }
        }
        FragSpec::Tt => {
            if let Some(delim) = tokens[pos].kind.is_open_delim() {
                let (_, next_pos) = slice_balanced(tokens, pos, delim).ok()?;
                Some(next_pos)
            } else if tokens[pos].kind.is_close_delim().is_some() {
                None
            } else {
                Some(pos + 1)
            }
        }
        FragSpec::Block => {
            if tokens[pos].kind == TokenKind::LBrace {
                let (_, next_pos) = slice_balanced(tokens, pos, Delim::Brace).ok()?;
                Some(next_pos)
            } else {
                None
            }
        }
        FragSpec::Vis => {
            if tokens[pos].kind == TokenKind::Kw(Kw::Pub) {
                if pos + 1 < tokens.len() && tokens[pos + 1].kind == TokenKind::LParen {
                    let (_, next_pos) = slice_balanced(tokens, pos + 1, Delim::Paren).ok()?;
                    Some(next_pos)
                } else {
                    Some(pos + 1)
                }
            } else {
                Some(pos)
            }
        }
        FragSpec::Path
        | FragSpec::Expr
        | FragSpec::Ty
        | FragSpec::Pat
        | FragSpec::PatParam
        | FragSpec::Stmt
        | FragSpec::Item
        | FragSpec::Meta => probe(tokens, pos, frag),
    }
}

fn has_unclosed_angle(tokens: &[Token]) -> bool {
    let mut angle: i32 = 0;
    let mut group: i32 = 0;
    for t in tokens {
        match t.kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => group += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                group = (group - 1).max(0);
            }
            TokenKind::Lt if group == 0 => angle += 1,
            TokenKind::Shl if group == 0 => angle += 2,
            TokenKind::Gt if group == 0 => angle -= 1,
            TokenKind::Shr if group == 0 => angle -= 2,
            _ => {}
        }
    }
    angle > 0
}

fn find_frag_close(tokens: &[Token], open_pos: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().skip(open_pos) {
        match t.kind {
            TokenKind::FragOpen(_) => depth += 1,
            TokenKind::FragClose(_) => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

#[derive(Default)]
struct HygieneRenames {
    exp_id: u64,
    labels: alloc::collections::BTreeSet<String>,
    vars: alloc::collections::BTreeSet<String>,
    mut_vars: alloc::collections::BTreeSet<String>,
}

impl HygieneRenames {
    fn collect(template: &[TemplateItem], bindings: &Bindings) -> Self {
        static NEXT_EXP_ID: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);
        let mut labels = alloc::collections::BTreeSet::new();
        let mut vars = alloc::collections::BTreeSet::new();
        let mut mut_vars = alloc::collections::BTreeSet::new();
        let mut caller_bound = alloc::collections::BTreeSet::new();
        collect_caller_bound_idents(template, bindings, &mut caller_bound);
        collect_hygiene_items(
            template,
            &caller_bound,
            &mut labels,
            &mut vars,
            &mut mut_vars,
        );
        exclude_colon_bound_idents(template, &caller_bound, &mut vars);
        exclude_format_interpolated_idents(template, &mut vars);
        exclude_outer_shadowed_idents(template, &mut vars);
        let exp_id = if labels.is_empty() && vars.is_empty() {
            0
        } else {
            NEXT_EXP_ID.fetch_add(1, core::sync::atomic::Ordering::Relaxed)
        };
        Self {
            exp_id,
            labels,
            vars,
            mut_vars,
        }
    }
}

fn collect_binding_idents(b: &Binding, out: &mut alloc::collections::BTreeSet<String>) {
    match b {
        Binding::Single { tokens, .. } => {
            if tokens.len() == 1
                && let TokenKind::Ident(v) = &tokens[0].kind
                && is_hygienic_var_name(v)
            {
                out.insert(v.clone());
            } else {
                for (i, tok) in tokens.iter().enumerate() {
                    if tok.kind == TokenKind::Kw(Kw::Let) {
                        let mut j = i + 1;
                        if matches!(tokens.get(j).map(|t| &t.kind), Some(TokenKind::Kw(Kw::Mut))) {
                            j += 1;
                        }
                        if let Some(TokenKind::Ident(v)) = tokens.get(j).map(|t| &t.kind)
                            && is_hygienic_var_name(v)
                        {
                            out.insert(v.clone());
                        }
                    }
                }
            }
        }
        Binding::Seq(elems) => {
            for e in elems {
                collect_binding_idents(e, out);
            }
        }
    }
}

fn collect_expr_binding_idents(tokens: &[Token], out: &mut alloc::collections::BTreeSet<String>) {
    for (i, tok) in tokens.iter().enumerate() {
        if let TokenKind::Ident(v) = &tok.kind
            && is_hygienic_var_name(v)
        {
            let prev_blocked = i
                .checked_sub(1)
                .and_then(|p| tokens.get(p))
                .is_some_and(|pt| matches!(pt.kind, TokenKind::Dot | TokenKind::ColonColon));
            let next_blocked = tokens.get(i + 1).is_some_and(|nt| {
                matches!(
                    nt.kind,
                    TokenKind::ColonColon | TokenKind::Bang | TokenKind::Colon
                )
            });
            if !prev_blocked && !next_blocked {
                out.insert(v.clone());
            }
        }
    }
}

fn collect_caller_bound_idents(
    items: &[TemplateItem],
    bindings: &Bindings,
    out: &mut alloc::collections::BTreeSet<String>,
) {
    fn collect_expr_bindings(b: &Binding, out: &mut alloc::collections::BTreeSet<String>) {
        match b {
            Binding::Single { tokens, frag } => {
                if *frag == FragSpec::Expr {
                    collect_expr_binding_idents(tokens, out);
                } else if tokens.len() > 1 {
                    collect_binding_idents(b, out);
                }
            }
            Binding::Seq(elems) => {
                for e in elems {
                    collect_expr_bindings(e, out);
                }
            }
        }
    }
    for b in bindings.values() {
        collect_expr_bindings(b, out);
    }
    fn scan(
        items: &[TemplateItem],
        bindings: &Bindings,
        out: &mut alloc::collections::BTreeSet<String>,
    ) {
        for (i, item) in items.iter().enumerate() {
            match item {
                TemplateItem::Token(t) if matches!(t.kind, TokenKind::Kw(Kw::Let | Kw::For)) => {
                    let mut j = i + 1;
                    if t.kind == TokenKind::Kw(Kw::Let)
                        && matches!(items.get(j), Some(TemplateItem::Token(m)) if m.kind == TokenKind::Kw(Kw::Mut))
                    {
                        j += 1;
                    }
                    if let Some(TemplateItem::MetaVar(name, _, _)) = items.get(j)
                        && let Some(b) = bindings.get(name)
                    {
                        collect_binding_idents(b, out);
                    }
                }
                TemplateItem::MetaVar(name, _, _)
                    if matches!(
                        items.get(i + 1),
                        Some(TemplateItem::Token(nt))
                            if matches!(
                                nt.kind,
                                TokenKind::Eq
                                    | TokenKind::OrEq
                                    | TokenKind::PlusEq
                                    | TokenKind::MinusEq
                                    | TokenKind::AndEq
                            )
                    ) =>
                {
                    if let Some(b) = bindings.get(name) {
                        collect_binding_idents(b, out);
                    }
                }
                TemplateItem::Group(_, _, sub) | TemplateItem::Repeat { items: sub, .. } => {
                    scan(sub, bindings, out);
                }
                _ => {}
            }
        }
    }
    scan(items, bindings, out);
}

fn fn_param_group_index(items: &[TemplateItem], fn_idx: usize) -> Option<usize> {
    let mut j = fn_idx + 1;
    match items.get(j)? {
        TemplateItem::Token(t) if matches!(t.kind, TokenKind::Ident(_)) => j += 1,
        TemplateItem::MetaVar(..) => j += 1,
        _ => return None,
    }
    if matches!(items.get(j), Some(TemplateItem::Token(t)) if t.kind == TokenKind::Lt) {
        let mut depth: i32 = 0;
        while j < items.len() {
            match &items[j] {
                TemplateItem::Token(t) => match t.kind {
                    TokenKind::Lt => depth += 1,
                    TokenKind::Gt => {
                        depth -= 1;
                        if depth <= 0 {
                            j += 1;
                            break;
                        }
                    }
                    TokenKind::Shr => {
                        depth -= 2;
                        if depth <= 0 {
                            j += 1;
                            break;
                        }
                    }
                    TokenKind::Semi => return None,
                    _ => {}
                },
                TemplateItem::Group(Delim::Brace, _, _) => return None,
                _ => {}
            }
            j += 1;
        }
    }
    matches!(items.get(j), Some(TemplateItem::Group(Delim::Paren, _, _))).then_some(j)
}

fn is_hygienic_var_name(s: &str) -> bool {
    if s == "_" || s == "self" || s == "Self" || s.is_empty() {
        return false;
    }
    let first = s.as_bytes()[0];
    first == b'_' || first.is_ascii_lowercase()
}

fn exclude_format_interpolated_idents(
    items: &[TemplateItem],
    vars: &mut alloc::collections::BTreeSet<String>,
) {
    if vars.is_empty() {
        return;
    }
    for item in items {
        match item {
            TemplateItem::Token(tok) => {
                let s = match &tok.kind {
                    TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => s.as_str(),
                    _ => continue,
                };
                let bytes = s.as_bytes();
                let mut i = 0;
                while i < bytes.len() {
                    if bytes[i] == b'{' {
                        if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                            i += 2;
                            continue;
                        }
                        let start = i + 1;
                        let mut end = start;
                        while end < bytes.len()
                            && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                        {
                            end += 1;
                        }
                        if end > start
                            && end < bytes.len()
                            && (bytes[end] == b'}' || bytes[end] == b':')
                        {
                            vars.remove(&s[start..end]);
                        }
                        i = end;
                    } else {
                        i += 1;
                    }
                }
            }
            TemplateItem::Group(_, _, sub) | TemplateItem::Repeat { items: sub, .. } => {
                exclude_format_interpolated_idents(sub, vars);
            }
            TemplateItem::MetaVar(_, _, _) | TemplateItem::MetaVarExpr { .. } => {}
        }
    }
}

/// If a macro uses an outer variable `x` before shadowing it with `let x = ...`
/// (including inside the RHS of `let x = x[0];`), exclude `x` from hygiene
/// renaming so the pre-shadow references still resolve to the outer binding.
fn exclude_outer_shadowed_idents(
    template: &[TemplateItem],
    vars: &mut alloc::collections::BTreeSet<String>,
) {
    if vars.is_empty() {
        return;
    }
    let mut declared = alloc::collections::BTreeSet::new();
    let mut shadowed = alloc::collections::BTreeSet::new();
    fn scan(
        items: &[TemplateItem],
        vars: &alloc::collections::BTreeSet<String>,
        declared: &mut alloc::collections::BTreeSet<String>,
        shadowed: &mut alloc::collections::BTreeSet<String>,
    ) {
        let mut i = 0usize;
        let mut pending_let: Vec<String> = Vec::new();
        while i < items.len() {
            match &items[i] {
                TemplateItem::Token(t) => match &t.kind {
                    TokenKind::Semi => {
                        for v in pending_let.drain(..) {
                            declared.insert(v);
                        }
                    }
                    TokenKind::Kw(Kw::Let) => {
                        let mut j = i + 1;
                        if matches!(items.get(j), Some(TemplateItem::Token(m)) if m.kind == TokenKind::Kw(Kw::Mut))
                        {
                            j += 1;
                        }
                        if let Some(TemplateItem::Token(id)) = items.get(j)
                            && let TokenKind::Ident(v) = &id.kind
                            && vars.contains(v)
                        {
                            pending_let.push(v.clone());
                            i = j + 1;
                            continue;
                        }
                        if let Some(TemplateItem::Group(Delim::Paren, _, tup_items)) = items.get(j)
                        {
                            let mut any = false;
                            let mut k = 0usize;
                            while k < tup_items.len() {
                                if matches!(
                                    tup_items.get(k),
                                    Some(TemplateItem::Token(m)) if m.kind == TokenKind::Kw(Kw::Mut)
                                ) {
                                    k += 1;
                                }
                                if let Some(TemplateItem::Token(id)) = tup_items.get(k)
                                    && let TokenKind::Ident(v) = &id.kind
                                    && vars.contains(v)
                                    && matches!(
                                        tup_items.get(k + 1),
                                        None | Some(TemplateItem::Token(Token {
                                            kind: TokenKind::Comma,
                                            ..
                                        }))
                                    )
                                {
                                    pending_let.push(v.clone());
                                    any = true;
                                    k += 2;
                                } else {
                                    while k < tup_items.len()
                                        && !matches!(
                                            tup_items.get(k),
                                            Some(TemplateItem::Token(Token {
                                                kind: TokenKind::Comma,
                                                ..
                                            }))
                                        )
                                    {
                                        k += 1;
                                    }
                                    k += 1;
                                }
                            }
                            if any {
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    TokenKind::Kw(Kw::For) => {
                        if let Some(TemplateItem::Token(id)) = items.get(i + 1)
                            && let TokenKind::Ident(v) = &id.kind
                            && vars.contains(v)
                            && matches!(items.get(i + 2), Some(TemplateItem::Token(k)) if k.kind == TokenKind::Kw(Kw::In))
                        {
                            // Mark loop var declared only after the iterator expression is scanned;
                            // `in` expression ends at the `{ ... }` body group.
                            let mut j = i + 3;
                            while j < items.len() {
                                if matches!(items[j], TemplateItem::Group(Delim::Brace, _, _)) {
                                    break;
                                }
                                scan(&items[j..j + 1], vars, declared, shadowed);
                                j += 1;
                            }
                            declared.insert(v.clone());
                            if let Some(TemplateItem::Group(Delim::Brace, _, sub)) = items.get(j) {
                                scan(sub, vars, declared, shadowed);
                                i = j + 1;
                                continue;
                            }
                            i = j;
                            continue;
                        }
                    }
                    TokenKind::Kw(Kw::Fn) => {
                        if let Some(pidx) = fn_param_group_index(items, i)
                            && let TemplateItem::Group(Delim::Paren, _, param_items) = &items[pidx]
                        {
                            let mut fn_declared = declared.clone();
                            let mut k = 0usize;
                            let mut at_param = true;
                            while k < param_items.len() {
                                if at_param {
                                    if matches!(
                                        param_items.get(k),
                                        Some(TemplateItem::Token(m))
                                            if matches!(m.kind, TokenKind::Kw(Kw::Mut | Kw::Ref))
                                    ) {
                                        k += 1;
                                        continue;
                                    }
                                    if let Some(TemplateItem::Token(id)) = param_items.get(k)
                                        && let TokenKind::Ident(v) = &id.kind
                                        && vars.contains(v)
                                        && matches!(
                                            param_items.get(k + 1),
                                            Some(TemplateItem::Token(c)) if c.kind == TokenKind::Colon
                                        )
                                    {
                                        fn_declared.insert(v.clone());
                                    }
                                    at_param = false;
                                } else if matches!(
                                    param_items.get(k),
                                    Some(TemplateItem::Token(c)) if c.kind == TokenKind::Comma
                                ) {
                                    at_param = true;
                                }
                                k += 1;
                            }
                            let mut j = pidx + 1;
                            while j < items.len() {
                                if matches!(items[j], TemplateItem::Group(Delim::Brace, _, _)) {
                                    break;
                                }
                                if matches!(
                                    items[j],
                                    TemplateItem::Token(Token {
                                        kind: TokenKind::Semi,
                                        ..
                                    })
                                ) {
                                    break;
                                }
                                j += 1;
                            }
                            if let Some(TemplateItem::Group(Delim::Brace, _, body)) = items.get(j) {
                                scan(body, vars, &mut fn_declared, shadowed);
                                i = j + 1;
                                continue;
                            }
                        }
                    }
                    TokenKind::Kw(Kw::Match) => {
                        // Scan match scrutinee up to the `{ ... }` arm list, then record
                        // match-arm pattern bindings as declared before scanning each arm body.
                        let mut j = i + 1;
                        while j < items.len() {
                            if matches!(items[j], TemplateItem::Group(Delim::Brace, _, _)) {
                                break;
                            }
                            scan(&items[j..j + 1], vars, declared, shadowed);
                            j += 1;
                        }
                        if let Some(TemplateItem::Group(Delim::Brace, _, arm_items)) = items.get(j)
                        {
                            let mut at_arm_start = true;
                            let mut in_pat = true;
                            for (aidx, ait) in arm_items.iter().enumerate() {
                                if in_pat {
                                    if at_arm_start
                                        && let TemplateItem::Token(at) = ait
                                        && let TokenKind::Ident(v) = &at.kind
                                        && vars.contains(v)
                                        && matches!(
                                            arm_items.get(aidx + 1),
                                            Some(TemplateItem::Token(n))
                                                if matches!(
                                                    n.kind,
                                                    TokenKind::FatArrow | TokenKind::Kw(Kw::If)
                                                )
                                        )
                                    {
                                        declared.insert(v.clone());
                                    } else if let TemplateItem::Group(
                                        Delim::Paren | Delim::Brace,
                                        _,
                                        inner,
                                    ) = ait
                                        && matches!(
                                            arm_items.get(aidx + 1),
                                            Some(TemplateItem::Token(n))
                                                if matches!(
                                                    n.kind,
                                                    TokenKind::FatArrow
                                                        | TokenKind::Kw(Kw::If)
                                                        | TokenKind::Or
                                                )
                                        )
                                    {
                                        fn mark_pat_paren_declared(
                                            sub: &[TemplateItem],
                                            vars: &alloc::collections::BTreeSet<String>,
                                            declared: &mut alloc::collections::BTreeSet<String>,
                                        ) {
                                            for (pi, pit) in sub.iter().enumerate() {
                                                match pit {
                                                    TemplateItem::Token(pt) => {
                                                        if let TokenKind::Ident(v) = &pt.kind
                                                            && vars.contains(v)
                                                        {
                                                            let prev_blk = pi
                                                                .checked_sub(1)
                                                                .and_then(|p| sub.get(p))
                                                                .is_some_and(|p| {
                                                                    matches!(
                                                                        p,
                                                                        TemplateItem::Token(t)
                                                                            if matches!(
                                                                                t.kind,
                                                                                TokenKind::ColonColon
                                                                                    | TokenKind::Dot
                                                                            )
                                                                    )
                                                                });
                                                            let next_blk = sub
                                                                .get(pi + 1)
                                                                .is_some_and(|n| {
                                                                    matches!(
                                                                        n,
                                                                        TemplateItem::Token(t)
                                                                            if matches!(
                                                                                t.kind,
                                                                                TokenKind::ColonColon
                                                                                    | TokenKind::Bang
                                                                                    | TokenKind::Colon
                                                                            )
                                                                    ) || matches!(
                                                                        n,
                                                                        TemplateItem::Group(
                                                                            Delim::Paren
                                                                                | Delim::Brace,
                                                                            _,
                                                                            _
                                                                        )
                                                                    )
                                                                });
                                                            if !prev_blk && !next_blk {
                                                                declared.insert(v.clone());
                                                            }
                                                        }
                                                    }
                                                    TemplateItem::Group(Delim::Paren, _, s) => {
                                                        mark_pat_paren_declared(s, vars, declared);
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        }
                                        mark_pat_paren_declared(inner, vars, declared);
                                    }
                                } else {
                                    scan(&arm_items[aidx..aidx + 1], vars, declared, shadowed);
                                }
                                match ait {
                                    TemplateItem::Token(t) if t.kind == TokenKind::FatArrow => {
                                        in_pat = false;
                                        at_arm_start = false;
                                    }
                                    TemplateItem::Token(t)
                                        if matches!(t.kind, TokenKind::Comma | TokenKind::Or) =>
                                    {
                                        if t.kind == TokenKind::Comma {
                                            in_pat = true;
                                        }
                                        at_arm_start = true;
                                    }
                                    TemplateItem::Group(Delim::Brace, _, _) if !in_pat => {
                                        in_pat = true;
                                        at_arm_start = true;
                                    }
                                    _ => {
                                        at_arm_start = false;
                                    }
                                }
                            }
                            i = j + 1;
                            continue;
                        }
                        i = j;
                        continue;
                    }
                    TokenKind::Bang => {
                        if let Some(TemplateItem::Group(_, _, call_args)) = items.get(i + 1) {
                            let mut arrow_vars = alloc::collections::BTreeSet::new();
                            collect_macro_arrow_hyg_vars(call_args, &mut arrow_vars);
                            for v in arrow_vars {
                                if vars.contains(&v) {
                                    declared.insert(v);
                                }
                            }
                        }
                    }
                    TokenKind::Or => {
                        // Closure parameter list `|a, b|`
                        let mut j = i + 1;
                        let mut found_end = None;
                        while j < items.len() {
                            if let TemplateItem::Token(pt) = &items[j] {
                                if pt.kind == TokenKind::Or {
                                    found_end = Some(j);
                                    break;
                                }
                                if matches!(pt.kind, TokenKind::Semi | TokenKind::FatArrow) {
                                    break;
                                }
                            }
                            j += 1;
                        }
                        if let Some(end_pipe) = found_end {
                            for pitem in &items[i + 1..end_pipe] {
                                if let TemplateItem::Token(pt) = pitem
                                    && let TokenKind::Ident(v) = &pt.kind
                                    && vars.contains(v)
                                {
                                    declared.insert(v.clone());
                                }
                            }
                            i = end_pipe + 1;
                            continue;
                        }
                    }
                    TokenKind::Ident(v) if vars.contains(v) && !declared.contains(v) => {
                        let prev_tok = i.checked_sub(1).and_then(|p| match &items[p] {
                            TemplateItem::Token(pt) => Some(&pt.kind),
                            _ => None,
                        });
                        let next_tok = items.get(i + 1).and_then(|n| match n {
                            TemplateItem::Token(nt) => Some(&nt.kind),
                            _ => None,
                        });
                        let not_val_use =
                            matches!(
                                prev_tok,
                                Some(
                                    TokenKind::Dot
                                        | TokenKind::ColonColon
                                        | TokenKind::Kw(
                                            Kw::Fn
                                                | Kw::Struct
                                                | Kw::Enum
                                                | Kw::Type
                                                | Kw::Trait
                                                | Kw::Mod
                                                | Kw::Const
                                                | Kw::Static
                                        )
                                )
                            ) || matches!(next_tok, Some(TokenKind::Colon | TokenKind::ColonColon));
                        if !not_val_use {
                            shadowed.insert(v.clone());
                        }
                    }
                    _ => {}
                },
                TemplateItem::Group(_, _, sub) | TemplateItem::Repeat { items: sub, .. } => {
                    scan(sub, vars, declared, shadowed);
                }
                TemplateItem::MetaVar(..) | TemplateItem::MetaVarExpr { .. } => {}
            }
            i += 1;
        }
        for v in pending_let {
            declared.insert(v);
        }
    }
    scan(template, vars, &mut declared, &mut shadowed);
    for v in shadowed {
        vars.remove(&v);
    }
}

fn collect_hygiene_items(
    items: &[TemplateItem],
    caller_bound: &alloc::collections::BTreeSet<String>,
    labels: &mut alloc::collections::BTreeSet<String>,
    vars: &mut alloc::collections::BTreeSet<String>,
    mut_vars: &mut alloc::collections::BTreeSet<String>,
) {
    let mut i = 0;
    while i < items.len() {
        match &items[i] {
            TemplateItem::Token(t) => match &t.kind {
                // Label definition: `'lbl: loop|while|for|{`
                TokenKind::Lifetime(lbl) => {
                    if matches!(items.get(i + 1), Some(TemplateItem::Token(c)) if c.kind == TokenKind::Colon)
                        && matches!(
                            items.get(i + 2),
                            Some(TemplateItem::Token(k))
                                if matches!(k.kind, TokenKind::Kw(Kw::Loop | Kw::While | Kw::For))
                        )
                        || (matches!(items.get(i + 1), Some(TemplateItem::Token(c)) if c.kind == TokenKind::Colon)
                            && matches!(
                                items.get(i + 2),
                                Some(TemplateItem::Group(Delim::Brace, _, _))
                            ))
                    {
                        labels.insert(lbl.clone());
                    }
                }
                // Skip nested `macro_rules! name { ... }` definitions when collecting
                // outer hygiene vars; handle recursive TT-muncher calls otherwise.
                TokenKind::Bang => {
                    let is_macro_rules = matches!(
                        i.checked_sub(1).and_then(|p| items.get(p)),
                        Some(TemplateItem::Token(pt))
                            if matches!(&pt.kind, TokenKind::Ident(s) if s == "macro_rules")
                    );
                    if is_macro_rules {
                        if matches!(
                            items.get(i + 2),
                            Some(TemplateItem::Group(
                                Delim::Brace | Delim::Paren | Delim::Bracket,
                                _,
                                _
                            ))
                        ) {
                            i += 3;
                            continue;
                        }
                    } else if let Some(TemplateItem::Group(_, _, call_args)) = items.get(i + 1)
                        && !matches!(
                            i.checked_sub(1).and_then(|p| items.get(p)),
                            Some(TemplateItem::Token(pt))
                                if matches!(&pt.kind, TokenKind::Ident(s) if matches!(s.as_str(), "asm" | "global_asm" | "naked_asm"))
                        )
                    {
                        collect_macro_arrow_hyg_vars(call_args, vars);
                    }
                }
                // Local `let [mut] x`
                TokenKind::Kw(Kw::Let) => {
                    let mut j = i + 1;
                    let mut is_mut = false;
                    if matches!(items.get(j), Some(TemplateItem::Token(m)) if m.kind == TokenKind::Kw(Kw::Mut))
                    {
                        is_mut = true;
                        j += 1;
                    }
                    if let Some(TemplateItem::Token(id)) = items.get(j)
                        && let TokenKind::Ident(v) = &id.kind
                        && is_hygienic_var_name(v)
                        && !matches!(
                            items.get(j + 1),
                            Some(TemplateItem::Token(n)) if n.kind == TokenKind::ColonColon
                        )
                        && !matches!(
                            items.get(j + 1),
                            Some(TemplateItem::Group(Delim::Paren | Delim::Brace, _, _))
                        )
                    {
                        vars.insert(v.clone());
                        if is_mut {
                            mut_vars.insert(v.clone());
                        }
                    } else if let Some(TemplateItem::Group(Delim::Paren, _, tup_items)) =
                        items.get(j)
                    {
                        let mut k = 0usize;
                        while k < tup_items.len() {
                            let mut elem_mut = false;
                            if matches!(
                                tup_items.get(k),
                                Some(TemplateItem::Token(m)) if m.kind == TokenKind::Kw(Kw::Mut)
                            ) {
                                elem_mut = true;
                                k += 1;
                            }
                            if let Some(TemplateItem::Token(id)) = tup_items.get(k)
                                && let TokenKind::Ident(v) = &id.kind
                                && is_hygienic_var_name(v)
                                && matches!(
                                    tup_items.get(k + 1),
                                    None | Some(TemplateItem::Token(Token {
                                        kind: TokenKind::Comma,
                                        ..
                                    }))
                                )
                            {
                                vars.insert(v.clone());
                                if elem_mut {
                                    mut_vars.insert(v.clone());
                                }
                                k += 2;
                            } else {
                                while k < tup_items.len()
                                    && !matches!(
                                        tup_items.get(k),
                                        Some(TemplateItem::Token(Token {
                                            kind: TokenKind::Comma,
                                            ..
                                        }))
                                    )
                                {
                                    k += 1;
                                }
                                k += 1;
                            }
                        }
                    }
                }
                // `for x in`
                TokenKind::Kw(Kw::For) => {
                    if let Some(TemplateItem::Token(id)) = items.get(i + 1)
                        && let TokenKind::Ident(v) = &id.kind
                        && is_hygienic_var_name(v)
                        && matches!(items.get(i + 2), Some(TemplateItem::Token(k)) if k.kind == TokenKind::Kw(Kw::In))
                    {
                        vars.insert(v.clone());
                    }
                }
                // `match expr { pat => ... }`
                TokenKind::Kw(Kw::Match) => {
                    let mut j = i + 1;
                    while j < items.len() {
                        if let TemplateItem::Group(Delim::Brace, _, arm_items) = &items[j] {
                            collect_match_arm_hyg_vars(arm_items, caller_bound, vars);
                            break;
                        }
                        j += 1;
                    }
                }
                // Closure parameter list `|a, mut b: T|` when starting an expression.
                TokenKind::Or => {
                    let prev_starts_expr = match i.checked_sub(1).and_then(|p| items.get(p)) {
                        None => true,
                        Some(TemplateItem::Token(pt)) => matches!(
                            pt.kind,
                            TokenKind::Comma
                                | TokenKind::Semi
                                | TokenKind::Eq
                                | TokenKind::FatArrow
                                | TokenKind::Colon
                                | TokenKind::And
                                | TokenKind::AndAnd
                                | TokenKind::OrOr
                                | TokenKind::Bang
                                | TokenKind::Plus
                                | TokenKind::Minus
                                | TokenKind::Star
                                | TokenKind::Slash
                                | TokenKind::Percent
                                | TokenKind::Lt
                                | TokenKind::Gt
                                | TokenKind::EqEq
                                | TokenKind::Ne
                                | TokenKind::Le
                                | TokenKind::Ge
                                | TokenKind::DotDot
                                | TokenKind::DotDotEq
                                | TokenKind::Kw(Kw::Move | Kw::Return | Kw::Break | Kw::In)
                        ),
                        _ => false,
                    };
                    if prev_starts_expr {
                        let mut j = i + 1;
                        let mut close = None;
                        while j < items.len() {
                            match &items[j] {
                                TemplateItem::Token(nt) if nt.kind == TokenKind::Or => {
                                    close = Some(j);
                                    break;
                                }
                                TemplateItem::Token(nt) if nt.kind == TokenKind::Semi => break,
                                TemplateItem::Group(Delim::Brace, _, _) => break,
                                _ => j += 1,
                            }
                        }
                        if let Some(end_idx) = close {
                            let mut k = i + 1;
                            let mut at_param = true;
                            while k < end_idx {
                                if at_param {
                                    if matches!(
                                        items.get(k),
                                        Some(TemplateItem::Token(m))
                                            if matches!(m.kind, TokenKind::Kw(Kw::Mut | Kw::Ref))
                                    ) {
                                        k += 1;
                                        continue;
                                    }
                                    if let Some(TemplateItem::Token(id)) = items.get(k)
                                        && let TokenKind::Ident(v) = &id.kind
                                        && is_hygienic_var_name(v)
                                        && matches!(
                                            items.get(k + 1),
                                            Some(TemplateItem::Token(n))
                                                if matches!(
                                                    n.kind,
                                                    TokenKind::Comma
                                                        | TokenKind::Or
                                                        | TokenKind::Colon
                                                )
                                        )
                                    {
                                        vars.insert(v.clone());
                                    }
                                    at_param = false;
                                } else if matches!(
                                    items.get(k),
                                    Some(TemplateItem::Token(c)) if c.kind == TokenKind::Comma
                                ) {
                                    at_param = true;
                                }
                                k += 1;
                            }
                            i = end_idx + 1;
                            continue;
                        }
                    }
                }
                // `fn name[<...>](p: T, ...)` parameter colliding with caller-bound ident.
                TokenKind::Kw(Kw::Fn) if !caller_bound.is_empty() => {
                    if let Some(pidx) = fn_param_group_index(items, i)
                        && let TemplateItem::Group(Delim::Paren, _, param_items) = &items[pidx]
                    {
                        let mut k = 0;
                        let mut at_param = true;
                        while k < param_items.len() {
                            if at_param {
                                if matches!(
                                    param_items.get(k),
                                    Some(TemplateItem::Token(m))
                                        if matches!(m.kind, TokenKind::Kw(Kw::Mut | Kw::Ref))
                                ) {
                                    k += 1;
                                    continue;
                                }
                                if let Some(TemplateItem::Token(id)) = param_items.get(k)
                                    && let TokenKind::Ident(v) = &id.kind
                                    && caller_bound.contains(v)
                                    && matches!(
                                        param_items.get(k + 1),
                                        Some(TemplateItem::Token(c)) if c.kind == TokenKind::Colon
                                    )
                                {
                                    vars.insert(v.clone());
                                }
                                at_param = false;
                            } else if matches!(
                                param_items.get(k),
                                Some(TemplateItem::Token(c)) if c.kind == TokenKind::Comma
                            ) {
                                at_param = true;
                            }
                            k += 1;
                        }
                    }
                }
                _ => {}
            },
            TemplateItem::Group(_, _, sub) | TemplateItem::Repeat { items: sub, .. } => {
                collect_hygiene_items(sub, caller_bound, labels, vars, mut_vars);
            }
            TemplateItem::MetaVar(..) | TemplateItem::MetaVarExpr { .. } => {}
        }
        i += 1;
    }
}

fn collect_macro_arrow_hyg_vars(
    call_args: &[TemplateItem],
    vars: &mut alloc::collections::BTreeSet<String>,
) {
    let Some(fa_idx) = call_args
        .iter()
        .position(|it| matches!(it, TemplateItem::Token(t) if t.kind == TokenKind::FatArrow))
    else {
        return;
    };
    fn gather_plain_idents(slice: &[TemplateItem], out: &mut alloc::collections::BTreeSet<String>) {
        for (idx, it) in slice.iter().enumerate() {
            match it {
                TemplateItem::Token(tok) => {
                    if let TokenKind::Ident(v) = &tok.kind
                        && is_hygienic_var_name(v)
                    {
                        let prev = idx.checked_sub(1).and_then(|p| slice.get(p));
                        let next = slice.get(idx + 1);
                        let blocked_prev = matches!(
                            prev,
                            Some(TemplateItem::Token(pt))
                                if matches!(
                                    pt.kind,
                                    TokenKind::Dot | TokenKind::ColonColon | TokenKind::At
                                )
                        );
                        let blocked_next = matches!(
                            next,
                            Some(TemplateItem::Token(nt))
                                if matches!(
                                    nt.kind,
                                    TokenKind::ColonColon | TokenKind::Bang | TokenKind::Colon
                                )
                        );
                        if !blocked_prev && !blocked_next {
                            out.insert(v.clone());
                        }
                    }
                }
                TemplateItem::Group(_, _, sub) | TemplateItem::Repeat { items: sub, .. } => {
                    gather_plain_idents(sub, out);
                }
                TemplateItem::MetaVar(..) | TemplateItem::MetaVarExpr { .. } => {}
            }
        }
    }
    let mut lhs = alloc::collections::BTreeSet::new();
    let mut rhs = alloc::collections::BTreeSet::new();
    gather_plain_idents(&call_args[..fa_idx], &mut lhs);
    gather_plain_idents(&call_args[fa_idx + 1..], &mut rhs);
    for v in lhs.intersection(&rhs) {
        vars.insert(v.clone());
    }
}

fn collect_match_arm_hyg_vars(
    arm_items: &[TemplateItem],
    caller_bound: &alloc::collections::BTreeSet<String>,
    vars: &mut alloc::collections::BTreeSet<String>,
) {
    fn collect_pat_paren_vars(
        sub: &[TemplateItem],
        caller_bound: &alloc::collections::BTreeSet<String>,
        vars: &mut alloc::collections::BTreeSet<String>,
    ) {
        for (i, it) in sub.iter().enumerate() {
            match it {
                TemplateItem::Token(t) => {
                    if let TokenKind::Ident(v) = &t.kind
                        && is_hygienic_var_name(v)
                        && caller_bound.contains(v)
                    {
                        let prev_blocked =
                            i.checked_sub(1).and_then(|p| sub.get(p)).is_some_and(|p| {
                                matches!(
                                    p,
                                    TemplateItem::Token(pt)
                                        if matches!(pt.kind, TokenKind::ColonColon | TokenKind::Dot)
                                )
                            });
                        let next_blocked = sub.get(i + 1).is_some_and(|n| {
                            matches!(
                                n,
                                TemplateItem::Token(nt)
                                    if matches!(
                                        nt.kind,
                                        TokenKind::ColonColon | TokenKind::Bang | TokenKind::Colon
                                    )
                            ) || matches!(n, TemplateItem::Group(Delim::Paren | Delim::Brace, _, _))
                        });
                        if !prev_blocked && !next_blocked {
                            vars.insert(v.clone());
                        }
                    }
                }
                TemplateItem::Group(Delim::Paren, _, inner) => {
                    collect_pat_paren_vars(inner, caller_bound, vars);
                }
                _ => {}
            }
        }
    }
    let mut at_arm_start = true;
    let mut in_pat = true;
    for (idx, it) in arm_items.iter().enumerate() {
        if at_arm_start
            && let TemplateItem::Token(t) = it
            && let TokenKind::Ident(v) = &t.kind
            && is_hygienic_var_name(v)
            && matches!(
                arm_items.get(idx + 1),
                Some(TemplateItem::Token(n)) if matches!(n.kind, TokenKind::FatArrow | TokenKind::Kw(Kw::If))
            )
        {
            vars.insert(v.clone());
        }
        if in_pat
            && let TemplateItem::Group(Delim::Paren | Delim::Brace, _, inner) = it
            && matches!(
                arm_items.get(idx + 1),
                Some(TemplateItem::Token(n))
                    if matches!(n.kind, TokenKind::FatArrow | TokenKind::Kw(Kw::If) | TokenKind::Or)
            )
        {
            collect_pat_paren_vars(inner, caller_bound, vars);
        }
        match it {
            TemplateItem::Token(t) if matches!(t.kind, TokenKind::FatArrow) => {
                in_pat = false;
                at_arm_start = false;
            }
            TemplateItem::Token(t) if matches!(t.kind, TokenKind::Comma | TokenKind::Or) => {
                if t.kind == TokenKind::Comma {
                    in_pat = true;
                }
                at_arm_start = true;
            }
            TemplateItem::Group(Delim::Brace, _, _) => {
                in_pat = true;
                at_arm_start = true;
            }
            _ => {
                at_arm_start = false;
            }
        }
    }
}

fn exclude_colon_bound_idents(
    items: &[TemplateItem],
    caller_bound: &alloc::collections::BTreeSet<String>,
    vars: &mut alloc::collections::BTreeSet<String>,
) {
    if vars.is_empty() {
        return;
    }
    let mut next_fn_param_idx: Option<usize> = None;
    for (ti, item) in items.iter().enumerate() {
        match item {
            TemplateItem::Token(tok) => {
                if tok.kind == TokenKind::Kw(Kw::Fn) {
                    next_fn_param_idx = fn_param_group_index(items, ti);
                }
                if let TokenKind::Ident(v) = &tok.kind
                    && vars.contains(v)
                    && matches!(
                        items.get(ti + 1),
                        Some(TemplateItem::Token(nt)) if nt.kind == TokenKind::Colon
                    )
                    && !matches!(
                        ti.checked_sub(1).and_then(|p| items.get(p)),
                        Some(TemplateItem::Token(pt))
                            if matches!(pt.kind, TokenKind::Kw(Kw::Let | Kw::Mut))
                    )
                {
                    vars.remove(v);
                }
            }
            TemplateItem::Group(delim, _, sub) => {
                if *delim == Delim::Paren && next_fn_param_idx == Some(ti) {
                    continue;
                }
                // Exclude struct-literal shorthand fields such as `UniformFloat { low, scale }`
                // or `AttributeKind::$name { span, .. }`.
                let looks_like_struct_lit = *delim == Delim::Brace
                    && (matches!(
                        ti.checked_sub(1).and_then(|p| items.get(p)),
                        Some(TemplateItem::Token(pt))
                            if matches!(&pt.kind, TokenKind::Ident(s) if s.as_bytes().first().is_some_and(|b| b.is_ascii_uppercase()))
                                || matches!(&pt.kind, TokenKind::Kw(Kw::SelfUpper) | TokenKind::Gt)
                    ) || (ti >= 2
                        && matches!(items.get(ti - 1), Some(TemplateItem::MetaVar(..)))
                        && matches!(
                            items.get(ti - 2),
                            Some(TemplateItem::Token(pt)) if pt.kind == TokenKind::ColonColon
                        )));
                let is_match_pat_brace = matches!(
                    items.get(ti + 1),
                    Some(TemplateItem::Token(nt))
                        if matches!(
                            nt.kind,
                            TokenKind::FatArrow | TokenKind::Kw(Kw::If) | TokenKind::Or
                        )
                );
                if looks_like_struct_lit {
                    for (si, sit) in sub.iter().enumerate() {
                        if let TemplateItem::Token(st) = sit
                            && let TokenKind::Ident(v) = &st.kind
                            && vars.contains(v)
                            && !(is_match_pat_brace && caller_bound.contains(v))
                        {
                            let prev_ok = si == 0
                                || matches!(
                                    sub.get(si - 1),
                                    Some(TemplateItem::Token(pt)) if pt.kind == TokenKind::Comma
                                );
                            let next_ok = si + 1 == sub.len()
                                || matches!(
                                    sub.get(si + 1),
                                    Some(TemplateItem::Token(nt)) if nt.kind == TokenKind::Comma
                                );
                            if prev_ok && next_ok {
                                vars.remove(v);
                            }
                        }
                    }
                }
                exclude_colon_bound_idents(sub, caller_bound, vars);
            }
            TemplateItem::Repeat { items: sub, .. } => {
                exclude_colon_bound_idents(sub, caller_bound, vars);
            }
            TemplateItem::MetaVar(..) | TemplateItem::MetaVarExpr { .. } => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn transcribe_seq(
    template: &[TemplateItem],
    bindings: &Bindings,
    indices: &[usize],
    counts: &[usize],
    origin_crate: Option<&str>,
    def_imports: &BTreeMap<String, Vec<String>>,
    in_nested_macro_rules: bool,
    in_fn_params: bool,
    in_macro_call: bool,
    call_span: Span,
    hygiene: &HygieneRenames,
    out: &mut Vec<Token>,
) -> Result<(), RustError> {
    let mut next_fn_param_idx: Option<usize> = None;
    for (ti, item) in template.iter().enumerate() {
        match item {
            TemplateItem::Token(tok) => {
                if tok.kind == TokenKind::Kw(Kw::Fn) {
                    next_fn_param_idx = fn_param_group_index(template, ti);
                }
                if !def_imports.is_empty()
                    && let TokenKind::Ident(ident_name) = &tok.kind
                    && let Some(imp_path) = def_imports.get(ident_name)
                    && !imp_path.is_empty()
                    && !matches!(imp_path[0].as_str(), "self" | "super")
                {
                    let prev_tok = ti.checked_sub(1).and_then(|p| match &template[p] {
                        TemplateItem::Token(pt) => Some(&pt.kind),
                        _ => None,
                    });
                    let next_item = template.get(ti + 1);
                    let blocked_prev = matches!(
                        prev_tok,
                        Some(
                            TokenKind::Dot
                                | TokenKind::ColonColon
                                | TokenKind::At
                                | TokenKind::Kw(
                                    Kw::Fn
                                        | Kw::Struct
                                        | Kw::Enum
                                        | Kw::Type
                                        | Kw::Trait
                                        | Kw::Mod
                                        | Kw::Const
                                        | Kw::Static
                                        | Kw::Let
                                        | Kw::Mut
                                        | Kw::Ref
                                )
                        )
                    );
                    let is_camel_type = ident_name.len() > 1
                        && ident_name
                            .bytes()
                            .next()
                            .is_some_and(|b| b.is_ascii_uppercase())
                        && ident_name.bytes().any(|b| b.is_ascii_lowercase())
                        && !matches!(
                            next_item,
                            Some(TemplateItem::Token(nt)) if matches!(nt.kind, TokenKind::Colon)
                        );
                    let is_screaming_const = ident_name.len() > 1
                        && ident_name
                            .bytes()
                            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                        && ident_name.bytes().any(|b| b.is_ascii_uppercase())
                        && !matches!(
                            next_item,
                            Some(TemplateItem::Token(nt)) if matches!(nt.kind, TokenKind::Colon)
                        );
                    let is_prim_ty = matches!(
                        ident_name.as_str(),
                        "str"
                            | "bool"
                            | "char"
                            | "i8"
                            | "i16"
                            | "i32"
                            | "i64"
                            | "i128"
                            | "isize"
                            | "u8"
                            | "u16"
                            | "u32"
                            | "u64"
                            | "u128"
                            | "usize"
                            | "f32"
                            | "f64"
                    );
                    let is_path_or_call = if is_prim_ty {
                        matches!(
                            next_item,
                            Some(TemplateItem::Token(nt)) if matches!(nt.kind, TokenKind::ColonColon)
                        )
                    } else {
                        is_camel_type
                            || is_screaming_const
                            || matches!(
                                next_item,
                                Some(TemplateItem::Token(nt))
                                    if matches!(nt.kind, TokenKind::ColonColon | TokenKind::Bang | TokenKind::Lt)
                            )
                            || matches!(
                                next_item,
                                Some(TemplateItem::Group(Delim::Paren | Delim::Brace, _, _))
                            )
                    };
                    if !blocked_prev && is_path_or_call {
                        for (pi, seg) in imp_path.iter().enumerate() {
                            if pi == 0 && seg == "crate" {
                                if let Some(cname) = origin_crate {
                                    out.push(Token::new(TokenKind::ColonColon, call_span));
                                    out.push(Token::new(
                                        TokenKind::Ident(String::from(cname)),
                                        call_span,
                                    ));
                                } else {
                                    out.push(Token::new(TokenKind::Kw(Kw::Crate), call_span));
                                }
                            } else {
                                if pi > 0 {
                                    out.push(Token::new(TokenKind::ColonColon, call_span));
                                }
                                out.push(Token::new(TokenKind::Ident(seg.clone()), call_span));
                            }
                        }
                        continue;
                    }
                }
                let kind = if hygiene.exp_id != 0 {
                    match &tok.kind {
                        TokenKind::Lifetime(lbl) if hygiene.labels.contains(lbl) => {
                            TokenKind::Lifetime(alloc::format!("{lbl}__hyg_{}", hygiene.exp_id))
                        }
                        TokenKind::Ident(v) if hygiene.vars.contains(v) => {
                            let prev_tok = ti.checked_sub(1).and_then(|p| match &template[p] {
                                TemplateItem::Token(pt) => Some(&pt.kind),
                                _ => None,
                            });
                            let next_tok = template.get(ti + 1).and_then(|n| match n {
                                TemplateItem::Token(nt) => Some(&nt.kind),
                                _ => None,
                            });
                            // `&raw const v`
                            let is_raw_borrow = ti >= 2
                                && matches!(&template[ti - 2], TemplateItem::Token(t)
                                    if matches!(&t.kind, TokenKind::Ident(s) if s == "raw"));
                            let blocked_prev = !is_raw_borrow
                                && matches!(
                                    prev_tok,
                                    Some(
                                        TokenKind::Dot
                                            | TokenKind::ColonColon
                                            | TokenKind::At
                                            | TokenKind::Kw(
                                                Kw::Fn
                                                    | Kw::Struct
                                                    | Kw::Enum
                                                    | Kw::Type
                                                    | Kw::Trait
                                                    | Kw::Mod
                                                    | Kw::Const
                                                    | Kw::Static
                                            )
                                    )
                                );
                            let allow_param_colon = in_fn_params
                                && matches!(
                                    prev_tok,
                                    None | Some(
                                        TokenKind::Comma | TokenKind::Kw(Kw::Mut | Kw::Ref)
                                    )
                                );
                            let blocked_next =
                                matches!(next_tok, Some(TokenKind::ColonColon | TokenKind::Bang))
                                    || (matches!(next_tok, Some(TokenKind::Colon))
                                        && !allow_param_colon
                                        && !matches!(
                                            prev_tok,
                                            Some(TokenKind::Kw(Kw::Let | Kw::Mut))
                                        ))
                                    || (in_macro_call
                                        && matches!(next_tok, Some(TokenKind::Eq))
                                        && matches!(prev_tok, None | Some(TokenKind::Comma))
                                        && !hygiene.mut_vars.contains(v));
                            if !blocked_prev && !blocked_next {
                                TokenKind::Ident(alloc::format!("{v}__hyg_{}", hygiene.exp_id))
                            } else {
                                tok.kind.clone()
                            }
                        }
                        _ => tok.kind.clone(),
                    }
                } else {
                    tok.kind.clone()
                };
                let mut out_tok = Token::new(kind, call_span);
                out_tok.is_raw = tok.is_raw;
                out_tok.spelling = tok.spelling.clone();
                out.push(out_tok);
            }
            TemplateItem::Group(delim, (is_joint, ends_joint), sub) => {
                let is_fn_params = *delim == Delim::Paren && next_fn_param_idx == Some(ti);
                let is_macro_rules_body = ti >= 3
                    && matches!(
                        &template[ti - 3],
                        TemplateItem::Token(t) if matches!(&t.kind, TokenKind::Ident(s) if s == "macro_rules")
                    )
                    && matches!(
                        &template[ti - 2],
                        TemplateItem::Token(t) if t.kind == TokenKind::Bang
                    );
                let is_attr_bracket = *delim == Delim::Bracket
                    && (ti >= 1
                        && matches!(
                            &template[ti - 1],
                            TemplateItem::Token(t) if t.kind == TokenKind::Pound
                        )
                        || (ti >= 2
                            && matches!(
                                &template[ti - 2],
                                TemplateItem::Token(t) if t.kind == TokenKind::Pound
                            )
                            && matches!(
                                &template[ti - 1],
                                TemplateItem::Token(t) if t.kind == TokenKind::Bang
                            )));
                let no_hygiene = HygieneRenames::default();
                let (open, close) = match delim {
                    Delim::Paren => (TokenKind::LParen, TokenKind::RParen),
                    Delim::Bracket => (TokenKind::LBracket, TokenKind::RBracket),
                    Delim::Brace => (TokenKind::LBrace, TokenKind::RBrace),
                };
                let is_struct_pat_brace = *delim == Delim::Brace
                    && hygiene.exp_id != 0
                    && !hygiene.vars.is_empty()
                    && !is_attr_bracket
                    && matches!(
                        ti.checked_sub(1).and_then(|p| template.get(p)),
                        Some(TemplateItem::Token(pt))
                            if matches!(&pt.kind, TokenKind::Ident(s) if s.as_bytes().first().is_some_and(|b| b.is_ascii_uppercase()))
                                || matches!(&pt.kind, TokenKind::Kw(Kw::SelfUpper) | TokenKind::Gt)
                    )
                    && matches!(
                        template.get(ti + 1),
                        Some(TemplateItem::Token(nt))
                            if matches!(
                                nt.kind,
                                TokenKind::FatArrow | TokenKind::Kw(Kw::If) | TokenKind::Or
                            )
                    );
                let expanded_struct_pat_sub: Option<Vec<TemplateItem>> = if is_struct_pat_brace
                    && sub.iter().enumerate().any(|(si, sit)| {
                        matches!(sit, TemplateItem::Token(st) if matches!(&st.kind, TokenKind::Ident(v) if hygiene.vars.contains(v)))
                            && (si == 0
                                || matches!(
                                    sub.get(si - 1),
                                    Some(TemplateItem::Token(pt)) if pt.kind == TokenKind::Comma
                                ))
                            && (si + 1 == sub.len()
                                || matches!(
                                    sub.get(si + 1),
                                    Some(TemplateItem::Token(nt)) if nt.kind == TokenKind::Comma
                                ))
                    }) {
                    let mut rewritten = Vec::with_capacity(sub.len() + 4);
                    for (si, sit) in sub.iter().enumerate() {
                        if let TemplateItem::Token(st) = sit
                            && let TokenKind::Ident(v) = &st.kind
                            && hygiene.vars.contains(v)
                            && (si == 0
                                || matches!(
                                    sub.get(si - 1),
                                    Some(TemplateItem::Token(pt)) if pt.kind == TokenKind::Comma
                                ))
                            && (si + 1 == sub.len()
                                || matches!(
                                    sub.get(si + 1),
                                    Some(TemplateItem::Token(nt)) if nt.kind == TokenKind::Comma
                                ))
                        {
                            rewritten.push(sit.clone());
                            rewritten.push(TemplateItem::Token(Token::new(
                                TokenKind::Colon,
                                st.span,
                            )));
                            rewritten.push(sit.clone());
                        } else {
                            rewritten.push(sit.clone());
                        }
                    }
                    Some(rewritten)
                } else {
                    None
                };
                let is_macro_call_args = !is_macro_rules_body
                    && !is_attr_bracket
                    && ti >= 1
                    && matches!(
                        &template[ti - 1],
                        TemplateItem::Token(t) if t.kind == TokenKind::Bang
                    );
                let delimiter = |kind, is_joint: &bool| Token {
                    is_joint: *is_joint,
                    ..Token::new(kind, call_span)
                };
                out.push(delimiter(open, is_joint));
                transcribe_seq(
                    expanded_struct_pat_sub.as_deref().unwrap_or(sub),
                    bindings,
                    indices,
                    counts,
                    origin_crate,
                    def_imports,
                    in_nested_macro_rules || is_macro_rules_body,
                    is_fn_params,
                    is_macro_call_args,
                    call_span,
                    if is_attr_bracket {
                        &no_hygiene
                    } else {
                        hygiene
                    },
                    out,
                )?;
                out.push(delimiter(close, ends_joint));
            }
            TemplateItem::MetaVar(name, raw_kind, mspan) => {
                if name == "crate" {
                    if let Some(cname) = origin_crate {
                        let standalone_macro_arg = in_macro_call
                            && !matches!(
                                template.get(ti + 1),
                                Some(TemplateItem::Token(nt)) if nt.kind == TokenKind::ColonColon
                            );
                        if !standalone_macro_arg {
                            out.push(Token::new(TokenKind::ColonColon, call_span));
                        }
                        out.push(Token::new(TokenKind::Ident(String::from(cname)), call_span));
                    } else if in_nested_macro_rules {
                        out.push(Token::new(TokenKind::Dollar, call_span));
                        out.push(Token::new(TokenKind::Kw(Kw::Crate), call_span));
                    } else {
                        out.push(Token::new(TokenKind::Kw(Kw::Crate), call_span));
                    }
                    continue;
                }
                let Some(b) = bindings.get(name) else {
                    // Unbound `$ident` passes through literally (required for nested `macro_rules!`).
                    out.push(Token::new(TokenKind::Dollar, call_span));
                    out.push(Token::new(raw_kind.clone(), call_span));
                    continue;
                };
                let (toks, frag) = lookup_binding(b, indices, name, *mspan)?;
                let already_wrapped = if let Some(group) = frag.group_tag()
                    && toks.len() >= 2
                    && matches!(toks.first().map(|t| &t.kind), Some(TokenKind::FragOpen(g)) if *g == group)
                    && matches!(toks.last().map(|t| &t.kind), Some(TokenKind::FragClose(g)) if *g == group)
                {
                    let mut depth = 0usize;
                    let mut spans_whole = true;
                    for (ti, tk) in toks.iter().enumerate() {
                        match tk.kind {
                            TokenKind::FragOpen(_) => depth += 1,
                            TokenKind::FragClose(_) => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 && ti + 1 < toks.len() {
                                    spans_whole = false;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    spans_whole && depth == 0
                } else {
                    false
                };
                if let Some(group) = frag.group_tag()
                    && !toks.is_empty()
                    && (toks.len() > 1 || matches!(group, FragGroup::Ty | FragGroup::Expr))
                    && !already_wrapped
                {
                    out.push(Token::new(TokenKind::FragOpen(group), call_span));
                    out.extend(toks.iter().cloned());
                    out.push(Token::new(TokenKind::FragClose(group), call_span));
                } else {
                    out.extend(toks.iter().cloned());
                    if frag != FragSpec::Tt
                        && let Some(last) = out.last_mut()
                        && !toks.is_empty()
                    {
                        last.is_joint = false;
                    }
                }
            }
            TemplateItem::MetaVarExpr { expr, raw, span } => {
                let emit_raw = |out: &mut Vec<Token>| {
                    out.push(Token::new(TokenKind::Dollar, call_span));
                    out.push(Token::new(TokenKind::LBrace, call_span));
                    for rt in raw {
                        let mut t = Token::new(rt.kind.clone(), call_span);
                        t.is_raw = rt.is_raw;
                        out.push(t);
                    }
                    out.push(Token::new(TokenKind::RBrace, call_span));
                };
                match expr {
                    MetaVarExpr::Ignore(name) => {
                        if !bindings.contains_key(name) {
                            emit_raw(out);
                        }
                    }
                    MetaVarExpr::Index(depth) => {
                        if let Some(pos) = indices.len().checked_sub(1 + *depth) {
                            out.push(Token::new(
                                TokenKind::IntLit {
                                    value: indices[pos] as u128,
                                    suffix: None,
                                },
                                call_span,
                            ));
                        } else if in_nested_macro_rules {
                            emit_raw(out);
                        } else {
                            return Err(RustError::new(
                                Phase::Macro,
                                *span,
                                "metavariable expression `${index(...)}` depth exceeds repetition nesting",
                            ));
                        }
                    }
                    MetaVarExpr::Len(depth) => {
                        if let Some(pos) = counts.len().checked_sub(1 + *depth) {
                            out.push(Token::new(
                                TokenKind::IntLit {
                                    value: counts[pos] as u128,
                                    suffix: None,
                                },
                                call_span,
                            ));
                        } else if in_nested_macro_rules {
                            emit_raw(out);
                        } else {
                            return Err(RustError::new(
                                Phase::Macro,
                                *span,
                                "metavariable expression `${len(...)}` depth exceeds repetition nesting",
                            ));
                        }
                    }
                    MetaVarExpr::Count(name, depth) => {
                        let Some(mut b) = bindings.get(name) else {
                            emit_raw(out);
                            continue;
                        };
                        for &idx in indices {
                            match b {
                                Binding::Seq(elems) => {
                                    if let Some(sub) = elems.get(idx) {
                                        b = sub;
                                    } else {
                                        break;
                                    }
                                }
                                Binding::Single { .. } => break,
                            }
                        }
                        let n = count_binding_at_depth(b, *depth);
                        out.push(Token::new(
                            TokenKind::IntLit {
                                value: n as u128,
                                suffix: None,
                            },
                            call_span,
                        ));
                    }
                    MetaVarExpr::Concat { args, as_str } => {
                        let has_unbound = args.iter().any(
                            |a| matches!(a, ConcatArg::MetaVar(n, _) if !bindings.contains_key(n)),
                        );
                        if has_unbound {
                            emit_raw(out);
                            continue;
                        }
                        let mut buf = String::new();
                        for arg in args {
                            match arg {
                                ConcatArg::Ident(s) | ConcatArg::Literal(s) => buf.push_str(s),
                                ConcatArg::MetaVar(name, mspan) => {
                                    let b = bindings.get(name).unwrap();
                                    let (toks, _) = lookup_binding(b, indices, name, *mspan)?;
                                    let meaningful: Vec<&Token> = toks
                                        .iter()
                                        .filter(|t| {
                                            !matches!(
                                                t.kind,
                                                TokenKind::FragOpen(_) | TokenKind::FragClose(_)
                                            )
                                        })
                                        .collect();
                                    if meaningful.len() != 1 {
                                        return Err(RustError::new(
                                            Phase::Macro,
                                            *mspan,
                                            "metavariable in `${concat(...)}` must expand to a single identifier or literal",
                                        ));
                                    }
                                    let tok = meaningful[0];
                                    match &tok.kind {
                                        TokenKind::Ident(s) => buf.push_str(s),
                                        TokenKind::Kw(k) => buf.push_str(k.as_str()),
                                        TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                                            buf.push_str(s);
                                        }
                                        TokenKind::CharLit(c) => buf.push(*c),
                                        TokenKind::IntLit { suffix: None, .. } => {
                                            buf.push_str(&tok.to_source_string());
                                        }
                                        _ => {
                                            return Err(RustError::new(
                                                Phase::Macro,
                                                *mspan,
                                                "unsupported metavariable token in `${concat(...)}`",
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        if *as_str {
                            out.push(Token::new(TokenKind::StrLit(buf), call_span));
                        } else {
                            out.push(Token::new(TokenKind::Ident(buf), call_span));
                        }
                    }
                }
            }
            TemplateItem::Repeat {
                items,
                sep,
                kind,
                span,
            } => {
                let Some(count) = resolve_repeat_count(items, bindings, indices, *span)? else {
                    // No bound repeating variables at this depth: emit literally for nested `macro_rules!`.
                    out.push(Token::new(TokenKind::Dollar, call_span));
                    out.push(Token::new(TokenKind::LParen, call_span));
                    transcribe_seq(
                        items,
                        bindings,
                        indices,
                        counts,
                        origin_crate,
                        def_imports,
                        in_nested_macro_rules,
                        in_fn_params,
                        in_macro_call,
                        call_span,
                        hygiene,
                        out,
                    )?;
                    out.push(Token::new(TokenKind::RParen, call_span));
                    if let Some(sep_tok) = sep {
                        out.push(Token::new(sep_tok.kind.clone(), call_span));
                    }
                    let op_kind = match kind {
                        RepKind::ZeroOrMore => TokenKind::Star,
                        RepKind::OneOrMore => TokenKind::Plus,
                        RepKind::ZeroOrOne => TokenKind::Question,
                    };
                    out.push(Token::new(op_kind, call_span));
                    continue;
                };
                let mut next_indices = indices.to_vec();
                next_indices.push(0);
                let mut next_counts = counts.to_vec();
                next_counts.push(count);
                for k in 0..count {
                    if k > 0
                        && let Some(sep_tok) = sep
                    {
                        out.push(Token::new(sep_tok.kind.clone(), call_span));
                    }
                    *next_indices.last_mut().unwrap() = k;
                    transcribe_seq(
                        items,
                        bindings,
                        &next_indices,
                        &next_counts,
                        origin_crate,
                        def_imports,
                        in_nested_macro_rules,
                        in_fn_params,
                        in_macro_call,
                        call_span,
                        hygiene,
                        out,
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn lookup_binding<'a>(
    mut b: &'a Binding,
    indices: &[usize],
    name: &str,
    span: Span,
) -> Result<(&'a [Token], FragSpec), RustError> {
    let mut depth = 0;
    loop {
        match b {
            Binding::Single { tokens, frag } => return Ok((tokens.as_slice(), *frag)),
            Binding::Seq(elems) => {
                let idx = *indices.get(depth).ok_or_else(|| {
                    RustError::new(
                        Phase::Macro,
                        span,
                        format!("variable `${name}` is still repeating at this depth"),
                    )
                })?;
                b = elems.get(idx).ok_or_else(|| {
                    RustError::new(
                        Phase::Macro,
                        span,
                        format!("repetition index out of range for `${name}`"),
                    )
                })?;
                depth += 1;
            }
        }
    }
}

fn resolve_repeat_count(
    items: &[TemplateItem],
    bindings: &Bindings,
    indices: &[usize],
    span: Span,
) -> Result<Option<usize>, RustError> {
    let mut vars = Vec::new();
    collect_template_vars(items, &mut vars);
    let mut found: Option<usize> = None;
    for name in vars {
        let Some(mut b) = bindings.get(&name) else {
            continue;
        };
        let mut ok = true;
        for &idx in indices {
            match b {
                Binding::Seq(elems) => {
                    if let Some(sub) = elems.get(idx) {
                        b = sub;
                    } else {
                        ok = false;
                        break;
                    }
                }
                Binding::Single { .. } => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        if let Binding::Seq(elems) = b {
            let n = elems.len();
            if let Some(prev) = found {
                if prev != n {
                    return Err(RustError::new(
                        Phase::Macro,
                        span,
                        format!(
                            "meta-variable `${name}` repeats {n} times, but earlier variable repeats {prev} times"
                        ),
                    ));
                }
            } else {
                found = Some(n);
            }
        }
    }
    Ok(found)
}

fn count_binding_at_depth(b: &Binding, depth: Option<usize>) -> usize {
    match (b, depth) {
        (Binding::Single { .. }, _) => 1,
        (Binding::Seq(elems), None) => elems.iter().map(|e| count_binding_at_depth(e, None)).sum(),
        (Binding::Seq(elems), Some(0)) => elems.len(),
        (Binding::Seq(elems), Some(d)) => elems
            .iter()
            .map(|e| count_binding_at_depth(e, Some(d - 1)))
            .sum(),
    }
}

fn collect_template_vars(items: &[TemplateItem], out: &mut Vec<String>) {
    for it in items {
        match it {
            TemplateItem::MetaVar(name, _, _) => {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
            TemplateItem::MetaVarExpr { expr, .. } => match expr {
                MetaVarExpr::Ignore(name) => {
                    if !out.contains(name) {
                        out.push(name.clone());
                    }
                }
                MetaVarExpr::Concat { args, .. } => {
                    for arg in args {
                        if let ConcatArg::MetaVar(name, _) = arg
                            && !out.contains(name)
                        {
                            out.push(name.clone());
                        }
                    }
                }
                MetaVarExpr::Index(_) | MetaVarExpr::Len(_) | MetaVarExpr::Count(..) => {}
            },
            TemplateItem::Group(_, _, sub) | TemplateItem::Repeat { items: sub, .. } => {
                collect_template_vars(sub, out);
            }
            TemplateItem::Token(_) => {}
        }
    }
}
