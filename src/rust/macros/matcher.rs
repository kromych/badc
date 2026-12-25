//! Matching of macro arguments with the pattern of a rule.
//!
//! The arguments are read one token at a time, without lookahead. At each token there is a set
//! of places in the pattern that the arguments so far lead to. Several of them may go on with
//! the token itself, but a fragment is only parsed if that is the one way to go on.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Binding, Bindings, FragSpec, FragmentParser, MatcherItem, RepKind, collect_vars};
use crate::rust::cursor::{Cursor, Mark};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Edition;
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};

#[derive(Debug, Clone)]
enum Step {
    Token(Token),
    Var(String, FragSpec),
    /// The start of a repetition, before its body.
    Start(usize),
    /// The end of the body of a repetition.
    End(usize),
    Separator(usize, Token),
}

#[derive(Debug, Clone)]
struct Repeat {
    /// The first step of the body, and the one after the repetition.
    body: usize,
    after: usize,
    kind: RepKind,
    vars: Vec<String>,
}

/// The pattern of a rule as a list of steps.
#[derive(Debug, Clone, Default)]
pub struct Pattern {
    steps: Vec<Step>,
    repeats: Vec<Repeat>,
}

/// A step that the arguments so far lead to, and the number of the last event on the way.
#[derive(Clone, Copy)]
struct Way {
    step: usize,
    last: Option<u32>,
}

/// What matters for the values of the metavariables.
#[derive(Clone, Copy)]
enum Event {
    /// The variable of a step stands for the arguments between two places.
    Bind(usize, Mark, Mark),
    /// A repetition that matches nothing.
    Skip(usize),
    /// The start of a repetition, and of another round of it.
    Enter,
    Next,
    Leave(usize),
}

pub(super) enum Outcome {
    Yes(Bindings),
    /// The token that has no way to go on, and its number.
    No(Token, usize),
}

/// The match of a pattern with arguments.
struct Run<'a> {
    pattern: &'a Pattern,
    /// Each event with the one before it on its way.
    events: Vec<(Option<u32>, Event)>,
}

impl Pattern {
    pub(super) fn new(items: &[MatcherItem]) -> Self {
        let mut pattern = Self::default();
        pattern.add(items);
        pattern
    }

    fn add(&mut self, items: &[MatcherItem]) {
        for item in items {
            match item {
                MatcherItem::Token(token) => self.steps.push(Step::Token(token.clone())),
                MatcherItem::Group { open, items, close } => {
                    self.steps.push(Step::Token(open.clone()));
                    self.add(items);
                    self.steps.push(Step::Token(close.clone()));
                }
                MatcherItem::MetaVar { name, frag, .. } => {
                    self.steps.push(Step::Var(name.clone(), *frag));
                }
                MatcherItem::Repeat {
                    items, sep, kind, ..
                } => {
                    let number = self.repeats.len();
                    let mut vars = Vec::new();
                    collect_vars(items, &mut vars);
                    self.steps.push(Step::Start(number));
                    self.repeats.push(Repeat {
                        body: self.steps.len(),
                        after: 0,
                        kind: *kind,
                        vars: vars.into_iter().map(|(name, _)| name.clone()).collect(),
                    });
                    self.add(items);
                    self.steps.push(Step::End(number));
                    if let Some(sep) = sep {
                        self.steps.push(Step::Separator(number, sep.clone()));
                    }
                    self.repeats[number].after = self.steps.len();
                }
            }
        }
    }

