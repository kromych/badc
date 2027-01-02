//! Macros that are defined by rules: their definitions, and the choice of the rule for an
//! invocation.

mod check;
pub(super) mod matcher;
mod transcribe;
pub(crate) use transcribe::delimiters;

use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use super::cursor::Mark;
use super::diag::{Phase, RustError};
use super::expansions::ExpansionId;
use super::hygiene::{Context, Contexts, CrateId, Hygiene, MacroId};
use super::lexer;
use super::span::{Edition, Source, Span};
use super::token::{Delim, FragGroup, Kw, Token, TokenKind};
use matcher::{Matcher, Outcome, Pattern};
use transcribe::transcribe;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FragSpec {
    Ident,
    Expr,
    /// An expression other than `_` and `const {}`: `expr_2021`, or `expr` in the editions
    /// before 2024.
    Expr2021 {
        is_written: bool,
    },
    Ty,
    Pat,
    /// A pattern without alternatives: `pat_param`, or `pat` in the editions before 2021.
    PatParam {
        is_written: bool,
    },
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
    /// The specifier `s` in a macro that is written in `edition`.
    pub fn parse(s: &str, edition: Edition) -> Option<Self> {
        Some(match s {
            "ident" => FragSpec::Ident,
            "expr" if edition >= Edition::E2024 => FragSpec::Expr,
            "expr" | "expr_2021" => FragSpec::Expr2021 {
                is_written: s != "expr",
            },
            "ty" => FragSpec::Ty,
            "pat" if edition >= Edition::E2021 => FragSpec::Pat,
            "pat" | "pat_param" => FragSpec::PatParam {
                is_written: s != "pat",
            },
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

    pub fn name(self) -> &'static str {
        match self {
            FragSpec::Ident => "ident",
            FragSpec::Expr | FragSpec::Expr2021 { is_written: false } => "expr",
            FragSpec::Expr2021 { is_written: true } => "expr_2021",
            FragSpec::Ty => "ty",
            FragSpec::Pat | FragSpec::PatParam { is_written: false } => "pat",
            FragSpec::PatParam { is_written: true } => "pat_param",
            FragSpec::Stmt => "stmt",
            FragSpec::Block => "block",
            FragSpec::Item => "item",
            FragSpec::Literal => "literal",
            FragSpec::Tt => "tt",
            FragSpec::Path => "path",
            FragSpec::Vis => "vis",
            FragSpec::Meta => "meta",
            FragSpec::Lifetime => "lifetime",
        }
    }

    /// The kind of the fragment, unless it is just its tokens.
    pub fn group(self) -> Option<FragGroup> {
        Some(match self {
            FragSpec::Expr | FragSpec::Expr2021 { .. } => FragGroup::Expr,
            FragSpec::Literal => FragGroup::Literal,
            FragSpec::Ty => FragGroup::Ty,
            FragSpec::Pat | FragSpec::PatParam { .. } => FragGroup::Pat,
            FragSpec::Path => FragGroup::Path,
            FragSpec::Block => FragGroup::Block,
            FragSpec::Stmt => FragGroup::Stmt,
            FragSpec::Item => FragGroup::Item,
            FragSpec::Vis => FragGroup::Vis,
            FragSpec::Meta => FragGroup::Meta,
            FragSpec::Ident | FragSpec::Lifetime | FragSpec::Tt => return None,
        })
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
    Token(Token),
    Group {
        open: Token,
        items: Vec<MatcherItem>,
        close: Token,
    },
    MetaVar {
        name: String,
        frag: FragSpec,
        span: Span,
    },
    Repeat {
        items: Vec<MatcherItem>,
        sep: Option<Token>,
        kind: RepKind,
        span: Span,
    },
}

/// The names of the metavariables in `items`, with their places.
fn collect_vars<'a>(items: &'a [MatcherItem], vars: &mut Vec<(&'a String, Span)>) {
    for item in items {
        match item {
            MatcherItem::MetaVar { name, span, .. } => vars.push((name, *span)),
            MatcherItem::Group { items, .. } | MatcherItem::Repeat { items, .. } => {
                collect_vars(items, vars);
            }
            MatcherItem::Token(_) => {}
        }
    }
}

/// A metavariable in the body of a rule.
#[derive(Debug, Clone)]
pub struct MetaVar {
    pub name: String,
    /// The number that the patterns of the rule give it. None if they do not have it: it belongs
    /// to a macro that the body defines.
    pub(super) number: Option<usize>,
}

impl MetaVar {
    /// The variable if a pattern of the rule has it.
    fn bound(&self) -> Option<Self> {
        self.number.map(|_| self.clone())
    }
}

/// The names of the metavariables in the patterns of a rule, by their numbers.
struct Vars<'a>(&'a [String]);

impl Vars<'_> {
    fn named(&self, name: impl Into<String>) -> MetaVar {
        let name = name.into();
        let number = self.0.iter().rposition(|var| *var == name);
        MetaVar { name, number }
    }
}

#[derive(Debug, Clone)]
pub enum ConcatArg {
    Ident(String),
    Literal(String),
    MetaVar(MetaVar, Span),
}

#[derive(Debug, Clone)]
pub enum MetaVarExpr {
    Ignore(MetaVar),
    Index(usize),
    Len(usize),
    Count(MetaVar, Option<usize>),
    Concat { args: Vec<ConcatArg>, as_str: bool },
}

#[derive(Debug, Clone)]
pub enum TemplateItem {
    Token(Token),
    /// The flags are `Token::is_joint` of the two delimiters.
    Group(Delim, (bool, bool), Vec<TemplateItem>),
    /// The kind is that of the token with the name.
    MetaVar(MetaVar, TokenKind, Span),
    MetaVarExpr {
        expr: MetaVarExpr,
        raw: Vec<Token>,
        span: Span,
    },
    Repeat {
        items: Vec<TemplateItem>,
        /// The metavariables of the patterns in `items`.
        vars: Vec<MetaVar>,
        sep: Option<Token>,
        kind: RepKind,
        span: Span,
    },
}

/// The invocations that a rule is for.
#[derive(Debug, Clone)]
pub enum RuleKind {
    /// `name!(..)`
    Bang,
    /// `#[derive(name)]`, declared as `derive() (..) => {..}`.
    Derive,
    /// `#[name(..)]`, declared as `attr(..) (..) => {..}`, with the matcher of the arguments.
    Attr(Pattern),
}

/// What an invocation gives to the macro.
#[derive(Clone, Copy)]
pub enum Input<'a> {
    Bang(&'a [Token]),
    /// The item.
    Derive(&'a [Token]),
    /// The arguments and the item.
    Attr(&'a [Token], &'a [Token]),
}

#[derive(Debug, Clone)]
pub struct MacroRule {
    pub kind: RuleKind,
    pub pattern: Pattern,
    pub template: Vec<TemplateItem>,
}

#[derive(Debug, Clone)]
pub struct MacroDef {
    pub id: MacroId,
    pub name: String,
    pub krate: CrateId,
    pub hygiene: Hygiene,
    pub rules: Rc<Vec<MacroRule>>,
    pub span: Span,
    /// The expansion that has the definition.
    pub within: ExpansionId,
    /// Whether it has the attribute `macro_export`.
    pub is_exported: bool,
    /// The unstable features that its expansions can use.
    pub allowed: Rc<[String]>,
}

impl MacroDef {
    /// Makes each `name!` in the bodies `$crate::name!`, as the option `local_inner_macros` of
    /// `#[macro_export]` does.
    pub fn qualify_inner_macros(&mut self) {
        for rule in Rc::make_mut(&mut self.rules) {
            qualify_macros(&mut rule.template);
        }
    }

    /// The expansion of an invocation.
    pub fn expand(&self, input: Input<'_>, site: &Site<'_>) -> Result<Vec<Token>, RustError> {
        // The token that no rule goes past, and the number of tokens before it.
        let mut farthest: Option<(Token, usize)> = None;
        let mut matcher = Matcher::default();
        for rule in self.rules.iter() {
            let (args, item) = match (&rule.kind, input) {
                (RuleKind::Bang, Input::Bang(args)) => (None, args),
                (RuleKind::Derive, Input::Derive(item)) => (None, item),
                (RuleKind::Attr(pattern), Input::Attr(args, item)) => (Some((pattern, args)), item),
                _ => continue,
            };
            let (mut values, mut fits) = (Vec::new(), true);
            for (pattern, tokens) in args.into_iter().chain([(&rule.pattern, item)]) {
                let end = tokens.last().map_or(site.span, |t| t.span.end_of(0));
                match matcher.run(pattern, tokens, (&self.name, end), site.parse)? {
                    Outcome::Yes(more) if values.is_empty() => values = more,
                    Outcome::Yes(more) => values.extend(more),
                    Outcome::No(token, index) => {
                        if farthest.as_ref().is_none_or(|(_, n)| index > *n) {
                            farthest = Some((token, index));
                        }
                        fits = false;
                        break;
                    }
                }
            }
            if fits {
                return transcribe(self, &rule.template, &values, site);
            }
        }
        let Some((token, _)) = farthest else {
            let message = format!("macro `{}` has no rules for this place", self.name);
            return Err(RustError::new(Phase::Macro, site.span, message));
        };
        let message = match &token.kind {
            TokenKind::Eof => String::from("unexpected end of macro invocation"),
            _ => format!("no rules expected {}", token.description()),
        };
        Err(RustError::new(Phase::Macro, token.span, message))
    }
}

/// Parses a fragment of the given kind at the start of the tokens and tells where it ends.
pub type FragmentParser<'a> = &'a dyn Fn(&[Token], FragSpec) -> Result<Mark, RustError>;

/// The surroundings of an invocation.
pub struct Site<'a> {
    /// The place that the tokens of the body get.
    pub span: Span,
    /// The context of the invocation.
    pub context: Context,
    /// The path of the item that a name means at the definition site of a `macro` item.
    pub path_of: &'a dyn Fn(&str) -> Option<Vec<String>>,
    /// Gets each name that the macro puts together.
    pub note_name: &'a dyn Fn(&str),
    pub contexts: &'a RefCell<Contexts>,
    pub parse: FragmentParser<'a>,
}

fn qualify_macros(template: &mut Vec<TemplateItem>) {
    let kind = |item: Option<&TemplateItem>| match item {
        Some(TemplateItem::Token(t)) => Some(t.kind.clone()),
        _ => None,
    };
    let mut i = 0;
    while i < template.len() {
        if let TemplateItem::Group(_, _, items) | TemplateItem::Repeat { items, .. } =
            &mut template[i]
        {
            qualify_macros(items);
        }
        let is_call = matches!(kind(template.get(i)), Some(TokenKind::Ident(_)))
            && kind(template.get(i + 1)) == Some(TokenKind::Bang)
            && matches!(template.get(i + 2), Some(TemplateItem::Group(..)));
        let is_first = i == 0 || kind(template.get(i - 1)) != Some(TokenKind::ColonColon);
        if is_call
            && is_first
            && let TemplateItem::Token(name) = &template[i]
        {
            let span = name.span;
            let root = [TokenKind::Kw(Kw::DollarCrate), TokenKind::ColonColon];
            let root = root.map(|kind| TemplateItem::Token(Token::new(kind, span)));
            template.splice(i..i, root);
            i += 2;
        }
        i += 1;
    }
}

/// What a metavariable stands for in an invocation.
enum Binding<'a> {
    Single {
        tokens: Cow<'a, [Token]>,
        frag: FragSpec,
    },
    /// Its values in the rounds of a repetition.
    Seq(Vec<Binding<'a>>),
}

/// Parses the rules of a macro at `span`, which `separator` keeps apart.
pub fn parse_macro_rules_body(
    name: String,
    tokens: &[Token],
    (span, separator): (Span, &TokenKind),
    edition: Edition,
) -> Result<MacroDef, RustError> {
    let mut rules = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let mut kind = RuleKind::Bang;
        // `#![feature(macro_derive)]` / `#![feature(macro_attr)]`: optional
        // `derive(...)` or `attr(...)` rule header before the matcher delimiters.
        if matches!(&tokens[i].kind, TokenKind::Ident(s) if s == "derive" || s == "attr")
            && i + 1 < tokens.len()
            && let Some(hdr_delim) = tokens[i + 1].kind.is_open_delim()
        {
            let (args, after_hdr) = slice_balanced(tokens, i + 1, hdr_delim)?;
            kind = match &tokens[i].kind {
                TokenKind::Ident(s) if s == "derive" => RuleKind::Derive,
                _ => RuleKind::Attr(parse_pattern(args, edition)?),
            };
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
                    "expected macro rule matcher delimiter, found {}",
                    tokens[i].description()
                ),
            ));
        };
        let (m_slice, next_i) = slice_balanced(tokens, i, open_delim)?;
        let pattern = parse_pattern(m_slice, edition)?;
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
        let template = parse_body(t_slice, &kind, &pattern)?;
        i = next_i;

        rules.push(MacroRule {
            kind,
            pattern,
            template,
        });

        if i < tokens.len() {
            if tokens[i].kind != *separator {
                let wanted = separator.to_source_string();
                let found = tokens[i].description();
                let message = format!("expected `{wanted}`, found {found}");
                return Err(RustError::new(Phase::Macro, tokens[i].span, message));
            }
            i += 1;
        }
    }
    if rules.is_empty() {
        let message = "macros must contain at least one rule";
        return Err(RustError::new(Phase::Macro, span, message));
    }
    Ok(MacroDef {
        id: MacroId::fresh(),
        name,
        krate: CrateId::Own,
        hygiene: Hygiene::Mixed,
        rules: Rc::new(rules),
        span,
        within: ExpansionId::default(),
        is_exported: false,
        allowed: Rc::new([]),
    })
}

