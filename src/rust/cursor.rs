//! A place in a sequence of tokens.
//!
//! The tokens never change. The grammar reads an operator such as `>>` as two tokens where it
//! closes two lists of generic arguments; a place can therefore be inside a token.

use alloc::borrow::Cow;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Deref;

use super::span::Span;
use super::token::{Delim, FragGroup, Token, TokenKind};

/// A place to which a cursor over the same tokens can return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    index: usize,
    /// The number of characters before the place that are a part of the token at `index`.
    taken: u32,
}

impl Mark {
    pub const START: Self = Self { index: 0, taken: 0 };

    /// The number of tokens before the place.
    pub fn index(self) -> usize {
        self.index
    }

    /// Whether a part of the token here is before the place.
    pub fn is_in_token(self) -> bool {
        self.taken > 0
    }

    /// The place `inner` of the tokens that start here.
    pub fn plus(self, inner: Self) -> Self {
        match inner.index {
            0 => Self {
                taken: self.taken + inner.taken,
                ..self
            },
            n => Self {
                index: self.index + n,
                ..inner
            },
        }
    }
}

/// The list of tokens of a cursor.
#[derive(Debug, Clone)]
pub enum Tokens<'a> {
    Borrowed(&'a [Token]),
    Shared(Rc<Vec<Token>>),
}

impl Deref for Tokens<'_> {
    type Target = [Token];

    fn deref(&self) -> &[Token] {
        match self {
            Self::Borrowed(tokens) => tokens,
            Self::Shared(tokens) => tokens,
        }
    }
}

impl From<Vec<Token>> for Tokens<'_> {
    fn from(tokens: Vec<Token>) -> Self {
        Self::Shared(Rc::new(tokens))
    }
}

impl From<Rc<Vec<Token>>> for Tokens<'_> {
    fn from(tokens: Rc<Vec<Token>>) -> Self {
        Self::Shared(tokens)
    }
}

/// A place in a list of tokens.
pub struct Cursor<'a> {
    tokens: Tokens<'a>,
    mark: Mark,
    /// What is left of the token at `mark` if a part of it is taken.
    rest: Option<Token>,
    end: Token,
    /// Whether the hidden borders of fragments are left out. No place is at one of them then.
    hides: bool,
}

impl<'a> Cursor<'a> {
    fn new(tokens: Tokens<'a>, hides: bool) -> Self {
        let end = tokens.last().map_or(Span::DUMMY, |t| t.span);
        let mut cursor = Self {
            tokens,
            mark: Mark::START,
            rest: None,
            end: Token::new(TokenKind::Eof, end),
            hides,
        };
        cursor.reset(Mark::START);
        cursor
    }

    /// The tokens as the parser sees them, without the hidden borders of fragments. If there are
    /// none, they end at `place`.
    pub fn of_parser(tokens: Tokens<'a>, place: Span) -> Self {
        let mut cursor = Self::new(tokens, true);
        if cursor.tokens.is_empty() {
            cursor.end.span = place;
        }
        cursor
    }

    /// All tokens.
    pub fn over(tokens: &'a [Token]) -> Self {
        Self::new(Tokens::Borrowed(tokens), false)
    }

    /// Whether the token is a border that the parser does not see. An expression that is a
    /// literal is one also where the grammar wants just that.
    fn is_hidden(&self, index: usize) -> bool {
        let kind = |i: usize| self.tokens.get(i).map(|t| &t.kind);
        let is_literal = |i: usize| kind(i).is_some_and(TokenKind::is_literal);
        let is = |i: usize, border: TokenKind| kind(i) == Some(&border);
        self.hides
            && match kind(index) {
                Some(TokenKind::FragOpen(FragGroup::Expr)) => {
                    is_literal(index + 1) && is(index + 2, TokenKind::FragClose(FragGroup::Expr))
                }
                Some(TokenKind::FragClose(FragGroup::Expr)) if index >= 2 => {
                    is_literal(index - 1) && is(index - 2, TokenKind::FragOpen(FragGroup::Expr))
                }
                kind => kind.is_some_and(TokenKind::is_hidden_border),
            }
    }

