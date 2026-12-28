//! The exchange with the program that runs the procedural macros of a crate. The module
//! `proc_macro::bridge` of the bundled library is the other end and describes the messages.

use alloc::borrow::Cow;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::stringify::stringify;
use super::{CallSite, Next, Parser};
use crate::rust::ast::{Expr, ExprKind, UnaryOp};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::{Context, Expansion, MacroId};
use crate::rust::lexer;
use crate::rust::lexer::in_nfc;
use crate::rust::span::{Edition, Span};
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};

/// The messages of the program, in the order of their numbers.
const MESSAGES: [(&str, Message); 21] = [
    ("DONE", Message::Done),
    ("LEX", Message::Lex),
    ("LEX_LITERAL", Message::LexLiteral),
    ("PRINT", Message::Print),
    ("EXPAND", Message::Expand),
    ("NORMALIZE", Message::Normalize),
    ("REPORT", Message::Report),
    ("JOIN", Message::Join),
    ("RESOLVED_AT", Message::ResolvedAt),
    ("SAME_SPAN", Message::SameSpan),
    ("SUBSPAN", Message::Subspan),
    ("PARENT", Message::Parent),
    ("SOURCE", Message::Source),
    ("START", Message::Start),
    ("END", Message::End),
    ("BYTE_RANGE", Message::ByteRange),
    ("LINE_COLUMN", Message::LineColumn),
    ("FILE", Message::File),
    ("LOCAL_FILE", Message::LocalFile),
    ("SOURCE_TEXT", Message::SourceText),
    ("DEBUG_SPAN", Message::DebugSpan),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    Done,
    Lex,
    LexLiteral,
    Print,
    Expand,
    Normalize,
    Report,
    Join,
    ResolvedAt,
    SameSpan,
    Subspan,
    Parent,
    Source,
    Start,
    End,
    ByteRange,
    LineColumn,
    File,
    LocalFile,
    SourceText,
    DebugSpan,
}

const GROUP: u8 = 1;
const PUNCT: u8 = 2;
const IDENT: u8 = 3;
const LITERAL: u8 = 4;
const TOUCHES: u8 = 8;
const FLAG: u8 = 16;

/// The number of the place of the invocation. The next one is the same place in a context of
/// its own, for `Span::mixed_site`.
const CALL_SITE: u32 = 0;

type Place = (Span, Context);
type Res<T> = Result<T, String>;

/// One expansion of a procedural macro.
pub(super) struct Exchange<'p, 'a> {
    parser: &'p Parser<'a>,
    /// What the numbers of places stand for.
    places: Vec<Place>,
    /// The expansion, once the program has sent it.
    expansion: Option<Res<Vec<Token>>>,
    /// What the macro got if that has fragments, and the same as the program sees it.
    input: Option<(Vec<Token>, Vec<Token>)>,
}

impl<'p, 'a> Exchange<'p, 'a> {
    pub fn new(parser: &'p Parser<'a>, site: CallSite) -> Self {
        let mut contexts = parser.env.contexts.borrow_mut();
        let krate = parser.env.crate_id();
        let own = Expansion::new(&mut contexts, MacroId::fresh(), &krate, None).mark(site.context);
        let (call, mixed) = ((site.span, site.context), (site.span, own));
        Self {
            parser,
            places: alloc::vec![call, mixed, mixed],
            expansion: None,
            input: None,
        }
    }

    /// The first message, for the function `name`. `item` is what an attribute applies to.
    pub fn request(&mut self, name: &str, args: &[Token], item: &[Token]) -> Vec<u8> {
        let mut out = Writer(Vec::new());
        out.text(name);
        self.stream(args, None, &mut out);
        self.stream(item, None, &mut out);
        let input = if item.is_empty() { args } else { item };
        let is_border =
            |t: &Token| matches!(t.kind, TokenKind::FragOpen(_) | TokenKind::FragClose(_));
        if input.iter().any(is_border) {
            let plain = input.iter().filter(|t| !is_border(t)).cloned().collect();
            self.input = Some((input.to_vec(), plain));
        }
        out.0
    }

