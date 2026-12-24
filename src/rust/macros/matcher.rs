//! Matching of macro arguments with the matcher of a rule.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Binding, Bindings, FragSpec, FragmentProber, MatcherItem, RepKind, slice_balanced};
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};

pub(super) fn match_seq(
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
    // A substituted type is a whole type. A pattern may go on with `|`, an expression with an
    // operator.
    if let TokenKind::FragOpen(fg) = tokens[pos].kind {
        let end = find_frag_close(tokens, pos)?;
        if frag == FragSpec::Tt || (fg == FragGroup::Ty && frag == FragSpec::Ty) {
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
