//! The macros of the standard library that the compiler implements: their value depends on the
//! place of the invocation, on the configuration, or on files and variables, or they stand for
//! syntax of their own.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use super::stringify::stringify;
use crate::rust::ast::*;
use crate::rust::detection::{self, Answer};
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::token::{IntSuffix, Kw, Token, TokenKind};

impl Parser<'_> {
    /// The tokens of the first arm of `cfg_select!` whose predicate holds.
    pub(super) fn eval_cfg_select(
        &self,
        args: Vec<Token>,
        span: Span,
    ) -> Result<Vec<Token>, RustError> {
        let mut sub = self.sub_parser(args);
        // The parse of an arm only finds its end.
        sub.leave_program(true);
        while !sub.at_eof() {
            let is_selected = if matches!(&sub.cur().kind, TokenKind::Ident(s) if s == "_") {
                sub.advance();
                true
            } else {
                self.predicate(&mut sub, "cfg_select")?
            };
            sub.expect(&TokenKind::FatArrow)?;
            let (tokens, is_complete) = if sub.at(&TokenKind::LBrace) {
                (sub.parse_delim_group()?.1, true)
            } else {
                let start = sub.cursor.mark();
                let is_complete = sub.skip_stmt_expr()?;
                (sub.cursor.since(start).into_owned(), is_complete)
            };
            if is_selected {
                return Ok(tokens);
            }
            if !sub.eat(&TokenKind::Comma) && !is_complete && !sub.at_eof() {
                sub.expect(&TokenKind::Comma)?;
            }
        }
        let message = "none of the predicates in this `cfg_select` evaluated to true";
        Err(RustError::new(Phase::Macro, span, message))
    }

    /// Whether the predicate that `sub` is at holds, for the macro `name`.
    fn predicate(&self, sub: &mut Parser<'_>, name: &str) -> Result<bool, RustError> {
        let (span, context) = (sub.cur().span, sub.cur().context);
        let predicate = sub.parse_meta_item()?;
        self.gate_predicate(&predicate, context)?;
        self.env.cfg.holds(&predicate).map_err(|why| {
            let message = format!("malformed `{name}` macro input: {why}");
            RustError::new(Phase::Macro, span, message)
        })
    }

    /// The expression that the macro `name` stands for.
    pub(super) fn eval_std_macro(
        &self,
        name: &str,
        args: Vec<Token>,
        span: Span,
    ) -> Result<Expr, RustError> {
        let error = |message| Err(RustError::new(Phase::Macro, span, message));
        let source = self
            .env
            .sources
            .find(span.start())
            .map(|(_, source)| source);
        let kind = match name {
            "format_args" | "const_format_args" | "format_args_nl" => {
                return self.format_args(args, span, name == "format_args_nl");
            }
            "stringify" => ExprKind::StrLit(stringify(&args)),
            "concat" => ExprKind::StrLit(self.concat(args)?),
            "concat_bytes" => ExprKind::ByteStrLit(self.concat_bytes(args)?),
            "file" => ExprKind::StrLit(source.map_or_else(String::new, |s| s.name.clone())),
            "line" => u32_literal(source.map_or(0, |s| s.line_col(span.start()).line)),
            "column" => u32_literal(source.map_or(0, |s| s.line_col(span.start()).col)),
            "module_path" => {
                let root = self.env.name_for_itself().into();
                let mut path = self.env.names.borrow().path(self.place.module);
                path.insert(0, root);
                ExprKind::StrLit(path.join("::"))
            }
            "cfg" => ExprKind::BoolLit(self.predicate(&mut self.sub_parser(args), name)?),
            "asm" => ExprKind::InlineAsm(Box::new(self.parse_asm(args, None, span)?)),
            "naked_asm" => ExprKind::NakedAsm(self.parse_fixed_asm(name, args, span)?),
            "compile_error" => return error(self.string_argument(name, args, span)?),
            "env" | "option_env" => {
                let texts = self.string_arguments(name, args, span)?;
                if name == "option_env" && texts.len() > 1 {
                    return error("option_env! takes 1 argument".into());
                }
                let value = self.env.host.and_then(|host| host.env(&texts[0]));
                match (name, value) {
                    ("option_env", value) => return Ok(option_literal(value, span)),
                    (_, Some(value)) => ExprKind::StrLit(value),
                    (_, None) => {
                        return error(texts.get(1).cloned().unwrap_or_else(|| {
                            let name = &texts[0];
                            format!("environment variable `{name}` not defined at compile time")
                        }));
                    }
                }
            }
            "include" => {
                let file = self.included_file(args, span)?;
                let mut sub = self.expansion(file.tokens, &[]);
                sub.place.dirs = file.dirs;
                sub.parse_expr()?.kind
            }
            "include_str" | "include_bytes" => {
                let path = self.string_argument(name, args, span)?;
                let path = self.env.beside(&path, span);
                let Some(bytes) = self.env.read(&path, span)? else {
                    return error(format!("cannot read `{path}`: there is no such file"));
                };
                match name {
                    "include_bytes" => ExprKind::ByteStrLit(bytes),
                    _ => match String::from_utf8(bytes) {
                        Ok(text) => ExprKind::StrLit(text),
                        Err(_) => return error(format!("`{path}` is not valid UTF-8")),
                    },
                }
            }
            "is_loongarch_feature_detected"
            | "is_riscv_feature_detected"
            | "is_s390x_feature_detected"
                if super::has_std(self.env.cfg.target) =>
            {
                return error("This macro cannot be used on the current target.".into());
            }
            "is_aarch64_feature_detected" | "is_x86_feature_detected" => {
                if !super::has_std(self.env.cfg.target) {
                    return error(format!("cannot find macro `{name}` in this scope"));
                }
                let feature = self.string_argument(name, args, span)?;
                let ask = match name {
                    "is_x86_feature_detected" => detection::x86,
                    _ => detection::aarch64,
                };
                let cfg = &self.env.cfg;
                let has_gate = |gate: &str| self.has_feature(gate);
                match ask(&feature, cfg.target, &cfg.features, &has_gate) {
                    Ok(answer) => feature_answer(answer),
                    Err(message) => return error(message),
                }
            }
            "offset_of" => self.parse_offset_of(args)?,
            "iter" => self.parse_iter_closure(args, span)?,
            _ => return error(format!("`{name}!` is not an expression")),
        };
        Ok(Expr { kind, span })
    }

    /// The text of the literals in `concat!`.
    fn concat(&self, args: Vec<Token>) -> Result<String, RustError> {
        let mut sub = self.sub_parser(args);
        let mut text = String::new();
        while !sub.at_eof() {
            let part = sub.parse_expr()?;
            match (&part.kind, literal_text(&part.kind)) {
                (_, Some(literal)) => text.push_str(&literal),
                (ExprKind::ByteStrLit(_) | ExprKind::ByteLit(_), None) => {
                    let message = "cannot concatenate a byte string literal";
                    return Err(RustError::new(Phase::Macro, part.span, message));
                }
                _ => {
                    let message = "expected a literal";
                    return Err(RustError::new(Phase::Macro, part.span, message));
                }
            }
            if !sub.at_eof() {
                sub.expect(&TokenKind::Comma)?;
            }
        }
        Ok(text)
    }

    /// The bytes of the literals and the arrays of literals in `concat_bytes!`.
    fn concat_bytes(&self, args: Vec<Token>) -> Result<Vec<u8>, RustError> {
        let mut sub = self.sub_parser(args);
        let mut bytes = Vec::new();
        while !sub.at_eof() {
            let part = sub.parse_expr()?;
            match &part.kind {
                ExprKind::ByteStrLit(text) => bytes.extend_from_slice(text),
                ExprKind::ByteLit(byte) => bytes.push(*byte),
                ExprKind::Array(elements) => {
                    for element in elements {
                        bytes.push(byte_in_array(element)?);
                    }
                }
                ExprKind::ArrayRepeat { value, count } => {
                    let ExprKind::IntLit { value: count, .. } = count.kind else {
                        let message = "repeat count is not a positive number";
                        return Err(RustError::new(Phase::Macro, count.span, message));
                    };
                    let count = usize::try_from(count.get()).unwrap_or(usize::MAX);
                    let is_small = count <= MAX_REPEATED;
                    let count = is_small.then_some(count).ok_or_else(|| {
                        RustError::new(Phase::Macro, part.span, "the array is too large")
                    })?;
                    bytes.extend(core::iter::repeat_n(byte_in_array(value)?, count));
                }
                other => {
                    let message = match other {
                        ExprKind::IntLit { .. } => "cannot concatenate numeric literals".into(),
                        other => not_a_byte(other),
                    };
                    return Err(RustError::new(Phase::Macro, part.span, message));
                }
            }
            if !sub.at_eof() {
                sub.expect(&TokenKind::Comma)?;
            }
        }
        Ok(bytes)
    }

    /// `offset_of!(Type, a.0.b)`
    fn parse_offset_of(&self, args: Vec<Token>) -> Result<ExprKind, RustError> {
        let mut sub = self.sub_parser(args);
        let ty = Box::new(sub.parse_type()?);
        sub.expect(&TokenKind::Comma)?;
        let mut fields = Vec::new();
        loop {
            let (indexes, is_dot_last) = sub.eat_field_indexes();
            let is_index = !indexes.is_empty();
            let indexes = indexes.into_iter();
            fields.extend(indexes.map(|(i, at)| (FieldName::Index(i), at)));
            if !is_index {
                let token = sub.bump();
                let TokenKind::Ident(name) = token.kind else {
                    let found = token.description();
                    let message = format!("expected the name of a field, found {found}");
                    return Err(RustError::new(Phase::Macro, token.span, message));
                };
                fields.push((FieldName::Named(String::from(&name)), token.span));
            }
            if !is_dot_last && !sub.eat(&TokenKind::Dot) {
                break;
            }
        }
        if !sub.at_eof() {
            sub.expect(&TokenKind::Comma)?;
        }
        Ok(ExprKind::OffsetOf { ty, fields })
    }

    /// The closure of `iter!`, whose body gives the values of an iterator by `yield`.
    fn parse_iter_closure(&self, args: Vec<Token>, span: Span) -> Result<ExprKind, RustError> {
        let mut sub = self.sub_parser(args);
        let is_move = sub.eat_kw(Kw::Move);
        if !matches!(sub.cur().kind, TokenKind::Or | TokenKind::OrOr) {
            let message = "`iter!` body must be a closure";
            return Err(RustError::new(Phase::Macro, span, message));
        }
        let closure = sub.parse_gen_closure(is_move)?;
        match sub.at_eof() {
            true => Ok(ExprKind::Closure(Rc::new(closure))),
            false => Err(sub.expect(&TokenKind::Eof).unwrap_err()),
        }
    }
}

