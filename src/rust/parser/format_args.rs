//! `format_args!`: the format string becomes the template that `core::fmt::write` interprets,
//! and the arguments an array of `core::fmt::rt::Argument`.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::lexer::{in_nfc, split_name};
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::token::{Token, TokenKind};
use crate::rust::types::{IntKind, Word};

// The bits of `core::fmt::FormattingOptions`.
const SIGN_PLUS: u32 = 1 << 21;
const SIGN_MINUS: u32 = 1 << 22;
const ALTERNATE: u32 = 1 << 23;
const ZERO_PAD: u32 = 1 << 24;
const DEBUG_LOWER_HEX: u32 = 1 << 25;
const DEBUG_UPPER_HEX: u32 = 1 << 26;
const HAS_WIDTH: u32 = 1 << 27;
const HAS_PRECISION: u32 = 1 << 28;
const ALIGN: u32 = 29;
const PLAIN: u32 = ' ' as u32 | 3 << ALIGN;

/// The argument that a placeholder names.
#[derive(Clone, Copy)]
enum Position<'s> {
    Index(usize),
    Name(&'s str),
}

/// A width or a precision.
#[derive(Clone, Copy)]
enum Count<'s> {
    Value(u16),
    Arg(Position<'s>),
}

struct Placeholder<'s> {
    position: Position<'s>,
    /// The function of `rt::Argument` for the trait.
    constructor: &'static str,
    flags: u32,
    width: Option<Count<'s>>,
    precision: Option<Count<'s>>,
}

enum Piece<'s> {
    Text(String),
    Placeholder(Placeholder<'s>),
}

/// The part of a format string that is not parsed yet.
struct FormatString<'s> {
    rest: &'s str,
    /// The argument for the next placeholder that names none.
    next: usize,
}

type Parsed<T> = Result<T, String>;

impl<'s> FormatString<'s> {
    /// The pieces, and the number of placeholders that name no argument.
    fn pieces(source: &'s str) -> Parsed<(Vec<Piece<'s>>, usize)> {
        let mut s = FormatString {
            rest: source,
            next: 0,
        };
        let mut pieces = Vec::new();
        let mut text = String::new();
        while let Some(c) = s.peek() {
            s.rest = &s.rest[c.len_utf8()..];
            if c != '{' && c != '}' || s.eat(c) {
                text.push(c);
                continue;
            }
            if c == '}' {
                return Err("unmatched `}` found".into());
            }
            if !text.is_empty() {
                pieces.push(Piece::Text(core::mem::take(&mut text)));
            }
            pieces.push(Piece::Placeholder(s.placeholder()?));
        }
        if !text.is_empty() {
            pieces.push(Piece::Text(text));
        }
        Ok((pieces, s.next))
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn eat(&mut self, c: char) -> bool {
        let rest = self.rest.strip_prefix(c);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    /// The first characters for which `is_part` holds.
    fn take(&mut self, is_part: impl Fn(char) -> bool) -> &'s str {
        let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
        let (part, rest) = self.rest.split_at(end);
        self.rest = rest;
        part
    }

    fn integer(&mut self) -> Parsed<Option<u16>> {
        let digits = self.take(|c| c.is_ascii_digit());
        if digits.is_empty() {
            return Ok(None);
        }
        digits.parse().map(Some).map_err(|_| {
            format!(
                "integer `{digits}` does not fit into the type `u16` whose range is `0..=65535`"
            )
        })
    }

    fn word(&mut self) -> &'s str {
        let (word, rest) = split_name(self.rest);
        self.rest = rest;
        word
    }

