//! A place in a sequence of tokens.
//!
//! The tokens never change. The grammar reads an operator such as `>>` as two tokens where it
//! closes two lists of generic arguments; a place can therefore be inside a token.

use alloc::borrow::Cow;
use alloc::vec::Vec;

use super::span::Span;
use super::token::{Delim, Token, TokenKind};

/// A place to which a cursor over the same tokens can return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    index: usize,
    /// The number of characters before the place that are a part of the token at `index`.
    taken: u32,
}

impl Mark {
    pub const START: Self = Self { index: 0, taken: 0 };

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

/// A place in a list of tokens. It is not copied, as it can own the list.
pub struct Cursor<'a> {
    tokens: Cow<'a, [Token]>,
    mark: Mark,
    /// What is left of the token at `mark` if a part of it is taken.
    rest: Option<Token>,
    end: Token,
}

impl<'a> Cursor<'a> {
    pub fn new(tokens: Cow<'a, [Token]>) -> Self {
        let end = tokens.last().map_or(Span::DUMMY, |t| t.span);
        Self {
            tokens,
            mark: Mark::START,
            rest: None,
            end: Token::new(TokenKind::Eof, end),
        }
    }

    pub fn over(tokens: &'a [Token]) -> Self {
        Self::new(Cow::Borrowed(tokens))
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
            _ => self.tokens.get(self.mark.index + n).unwrap_or(&self.end),
        }
    }

    pub fn is_at_end(&self) -> bool {
        self.cur().kind == TokenKind::Eof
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
        if self.cur().kind == *kind {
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
        let (open, close) = (self.mark.index, self.close_of_group(delim)?);
        let index = close + 1;
        self.reset(Mark { index, taken: 0 });
        Some(&self.tokens[open + 1..close])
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

    pub fn reset(&mut self, mark: Mark) {
        self.mark = mark;
        self.rest = (mark.taken > 0).then(|| part(&self.tokens[mark.index], mark.taken).1);
    }

    /// The span of the token before the current place.
    pub fn prev_span(&self) -> Span {
        let index = match self.mark.taken {
            0 => self.mark.index.saturating_sub(1),
            _ => self.mark.index,
        };
        self.tokens.get(index).unwrap_or(&self.end).span
    }

    /// The tokens from `start` to the current place.
    pub fn since(&self, start: Mark) -> Cow<'_, [Token]> {
        self.between(start, self.mark)
    }

    pub fn between(&self, start: Mark, end: Mark) -> Cow<'_, [Token]> {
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

    pub fn all(&self) -> &[Token] {
        &self.tokens
    }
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
            let (start, end) = (rest.span.start as usize, rest.span.end as usize);
            if end - start == rest.kind.to_source_string().len() {
                last.span = Span::new(start + 1, end);
                first.span = Span::new(start, start + 1);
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