pub(super) fn unit(span: Span) -> Expr {
    let kind = ExprKind::Tuple(Vec::new());
    Expr { kind, span }
}

fn u32_literal(value: u32) -> ExprKind {
    int_literal(value.into(), IntSuffix::U32)
}

fn int_literal(value: u64, suffix: IntSuffix) -> ExprKind {
    ExprKind::IntLit {
        value: IntLitVal::new(u128::from(value)),
        suffix: Some(suffix),
    }
}

/// The expression that asks the library what is not known here.
fn feature_answer(answer: Answer) -> ExprKind {
    let span = Span::DUMMY;
    let of = |kind| Expr { kind, span };
    let ask = |(word, mask): (usize, u64)| {
        let segs = names::library(&["$cpu_features", "has"]);
        let args = PathArgs::EMPTY;
        let word = int_literal(word as u64, IntSuffix::Usize);
        ExprKind::Call {
            callee: Box::new(of(ExprKind::Path { segs, args })),
            args: vec![of(word), of(int_literal(mask, IntSuffix::U64))],
        }
    };
    let masks = match answer {
        Answer::Known(has) => return ExprKind::BoolLit(has),
        Answer::Bits(masks) => masks,
    };
    let all = masks
        .into_iter()
        .map(ask)
        .reduce(|lhs, rhs| ExprKind::Binary {
            op: BinOpKind::LogAnd,
            lhs: Box::new(of(lhs)),
            rhs: Box::new(of(rhs)),
        });
    all.unwrap_or(ExprKind::BoolLit(true))
}

