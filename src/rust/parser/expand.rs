//! Macro invocations: the macro that a name refers to, and what it expands to.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::bridge::Exchange;
use super::files::ModuleFile;
use super::forms::without_cfg;
use super::item::FnPlace;
use super::scan::Scanned;
use super::{Expansion, ParseEnv, Parser, Place};
use crate::rust::ast::{Attr, AttrArgs, ExprKind, Item, ItemKind};
use crate::rust::builtin_attrs;
use crate::rust::cursor::{Mark, Tokens};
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
pub(crate) struct Replaced<E> {
    /// What the macro makes of the item.
    pub made: E,
    /// The items of the derives before it.
    pub derived: E,
    /// The derives of the library before it, each with the item that it sees.
    pub derives: Vec<(Attr, Vec<Token>)>,
    pub tested: Tested,
}

/// What the attributes of an item name.
#[derive(Default)]
pub(super) struct Named {
    /// Whether nothing declares one of the macros, so far.
    pub is_unknown: bool,
    /// Whether one is a macro that takes the item.
    pub has_attribute: bool,
    /// Whether one is a derive macro that is not of the library.
    pub has_derive: bool,
}

/// The attributes `test` and `bench` before an attribute macro. It does not see them, and they
/// belong to the function that has the name of the item after it.
pub(crate) struct Tested {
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
        let (names, sources) = (self.env.names.borrow(), &self.env.sources);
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
        self.note_macro(&path);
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
    pub(super) fn expansion(
        &self,
        tokens: impl Into<Tokens<'a>>,
        allowed: &[String],
    ) -> Parser<'a> {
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
        let tokens = match mac {
            MacroRef::Std("include", _) => {
                let file = self.included_file(args, call.site.span)?;
                return Ok(Some(Expansion {
                    stream: file.stream,
                    tokens: file.tokens,
                    dirs: Some(file.dirs),
                    ..self.made(Vec::new(), &[])
                }));
            }
            MacroRef::Std("cfg_select", _) => self.eval_cfg_select(args, call.site.span)?,
            MacroRef::Std(..) | MacroRef::Builtin(_) => return Ok(None),
            mac => self.expand_macro(mac, Input::Bang(&args), call.site)?,
        };
        Ok(Some(self.made(tokens, mac.allowed())))
    }

    /// The items `tokens`, which macros that can use the unstable features `allowed` make here.
    fn made(&self, tokens: Vec<Token>, allowed: &[String]) -> Expansion {
        Expansion {
            id: self.new_expansion(),
            allowed: allowed.into(),
            helpers: Rc::default(),
            stream: self.env.new_stream(),
            tokens: Rc::new(tokens),
            dirs: None,
        }
    }

    /// The parser over what macros make here.
    pub(super) fn parser_of(&self, made: Expansion) -> Parser<'a> {
        let place = self.place.of(&made);
        let mut sub = self.sub_parser(made.tokens);
        (sub.place, sub.stream) = (place, made.stream);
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
            span: site.span.in_edition(mac.edition).allowing(&mac.allowed),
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
                add_helpers(&self.derived(attr).unwrap_or_default(), &mut helpers);
                return false;
            }
            let is_helper = matches!(&attr.path[..], [name] if helpers.contains(name));
            !is_helper && self.attribute_macro(attr).is_some()
        });
        at.map(|at| (at, helpers))
    }

    /// The macros that the attributes of an item name.
    pub(super) fn named_in(&self, attrs: &[Attr]) -> Named {
        let mut named = Named::default();
        let (mut helpers, mut others) = (self.place.helpers.to_vec(), Vec::new());
        for attr in attrs.iter().filter(|a| !is_builtin(a)) {
            match self.resolve_macro(&attr.path, MacroKind::Attr) {
                Some(MacroRef::Std("derive" | "derive_const", _)) => {
                    // The parse reports a list that is none.
                    let found = self.derived(attr).unwrap_or_default();
                    add_helpers(&found, &mut helpers);
                    for (.., found) in found {
                        named.is_unknown |= found.is_none();
                        named.has_derive |=
                            matches!(found, Some(MacroRef::Proc(_) | MacroRef::Rules(_)));
                    }
                }
                Some(MacroRef::Std(..) | MacroRef::Builtin(_)) => {}
                Some(_) => named.has_attribute = true,
                None => others.push(attr),
            }
        }
        named.is_unknown |= others.iter().any(|a| !self.is_inert(a, &helpers));
        named
    }

    /// The names of the attributes that belong to derives in an item with `attrs`.
    pub(super) fn helpers_of(&self, attrs: &[Attr]) -> Rc<[String]> {
        let mut derives = attrs.iter().filter(|a| self.is_derive(a)).peekable();
        if derives.peek().is_none() {
            return Rc::clone(&self.place.helpers);
        }
        let mut helpers = self.place.helpers.to_vec();
        for derive in derives {
            add_helpers(&self.derived(derive).unwrap_or_default(), &mut helpers);
        }
        helpers.into()
    }

    /// The paths that a `derive` names, with the macros that they mean.
    fn derived(&self, derive: &Attr) -> Result<Vec<Derived>, RustError> {
        let AttrArgs::Group(_, tokens) = &derive.args else {
            return Ok(Vec::new());
        };
        // A comma can end the list.
        let list = match tokens.split_last() {
            Some((last, rest)) if last.kind == TokenKind::Comma => rest,
            Some(_) => tokens,
            None => return Ok(Vec::new()),
        };
        let parts = parts_at_commas(list).map(|part| {
            if part.is_empty() {
                let message = "expected identifier, found `,`";
                return Err(RustError::new(Phase::Parse, derive.span, message));
            }
            let mut sub = self.sub_parser_slice(part);
            let (path, span) = sub.parse_simple_path()?;
            sub.note_macro(&path);
            if !sub.at_eof() {
                let message = "traits in `#[derive(...)]` don't accept arguments";
                return Err(RustError::new(Phase::Parse, sub.cur().span, message));
            }
            let found = self.resolve_macro(&path, MacroKind::Derive);
            Ok((path, span, found))
        });
        parts.collect()
    }

    /// What takes the place of the item after `attrs`, which start at the token `first`, if one
    /// of them invokes a macro. The scan knows it, except if the item is in a block.
    pub(super) fn replaced(
        &mut self,
        attrs: &[Attr],
        first: Mark,
    ) -> Result<Option<Replaced<Scanned>>, RustError> {
        let at = (self.stream, first);
        let scanned = self.env.replaced.borrow_mut().remove(&at);
        if scanned.is_some() {
            self.skip_item()?;
            return Ok(scanned);
        }
        let replaced = self.expand_attribute_macro(attrs, first)?;
        Ok(replaced.map(|r| r.scan(self.env, &self.place)))
    }

    /// Applies the first of `attrs`, which start at the token `first`, that invokes a macro
    /// to the item after them.
    pub(super) fn expand_attribute_macro(
        &mut self,
        attrs: &[Attr],
        first: Mark,
    ) -> Result<Option<Replaced<Expansion>>, RustError> {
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
        // A derive before the attribute sees the item as it is written, and is gone after that.
        let (mut derived, mut derives, mut allowed) = (Vec::new(), Vec::new(), Vec::new());
        let mut shown = None;
        while let Some(i) = active[..at].iter().position(|(a, _)| self.is_derive(a)) {
            let Derives { macros, rest } = self.split_derive(&active[i].1)?;
            let shown = match &mut shown {
                Some(shown) => shown,
                none => none.insert(self.derive_input(body)?),
            };
            let input = self.shown_to_derive(&active, i, shown);
            for (mac, site) in macros {
                derived.append(&mut self.expand_macro(&mac, Input::Derive(&input), site)?);
                allowed.extend_from_slice(mac.allowed());
            }
            let (derive, _) = active.remove(i);
            at -= 1;
            if let Some(mut tokens) = rest {
                let others = active.iter().filter(|(a, _)| !self.is_derive(a));
                tokens.extend(others.flat_map(|(_, tokens)| tokens).chain(body).cloned());
                derives.push((derive, tokens));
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
        let (attr, _) = active.remove(at);
        let Some(mac) = self.attribute_macro(&attr) else {
            return Ok(None);
        };
        let args = match &attr.args {
            AttrArgs::Group(_, args) => &args[..],
            _ => &[],
        };
        let site = CallSite {
            span: attr.span,
            context: attr.context,
        };
        // `cfg` has been decided.
        let item = without_cfg(&active).chain(body).cloned();
        let item = item.collect::<Vec<_>>();
        let made = self.expand_macro(&mac, Input::Attr(args, &item), site)?;
        Ok(Some(Replaced {
            made: Expansion {
                helpers: helpers.into(),
                ..self.made(made, mac.allowed())
            },
            derived: self.made(derived, &allowed),
            derives,
            tested,
        }))
    }

    /// The derives of the library in the attribute `derive` of the item with these tokens.
    pub(super) fn parse_derives(&self, derive: &Attr, item: Vec<Token>) -> Result<Item, RustError> {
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
        let at = (self.stream, first);
        let scanned = self.env.expansions.borrow_mut().remove(&at);
        let made = match scanned {
            Some(made) => made,
            None => {
                let made = self.derived_items((first, start))?;
                Scanned::new(self.env, made, &self.place)
            }
        };
        self.parse_expanded_items(made)
    }

    /// What the derive macros of an item make, whose attributes are the tokens from `first` to
    /// `start`. The item ends here.
    pub(super) fn derived_items(
        &self,
        (first, start): (Mark, Mark),
    ) -> Result<Expansion, RustError> {
        let (mut active, mut derived, mut allowed) = (Vec::new(), Vec::new(), Vec::new());
        self.active_attributes(&self.cursor.between(first, start), &mut active)?;
        let shown = self.derive_input(&self.cursor.since(start))?;
        for (i, (attr, tokens)) in active.iter().enumerate() {
            if !self.is_derive(attr) {
                continue;
            }
            let input = self.shown_to_derive(&active, i, &shown);
            for (mac, site) in self.split_derive(tokens)?.macros {
                derived.append(&mut self.expand_macro(&mac, Input::Derive(&input), site)?);
                allowed.extend_from_slice(mac.allowed());
            }
        }
        Ok(self.made(derived, &allowed))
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
            sub.note_macro(&segs);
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

    /// The item with the attributes `active` as the macros of the one at `derive` see it: without
    /// that one and those before it that derive as well. They see `item` of the rest.
    fn shown_to_derive(
        &self,
        active: &[(Attr, Vec<Token>)],
        derive: usize,
        item: &[Token],
    ) -> Vec<Token> {
        let attrs = active.iter().enumerate();
        let attrs = attrs.filter(|(i, (attr, _))| *i > derive || !self.is_derive(attr));
        let attrs = attrs.flat_map(|(_, attr)| without_cfg(core::slice::from_ref(attr)));
        attrs.chain(item).cloned().collect()
    }

    /// Splits attributes into those that they stand for, each with its tokens.
    pub(super) fn active_attributes(
        &self,
        tokens: &[Token],
        out: &mut Vec<(Attr, Vec<Token>)>,
    ) -> Result<(), RustError> {
        let mut sub = self.sub_parser_slice(tokens);
        while !sub.at_eof() {
            let start = sub.cursor.mark();
            let is_inner = sub.peek(1).kind == TokenKind::Bang;
            let attr = sub.parse_attr(is_inner)?;
            let tokens = &*sub.cursor.since(start);
            if attr.path != ["cfg_attr"] {
                out.push((attr, tokens.to_vec()));
                continue;
            }
            let tokens = visible(tokens);
            let (head, tail) = tokens.split_at(if is_inner { 3 } else { 2 });
            let [_, _, inner @ .., _, close] = tail else {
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
                    let attr = [head, part, core::slice::from_ref(close)].concat();
                    self.active_attributes(&attr, out)?;
                }
            }
        }
        Ok(())
    }

    /// Parses an expansion in item position. The `macro_rules!` items in it stay in scope.
    pub(super) fn parse_expanded_items(&mut self, made: Scanned) -> Result<Vec<Item>, RustError> {
        let mut sub = self.parser_of(made.into_expansion());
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

/// Adds the names of the attributes that belong to the derive macros `found`.
fn add_helpers(found: &[Derived], helpers: &mut Vec<String>) {
    for (.., found) in found {
        match found {
            Some(MacroRef::Proc(mac)) => helpers.extend_from_slice(&mac.helpers),
            Some(MacroRef::Std("Default", _)) => helpers.push("default".into()),
            Some(MacroRef::Std("CoercePointee", _)) => helpers.push("pointee".into()),
            _ => {}
        }
    }
}

/// Whether the name of the attribute is one of the language, which no macro can have.
pub(super) fn is_builtin(attr: &Attr) -> bool {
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
    parts_at_commas(tokens).filter(|part| !part.is_empty())
}

fn parts_at_commas(tokens: &[Token]) -> impl Iterator<Item = &[Token]> {
    let mut depth = 0usize;
    tokens.split(move |t| {
        if t.kind.is_open_delim().is_some() {
            depth += 1;
        } else if t.kind.is_close_delim().is_some() {
            depth = depth.saturating_sub(1);
        }
        depth == 0 && t.kind == TokenKind::Comma
    })
}