    pub fn reply(&mut self, message: &[u8]) -> Next {
        let mut reader = Reader(message);
        let kind = reader
            .byte()
            .ok()
            .and_then(|n| MESSAGES.get(usize::from(n)));
        let mut out = Writer(Vec::new());
        let answered = match kind {
            Some((_, Message::Done)) => {
                self.expansion = Some(self.tokens(&mut reader));
                return Next::Done;
            }
            Some((_, kind)) => self.answer(*kind, &mut reader, &mut out),
            None => Err("a message of an unknown kind".into()),
        };
        match answered {
            Ok(()) => Next::Answer(out.0),
            Err(why) => {
                self.expansion = Some(Err(why));
                Next::Stop
            }
        }
    }

    pub fn finish(self) -> Res<Vec<Token>> {
        let missing = || Err("it ended without an expansion".into());
        let mut made = self.expansion.unwrap_or_else(missing)?;
        // Fragments that come back with everything around them stay what they are.
        if let Some((input, plain)) = self.input {
            let is_same =
                |a: &Token, b: &Token| (&a.kind, a.span, a.context) == (&b.kind, b.span, b.context);
            let is_it = |run: &[Token]| run.iter().zip(&plain).all(|(a, b)| is_same(a, b));
            if let Some(at) = made.windows(plain.len().max(1)).position(is_it) {
                made.splice(at..at + plain.len(), input);
            }
        }
        Ok(made)
    }

    fn answer(&mut self, kind: Message, message: &mut Reader<'_>, out: &mut Writer) -> Res<()> {
        let result = |found: Res<&str>, out: &mut Writer| {
            out.0.push(u8::from(found.is_ok()));
            out.text(found.as_ref().map_or_else(|why| why.as_str(), |text| text));
        };
        match kind {
            Message::Done => {}
            // The edition is that of the macro.
            Message::Lex => match lex(message.text()?, self.places[0].0.edition()) {
                Ok(tokens) => {
                    out.0.push(1);
                    self.stream(&tokens, Some(CALL_SITE), out);
                }
                Err(why) => result(Err(why), out),
            },
            Message::LexLiteral => result(check_literal(message.text()?).map(|()| ""), out),
            Message::Print => {
                // A group without delimiters is printed like a fragment.
                let group = FragGroup::Item;
                let ends = (TokenKind::FragOpen(group), TokenKind::FragClose(group));
                let place = |number| self.places.get(number as usize).copied();
                let tokens = message.tokens(&place, Some(&ends))?;
                out.text(&stringify(&tokens));
            }
            Message::Expand => {
                let tokens = self.tokens(message)?;
                match self.literal(tokens) {
                    Some(tokens) => {
                        out.0.push(1);
                        self.stream(&tokens, None, out);
                    }
                    None => out.0.push(0),
                }
            }
            Message::Normalize => {
                let name = message.text()?;
                let is_name = ra_ap_rustc_lexer::is_ident(name);
                let name = is_name.then(|| in_nfc(name));
                result(name.as_deref().ok_or_else(String::new), out);
            }
            Message::Report => self.report(message)?,
            Message::Join => {
                let ((a, context), (b, _)) = (self.place(message)?, self.place(message)?);
                let source =
                    |span: Span| self.parser.env.sources.find(span.start()).map(|(i, _)| i);
                let joined = (source(a) == source(b)).then(|| (a.merge(b), context));
                self.optional_place(joined, out);
            }
            Message::ResolvedAt => {
                // The edition belongs to the context.
                let ((span, _), (other, context)) = (self.place(message)?, self.place(message)?);
                let span = span.in_edition(other.edition());
                self.optional_place(Some((span, context)), out);
            }
            Message::SameSpan => {
                let (a, b) = (self.place(message)?, self.place(message)?);
                self.optional_place((a == b).then_some(a), out);
            }
            Message::Subspan => {
                let (span, context) = self.place(message)?;
                let (start, end) = (message.number()?, message.number()?);
                let len = span.size() as u32;
                let end = if end == u32::MAX { len } else { end };
                let part = (start < end && end <= len)
                    .then(|| (span.part(start as usize, end as usize), context));
                self.optional_place(part, out);
            }
            Message::Parent => self.optional_place(None, out),
            Message::Source => {
                let place = self.place(message)?;
                self.optional_place(Some(place), out);
            }
            Message::Start | Message::End => {
                let (span, context) = self.place(message)?;
                let at = match kind {
                    Message::Start => 0,
                    _ => span.size(),
                };
                self.optional_place(Some((span.part(at, at), context)), out);
            }
            Message::ByteRange => {
                let (span, _) = self.place(message)?;
                let found = self.parser.env.sources.find(span.start());
                let start = found.map_or(span.start(), |(_, source)| source.start);
                out.number(span.start() - start);
                out.number(span.end().saturating_sub(start));
            }
            Message::LineColumn => {
                let (span, _) = self.place(message)?;
                let found = self.parser.env.sources.find(span.start());
                let at = found.map(|(_, source)| source.line_col(span.start()));
                out.number(at.as_ref().map_or(1, |at| at.line));
                out.number(at.map_or(1, |at| at.col));
            }
            Message::File | Message::LocalFile | Message::SourceText => {
                let (span, _) = self.place(message)?;
                let found = self.parser.env.sources.find(span.start());
                let text = found.as_ref().and_then(|(_, source)| match kind {
                    Message::File => Some(source.name.as_str()),
                    Message::LocalFile => {
                        Some(source.name.as_str()).filter(|n| !n.starts_with('<'))
                    }
                    _ => {
                        let at = |pos: u32| pos.checked_sub(source.start).map(|n| n as usize);
                        source.text.get(at(span.start())?..at(span.end())?)
                    }
                });
                result(text.ok_or_else(String::new), out);
            }
            Message::DebugSpan => {
                let (span, context) = self.place(message)?;
                let text = format!("{context:?} bytes({}..{})", span.start(), span.end());
                result(Ok(&text), out);
            }
        }
        Ok(())
    }

