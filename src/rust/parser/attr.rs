//! Attributes and visibility.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{MAX_RECURSION_LIMIT, Parser};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{Kw, Token, TokenKind};

impl Parser<'_> {
    /// Parse outer attributes `#[...]` (including `#[unsafe(...)]` and `#[cfg_attr(...)]`).
    pub(crate) fn parse_outer_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let a = self.parse_attr(false)?;
            self.expand_cfg_attr(a, &mut attrs);
        }
        Ok(attrs)
    }

    /// Parse inner attributes `#![...]`.
    pub(crate) fn parse_inner_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound)
            && self.peek(1).kind == TokenKind::Bang
            && self.peek(2).kind == TokenKind::LBracket
        {
            let a = self.parse_attr(true)?;
            self.expand_cfg_attr(a, &mut attrs);
        }
        for a in &attrs {
            if a.path.len() == 1 && a.path[0] == "recursion_limit" {
                let parsed = match &a.args {
                    AttrArgs::EqStr(s) => s.trim().parse::<usize>().ok(),
                    AttrArgs::EqInt(n) if *n > 0 => usize::try_from(*n).ok(),
                    _ => None,
                };
                if let Some(n) = parsed {
                    let limit = self.env.recursion_limit.get().max(n);
                    self.env.recursion_limit.set(limit.min(MAX_RECURSION_LIMIT));
                }
            }
        }
        Ok(attrs)
    }

    fn push_attr_meta(&self, sub: &AttrMeta, span: Span, out: &mut Vec<Attr>) {
        match sub {
            AttrMeta::Word(w) => out.push(Attr {
                path: w.split("::").map(String::from).collect(),
                args: AttrArgs::Empty,
                span,
            }),
            AttrMeta::NameValue { key, val } => out.push(Attr {
                path: key.split("::").map(String::from).collect(),
                args: AttrArgs::EqStr(val.clone()),
                span,
            }),
            AttrMeta::List { name, items } if name == "unsafe" => {
                for inner in items {
                    self.push_attr_meta(inner, span, out);
                }
            }
            AttrMeta::List { name, items } => {
                let a = Attr {
                    path: name.split("::").map(String::from).collect(),
                    args: AttrArgs::List(items.clone()),
                    span,
                };
                self.expand_cfg_attr(a, out);
            }
            AttrMeta::RawList { name, raw } => {
                out.push(Attr {
                    path: name.split("::").map(String::from).collect(),
                    args: AttrArgs::Raw(raw.clone()),
                    span,
                });
            }
            AttrMeta::Int(_) => {}
        }
    }

    fn expand_cfg_attr(&self, attr: Attr, out: &mut Vec<Attr>) {
        if attr.path.len() == 1
            && attr.path[0] == "cfg_attr"
            && let AttrArgs::List(items) = &attr.args
            && let Some(pred) = items.first()
        {
            if self.env.cfg.eval_meta(pred) {
                for sub in &items[1..] {
                    self.push_attr_meta(sub, attr.span, out);
                }
            }
            return;
        }
        out.push(attr);
    }

    pub(super) fn parse_attr(&mut self, inner: bool) -> Result<Attr, RustError> {
        let start = self.expect(&TokenKind::Pound)?;
        if inner {
            self.expect(&TokenKind::Bang)?;
        }
        self.expect(&TokenKind::LBracket)?;

        // Support Edition 2024 `#[unsafe(no_mangle)]` / `#[unsafe(export_name = "...")]`.
        if self.at_kw(Kw::Unsafe) && self.peek(1).kind == TokenKind::LParen {
            self.bump();
            self.bump();
            let (path, args) = self.parse_attr_body()?;
            self.expect(&TokenKind::RParen)?;
            let end = self.expect(&TokenKind::RBracket)?;
            return Ok(Attr {
                path,
                args,
                span: start.merge(end),
            });
        }

        let (path, args) = self.parse_attr_body()?;
        let end = self.expect(&TokenKind::RBracket)?;
        Ok(Attr {
            path,
            args,
            span: start.merge(end),
        })
    }

    fn parse_attr_body(&mut self) -> Result<(Vec<String>, AttrArgs), RustError> {
        let mut frag_depth = 0usize;
        while matches!(self.cur().kind, TokenKind::FragOpen(_)) {
            self.bump();
            frag_depth += 1;
        }
        let (path, _) = self.parse_simple_path()?;
        while frag_depth > 0 && matches!(self.cur().kind, TokenKind::FragClose(_)) {
            self.bump();
            frag_depth -= 1;
        }
        let args = if self.eat(&TokenKind::Eq) {
            match self.cur().kind.clone() {
                TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                    self.bump();
                    AttrArgs::EqStr(s)
                }
                TokenKind::IntLit { value, .. } => {
                    self.bump();
                    AttrArgs::EqInt(value as i64)
                }
                TokenKind::Ident(_) | TokenKind::ColonColon
                    if path.len() == 1 && path[0] == "doc" && self.at_attr_macro_call() =>
                {
                    let _ = self.eat(&TokenKind::ColonColon);
                    if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                        self.bump();
                    }
                    while self.at(&TokenKind::ColonColon) {
                        self.bump();
                        if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Bang) {
                        self.skip_delimited_group();
                    }
                    AttrArgs::Empty
                }
                _ => {
                    // Accept arbitrary expressions like `#[doc = concat!(...)]`.
                    let e = self.parse_expr()?;
                    match e.kind {
                        ExprKind::StrLit(s) => AttrArgs::EqStr(s),
                        ExprKind::IntLit { value, .. } => AttrArgs::EqInt(value.get() as i64),
                        _ => AttrArgs::Empty,
                    }
                }
            }
        } else if self.at(&TokenKind::LParen) {
            let needs_structured = (path.len() == 1
                && matches!(
                    path[0].as_str(),
                    "cfg"
                        | "cfg_attr"
                        | "repr"
                        | "derive"
                        | "derive_const"
                        | "link"
                        | "inline"
                        | "macro_export"
                        | "macro_use"
                        | "proc_macro_derive"
                        | "rustc_layout_scalar_valid_range_start"
                        | "rustc_layout_scalar_valid_range_end"
                ))
                || matches!(
                    path.last().map(String::as_str),
                    Some("derive" | "derive_const")
                );
            if needs_structured {
                self.bump();
                let mut items = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    items.push(self.parse_attr_meta()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen)?;
                AttrArgs::List(items)
            } else {
                let (_, inner, _) = self.parse_delim_group()?;
                let raw = inner
                    .iter()
                    .map(Token::to_source_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                AttrArgs::Raw(raw)
            }
        } else if self.at(&TokenKind::LBracket) || self.at(&TokenKind::LBrace) {
            let (_, inner, _) = self.parse_delim_group()?;
            let raw = inner
                .iter()
                .map(Token::to_source_string)
                .collect::<Vec<_>>()
                .join(" ");
            AttrArgs::Raw(raw)
        } else {
            AttrArgs::Empty
        };
        Ok((path, args))
    }

    fn at_attr_macro_call(&self) -> bool {
        let mut off = if self.cur().kind == TokenKind::ColonColon {
            1usize
        } else {
            0usize
        };
        if !matches!(self.peek(off).kind, TokenKind::Ident(_)) {
            return false;
        }
        off += 1;
        while self.peek(off).kind == TokenKind::ColonColon {
            off += 1;
            if matches!(self.peek(off).kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                off += 1;
            } else {
                return false;
            }
        }
        self.peek(off).kind == TokenKind::Bang
    }

    pub(super) fn skip_delimited_group(&mut self) {
        let open = self.cur().kind.clone();
        let close = match open {
            TokenKind::LParen => TokenKind::RParen,
            TokenKind::LBracket => TokenKind::RBracket,
            TokenKind::LBrace => TokenKind::RBrace,
            _ => return,
        };
        self.bump();
        let mut depth = 1usize;
        while !self.at(&TokenKind::Eof) && depth > 0 {
            if self.cur().kind == open {
                depth += 1;
            } else if self.cur().kind == close {
                depth -= 1;
            }
            self.bump();
        }
    }

    pub(crate) fn parse_attr_meta(&mut self) -> Result<AttrMeta, RustError> {
        let mut frag_depth = 0usize;
        while matches!(self.cur().kind, TokenKind::FragOpen(_)) {
            self.bump();
            frag_depth += 1;
        }
        let res = self.parse_attr_meta_inner()?;
        while frag_depth > 0 && matches!(self.cur().kind, TokenKind::FragClose(_)) {
            self.bump();
            frag_depth -= 1;
        }
        Ok(res)
    }

    fn parse_attr_meta_inner(&mut self) -> Result<AttrMeta, RustError> {
        if let TokenKind::IntLit { value, .. } = self.cur().kind {
            self.bump();
            return Ok(AttrMeta::Int(value as i64));
        }
        let _ = self.eat(&TokenKind::ColonColon);
        let name = match &self.cur().kind {
            TokenKind::Ident(s) => {
                let n = s.clone();
                self.bump();
                n
            }
            TokenKind::Kw(k) => {
                let n = String::from(k.as_str());
                self.bump();
                n
            }
            _ => {
                return Err(RustError::new(
                    Phase::Parse,
                    self.cur().span,
                    format!(
                        "expected attribute meta item, found `{}`",
                        self.cur().kind.to_source_string()
                    ),
                ));
            }
        };
        // Skip optional path segments like `clippy::foo`.
        let mut full_name = name;
        while self.eat(&TokenKind::ColonColon) {
            let seg = match &self.cur().kind {
                TokenKind::Ident(s) => {
                    let n = s.clone();
                    self.bump();
                    n
                }
                TokenKind::Kw(k) => {
                    let n = String::from(k.as_str());
                    self.bump();
                    n
                }
                _ => break,
            };
            full_name.push_str("::");
            full_name.push_str(&seg);
        }
        if self.eat(&TokenKind::Eq) {
            let val = match self.cur().kind.clone() {
                TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                    self.bump();
                    s
                }
                TokenKind::IntLit { value, .. } => {
                    self.bump();
                    format!("{value}")
                }
                TokenKind::Ident(s) if !self.at_attr_macro_call() => {
                    self.bump();
                    let mut out = s;
                    while self.at(&TokenKind::ColonColon) {
                        self.bump();
                        out.push_str("::");
                        match &self.cur().kind {
                            TokenKind::Ident(seg) => {
                                out.push_str(seg);
                                self.bump();
                            }
                            TokenKind::Kw(k) => {
                                out.push_str(k.as_str());
                                self.bump();
                            }
                            _ => break,
                        }
                    }
                    out
                }
                TokenKind::Ident(_) | TokenKind::ColonColon
                    if full_name == "doc" && self.at_attr_macro_call() =>
                {
                    let _ = self.eat(&TokenKind::ColonColon);
                    if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                        self.bump();
                    }
                    while self.at(&TokenKind::ColonColon) {
                        self.bump();
                        if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Bang) {
                        self.skip_delimited_group();
                    }
                    String::new()
                }
                TokenKind::Kw(k) => {
                    self.bump();
                    String::from(k.as_str())
                }
                _ => {
                    let e = self.parse_expr()?;
                    match e.kind {
                        ExprKind::StrLit(s) => s,
                        ExprKind::BoolLit(b) => String::from(if b { "true" } else { "false" }),
                        ExprKind::IntLit { value, .. } => format!("{value}"),
                        _ => String::new(),
                    }
                }
            };
            return Ok(AttrMeta::NameValue {
                key: full_name,
                val,
            });
        }
        if self.at(&TokenKind::LParen) {
            let meta_leaf = full_name.rsplit("::").next().unwrap_or(full_name.as_str());
            if matches!(
                meta_leaf,
                "all"
                    | "any"
                    | "not"
                    | "cfg"
                    | "cfg_attr"
                    | "repr"
                    | "derive"
                    | "derive_const"
                    | "proc_macro_derive"
                    | "link"
                    | "inline"
                    | "packed"
                    | "align"
                    | "unsafe"
            ) {
                self.bump();
                let mut items = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    items.push(self.parse_attr_meta()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen)?;
                return Ok(AttrMeta::List {
                    name: full_name,
                    items,
                });
            }
            let (_, inner, _) = self.parse_delim_group()?;
            let raw = inner
                .iter()
                .map(Token::to_source_string)
                .collect::<Vec<_>>()
                .join(" ");
            return Ok(AttrMeta::RawList {
                name: full_name,
                raw,
            });
        }
        Ok(AttrMeta::Word(full_name))
    }

    pub(crate) fn parse_vis(&mut self) -> Result<Vis, RustError> {
        if !self.eat_kw(Kw::Pub) {
            return Ok(Vis::Private);
        }
        // Only treat `pub(...)` as restricted visibility when `(` is followed by
        // `crate`, `super`, `self`, or `in`; otherwise `(` begins a tuple type
        // such as `pub ()` or `pub (A, B)` in a tuple struct field.
        if self.at(&TokenKind::LParen)
            && matches!(
                self.peek(1).kind,
                TokenKind::Kw(Kw::Crate | Kw::Super | Kw::SelfLower | Kw::In)
            )
        {
            self.bump();
            let vis = if self.eat_kw(Kw::Crate) {
                Vis::PubCrate
            } else if self.eat_kw(Kw::Super) {
                Vis::PubSuper
            } else {
                // Skip `in path` or `self`.
                let _ = self.eat_kw(Kw::In);
                let _ = self.parse_simple_path();
                Vis::PubCrate
            };
            self.expect(&TokenKind::RParen)?;
            Ok(vis)
        } else {
            Ok(Vis::Pub)
        }
    }
}
