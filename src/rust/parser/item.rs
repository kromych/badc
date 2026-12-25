//! Item-level parsing: `fn`, `struct`, `enum`, `union`, `type`, `const`,
//! `static`, `extern`, `impl`, `mod`, `use`, `macro_rules!`, and top-level
//! macro invocations.

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::expand::{Invoked, MacroCall, misplaced_macro};
use super::old_checker::{self, OldBounds};
use super::scan::scan;
use super::{Parser, Place, is_segment};
use crate::rust::ast::*;
use crate::rust::cursor::{Cursor, Mark};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::Hygiene;
use crate::rust::macro_names::{MacroRef, TextScope};
use crate::rust::macros;
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::token::{Delim, Kw, TokenKind};

impl<'a> Parser<'a> {
    /// Parses a file: the inner attributes and the items of a module.
    pub(super) fn parse_file(&mut self) -> Result<(Vec<Attr>, Vec<Item>), RustError> {
        let attrs = self.parse_inner_attrs()?;
        let mut items = Vec::new();
        while self.env.cfg.attrs_enabled(&attrs) && !self.at_eof() {
            items.append(&mut self.parse_items_or_macro()?);
        }
        Ok((attrs, items))
    }

    /// Parses one item, or a macro invocation, which stands for any number of items.
    pub(crate) fn parse_items_or_macro(&mut self) -> Result<Vec<Item>, RustError> {
        let first = self.cursor.mark();
        let attrs = self.parse_outer_attrs()?;
        self.parse_items_with_attrs(attrs, first)
    }

    /// Parses what follows `attrs`, which start at the token `first`.
    pub(crate) fn parse_items_with_attrs(
        &mut self,
        attrs: Vec<Attr>,
        first: Mark,
    ) -> Result<Vec<Item>, RustError> {
        if self.skip_macros || !self.env.cfg.attrs_enabled(&attrs) {
            self.skip_item()?;
            return Ok(Vec::new());
        }
        if let Some((made, derived)) = self.expand_attribute_macro(&attrs, first)? {
            let mut items = self.parse_expanded_items(made)?;
            let derived = self.scanned_items(derived);
            items.append(&mut self.parse_expanded_items(derived)?);
            return Ok(items);
        }
        let (start, after) = (self.cur().span, self.cursor.mark());
        let vis = self.parse_vis()?;
        if self.at_macro_rules() {
            let def = self.parse_macro_rules(&attrs)?;
            self.place.text.define(Rc::new(def));
            return Ok(Vec::new());
        }
        if self.at_decl_macro() {
            // The scan has declared it. Its body sees the locals before it.
            let name = self.parse_decl_macro(&attrs)?.name;
            let names = self.env.names.borrow();
            if let Some(def) = names.own_macro(self.place.module, &name) {
                self.place.text.add_site(def.id);
                let mut sites = self.env.macro_sites.borrow_mut();
                sites.insert(def.id, self.place.text.clone());
            }
            return Ok(Vec::new());
        }
        if self.at_macro_call() {
            return self.parse_macro_items(attrs, vis, start);
        }
        if self.at_kw(Kw::Mod) {
            return self.parse_module(attrs, vis, start);
        }
        let mut item = self.parse_item_after_vis(attrs, vis, start)?;
        let mut derived = self.expand_derives(&mut item, (first, after))?;
        derived.insert(0, item);
        Ok(derived)
    }

    /// Whether the tokens start an invocation `path!(...)`.
    pub(super) fn at_macro_call(&self) -> bool {
        let mut i = usize::from(self.at(&TokenKind::ColonColon));
        loop {
            if !is_segment(&self.peek(i).kind) {
                return false;
            }
            match self.peek(i + 1).kind {
                TokenKind::ColonColon => i += 2,
                TokenKind::Bang => return self.peek(i + 2).kind.is_open_delim().is_some(),
                _ => return false,
            }
        }
    }

    /// An invocation that is an item.
    pub(super) fn parse_item_macro_call(&mut self) -> Result<MacroCall, RustError> {
        let call = self.parse_macro_call()?;
        if call.delim != Delim::Brace {
            let _ = self.eat(&TokenKind::Semi);
        }
        Ok(call)
    }

    fn parse_macro_items(
        &mut self,
        attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Vec<Item>, RustError> {
        let at = (self.stream, self.cursor.mark());
        let call = self.parse_item_macro_call()?;
        let scanned = self.env.expansions.borrow_mut().remove(&at);
        if let Some(items) = scanned {
            return self.parse_expanded_items(self.parser_of_items(items));
        }
        match self.find_macro(&call)? {
            MacroRef::Std(name @ "compile_error", _) => {
                self.eval_std_macro(name, call.args, call.site.span)?;
                Ok(Vec::new())
            }
            MacroRef::Std("global_asm", _) => {
                let span = start.merge(call.site.span);
                let asm = self.parse_fixed_asm("global_asm", call.args, span)?;
                Ok(vec![Item {
                    attrs,
                    vis,
                    is_default: false,
                    kind: ItemKind::GlobalAsm(asm),
                    span,
                    blocks: ThinVec::new(),
                }])
            }
            mac => {
                let Some(items) = self.expand_items(&mac, &call)? else {
                    return Err(misplaced_macro(&call, "an item"));
                };
                let sub = self.parser_of_items(items);
                scan(self.env, sub.stream, sub.cursor.all(), sub.place.clone());
                self.parse_expanded_items(sub)
            }
        }
    }

    /// Parses the elements of a body up to its end. `element` parses one; an invocation stands
    /// for the elements of its expansion.
    fn parse_body<T>(
        &mut self,
        elements: &mut Vec<T>,
        element: fn(&mut Self, Vec<Attr>, &mut Vec<T>) -> Result<(), RustError>,
    ) -> Result<(), RustError> {
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let first = self.cursor.mark();
            let attrs = self.parse_outer_attrs()?;
            if self.skip_macros || !self.env.cfg.attrs_enabled(&attrs) {
                self.skip_item()?;
            } else if let Some((mut made, derived)) = self.expand_attribute_macro(&attrs, first)? {
                made.parse_body(elements, element)?;
                self.scanned_items(derived).parse_body(elements, element)?;
            } else if self.at_macro_call() {
                let call = self.parse_item_macro_call()?;
                match self.invoke_macro(&call)? {
                    Invoked::Expansion(mut sub) => sub.parse_body(elements, element)?,
                    Invoked::Std(name) => {
                        self.eval_std_macro(name, call.args.clone(), call.site.span)?;
                        return Err(misplaced_macro(&call, "an item"));
                    }
                }
            } else {
                element(self, attrs, elements)?;
            }
        }
        Ok(())
    }

