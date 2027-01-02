//! Delimiters that do not match.
//!
//! The parser would find such a place late and call it by what the grammar wants there. The tokens
//! of the file alone tell which delimiter has no partner.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::diag::{Phase, RustError};
use super::super::span::Span;
use super::super::token::{Delim, Token};

/// What is wrong with the first delimiter that does not match.
pub struct Unbalanced {
    message: String,
    /// The place of it, or of the end of the text.
    span: Span,
    /// The one that is not closed.
    open: Option<Span>,
    /// The pairs before it in the order of their starts, each with the places of both delimiters.
    pairs: Vec<(Span, Span)>,
}

impl Unbalanced {
    /// The error. `line` gives the number and the indentation of the line of a place.
    ///
    /// The lines of a pair have the same indentation as a rule. If those of a pair inside of the
    /// open one differ, a delimiter is missing there.
    pub fn error(self, line: impl Fn(Span) -> (u32, usize)) -> RustError {
        let error = RustError::new(Phase::Parse, self.span, self.message);
        let Some(unclosed) = self.open else {
            return error;
        };
        let error = error.with_note(unclosed, "unclosed delimiter");
        let inside = self.pairs.iter().filter(|p| p.0 > unclosed);
        let is_odd = |(open, close): &(Span, Span)| {
            let ((first, a), (last, b)) = (line(*open), line(*close));
            first != last && a != b
        };
        type Pairs<'p> = Vec<&'p (Span, Span)>;
        let (odd, even): (Pairs<'_>, Pairs<'_>) = inside.partition(|p| is_odd(p));
        let is_in_even = |p: &(Span, Span)| even.iter().any(|q| q.0 < p.0 && p.1 < q.1);
        match odd.into_iter().rfind(|p| !is_in_even(p)) {
            Some((open, close)) => error
                .with_note(*open, "this delimiter might not be closed")
                .with_note(*close, "its partner is in a line with another indentation"),
            None => error,
        }
    }

    pub fn message(self) -> String {
        self.message
    }
}

/// Checks that each delimiter has a partner.
pub fn check(tokens: &[Token]) -> Result<(), Unbalanced> {
    let mut open: Vec<(Delim, Span)> = Vec::new();
    let mut pairs = Vec::new();
    let mut end = Span::DUMMY;
    for token in tokens {
        if token.span != Span::DUMMY && token.span.size() > 0 {
            end = token.span.end_of(0);
        }
        if let Some(delim) = token.kind.is_open_delim() {
            open.push((delim, token.span));
        } else if let Some(delim) = token.kind.is_close_delim() {
            let last = open.pop();
            if let Some((_, at)) = last.filter(|(expected, _)| *expected == delim) {
                pairs.push((at, token.span));
                continue;
            }
            let kind = if last.is_some() {
                "mismatched"
            } else {
                "unexpected"
            };
            let close = token.kind.to_source_string();
            pairs.sort();
            return Err(Unbalanced {
                message: format!("{kind} closing delimiter: `{close}`"),
                span: token.span,
                open: last.map(|(_, at)| at),
                pairs,
            });
        }
    }
    pairs.sort();
    match open.pop() {
        None => Ok(()),
        Some((_, at)) => Err(Unbalanced {
            message: String::from("this file contains an unclosed delimiter"),
            span: end,
            open: Some(at),
            pairs,
        }),
    }
}