    fn position(&mut self) -> Parsed<Option<Position<'s>>> {
        if let Some(i) = self.integer()? {
            return Ok(Some(Position::Index(i.into())));
        }
        if self.rest.starts_with("r#") {
            return Err("raw identifiers are not supported".into());
        }
        let name = self.word();
        Ok((!name.is_empty()).then_some(Position::Name(name)))
    }

    fn next_position(&mut self) -> Position<'s> {
        self.next += 1;
        Position::Index(self.next - 1)
    }

    /// An integer, or an argument and `$`.
    fn count(&mut self) -> Parsed<Option<Count<'s>>> {
        let start = self.rest;
        let value = self.integer()?;
        let position = match value {
            Some(i) => Position::Index(i.into()),
            None => Position::Name(self.word()),
        };
        if self.rest.len() < start.len() && self.eat('$') {
            return Ok(Some(Count::Arg(position)));
        }
        if value.is_none() {
            self.rest = start;
        }
        Ok(value.map(Count::Value))
    }

    /// What follows the opening brace, up to the closing one.
    fn placeholder(&mut self) -> Parsed<Placeholder<'s>> {
        let position = self.position()?;
        let mut p = Placeholder {
            position: Position::Index(0),
            constructor: "new_display",
            flags: PLAIN,
            width: None,
            precision: None,
        };
        if self.eat(':') {
            self.spec(&mut p)?;
        }
        p.position = position.unwrap_or_else(|| self.next_position());
        self.take(char::is_whitespace);
        match self.peek() {
            _ if self.eat('}') => Ok(p),
            Some(c) => Err(format!("expected `}}`, found `{}`", c.escape_debug())),
            None => Err("expected `}` but string was terminated".into()),
        }
    }

    fn spec(&mut self, p: &mut Placeholder<'s>) -> Parsed<()> {
        let mut fill = ' ';
        let mut chars = self.rest.chars();
        if let (Some(c), Some('<' | '^' | '>')) = (chars.next(), chars.next()) {
            fill = c;
            self.rest = &self.rest[c.len_utf8()..];
        }
        let align = ['<', '>', '^'].iter().position(|&c| self.eat(c));
        p.flags = fill as u32 | (align.unwrap_or(3) as u32) << ALIGN;
        if self.eat('+') {
            p.flags |= SIGN_PLUS;
        } else if self.eat('-') {
            p.flags |= SIGN_MINUS;
        }
        if self.eat('#') {
            p.flags |= ALTERNATE;
        }
        // `0$` is a width.
        if !self.rest.starts_with("0$") && self.eat('0') {
            p.flags |= ZERO_PAD;
        }
        p.width = self.count()?;
        if self.eat('.') {
            p.precision = match self.eat('*') {
                true => Some(Count::Arg(self.next_position())),
                // Without a number after the point it is 0.
                false => self.count()?.or(Some(Count::Value(0))),
            };
        }
        p.flags |= if p.width.is_some() { HAS_WIDTH } else { 0 };
        p.flags |= if p.precision.is_some() {
            HAS_PRECISION
        } else {
            0
        };
        for (debug, flag) in [("x?", DEBUG_LOWER_HEX), ("X?", DEBUG_UPPER_HEX)] {
            if let Some(rest) = self.rest.strip_prefix(debug) {
                self.rest = &self.rest[1..];
                debug_assert!(self.rest.ends_with(rest));
                p.flags |= flag;
            }
        }
        p.constructor = match self.eat('?') {
            true => "new_debug",
            false => match self.word() {
                "" => "new_display",
                "x" => "new_lower_hex",
                "X" => "new_upper_hex",
                "o" => "new_octal",
                "b" => "new_binary",
                "e" => "new_lower_exp",
                "E" => "new_upper_exp",
                "p" => "new_pointer",
                name => return Err(format!("unknown format trait `{name}`")),
            },
        };
        Ok(())
    }
}