    /// Matches all of `args`, the arguments of the macro `name`, which end before `end`.
    pub(super) fn matches(
        &self,
        args: &[Token],
        (name, end): (&str, &Token),
        parse: FragmentParser<'_>,
    ) -> Result<Outcome, RustError> {
        let mut run = Run {
            pattern: self,
            events: Vec::new(),
        };
        let mut args = Cursor::over(args);
        let mut ways = Vec::new();
        run.go_on(
            Way {
                step: 0,
                last: None,
            },
            &args,
            &mut ways,
        );
        loop {
            let token = args.cur().clone();
            let index = args.mark().index();
            if args.is_at_end() {
                let mut ends = ways.iter().filter(|way| way.step == self.steps.len());
                return match (ends.next(), ends.next()) {
                    (None, _) => Ok(Outcome::No(end.clone(), index)),
                    (Some(way), None) => Ok(Outcome::Yes(run.bindings(way.last, &args))),
                    (Some(_), Some(_)) => {
                        let message = "ambiguity: multiple successful parses";
                        Err(RustError::new(Phase::Macro, end.span, message))
                    }
                };
            }
            let (mut next, mut fragments) = (Vec::new(), Vec::new());
            for &way in &ways {
                match self.steps.get(way.step) {
                    Some(Step::Token(t) | Step::Separator(_, t)) if is_same(t, &token) => {
                        next.push(way);
                    }
                    Some(Step::Var(var, frag)) if can_begin(*frag, &args) => {
                        fragments.push((way, var, *frag));
                    }
                    _ => {}
                }
            }
            ways.clear();
            match (&next[..], &fragments[..]) {
                ([], []) => return Ok(Outcome::No(token, index)),
                (next, []) => {
                    args.skip(1);
                    for way in next {
                        let step = match &self.steps[way.step] {
                            Step::Separator(repeat, _) => self.repeats[*repeat].body,
                            _ => way.step + 1,
                        };
                        let way = match &self.steps[way.step] {
                            Step::Separator(..) => run.note(*way, Event::Next),
                            _ => *way,
                        };
                        run.go_on(Way { step, ..way }, &args, &mut ways);
                    }
                }
                ([], [(way, _, frag)]) => {
                    let start = args.mark();
                    take(&mut args, *frag, parse)?;
                    let bind = Event::Bind(way.step, start, args.mark());
                    let way = run.note(*way, bind);
                    let step = way.step + 1;
                    run.go_on(Way { step, ..way }, &args, &mut ways);
                }
                (next, fragments) => {
                    let each = fragments.iter();
                    let each = each.map(|(_, var, frag)| format!("{} ('{var}')", frag.name()));
                    let fragments = each.collect::<Vec<_>>().join(" or ");
                    let others = match next.len() {
                        0 => String::new(),
                        1 => String::from(" or 1 other option"),
                        n => format!(" or {n} other options"),
                    };
                    let message = format!(
                        "local ambiguity when calling macro `{name}`: multiple parsing options: \
                         built-in NTs {fragments}{others}."
                    );
                    return Err(RustError::new(Phase::Macro, token.span, message));
                }
            }
        }
    }
}

