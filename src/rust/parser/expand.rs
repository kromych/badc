//! Macro invocations: the macro that a name refers to, and what it expands to.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::bridge::Exchange;
use super::files::ModuleFile;
use super::item::FnPlace;
use super::scan::scan;
use super::{Expansion, ParseEnv, Parser, Place};
use crate::rust::ast::{Attr, AttrArgs, ExprKind, Item, ItemKind};
use crate::rust::builtin_attrs;
use crate::rust::cursor::Mark;
use crate::rust::diag::{Phase, RustError};
use crate::rust::expansions::ExpansionId;
use crate::rust::hygiene::Context;
use crate::rust::macro_names::{MacroKind, MacroRef, ProcMacro, TextScope};
use crate::rust::macros::Input;
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::token::{Delim, Token, TokenKind};
use crate::rust::unstable::Unstable;

/// Where a macro is invoked, and the context of the names there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallSite {
    pub span: Span,
    pub context: Context,
}

/// `path!(args)`
pub(crate) struct MacroCall {
    pub path: Vec<String>,
    pub delim: Delim,
    pub args: Vec<Token>,
    pub site: CallSite,
}

/// What an invocation stands for.
pub(crate) enum Invoked<'a> {
    /// The macro of the standard library with this name, which the parser evaluates on the
    /// arguments.
    Std(&'static str),
    /// The parser over the expansion.
    Expansion(Box<Parser<'a>>),
}

/// A path in `#[derive(..)]`, its place, and the macro that it means.
type Derived = (Vec<String>, Span, Option<MacroRef>);

/// What `#[derive(..)]` names.
struct Derives {
    macros: Vec<(MacroRef, CallSite)>,
    /// An attribute with the traits that the compiler derives, if it names any.
    rest: Option<Vec<Token>>,
}

/// What takes the place of an item with an attribute macro.
pub(super) struct Replaced<'a> {
    /// What the macro makes of the item.
    pub made: Parser<'a>,
    /// The items of the derives before it.
    pub derived: Parser<'a>,
    /// Those of the library.
    pub derives: Vec<Item>,
    pub tested: Tested,
}

/// The attributes `test` and `bench` before an attribute macro. It does not see them, and they
/// belong to the function that has the name of the item after it.
pub(super) struct Tested {
    attrs: Vec<Attr>,
    name: Option<String>,
}

impl Tested {
    pub fn mark(self, items: &mut [Item]) -> Result<(), RustError> {
        let Some(first) = self.attrs.first() else {
            return Ok(());
        };
        let name = self.name.unwrap_or_default();
        let is_it = |item: &&mut Item| matches!(&item.kind, ItemKind::Fn(f) if f.name == name);
        let Some(item) = items.iter_mut().find(is_it) else {
            let message = format!("cannot find function `{name}` in this scope");
            return Err(RustError::new(Phase::Macro, first.span, message));
        };
        for attr in self.attrs {
            item.attrs.push(attr);
        }
        Ok(())
    }
}

impl ParseEnv<'_> {
    /// The macro that `call` invokes in `place`, or at the definition of the `macro` item whose
    /// body has the invocation.
    pub(super) fn called_macro(&self, call: &MacroCall, place: &Place) -> Option<MacroRef> {
        let names = self.names.borrow();
        let site = self.contexts.borrow().site_of(call.site.context);
        let (at, text) = match site {
            Some(site) => (site, &TextScope::default()),
            None => (place.module, &place.text),
        };
        let found = names.resolve(at, text, &call.path, MacroKind::Bang)?;
        Some(names.with_rules(found, call.site.span.edition()))
    }
}

impl<'a> Parser<'a> {
    pub(crate) fn resolve_macro(&self, segs: &[String], kind: MacroKind) -> Option<MacroRef> {
        let names = self.env.names.borrow();
        names.resolve(self.place.module, &self.place.text, segs, kind)
    }