    /// The first place from `index` on that is not hidden.
    fn visible(&self, mut index: usize) -> usize {
        while self.is_hidden(index) {
            index += 1;
        }
        index
    }

    /// The hidden borders before the current place, the last one first.
    fn hidden_before(&self) -> impl Iterator<Item = &TokenKind> {
        let before = (0..self.mark.index.min(self.tokens.len())).rev();
        let hidden = before.take_while(|&i| self.mark.taken == 0 && self.is_hidden(i));
        hidden.map(|i| &self.tokens[i].kind)
    }

    /// Whether a fragment of the kind `group`, which is hidden, starts here.
    pub fn starts(&self, group: FragGroup) -> bool {
        self.hidden_before()
            .any(|kind| *kind == TokenKind::FragOpen(group))
    }

    /// Whether the last token before the current place has this kind.
    pub fn is_after(&self, kind: &TokenKind) -> bool {
        let before = (0..self.mark.index).rev().find(|&i| !self.is_hidden(i));
        before.is_some_and(|i| self.tokens[i].kind == *kind)
    }

    /// The current token, `Eof` after the last one.
    pub fn cur(&self) -> &Token {
        let whole = || self.tokens.get(self.mark.index);
        self.rest.as_ref().or_else(whole).unwrap_or(&self.end)
    }

    /// The token `n` places after the current one.
    pub fn peek(&self, n: usize) -> &Token {
        match n {
            0 => self.cur(),
            _ => {
                let index = (0..n).fold(self.mark.index, |i, _| self.visible(i + 1));
                self.tokens.get(index).unwrap_or(&self.end)
            }
        }
    }

    pub fn is_at_end(&self) -> bool {
        matches!(self.cur().kind, TokenKind::Eof)
    }

    /// Moves past `n` tokens.
    pub fn skip(&mut self, n: usize) {
        for _ in 0..n {
            if !self.is_at_end() {
                let index = self.mark.index + 1;
                self.reset(Mark { index, taken: 0 });
            }
        }
    }

    /// Moves past `kind`, which can be the first character of an operator.
    pub fn eat_first(&mut self, kind: &TokenKind) -> bool {
        if self.cur().kind.is(kind) {
            self.skip(1);
            return true;
        }
        let is_first = self
            .cur()
            .kind
            .split()
            .is_some_and(|(first, _)| first == *kind);
        if is_first {
            let taken = self.mark.taken + 1;
            self.reset(Mark { taken, ..self.mark });
        }
        is_first
    }

    /// The index of the token that ends the group in `delim` which starts here.
    fn close_of_group(&self, delim: Delim) -> Option<usize> {
        let open = self.mark.index;
        let mut depth = 0usize;
        let ends = |token: &Token| {
            if token.kind.is_open_delim() == Some(delim) {
                depth += 1;
            } else if token.kind.is_close_delim() == Some(delim) {
                depth = depth.saturating_sub(1);
            }
            depth == 0
        };
        let length = self.tokens.get(open..)?.iter().position(ends)?;
        (length > 0).then_some(open + length)
    }

    /// Moves past a group in delimiters and returns its contents, if one starts here.
    pub fn eat_group(&mut self, delim: Delim) -> Option<&[Token]> {
        self.eat_delimited(delim).map(|(tokens, _)| tokens)
    }

    /// The same with the delimiter at the end.
    pub fn eat_delimited(&mut self, delim: Delim) -> Option<(&[Token], &Token)> {
        let (open, close) = (self.mark.index, self.close_of_group(delim)?);
        let index = close + 1;
        self.reset(Mark { index, taken: 0 });
        Some((&self.tokens[open + 1..close], &self.tokens[close]))
    }

    /// The index of the token that ends the substituted fragment which starts at `open`.
    fn close_of_fragment(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        let ends = |token: &Token| {
            match token.kind {
                TokenKind::FragOpen(_) => depth += 1,
                TokenKind::FragClose(_) => depth = depth.saturating_sub(1),
                _ => {}
            }
            depth == 0
        };
        let length = self.tokens.get(open..)?.iter().position(ends)?;
        (length > 0).then_some(open + length)
    }

