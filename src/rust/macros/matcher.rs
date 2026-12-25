//! Matching of macro arguments with the matcher of a rule.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Binding, Bindings, FragSpec, FragmentProber, MatcherItem, RepKind};
use crate::rust::cursor::{Cursor, Mark};
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};

/// Matches the arguments of an invocation with the rules of the macro.
pub(super) struct Matcher<'a> {
    probe: FragmentProber<'a>,
    /// The token that no rule has gone past, and the number of tokens before it.
    stop: Option<(usize, Token)>,
}

impl<'a> Matcher<'a> {
    pub fn new(probe: FragmentProber<'a>) -> Self {
        Self { probe, stop: None }
    }

    /// The token at which the rule stopped that has got farthest.
    pub fn stop(self) -> Option<Token> {
        self.stop.map(|(_, token)| token)
    }

    /// Matches all of `args`, which stand in the invocation before `end`.
    pub fn args(
        &mut self,
        pattern: &[MatcherItem],
        args: &[Token],
        end: &Token,
        bindings: &mut Bindings,
    ) -> bool {
        self.group(pattern, args, (0, end), bindings).is_some()
    }

    /// Matches the tokens of a group, whose first one has the number `first`.
    fn group(
        &mut self,
        pattern: &[MatcherItem],
        tokens: &[Token],
        (first, end): (usize, &Token),
        bindings: &mut Bindings,
    ) -> Option<()> {
        let mut args = Cursor::over(tokens);
        let matched = self.seq(pattern, &mut args, first, bindings);
        let is_whole = matched.is_some() && args.is_at_end();
        if !is_whole {
            let at = first + args.mark().index();
            if self
                .stop
                .as_ref()
                .is_none_or(|(farthest, _)| at > *farthest)
            {
                let token = if args.is_at_end() { end } else { args.cur() };
                self.stop = Some((at, token.clone()));
            }
        }
        is_whole.then_some(())
    }

    /// Matches the start of `args` and moves past it, or to the token that does not match.
    fn seq(
        &mut self,
        pattern: &[MatcherItem],
        args: &mut Cursor<'_>,
        first: usize,
        bindings: &mut Bindings,
    ) -> Option<()> {
        for (idx, item) in pattern.iter().enumerate() {
            match item {
                MatcherItem::Token(expected) => {
                    // The tokens of a fragment match a specifier only.
                    let is_fragment = matches!(expected, TokenKind::FragOpen(_));
                    if is_fragment || args.cur().kind != *expected {
                        return None;
                    }
                    args.skip(1);
                }
                MatcherItem::Group(delim, inner) => {
                    let first = first + args.mark().index() + 1;
                    let (group, end) = args.eat_delimited(*delim)?;
                    self.group(inner, group, (first, end), bindings)?;
                }
                MatcherItem::MetaVar { name, frag } => {
                    let (start, frag) = (args.mark(), *frag);
                    if match_fragment(args, frag, self.probe).is_none() {
                        args.reset(start);
                        return None;
                    }
                    let tokens = args.since(start).into_owned();
                    bindings.insert(name.clone(), Binding::Single { tokens, frag });
                }
                MatcherItem::Repeat { items, sep, kind } => {
                    let rest = &pattern[idx + 1..];
                    let repeat = (&items[..], sep.as_ref(), *kind);
                    return self.repeat(repeat, rest, args, first, bindings);
                }
            }
        }
        Some(())
    }

