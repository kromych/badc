//! The rules for the pattern of a macro: which tokens can follow a fragment, so that new syntax
//! does not change what the macro matches.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::matcher::begins_type;
use super::{FragSpec, MatcherItem, RepKind, collect_vars};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{Kw, Token, TokenKind};

/// A token or a metavariable in a pattern.
#[derive(Clone, Copy)]
enum Part<'a> {
    Token(&'a Token),
    Var(&'a str, FragSpec, Span),
}

/// The parts that can stand at the start, or at the end, of a sequence.
#[derive(Clone)]
struct Set<'a> {
    parts: Vec<Part<'a>>,
    /// Whether the sequence can match nothing.
    can_be_empty: bool,
}

impl<'a> Set<'a> {
    fn of(parts: impl IntoIterator<Item = Part<'a>>, can_be_empty: bool) -> Self {
        let parts = parts.into_iter().collect();
        Self {
            parts,
            can_be_empty,
        }
    }
}

pub(super) fn check(items: &[MatcherItem]) -> Result<(), RustError> {
    check_repetitions(items)?;
    let mut vars: Vec<(&String, Span)> = Vec::new();
    collect_vars(items, &mut vars);
    for (i, (name, span)) in vars.iter().enumerate() {
        if vars[..i].iter().any(|(other, _)| other == name) {
            let message = "duplicate matcher binding";
            return Err(RustError::new(Phase::Macro, *span, message));
        }
    }
    check_followers(items, &Set::of([], true)).map(|_| ())
}

/// A repetition that matches nothing would never end.
fn check_repetitions(items: &[MatcherItem]) -> Result<(), RustError> {
    for item in items {
        let inner = match item {
            MatcherItem::Group { items, .. } => items,
            MatcherItem::Repeat {
                items, sep, span, ..
            } => {
                let can_be_empty = |item: &MatcherItem| match item {
                    MatcherItem::MetaVar { frag, .. } => *frag == FragSpec::Vis,
                    MatcherItem::Repeat { kind, .. } => *kind != RepKind::OneOrMore,
                    _ => false,
                };
                if sep.is_none() && items.iter().all(can_be_empty) {
                    let message = "repetition matches empty token tree";
                    return Err(RustError::new(Phase::Macro, *span, message));
                }
                items
            }
            _ => continue,
        };
        check_repetitions(inner)?;
    }
    Ok(())
}

/// FIRST of the formal specification.
fn first(items: &[MatcherItem]) -> Set<'_> {
    let mut found = Set::of([], false);
    for item in items {
        match item {
            MatcherItem::Token(token) | MatcherItem::Group { open: token, .. } => {
                found.parts.push(Part::Token(token));
                return found;
            }
            MatcherItem::MetaVar { name, frag, span } => {
                found.parts.push(Part::Var(name, *frag, *span));
                return found;
            }
            MatcherItem::Repeat {
                items, sep, kind, ..
            } => {
                let inner = first(items);
                if inner.can_be_empty {
                    found.parts.extend(sep.as_ref().map(Part::Token));
                }
                found.parts.extend(inner.parts);
                if !inner.can_be_empty && *kind == RepKind::OneOrMore {
                    return found;
                }
            }
        }
    }
    found.can_be_empty = true;
    found
}

/// Checks what can follow each fragment in `items`, which stand before `after`, and returns
/// LAST of the formal specification without the parts that anything can follow.
fn check_followers<'a>(items: &'a [MatcherItem], after: &Set<'a>) -> Result<Set<'a>, RustError> {
    let mut last = Set::of([], true);
    for (i, item) in items.iter().enumerate() {
        let mut next = first(&items[i + 1..]);
        if next.can_be_empty {
            next.parts.extend(&after.parts);
            next.can_be_empty = after.can_be_empty;
        }
        match item {
            MatcherItem::Token(_) => last = Set::of([], false),
            MatcherItem::Group { items, close, .. } => {
                check_followers(items, &Set::of([Part::Token(close)], false))?;
                last = Set::of([], false);
            }
            MatcherItem::MetaVar { name, frag, span } => {
                last = Set::of([Part::Var(name, *frag, *span)], false);
            }
            MatcherItem::Repeat { items, sep, .. } => {
                let mut inner = next.clone();
                inner.parts.extend(sep.as_ref().map(Part::Token));
                let found = check_followers(items, &inner)?;
                match found.can_be_empty {
                    true => last.parts.extend(found.parts),
                    false => last = found,
                }
                // The check of the body has looked at what follows it.
                continue;
            }
        }
        for part in &last.parts {
            let &Part::Var(name, frag, _) = part else {
                continue;
            };
            let Some(&other) = next.parts.iter().find(|next| !can_follow(frag, next)) else {
                continue;
            };
            let is = match last.parts.len() == 1 && next.parts.len() == 1 {
                true => "is",
                false => "may be",
            };
            let (other, span) = match other {
                Part::Token(token) => (token.to_source_string(), token.span),
                Part::Var(name, frag, span) => (format!("${name}:{}", frag.name()), span),
            };
            let frag = frag.name();
            let message = format!(
                "`${name}:{frag}` {is} followed by `{other}`, which is not allowed for `{frag}` \
                 fragments"
            );
            return Err(RustError::new(Phase::Macro, span, message));
        }
    }
    Ok(last)
}

/// Whether `next` can follow a fragment.
fn can_follow(frag: FragSpec, next: &Part<'_>) -> bool {
    use TokenKind as K;
    let kind = match next {
        Part::Token(token) => Some(&token.kind),
        Part::Var(..) => None,
    };
    if kind.is_some_and(|kind| kind.is_close_delim().is_some()) {
        return true;
    }
    match frag {
        FragSpec::Expr | FragSpec::Expr2021 { .. } | FragSpec::Stmt => {
            matches!(kind, Some(K::FatArrow | K::Comma | K::Semi))
        }
        FragSpec::Pat | FragSpec::PatParam { .. } => match kind {
            Some(K::FatArrow | K::Comma | K::Eq | K::Kw(Kw::If | Kw::In)) => true,
            Some(K::Or) => matches!(frag, FragSpec::PatParam { .. }),
            _ => false,
        },
        FragSpec::Path | FragSpec::Ty => match next {
            Part::Var(_, frag, _) => *frag == FragSpec::Block,
            Part::Token(token) => matches!(
                token.kind,
                K::LBrace
                    | K::LBracket
                    | K::Comma
                    | K::FatArrow
                    | K::Colon
                    | K::Eq
                    | K::Gt
                    | K::Shr
                    | K::Semi
                    | K::Or
                    | K::Kw(Kw::As | Kw::Where)
            ),
        },
        FragSpec::Vis => match next {
            Part::Var(_, frag, _) => {
                matches!(frag, FragSpec::Ident | FragSpec::Ty | FragSpec::Path)
            }
            Part::Token(token) => match &token.kind {
                K::Ident(name) => token.is_raw || name != "priv",
                K::Kw(_) | K::Comma => true,
                _ => begins_type(token),
            },
        },
        FragSpec::Block
        | FragSpec::Ident
        | FragSpec::Item
        | FragSpec::Lifetime
        | FragSpec::Literal
        | FragSpec::Meta
        | FragSpec::Tt => true,
    }
}