/// The text of a literal as `concat!` gives it, without a suffix.
fn literal_text(literal: &ExprKind) -> Option<String> {
    Some(match literal {
        ExprKind::StrLit(s) => s.clone(),
        ExprKind::CharLit(c) => String::from(*c),
        ExprKind::BoolLit(b) => format!("{b}"),
        ExprKind::IntLit { value, .. } => format!("{value}"),
        ExprKind::FloatLit(float) if float.raw.is_empty() => format!("{}", float.value),
        ExprKind::FloatLit(float) => float.raw.clone(),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } if matches!(expr.kind, ExprKind::IntLit { .. } | ExprKind::FloatLit(_)) => {
            format!("-{}", literal_text(&expr.kind)?)
        }
        _ => return None,
    })
}

/// The most elements that an array in `concat_bytes!` can repeat.
const MAX_REPEATED: usize = 1 << 30;

/// The byte that an element of an array in `concat_bytes!` stands for.
fn byte_in_array(element: &Expr) -> Result<u8, RustError> {
    let message = match &element.kind {
        ExprKind::ByteLit(byte) => return Ok(*byte),
        ExprKind::IntLit { value, suffix, .. } => match u8::try_from(value.get()) {
            Ok(byte) if suffix.is_none_or(|s| s == IntSuffix::U8) => return Ok(byte),
            Ok(_) => "numeric literal is not a `u8`".into(),
            Err(_) => "numeric literal is out of bounds".into(),
        },
        ExprKind::Array(_) | ExprKind::ArrayRepeat { .. } | ExprKind::ByteStrLit(_) => {
            "cannot concatenate doubly nested array".into()
        }
        other => not_a_byte(other),
    };
    Err(RustError::new(Phase::Macro, element.span, message))
}