/// The template in bytes, as described at `Template` in the library.
#[derive(Default)]
struct Template {
    bytes: Vec<u8>,
    /// The elements of the array of arguments: an argument and the constructor for it.
    elements: Vec<(usize, &'static str)>,
    /// The element for a placeholder that gives no index.
    next: usize,
}

impl Template {
    fn text(&mut self, mut text: &str) {
        while !text.is_empty() {
            let len = text.floor_char_boundary(u16::MAX.into());
            let (part, rest) = text.split_at(len);
            match len {
                0..0x80 => self.bytes.push(len as u8),
                _ => {
                    self.bytes.push(0x80);
                    self.u16(len);
                }
            }
            self.bytes.extend(part.as_bytes());
            text = rest;
        }
    }

    fn u16(&mut self, value: usize) {
        self.bytes.extend((value as u16).to_le_bytes());
    }

    fn element(&mut self, arg: usize, constructor: &'static str) -> usize {
        let element = (arg, constructor);
        let known = self.elements.iter().position(|e| *e == element);
        known.unwrap_or_else(|| {
            self.elements.push(element);
            self.elements.len() - 1
        })
    }

    /// `width` and `precision` are values, or arguments that hold them.
    fn placeholder(
        &mut self,
        p: &Placeholder<'_>,
        arg: usize,
        width: Option<Result<u16, usize>>,
        precision: Option<Result<u16, usize>>,
    ) {
        let start = self.bytes.len();
        self.bytes.push(0xC0);
        let element = self.element(arg, p.constructor);
        if p.flags != PLAIN {
            self.bytes[start] |= 1;
            self.bytes.extend(p.flags.to_le_bytes());
        }
        for (count, given, is_arg) in [(width, 2, 16), (precision, 4, 32)] {
            let (value, bits) = match count {
                None | Some(Ok(0)) => continue,
                Some(Ok(value)) => (value.into(), given),
                Some(Err(arg)) => (self.element(arg, "from_usize"), given | is_arg),
            };
            self.bytes[start] |= bits;
            self.u16(value);
        }
        if element != self.next {
            self.bytes[start] |= 8;
            self.u16(element);
        }
        self.next = element + 1;
    }
}

struct Arg {
    name: Option<String>,
    value: Expr,
    is_used: bool,
}

fn expr(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

fn path(segs: Vec<String>, span: Span) -> Expr {
    let args = PathArgs::EMPTY;
    expr(ExprKind::Path { segs, args }, span)
}

/// `::core::fmt::<name>(args)`
fn call(name: &[&str], args: Vec<Expr>, span: Span) -> Expr {
    let callee = Box::new(path(names::library(&[&["fmt"], name].concat()), span));
    expr(ExprKind::Call { callee, args }, span)
}

fn borrow(value: Expr) -> Expr {
    let span = value.span;
    let op = UnaryOp::AddrOf;
    let expr = Box::new(value);
    Expr {
        kind: ExprKind::Unary { op, expr },
        span,
    }
}

/// `super let args = init;`
fn super_let_args(init: Expr) -> Stmt {
    let span = init.span;
    let name = PatKind::Ident {
        is_mut: false,
        by_ref: false,
        name: "args".into(),
        subpat: None,
    };
    let kind = StmtKind::Let(Box::new(LetStmt {
        pat: Pat { kind: name, span },
        ty: None,
        init: Some(init),
        else_blk: None,
        is_super: true,
    }));
    Stmt { kind, span }
}

/// What `{}` prints for a string or an integer literal, which becomes a part of the text.
fn literal_text(e: &Expr, word: Word) -> Option<String> {
    match &e.kind {
        ExprKind::Unary {
            op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
            expr,
        } => literal_text(expr, word),
        ExprKind::StrLit(text) => Some(text.clone()),
        ExprKind::IntLit { value, suffix } => {
            let (_, max) = suffix.unwrap_or(IntKind::I32).fixed(word).limits();
            let value = value.get();
            (value <= max as u128).then(|| value.to_string())
        }
        _ => None,
    }
}

/// Whether borrowing `e` needs no temporary value with a destructor and runs no code.
fn is_plain(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Path { .. } => true,
        ExprKind::Field { base, .. } => is_plain(base),
        _ => false,
    }
}

impl<'a> Parser<'a> {
    /// The expansion of `format_args!(tokens)`, with a line feed at the end of the text for
    /// `format_args_nl!`.
    pub(super) fn format_args(
        &self,
        tokens: Vec<Token>,
        span: Span,
        newline: bool,
    ) -> Result<Expr, RustError> {
        let err = |span: Span, msg: String| Err(RustError::new(Phase::Macro, span, msg));
        let mut first = tokens.iter();
        let Some(first) = first.find(|t| !matches!(t.kind, TokenKind::FragOpen(_))) else {
            return err(span, "requires at least a format string argument".into());
        };
        let is_literal = matches!(first.kind, TokenKind::StrLit(_) | TokenKind::RawStrLit(..));
        // The variables in the string are those of the place of the string.
        let context = first.context;
        let mut sub = self.sub_parser(tokens);
        let format = sub.parse_expr()?;
        let at = format.span;
        let ExprKind::StrLit(mut source) = format.kind else {
            return err(at, "format argument must be a string literal".into());
        };
        if newline {
            source.push('\n');
        }
        let mut args = sub.format_arguments()?;
        let explicit = args.len();
        let word = Word::of(self.env.cfg.target);
        let literals = args.iter().map(|a| literal_text(&a.value, word));
        let literals: Vec<_> = literals.collect();

        let (pieces, unnamed) = match FormatString::pieces(&source) {
            Ok(pieces) => pieces,
            Err(msg) => return err(at, format!("invalid format string: {msg}")),
        };
        let mut find = |position: Position<'_>| match position {
            Position::Index(i) if i < explicit => {
                args[i].is_used = true;
                Ok(i)
            }
            Position::Index(i) => {
                let given = match explicit {
                    0 => String::from("no arguments were given"),
                    1 => String::from("there is 1 argument"),
                    n => format!("there are {n} arguments"),
                };
                let msg = match unnamed {
                    _ if i >= unnamed => {
                        format!("invalid reference to positional argument {i} ({given})")
                    }
                    1 => format!("1 positional argument in format string, but {given}"),
                    n => format!("{n} positional arguments in format string, but {given}"),
                };
                Err(RustError::new(Phase::Macro, at, msg))
            }
            Position::Name(source_name) => {
                let name = &*in_nfc(source_name);
                let known = args.iter().position(|a| a.name.as_deref() == Some(name));
                if known.is_none() && !is_literal {
                    let msg = format!(
                        "there is no argument named `{name}`; a format string that comes from \
                         a macro cannot capture variables"
                    );
                    return Err(RustError::new(Phase::Macro, at, msg));
                }
                let i = known.unwrap_or(args.len());
                if known.is_none() {
                    let offset = source_name.as_ptr() as usize - source.as_ptr() as usize;
                    let place = self.env.sources.in_literal(at, offset, source_name);
                    args.push(Arg {
                        name: Some(name.into()),
                        value: path(vec![self.variable(name, context)], place),
                        is_used: true,
                    });
                }
                args[i].is_used = true;
                Ok(i)
            }
        };
        let mut template = Template::default();
        let mut text = String::new();
        for piece in &pieces {
            let p = match piece {
                Piece::Text(t) => {
                    text.push_str(t);
                    continue;
                }
                Piece::Placeholder(p) => p,
            };
            let mut count = |c: Option<Count<'_>>| match c {
                None => Ok(None),
                Some(Count::Value(v)) => Ok(Some(Ok(v))),
                Some(Count::Arg(position)) => find(position).map(|i| Some(Err(i))),
            };
            let (width, precision) = (count(p.width)?, count(p.precision)?);
            let arg = find(p.position)?;
            let is_plain = p.constructor == "new_display" && p.flags == PLAIN;
            if is_plain
                && width.is_none()
                && precision.is_none()
                && let Some(Some(value)) = literals.get(arg)
            {
                text.push_str(value);
                continue;
            }
            template.text(&core::mem::take(&mut text));
            template.placeholder(p, arg, width, precision);
        }
        if let Some(arg) = args.iter().find(|a| !a.is_used) {
            let what = if arg.name.is_some() { "named " } else { "" };
            return err(arg.value.span, format!("{what}argument never used"));
        }
        if template.elements.is_empty() {
            let text = expr(ExprKind::StrLit(text), at);
            return Ok(call(&["Arguments", "from_str"], vec![text], span));
        }
        if template.elements.len() > u16::MAX.into() {
            return err(span, "too many format arguments".into());
        }
        template.text(&text);
        template.bytes.push(0);
        Ok(arguments(template, args, span))
    }

    /// The arguments after the format string.
    fn format_arguments(&mut self) -> Result<Vec<Arg>, RustError> {
        let err = |span: Span, msg: String| Err(RustError::new(Phase::Macro, span, msg));
        let mut args: Vec<Arg> = Vec::new();
        while !self.at_eof() {
            self.expect(&TokenKind::Comma)?;
            if self.at_eof() {
                break;
            }
            let start = self.cur().span;
            let name = match &self.cur().kind {
                _ if self.peek(1).kind != TokenKind::Eq => None,
                TokenKind::Ident(n) => Some(String::from(n)),
                TokenKind::Kw(k) => Some(String::from(k.as_str())),
                _ => None,
            };
            if name.is_some() {
                self.advance();
                self.advance();
                if args.iter().any(|a| a.name == name) {
                    let name = name.unwrap_or_default();
                    return err(start, format!("duplicate argument named `{name}`"));
                }
            } else if args.last().is_some_and(|a| a.name.is_some()) {
                let msg = "positional arguments cannot follow named arguments";
                return err(start, msg.into());
            }
            let value = self.parse_expr()?;
            args.push(Arg {
                name,
                value,
                is_used: false,
            });
        }
        Ok(args)
    }
}