impl Run<'_> {
    fn note(&mut self, way: Way, event: Event) -> Way {
        self.events.push((way.last, event));
        let last = Some(self.events.len() as u32 - 1);
        Way { last, ..way }
    }

    /// Adds the steps at which the next token matters that `way` leads to.
    fn go_on(&mut self, way: Way, args: &Cursor<'_>, ways: &mut Vec<Way>) {
        let pattern = self.pattern;
        match pattern.steps.get(way.step) {
            Some(&Step::Start(number)) => {
                let repeat = &pattern.repeats[number];
                let entered = self.note(way, Event::Enter);
                let step = repeat.body;
                self.go_on(Way { step, ..entered }, args, ways);
                if repeat.kind != RepKind::OneOrMore {
                    let skipped = self.note(way, Event::Skip(number));
                    let step = repeat.after;
                    self.go_on(Way { step, ..skipped }, args, ways);
                }
            }
            Some(&Step::End(number)) => {
                let repeat = &pattern.repeats[number];
                let next = pattern.steps.get(way.step + 1);
                if repeat.kind != RepKind::ZeroOrOne && matches!(next, Some(Step::Separator(..))) {
                    let step = way.step + 1;
                    ways.push(Way { step, ..way });
                } else if repeat.kind != RepKind::ZeroOrOne {
                    let again = self.note(way, Event::Next);
                    let step = repeat.body;
                    self.go_on(Way { step, ..again }, args, ways);
                }
                let left = self.note(way, Event::Leave(number));
                let step = repeat.after;
                self.go_on(Way { step, ..left }, args, ways);
            }
            // A visibility can be empty, also before the end.
            Some(Step::Var(_, FragSpec::Vis)) if args.is_at_end() => {
                let bound = self.note(way, Event::Bind(way.step, args.mark(), args.mark()));
                let step = way.step + 1;
                self.go_on(Way { step, ..bound }, args, ways);
            }
            _ => ways.push(way),
        }
    }

    /// What the metavariables stand for after the events up to `last`.
    fn bindings(&self, mut last: Option<u32>, args: &Cursor<'_>) -> Bindings {
        let mut events = Vec::new();
        while let Some(number) = last {
            let (before, event) = self.events[number as usize];
            events.push(event);
            last = before;
        }
        let mut current = Bindings::new();
        // The values around each repetition that has begun, and those of its rounds.
        let mut open: Vec<(Bindings, Vec<Bindings>)> = Vec::new();
        for event in events.into_iter().rev() {
            match event {
                Event::Bind(step, start, end) => {
                    if let Step::Var(name, frag) = &self.pattern.steps[step] {
                        let tokens = args.between(start, end).into_owned();
                        let frag = *frag;
                        current.insert(name.clone(), Binding::Single { tokens, frag });
                    }
                }
                Event::Enter => open.push((core::mem::take(&mut current), Vec::new())),
                Event::Next => {
                    if let Some((_, rounds)) = open.last_mut() {
                        rounds.push(core::mem::take(&mut current));
                    }
                }
                Event::Leave(number) => {
                    if let Some((around, mut rounds)) = open.pop() {
                        rounds.push(core::mem::replace(&mut current, around));
                        for var in &self.pattern.repeats[number].vars {
                            let each = rounds.iter_mut().filter_map(|round| round.remove(var));
                            current.insert(var.clone(), Binding::Seq(each.collect()));
                        }
                    }
                }
                Event::Skip(number) => {
                    for var in &self.pattern.repeats[number].vars {
                        current.insert(var.clone(), Binding::Seq(Vec::new()));
                    }
                }
            }
        }
        current
    }
}

/// Whether a token of a pattern stands for `token`. Those of a fragment match a specifier only.
/// Literals with the same value can differ in their text.
fn is_same(expected: &Token, token: &Token) -> bool {
    let is_border = matches!(expected.kind, TokenKind::FragOpen(_));
    let has_same_text =
        || !token.kind.is_literal() || expected.to_source_string() == token.to_source_string();
    let has_same_kind = expected.kind == token.kind && expected.is_raw == token.is_raw;
    !is_border && has_same_kind && has_same_text()
}

/// Whether the word is reserved in `edition` and no keyword of its own for the lexer.
fn is_reserved(word: &str, edition: Edition) -> bool {
    match word {
        "_" | "abstract" | "become" | "box" | "do" | "final" | "macro" | "override" | "priv"
        | "typeof" | "unsized" | "virtual" | "yield" => true,
        "async" | "await" | "dyn" | "try" => edition >= Edition::E2018,
        "gen" => edition >= Edition::E2024,
        _ => false,
    }
}

fn is_literal(kind: &TokenKind) -> bool {
    kind.is_literal() || matches!(kind, TokenKind::Kw(Kw::True | Kw::False))
}

fn begins_expr(token: &Token) -> bool {
    use TokenKind as K;
    match &token.kind {
        K::Ident(word) if !token.is_raw && is_reserved(word, token.span.edition()) => matches!(
            word.as_str(),
            "async" | "box" | "do" | "gen" | "try" | "yield"
        ),
        K::Ident(_) | K::Lifetime(_) => true,
        K::Kw(kw) => {
            let is_first = matches!(
                kw,
                Kw::Break
                    | Kw::Const
                    | Kw::Continue
                    | Kw::False
                    | Kw::For
                    | Kw::If
                    | Kw::Loop
                    | Kw::Match
                    | Kw::Move
                    | Kw::Return
                    | Kw::Static
                    | Kw::True
                    | Kw::Unsafe
                    | Kw::While
            );
            is_first || kw.is_path_root()
        }
        K::LParen | K::LBrace | K::LBracket | K::Bang | K::Minus | K::Star => true,
        K::Or | K::OrOr | K::And | K::AndAnd | K::DotDot | K::DotDotDot | K::DotDotEq => true,
        K::Lt | K::Shl | K::ColonColon | K::Pound => true,
        kind => kind.is_literal(),
    }
}