    /// Moves past a substituted fragment and returns its tokens, if one starts here.
    pub fn eat_fragment(&mut self) -> Option<&[Token]> {
        let open = self.mark.index;
        let close = self.close_of_fragment(open)?;
        let index = close + 1;
        self.reset(Mark { index, taken: 0 });
        Some(&self.tokens[open + 1..close])
    }

    /// Moves past a token, a group in delimiters, or a substituted fragment.
    pub fn skip_tree(&mut self) {
        match self.cur().kind {
            TokenKind::FragOpen(_) => {
                self.eat_fragment();
            }
            _ if self.cur().kind.is_open_delim().is_some() => self.skip_group(),
            _ => self.skip(1),
        }
    }

    /// Moves past a group in delimiters, if one starts here. One that does not end goes on to
    /// the end of the tokens.
    pub fn skip_group(&mut self) {
        if let Some(delim) = self.cur().kind.is_open_delim() {
            let close = self.close_of_group(delim);
            let index = close.map_or(self.tokens.len(), |close| close + 1);
            self.reset(Mark { index, taken: 0 });
        }
    }

    pub fn mark(&self) -> Mark {
        self.mark
    }

    /// The place after the last token taken and the ends of fragments behind it.
    pub fn end(&self) -> Mark {
        let is_open = |kind: &&TokenKind| matches!(kind, TokenKind::FragOpen(_));
        let index = self.mark.index - self.hidden_before().take_while(is_open).count();
        Mark { index, ..self.mark }
    }

    pub fn reset(&mut self, mark: Mark) {
        self.mark = match mark.taken {
            0 => Mark {
                index: self.visible(mark.index),
                taken: 0,
            },
            _ => mark,
        };
        self.rest = (mark.taken > 0).then(|| part(&self.tokens[mark.index], mark.taken).1);
    }

    /// The span of the token before the current place.
    pub fn prev_span(&self) -> Span {
        let index = match self.mark.taken {
            0 => (self.mark.index - self.hidden_before().count()).saturating_sub(1),
            _ => self.mark.index,
        };
        self.tokens.get(index).unwrap_or(&self.end).span
    }

    /// The tokens from `start` to the current place.
    pub fn since(&self, start: Mark) -> Cow<'_, [Token]> {
        self.between(start, self.mark)
    }

    /// The tokens between two places. A hidden border of a fragment whose other border is not
    /// there is left out, and so are those of a fragment that reaches from `start` to `end`.
    pub fn between(&self, mut start: Mark, end: Mark) -> Cow<'_, [Token]> {
        if !self.hides {
            return self.slice(start, end);
        }
        // The fragments that start with the first token are before its place.
        while start.taken == 0
            && let Some(before) = start.index.checked_sub(1)
            && self.tokens[before].kind.is_hidden_border()
            && let Some(close) = self.close_of_fragment(before)
            && close + 1 < end.index
        {
            start.index = before;
        }
        balanced(self.slice(start, end))
    }

    fn slice(&self, start: Mark, end: Mark) -> Cow<'_, [Token]> {
        let whole = |from| &self.tokens[from..end.index];
        if (start.taken, end.taken) == (0, 0) {
            return Cow::Borrowed(whole(start.index));
        }
        let mut out = Vec::new();
        if start.index < end.index {
            let first = &self.tokens[start.index];
            out.push(part(first, start.taken).1);
            out.extend_from_slice(whole(start.index + 1));
        }
        if start.index < end.index || start.taken < end.taken {
            let from = if start.index < end.index {
                0
            } else {
                start.taken
            };
            for taken in from + 1..=end.taken {
                out.push(part(&self.tokens[end.index], taken).0);
            }
        }
        Cow::Owned(out)
    }

    /// All tokens from `start` on.
    pub fn from(&self, start: Mark) -> Cow<'_, [Token]> {
        let index = self.tokens.len();
        self.between(start, Mark { index, taken: 0 })
    }

    /// Another cursor over the same tokens, at the place `mark`.
    pub fn at(&self, mark: Mark) -> Cursor<'a> {
        let mut other = Cursor {
            tokens: self.tokens.clone(),
            mark,
            rest: None,
            end: self.end.clone(),
            hides: self.hides,
        };
        other.reset(mark);
        other
    }

    /// All tokens, for something that can outlive the cursor.
    pub fn share(&self) -> Rc<Vec<Token>> {
        match &self.tokens {
            Tokens::Borrowed(tokens) => Rc::new(tokens.to_vec()),
            Tokens::Shared(tokens) => Rc::clone(tokens),
        }
    }
}