    /// Reports the path of an invocation whose first name has several meanings.
    pub(super) fn check_name(
        &self,
        path: &[String],
        kind: MacroKind,
        site: CallSite,
    ) -> Result<(), RustError> {
        // Names in the body of a `macro` item are those of its definition.
        if self.env.contexts.borrow().site_of(site.context).is_some() {
            return Ok(());
        }
        let Place {
            module,
            text,
            within,
            ..
        } = &self.place;
        let (names, sources) = (self.env.names.borrow(), self.env.sources);
        let expansion = (&sources.expansions, *within);
        if !names.is_ambiguous((*module, text), path, kind, expansion) {
            return Ok(());
        }
        let first = path.iter().find(|name| **name != names::ROOT);
        let name = first.map_or("", |name| names::written(name));
        let message = format!("`{name}` is ambiguous");
        let span = sources.segment(site.span, 0);
        Err(RustError::new(Phase::Macro, span, message))
    }

    pub(super) fn find_macro(&self, call: &MacroCall) -> Result<MacroRef, RustError> {
        self.check_name(&call.path, MacroKind::Bang, call.site)?;
        let found = self.env.called_macro(call, &self.place);
        let what = || format!("macro `{}`", names::path(&call.path));
        found.ok_or_else(|| unknown_macro(&what(), call.site.span))
    }

    pub(super) fn parse_macro_call(&mut self) -> Result<MacroCall, RustError> {
        let context = self.cur().context;
        let (path, span) = self.parse_simple_path()?;
        self.finish_macro_call(path, CallSite { span, context })
    }

    /// The invocation of the macro `path`, which `site` has the place of, from the `!` on.
    pub(super) fn finish_macro_call(
        &mut self,
        path: Vec<String>,
        mut site: CallSite,
    ) -> Result<MacroCall, RustError> {
        self.expect(&TokenKind::Bang)?;
        let (delim, args, end) = self.parse_delim_group()?;
        site.span = site.span.merge(end);
        Ok(MacroCall {
            path,
            delim,
            args,
            site,
        })
    }

    /// The number of a new expansion of an invocation here.
    fn new_expansion(&self) -> ExpansionId {
        self.env.sources.expansions.add(self.place.within)
    }