pub(super) fn begins_type(token: &Token) -> bool {
    use TokenKind as K;
    match &token.kind {
        K::Ident(word) if !token.is_raw && is_reserved(word, token.span.edition()) => {
            matches!(word.as_str(), "_" | "dyn" | "typeof")
        }
        K::Ident(_) | K::Lifetime(_) => true,
        K::Kw(kw) => {
            let is_first = matches!(kw, Kw::Extern | Kw::Fn | Kw::For | Kw::Impl | Kw::Unsafe);
            is_first || kw.is_path_root()
        }
        K::LParen | K::LBracket | K::Bang | K::Star | K::And | K::AndAnd | K::Question => true,
        K::Lt | K::Shl | K::ColonColon => true,
        _ => false,
    }
}

/// Whether a fragment for `frag` can begin with the current token. If so, it is parsed: no
/// other rule is tried after that.
fn can_begin(frag: FragSpec, args: &Cursor<'_>) -> bool {
    use TokenKind as K;
    let token = args.cur();
    if let K::FragOpen(group) = token.kind {
        return can_begin_with(frag, group, args);
    }
    let kind = &token.kind;
    let is_word = matches!(kind, K::Ident(_) | K::Kw(_));
    let is_blank = matches!(kind, K::Ident(word) if word == "_");
    match frag {
        FragSpec::Expr => begins_expr(token) || is_blank,
        FragSpec::Expr2021 { .. } => begins_expr(token) && *kind != K::Kw(Kw::Const),
        FragSpec::Ty => begins_type(token),
        FragSpec::Ident => is_word && !is_blank && *kind != K::Kw(Kw::DollarCrate),
        FragSpec::Lifetime => matches!(kind, K::Lifetime(_)),
        FragSpec::Literal => is_literal(kind) || *kind == K::Minus,
        FragSpec::Vis => is_word || *kind == K::Comma || begins_type(token),
        FragSpec::Block => *kind == K::LBrace,
        FragSpec::Path | FragSpec::Meta => is_word || *kind == K::ColonColon,
        FragSpec::Pat | FragSpec::PatParam { .. } => {
            let is_first = matches!(
                kind,
                K::LParen
                    | K::LBracket
                    | K::And
                    | K::AndAnd
                    | K::Minus
                    | K::DotDot
                    | K::DotDotDot
                    | K::ColonColon
                    | K::Lt
                    | K::Shl
            );
            is_word || is_first || kind.is_literal() || *kind == K::Or && frag == FragSpec::Pat
        }
        FragSpec::Item | FragSpec::Stmt | FragSpec::Tt => kind.is_close_delim().is_none(),
    }
}

/// The same for a substituted fragment of the kind `group`, at which `args` is.
fn can_begin_with(frag: FragSpec, group: FragGroup, args: &Cursor<'_>) -> bool {
    use FragGroup as G;
    let is_name = !matches!(group, G::Item | G::Block | G::Vis);
    match frag {
        FragSpec::Expr | FragSpec::Expr2021 { .. } => {
            matches!(group, G::Expr | G::Literal | G::Path | G::Block)
        }
        FragSpec::Pat | FragSpec::PatParam { .. } => is_name && group != G::Stmt,
        FragSpec::Ty => matches!(group, G::Ty | G::Path),
        FragSpec::Path | FragSpec::Meta => is_name,
        FragSpec::Literal => group == G::Literal || group == G::Expr && is_literal_at(args),
        FragSpec::Block => matches!(group, G::Block | G::Stmt | G::Expr | G::Literal),
        FragSpec::Item | FragSpec::Stmt | FragSpec::Tt | FragSpec::Vis => true,
        FragSpec::Ident | FragSpec::Lifetime => false,
    }
}