    fn place(&self, message: &mut Reader<'_>) -> Res<Place> {
        let number = message.number()? as usize;
        let place = self.places.get(number).copied();
        place.ok_or_else(|| "a message with an unknown place".into())
    }

    fn number_of(&mut self, place: Place) -> u32 {
        self.places.push(place);
        self.places.len() as u32 - 1
    }

    fn optional_place(&mut self, place: Option<Place>, out: &mut Writer) {
        out.0.push(u8::from(place.is_some()));
        if let Some(place) = place {
            let number = self.number_of(place);
            out.number(number);
        }
    }

    /// A diagnostic. Its children are a part of its message.
    fn report(&mut self, message: &mut Reader<'_>) -> Res<()> {
        let mut part = || {
            let (level, text) = (message.number()?, String::from(message.text()?));
            let mut first = None;
            for _ in 0..message.number()? {
                first = first.or(Some(self.place(message)?.0));
            }
            Ok::<_, String>((level, text, first))
        };
        let (level, mut text, span) = part()?;
        let mut rest = Reader(message.0);
        for _ in 0..rest.number()? {
            let (level, note) = (rest.number()?, rest.text()?);
            let name = ["error", "warning", "note", "help"].get(level as usize);
            text += &format!("\n{}: {note}", name.unwrap_or(&"note"));
            for _ in 0..rest.number()? {
                self.place(&mut rest)?;
            }
        }
        // TODO: the frontend has no warnings.
        if level == 0 {
            let span = span.unwrap_or(self.places[CALL_SITE as usize].0);
            let error = RustError::new(Phase::Macro, span, text);
            self.parser.env.errors.borrow_mut().push(error);
        }
        Ok(())
    }

    /// The literal that an expression is after the expansion of its macros.
    fn literal(&self, tokens: Vec<Token>) -> Option<Vec<Token>> {
        let mut sub = self.parser.expansion(tokens, &[]);
        let expr = sub.parse_expr().ok().filter(|_| sub.at_eof())?;
        let of = |expr: &Expr| {
            let kind = match &expr.kind {
                ExprKind::IntLit { value, suffix } => TokenKind::IntLit {
                    value: value.get(),
                    suffix: *suffix,
                    is_plain: true,
                },
                ExprKind::FloatLit(lit) => TokenKind::FloatLit {
                    value: lit.value,
                    suffix: lit.suffix,
                    raw: lit.raw.clone(),
                },
                ExprKind::BoolLit(true) => TokenKind::Kw(Kw::True),
                ExprKind::BoolLit(false) => TokenKind::Kw(Kw::False),
                ExprKind::CharLit(c) => TokenKind::CharLit(*c),
                ExprKind::ByteLit(b) => TokenKind::ByteLit(*b),
                ExprKind::StrLit(text) => TokenKind::StrLit(text.clone()),
                ExprKind::ByteStrLit(bytes) => TokenKind::ByteStrLit(bytes.clone()),
                ExprKind::CStrLit(bytes) => TokenKind::CStrLit(bytes.clone()),
                _ => return None,
            };
            Some(Token::new(kind, expr.span))
        };
        match &expr.kind {
            ExprKind::Unary { op, expr } if *op == UnaryOp::Neg => {
                let is_number =
                    matches!(expr.kind, ExprKind::IntLit { .. } | ExprKind::FloatLit(_));
                let minus = Token::new(TokenKind::Minus, expr.span);
                is_number
                    .then(|| Some(alloc::vec![minus, of(expr)?]))
                    .flatten()
            }
            _ => Some(alloc::vec![of(&expr)?]),
        }
    }