/// Parses a text of the standard library that consists of `macro_rules! name { rules }`.
pub fn parse_macro_items(source: &Source) -> Result<BTreeMap<String, Rc<MacroDef>>, RustError> {
    let tokens = lexer::lex(source).map_err(|mut errors| errors.remove(0))?;
    let mut defs = BTreeMap::new();
    let mut at = 0;
    while let [_, _, name, open, ..] = &tokens[at..] {
        // Without the prefix of a raw identifier.
        let name = name.kind.to_source_string();
        let Some(delim) = open.kind.is_open_delim() else {
            let msg = "expected the rules of a macro";
            return Err(RustError::new(Phase::Macro, open.span, msg));
        };
        let (rules, next) = slice_balanced(&tokens, at + 3, delim)?;
        let mut def =
            parse_macro_rules_body(name, rules, (open.span, &TokenKind::Semi), source.edition)?;
        def.krate = CrateId::Other("core".into());
        defs.insert(def.name.clone(), Rc::new(def));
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
    edition: Edition,
) -> Result<MacroDef, RustError> {
    let pattern = parse_pattern(matcher_tokens, edition)?;
    let template = parse_body(template_tokens, &RuleKind::Bang, &pattern)?;
    Ok(MacroDef {
        id: MacroId::fresh(),
        name,
        krate: CrateId::Own,
        hygiene: Hygiene::Mixed,
        rules: Rc::new(alloc::vec![MacroRule {
            kind: RuleKind::Bang,
            pattern,
            template,
        }]),
        span,
        within: ExpansionId::default(),
        is_exported: false,
        allowed: Rc::new([]),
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

fn parse_pattern(tokens: &[Token], edition: Edition) -> Result<Pattern, RustError> {
    let items = parse_matcher(tokens, edition)?;
    check::check(&items)?;
    Ok(Pattern::new(&items))
}

/// The number of tokens that a documentation comment at the start of `tokens` stands for. They
/// all have the place of the comment.
fn doc_comment(tokens: &[Token]) -> usize {
    use TokenKind as K;
    let is_inner = tokens.get(1).is_some_and(|t| t.kind == K::Bang);
    let count = 6 + usize::from(is_inner);
    let Some(comment) = tokens.get(..count) else {
        return 0;
    };
    let kinds: Vec<&TokenKind> = comment.iter().map(|t| &t.kind).collect();
    let is_doc = matches!(&kinds[count - 4..], [K::Ident(name), K::Eq, K::RawStrLit(..), K::RBracket]
        if name == "doc");
    let place = |t: &Token| (t.span.start(), t.span.end());
    let is_one = comment.iter().all(|t| place(t) == place(&comment[0]));
    match is_doc && *kinds[0] == K::Pound && *kinds[count - 5] == K::LBracket && is_one {
        true => count,
        false => 0,
    }
}

fn parse_matcher(tokens: &[Token], edition: Edition) -> Result<Vec<MatcherItem>, RustError> {
    let mut items = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        // No input has to have the comments that document the rules.
        let comment = doc_comment(&tokens[i..]);
        if comment > 0 {
            i += comment;
            continue;
        }
        if tokens[i].kind == TokenKind::Dollar {
            let dspan = tokens[i].span;
            i += 1;
            // At the end of a group, it is a token like others.
            if i >= tokens.len() {
                items.push(MatcherItem::Token(tokens[i - 1].clone()));
                continue;
            }
            if tokens[i].kind == TokenKind::LParen {
                let (inner, next_i) = slice_balanced(tokens, i, Delim::Paren)?;
                let sub_items = parse_matcher(inner, edition)?;
                let span = tokens[i].span.merge(tokens[next_i - 1].span);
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
                    span,
                });
                continue;
            }
            let name = match &tokens[i].kind {
                TokenKind::Ident(s) => s.into(),
                TokenKind::Kw(k) => String::from(k.as_str()),
                kind => {
                    let message = match kind.is_open_delim() {
                        None if *kind != TokenKind::Dollar => {
                            format!("expected identifier, found {}", tokens[i].description())
                        }
                        _ => format!("unexpected token: {}", kind.to_source_string()),
                    };
                    return Err(RustError::new(Phase::Macro, tokens[i].span, message));
                }
            };
            i += 1;
            if i >= tokens.len() || tokens[i].kind != TokenKind::Colon {
                let sp = tokens.get(i).map_or(dspan, |t| t.span);
                return Err(RustError::new(
                    Phase::Macro,
                    sp,
                    "missing fragment specifier",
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
                        "missing fragment specifier",
                    ));
                }
            };
            let frag = FragSpec::parse(frag_name, edition).ok_or_else(|| {
                RustError::new(
                    Phase::Macro,
                    dspan.merge(tokens[i].span),
                    format!("invalid fragment specifier `{frag_name}`"),
                )
            })?;
            i += 1;
            let span = dspan.merge(tokens[i - 1].span);
            items.push(MatcherItem::MetaVar { name, frag, span });
            continue;
        }
        if let Some(delim) = tokens[i].kind.is_open_delim() {
            let (inner, next_i) = slice_balanced(tokens, i, delim)?;
            items.push(MatcherItem::Group {
                open: tokens[i].clone(),
                items: parse_matcher(inner, edition)?,
                close: tokens[next_i - 1].clone(),
            });
            i = next_i;
            continue;
        }
        items.push(MatcherItem::Token(tokens[i].clone()));
        i += 1;
    }
    Ok(items)
}

