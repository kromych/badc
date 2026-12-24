//! Matching of macro arguments with the matcher of a rule.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Binding, Bindings, FragSpec, FragmentProber, MatcherItem, RepKind};
use crate::rust::cursor::{Cursor, Mark};
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};

/// Matches all of `args`.
pub(super) fn match_args(
    pattern: &[MatcherItem],
    args: &[Token],
    bindings: &mut Bindings,
    probe: FragmentProber<'_>,
) -> bool {
    let mut args = Cursor::over(args);
    match_seq(pattern, &mut args, bindings, probe).is_some() && args.is_at_end()
}

/// Moves past the borders of substituted fragments that `is_open` does not keep.
fn skip_borders(args: &mut Cursor<'_>, is_skipped: fn(FragGroup) -> bool) {
    loop {
        match args.cur().kind {
            TokenKind::FragClose(_) => args.skip(1),
            TokenKind::FragOpen(group) if is_skipped(group) => args.skip(1),
            _ => return,
        }
    }
}

/// Matches the start of `args` and moves past it.
fn match_seq(
    pattern: &[MatcherItem],
    args: &mut Cursor<'_>,
    bindings: &mut Bindings,
    probe: FragmentProber<'_>,
) -> Option<()> {
    for (idx, item) in pattern.iter().enumerate() {
        match item {
            MatcherItem::Token(expected) => {
                // A substituted type matches only `ty` and `tt`.
                skip_borders(args, |g| matches!(g, FragGroup::Expr | FragGroup::Pat));
                if args.cur().kind != *expected {
                    return None;
                }
                args.skip(1);
            }
            MatcherItem::Group(delim, inner) => {
                skip_borders(args, |_| true);
                let group = args.eat_group(*delim)?;
                if !match_args(inner, group, bindings, probe) {
                    return None;
                }
            }
            MatcherItem::MetaVar { name, frag } => {
                // A pattern before `|` ends there.
                let next = pattern.get(idx + 1);
                let before_or = matches!(next, Some(MatcherItem::Token(TokenKind::Or)));
                let frag = match frag {
                    FragSpec::Pat if before_or => FragSpec::PatParam,
                    frag => *frag,
                };
                let start = args.mark();
                match_fragment(args, frag, probe)?;
                let tokens = args.since(start).into_owned();
                bindings.insert(name.clone(), Binding::Single { tokens, frag });
            }
            MatcherItem::Repeat { items, sep, kind } => {
                let rest = &pattern[idx + 1..];
                return match_repeat(items, sep.as_ref(), *kind, rest, args, bindings, probe);
            }
        }
    }
    skip_borders(args, |_| false);
    Some(())
}

