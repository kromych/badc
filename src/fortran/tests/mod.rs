//! Unit and execution tests for the Fortran 90/77 frontend.

mod lexer;
mod parser;

use super::*;
use crate::fortran::lexer::lex;
use crate::fortran::token::TokenKind;
use alloc::collections::BTreeMap;
use alloc::string::String;
