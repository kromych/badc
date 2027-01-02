//! Attributes and visibility.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use super::expand::{CallSite, Invoked};
use crate::rust::ast::*;
use crate::rust::builtin_attrs::{self, Form, TOOLS};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::{Context, CrateId};
use crate::rust::lints::{AllowedLints, Lint};
use crate::rust::macro_names::{MacroKind, MacroRef};
use crate::rust::names;
use crate::rust::span::{Edition, Origin};
use crate::rust::token::{Delim, Kw, Token, TokenKind};
use crate::rust::unstable::Unstable;

impl Parser<'_> {
    /// Parse outer attributes `#[...]` (including `#[unsafe(...)]` and `#[cfg_attr(...)]`).
    pub(crate) fn parse_outer_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            if self.env.leaves_parts && self.at_doc_comment() {
                self.cursor.skip(6);
                continue;
            }
            let first = self.cursor.mark();
            let attr = self.parse_attr(false)?;
            self.show_attr(&attr, first)?;
            self.expand_cfg_attr(attr, &mut attrs)?;
        }
        Ok(attrs)
    }

    /// Whether the attribute here is the text of a documentation comment.
    fn at_doc_comment(&self) -> bool {
        let is_text = matches!(self.peek(4).kind, TokenKind::RawStrLit(..));
        is_text && self.peek(2).is_word("doc") && self.peek(3).kind == TokenKind::Eq
    }

    /// Parse inner attributes `#![...]`.
    pub(crate) fn parse_inner_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound)
            && self.peek(1).kind == TokenKind::Bang
            && self.peek(2).kind == TokenKind::LBracket
        {
            let first = self.cursor.mark();
            let attr = self.parse_attr(true)?;
            self.show_attr(&attr, first)?;
            self.expand_cfg_attr(attr, &mut attrs)?;
        }
        Ok(attrs)
    }

    /// Adds the attribute, or those for which a `cfg_attr` stands (Reference, `cfg.attr`).
    fn expand_cfg_attr(&self, attr: Attr, out: &mut Vec<Attr>) -> Result<(), RustError> {
        if attr.path != ["cfg_attr"] || !self.asks_cfg() {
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
        let predicate = sub.parse_meta_item()?;
        self.gate_predicate(&predicate, attr.context)?;
        let is_active = match self.env.cfg.holds(&predicate) {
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
            // Reference, `cfg.cfg_attr.attr-restriction`
            let of_crate = ["crate_type", "crate_name"];
            if let Some(name) = of_crate.iter().find(|name| inner.path == [**name]) {
                let message =
                    format!("the `{name}` attribute is forbidden within a `cfg_attr` attribute");
                return Err(RustError::new(Phase::Parse, inner.at, message));
            }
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
            let lints = attr.args.words().filter_map(|name| Lint::named(&name));
            let allowed = &self.env.allowed_lints;
            allowed.set(lints.fold(allowed.get(), AllowedLints::with));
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
        let context = self.cur().context;
        let (path, _) = self.parse_simple_path()?;
        self.note_macro(&path);
        let args = if self.eat(&TokenKind::Eq) {
            self.parse_attr_value(&path)?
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
            context,
        })
    }

    /// Whether what follows `attrs` is a part of the program. If it is, those attributes that can
    /// lead to undefined behavior have to be in `unsafe(..)`, and no others. Before the edition
    /// of 2024, only `naked` has to (Reference, `attributes.safety`).
    pub(super) fn is_enabled(&self, attrs: &[Attr]) -> Result<bool, RustError> {
        if !self.asks_cfg() {
            return Ok(true);
        }
        for a in attrs.iter().filter(|a| a.path == ["cfg"]) {
            let items = a.args.items().unwrap_or_default();
            let mut items = items.iter();
            items.try_for_each(|item| self.gate_predicate(item, a.context))?;
        }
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

    /// The same for attributes on `form`, which have to have a meaning there.
    pub(super) fn is_active(&self, attrs: &[Attr], form: Form) -> Result<bool, RustError> {
        let is_enabled = self.is_enabled(attrs)?;
        if is_enabled {
            self.check_attrs(attrs, form)?;
        }
        Ok(is_enabled)
    }

    /// Whether attributes are of the library, or are looked at before their macros are known.
    fn is_unchecked(&self) -> bool {
        let is_open = self.is_dry() || self.place.has_open_attrs;
        is_open || self.env.part.origin == Origin::Library
    }

    /// Reports attributes on `form` that name nothing, can mean several things, or do not suit
    /// their names. Those that invoke macros on an item are not among them any more.
    pub(super) fn check_attrs(&self, attrs: &[Attr], form: Form) -> Result<(), RustError> {
        if self.is_unchecked() {
            return Ok(());
        }
        for (i, attr) in attrs.iter().enumerate() {
            // Macros of the library use what only it can.
            if self.is_from_library(attr.context) {
                continue;
            }
            let error = |message: String| Err(RustError::new(Phase::Parse, attr.span, message));
            let site = CallSite {
                span: attr.at,
                context: attr.context,
            };
            let [name] = &attr.path[..] else {
                let is_none = || self.resolve_macro(&attr.path, MacroKind::Attr).is_none();
                if !self.is_of_tool(&attr.path) && is_none() {
                    let what = names::path(&attr.path);
                    return error(format!("cannot find attribute `{what}` in this scope"));
                }
                continue;
            };
            let is_helper = self.place.helpers.contains(name);
            let builtin = builtin_attrs::find(name);
            if is_helper && builtin.is_some() {
                return error(format!("`{name}` is ambiguous"));
            }
            let is_shadowed = || self.env.names.borrow().is_shadowed(name);
            if builtin.is_none() || is_shadowed() {
                self.check_name(&attr.path, MacroKind::Attr, site)?;
            }
            if let Some(builtin) = builtin {
                self.check_doc_macro(attr)?;
                builtin.check(attrs, i, form, |feature| self.has_feature(feature))?;
                continue;
            }
            if is_helper || self.is_internal(name) {
                continue;
            }
            match self.resolve_macro(&attr.path, MacroKind::Attr) {
                Some(MacroRef::Std(name, _)) => self.check_std_attr(name, attr, form)?,
                Some(MacroRef::Builtin(_)) => {
                    let message = "cannot use a built-in attribute through an import";
                    return error(message.into());
                }
                Some(_) => {
                    let message = "expected non-macro attribute, found attribute macro";
                    return error(format!("{message} `{name}`"));
                }
                None => {
                    return error(format!("cannot find attribute `{name}` in this scope"));
                }
            }
        }
        Ok(())
    }

    /// Whether a macro of the library has introduced a token with this context.
    pub(super) fn is_from_library(&self, context: Context) -> bool {
        let contexts = self.env.contexts.borrow();
        matches!(contexts.crate_of(context), Some(CrateId::Other(name)) if &**name == "core")
    }

    /// Whether the first name of a path means a tool here, and no module.
    fn is_of_tool(&self, path: &[String]) -> bool {
        let (names, at) = (self.env.names.borrow(), self.place.module);
        TOOLS.contains(&&*path[0]) && names.has_prelude(at) && !names.has_module(at, &path[0])
    }

    /// Whether an attribute that names no macro has a meaning all the same. `helpers` belong to
    /// the derives of its item.
    pub(super) fn is_inert(&self, attr: &Attr, helpers: &[String]) -> bool {
        match &attr.path[..] {
            [name] => helpers.contains(name) || self.is_internal(name),
            path => self.is_of_tool(path),
        }
    }

    /// Whether the attribute is one of rustc for its own libraries, which the crate can use.
    fn is_internal(&self, name: &str) -> bool {
        let has = |feature| self.has_feature(feature);
        name.starts_with("rustc") && (has("rustc_attrs") || has("staged_api"))
    }

    /// Reports an attribute macro of the library that is not on what it is for.
    fn check_std_attr(&self, name: &str, attr: &Attr, form: Form) -> Result<(), RustError> {
        if let Some(part) = Unstable::library_macro(name) {
            self.gate_at(part, (attr.at, attr.context))?;
        }
        let is_type = matches!(form, Form::Struct | Form::Enum | Form::Union);
        let message = match name {
            "derive" if !is_type => {
                "`derive` may only be applied to `struct`s, `enum`s and `union`s"
            }
            "test" | "bench" if form != Form::Fn => {
                "the `#[test]` attribute may only be used on a free function"
            }
            "global_allocator" if form != Form::Static => "allocators must be statics",
            "global_allocator" if !matches!(attr.args, AttrArgs::Empty) => {
                "malformed `global_allocator` attribute input"
            }
            _ => return Ok(()),
        };
        Err(RustError::new(Phase::Parse, attr.span, message))
    }

    /// Reports the first option in the predicate that is unstable. `context` is that of the
    /// attribute or the macro with the predicate.
    pub(super) fn gate_predicate(
        &self,
        predicate: &MetaItem,
        context: Context,
    ) -> Result<(), RustError> {
        let MetaItem::Path(meta) = predicate else {
            return Ok(());
        };
        if let AttrArgs::Group(..) = meta.args {
            let items = meta.args.items().unwrap_or_default();
            let mut items = items.iter();
            return items.try_for_each(|item| self.gate_predicate(item, context));
        }
        match &meta.path[..] {
            [name] if let Some(part) = Unstable::cfg(name) => {
                self.gate_at(part, (meta.span, context))
            }
            _ => Ok(()),
        }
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

    /// What follows `=` in the attribute `path`.
    fn parse_attr_value(&mut self, path: &[String]) -> Result<AttrArgs, RustError> {
        if path == ["doc"] && self.at_macro_call() {
            let first = self.cursor.mark();
            self.without_macros(Self::parse_expr)?;
            return Ok(AttrArgs::Macro(self.cursor.since(first).into()));
        }
        let first = literal(self.cur());
        let is_grouped = self.at(&TokenKind::LParen);
        let e = self.parse_expr()?;
        Ok(AttrArgs::Value(match e.kind {
            _ if is_grouped => MetaValue::Expr,
            ExprKind::StrLit(text) => MetaValue::Str(text),
            ExprKind::IntLit { value, .. } => MetaValue::Int(value.get()),
            ExprKind::BoolLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_) => first.unwrap_or(MetaValue::Other),
            _ => MetaValue::Expr,
        }))
    }

    /// The inner attributes of a module, whose macros are those in scope where it begins.
    pub(super) fn module_attrs(&self, mut attrs: Vec<Attr>) -> Result<Vec<Attr>, RustError> {
        for attr in &mut attrs {
            if matches!(attr.args, AttrArgs::Macro(_)) && !self.is_unchecked() {
                self.check_doc_macro(attr)?;
                attr.args = AttrArgs::Value(MetaValue::Other);
            }
        }
        Ok(attrs)
    }

    fn check_doc_macro(&self, attr: &Attr) -> Result<(), RustError> {
        match &attr.args {
            AttrArgs::Macro(call) if !self.gives_literal(call)? => {
                let message = "attribute value must be a literal";
                Err(RustError::new(Phase::Parse, attr.span, message))
            }
            _ => Ok(()),
        }
    }

    /// Whether the macro call in the place of a documentation gives a literal. The text has no
    /// effect, and a macro of the library can read it from a file.
    fn gives_literal(&self, tokens: &[Token]) -> Result<bool, RustError> {
        let mut sub = self.sub_parser_slice(tokens);
        let call = sub.parse_macro_call()?;
        if !sub.at_eof() {
            return Ok(false);
        }
        let Invoked::Expansion(mut made) = self.invoke_macro(&call)? else {
            return Ok(true);
        };
        let is_literal = match made.parse_attr_value(&["doc".into()])? {
            AttrArgs::Macro(tokens) => made.gives_literal(&tokens)?,
            value => !matches!(value, AttrArgs::Value(MetaValue::Expr)),
        };
        Ok(is_literal && made.at_eof())
    }

    pub(crate) fn parse_meta_item(&mut self) -> Result<MetaItem, RustError> {
        let item = MetaItem::parse(&mut self.cursor);
        item.map_err(|span| {
            let found = self.cur().description();
            let message = format!("expected a meta item, found {found}");
            RustError::new(Phase::Parse, span, message)
        })
    }

    pub(crate) fn parse_vis(&mut self) -> Result<Vis, RustError> {
        if !self.eat_kw(Kw::Pub) {
            return Ok(Vis::PRIVATE);
        }
        // In a field of a tuple struct, the parentheses can be those of a type.
        match self.at_scope() {
            true => self.parse_scope("visibilities"),
            false => Ok(Vis::Pub),
        }
    }

    /// Whether `(crate)`, `(self)`, `(super)`, or `(in path)` starts here.
    pub(super) fn at_scope(&self) -> bool {
        let is_path = self.peek(1).kind == TokenKind::Kw(Kw::In);
        let is_name = self.peek(2).kind == TokenKind::RParen
            && matches!(
                self.peek(1).kind,
                TokenKind::Kw(Kw::Crate | Kw::Super | Kw::SelfLower)
            );
        self.at(&TokenKind::LParen) && (is_path || is_name)
    }

    /// The scope that starts here, for something that messages call `what`.
    pub(super) fn parse_scope(&mut self, what: &str) -> Result<Vis, RustError> {
        self.advance();
        let _ = self.eat_kw(Kw::In);
        let edition = self.cur().span.edition();
        let (path, span) = self.parse_simple_path()?;
        self.expect(&TokenKind::RParen)?;
        if self.is_dry() {
            return Ok(Vis::PRIVATE);
        }
        let found = self.vis_within(&path, edition, what);
        found.map_err(|message| RustError::new(Phase::Parse, span, message))
    }

    /// The visibility within the module `path`, which is one around the item, and whose names
    /// are those of modules (Reference, `vis.scoped.in`).
    fn vis_within(&self, path: &[String], edition: Edition, what: &str) -> Result<Vis, String> {
        let around = self.env.names.borrow().path(self.place.module);
        let (mut at, names) = match path[0].as_str() {
            "crate" => (0, &path[1..]),
            "self" => (around.len(), &path[1..]),
            "super" => (around.len(), path),
            names::ROOT => (0, &path[1..]),
            _ if edition == Edition::E2015 => (0, path),
            _ => {
                return Err(format!(
                    "relative paths are not supported in {what} of 2018 edition or later"
                ));
            }
        };
        for name in names {
            at = match name.as_str() {
                "super" if at == 0 => {
                    return Err("there are too many leading `super` keywords".into());
                }
                "super" => at - 1,
                "self" => at,
                name if around.get(at).is_some_and(|m| m == name) => at + 1,
                _ => return Err(format!("{what} can only be restricted to ancestor modules")),
            };
        }
        Ok(match at {
            0 => Vis::PubCrate,
            _ => Vis::Above((around.len() - at) as u16),
        })
    }
}