/// Matches as many repetitions as the rest of the pattern allows.
fn match_repeat(
    items: &[MatcherItem],
    sep: Option<&TokenKind>,
    kind: RepKind,
    rest: &[MatcherItem],
    args: &mut Cursor<'_>,
    bindings: &mut Bindings,
    probe: FragmentProber<'_>,
) -> Option<()> {
    // A pattern before the separator `|` ends there.
    let mut items = items.to_vec();
    if sep == Some(&TokenKind::Or)
        && let Some(MatcherItem::MetaVar { frag, .. }) = items.last_mut()
        && *frag == FragSpec::Pat
    {
        *frag = FragSpec::PatParam;
    }
    // The places after each number of repetitions with which the match can go on.
    let mut ends: Vec<(Mark, usize)> = Vec::new();
    let mut found: Vec<Bindings> = Vec::new();
    if kind != RepKind::OneOrMore {
        ends.push((args.mark(), 0));
    }
    while kind != RepKind::ZeroOrOne || found.is_empty() {
        let start = args.mark();
        if !found.is_empty()
            && let Some(sep) = sep
        {
            skip_borders(args, |_| true);
            if args.cur().kind != *sep {
                break;
            }
            args.skip(1);
        }
        let mut own = Bindings::new();
        let matched = match_seq(&items, args, &mut own, probe);
        if matched.is_none() || args.mark() == start {
            break;
        }
        found.push(own);
        ends.push((args.mark(), found.len()));
    }
    let mut vars = Vec::new();
    collect_matcher_vars(&items, &mut vars);
    for (end, count) in ends.into_iter().rev() {
        let mut trial = bindings.clone();
        for v in &vars {
            let each = found[..count].iter().filter_map(|b| b.get(v).cloned());
            trial.insert(v.clone(), Binding::Seq(each.collect()));
        }
        args.reset(end);
        if match_seq(rest, args, &mut trial, probe).is_some() {
            *bindings = trial;
            return Some(());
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

/// Moves past a fragment.
fn match_fragment(args: &mut Cursor<'_>, frag: FragSpec, probe: FragmentProber<'_>) -> Option<()> {
    // A substituted type is a whole type. A pattern may go on with `|`, an expression with an
    // operator.
    if let TokenKind::FragOpen(group) = args.cur().kind {
        let start = args.mark();
        let inner = eat_substituted(args)?;
        let is_whole = |frag| {
            let mut inner = Cursor::over(&inner);
            !inner.is_at_end()
                && match_fragment(&mut inner, frag, probe).is_some()
                && inner.is_at_end()
        };
        let matched = match (group, frag) {
            (_, FragSpec::Tt) | (FragGroup::Ty, FragSpec::Ty) => true,
            (FragGroup::Ty, FragSpec::Path) | (FragGroup::Expr, FragSpec::Literal) => {
                is_whole(frag)
            }
            _ => false,
        };
        if matched {
            return Some(());
        }
        if group == FragGroup::Ty {
            return None;
        }
        args.reset(start);
    }
    let is_literal = |kind: &TokenKind| {
        matches!(
            kind,
            TokenKind::IntLit { .. }
                | TokenKind::FloatLit { .. }
                | TokenKind::UnknownSuffixedLit(_)
                | TokenKind::CharLit(_)
                | TokenKind::ByteLit(_)
                | TokenKind::StrLit(_)
                | TokenKind::RawStrLit(_, _)
                | TokenKind::ByteStrLit(_)
                | TokenKind::CStrLit(_)
                | TokenKind::Kw(Kw::True | Kw::False)
        )
    };
    let is_number = |kind: &TokenKind| {
        matches!(
            kind,
            TokenKind::IntLit { .. }
                | TokenKind::FloatLit { .. }
                | TokenKind::UnknownSuffixedLit(_)
        )
    };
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
        (FragSpec::Ident, TokenKind::Ident(name)) if name != "_" => 1,
        (FragSpec::Ident, TokenKind::Kw(_)) => 1,
        (FragSpec::Lifetime, TokenKind::Lifetime(_)) => 1,
        (FragSpec::Literal, TokenKind::Minus) if is_number(&args.peek(1).kind) => 2,
        (FragSpec::Literal, kind) if is_literal(kind) => 1,
        (FragSpec::Block, TokenKind::LBrace) => return args.eat_group(Delim::Brace).map(|_| ()),
        (FragSpec::Tt, kind) => match kind.is_open_delim() {
            Some(delim) => return args.eat_group(delim).map(|_| ()),
            None if kind.is_close_delim().is_some() => return None,
            None => 1,
        },
        (
            FragSpec::Path
            | FragSpec::Expr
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

/// Moves past a substituted fragment and returns its tokens.
fn eat_substituted(args: &mut Cursor<'_>) -> Option<Vec<Token>> {
    let mut depth = 0usize;
    let mut inner = Vec::new();
    loop {
        let token = args.cur();
        match token.kind {
            TokenKind::Eof => return None,
            TokenKind::FragOpen(_) => depth += 1,
            TokenKind::FragClose(_) => depth -= 1,
            _ => {}
        }
        inner.push(token.clone());
        args.skip(1);
        if depth == 0 {
            inner.pop();
            inner.remove(0);
            return Some(inner);
        }
    }
}