    /// The name of the item that starts here, if it has one.
    pub(super) fn item_name(&self) -> Option<&str> {
        let mut i = 0;
        loop {
            let next = &self.peek(i + 1).kind;
            match &self.peek(i).kind {
                TokenKind::Ident(word)
                    if matches!(
                        word.as_str(),
                        "async" | "auto" | "default" | "safe" | "union"
                    ) && matches!(next, TokenKind::Ident(_) | TokenKind::Kw(_)) => {}
                TokenKind::Ident(name) => return Some(name),
                TokenKind::StrLit(_)
                | TokenKind::Kw(
                    Kw::Const
                    | Kw::Enum
                    | Kw::Extern
                    | Kw::Fn
                    | Kw::Mut
                    | Kw::Static
                    | Kw::Struct
                    | Kw::Trait
                    | Kw::Type
                    | Kw::Unsafe,
                ) => {}
                _ => return None,
            }
            i += 1;
        }
    }

    /// Skips an item, whose tokens need not form a valid one. Returns the positions of the
    /// `macro_rules!` items with attributes in its body: `#[macro_export]` exports them.
    pub(super) fn skip_item(&mut self) -> Result<Vec<Mark>, RustError> {
        self.parse_vis()?;
        self.eat_default();
        let is_const_value = self.at_kw(Kw::Const)
            && !self.is_fn_start()
            && !matches!(
                self.peek(1).kind,
                TokenKind::Kw(Kw::Trait | Kw::Impl | Kw::Unsafe)
            );
        let to_semi = is_const_value
            || matches!(
                self.cur().kind,
                TokenKind::Kw(Kw::Use | Kw::Static | Kw::Type)
            );
        // The lists of generic arguments that are open.
        let mut angles = 0usize;
        loop {
            if self.eat_first(&TokenKind::Lt) {
                angles += 1;
                continue;
            }
            if angles > 0 && self.eat_first(&TokenKind::Gt) {
                angles -= 1;
                continue;
            }
            match self.cur().kind {
                TokenKind::Semi => {
                    self.cursor.skip(1);
                    return Ok(Vec::new());
                }
                TokenKind::LBrace if !to_semi && angles == 0 => {
                    let start = self.cursor.mark();
                    self.skip_delimited_group();
                    let end = self.cursor.mark();
                    self.cursor.reset(start);
                    let found = nested_macros(&mut self.cursor, end);
                    self.cursor.reset(end);
                    return Ok(found);
                }
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => {
                    self.skip_delimited_group();
                    continue;
                }
                TokenKind::Eof | TokenKind::RBrace => {
                    let message = "expected an item after the attributes";
                    return Err(RustError::new(Phase::Parse, self.cur().span, message));
                }
                _ => self.cursor.skip(1),
            }
        }
    }