    /// The parser over an expansion of `mac` in the place of the invocation.
    pub(super) fn expansion(&self, tokens: Vec<Token>, allowed: &[String]) -> Parser<'a> {
        let mut sub = self.sub_parser(tokens);
        sub.place = self.place.inside(self.new_expansion(), allowed);
        sub
    }

    pub(crate) fn invoke_macro(&self, call: &MacroCall) -> Result<Invoked<'a>, RustError> {
        let mac = self.find_macro(call)?;
        let expansion = match &mac {
            MacroRef::Std("cfg_select", _) => {
                self.eval_cfg_select(call.args.clone(), call.site.span)?
            }
            MacroRef::Std(name, _) => {
                if let Some(part) = Unstable::library_macro(name) {
                    self.gate_at(part, (call.site.span, call.site.context))?;
                }
                return Ok(Invoked::Std(name));
            }
            mac => self.expand_macro(mac, Input::Bang(&call.args), call.site)?,
        };
        let sub = self.expansion(expansion, mac.allowed());
        Ok(Invoked::Expansion(Box::new(sub)))
    }

    /// The items that an invocation of `mac` stands for, unless the parse makes them itself.
    pub(super) fn expand_items(
        &self,
        mac: &MacroRef,
        call: &MacroCall,
    ) -> Result<Option<Expansion>, RustError> {
        let args = call.args.clone();
        let (mut dirs, mut stream) = (None, 0);
        let tokens = match mac {
            MacroRef::Std("include", _) => {
                let file = self.included_file(args, call.site.span)?;
                (dirs, stream) = (Some(file.dirs), file.stream);
                file.tokens
            }
            MacroRef::Std("cfg_select", _) => self.eval_cfg_select(args, call.site.span)?,
            MacroRef::Std(..) | MacroRef::Builtin(_) => return Ok(None),
            mac => self.expand_macro(mac, Input::Bang(&args), call.site)?,
        };
        if stream == 0 {
            stream = self.env.new_stream();
        }
        Ok(Some(Expansion {
            id: self.new_expansion(),
            allowed: mac.allowed().into(),
            stream,
            tokens,
            dirs,
        }))
    }

    /// The parser over the items of an expansion that is scanned.
    pub(super) fn parser_of_items(&self, items: Expansion) -> Parser<'a> {
        let mut sub = self.sub_parser(items.tokens);
        sub.place = self.place.inside(items.id, &items.allowed);
        sub.stream = items.stream;
        if let Some(dirs) = items.dirs {
            sub.place.dirs = dirs;
        }
        sub
    }

    /// Parses an expansion that is one expression, pattern, or type.
    pub(super) fn parse_expansion<T>(
        mut self,
        segs: &[String],
        is_expr: bool,
        parse: impl FnOnce(&mut Self) -> Result<T, RustError>,
    ) -> Result<T, RustError> {
        if is_expr {
            // Its attributes are those of the whole expansion.
            self.whole_expr = Some((self.cursor.mark(), None));
        }
        let parsed = parse(&mut self)?;
        // TODO: a `;` after an expression is a lint, `semicolon_in_expressions_from_macros`.
        if is_expr {
            let _ = self.eat(&TokenKind::Semi);
        } else if self.at(&TokenKind::Semi) {
            let message = "macro expansion ignores `;` and any tokens following";
            return Err(RustError::new(Phase::Macro, self.cur().span, message));
        }
        if self.at_eof() {
            return Ok(parsed);
        }
        let (name, rest) = (names::path(segs), self.cur().kind.to_source_string());
        let message = format!("the expansion of `{name}!` does not end before `{rest}`");
        Err(RustError::new(Phase::Macro, self.cur().span, message))
    }

    /// The expansion of a macro that is not of the standard library.
    pub(crate) fn expand_macro(
        &self,
        mac: &MacroRef,
        input: Input<'_>,
        site: CallSite,
    ) -> Result<Vec<Token>, RustError> {
        let (args, item) = match input {
            Input::Bang(args) | Input::Derive(args) => (args, &[][..]),
            Input::Attr(args, item) => (args, item),
        };
        match mac {
            MacroRef::Rules(def) => self.expand_user_macro(def, input, site),
            MacroRef::Proc(mac) => self.expand_proc_macro(mac, args, item, site),
            MacroRef::Std(..) | MacroRef::Builtin(_) => Ok(Vec::new()),
        }
    }

    /// Runs a procedural macro; `item` is what an attribute applies to.
    fn expand_proc_macro(
        &self,
        mac: &ProcMacro,
        args: &[Token],
        item: &[Token],
        site: CallSite,
    ) -> Result<Vec<Token>, RustError> {
        let fail = |why: &str| {
            let message = format!("procedural macro `{}`: {why}", mac.function);
            RustError::new(Phase::Macro, site.span, message)
        };
        self.check_depth(&mac.function, site.span)?;
        let host = self.env.host.ok_or_else(|| fail("not available"))?;
        let own = CallSite {
            span: site.span.in_edition(mac.edition),
            ..site
        };
        let mut exchange = Exchange::new(self, own);
        let request = exchange.request(&mac.function, args, item);
        let tokens = host
            .expand(mac, &request, &mut |message| exchange.reply(message))
            .and_then(|()| exchange.finish())
            .map_err(|why| fail(&why))?;
        self.env.sources.note(&tokens);
        Ok(tokens)
    }

    /// The macro that `attr` invokes.
    fn attribute_macro(&self, attr: &Attr) -> Option<MacroRef> {
        if is_builtin(attr) {
            return None;
        }
        match self.resolve_macro(&attr.path, MacroKind::Attr) {
            Some(MacroRef::Std(..) | MacroRef::Builtin(_)) => None,
            found => found,
        }
    }

    fn is_derive(&self, attr: &Attr) -> bool {
        matches!(attr.args, AttrArgs::Group(Delim::Paren, _))
            && !is_builtin(attr)
            && matches!(
                self.resolve_macro(&attr.path, MacroKind::Attr),
                Some(MacroRef::Std("derive" | "derive_const", _))
            )
    }

    fn is_test(&self, attr: &Attr) -> bool {
        let found = self.resolve_macro(&attr.path, MacroKind::Attr);
        !is_builtin(attr) && matches!(found, Some(MacroRef::Std("test" | "bench", _)))
    }

    /// The number of the first attribute that invokes a macro, and the attributes that
    /// belong to a derive before it, which are no macros.
    fn first_attribute_macro(&self, attrs: &[(Attr, Vec<Token>)]) -> Option<(usize, Vec<String>)> {
        let mut helpers = self.place.helpers.to_vec();
        let at = attrs.iter().position(|(attr, _)| {
            if self.is_derive(attr) {
                self.add_helpers(attr, &mut helpers);
                return false;
            }
            let is_helper = matches!(&attr.path[..], [name] if helpers.contains(name));
            !is_helper && self.attribute_macro(attr).is_some()
        });
        at.map(|at| (at, helpers))
    }

    /// Adds the names of the attributes that belong to the macros of `derive`.
    fn add_helpers(&self, derive: &Attr, helpers: &mut Vec<String>) {
        for (_, _, found) in self.derived(derive).unwrap_or_default() {
            match found {
                Some(MacroRef::Proc(mac)) => helpers.extend_from_slice(&mac.helpers),
                Some(MacroRef::Std("Default", _)) => helpers.push("default".into()),
                Some(MacroRef::Std("CoercePointee", _)) => helpers.push("pointee".into()),
                _ => {}
            }
        }
    }

    /// The names of the attributes that belong to derives in an item with `attrs`.
    pub(super) fn helpers_of(&self, attrs: &[Attr]) -> Rc<[String]> {
        let mut derives = attrs.iter().filter(|a| self.is_derive(a)).peekable();
        if derives.peek().is_none() {
            return Rc::clone(&self.place.helpers);
        }
        let mut helpers = self.place.helpers.to_vec();
        derives.for_each(|derive| self.add_helpers(derive, &mut helpers));
        helpers.into()
    }

    /// The paths that a `derive` names, with the macros that they mean.
    fn derived(&self, derive: &Attr) -> Result<Vec<Derived>, RustError> {
        let AttrArgs::Group(_, tokens) = &derive.args else {
            return Ok(Vec::new());
        };
        let parts = split_at_commas(tokens).map(|part| {
            let mut sub = self.sub_parser_slice(part);
            let (path, span) = sub.parse_simple_path()?;
            if !sub.at_eof() {
                let message = "traits in `#[derive(...)]` don't accept arguments";
                return Err(RustError::new(Phase::Parse, sub.cur().span, message));
            }
            let found = self.resolve_macro(&path, MacroKind::Derive);
            Ok((path, span, found))
        });
        parts.collect()
    }

    /// Applies the first of `attrs`, which start at the token `first`, that invokes a macro
    /// to the item after them.
    pub(super) fn expand_attribute_macro(
        &mut self,
        attrs: &[Attr],
        first: Mark,
    ) -> Result<Option<Replaced<'a>>, RustError> {
        if !attrs.iter().any(|a| self.attribute_macro(a).is_some()) {
            return Ok(None);
        }
        let start = self.cursor.mark();
        let mut active = Vec::new();
        self.active_attributes(&self.cursor.since(first), &mut active)?;
        let Some((mut at, helpers)) = self.first_attribute_macro(&active) else {
            return Ok(None);
        };
        self.skip_item()?;
        let body = &*self.cursor.since(start);
        let item = |attrs: &[(Attr, Vec<Token>)]| {
            let attrs = attrs.iter().flat_map(|(_, tokens)| tokens);
            attrs.chain(body).cloned().collect::<Vec<_>>()
        };
        // A derive before the attribute sees the item as it is written, and is gone after that.
        let (mut derived, mut derives, mut allowed) = (Vec::new(), Vec::new(), Vec::new());
        while let Some(i) = active[..at].iter().position(|(a, _)| self.is_derive(a)) {
            let Derives { macros, rest } = self.split_derive(&active[i].1)?;
            let input = self.derive_input(&item(&active), 1)?;
            for (mac, site) in macros {
                derived.append(&mut self.expand_macro(&mac, Input::Derive(&input), site)?);
                allowed.extend_from_slice(mac.allowed());
            }
            let (derive, _) = active.remove(i);
            at -= 1;
            if let Some(mut tokens) = rest {
                let others = active.iter().filter(|(a, _)| !self.is_derive(a));
                tokens.extend(others.flat_map(|(_, tokens)| tokens).chain(body).cloned());
                derives.push(self.parse_derives(tokens, &derive)?);
            }
        }
        let mut tests = Vec::new();
        while let Some(i) = active[..at].iter().position(|(a, _)| self.is_test(a)) {
            tests.push(active.remove(i).0);
            at -= 1;
        }
        let mut start = self.sub_parser_slice(body);
        start.parse_vis()?;
        let tested = Tested {
            attrs: tests,
            name: start.item_name().map(String::from),
        };
        let (attr, tokens) = active.remove(at);
        let Some(mac) = self.attribute_macro(&attr) else {
            return Ok(None);
        };
        let open = tokens[2..]
            .iter()
            .position(|t| t.kind.is_open_delim().is_some());
        let args = open.map_or(&[][..], |open| &tokens[open + 3..tokens.len() - 2]);
        let site = CallSite {
            span: attr.span,
            context: tokens[2].context,
        };
        let made = self.expand_macro(&mac, Input::Attr(args, &item(&active)), site)?;
        let mut made = self.scanned_items(made, mac.allowed());
        made.place.helpers = helpers.into();
        let derived = self.scanned_items(derived, &allowed);
        Ok(Some(Replaced {
            made,
            derived,
            derives,
            tested,
        }))
    }

    /// The derives of the library in the attribute `derive` of the item with these tokens.
    fn parse_derives(&self, item: Vec<Token>, derive: &Attr) -> Result<Item, RustError> {
        let mut sub = self.sub_parser(item);
        sub.place.has_open_attrs = true;
        let attrs = sub.parse_outer_attrs()?;
        let (start, vis) = (sub.cur().span, sub.parse_vis()?);
        let Some(Item {
            kind: ItemKind::Adt(decl),
            attrs,
            span,
            ..
        }) = sub.parse_item_after_vis(FnPlace::Free, attrs, vis, start)?
        else {
            let message = "`derive` may only be applied to `struct`s, `enum`s and `union`s";
            return Err(RustError::new(Phase::Parse, derive.span, message));
        };
        let mut item = Item::new(ItemKind::Derives(decl), span);
        item.attrs = attrs;
        let end = sub.cursor.mark();
        sub.expand_derives(&mut item, (end, end))?;
        Ok(item)
    }

    /// Expands the derives of `item`, whose attributes are the tokens from `first` to `start`.
    /// Those of the standard library stay in its attributes.
    pub(super) fn expand_derives(
        &mut self,
        item: &mut Item,
        (first, start): (Mark, Mark),
    ) -> Result<Vec<Item>, RustError> {
        let mut has_macros = false;
        for attr in &mut item.attrs {
            if !self.is_derive(attr) {
                let found = self.resolve_macro(&attr.path, MacroKind::Attr);
                let is_none = !matches!(found, Some(MacroRef::Std("derive" | "derive_const", _)));
                if is_none || matches!(attr.args, AttrArgs::Traits(_)) {
                    continue;
                }
                let message = "malformed `derive` attribute input";
                return Err(RustError::new(Phase::Parse, attr.span, message));
            }
            let mut kept = Vec::new();
            for (path, span, found) in self.derived(attr)? {
                match found {
                    Some(MacroRef::Proc(_) | MacroRef::Rules(_)) => has_macros = true,
                    Some(MacroRef::Std(name, _)) => kept.push(name),
                    Some(MacroRef::Builtin(_)) | None => {
                        let what = format!("derive macro `{}`", names::path(&path));
                        return Err(unknown_macro(&what, span));
                    }
                }
            }
            attr.args = AttrArgs::Traits(kept);
        }
        if !has_macros {
            return Ok(Vec::new());
        }
        let (mut active, mut derived, mut derives) = (Vec::new(), Vec::new(), 0);
        let mut allowed = Vec::new();
        self.active_attributes(&self.cursor.between(first, start), &mut active)?;
        for (attr, tokens) in &active {
            if !self.is_derive(attr) {
                continue;
            }
            derives += 1;
            for (mac, site) in self.split_derive(tokens)?.macros {
                let input = self.derive_input(&self.cursor.since(first), derives)?;
                derived.append(&mut self.expand_macro(&mac, Input::Derive(&input), site)?);
                allowed.extend_from_slice(mac.allowed());
            }
        }
        let sub = self.scanned_items(derived, &allowed);
        self.parse_expanded_items(sub)
    }

    /// The parser over items that a macro made during the parse, after their scan.
    pub(super) fn scanned_items(&self, tokens: Vec<Token>, allowed: &[String]) -> Parser<'a> {
        let sub = self.expansion(tokens, allowed);
        scan(self.env, sub.stream, sub.cursor.all(), sub.place.clone());
        sub
    }

    /// Splits `#[derive(..)]`.
    fn split_derive(&self, attr: &[Token]) -> Result<Derives, RustError> {
        let attr = &visible(attr)[..];
        let open = attr.iter().position(|t| t.kind == TokenKind::LParen);
        let open = open.unwrap_or(attr.len() - 2);
        let (head, tail) = (&attr[..=open], &attr[attr.len() - 2..]);
        let (mut macros, mut rest) = (Vec::new(), head.to_vec());
        for part in split_at_commas(&attr[open + 1..attr.len() - 2]) {
            let mut sub = self.sub_parser_slice(part);
            let context = sub.cur().context;
            let (segs, span) = sub.parse_simple_path()?;
            match self.resolve_macro(&segs, MacroKind::Derive) {
                Some(mac @ (MacroRef::Proc(_) | MacroRef::Rules(_))) => {
                    macros.push((mac, CallSite { span, context }));
                }
                _ => {
                    rest.extend_from_slice(part);
                    rest.push(Token::new(TokenKind::Comma, span));
                }
            }
        }
        let has_rest = rest.len() > head.len();
        rest.extend_from_slice(tail);
        let rest = has_rest.then_some(rest);
        Ok(Derives { macros, rest })
    }

    /// The tokens of an item as the macros of its attribute `derive` number `derives` see it:
    /// without the attributes `derive` up to that one and without what `#[cfg]` disables.
    fn derive_input(&self, item: &[Token], mut derives: usize) -> Result<Vec<Token>, RustError> {
        let mut sub = self.sub_parser_slice(item);
        let mut out = Vec::with_capacity(item.len());
        while !sub.at_eof() {
            let start = sub.cursor.mark();
            if sub.skip_macro_args() {
                out.extend_from_slice(&sub.cursor.since(start));
                continue;
            }
            let attrs = sub.parse_outer_attrs()?;
            if sub.cursor.mark() == start {
                out.push(sub.bump());
            } else if self.env.cfg.attrs_enabled(&attrs)? {
                let mut active = Vec::new();
                self.active_attributes(&sub.cursor.since(start), &mut active)?;
                active.retain(|(attr, _)| {
                    let is_past = derives > 0 && self.is_derive(attr);
                    derives -= usize::from(is_past);
                    !is_past && attr.path != ["cfg"]
                });
                out.extend(active.into_iter().flat_map(|(_, tokens)| tokens));
            } else {
                sub.skip_list_element();
            }
        }
        Ok(out)
    }

    /// Skips `name!(..)` or `macro_rules! name { .. }`, whose tokens have no attributes yet.
    fn skip_macro_args(&mut self) -> bool {
        let is_name = |i: usize| matches!(self.peek(i).kind, TokenKind::Ident(_));
        if !is_name(0) || self.peek(1).kind != TokenKind::Bang {
            return false;
        }
        let open = if is_name(2) { 3 } else { 2 };
        if self.peek(open).kind.is_open_delim().is_none() {
            return false;
        }
        self.cursor.skip(open);
        self.cursor.skip_group();
        true
    }

    /// Skips a field, variant, or parameter and the comma after it.
    fn skip_list_element(&mut self) {
        // The lists of generic arguments that are open.
        let mut angles = 0usize;
        while !self.at_eof() {
            let is_close = self.cur().kind.is_close_delim().is_some();
            if angles == 0
                && (is_close || self.at_first(&TokenKind::Gt) || self.eat(&TokenKind::Comma))
            {
                return;
            }
            if self.cur().kind.is_open_delim().is_some() {
                self.cursor.skip_group();
            } else if self.eat_first(&TokenKind::Lt) {
                angles += 1;
            } else if self.eat_first(&TokenKind::Gt) {
                angles -= 1;
            } else {
                self.cursor.skip(1);
            }
        }
    }

    /// Splits outer attributes into the attributes that they stand for, each with its tokens.
    fn active_attributes(
        &self,
        tokens: &[Token],
        out: &mut Vec<(Attr, Vec<Token>)>,
    ) -> Result<(), RustError> {
        let mut sub = self.sub_parser_slice(tokens);
        while !sub.at_eof() {
            let start = sub.cursor.mark();
            let attr = sub.parse_attr(false)?;
            let tokens = &*sub.cursor.since(start);
            if attr.path != ["cfg_attr"] {
                out.push((attr, tokens.to_vec()));
                continue;
            }
            let [pound, open, _, _, inner @ .., _, close] = &visible(tokens)[..] else {
                continue;
            };
            let mut parts = split_at_commas(inner);
            let Some(predicate) = parts.next() else {
                continue;
            };
            let mut predicate = self.sub_parser_slice(predicate);
            // The parse of the attributes reports what is no predicate.
            if self.env.cfg.holds(&predicate.parse_meta_item()?) == Ok(true) {
                for part in parts {
                    let around = [
                        core::slice::from_ref(pound),
                        core::slice::from_ref(open),
                        part,
                    ];
                    let mut attr = around.concat();
                    attr.push(close.clone());
                    self.active_attributes(&attr, out)?;
                }
            }
        }
        Ok(())
    }

    /// Parses an expansion in item position. The `macro_rules!` items in it stay in scope.
    pub(super) fn parse_expanded_items(
        &mut self,
        mut sub: Parser<'_>,
    ) -> Result<Vec<Item>, RustError> {
        let mut items = Vec::new();
        while !sub.at_eof() {
            items.append(&mut sub.parse_items_or_macro()?);
        }
        self.place.text = sub.place.text;
        Ok(items)
    }

    /// The strings that are the arguments of the macro `name`, at least one.
    pub(super) fn string_arguments(
        &self,
        name: &str,
        args: Vec<Token>,
        span: Span,
    ) -> Result<Vec<String>, RustError> {
        let mut sub = self.sub_parser(args);
        let mut texts = Vec::new();
        while !sub.at_eof() {
            let arg = sub.parse_expr()?;
            let ExprKind::StrLit(text) = arg.kind else {
                let message = "expected a string literal";
                return Err(RustError::new(Phase::Macro, arg.span, message));
            };
            texts.push(text);
            if !sub.at_eof() {
                sub.expect(&TokenKind::Comma)?;
            }
        }
        if texts.is_empty() {
            let message = format!("`{name}!` takes a string literal");
            return Err(RustError::new(Phase::Macro, span, message));
        }
        Ok(texts)
    }

    /// The string that is the only argument of the macro `name`.
    pub(super) fn string_argument(
        &self,
        name: &str,
        args: Vec<Token>,
        span: Span,
    ) -> Result<String, RustError> {
        let mut texts = self.string_arguments(name, args, span)?;
        if texts.len() == 1 {
            return Ok(texts.remove(0));
        }
        let message = format!("`{name}!` takes one argument");
        Err(RustError::new(Phase::Macro, span, message))
    }

    /// The file that the argument of `include!` names.
    pub(super) fn included_file(
        &self,
        args: Vec<Token>,
        span: Span,
    ) -> Result<ModuleFile, RustError> {
        self.check_depth("include", span)?;
        let path = self.string_argument("include", args, span)?;
        let file = self.env.read_included(&self.place.dirs, &path, span);
        file.map_err(first)
    }
}