/// `tokens` without the hidden borders of fragments that are not completely among them.
fn balanced(tokens: Cow<'_, [Token]>) -> Cow<'_, [Token]> {
    let (mut open, mut single) = (Vec::new(), Vec::new());
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::FragOpen(_) if token.kind.is_hidden_border() => open.push(i),
            TokenKind::FragClose(_) if token.kind.is_hidden_border() && open.pop().is_none() => {
                single.push(i);
            }
            _ => {}
        }
    }
    single.append(&mut open);
    if single.is_empty() {
        return tokens;
    }
    let tokens = tokens.iter().enumerate();
    let kept = tokens.filter(|(i, _)| !single.contains(i));
    Cow::Owned(kept.map(|(_, t)| t.clone()).collect())
}

/// The character number `taken` of an operator, counted from one, and the operator after it.
/// With `taken` 0 both are the whole token.
fn part(token: &Token, taken: u32) -> (Token, Token) {
    let (mut first, mut rest) = (token.clone(), token.clone());
    for _ in 0..taken {
        first = rest.clone();
        if let Some((a, b)) = rest.kind.split() {
            let mut last = Token {
                kind: b,
                ..rest.clone()
            };
            // The tokens of a macro body have the span of the invocation.
            let len = rest.span.size();
            if len == rest.kind.to_source_string().len() {
                last.span = rest.span.part(1, len);
                first.span = rest.span.part(0, 1);
            }
            (first.kind, first.is_joint) = (a, true);
            rest = last;
        }
    }
    (first, rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    fn text(tokens: &[Token]) -> String {
        let each = tokens.iter().map(Token::to_source_string);
        each.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn an_operator_is_taken_apart_by_the_place() {
        let kinds = [TokenKind::Lt, TokenKind::ShrEq, TokenKind::Comma];
        let mut at = 10;
        let tokens = kinds.map(|kind| {
            let start = at;
            at += kind.to_source_string().len();
            Token::new(kind, Span::new(start, at))
        });
        let mut c = Cursor::over(&tokens);
        let start = c.mark();
        assert!(!c.eat_first(&TokenKind::Gt));
        assert!(c.eat_first(&TokenKind::Lt) && c.eat_first(&TokenKind::Gt));
        let middle = c.mark();
        assert_eq!(
            (text(&c.since(start)), c.cur().kind.clone()),
            ("< >".into(), TokenKind::Ge)
        );
        assert_eq!(
            (c.cur().span, c.peek(1).kind.clone()),
            (Span::new(12, 14), TokenKind::Comma)
        );
        assert!(c.eat_first(&TokenKind::Gt) && !c.eat_first(&TokenKind::Gt));
        assert_eq!(
            (text(&c.since(start)), text(&c.since(middle))),
            ("< > >".into(), ">".into())
        );
        assert!(c.eat_first(&TokenKind::Eq));
        assert_eq!(
            (c.cur().kind.clone(), text(&c.since(middle))),
            (TokenKind::Comma, ">=".into())
        );
        c.reset(middle);
        assert_eq!(c.cur().kind, TokenKind::Ge);
        c.reset(start);
        assert_eq!(text(&c.from(start)), "< >>= ,");
        assert_eq!(text(&c.from(middle)), ">= ,");
        c.skip(5);
        assert!(c.is_at_end() && text(&c.since(start)) == "< >>= ,");
    }
}