    pub(super) fn at_macro_rules(&self) -> bool {
        matches!(&self.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
            && self.peek(1).kind == TokenKind::Bang
            && matches!(self.peek(2).kind, TokenKind::Ident(_))
    }

    /// Parses `macro_rules! name { ... }`.
    pub(super) fn parse_macro_rules(
        &mut self,
        attrs: &[Attr],
    ) -> Result<macros::MacroDef, RustError> {
        let start = self.bump().span;
        self.expect(&TokenKind::Bang)?;
        let (name, _) = self.expect_ident()?;
        let (delim, body, end) = self.parse_delim_group()?;
        if delim != Delim::Brace {
            self.expect(&TokenKind::Semi)?;
        }
        let mut def = macros::parse_macro_rules_body(name, &body, start.merge(end))?;
        def.origin_crate = self.env.crate_name.map(String::from);
        let is_local_inner = |a: &Attr| {
            let AttrArgs::List(metas) = &a.args else {
                return false;
            };
            let listed = |m: &AttrMeta| matches!(m, AttrMeta::Word(w) if w == "local_inner_macros");
            a.path.last().is_some_and(|p| p == "macro_export") && metas.iter().any(listed)
        };
        if attrs.iter().any(is_local_inner) {
            def.qualify_inner_macros();
        }
        Ok(def)
    }

    pub(super) fn at_decl_macro(&self) -> bool {
        matches!(&self.cur().kind, TokenKind::Ident(s) if s == "macro")
            && matches!(self.peek(1).kind, TokenKind::Ident(_))
            && self.peek(2).kind.is_open_delim().is_some()
    }

    /// Parses `macro name(pattern) { body }` or `macro name { (pattern) => { body }, ... }`.
    pub(super) fn parse_decl_macro(
        &mut self,
        attrs: &[Attr],
    ) -> Result<macros::MacroDef, RustError> {
        let start = self.bump().span;
        let (name, _) = self.expect_ident()?;
        let (delim, pattern, end) = self.parse_delim_group()?;
        let mut def = if delim != Delim::Brace || self.at(&TokenKind::LBrace) {
            let (_, body, end) = self.parse_delim_group()?;
            macros::parse_decl_macro_single_arm(name, &pattern, &body, start.merge(end))?
        } else {
            macros::parse_macro_rules_body(name, &pattern, start.merge(end))?
        };
        def.origin_crate = self.env.crate_name.map(String::from);
        let is_transparency = |a: &&Attr| a.path == ["rustc_macro_transparency"];
        let transparency = attrs.iter().find(is_transparency).map(|a| &a.args);
        def.hygiene = match transparency {
            Some(AttrArgs::EqStr(s)) if s == "transparent" => Hygiene::Transparent,
            Some(AttrArgs::EqStr(s)) if s == "semiopaque" => Hygiene::Mixed,
            _ => Hygiene::Definition(self.place.module),
        };
        Ok(def)
    }

    pub(super) fn parse_extern_crate(&mut self) -> Result<(ExternCrateDecl, Span), RustError> {
        self.expect_kw(Kw::Extern)?;
        self.expect_kw(Kw::Crate)?;
        let name = match self.eat_kw(Kw::SelfLower) {
            true => String::from("self"),
            false => self.expect_ident()?.0,
        };
        let alias = match self.eat_kw(Kw::As) {
            true => Some(self.expect_ident()?.0),
            false => None,
        };
        let end = self.expect(&TokenKind::Semi)?;
        Ok((ExternCrateDecl { name, alias }, end))
    }

    /// Takes the `default` that marks an `impl`, or an item of one, that others can specialize.
    fn eat_default(&mut self) -> bool {
        let is_default = matches!(&self.cur().kind, TokenKind::Ident(s) if s == "default")
            && match &self.peek(1).kind {
                TokenKind::Kw(kw) => matches!(
                    kw,
                    Kw::Impl | Kw::Unsafe | Kw::Fn | Kw::Const | Kw::Type | Kw::Extern
                ),
                TokenKind::Ident(s) => s == "async",
                _ => false,
            };
        if is_default {
            self.bump();
        }
        is_default
    }

    fn parse_item_after_vis(
        &mut self,
        attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Item, RustError> {
        let is_default = self.eat_default();
        let outer = self.blocks.borrow().len();
        let item = self.in_item(|p| p.parse_item_kind(start));
        let blocks = self.blocks.borrow_mut().split_off(outer);
        let (mut kind, span) = item?;
        match &mut kind {
            ItemKind::Fn(decl) => {
                decl.unstable = unstable_feature(&attrs);
                old_checker::legacy_consts(decl, &attrs);
            }
            ItemKind::Trait(decl) => decl.message = unimplemented_message(&attrs),
            _ => {}
        }
        if let ItemKind::Impl(decl) = &mut kind {
            decl.is_default |= is_default;
        }
        Ok(Item {
            attrs,
            vis,
            is_default,
            kind,
            span,
            blocks: blocks.into(),
        })
    }

    /// Runs `parse` on an item, which does not see the locals around it.
    fn in_item<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        let outer = (self.place.text.clone(), core::mem::take(&mut self.bound));
        self.place.text.enter_item();
        let parsed = parse(self);
        (self.place.text, self.bound) = outer;
        parsed
    }

    fn parse_item_kind(&mut self, start: Span) -> Result<(ItemKind, Span), RustError> {
        if self.at_kw(Kw::Struct) {
            let decl = self.parse_struct_decl(start)?;
            let span = decl.span;
            return Ok((ItemKind::Struct(Box::new(decl)), span));
        }
        if self.at_kw(Kw::Enum) {
            let decl = self.parse_enum_decl(start)?;
            let span = decl.span;
            return Ok((ItemKind::Enum(Box::new(decl)), span));
        }
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "union")
            && matches!(self.peek(1).kind, TokenKind::Ident(_))
        {
            let decl = self.parse_union_decl(start)?;
            let span = decl.span;
            return Ok((ItemKind::Union(Box::new(decl)), span));
        }
        if self.at_kw(Kw::Type) {
            self.bump();
            let (name, _) = self.expect_ident()?;
            let mut generics = self.parse_generic_params()?;
            let mut where_clause = self.parse_where_clause()?;
            self.expect(&TokenKind::Eq)?;
            let ty = self.parse_type()?;
            where_clause.append(&mut self.parse_where_clause()?);
            self.old_where_bounds(&where_clause, &mut generics);
            let end = self.expect(&TokenKind::Semi)?;
            let decl = TypeAliasDecl {
                name,
                generics,
                where_clause,
                ty,
            };
            return Ok((ItemKind::TypeAlias(Box::new(decl)), start.merge(end)));
        }
        if self.at_kw(Kw::Static) {
            let decl = self.parse_static_decl(false, start)?;
            let span = decl.span;
            return Ok((ItemKind::Static(Box::new(decl)), span));
        }
        let is_const_trait = self.at_kw(Kw::Const)
            && (self.peek(1).kind == TokenKind::Kw(Kw::Trait)
                || (self.peek(1).kind == TokenKind::Kw(Kw::Unsafe)
                    && self.peek(2).kind == TokenKind::Kw(Kw::Trait)));
        let is_const_impl = self.at_kw(Kw::Const)
            && (self.peek(1).kind == TokenKind::Kw(Kw::Impl)
                || (self.peek(1).kind == TokenKind::Kw(Kw::Unsafe)
                    && self.peek(2).kind == TokenKind::Kw(Kw::Impl)));
        if self.at_kw(Kw::Const) && !self.is_fn_start() && !is_const_trait && !is_const_impl {
            let decl = self.parse_const_decl(start)?;
            let span = decl.span;
            return Ok((ItemKind::Const(Box::new(decl)), span));
        }
        let is_trait_start = self.at_kw(Kw::Trait)
            || is_const_trait
            || (matches!(&self.cur().kind, TokenKind::Ident(s) if s == "auto")
                && self.peek(1).kind == TokenKind::Kw(Kw::Trait))
            || (self.at_kw(Kw::Unsafe)
                && (self.peek(1).kind == TokenKind::Kw(Kw::Trait)
                    || (matches!(&self.peek(1).kind, TokenKind::Ident(s) if s == "auto")
                        && self.peek(2).kind == TokenKind::Kw(Kw::Trait))
                    || (self.peek(1).kind == TokenKind::Kw(Kw::Const)
                        && self.peek(2).kind == TokenKind::Kw(Kw::Trait))));
        if is_trait_start {
            let _ = self.eat_kw(Kw::Const);
            let _ = self.eat_kw(Kw::Unsafe);
            let _ = self.eat_kw(Kw::Const);
            let is_auto = if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "auto") {
                self.bump();
                true
            } else {
                false
            };
            let mut decl = self.parse_trait_decl(start)?;
            decl.is_auto = is_auto;
            let span = decl.span;
            return Ok((ItemKind::Trait(Box::new(decl)), span));
        }
        if self.at_kw(Kw::Impl)
            || is_const_impl
            || (self.at_kw(Kw::Unsafe)
                && (self.peek(1).kind == TokenKind::Kw(Kw::Impl)
                    || (self.peek(1).kind == TokenKind::Kw(Kw::Const)
                        && self.peek(2).kind == TokenKind::Kw(Kw::Impl))))
        {
            let c1 = self.eat_kw(Kw::Const);
            let _ = self.eat_kw(Kw::Unsafe);
            let c2 = self.eat_kw(Kw::Const);
            let decl = self.parse_impl_block(c1 || c2, start)?;
            let span = decl.span;
            return Ok((ItemKind::Impl(Box::new(decl)), span));
        }
        if self.at_kw(Kw::Extern) && self.peek(1).kind == TokenKind::Kw(Kw::Crate) {
            let (decl, end) = self.parse_extern_crate()?;
            self.env.note_root(&decl.name);
            return Ok((ItemKind::ExternCrate(Box::new(decl)), start.merge(end)));
        }
        if self.at_kw(Kw::Use) {
            self.bump();
            let tree = self.parse_use_tree()?;
            let end = self.expect(&TokenKind::Semi)?;
            return Ok((ItemKind::Use(Box::new(tree)), start.merge(end)));
        }
        // `extern ["C"] { ... }` block (including Edition 2024 `unsafe extern "C" { ... }`).
        if self.is_extern_block_start() {
            let block = self.parse_extern_block()?;
            let span = block.span;
            return Ok((ItemKind::ExternBlock(Box::new(block)), span));
        }
        // Function declaration: `[const] [unsafe] [extern ["C"]] fn ...`
        if self.is_fn_start() {
            let decl = self.parse_fn_decl(false, start)?;
            let span = decl.span;
            return Ok((ItemKind::Fn(Box::new(decl)), span));
        }

        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            format!(
                "expected item, found `{}`",
                self.cur().kind.to_source_string()
            ),
        ))
    }

    fn is_extern_block_start(&self) -> bool {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::Kw(Kw::Unsafe) {
            idx += 1;
        }
        if self.peek(idx).kind != TokenKind::Kw(Kw::Extern) {
            return false;
        }
        idx += 1;
        if matches!(
            self.peek(idx).kind,
            TokenKind::StrLit(_) | TokenKind::RawStrLit(_, _)
        ) {
            idx += 1;
        }
        self.peek(idx).kind == TokenKind::LBrace
    }

    fn is_fn_start(&self) -> bool {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::Kw(Kw::Const) {
            idx += 1;
        }
        if matches!(&self.peek(idx).kind, TokenKind::Ident(s) if s == "async") {
            idx += 1;
        }
        if self.peek(idx).kind == TokenKind::Kw(Kw::Unsafe) {
            idx += 1;
        }
        if self.peek(idx).kind == TokenKind::Kw(Kw::Extern) {
            idx += 1;
            if matches!(
                self.peek(idx).kind,
                TokenKind::StrLit(_) | TokenKind::RawStrLit(_, _)
            ) {
                idx += 1;
            }
        }
        self.peek(idx).kind == TokenKind::Kw(Kw::Fn)
    }

    /// Parses a function whose item begins at `start`.
    pub(super) fn parse_fn_decl(
        &mut self,
        is_extern_item: bool,
        start: Span,
    ) -> Result<FnDecl, RustError> {
        self.parse_fn_decl_ex(is_extern_item, false, start)
    }

    fn parse_fn_decl_ex(
        &mut self,
        is_extern_item: bool,
        allow_anon_param: bool,
        start: Span,
    ) -> Result<FnDecl, RustError> {
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "final") {
            self.bump();
        }
        let is_const = self.eat_kw(Kw::Const);
        let is_async = if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "async") {
            self.bump();
            true
        } else {
            false
        };
        let is_unsafe = self.eat_kw(Kw::Unsafe);
        let abi = if self.eat_kw(Kw::Extern) {
            if let TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) = &self.cur().kind {
                let a = s.clone();
                self.bump();
                Some(a)
            } else {
                Some(String::from("C"))
            }
        } else {
            None
        };
        self.expect_kw(Kw::Fn)?;
        let (name, name_span) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        self.expect(&TokenKind::LParen)?;

        let mut params = Vec::new();
        let mut is_variadic = false;
        let mut impl_param_idx = 0usize;
        while !self.at(&TokenKind::RParen) && !self.at_eof() {
            let pattrs = self.parse_outer_attrs()?;
            let param_enabled = self.env.cfg.attrs_enabled(&pattrs);
            let prev_skip = self.skip_macros;
            if !param_enabled {
                self.skip_macros = true;
            }
            if self.eat(&TokenKind::DotDotDot) {
                self.skip_macros = prev_skip;
                is_variadic = true;
                break;
            }
            let pspan = self.cur().span;
            // Self receiver: `self`, `mut self`, `&self`, `&mut self`.
            if params.is_empty() && self.is_self_param() {
                let is_ref = self.eat(&TokenKind::And);
                if is_ref && matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                    self.bump();
                }
                let is_mut = self.eat_kw(Kw::Mut);
                let sp = self.expect_kw(Kw::SelfLower)?;
                self.skip_macros = prev_skip;
                if param_enabled {
                    params.push(FnParam::SelfParam {
                        is_ref,
                        is_mut,
                        span: pspan.merge(sp),
                    });
                }
            } else if params.is_empty() && self.is_typed_self_param() {
                let is_mut = self.eat_kw(Kw::Mut);
                let sp = self.expect_kw(Kw::SelfLower)?;
                self.expect(&TokenKind::Colon)?;
                let raw_ty = self.parse_type();
                self.skip_macros = prev_skip;
                let raw_ty = raw_ty?;
                let end = raw_ty.span;
                if param_enabled {
                    let is_self_path = |t: &TypeExpr| {
                        matches!(
                            &t.kind,
                            TypeExprKind::Path { segs, args }
                                if segs.len() == 1 && segs[0] == "Self" && args.is_empty()
                        )
                    };
                    if is_self_path(&raw_ty) {
                        params.push(FnParam::SelfParam {
                            is_ref: false,
                            is_mut,
                            span: pspan.merge(end),
                        });
                    } else if let TypeExprKind::Ref { mutable, inner } = &raw_ty.kind
                        && is_self_path(inner)
                        && !(is_mut && crate::rust::next())
                    {
                        params.push(FnParam::SelfParam {
                            is_ref: true,
                            is_mut: *mutable,
                            span: pspan.merge(end),
                        });
                    } else {
                        let ty = self.desugar_arg_impl(raw_ty, &mut generics, &mut impl_param_idx);
                        params.push(FnParam::Typed {
                            pat: Pat {
                                kind: PatKind::Ident {
                                    is_mut,
                                    by_ref: false,
                                    name: String::from("self"),
                                    subpat: None,
                                },
                                span: pspan.merge(sp),
                            },
                            ty,
                            span: pspan.merge(end),
                        });
                    }
                }
            } else {
                let (save_pos, bound) = (self.cursor.mark(), self.bound.len());
                let mut anon_ty: Option<TypeExpr> = None;
                let mut parsed_pat: Option<Pat> = None;
                match self.parse_pat() {
                    Ok(p) => {
                        if self.eat(&TokenKind::Colon) {
                            parsed_pat = Some(p);
                        } else if allow_anon_param {
                            self.cursor.reset(save_pos);
                            self.bound.truncate(bound);
                            let rt = self.parse_type();
                            self.skip_macros = prev_skip;
                            anon_ty = Some(rt?);
                        } else {
                            let err = self.expect(&TokenKind::Colon).unwrap_err();
                            self.skip_macros = prev_skip;
                            return Err(err);
                        }
                    }
                    Err(e) => {
                        if allow_anon_param {
                            self.cursor.reset(save_pos);
                            self.bound.truncate(bound);
                            let rt = self.parse_type();
                            self.skip_macros = prev_skip;
                            anon_ty = Some(rt?);
                        } else {
                            self.skip_macros = prev_skip;
                            return Err(e);
                        }
                    }
                }
                if let Some(raw_ty) = anon_ty {
                    let end = raw_ty.span;
                    if param_enabled {
                        let ty = self.desugar_arg_impl(raw_ty, &mut generics, &mut impl_param_idx);
                        params.push(FnParam::Typed {
                            pat: Pat {
                                kind: PatKind::Wildcard,
                                span: pspan,
                            },
                            ty,
                            span: pspan.merge(end),
                        });
                    }
                } else {
                    let pat = parsed_pat.unwrap();
                    if self.eat(&TokenKind::DotDotDot) {
                        self.skip_macros = prev_skip;
                        is_variadic = true;
                        let _ = self.eat(&TokenKind::Comma);
                        break;
                    }
                    let raw_ty = self.parse_type();
                    self.skip_macros = prev_skip;
                    let raw_ty = raw_ty?;
                    let end = raw_ty.span;
                    if param_enabled {
                        // Desugar argument-position `impl Fn(...)` and `impl Trait` (including inside `&mut impl Write`).
                        let ty = self.desugar_arg_impl(raw_ty, &mut generics, &mut impl_param_idx);
                        params.push(FnParam::Typed {
                            pat,
                            ty,
                            span: pspan.merge(end),
                        });
                    }
                }
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen)?;
        let ret = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let where_clause = self.parse_where_clause()?;
        let WhereBounds {
            assocs: where_assoc_bounds,
            traits: where_trait_bounds,
        } = self.old_where_bounds(&where_clause, &mut generics);
        let (body, end) = if is_extern_item || self.at(&TokenKind::Semi) {
            let end = self.expect(&TokenKind::Semi)?;
            (None, end)
        } else {
            self.declare_bound();
            let blk = self.parse_block()?;
            let end = blk.span;
            (Some(blk), end)
        };
        let (body, ret) = if is_async {
            let out_te = ret.clone().unwrap_or(TypeExpr {
                kind: TypeExprKind::Tuple(Vec::new()),
                span: start.merge(end),
            });
            let span = start.merge(end);
            let future = ["", "core", "future", "Future"];
            let bound = Bound::Trait(TraitBound {
                path: future.map(String::from).into(),
                args: Vec::new(),
                assocs: vec![AssocConstraint {
                    name: String::from("Output"),
                    args: Vec::new(),
                    kind: AssocConstraintKind::Is(out_te.clone()),
                    span,
                }],
                span,
            });
            let kind = match crate::rust::next() {
                true => TypeExprKind::Impl(vec![bound]),
                false => old_checker::impl_type(&[bound], span),
            };
            let fut_ret = Some(TypeExpr { kind, span });
            let moved = match crate::rust::next() {
                true => moved_params(&mut params),
                false => Vec::new(),
            };
            let wrapped_body = body.map(|blk| {
                let bsp = blk.span;
                let async_expr = Expr {
                    kind: ExprKind::Async(Box::new(AsyncExpr {
                        is_move: true,
                        // The result of the function tells it to the new checker.
                        ret: (!crate::rust::next()).then(|| Box::new(out_te.clone())),
                        body: async_body(moved, blk),
                        capture_all_locals: true,
                    })),
                    span: start.merge(bsp),
                };
                Block {
                    items: None,
                    stmts: Vec::new(),
                    tail: Some(Box::new(async_expr)),
                    span: bsp,
                }
            });
            (wrapped_body, fut_ret)
        } else {
            (body, ret)
        };
        Ok(FnDecl {
            name,
            name_span,
            generics,
            where_clause,
            where_assoc_bounds,
            where_trait_bounds,
            is_unsafe,
            is_const,
            abi,
            params: params.into(),
            is_variadic,
            ret,
            body: body.map(alloc::rc::Rc::new),
            span: start.merge(end),
            unstable: None,
        })
    }

    fn is_self_param(&self) -> bool {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::And {
            idx += 1;
            if matches!(self.peek(idx).kind, TokenKind::Lifetime(_)) {
                idx += 1;
            }
        }
        if self.peek(idx).kind == TokenKind::Kw(Kw::Mut) {
            idx += 1;
        }
        self.peek(idx).kind == TokenKind::Kw(Kw::SelfLower)
            && self.peek(idx + 1).kind != TokenKind::Colon
    }

    fn is_typed_self_param(&self) -> bool {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::Kw(Kw::Mut) {
            idx += 1;
        }
        self.peek(idx).kind == TokenKind::Kw(Kw::SelfLower)
            && self.peek(idx + 1).kind == TokenKind::Colon
    }

    fn parse_struct_decl(&mut self, start: Span) -> Result<StructDecl, RustError> {
        self.expect_kw(Kw::Struct)?;
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        let where_clause;
        let (kind, end) = if self.at(&TokenKind::LParen) {
            let (fields, _) = self.parse_tuple_fields()?;
            where_clause = self.parse_where_clause()?;
            let end = self.expect(&TokenKind::Semi)?;
            (StructKind::Tuple(fields), end)
        } else {
            where_clause = self.parse_where_clause()?;
            if self.at(&TokenKind::LBrace) {
                let (fields, end) = self.parse_named_fields()?;
                (StructKind::Named(fields), end)
            } else {
                let end = self.expect(&TokenKind::Semi)?;
                (StructKind::Unit, end)
            }
        };
        let where_bounds = self.old_where_bounds(&where_clause, &mut generics);
        Ok(StructDecl {
            name,
            generics,
            where_clause,
            where_bounds,
            kind,
            span: start.merge(end),
        })
    }

    fn parse_named_fields(&mut self) -> Result<(Vec<FieldDecl>, Span), RustError> {
        self.expect(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let fstart = self.cur().span;
            let vis = self.parse_vis()?;
            let (name, _) = self.expect_ident()?;
            self.expect(&TokenKind::Colon)?;
            let ty = self.parse_type()?;
            let mut fend = ty.span;
            let default = if self.eat(&TokenKind::Eq) {
                let d = self.parse_expr()?;
                fend = d.span;
                Some(d)
            } else {
                None
            };
            if self.env.cfg.attrs_enabled(&attrs) {
                fields.push(FieldDecl {
                    attrs,
                    vis,
                    name,
                    ty,
                    default,
                    span: fstart.merge(fend),
                });
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok((fields, end))
    }

    fn parse_tuple_fields(&mut self) -> Result<(Vec<TupleFieldDecl>, Span), RustError> {
        self.expect(&TokenKind::LParen)?;
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let fstart = self.cur().span;
            let vis = self.parse_vis()?;
            let ty = self.parse_type()?;
            let fend = ty.span;
            if self.env.cfg.attrs_enabled(&attrs) {
                fields.push(TupleFieldDecl {
                    attrs,
                    vis,
                    ty,
                    span: fstart.merge(fend),
                });
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RParen)?;
        Ok((fields, end))
    }

    fn parse_enum_decl(&mut self, start: Span) -> Result<EnumDecl, RustError> {
        self.expect_kw(Kw::Enum)?;
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        let where_clause = self.parse_where_clause()?;
        let where_bounds = self.old_where_bounds(&where_clause, &mut generics);
        self.expect(&TokenKind::LBrace)?;
        let mut variants = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let vstart = self.cur().span;
            let (vname, mut vend) = self.expect_ident()?;
            let kind = if self.at(&TokenKind::LBrace) {
                let (fields, end) = self.parse_named_fields()?;
                vend = end;
                StructKind::Named(fields)
            } else if self.at(&TokenKind::LParen) {
                let (fields, end) = self.parse_tuple_fields()?;
                vend = end;
                StructKind::Tuple(fields)
            } else {
                StructKind::Unit
            };
            let discriminant = if self.eat(&TokenKind::Eq) {
                let e = self.parse_expr()?;
                vend = e.span;
                Some(e)
            } else {
                None
            };
            if self.env.cfg.attrs_enabled(&attrs) {
                let is_default = attrs
                    .iter()
                    .any(|a| a.path.last().map(String::as_str) == Some("default"));
                variants.push(VariantDecl {
                    attrs,
                    name: vname,
                    kind,
                    discriminant,
                    is_default,
                    span: vstart.merge(vend),
                });
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(EnumDecl {
            name,
            generics,
            where_clause,
            where_bounds,
            variants,
            span: start.merge(end),
        })
    }

    fn parse_union_decl(&mut self, start: Span) -> Result<UnionDecl, RustError> {
        self.bump(); // contextual keyword `union`
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        let where_clause = self.parse_where_clause()?;
        let where_bounds = self.old_where_bounds(&where_clause, &mut generics);
        let (fields, end) = self.parse_named_fields()?;
        Ok(UnionDecl {
            name,
            generics,
            where_clause,
            where_bounds,
            fields,
            span: start.merge(end),
        })
    }

    fn parse_const_decl(&mut self, start: Span) -> Result<ConstDecl, RustError> {
        self.expect_kw(Kw::Const)?;
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(&TokenKind::Eq)?;
        let init = Rc::new(self.parse_expr()?);
        let end = self.expect(&TokenKind::Semi)?;
        Ok(ConstDecl {
            name,
            ty,
            init,
            span: start.merge(end),
        })
    }

    pub(super) fn parse_static_decl(
        &mut self,
        is_extern_item: bool,
        start: Span,
    ) -> Result<StaticDecl, RustError> {
        self.expect_kw(Kw::Static)?;
        let is_mut = self.eat_kw(Kw::Mut);
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::Colon)?;
        let ty = self.parse_type()?;
        let init = if is_extern_item || self.at(&TokenKind::Semi) {
            None
        } else {
            self.expect(&TokenKind::Eq)?;
            Some(Rc::new(self.parse_expr()?))
        };
        let end = self.expect(&TokenKind::Semi)?;
        Ok(StaticDecl {
            name,
            is_mut,
            ty,
            init,
            span: start.merge(end),
        })
    }

    fn parse_extern_block(&mut self) -> Result<ExternBlock, RustError> {
        let start = self.cur().span;
        let _ = self.eat_kw(Kw::Unsafe);
        self.expect_kw(Kw::Extern)?;
        let abi = if let TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) = &self.cur().kind {
            let a = s.clone();
            self.bump();
            Some(a)
        } else {
            Some(String::from("C"))
        };
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut items = Vec::new();
        self.parse_body(&mut items, Self::parse_extern_item)?;
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(ExternBlock {
            abi,
            items,
            span: start.merge(end),
        })
    }

    fn parse_extern_item(
        &mut self,
        attrs: Vec<Attr>,
        items: &mut Vec<Item>,
    ) -> Result<(), RustError> {
        let start = self.cur().span;
        let vis = self.parse_vis()?;
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "safe") || self.at_kw(Kw::Unsafe)
        {
            self.bump();
        }
        let (kind, span) = if self.at_kw(Kw::Static) {
            let decl = self.parse_static_decl(true, start)?;
            let span = decl.span;
            (ItemKind::Static(Box::new(decl)), span)
        } else if self.eat_kw(Kw::Type) {
            let (name, _) = self.expect_ident()?;
            let span = start.merge(self.expect(&TokenKind::Semi)?);
            let decl = StructDecl {
                name,
                generics: Vec::new(),
                where_clause: Vec::new(),
                where_bounds: WhereBounds::default(),
                kind: StructKind::Named(Vec::new()),
                span,
            };
            (ItemKind::Struct(Box::new(decl)), span)
        } else {
            let decl = self.parse_fn_decl(true, start)?;
            let span = decl.span;
            (ItemKind::Fn(Box::new(decl)), span)
        };
        items.push(Item {
            attrs,
            vis,
            is_default: false,
            kind,
            span,
            blocks: ThinVec::new(),
        });
        Ok(())
    }

    fn parse_trait_decl(&mut self, start: Span) -> Result<TraitDecl, RustError> {
        self.expect_kw(Kw::Trait)?;
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        let is_alias = self.eat(&TokenKind::Eq);
        let mut bounds = Vec::new();
        if is_alias || self.eat(&TokenKind::Colon) {
            bounds = self.parse_bounds()?;
        }
        let where_clause = self.parse_where_clause()?;
        let mut where_bounds = self.old_where_bounds(&where_clause, &mut generics);
        let supers = old_checker::supertraits(&bounds, start, &mut where_bounds);
        let mut items = Vec::new();
        let end = if is_alias {
            self.expect(&TokenKind::Semi)?
        } else {
            self.expect(&TokenKind::LBrace)?;
            let _ = self.parse_inner_attrs()?;
            self.parse_body(&mut items, |p, attrs, items| {
                p.in_item(|p| p.parse_trait_item(attrs, items))
            })?;
            self.expect(&TokenKind::RBrace)?
        };
        let (item_attrs, items) = items.into_iter().unzip();
        Ok(TraitDecl {
            name,
            generics,
            bounds,
            where_clause,
            supertraits: supers.traits,
            supertrait_bound_args: supers.trait_args,
            supertrait_assocs: supers.assocs,
            supertrait_fn_bound: supers.fn_bound,
            where_bounds,
            items,
            item_attrs,
            is_alias,
            message: None,
            is_auto: false,
            span: start.merge(end),
        })
    }

    fn parse_trait_item(
        &mut self,
        attrs: Vec<Attr>,
        items: &mut Vec<(Vec<Attr>, TraitItem)>,
    ) -> Result<(), RustError> {
        let start = self.cur().span;
        self.parse_vis()?;
        let item = if self.eat_kw(Kw::Type) {
            let (name, _) = self.expect_ident()?;
            let mut generics = self.parse_generic_params()?;
            let subject = TypeExpr::ident(&name, start);
            let mut bounds = Vec::new();
            if self.eat(&TokenKind::Colon) {
                bounds = self.parse_bounds()?;
            }
            let mut old = OldBounds::new(&subject, &bounds, &mut self.implied_bounds);
            for path in old.traits {
                if !old.trait_args.iter().any(|(p, _)| *p == path) {
                    old.trait_args.push((path, Vec::new()));
                }
            }
            let default = match self.eat(&TokenKind::Eq) {
                true => Some(self.parse_type()?),
                false => None,
            };
            let where_clause = self.parse_where_clause()?;
            self.old_where_bounds(&where_clause, &mut generics);
            TraitItem::Type {
                name,
                generics,
                bounds,
                where_clause,
                fn_bound: old.fn_bound.map(Box::new),
                trait_bound_args: old.trait_args,
                assoc_bounds: old.assocs,
                default,
                span: start.merge(self.expect(&TokenKind::Semi)?),
            }
        } else if self.at_kw(Kw::Const) && !self.is_fn_start() {
            self.bump();
            let (name, _) = self.expect_ident()?;
            self.expect(&TokenKind::Colon)?;
            let ty = self.parse_type()?;
            let default = match self.eat(&TokenKind::Eq) {
                true => Some(Rc::new(self.parse_expr()?)),
                false => None,
            };
            TraitItem::Const {
                name,
                ty,
                default,
                span: start.merge(self.expect(&TokenKind::Semi)?),
            }
        } else {
            let mut decl = self.parse_fn_decl_ex(false, true, start)?;
            decl.unstable = unstable_feature(&attrs);
            TraitItem::Fn(decl)
        };
        items.push((attrs, item));
        Ok(())
    }

    /// Makes each `impl Trait` in the type of a parameter a type parameter of the function.
    fn desugar_arg_impl(
        &mut self,
        mut ty: TypeExpr,
        generics: &mut Vec<GenericParam>,
        counter: &mut usize,
    ) -> TypeExpr {
        if !crate::rust::next() {
            let implied = &mut self.implied_bounds;
            return old_checker::desugar_arg_impl_trait(ty, generics, counter, implied);
        }
        ty.for_each_type(&mut |t| {
            let TypeExprKind::Impl(bounds) = &mut t.kind else {
                return;
            };
            let first = match bounds.first() {
                Some(Bound::Trait(b)) => b.path.last().map_or("", String::as_str),
                Some(Bound::Fn(f)) => f.kind.trait_name(),
                _ => "",
            };
            let name = names::unique(&format!("impl {first}"), *counter as u32);
            *counter += 1;
            let bounds = core::mem::take(bounds);
            t.kind = TypeExpr::ident(&name, t.span).kind;
            generics.push(OldBounds::default().param(name, bounds, None, t.span));
        });
        ty
    }

    fn parse_impl_block(
        &mut self,
        mut is_const_impl: bool,
        start: Span,
    ) -> Result<ImplBlock, RustError> {
        self.expect_kw(Kw::Impl)?;
        let mut generics = self.parse_generic_params()?;
        // `#![feature(const_trait_impl)]`: optional `const` / `[const]` trait impl qualifier.
        if self.at_kw(Kw::Const) {
            is_const_impl = true;
            self.bump();
        } else if self.at(&TokenKind::LBracket)
            && self.peek(1).kind == TokenKind::Kw(Kw::Const)
            && self.peek(2).kind == TokenKind::RBracket
        {
            is_const_impl = true;
            self.bump();
            self.bump();
            self.bump();
        }
        // `#![feature(negative_impls)]`: `impl !Trait for Ty {}`.
        let is_negative = self.eat(&TokenKind::Bang);
        let first_ty = self.parse_type()?;
        let trait_span = first_ty.span;
        let (trait_path, target) = if self.eat_kw(Kw::For) {
            let tp = match first_ty.kind {
                TypeExprKind::Path { segs, args } => (segs, args.into_vec()),
                _ => {
                    return Err(RustError::new(
                        Phase::Parse,
                        first_ty.span,
                        "expected trait path before `for` in `impl`",
                    ));
                }
            };
            let tgt = self.parse_type()?;
            (Some(tp), tgt)
        } else {
            (None, first_ty)
        };
        let where_clause = self.parse_where_clause()?;
        let WhereBounds {
            assocs: where_assoc_bounds,
            traits: where_trait_bounds,
        } = self.old_where_bounds(&where_clause, &mut generics);
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut items: Vec<Item> = Vec::new();
        self.parse_body(&mut items, |p, attrs, items| {
            let start = p.cur().span;
            let vis = p.parse_vis()?;
            items.push(p.parse_item_after_vis(attrs, vis, start)?);
            Ok(())
        })?;
        for item in &mut items {
            if let ItemKind::Fn(f) = &mut item.kind {
                f.is_const |= is_const_impl;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(ImplBlock {
            is_negative,
            is_default: items.iter().any(|i| i.is_default),
            generics,
            where_clause,
            where_assoc_bounds,
            where_trait_bounds,
            trait_path,
            trait_span,
            target,
            items,
            span: start.merge(end),
        })
    }

    /// Moves to the contents of the inline module `name`; `path` is the value of its `#[path]`.
    /// Returns the place of its declaration.
    pub(super) fn enter_module(&mut self, name: &str, path: Option<&str>) -> Place {
        let module = self.env.names.borrow_mut().child(self.place.module, name);
        let inner = Place {
            module,
            dirs: Rc::new(self.place.dirs.inline(name, path)),
            ..self.place.clone()
        };
        core::mem::replace(&mut self.place, inner)
    }

    /// Parses a module, or nothing if its inner attributes disable it.
    fn parse_module(
        &mut self,
        attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Vec<Item>, RustError> {
        self.expect_kw(Kw::Mod)?;
        let (name, end) = self.expect_ident()?;
        let (path, mut span) = (path_attr(&attrs), start.merge(end));
        let (open, contents, after);
        if self.eat(&TokenKind::Semi) {
            match self.parse_module_file(&name, path, span) {
                Ok(parsed) => (contents, after) = parsed,
                Err(errors) => {
                    // The rest of this file can have errors of its own.
                    self.env.errors.borrow_mut().extend(errors);
                    return Ok(Vec::new());
                }
            }
        } else {
            open = self.cursor.mark();
            self.expect(&TokenKind::LBrace)?;
            let outer = self.enter_module(&name, path);
            let (attrs, mut items) = (self.parse_inner_attrs()?, Vec::new());
            if !self.env.cfg.attrs_enabled(&attrs) {
                self.place = outer;
                self.cursor.reset(open);
                self.skip_delimited_group();
                return Ok(Vec::new());
            }
            while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                items.append(&mut self.parse_items_or_macro()?);
            }
            span = span.merge(self.expect(&TokenKind::RBrace)?);
            contents = (attrs, items);
            after = core::mem::replace(&mut self.place, outer).text;
        }
        let (inner, items) = contents;
        if !self.env.cfg.attrs_enabled(&inner) {
            return Ok(Vec::new());
        }
        if has_attr(&attrs, "macro_use") || has_attr(&inner, "macro_use") {
            self.place.text = after;
        }
        Ok(vec![Item {
            attrs,
            vis,
            is_default: false,
            kind: ItemKind::Mod(Box::new(ModDecl { name, items })),
            span,
            blocks: ThinVec::new(),
        }])
    }

    /// Parses the file of `mod name;`. Returns also the textual scope at its end.
    fn parse_module_file(
        &mut self,
        name: &str,
        path: Option<&str>,
        span: Span,
    ) -> Result<((Vec<Attr>, Vec<Item>), TextScope), Vec<RustError>> {
        let module = self.env.names.borrow_mut().child(self.place.module, name);
        let mut place = Place {
            module,
            ..self.place.clone()
        };
        let mut files = self.env.files.borrow_mut();
        let scanned = files.get_mut(&module).and_then(|files| files.pop_front());
        drop(files);
        let is_scanned = scanned.is_some();
        let file = match scanned {
            Some(file) => file,
            None => self.env.read_module(&self.place.dirs, name, path, span)?,
        };
        place.dirs = Rc::clone(&file.dirs);
        if !is_scanned {
            scan(self.env, file.stream, &file.tokens, place.clone());
        }
        let mut sub = Parser::new(self.env, Cow::Owned(file.tokens), place);
        sub.stream = file.stream;
        let contents = sub.parse_file()?;
        Ok((contents, sub.place.text))
    }

    pub(super) fn parse_use_tree(&mut self) -> Result<UseTree, RustError> {
        let tree = self.parse_use_subtree(true)?;
        self.env.note_imports(&tree);
        Ok(tree)
    }

    /// Parses a part of an import. No segment comes before the first one.
    fn parse_use_subtree(&mut self, is_first: bool) -> Result<UseTree, RustError> {
        while matches!(
            self.cur().kind,
            TokenKind::FragOpen(_) | TokenKind::FragClose(_)
        ) {
            self.bump();
        }
        let is_relative = matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Star);
        let root = match self.eat_path_root() {
            None if is_first && is_relative && self.starts_at_root(self.cur().span) => {
                Some(String::from(names::ROOT))
            }
            root => root.filter(|_| is_first),
        };
        let tree = self.parse_use_tree_after(is_first && root.is_none())?;
        Ok(match root {
            Some(prefix) => UseTree::Path {
                prefix,
                rest: Box::new(tree),
            },
            None => tree,
        })
    }

    fn parse_use_tree_after(&mut self, is_first: bool) -> Result<UseTree, RustError> {
        if self.eat(&TokenKind::Star) {
            return Ok(UseTree::Glob);
        }
        if self.eat(&TokenKind::LBrace) {
            let mut list = Vec::new();
            while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                list.push(self.parse_use_subtree(is_first)?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBrace)?;
            return Ok(UseTree::Group(list));
        }
        let mut root = self.eat_dollar_crate().unwrap_or_default();
        let seg = match root.pop() {
            Some(name) => name,
            None => self.expect_path_seg()?.0,
        };
        while matches!(
            self.cur().kind,
            TokenKind::FragOpen(_) | TokenKind::FragClose(_)
        ) {
            self.bump();
        }
        if self.eat(&TokenKind::ColonColon) {
            let rest = Box::new(self.parse_use_subtree(false)?);
            let tree = UseTree::Path { prefix: seg, rest };
            // The root of another crate has two segments.
            Ok(root.into_iter().fold(tree, |tree, prefix| UseTree::Path {
                prefix,
                rest: Box::new(tree),
            }))
        } else if self.eat_kw(Kw::As) {
            let (alias, _) = self.expect_ident()?;
            Ok(UseTree::Name {
                name: seg,
                alias: Some(alias),
            })
        } else {
            Ok(UseTree::Name {
                name: seg,
                alias: None,
            })
        }
    }
}