    /// Writes tokens. All of them have the place `fixed`, if there is one.
    fn stream(&mut self, tokens: &[Token], fixed: Option<u32>, out: &mut Writer) {
        let number = &mut |place| fixed.unwrap_or_else(|| self.number_of(place));
        out.tokens(&single_groups(tokens), number);
    }

    fn tokens(&self, message: &mut Reader<'_>) -> Res<Vec<Token>> {
        message.tokens(&|number| self.places.get(number as usize).copied(), None)
    }
}

/// How the next character can go on after what has been read.
enum Last {
    /// Not at all.
    Whole,
    /// After punctuation that is joined with it.
    Joint,
    /// With the name of a lifetime.
    Quote,
}

fn punct(ch: u8) -> Option<TokenKind> {
    Some(match ch {
        b'=' => TokenKind::Eq,
        b'<' => TokenKind::Lt,
        b'>' => TokenKind::Gt,
        b'!' => TokenKind::Bang,
        b'~' => TokenKind::Tilde,
        b'+' => TokenKind::Plus,
        b'-' => TokenKind::Minus,
        b'*' => TokenKind::Star,
        b'/' => TokenKind::Slash,
        b'%' => TokenKind::Percent,
        b'^' => TokenKind::Caret,
        b'&' => TokenKind::And,
        b'|' => TokenKind::Or,
        b'@' => TokenKind::At,
        b'.' => TokenKind::Dot,
        b',' => TokenKind::Comma,
        b';' => TokenKind::Semi,
        b':' => TokenKind::Colon,
        b'#' => TokenKind::Pound,
        b'$' => TokenKind::Dollar,
        b'?' => TokenKind::Question,
        _ => return None,
    })
}

fn is_punct(kind: &TokenKind) -> bool {
    let is_other = kind.is_literal()
        || kind.is_open_delim().is_some()
        || kind.is_close_delim().is_some()
        || matches!(
            kind,
            TokenKind::Kw(_)
                | TokenKind::Ident(_)
                | TokenKind::Lifetime(_)
                | TokenKind::FragOpen(_)
                | TokenKind::FragClose(_)
                | TokenKind::Eof
        );
    !is_other
}

/// `tokens` with one pair of borders around a fragment that consists of another one.
fn single_groups(tokens: &[Token]) -> Cow<'_, [Token]> {
    let is_open = |i: usize| matches!(tokens[i].kind, TokenKind::FragOpen(_));
    let mut inner = (1..tokens.len()).filter(|&i| is_open(i - 1) && is_open(i));
    if inner.next().is_none() {
        return Cow::Borrowed(tokens);
    }
    let (mut open, mut doubled) = (Vec::new(), BTreeSet::new());
    // The start of the fragment that ends before the current token.
    let mut last = None;
    for (i, token) in tokens.iter().enumerate() {
        let before = last.take();
        match token.kind {
            TokenKind::FragOpen(_) => open.push(i),
            TokenKind::FragClose(_) => {
                let start = open.pop();
                if start.is_some() && before == start.map(|start| start + 1) {
                    doubled.extend(start.into_iter().chain([i]));
                }
                last = start;
            }
            _ => {}
        }
    }
    let kept = tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| !doubled.contains(i));
    Cow::Owned(kept.map(|(_, t)| t.clone()).collect())
}

/// The delimiters of a group, unless it has none.
fn delimiters(number: u8) -> Option<(TokenKind, TokenKind)> {
    match number {
        0 => Some((TokenKind::LParen, TokenKind::RParen)),
        1 => Some((TokenKind::LBracket, TokenKind::RBracket)),
        2 => Some((TokenKind::LBrace, TokenKind::RBrace)),
        _ => None,
    }
}