/// Whether the substituted fragment at which `args` is consists of a literal.
fn is_literal_at(args: &Cursor<'_>) -> bool {
    let tokens = args.from(args.mark());
    let mut inner = Cursor::over(&tokens);
    let Some(tokens) = inner.eat_fragment() else {
        return false;
    };
    let mut tokens = tokens.iter().filter(|t| {
        let is_border = matches!(t.kind, TokenKind::FragOpen(_) | TokenKind::FragClose(_));
        !is_border
    });
    let first = tokens.next().map(|t| &t.kind);
    let literal = match first {
        Some(TokenKind::Minus) => tokens.next().map(|t| &t.kind).filter(|k| k.is_number()),
        first => first.filter(|kind| is_literal(kind)),
    };
    literal.is_some() && tokens.next().is_none()
}

/// Moves past a fragment that begins with the current token.
fn take(args: &mut Cursor<'_>, frag: FragSpec, parse: FragmentParser<'_>) -> Result<(), RustError> {
    let token = args.cur().clone();
    let start = args.mark();
    if let TokenKind::FragOpen(group) = token.kind {
        // An expression can go on with an operator, a pattern with `|`, and so on.
        let is_whole = frag == FragSpec::Tt || frag.group() == Some(group) && !group.goes_on();
        if is_whole {
            args.skip_tree();
            return Ok(());
        }
        if frag == FragSpec::Vis {
            return Ok(());
        }
    }
    let unexpected = |what: &str| {
        let found = token.description();
        let message = format!("expected {what}, found {found}");
        RustError::new(Phase::Macro, token.span, message)
    };
    match (frag, &token.kind) {
        (FragSpec::Tt, _) => args.skip_tree(),
        (FragSpec::Ident | FragSpec::Lifetime, _) => args.skip(1),
        (FragSpec::Vis, TokenKind::Kw(Kw::Pub)) => {
            // `pub (T)` before a type is `pub` alone.
            let is_scope = match args.peek(2).kind {
                TokenKind::Kw(Kw::In) => true,
                TokenKind::Kw(Kw::Crate | Kw::SelfLower | Kw::Super) => {
                    args.peek(3).kind == TokenKind::RParen
                }
                _ => false,
            };
            args.skip(1);
            if is_scope && args.cur().kind == TokenKind::LParen {
                args.skip_group();
            }
        }
        (FragSpec::Vis, _) => {}
        (FragSpec::Literal, TokenKind::FragOpen(_)) => args.skip_tree(),
        (FragSpec::Literal, TokenKind::Minus) => {
            args.skip(1);
            let next = args.cur().clone();
            let is_number = next.kind.is_number()
                || next.kind == TokenKind::FragOpen(FragGroup::Literal) && is_literal_at(args);
            if !is_number {
                let message = format!("unexpected token: {}", next.description());
                return Err(RustError::new(Phase::Macro, next.span, message));
            }
            args.skip_tree();
        }
        (FragSpec::Literal, _) => args.skip(1),
        (FragSpec::Block, TokenKind::LBrace) => {
            if args.eat_group(Delim::Brace).is_none() {
                return Err(unexpected("`}`"));
            }
        }
        (FragSpec::Block, _) => return Err(unexpected("`{`")),
        (FragSpec::Path | FragSpec::Meta, TokenKind::FragOpen(group))
            if *group != FragGroup::Ty =>
        {
            if *group != FragGroup::Path {
                return Err(unexpected("identifier"));
            }
            let end = parse(&args.from(start), frag)?;
            args.reset(start.plus(end));
        }
        // A type can be a path.
        (FragSpec::Path | FragSpec::Meta, TokenKind::FragOpen(_)) => {
            let inner = args.eat_fragment().unwrap_or_default();
            let end = parse(inner, FragSpec::Path)?;
            if end.index() != inner.len() {
                return Err(unexpected("identifier"));
            }
        }
        _ => {
            let end = parse(&args.from(start), frag)?;
            args.reset(start.plus(end));
        }
    }
    Ok(())
}