/// The statements that move the parameters of an `async` function into variables of its body.
/// They are dropped like the parameters of another function, and also if nothing uses them.
fn moved_params(params: &mut [FnParam]) -> Vec<Stmt> {
    let mut stmts = Vec::with_capacity(params.len());
    for (i, param) in params.iter_mut().enumerate() {
        match param {
            FnParam::SelfParam {
                is_ref,
                is_mut,
                span,
            } => {
                let is_mut = !*is_ref && core::mem::replace(is_mut, false);
                let mut pat = variable("self", is_mut, *span);
                move_param(i, &mut pat, *span, &mut stmts);
            }
            FnParam::Typed { pat, span, .. } => move_param(i, pat, *span, &mut stmts),
        }
    }
    stmts
}

/// Adds the statement that moves the parameter `index` into the variables of the pattern `param`,
/// which becomes that of one variable.
pub(super) fn move_param(index: usize, param: &mut Pat, span: Span, stmts: &mut Vec<Stmt>) {
    let mut declare = |pat: Pat, name: &str| {
        let segs = vec![String::from(name)];
        let args = PathArgs::EMPTY;
        let init = ExprKind::Path { segs, args };
        stmts.push(Stmt {
            kind: StmtKind::Let(Box::new(LetStmt {
                pat,
                ty: None,
                init: Some(Expr { kind: init, span }),
                else_blk: None,
                is_super: false,
            })),
            span,
        });
    };
    let name = match &param.kind {
        PatKind::Ident {
            by_ref: false,
            subpat: None,
            name,
            ..
        } => name.clone(),
        _ => {
            let name = names::unique("", index as u32);
            declare(variable(&name, false, span), &name);
            name
        }
    };
    let pat = core::mem::replace(param, variable(&name, false, span));
    declare(pat, &name);
}

