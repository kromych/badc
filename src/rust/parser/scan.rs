//! The item-level scan of a crate, which runs before its parse. It follows the modules in
//! textual order, reads their files, and records the macros and the imports of each. What macros
//! make items of is expanded then, and scanned as well, so that the parser resolves macro names
//! in complete tables.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::expand::{MacroCall, Replaced, is_builtin};
use super::item::{allowed_by, path_attr};
use super::{Expansion, ParseEnv, Parser, Place};
use crate::rust::ast::*;
use crate::rust::cursor::{Mark, Tokens};
use crate::rust::diag::{Phase, RustError};
use crate::rust::macro_names::{MacroKind, MacroRef, ModId, ProcMacro, TextScope, Unexpanded};
use crate::rust::span::{Edition, Span};
use crate::rust::token::{Kw, Token, TokenKind};

/// Something in item position of which macros make items.
struct Waiting {
    /// The token stream that has it, and where it starts in that.
    at: (u32, Mark),
    source: Source,
    /// Its place, whose textual scope ends before it.
    place: Place,
    after: Unexpanded,
}

enum Source {
    Call(MacroCall),
    /// An item with attributes that can name macros, in the stream with these tokens.
    Item(Rc<Vec<Token>>),
}

/// What is expanded in one pass over all that waits. If nothing is, the next one takes more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// What has only names that nothing before it can define any more.
    Settled,
    /// Also what has a name that something before it could define, which waits for other names.
    Open,
    /// Also items with attributes that name nothing.
    Last,
}

/// Items that macros have made, and whose macros and imports are declared.
pub(crate) struct Scanned(Expansion);

struct Scan<'a> {
    env: &'a ParseEnv<'a>,
    waiting: Vec<Waiting>,
}

/// Scans the items of the token stream `stream`, which stand at `place`.
pub(super) fn scan(env: &ParseEnv<'_>, stream: u32, tokens: &Rc<Vec<Token>>, place: Place) {
    let mut scan = Scan::new(env);
    scan.stream(stream, tokens, place);
    scan.expand_waiting();
}

/// Scans the items that start at the tokens `starts` of `p`, those of a block.
pub(super) fn scan_items(p: &Parser<'_>, starts: &[Mark]) {
    let mut scan = Scan::new(p.env);
    let mut text = p.place.text.clone();
    for &start in starts {
        let mut item = p.at_mark(start);
        item.place.text = text;
        // The parse reports the error.
        let _ = scan.item(&mut item);
        text = item.place.text;
    }
    scan.expand_waiting();
}

impl Scanned {
    /// Scans what macros make at `place` during the parse.
    pub(super) fn new(env: &ParseEnv<'_>, made: Expansion, place: &Place) -> Self {
        let mut scan = Scan::new(env);
        let (made, _) = scan.expansion(made, place);
        scan.expand_waiting();
        made
    }

    pub(super) fn into_expansion(self) -> Expansion {
        self.0
    }
}

impl Replaced<Expansion> {
    /// The same for what takes the place of an item.
    pub(super) fn scan(self, env: &ParseEnv<'_>, place: &Place) -> Replaced<Scanned> {
        let mut scan = Scan::new(env);
        let (replaced, _) = scan.replacement(self, place);
        scan.expand_waiting();
        replaced
    }
}

impl<'a> Scan<'a> {
    fn new(env: &'a ParseEnv<'a>) -> Self {
        Self {
            env,
            waiting: Vec::new(),
        }
    }
}