/// The tokens of a text whose delimiters match.
fn lex(text: &str, edition: Edition) -> Res<Vec<Token>> {
    let first = |mut errors: Vec<RustError>| errors.swap_remove(0).message;
    let mut tokens = lexer::lex_text(text, edition).map_err(first)?;
    tokens.retain(|t| t.kind != TokenKind::Eof);
    let mut open: Vec<Delim> = Vec::new();
    for token in &tokens {
        if let Some(delim) = token.kind.is_open_delim() {
            open.push(delim);
        } else if let Some(delim) = token.kind.is_close_delim() {
            let what = match open.pop() {
                Some(expected) if expected == delim => continue,
                Some(_) => "mismatched",
                None => "unexpected",
            };
            let close = token.kind.to_source_string();
            return Err(format!("{what} closing delimiter: `{close}`"));
        }
    }
    match open.is_empty() {
        true => Ok(tokens),
        false => Err("this file contains an unclosed delimiter".into()),
    }
}

/// Checks that a text is a literal, or a number after `-`, and nothing else.
fn check_literal(text: &str) -> Res<()> {
    let tokens = lex(text, Edition::E2024)?;
    let (is_negative, rest) = match &tokens[..] {
        [minus, rest @ ..] if minus.kind == TokenKind::Minus => (true, rest),
        tokens => (false, tokens),
    };
    let (Some(literal), Some(first)) =
        (rest.first().filter(|t| t.kind.is_literal()), tokens.first())
    else {
        return Err("not a literal".into());
    };
    if (literal.span.end() - first.span.start()) as usize != text.len() {
        return Err("comment or whitespace around literal".into());
    }
    if is_negative && first.span.end() != literal.span.start() {
        return Err("comment or whitespace after minus".into());
    }
    if is_negative && !TokenKind::is_number(&literal.kind) {
        return Err("non-numeric literal may not be negated".into());
    }
    Ok(())
}

struct Writer(Vec<u8>);

impl Writer {
    fn number(&mut self, mut n: u32) {
        while n > 127 {
            self.0.push((n & 127) as u8 | 128);
            n >>= 7;
        }
        self.0.push(n as u8);
    }

    fn text(&mut self, text: &str) {
        self.number(text.len() as u32);
        self.0.extend_from_slice(text.as_bytes());
    }

    /// Writes a stream of tokens; `number` gives their places numbers.
    fn tokens(&mut self, tokens: &[Token], number: &mut dyn FnMut(Place) -> u32) {
        let mut open = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            let place = (token.span, token.context);
            let touches = if token.is_joint { TOUCHES } else { 0 };
            let delimiter = match token.kind {
                TokenKind::Eof => continue,
                TokenKind::LParen => Some(0),
                TokenKind::LBracket => Some(1),
                TokenKind::LBrace => Some(2),
                TokenKind::FragOpen(_) => Some(3),
                _ => None,
            };
            if let Some(delimiter) = delimiter {
                open.push(token.span);
                self.0.extend([GROUP | touches, delimiter]);
                self.number(number(place));
                continue;
            }
            match &token.kind {
                TokenKind::RParen
                | TokenKind::RBracket
                | TokenKind::RBrace
                | TokenKind::FragClose(_) => {
                    self.0.extend([0, touches]);
                    self.number(number(place));
                    let entire = open.pop().map_or(token.span, |span| span.merge(token.span));
                    let entire = (entire, token.context);
                    self.number(number(entire));
                }
                TokenKind::Ident(name) => {
                    let raw = if token.is_raw { FLAG } else { 0 };
                    self.0.push(IDENT | raw | touches);
                    self.text(name);
                    self.number(number(place));
                }
                TokenKind::Kw(kw) => {
                    self.0.push(IDENT | touches);
                    self.text(kw.as_str());
                    self.number(number(place));
                }
                TokenKind::Lifetime(name) => {
                    let number = number(place);
                    self.0.extend([PUNCT | FLAG, b'\'']);
                    self.number(number);
                    self.0.push(IDENT | touches);
                    self.text(name);
                    self.number(number);
                }
                kind if is_punct(kind) => {
                    let text = token.to_source_string();
                    let next = tokens.get(i + 1).is_some_and(|t| is_punct(&t.kind));
                    let is_whole = token.span.size() == text.len();
                    for (k, ch) in text.bytes().enumerate() {
                        let is_last = k + 1 == text.len();
                        let joint = if !is_last || token.is_joint && next {
                            FLAG
                        } else {
                            0
                        };
                        let touches = if is_last { touches } else { 0 };
                        let span = match is_whole {
                            true => token.span.part(k, k + 1),
                            false => token.span,
                        };
                        self.0.extend([PUNCT | joint | touches, ch]);
                        let place = (span, token.context);
                        self.number(number(place));
                    }
                }
                _ => {
                    self.0.push(LITERAL | touches);
                    self.text(&token.to_source_string());
                    self.number(number(place));
                }
            }
        }
        self.0.push(0);
    }
}

