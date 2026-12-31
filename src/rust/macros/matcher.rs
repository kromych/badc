//! Matching of macro arguments with the pattern of a rule.
//!
//! The arguments are read one token at a time, without lookahead. At each token there is a set
//! of places in the pattern that the arguments so far lead to. Several of them may go on with
//! the token itself, but a fragment is only parsed if that is the one way to go on.

use alloc::borrow::Cow;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use super::{Binding, FragSpec, FragmentParser, MatcherItem, RepKind};
use crate::rust::cursor::{Cursor, Mark};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind, is_reserved};

#[derive(Debug, Clone)]
pub(in crate::rust) enum Step {
    Token(Token),
    /// The metavariable with this number.
    Var(usize, FragSpec),
    /// The start of a repetition, before its body.
    Start(usize),
    /// The end of the body of a repetition.
    End(usize),
    Separator(usize, Token),
}

#[derive(Debug, Clone)]
pub(in crate::rust) struct Repeat {
    /// The first step of the body, and the one after the repetition.
    pub body: usize,
    pub after: usize,
    pub kind: RepKind,
    /// The numbers of the metavariables in the body.
    pub vars: Range<usize>,
}

/// The pattern of a rule as a list of steps.
#[derive(Debug, Clone, Default)]
pub struct Pattern {
    pub(in crate::rust) steps: Vec<Step>,
    pub(in crate::rust) repeats: Vec<Repeat>,
    /// The names of the metavariables, whose numbers are their places here.
    pub(in crate::rust) vars: Vec<String>,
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
    Enter(usize),
    Leave(usize),
}

pub(super) enum Outcome<'a> {
    /// The values of the metavariables by their numbers.
    Yes(Vec<Binding<'a>>),
    /// The token that has no way to go on, and its number.
    No(Token, usize),
}

/// The match of a pattern with arguments. The rules of a macro use one after the other.
#[derive(Default)]
pub(super) struct Matcher {
    /// Each event with the one before it on its way.
    events: Vec<(Option<u32>, Event)>,
    ways: Vec<Way>,
    /// The ways on which the current token itself comes next, and those with a fragment.
    next: Vec<Way>,
    fragments: Vec<(Way, FragSpec)>,
}

/// The value of a metavariable while the events are read, and the repetitions around it that
/// have begun.
struct Slot<'a> {
    value: Binding<'a>,
    open: Vec<Vec<Binding<'a>>>,
}

impl<'a> Slot<'a> {
    fn put(&mut self, value: Binding<'a>) {
        match self.open.last_mut() {
            Some(round) => round.push(value),
            None => self.value = value,
        }
    }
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
                    self.steps.push(Step::Var(self.vars.len(), *frag));
                    self.vars.push(name.clone());
                }
                MatcherItem::Repeat {
                    items, sep, kind, ..
                } => {
                    let number = self.repeats.len();
                    let first = self.vars.len();
                    self.steps.push(Step::Start(number));
                    self.repeats.push(Repeat {
                        body: self.steps.len(),
                        after: 0,
                        kind: *kind,
                        vars: first..first,
                    });
                    self.add(items);
                    self.steps.push(Step::End(number));
                    if let Some(sep) = sep {
                        self.steps.push(Step::Separator(number, sep.clone()));
                    }
                    self.repeats[number].after = self.steps.len();
                    self.repeats[number].vars.end = self.vars.len();
                }
            }
        }
    }
}

