//! Attributes and visibility.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Edition;
use crate::rust::token::{Delim, Kw, TokenKind};

impl Parser<'_> {
    /// Parse outer attributes `#[...]` (including `#[unsafe(...)]` and `#[cfg_attr(...)]`).
    pub(crate) fn parse_outer_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let attr = self.parse_attr(false)?;
            self.expand_cfg_attr(attr, &mut attrs)?;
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
            let attr = self.parse_attr(true)?;
            self.expand_cfg_attr(attr, &mut attrs)?;
        }
        Ok(attrs)
    }

    /// Adds the attribute, or those for which a `cfg_attr` stands (Reference, `cfg.attr`).
    fn expand_cfg_attr(&self, attr: Attr, out: &mut Vec<Attr>) -> Result<(), RustError> {
        if attr.path != ["cfg_attr"] {
            out.push(attr);
            return Ok(());
        }
        let malformed = |why: &str| {
            let message = format!("malformed `cfg_attr` attribute input: {why}");
            Err(RustError::new(Phase::Parse, attr.span, message))
        };
        let AttrArgs::Group(Delim::Paren, tokens) = &attr.args else {
            return malformed("no list");
        };
        let mut sub = self.sub_parser_slice(tokens);
        if sub.at_eof() {
            return malformed("no predicate");
        }
        let is_active = match self.env.cfg.holds(&sub.parse_meta_item()?) {
            Ok(holds) => holds,
            Err(why) => return malformed(&why),
        };
        if !sub.at(&TokenKind::Comma) {
            return malformed("no comma after the predicate");
        }
        while sub.eat(&TokenKind::Comma) && !sub.at_eof() {
            if !is_active {
                // No more is asked of what does not count.
                sub.skip_attr_body()?;
                continue;
            }
            let inner = sub.parse_attr_body()?;
            self.expand_cfg_attr(
                Attr {
                    span: attr.span,
                    ..inner
                },
                out,
            )?;
        }
        match sub.at_eof() {
            true => Ok(()),
            false => malformed("no comma after an attribute"),
        }
    }

    pub(super) fn parse_attr(&mut self, inner: bool) -> Result<Attr, RustError> {
        let start = self.expect(&TokenKind::Pound)?;
        if inner {
            self.expect(&TokenKind::Bang)?;
        }
        self.expect(&TokenKind::LBracket)?;
        let attr = self.parse_attr_body()?;
        let span = start.merge(self.expect(&TokenKind::RBracket)?);
        if matches!(attr.path.last(), Some(l) if ["allow", "expect", "warn"].contains(&&**l)) {
            let mut lints = attr.args.words();
            let allows = &self.env.allows_long_constants;
            allows.set(allows.get() || lints.any(|lint| lint == "long_running_const_eval"));
        }
        Ok(Attr { span, ..attr })
    }

    /// The contents of the brackets, which can be in `unsafe(..)` (Reference, `attributes`).
    fn parse_attr_body(&mut self) -> Result<Attr, RustError> {
        let at = self.cur().span;
        let is_unsafe = self.at_kw(Kw::Unsafe) && self.peek(1).kind == TokenKind::LParen;
        if is_unsafe {
            self.cursor.skip(2);
        }
        let (path, _) = self.parse_simple_path()?;
        let args = if self.eat(&TokenKind::Eq) {
            AttrArgs::Value(self.parse_attr_value(&path)?)
        } else if self.cur().kind.is_open_delim().is_some() {
            let (delim, tokens, _) = self.parse_delim_group()?;
            AttrArgs::Group(delim, tokens.into())
        } else {
            AttrArgs::Empty
        };
        if is_unsafe {
            self.expect(&TokenKind::RParen)?;
        }
        Ok(Attr {
            path,
            args,
            is_unsafe,
            span: at,
            at,
        })
    }

    /// Whether what follows `attrs` is a part of the program. If it is, those attributes that can
    /// lead to undefined behavior have to be in `unsafe(..)`, and no others. Before the edition
    /// of 2024, only `naked` has to (Reference, `attributes.safety`).
    pub(super) fn is_enabled(&self, attrs: &[Attr]) -> Result<bool, RustError> {
        if !self.env.cfg.attrs_enabled(attrs)? {
            return Ok(false);
        }
        for a in attrs {
            // A macro can put the brackets around a name from another crate.
            let is_wanted = a.path == ["naked"] || a.at.edition() >= Edition::E2024;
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
            self.without_macros(Self::parse_expr)?;
        } else {
            self.cursor.skip_group();
        }
        Ok(())
    }

    /// The value after `=` of the attribute `path`.
    fn parse_attr_value(&mut self, path: &[String]) -> Result<MetaValue, RustError> {
        // The text of a documentation has no effect, and a macro may read it from a file.
        if path == ["doc"] && self.at_attr_macro_call() {
            self.parse_simple_path()?;
            self.expect(&TokenKind::Bang)?;
            self.cursor.skip_group();
            return Ok(MetaValue::Other);
        }
        let first = literal(self.cur());
        let e = self.parse_expr()?;
        Ok(match e.kind {
            ExprKind::StrLit(text) => MetaValue::Str(text),
            ExprKind::IntLit { value, .. } => MetaValue::Int(value.get()),
            ExprKind::BoolLit(_) => first.unwrap_or(MetaValue::Other),
            _ => MetaValue::Other,
        })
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

    pub(crate) fn parse_meta_item(&mut self) -> Result<MetaItem, RustError> {
        let item = MetaItem::parse(&mut self.cursor);
        item.map_err(|span| {
            let found = self.cur().kind.to_source_string();
            let message = format!("expected a meta item, found `{found}`");
            RustError::new(Phase::Parse, span, message)
        })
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