struct Reader<'m>(&'m [u8]);

impl<'m> Reader<'m> {
    fn byte(&mut self) -> Res<u8> {
        let (first, rest) = self.0.split_first().ok_or("a message ends early")?;
        self.0 = rest;
        Ok(*first)
    }

    fn number(&mut self) -> Res<u32> {
        let mut n = 0u32;
        for shift in (0..32).step_by(7) {
            let byte = self.byte()?;
            n |= u32::from(byte & 127) << shift;
            if byte < 128 {
                return Ok(n);
            }
        }
        Err("a message with a number that is too large".into())
    }

    fn text(&mut self) -> Res<&'m str> {
        let len = self.number()? as usize;
        let (text, rest) = self.0.split_at_checked(len).ok_or("a message ends early")?;
        self.0 = rest;
        core::str::from_utf8(text).map_err(|_| "a message with invalid text".into())
    }

    /// Reads a stream of tokens. A group without delimiters is dropped unless `bare` has tokens
    /// for its ends.
    fn tokens(
        &mut self,
        place: &dyn Fn(u32) -> Option<Place>,
        bare: Option<&(TokenKind, TokenKind)>,
    ) -> Res<Vec<Token>> {
        let place = |number: u32| place(number).ok_or("a message with an unknown place");
        let mut out: Vec<Token> = Vec::new();
        let mut open = Vec::new();
        let mut last = Last::Whole;
        loop {
            let tag = self.byte()?;
            let before = core::mem::replace(&mut last, Last::Whole);
            if matches!(before, Last::Quote) && tag & 7 != IDENT {
                return Err("`'` without the name of a lifetime".into());
            }
            let is_joint = tag & TOUCHES != 0;
            let token = |kind, (span, context): Place, is_joint| Token {
                context,
                is_joint,
                ..Token::new(kind, span)
            };
            match tag & 7 {
                0 => {
                    let Some(delimiter) = open.pop() else {
                        return Ok(out);
                    };
                    let is_joint = self.byte()? != 0;
                    let (close_at, _) = (place(self.number()?)?, place(self.number()?)?);
                    let ends = delimiters(delimiter).or_else(|| bare.cloned());
                    let close = ends.map(|(_, close)| close);
                    out.extend(close.map(|kind| token(kind, close_at, is_joint)));
                }
                GROUP => {
                    let delimiter = self.byte()?;
                    let place = place(self.number()?)?;
                    open.push(delimiter);
                    let ends = delimiters(delimiter).or_else(|| bare.cloned());
                    let first = ends.map(|(open, _)| open);
                    out.extend(first.map(|kind| token(kind, place, is_joint)));
                }
                PUNCT => {
                    let (ch, place) = (self.byte()?, place(self.number()?)?);
                    if ch == b'\'' {
                        last = Last::Quote;
                        continue;
                    }
                    let kind = punct(ch).ok_or("an unknown punctuation character")?;
                    let is_joint = is_joint || tag & FLAG != 0;
                    if tag & FLAG != 0 {
                        last = Last::Joint;
                    }
                    if matches!(before, Last::Joint)
                        && let Some(previous) = out.last_mut()
                        && let Some(glued) = previous.kind.glue(&kind)
                    {
                        previous.kind = glued;
                        previous.span = previous.span.merge(place.0);
                        previous.is_joint = is_joint;
                    } else {
                        out.push(token(kind, place, is_joint));
                    }
                }
                IDENT => {
                    let name = self.text()?;
                    let place = place(self.number()?)?;
                    let is_raw = tag & FLAG != 0;
                    if matches!(before, Last::Quote) {
                        out.push(token(TokenKind::Lifetime(name.into()), place, is_joint));
                        continue;
                    }
                    let kind = match Kw::parse(name) {
                        Some(kw) if !is_raw => TokenKind::Kw(kw),
                        _ => TokenKind::Ident(name.into()),
                    };
                    out.push(Token {
                        is_raw,
                        ..token(kind, place, is_joint)
                    });
                }
                _ => {
                    let text = self.text()?;
                    let place = place(self.number()?)?;
                    let (is_negative, text) = match text.strip_prefix('-') {
                        Some(rest) => (true, rest),
                        None => (false, text),
                    };
                    if is_negative {
                        out.push(token(TokenKind::Minus, place, true));
                    }
                    let lexed = lex(text, Edition::E2024)?;
                    let [literal] = &lexed[..] else {
                        return Err(format!("`{text}` is not a literal"));
                    };
                    out.push(Token {
                        span: place.0,
                        context: place.1,
                        is_joint,
                        ..literal.clone()
                    });
                }
            }
        }
    }
}