    /// Matches as many repetitions as the rest of the pattern allows.
    fn repeat(
        &mut self,
        (items, sep, kind): (&[MatcherItem], Option<&TokenKind>, RepKind),
        rest: &[MatcherItem],
        args: &mut Cursor<'_>,
        first: usize,
        bindings: &mut Bindings,
    ) -> Option<()> {
        // The places after each number of repetitions with which the match can go on.
        let mut ends: Vec<(Mark, usize)> = Vec::new();
        let mut found: Vec<Bindings> = Vec::new();
        if kind != RepKind::OneOrMore {
            ends.push((args.mark(), 0));
        }
        let mut farthest = args.mark();
        while kind != RepKind::ZeroOrOne || found.is_empty() {
            let start = args.mark();
            if !found.is_empty()
                && let Some(sep) = sep
            {
                if args.cur().kind != *sep {
                    break;
                }
                args.skip(1);
            }
            let mut own = Bindings::new();
            let matched = self.seq(items, args, first, &mut own);
            farthest = farthest.max(args.mark());
            if matched.is_none() || args.mark() == start {
                break;
            }
            found.push(own);
            ends.push((args.mark(), found.len()));
        }
        let mut vars = Vec::new();
        collect_matcher_vars(items, &mut vars);
        for (end, count) in ends.into_iter().rev() {
            let mut trial = bindings.clone();
            for v in &vars {
                let each = found[..count].iter().filter_map(|b| b.get(v).cloned());
                trial.insert(v.clone(), Binding::Seq(each.collect()));
            }
            args.reset(end);
            if self.seq(rest, args, first, &mut trial).is_some() {
                *bindings = trial;
                return Some(());
            }
            farthest = farthest.max(args.mark());
        }
        args.reset(farthest);
        None
    }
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

/// Whether a fragment for `frag` can start with the substituted fragment `group`.
fn can_start(frag: FragSpec, group: FragGroup) -> bool {
    use FragGroup as G;
    match frag {
        FragSpec::Expr | FragSpec::Expr2021 => {
            matches!(group, G::Expr | G::Literal | G::Path | G::Block)
        }
        FragSpec::Pat | FragSpec::PatParam => {
            matches!(group, G::Pat | G::Expr | G::Literal | G::Path)
        }
        FragSpec::Ty => matches!(group, G::Ty | G::Path),
        FragSpec::Stmt => !matches!(group, G::Ty | G::Pat | G::Meta),
        FragSpec::Item => matches!(group, G::Item | G::Vis | G::Path),
        FragSpec::Meta => matches!(group, G::Meta | G::Path | G::Ty),
        FragSpec::Path => matches!(group, G::Path | G::Ty),
        FragSpec::Literal => matches!(group, G::Literal | G::Expr),
        FragSpec::Block => group == G::Block,
        FragSpec::Vis => group == G::Vis,
        FragSpec::Tt => true,
        FragSpec::Ident | FragSpec::Lifetime => false,
    }
}

/// Moves past a fragment.
fn match_fragment(args: &mut Cursor<'_>, frag: FragSpec, probe: FragmentProber<'_>) -> Option<()> {
    if let TokenKind::FragOpen(group) = args.cur().kind {
        if !can_start(frag, group) {
            return match frag {
                FragSpec::Vis => Some(()),
                _ => None,
            };
        }
        // An expression can go on with an operator, a pattern with `|`, and so on.
        let is_whole = frag == FragSpec::Tt || frag.group() == Some(group) && !group.goes_on();
        let start = args.mark();
        let inner = args.eat_fragment()?;
        if is_whole {
            return Some(());
        }
        // Another kind has to be what `frag` asks for.
        let needed = match (frag, group) {
            (FragSpec::Path, _) | (FragSpec::Meta, FragGroup::Ty) => Some(FragSpec::Path),
            (FragSpec::Literal, _) => Some(FragSpec::Literal),
            _ => None,
        };
        if let Some(frag) = needed {
            let mut inner = Cursor::over(inner);
            match_fragment(&mut inner, frag, probe)?;
            return inner.is_at_end().then_some(());
        }
        args.reset(start);
    }
    let is_literal =
        |kind: &TokenKind| kind.is_literal() || matches!(kind, TokenKind::Kw(Kw::True | Kw::False));
    let len = match (frag, &args.cur().kind) {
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
            if is_scope {
                args.eat_group(Delim::Paren)?;
            }
            return Some(());
        }
        (FragSpec::Vis, _) => 0,
        (_, TokenKind::Eof) => return None,
        (FragSpec::Expr2021, TokenKind::Ident(name)) if name == "_" => return None,
        (FragSpec::Expr2021, TokenKind::Kw(Kw::Const))
            if args.peek(1).kind == TokenKind::LBrace =>
        {
            return None;
        }
        (FragSpec::Ident, TokenKind::Ident(name)) if name != "_" => 1,
        (FragSpec::Ident, TokenKind::Kw(_)) => 1,
        (FragSpec::Lifetime, TokenKind::Lifetime(_)) => 1,
        (FragSpec::Literal, TokenKind::Minus) => {
            args.skip(1);
            let is_number = args.cur().kind.is_number()
                || args.cur().kind == TokenKind::FragOpen(FragGroup::Literal);
            return is_number.then(|| args.skip_tree());
        }
        (FragSpec::Literal, kind) if is_literal(kind) => 1,
        (FragSpec::Block, TokenKind::LBrace) => return args.eat_group(Delim::Brace).map(|_| ()),
        (FragSpec::Tt, kind) if kind.is_close_delim().is_some() => return None,
        (FragSpec::Tt, _) => {
            args.skip_tree();
            return Some(());
        }
        (
            FragSpec::Path
            | FragSpec::Expr
            | FragSpec::Expr2021
            | FragSpec::Ty
            | FragSpec::Pat
            | FragSpec::PatParam
            | FragSpec::Stmt
            | FragSpec::Item
            | FragSpec::Meta,
            _,
        ) => {
            let start = args.mark();
            let end = probe(&args.from(start), frag)?;
            args.reset(start.plus(end));
            return Some(());
        }
        _ => return None,
    };
    args.skip(len);
    Some(())
}