impl Matcher {
    /// Matches all of `args`, the arguments of the macro `name`, which end at `end`.
    pub(super) fn run<'a>(
        &mut self,
        pattern: &Pattern,
        args: &'a [Token],
        (name, end): (&str, Span),
        parse: FragmentParser<'_>,
    ) -> Result<Outcome<'a>, RustError> {
        if let (Some(Step::Token(first)), [token, ..]) = (pattern.steps.first(), args)
            && !is_same(first, token)
        {
            return Ok(Outcome::No(token.clone(), 0));
        }
        self.events.clear();
        self.ways.clear();
        let (step, last) = (0, None);
        self.go_on(pattern, Way { step, last });
        let mut cursor = Cursor::over(args);
        loop {
            let index = cursor.mark().index();
            if cursor.is_at_end() {
                let is_end = |way: &&Way| way.step == pattern.steps.len();
                let mut ends = self.ways.iter().filter(is_end);
                return match (ends.next(), ends.next()) {
                    (None, _) => Ok(Outcome::No(Token::new(TokenKind::Eof, end), index)),
                    (Some(way), None) => Ok(Outcome::Yes(self.values(pattern, way.last, args))),
                    (Some(_), Some(_)) => {
                        let message = "ambiguity: multiple successful parses";
                        Err(RustError::new(Phase::Macro, end, message))
                    }
                };
            }
            let token = cursor.cur();
            self.next.clear();
            self.fragments.clear();
            for &way in &self.ways {
                match pattern.steps.get(way.step) {
                    Some(Step::Token(t) | Step::Separator(_, t)) if is_same(t, token) => {
                        self.next.push(way);
                    }
                    Some(Step::Var(_, frag)) if can_begin(*frag, &cursor) => {
                        self.fragments.push((way, *frag));
                    }
                    _ => {}
                }
            }
            self.ways.clear();
            match (self.next.len(), &self.fragments[..]) {
                (0, []) => return Ok(Outcome::No(token.clone(), index)),
                (count, []) => {
                    cursor.skip(1);
                    for i in 0..count {
                        let way = self.next[i];
                        let step = match pattern.steps[way.step] {
                            Step::Separator(repeat, _) => pattern.repeats[repeat].body,
                            _ => way.step + 1,
                        };
                        self.go_on(pattern, Way { step, ..way });
                    }
                }
                (0, &[(way, frag)]) => {
                    let start = cursor.mark();
                    take(&mut cursor, frag, parse)?;
                    let way = self.note(way, Event::Bind(way.step, start, cursor.mark()));
                    let step = way.step + 1;
                    self.go_on(pattern, Way { step, ..way });
                }
                (others, fragments) => {
                    let each = fragments
                        .iter()
                        .map(|(way, frag)| match pattern.steps[way.step] {
                            Step::Var(var, _) => {
                                format!("{} ('{}')", frag.name(), pattern.vars[var])
                            }
                            _ => String::from(frag.name()),
                        });
                    let fragments = each.collect::<Vec<_>>().join(" or ");
                    let others = match others {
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

    fn note(&mut self, way: Way, event: Event) -> Way {
        self.events.push((way.last, event));
        let last = Some(self.events.len() as u32 - 1);
        Way { last, ..way }
    }

    /// Adds the steps at which the next token matters that `way` leads to.
    fn go_on(&mut self, pattern: &Pattern, way: Way) {
        match pattern.steps.get(way.step) {
            Some(&Step::Start(number)) => {
                let repeat = &pattern.repeats[number];
                let entered = self.note(way, Event::Enter(number));
                let step = repeat.body;
                self.go_on(pattern, Way { step, ..entered });
                if repeat.kind != RepKind::OneOrMore {
                    let skipped = self.note(way, Event::Skip(number));
                    let step = repeat.after;
                    self.go_on(pattern, Way { step, ..skipped });
                }
            }
            Some(&Step::End(number)) => {
                let repeat = &pattern.repeats[number];
                let next = pattern.steps.get(way.step + 1);
                if repeat.kind != RepKind::ZeroOrOne && matches!(next, Some(Step::Separator(..))) {
                    let step = way.step + 1;
                    self.ways.push(Way { step, ..way });
                } else if repeat.kind != RepKind::ZeroOrOne {
                    let step = repeat.body;
                    self.go_on(pattern, Way { step, ..way });
                }
                let left = self.note(way, Event::Leave(number));
                let step = repeat.after;
                self.go_on(pattern, Way { step, ..left });
            }
            _ => self.ways.push(way),
        }
    }

    /// What the metavariables stand for after the events up to `last`.
    fn values<'a>(
        &self,
        pattern: &Pattern,
        mut last: Option<u32>,
        args: &'a [Token],
    ) -> Vec<Binding<'a>> {
        let mut events = Vec::new();
        while let Some(number) = last {
            let (before, event) = self.events[number as usize];
            events.push(event);
            last = before;
        }
        let slot = |_| Slot {
            value: Binding::Seq(Vec::new()),
            open: Vec::new(),
        };
        let mut slots: Vec<Slot<'a>> = pattern.vars.iter().map(slot).collect();
        let vars = |repeat: usize| pattern.repeats[repeat].vars.clone();
        for event in events.into_iter().rev() {
            match event {
                Event::Bind(step, start, end) => {
                    if let Step::Var(var, frag) = pattern.steps[step] {
                        let tokens = part(args, start, end);
                        slots[var].put(Binding::Single { tokens, frag });
                    }
                }
                Event::Enter(repeat) => {
                    let slots = slots[vars(repeat)].iter_mut();
                    slots.for_each(|slot| slot.open.push(Vec::new()));
                }
                Event::Leave(repeat) => {
                    for slot in &mut slots[vars(repeat)] {
                        let rounds = slot.open.pop().unwrap_or_default();
                        slot.put(Binding::Seq(rounds));
                    }
                }
                Event::Skip(repeat) => {
                    let slots = slots[vars(repeat)].iter_mut();
                    slots.for_each(|slot| slot.put(Binding::Seq(Vec::new())));
                }
            }
        }
        slots.into_iter().map(|slot| slot.value).collect()
    }
}

/// The arguments between two places, one of which can be within an operator.
fn part(args: &[Token], start: Mark, end: Mark) -> Cow<'_, [Token]> {
    match start.is_in_token() || end.is_in_token() {
        true => Cow::Owned(Cursor::over(args).between(start, end).into_owned()),
        false => Cow::Borrowed(&args[start.index()..end.index()]),
    }
}

/// Whether a token of a pattern stands for `token`. Those of a fragment match a specifier only.
/// Literals with the same value can differ in their text.
fn is_same(expected: &Token, token: &Token) -> bool {
    let is_border = matches!(expected.kind, TokenKind::FragOpen(_));
    let has_same_text =
        || !token.kind.is_literal() || expected.to_source_string() == token.to_source_string();
    let has_same_kind = expected.kind.is(&token.kind) && expected.is_raw == token.is_raw;
    !is_border && has_same_kind && has_same_text()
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
        FragSpec::Ident => is_word && !is_blank,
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