/// The program's end for tests.
#[cfg(test)]
pub(super) mod program {
    use super::*;

    /// The function, the arguments, and the item of a request. Marks enclose the groups without
    /// delimiters.
    pub fn read(request: &[u8]) -> (String, String, String) {
        let mut request = Reader(request);
        let name = request.text().unwrap().into();
        let bare = ["\u{ab}", "\u{bb}"].map(|mark| TokenKind::Ident(mark.into()));
        let [open, close] = bare;
        let mut text = || {
            let place = |_| Some((Span::DUMMY, Context::default()));
            let tokens = request.tokens(&place, Some(&(open.clone(), close.clone())));
            let mut out = String::new();
            let mut is_joint = false;
            for token in tokens.unwrap() {
                if !out.is_empty() && !(is_joint && is_punct(&token.kind)) {
                    out.push(' ');
                }
                out += &token.to_source_string();
                is_joint = token.is_joint && is_punct(&token.kind);
            }
            out
        };
        (name, text(), text())
    }

    /// The last message with these tokens.
    pub fn done(text: &str) -> Vec<u8> {
        let mut out = Writer(alloc::vec![0]);
        out.tokens(&lex(text, Edition::E2024).unwrap(), &mut |_| CALL_SITE);
        out.0
    }

    /// The last message with the arguments of a request.
    pub fn same(request: &[u8]) -> Vec<u8> {
        let mut rest = Reader(request);
        rest.text().unwrap();
        let start = rest.0;
        rest.tokens(&|_| Some((Span::DUMMY, Context::default())), None)
            .unwrap();
        let args = &start[..start.len() - rest.0.len()];
        [&[0], args].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rust::library_files;
    use crate::rust::parser::NESTED_REQUEST;

    /// The library and the compiler give the messages the same numbers.
    #[test]
    fn both_ends_have_the_same_messages() {
        let (_, text) = library_files()
            .find(|(name, _)| *name == "std/proc_macro.rs")
            .unwrap();
        let numbers = text.lines().filter_map(|line| {
            let line = line.trim().strip_prefix("pub(super) const ")?;
            let (name, value) = line.split_once(": u8 = ")?;
            Some((name, value.strip_suffix(';')?.parse::<usize>().ok()?))
        });
        let (nested, messages): (Vec<(&str, usize)>, Vec<_>) =
            numbers.partition(|(name, _)| *name == "NESTED");
        assert_eq!(nested, [("NESTED", usize::from(NESTED_REQUEST))]);
        let ours = MESSAGES.iter().enumerate().map(|(i, (name, _))| (*name, i));
        assert_eq!(messages, ours.collect::<Vec<_>>());
        for (i, (_, message)) in MESSAGES.iter().enumerate() {
            assert_eq!(*message as usize, i);
        }
    }

    #[test]
    fn literals_from_text() {
        let accepted = [
            "1",
            "-1",
            "1.5e3f32",
            "-0x1fu8",
            "\"a b\"",
            "'\\''",
            "br#\"x\"#",
            "c\"x\"",
        ];
        for text in accepted {
            assert_eq!(check_literal(text), Ok(()), "{text}");
        }
        let rejected = [
            ("", "not a literal"),
            ("true", "not a literal"),
            ("-", "not a literal"),
            (" 1", "comment or whitespace around literal"),
            ("1 2", "comment or whitespace around literal"),
            ("- 1", "comment or whitespace after minus"),
            ("-'a'", "non-numeric literal may not be negated"),
            ("(", "this file contains an unclosed delimiter"),
            ("(]", "mismatched closing delimiter: `]`"),
            (")", "unexpected closing delimiter: `)`"),
        ];
        for (text, why) in rejected {
            assert_eq!(check_literal(text), Err(why.into()), "{text}");
        }
    }
}