impl Scan<'_> {
    /// Scans a stream of items. Returns the textual scope after them, and whether it goes on
    /// behind the module that they are the contents of.
    fn stream(&mut self, stream: u32, tokens: &Rc<Vec<Token>>, place: Place) -> (TextScope, bool) {
        let mut p = Parser::new(self.env, Tokens::Shared(Rc::clone(tokens)), place);
        p.stream = stream;
        let attrs = p.parse_inner_attrs();
        let is_open = self.contents(&mut p, attrs);
        (p.place.text, is_open)
    }

    /// Scans the items of a module with these inner attributes up to its end or to an error,
    /// which the parse reports. Returns whether `#![macro_use]` marks the module.
    fn contents(&mut self, p: &mut Parser<'_>, attrs: Result<Vec<Attr>, RustError>) -> bool {
        let Ok(attrs) = attrs else {
            return false;
        };
        let is_enabled = self.env.cfg.attrs_enabled(&attrs).unwrap_or(false);
        if is_enabled {
            self.note_prelude(p.place.module, &attrs);
        }
        while is_enabled && !p.at_eof() && !p.at(&TokenKind::RBrace) {
            let start = p.cursor.mark();
            if self.item(p).is_err() || p.cursor.mark() == start {
                break;
            }
        }
        has_attr(&attrs, "macro_use")
    }

    /// Reports a second macro with the name in a module.
    fn expect_new(&self, is_repeated: bool, name: &str, span: Span) {
        self.expect(!is_repeated, span, || {
            format!("the name `{name}` is defined multiple times")
        });
    }

    /// Reports an error if `is_right` is not so.
    fn expect(&self, is_right: bool, span: Span, message: impl FnOnce() -> String) {
        if !is_right {
            let error = RustError::new(Phase::Macro, span, message());
            self.env.errors.borrow_mut().push(error);
        }
    }

    /// Notes whether the attributes of a module keep the preludes out of it. That does not
    /// concern macros before 2018.
    fn note_prelude(&self, module: ModId, attrs: &[Attr]) {
        let is_out = has_attr(attrs, "no_implicit_prelude");
        if is_out && self.env.part.edition >= Edition::E2018 {
            self.env.names.borrow_mut().set_no_prelude(module);
        }
    }

    fn item(&mut self, p: &mut Parser<'_>) -> Result<(), RustError> {
        let at = p.position();
        let attrs = p.parse_outer_attrs()?;
        let is_enabled = self.env.cfg.attrs_enabled(&attrs).unwrap_or(false);
        if is_enabled && attrs.iter().all(is_builtin) {
            return self.declare(p, at, &attrs);
        }
        p.skip_item()?;
        if !is_enabled {
            return Ok(());
        }
        // An attribute macro can replace the item.
        let place = p.place.clone();
        self.waiting.push(Waiting {
            at,
            source: Source::Item(p.cursor.share()),
            place,
            after: p.place.text.reserve(),
        });
        Ok(())
    }

    /// Declares the item at `at` as it is. `p` is behind its attributes.
    fn declare(
        &mut self,
        p: &mut Parser<'_>,
        at: (u32, Mark),
        attrs: &[Attr],
    ) -> Result<(), RustError> {
        let start = p.cur().span;
        let vis = p.parse_vis()?;
        let is_exported = vis == Vis::Pub && p.place.module == self.env.root;
        if is_exported && self.env.is_macro_crate.get() {
            let is_macro = attrs.iter().any(|a| MacroKind::of_function(a).is_some());
            self.expect(is_macro, start, || {
                String::from(
                    "`proc-macro` crate types currently cannot export any items other than \
                     functions tagged with `#[proc_macro]`, `#[proc_macro_derive]`, or \
                     `#[proc_macro_attribute]`",
                )
            });
        }
        if p.at_macro_rules() {
            let def = Rc::new(p.parse_macro_rules(attrs)?);
            p.place.define(Rc::clone(&def));
            let mut rules = self.env.rules.borrow_mut();
            rules.insert(at, Rc::clone(&def));
            drop(rules);
            if def.is_exported {
                let (name, span) = (def.name.clone(), def.span);
                self.expect(!self.env.is_macro_crate.get(), span, || {
                    String::from(
                        "cannot export macro_rules! macros from a `proc-macro` crate type currently",
                    )
                });
                let is_repeated = self.env.names.borrow_mut().export(p.place.module, def);
                self.expect_new(is_repeated, &name, span);
            }
        } else if p.at_decl_macro() {
            let def = p.parse_decl_macro(attrs)?;
            let (name, span) = (def.name.clone(), def.span);
            let mac = MacroRef::Rules(Rc::new(def));
            let mut names = self.env.names.borrow_mut();
            let is_repeated = names.declare(p.place.module, &name, mac, p.place.decl(vis));
            drop(names);
            self.expect_new(is_repeated, &name, span);
        } else if p.eat_kw(Kw::Use) {
            let tree = p.parse_use_tree()?;
            p.expect(&TokenKind::Semi)?;
            let mut names = self.env.names.borrow_mut();
            names.import(p.place.module, &tree, p.place.decl(vis), &p.place.text);
        } else if p.at_kw(Kw::Extern) && p.peek(1).kind == TokenKind::Kw(Kw::Crate) {
            let (krate, _) = p.parse_extern_crate()?;
            let alias = krate.alias.as_deref();
            let mut names = self.env.names.borrow_mut();
            names.extern_crate(p.place.module, &krate.name, alias, p.place.decl(vis));
            if let Some(listed) = macro_use_names(attrs) {
                names.use_macros_of(p.place.module, &krate.name, listed);
            }
        } else if p.at_kw(Kw::Mod) {
            self.module(p, attrs, vis)?;
        } else if p.at_macro_call() {
            let at = p.position();
            let call = p.parse_item_macro_call()?;
            self.call(p, at, call);
        } else {
            self.declare_proc_macros(p, attrs);
            if let Some(name) = p.item_name() {
                let mut names = self.env.names.borrow_mut();
                names.declare_item(p.place.module, name);
            }
            for nested in p.skip_item()? {
                let mut sub = p.at_mark(nested);
                sub.place.module = self.env.names.borrow_mut().block(p.place.module);
                // The parse reports the error.
                let _ = self.item(&mut sub);
            }
        }
        Ok(())
    }

    fn module(&mut self, p: &mut Parser<'_>, attrs: &[Attr], vis: Vis) -> Result<(), RustError> {
        let start = p.expect_kw(Kw::Mod)?;
        let (name, end) = p.expect_ident()?;
        let mut names = self.env.names.borrow_mut();
        let module = names.child(p.place.module, &name);
        names.set_decl(module, p.place.decl(vis));
        drop(names);
        self.note_prelude(module, attrs);
        let (open, is_file) = (p.cursor.mark(), p.eat(&TokenKind::Semi));
        if !is_file {
            p.expect(&TokenKind::LBrace)?;
        }
        let path = path_attr(attrs);
        let (text, is_open) = if is_file {
            let span = start.merge(end);
            let file = self.env.read_module(&p.place.dirs, &name, path, span);
            let Ok(file) = file else {
                // The parse reports the error.
                return Ok(());
            };
            let place = Place {
                module,
                dirs: Rc::clone(&file.dirs),
                ..p.place.clone()
            };
            let after = self.stream(file.stream, &file.tokens, place);
            let mut files = self.env.files.borrow_mut();
            files.entry(module).or_default().push_back(file);
            after
        } else {
            let (place, attrs) = p.enter_module(&name, path);
            let is_open = self.contents(p, attrs);
            (core::mem::replace(&mut p.place, place).text, is_open)
        };
        if !is_file {
            p.cursor.reset(open);
            p.cursor.skip_group();
        }
        if is_open || has_attr(attrs, "macro_use") {
            p.place.text = text;
        }
        Ok(())
    }

    /// Declares the macro of a function of a procedural macro crate.
    fn declare_proc_macros(&mut self, p: &Parser<'_>, attrs: &[Attr]) {
        let (Some(krate), Some(at)) = (self.env.crate_name.as_deref(), p.fn_keyword()) else {
            return;
        };
        let TokenKind::Ident(function) = &p.peek(at + 1).kind else {
            return;
        };
        for attr in attrs {
            let Some(kind) = MacroKind::of_function(attr) else {
                continue;
            };
            let metas: Vec<Meta> = attr.args.metas().collect();
            let name = match (kind, metas.first()) {
                (MacroKind::Derive, Some(meta)) => meta.path[0].as_str(),
                (MacroKind::Derive, None) => continue,
                _ => function,
            };
            let helpers = metas.iter().find(|m| m.path == ["attributes"]);
            let helpers = helpers.filter(|_| kind == MacroKind::Derive);
            let helpers = helpers.map(|m| m.args.words().collect());
            let mac = MacroRef::Proc(Rc::new(ProcMacro {
                krate: String::from(krate),
                edition: self.env.part.edition,
                function: function.into(),
                kind,
                helpers: helpers.unwrap_or_default(),
                allowed: allowed_by(attrs),
            }));
            let mut names = self.env.names.borrow_mut();
            let is_repeated = names.declare(p.place.module, name, mac, p.place.decl(Vis::Pub));
            drop(names);
            self.expect_new(is_repeated, name, attr.span);
        }
    }

    /// Expands an invocation of a macro in textual scope; others wait for all imports.
    fn call(&mut self, p: &mut Parser<'_>, at: (u32, Mark), call: MacroCall) {
        let is_ready = match &call.path[..] {
            [name] => p.place.text.has(name) && !p.place.text.is_open(name),
            _ => false,
        };
        let waiting = Waiting {
            at,
            source: Source::Call(call),
            place: p.place.clone(),
            after: p.place.text.reserve(),
        };
        let rest = match is_ready {
            true => self.expand(waiting, Pass::Settled),
            false => Some(waiting),
        };
        self.waiting.extend(rest);
    }

    /// Expands what waits until the names of the rest do not change.
    fn expand_waiting(&mut self) {
        let mut pass = Pass::Settled;
        while !self.waiting.is_empty() {
            let mut rest = Vec::new();
            let mut has_progress = false;
            let mut next = core::mem::take(&mut self.waiting);
            next.reverse();
            while let Some(waiting) = next.pop() {
                let waiting = match pass == Pass::Settled && waiting.is_open() {
                    true => Some(waiting),
                    false => self.expand(waiting, pass),
                };
                has_progress |= waiting.is_none();
                rest.extend(waiting);
                // What the macro has made comes before the text after it.
                next.extend(self.waiting.drain(..).rev());
            }
            self.waiting = rest;
            pass = match pass {
                _ if has_progress => Pass::Settled,
                Pass::Settled => Pass::Open,
                Pass::Open => Pass::Last,
                Pass::Last => return,
            };
        }
    }

    /// Expands `waiting` and scans the items. Gives it back if nothing declares a macro of it, so
    /// far.
    fn expand(&mut self, waiting: Waiting, pass: Pass) -> Option<Waiting> {
        let after = match &waiting.source {
            Source::Call(call) => self.expand_call(&waiting, call),
            Source::Item(tokens) => self.expand_item(&waiting, tokens, pass),
        };
        let Some(after) = after else {
            return Some(waiting);
        };
        waiting.after.expanded(after);
        None
    }

    /// Returns the textual scope after the invocation.
    fn expand_call(&mut self, waiting: &Waiting, call: &MacroCall) -> Option<TextScope> {
        let place = &waiting.place;
        let mac = self.env.called_macro(call, place)?;
        let p = Parser::new(self.env, Tokens::Borrowed(&[]), place.clone());
        // The parse expands the macro again if there is an error, and reports it.
        let Ok(Some(made)) = p.expand_items(&mac, call) else {
            return Some(place.text.clone());
        };
        let (made, after) = self.expansion(made, place);
        self.env.expansions.borrow_mut().insert(waiting.at, made);
        Some(after)
    }

    /// Returns the textual scope after the item.
    fn expand_item(
        &mut self,
        waiting: &Waiting,
        tokens: &Rc<Vec<Token>>,
        pass: Pass,
    ) -> Option<TextScope> {
        let (at, place) = (waiting.at, &waiting.place);
        let tokens = Tokens::Shared(Rc::clone(tokens));
        let mut p = Parser::new(self.env, tokens, place.clone());
        p.stream = at.0;
        p.cursor.reset(at.1);
        // They have been parsed before.
        let attrs = p.parse_outer_attrs().unwrap_or_default();
        let named = p.named_in(&attrs);
        if named.is_unknown && pass != Pass::Last {
            return None;
        }
        let start = p.cursor.mark();
        // The parse expands the macros again if there is an error, and reports it.
        if named.has_attribute
            && let Ok(Some(replaced)) = p.expand_attribute_macro(&attrs, at.1)
        {
            let (replaced, after) = self.replacement(replaced, place);
            self.env.replaced.borrow_mut().insert(at, replaced);
            return Some(after);
        }
        p.cursor.reset(start);
        let declared = self.declare(&mut p, at, &attrs);
        if named.has_derive
            && declared.is_ok()
            && let Ok(made) = p.derived_items((at.1, start))
        {
            let (made, after) = self.expansion(made, &p.place);
            self.env.expansions.borrow_mut().insert(at, made);
            return Some(after);
        }
        Some(p.place.text)
    }

    /// Scans what macros make at `place`. Returns also the textual scope after it.
    fn expansion(&mut self, made: Expansion, place: &Place) -> (Scanned, TextScope) {
        let (after, _) = self.stream(made.stream, &made.tokens, place.of(&made));
        (Scanned(made), after)
    }

    fn replacement(
        &mut self,
        replaced: Replaced<Expansion>,
        place: &Place,
    ) -> (Replaced<Scanned>, TextScope) {
        let (made, text) = self.expansion(replaced.made, place);
        let place = Place {
            text,
            ..place.clone()
        };
        let (derived, after) = self.expansion(replaced.derived, &place);
        let replaced = Replaced {
            made,
            derived,
            derives: replaced.derives,
            tested: replaced.tested,
        };
        (replaced, after)
    }
}

impl Waiting {
    /// Whether something before it that waits can define a macro which it names.
    fn is_open(&self) -> bool {
        match &self.source {
            Source::Call(call) => {
                matches!(&call.path[..], [name] if self.place.text.is_open(name))
            }
            Source::Item(_) => false,
        }
    }
}

/// The names that all `#[macro_use]` list; `Some(None)` stands for every macro.
fn macro_use_names(attrs: &[Attr]) -> Option<Option<Vec<SpannedName>>> {
    let is_macro_use = |a: &&Attr| a.path.last().is_some_and(|name| name == "macro_use");
    let mut attrs = attrs.iter().filter(is_macro_use).peekable();
    attrs.peek()?;
    let mut listed = Vec::new();
    for attr in attrs {
        match attr.args {
            AttrArgs::Group(..) => listed.extend(attr.args.names()),
            _ => return Some(None),
        }
    }
    Some(Some(listed))
}