/// The body of an `async` function or closure. Its temporaries end before the parameters.
pub(super) fn async_body(params: Vec<Stmt>, body: Block) -> Block {
    match params.is_empty() {
        true => body,
        false => Block {
            items: None,
            stmts: params,
            tail: Some(Box::new(block_expr(body))),
            span: Span::DUMMY,
        },
    }
}

fn variable(name: &str, is_mut: bool, span: Span) -> Pat {
    let kind = PatKind::Ident {
        is_mut,
        by_ref: false,
        name: String::from(name),
        subpat: None,
    };
    Pat { kind, span }
}

fn block_expr(b: Block) -> Expr {
    Expr {
        span: b.span,
        kind: ExprKind::Block {
            label: None,
            is_unsafe: false,
            block: Box::new(b),
        },
    }
}

/// The feature in `#[unstable(feature = "name")]`.
fn unstable_feature(attrs: &[Attr]) -> Option<Rc<str>> {
    let attr = attrs.iter().find(|a| a.path == ["unstable"])?;
    let AttrArgs::List(list) = &attr.args else {
        return None;
    };
    list.iter().find_map(|m| match m {
        AttrMeta::NameValue { key, val } if key == "feature" => Some(val.as_str().into()),
        _ => None,
    })
}

pub(super) fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs
        .iter()
        .any(|a| a.path.last().map(String::as_str) == Some(name))
}

/// The value of `#[path = ".."]`.
pub(super) fn path_attr(attrs: &[Attr]) -> Option<&str> {
    attrs.iter().find_map(|a| match &a.args {
        AttrArgs::EqStr(value) if a.path == ["path"] => Some(value.as_str()),
        _ => None,
    })
}

/// The places before `end` of the attributes of `macro_rules!` items.
fn nested_macros(c: &mut Cursor<'_>, end: Mark) -> Vec<Mark> {
    let mut found = Vec::new();
    let mut attrs = None;
    c.skip(1);
    while c.mark() < end {
        let at = c.mark();
        if c.cur().kind == TokenKind::Pound && c.peek(1).kind == TokenKind::LBracket {
            attrs.get_or_insert(at);
            c.skip(1);
            c.eat_group(Delim::Bracket);
            continue;
        }
        if let Some(first) = attrs.take()
            && matches!(&c.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
        {
            found.push(first);
        }
        c.skip(1);
    }
    found
}
