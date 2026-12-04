//! Modula-2 frontend: the lexer.

pub mod diag;
pub mod lexer;
pub mod span;
pub mod token;

#[cfg(test)]
mod tests;

pub use diag::{ErrorKind, ParseError, to_c5_error};
pub use lexer::{LexOutput, lex, lex_with_defines, lex_with_defines_and_undefines};
pub use span::{LineCol, LineMap, Span};
pub use token::{Dialect, IntRadix, Pragma, QuoteKind, Token, TokenKind};
