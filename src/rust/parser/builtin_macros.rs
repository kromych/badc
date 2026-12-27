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
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::token::{IntSuffix, Token, TokenKind};

/// What `is_aarch64_feature_detected!` reports.
/// TODO: ask the processor at run time.
const AARCH64_FEATURES: &[&str] = &[
    "aes", "asimd", "bf16", "bti", "crc", "dit", "dotprod", "dpb", "dpb2", "fcma", "fhm", "flagm",
    "flagm2", "fp", "fp16", "frintts", "i8mm", "jsconv", "lse", "neon", "paca", "pacg", "pmull",
    "rcpc", "rcpc2", "rdm", "sb", "sha2", "sha3",
];

/// What `is_x86_feature_detected!` reports.
const X86_FEATURES: &[&str] = &["sse", "sse2", "sse3", "ssse3", "sse4.1", "sse4.2"];

impl Parser<'_> {
    /// The tokens of the first arm of `cfg_select!` whose predicate holds.
    pub(super) fn eval_cfg_select(
        &self,
        args: Vec<Token>,
        span: Span,
    ) -> Result<Vec<Token>, RustError> {
        let mut sub = self.sub_parser(args);
        // The parse of an arm only finds its end.
        sub.skip_macros = true;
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
            "file" => ExprKind::StrLit(source.map_or_else(String::new, |s| s.name.clone())),
            "line" => u32_literal(source.map_or(0, |s| s.line_col(span.start()).line)),
            "column" => u32_literal(source.map_or(0, |s| s.line_col(span.start()).col)),
            "module_path" => {
                let root = String::from(self.env.crate_name.unwrap_or("crate"));
                let mut path = self.env.names.borrow().path(self.place.module);
                path.insert(0, root);
                ExprKind::StrLit(path.join("::"))
            }
            "cfg" => ExprKind::BoolLit(self.predicate(&mut self.sub_parser(args), name)?),
            "asm" => ExprKind::InlineAsm(Box::new(self.parse_asm(args)?)),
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
            "is_aarch64_feature_detected" | "is_x86_feature_detected" => {
                let feature = self.string_argument(name, args, span)?;
                let is_aarch64 = name == "is_aarch64_feature_detected";
                let present = match is_aarch64 {
                    true => AARCH64_FEATURES,
                    false => X86_FEATURES,
                };
                let is_target = self.env.cfg.target.is_aarch64() == is_aarch64;
                ExprKind::BoolLit(is_target && present.contains(&feature.as_str()))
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
                    let found = token.kind.to_source_string();
                    let message = format!("expected the name of a field, found `{found}`");
                    return Err(RustError::new(Phase::Macro, token.span, message));
                };
                fields.push((FieldName::Named(name), token.span));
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
        let buffer = format!("$gen_buf_{}", span.start());
        let mut sub = self.sub_parser(args);
        sub.gen_buf_name = Some(buffer.clone());
        let mut closure = sub.parse_expr()?.kind;
        if let ExprKind::Closure(closure) = &mut closure {
            let body = &mut Rc::make_mut(closure).body;
            let span = body.span;
            let value = core::mem::replace(body, unit(span));
            let block = match value.kind {
                ExprKind::Block { block, .. } => *block,
                _ => Block {
                    attrs: ThinVec::new(),
                    stmts: Vec::new(),
                    tail: Some(Box::new(value)),
                    items: None,
                    span,
                },
            };
            *body = self.wrap_gen_body(block, span, buffer);
        }
        Ok(closure)
    }
}

fn unit(span: Span) -> Expr {
    let kind = ExprKind::Tuple(Vec::new());
    Expr { kind, span }
}

fn u32_literal(value: u32) -> ExprKind {
    ExprKind::IntLit {
        value: IntLitVal::new(u128::from(value)),
        suffix: Some(IntSuffix::U32),
    }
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