fn not_a_byte(kind: &ExprKind) -> String {
    let what = match kind {
        ExprKind::CharLit(_) => "character",
        ExprKind::StrLit(_) => "string",
        ExprKind::CStrLit(_) => "C string",
        ExprKind::BoolLit(_) => "boolean",
        ExprKind::FloatLit(_) => "float",
        _ => return "expected a byte literal".into(),
    };
    format!("cannot concatenate {what} literals")
}

/// `::core::option::Option::<&str>::Some(value)`, or `None` of that type.
fn option_literal(value: Option<String>, span: Span) -> Expr {
    let text = TypeExprKind::Ref {
        lifetime: None,
        mutable: false,
        inner: Box::new(TypeExpr::ident("str", span)),
    };
    let args = vec![GenericArg::Type(TypeExpr { kind: text, span })];
    let variant = if value.is_some() { "Some" } else { "None" };
    let kind = ExprKind::Path {
        segs: names::library(&["option", "Option", variant]),
        args: PathArgs::new(args, Vec::new()),
    };
    let variant = Expr { kind, span };
    let Some(value) = value else {
        return variant;
    };
    let kind = ExprKind::Call {
        callee: Box::new(variant),
        args: vec![Expr {
            kind: ExprKind::StrLit(value),
            span,
        }],
    };
    Expr { kind, span }
}