/// Whether the name of the attribute is one of the language, which no macro can have.
fn is_builtin(attr: &Attr) -> bool {
    matches!(&attr.path[..], [name] if builtin_attrs::find(name).is_some())
}

fn first(mut errors: Vec<RustError>) -> RustError {
    errors.swap_remove(0)
}

fn unknown_macro(what: &str, span: Span) -> RustError {
    RustError::new(
        Phase::Macro,
        span,
        format!("cannot find {what} in this scope"),
    )
}

pub(super) fn misplaced_macro(call: &MacroCall, place: &str) -> RustError {
    let message = format!("`{}!` does not expand to {place}", names::path(&call.path));
    RustError::new(Phase::Macro, call.site.span, message)
}

/// The tokens without the hidden borders of fragments.
fn visible(tokens: &[Token]) -> Vec<Token> {
    let visible = tokens.iter().filter(|t| !t.kind.is_hidden_border());
    visible.cloned().collect()
}

/// The nonempty parts of `tokens` between the commas that are outside of groups.
fn split_at_commas(tokens: &[Token]) -> impl Iterator<Item = &[Token]> {
    let mut depth = 0usize;
    let parts = tokens.split(move |t| {
        if t.kind.is_open_delim().is_some() {
            depth += 1;
        } else if t.kind.is_close_delim().is_some() {
            depth = depth.saturating_sub(1);
        }
        depth == 0 && t.kind == TokenKind::Comma
    });
    parts.filter(|part| !part.is_empty())
}
