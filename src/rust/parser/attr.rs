//! Attributes and visibility.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::{Edition, Span};
use crate::rust::token::{FragGroup, Kw, Token, TokenKind};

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
        Ok(attrs)
    }

    /// Adds the attribute `sub` of a `cfg_attr`, which has the place `span` and its contents `at`.
    fn push_attr_meta(&self, sub: &AttrMeta, (span, at): (Span, Span), out: &mut Vec<Attr>) {
        let (is_unsafe, sub) = match sub {
            AttrMeta::List { name, items } if name == "unsafe" => match &items[..] {
                [inner] => (true, inner),
                _ => return,
            },
            _ => (false, sub),
        };
        let (name, args) = match sub {
            AttrMeta::Word(w) => (w, AttrArgs::Empty),
            AttrMeta::NameValue { key, val } => (key, AttrArgs::EqStr(val.clone())),
            AttrMeta::List { name, items } => (name, AttrArgs::List(items.clone())),
            AttrMeta::RawList { name, raw } => (name, AttrArgs::Raw(raw.clone())),
            AttrMeta::Int(_) => return,
        };
        let attr = Attr {
            path: name.split("::").map(String::from).collect(),
            args,
            is_unsafe,
            span,
            at,
        };
        self.expand_cfg_attr(attr, out);
    }

    fn expand_cfg_attr(&self, attr: Attr, out: &mut Vec<Attr>) {
        if attr.path.len() == 1
            && attr.path[0] == "cfg_attr"
            && let AttrArgs::List(items) = &attr.args
            && let Some(pred) = items.first()
        {
            if self.env.cfg.eval_meta(pred) {
                for sub in &items[1..] {
                    self.push_attr_meta(sub, (attr.span, attr.at), out);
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
        let at = self.cur().span;

        // Support Edition 2024 `#[unsafe(no_mangle)]` / `#[unsafe(export_name = "...")]`.
        if self.at_kw(Kw::Unsafe) && self.peek(1).kind == TokenKind::LParen {
            self.advance();
            self.advance();
            let (path, args) = self.parse_attr_body()?;
            self.expect(&TokenKind::RParen)?;
            let end = self.expect(&TokenKind::RBracket)?;
            return Ok(Attr {
                path,
                args,
                is_unsafe: true,
                span: start.merge(end),
                at,
            });
        }

        let (path, args) = self.parse_attr_body()?;
        let end = self.expect(&TokenKind::RBracket)?;
        if let (Some("allow" | "expect" | "warn"), AttrArgs::List(lints)) =
            (path.last().map(String::as_str), &args)
        {
            let is_long =
                |m: &AttrMeta| matches!(m, AttrMeta::Word(w) if w == "long_running_const_eval");
            let allows = &self.env.allows_long_constants;
            allows.set(allows.get() || lints.iter().any(is_long));
        }
        Ok(Attr {
            path,
            args,
            is_unsafe: false,
            span: start.merge(end),
            at,
        })
    }

    /// Whether what follows `attrs` is a part of the program. If it is, those attributes that can
    /// lead to undefined behavior have to be in `unsafe(..)`, and no others. Before the edition
    /// of 2024, only `naked` has to (Reference, `attributes.safety`).
    pub(super) fn is_enabled(&self, attrs: &[Attr]) -> Result<bool, RustError> {
        if !self.env.cfg.attrs_enabled(attrs) {
            return Ok(false);
        }
        for a in attrs {
            let is_wanted = a.path == ["naked"] || a.span.edition() >= Edition::E2024;
            let message = match (a.is_unsafe, a.needs_unsafe()) {
                (true, false) => {
                    format!("`{}` is not an unsafe attribute", names::path(&a.path))
                }
                (false, true) if is_wanted => "unsafe attribute used without unsafe".into(),
                _ => continue,
            };
            return Err(RustError::new(Phase::Parse, a.at, message));
        }
        Ok(true)
    }

    /// Skips the contents of an attribute, which need not suit its name.
    pub(super) fn skip_attr_body(&mut self) -> Result<(), RustError> {
        if self.at_kw(Kw::Unsafe) && self.peek(1).kind == TokenKind::LParen {
            self.cursor.skip(2);
            self.skip_attr_body()?;
            return self.expect(&TokenKind::RParen).map(|_| ());
        }
        self.parse_simple_path()?;
        if self.eat(&TokenKind::Eq) {
            self.parse_expr()?;
        } else {
            self.cursor.skip_group();
        }
        Ok(())
    }

    fn parse_attr_body(&mut self) -> Result<(Vec<String>, AttrArgs), RustError> {
        let (path, _) = self.parse_simple_path()?;
        let args = if self.eat(&TokenKind::Eq) {
            match self.cur().kind.clone() {
                TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                    self.advance();
                    AttrArgs::EqStr(s)
                }
                TokenKind::IntLit { value, .. } => {
                    self.advance();
                    AttrArgs::EqInt(value as i64)
                }
                TokenKind::Ident(_) | TokenKind::ColonColon
                    if path.len() == 1 && path[0] == "doc" && self.at_attr_macro_call() =>
                {
                    let _ = self.eat(&TokenKind::ColonColon);
                    if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                        self.advance();
                    }
                    while self.at(&TokenKind::ColonColon) {
                        self.advance();
                        if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Bang) {
                        self.cursor.skip_group();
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
            let is_list = match &path[..] {
                [name] => has_meta_list(name),
                path => path
                    .last()
                    .is_some_and(|name| is_derive(name) || name == "on_unimplemented"),
            };
            if is_list {
                self.advance();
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

    pub(crate) fn parse_attr_meta(&mut self) -> Result<AttrMeta, RustError> {
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            let meta = self.parse_attr_meta()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(meta);
        }
        if let TokenKind::IntLit { value, .. } = self.cur().kind {
            self.advance();
            return Ok(AttrMeta::Int(value as i64));
        }
        let full_name = match self.cur().kind {
            TokenKind::Kw(kw @ (Kw::True | Kw::False | Kw::Unsafe)) => {
                self.advance();
                String::from(kw.as_str())
            }
            _ => self.parse_simple_path()?.0.join("::"),
        };
        if self.eat(&TokenKind::Eq) {
            let val = match self.cur().kind.clone() {
                TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                    self.advance();
                    s
                }
                TokenKind::IntLit { value, .. } => {
                    self.advance();
                    format!("{value}")
                }
                TokenKind::Ident(s) if !self.at_attr_macro_call() => {
                    self.advance();
                    let mut out = s;
                    while self.at(&TokenKind::ColonColon) {
                        self.advance();
                        out.push_str("::");
                        match &self.cur().kind {
                            TokenKind::Ident(seg) => {
                                out.push_str(seg);
                                self.advance();
                            }
                            TokenKind::Kw(k) => {
                                out.push_str(k.as_str());
                                self.advance();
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
                        self.advance();
                    }
                    while self.at(&TokenKind::ColonColon) {
                        self.advance();
                        if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Bang) {
                        self.cursor.skip_group();
                    }
                    String::new()
                }
                TokenKind::Kw(k) => {
                    self.advance();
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
            let leaf = full_name.rsplit("::").next().unwrap_or(&full_name);
            if has_meta_list(leaf) || is_part_with_list(leaf) {
                self.advance();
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
            return Ok(Vis::PRIVATE);
        }
        // In a field of a tuple struct, the parentheses can be those of a type.
        let is_path = self.peek(1).kind == TokenKind::Kw(Kw::In);
        let is_name = self.peek(2).kind == TokenKind::RParen
            && matches!(
                self.peek(1).kind,
                TokenKind::Kw(Kw::Crate | Kw::Super | Kw::SelfLower)
            );
        if !self.at(&TokenKind::LParen) || !is_path && !is_name {
            return Ok(Vis::Pub);
        }
        self.advance();
        let _ = self.eat_kw(Kw::In);
        let edition = self.cur().span.edition();
        let (path, span) = self.parse_simple_path()?;
        self.expect(&TokenKind::RParen)?;
        let found = self.vis_within(&path, edition);
        found.map_err(|message| RustError::new(Phase::Parse, span, message))
    }

    /// The visibility within the module `path`, which is one around the item, and whose names
    /// are those of modules (Reference, `vis.scoped.in`).
    fn vis_within(&self, path: &[String], edition: Edition) -> Result<Vis, &'static str> {
        let around = self.env.names.borrow().path(self.place.module);
        let (mut at, names) = match path[0].as_str() {
            "crate" => (0, &path[1..]),
            "self" => (around.len(), &path[1..]),
            "super" => (around.len(), path),
            names::ROOT => (0, &path[1..]),
            _ if edition == Edition::E2015 => (0, path),
            _ => {
                return Err(
                    "relative paths are not supported in visibilities of 2018 edition or later",
                );
            }
        };
        for name in names {
            at = match name.as_str() {
                "super" if at == 0 => return Err("there are too many leading `super` keywords"),
                "super" => at - 1,
                "self" => at,
                name if around.get(at).is_some_and(|m| m == name) => at + 1,
                _ => return Err("visibilities can only be restricted to ancestor modules"),
            };
        }
        Ok(match at {
            0 => Vis::PubCrate,
            _ => Vis::Above((around.len() - at) as u16),
        })
    }
}

fn is_derive(name: &str) -> bool {
    matches!(name, "derive" | "derive_const")
}

/// Whether the arguments of the attribute `name` are a list of names, numbers, and such lists.
/// Those of the others are kept as text.
// TODO: keep the tokens of all arguments and take them apart where they are used.
fn has_meta_list(name: &str) -> bool {
    is_derive(name)
        || matches!(
            name,
            "cfg"
                | "cfg_attr"
                | "repr"
                | "link"
                | "inline"
                | "macro_export"
                | "macro_use"
                | "proc_macro_derive"
                | "rustc_layout_scalar_valid_range_start"
                | "rustc_layout_scalar_valid_range_end"
                | "rustc_legacy_const_generics"
                | "rustc_on_unimplemented"
                | "should_panic"
                | "feature"
                | "unstable"
                | "rustc_const_unstable"
                | "define_opaque"
        )
}

/// The same for the parts of attributes.
fn is_part_with_list(name: &str) -> bool {
    matches!(
        name,
        "all" | "any" | "not" | "attributes" | "packed" | "align" | "unsafe"
    )
}