/// The value of `format_args!` for the template and the arguments.
fn arguments(template: Template, args: Vec<Arg>, span: Span) -> Expr {
    let argument = |constructor: &str, value: Expr| {
        let at = value.span;
        call(&["rt", "Argument", constructor], vec![value], at)
    };
    let mut stmts = Vec::new();
    // The arguments are evaluated once and in order. Those that are just borrowed need no
    // tuple that keeps their temporaries.
    let elements = if args.iter().all(|a| is_plain(&a.value)) {
        let elements = template.elements.iter();
        let value = |&(arg, new): &(usize, _)| argument(new, borrow(args[arg].value.clone()));
        elements.map(value).collect()
    } else {
        // An error about an argument is at its place.
        let places: Vec<Span> = args.iter().map(|a| a.value.span).collect();
        let values = args.into_iter().map(|a| borrow(a.value)).collect();
        stmts.push(super_let_args(expr(ExprKind::Tuple(values), span)));
        let elements = template.elements.iter();
        let value = |&(arg, new): &(usize, _)| {
            let base = Box::new(path(vec!["args".into()], span));
            let field = FieldName::Index(arg as u32);
            argument(new, expr(ExprKind::Field { base, field }, places[arg]))
        };
        elements.map(value).collect()
    };
    stmts.push(super_let_args(expr(ExprKind::Array(elements), span)));
    let bytes = expr(ExprKind::ByteStrLit(template.bytes), span);
    let args = borrow(path(vec!["args".into()], span));
    let block = |is_unsafe, stmts, value| {
        let block = Box::new(Block {
            attrs: ThinVec::new(),
            stmts,
            tail: Some(Box::new(value)),
            items: None,
            span,
        });
        let label = None;
        let kind = ExprKind::Block {
            label,
            is_unsafe,
            block,
        };
        expr(kind, span)
    };
    let value = call(&["Arguments", "new"], vec![bytes, args], span);
    block(false, stmts, block(true, Vec::new(), value))
}