fn parse_rep_op(
    tokens: &[Token],
    i: &mut usize,
    span: Span,
) -> Result<(Option<Token>, RepKind), RustError> {
    if let Some(kind) = token_to_rep_kind(&tokens[*i].kind) {
        *i += 1;
        return Ok((None, kind));
    }
    let sep = tokens[*i].clone();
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
                "expected `*`, `+`, or `?` in macro repetition, found {}",
                tokens[*i].description()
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

/// Parses the body of a rule for `kind` with the pattern `pattern`.
fn parse_body(
    tokens: &[Token],
    kind: &RuleKind,
    pattern: &Pattern,
) -> Result<Vec<TemplateItem>, RustError> {
    match kind {
        RuleKind::Attr(args) => {
            let vars = [&args.vars[..], &pattern.vars[..]].concat();
            parse_template(tokens, &Vars(&vars))
        }
        RuleKind::Bang | RuleKind::Derive => parse_template(tokens, &Vars(&pattern.vars)),
    }
}

/// Adds the metavariables of the patterns in `items`.
fn bound_vars(items: &[TemplateItem], vars: &mut Vec<MetaVar>) {
    for item in items {
        match item {
            TemplateItem::MetaVar(var, ..) => vars.extend(var.bound()),
            TemplateItem::MetaVarExpr { expr, .. } => match expr {
                MetaVarExpr::Ignore(var) => vars.extend(var.bound()),
                MetaVarExpr::Concat { args, .. } => {
                    vars.extend(args.iter().filter_map(|arg| match arg {
                        ConcatArg::MetaVar(var, _) => var.bound(),
                        _ => None,
                    }));
                }
                _ => {}
            },
            TemplateItem::Group(_, _, items) | TemplateItem::Repeat { items, .. } => {
                bound_vars(items, vars);
            }
            TemplateItem::Token(_) => {}
        }
    }
}

fn parse_template(tokens: &[Token], vars: &Vars<'_>) -> Result<Vec<TemplateItem>, RustError> {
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
                let sub = parse_template(inner, vars)?;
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
                let mut repeated = Vec::new();
                bound_vars(&sub, &mut repeated);
                items.push(TemplateItem::Repeat {
                    items: sub,
                    vars: repeated,
                    sep,
                    kind,
                    span: dspan,
                });
                continue;
            }
            if tokens[i].kind == TokenKind::LBrace {
                let (inner, next_i) = slice_balanced(tokens, i, Delim::Brace)?;
                let mspan = dspan.merge(tokens[next_i - 1].span);
                let expr = parse_metavar_expr(inner, mspan, vars)?;
                items.push(TemplateItem::MetaVarExpr {
                    expr,
                    raw: inner.to_vec(),
                    span: mspan,
                });
                i = next_i;
                continue;
            }
            let (name, raw_kind) = match &tokens[i].kind {
                TokenKind::Ident(s) => (String::from(s), tokens[i].kind.clone()),
                TokenKind::Kw(Kw::Crate) => {
                    let kind = TokenKind::Kw(Kw::DollarCrate);
                    let krate = tokens[i].clone();
                    items.push(TemplateItem::Token(Token { kind, ..krate }));
                    i += 1;
                    continue;
                }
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
            items.push(TemplateItem::MetaVar(vars.named(name), raw_kind, mspan));
            continue;
        }
        if let Some(delim) = tokens[i].kind.is_open_delim() {
            let (inner, next_i) = slice_balanced(tokens, i, delim)?;
            // rustc does not keep the spacing after a bracket.
            let ends_joint = delim != Delim::Bracket && tokens[next_i - 1].is_joint;
            items.push(TemplateItem::Group(
                delim,
                (tokens[i].is_joint, ends_joint),
                parse_template(inner, vars)?,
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
        TokenKind::Ident(s) => s.into(),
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

fn parse_metavar_expr(
    inner: &[Token],
    span: Span,
    vars: &Vars<'_>,
) -> Result<MetaVarExpr, RustError> {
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
            Ok(MetaVarExpr::Ignore(vars.named(name)))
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
                    } => value.get() as usize,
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
                            depth = Some(value.get() as usize);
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
            Ok(MetaVarExpr::Count(vars.named(name), depth))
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
                        TokenKind::Ident(s) => vars.named(s),
                        TokenKind::Kw(k) => vars.named(k.as_str()),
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
                        TokenKind::Ident(s) => ConcatArg::Ident(s.into()),
                        TokenKind::Kw(k) => ConcatArg::Ident(String::from(k.as_str())),
                        TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                            ConcatArg::Literal(s.into())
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
