//! The item-level scan of a crate, which runs before its parse. It follows the modules in
//! textual order, reads their files, and records the macros and the imports of each, so that
//! the parser resolves macro names in complete tables.

use alloc::borrow::Cow;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::expand::MacroCall;
use super::item::{has_attr, path_attr};
use super::{ParseEnv, Parser, Place};
use crate::rust::ast::*;
use crate::rust::cursor::Mark;
use crate::rust::diag::RustError;
use crate::rust::macro_names::{MacroKind, MacroRef, ProcMacro, TextScope, Unexpanded};
use crate::rust::macros::MacroDef;
use crate::rust::token::{Kw, Token, TokenKind};

/// An invocation in item position.
struct Call {
    /// The token stream of the invocation, and where in it the invocation starts.
    at: (u32, Mark),
    call: MacroCall,
    /// The place of the invocation, whose textual scope ends before it.
    place: Place,
    after: Unexpanded,
}

struct Scan<'a> {
    env: &'a ParseEnv<'a>,
    calls: Vec<Call>,
    /// The `macro_rules!` that the last item defines.
    defined: Option<Rc<MacroDef>>,
}

/// Scans the items of the token stream `stream`, which stand at `place`.
pub(super) fn scan(env: &ParseEnv<'_>, stream: u32, tokens: &[Token], place: Place) {
    let mut scan = Scan::new(env);
    scan.stream(stream, tokens, place);
    scan.expand_calls();
}

/// Scans the items that start at the tokens `starts` of `p`, those of a block. Returns the
/// `macro_rules!` among them with their starts.
pub(super) fn scan_items(p: &Parser<'_>, starts: &[Mark]) -> Vec<(Mark, Rc<MacroDef>)> {
    let mut scan = Scan::new(p.env);
    let (mut text, mut rules) = (p.place.text.clone(), Vec::new());
    for &start in starts {
        let tokens = p.cursor.from(start);
        let mut item = p.sub_parser_slice(&tokens);
        item.place.text = text;
        // The parse reports the error.
        let _ = scan.item(&mut item);
        rules.extend(scan.defined.take().map(|def| (start, def)));
        text = item.place.text;
    }
    scan.expand_calls();
    rules
}

impl<'a> Scan<'a> {
    fn new(env: &'a ParseEnv<'a>) -> Self {
        Self {
            env,
            calls: Vec::new(),
            defined: None,
        }
    }
}

impl Scan<'_> {
    /// Scans a stream of items. Returns the textual scope after them, and whether it goes on
    /// behind the module that they are the contents of.
    fn stream(&mut self, stream: u32, tokens: &[Token], place: Place) -> (TextScope, bool) {
        let mut p = Parser::new(self.env, Cow::Borrowed(tokens), place);
        p.stream = stream;
        let is_open = self.contents(&mut p);
        (p.place.text, is_open)
    }

    /// Scans the contents of a module up to its end or to an error, which the parse reports.
    /// Returns whether `#![macro_use]` marks the module.
    fn contents(&mut self, p: &mut Parser<'_>) -> bool {
        let Ok(attrs) = p.parse_inner_attrs() else {
            return false;
        };
        let is_enabled = self.env.cfg.attrs_enabled(&attrs);
        while is_enabled && !p.at_eof() && !p.at(&TokenKind::RBrace) {
            let start = p.cursor.mark();
            if self.item(p).is_err() || p.cursor.mark() == start {
                break;
            }
        }
        has_attr(&attrs, "macro_use")
    }

    fn item(&mut self, p: &mut Parser<'_>) -> Result<(), RustError> {
        let attrs = p.parse_outer_attrs()?;
        let is_enabled = self.env.cfg.attrs_enabled(&attrs);
        let vis = p.parse_vis()?;
        if p.at_macro_rules() {
            let def = Rc::new(p.parse_macro_rules(&attrs)?);
            if is_enabled {
                p.place.text.define(Rc::clone(&def));
                self.defined = Some(Rc::clone(&def));
                if has_attr(&attrs, "macro_export") {
                    self.env.names.borrow_mut().export(p.place.module, def);
                }
            }
        } else if p.at_decl_macro() {
            let def = p.parse_decl_macro(&attrs)?;
            if is_enabled {
                let name = def.name.clone();
                let mac = MacroRef::Rules(Rc::new(def));
                let mut names = self.env.names.borrow_mut();
                names.declare(p.place.module, &name, mac, vis);
            }
        } else if p.eat_kw(Kw::Use) {
            let tree = p.parse_use_tree()?;
            p.expect(&TokenKind::Semi)?;
            if is_enabled {
                let mut names = self.env.names.borrow_mut();
                names.import(p.place.module, &tree, vis, &p.place.text);
            }
        } else if p.at_kw(Kw::Extern) && p.peek(1).kind == TokenKind::Kw(Kw::Crate) {
            let (krate, _) = p.parse_extern_crate()?;
            if is_enabled {
                let alias = krate.alias.as_deref();
                let mut names = self.env.names.borrow_mut();
                names.extern_crate(p.place.module, &krate.name, alias, vis);
                if let Some(listed) = macro_use_names(&attrs) {
                    names.use_macros_of(p.place.module, &krate.name, listed);
                }
            }
        } else if p.at_kw(Kw::Mod) {
            self.module(p, &attrs, vis, is_enabled)?;
        } else if p.at_macro_call() {
            let at = (p.stream, p.cursor.mark());
            let call = p.parse_item_macro_call()?;
            if is_enabled {
                let call = Call {
                    at,
                    call,
                    place: p.place.clone(),
                    after: p.place.text.reserve(),
                };
                self.call(call);
            }
        } else {
            if is_enabled {
                self.declare_proc_macros(p, &attrs);
                if let Some(name) = p.item_name() {
                    let mut names = self.env.names.borrow_mut();
                    names.declare_item(p.place.module, name);
                }
            }
            for nested in p.skip_item()? {
                if is_enabled {
                    let tokens = p.cursor.from(nested);
                    let mut sub = p.sub_parser_slice(&tokens);
                    sub.place.module = self.env.names.borrow_mut().block(p.place.module);
                    // The parse reports the error.
                    let _ = self.item(&mut sub);
                }
            }
        }
        Ok(())
    }

    fn module(
        &mut self,
        p: &mut Parser<'_>,
        attrs: &[Attr],
        vis: Vis,
        is_enabled: bool,
    ) -> Result<(), RustError> {
        let start = p.expect_kw(Kw::Mod)?;
        let (name, end) = p.expect_ident()?;
        if is_enabled {
            let mut names = self.env.names.borrow_mut();
            let module = names.child(p.place.module, &name);
            names.set_vis(module, vis);
        }
        let (open, is_file) = (p.cursor.mark(), p.eat(&TokenKind::Semi));
        if !is_file {
            p.expect(&TokenKind::LBrace)?;
        }
        let path = path_attr(attrs);
        let (text, is_open) = if !is_enabled {
            (p.place.text.clone(), false)
        } else if is_file {
            let module = self.env.names.borrow_mut().child(p.place.module, &name);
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
            let place = p.enter_module(&name, path);
            let is_open = self.contents(p);
            (core::mem::replace(&mut p.place, place).text, is_open)
        };
        if !is_file {
            p.cursor.reset(open);
            p.cursor.skip_group();
        }
        if is_open || (is_enabled && has_attr(attrs, "macro_use")) {
            p.place.text = text;
        }
        Ok(())
    }

    /// Declares the macro of a function of a procedural macro crate.
    fn declare_proc_macros(&mut self, p: &Parser<'_>, attrs: &[Attr]) {
        let (Some(krate), true) = (self.env.crate_name, p.at_kw(Kw::Fn)) else {
            return;
        };
        let TokenKind::Ident(function) = &p.peek(1).kind else {
            return;
        };
        for attr in attrs {
            let (name, kind) = match attr.path.last().map(String::as_str) {
                Some("proc_macro") => (function, MacroKind::Bang),
                Some("proc_macro_attribute") => (function, MacroKind::Attr),
                Some("proc_macro_derive") => match &attr.args {
                    AttrArgs::List(metas) => match metas.first() {
                        Some(AttrMeta::Word(name)) => (name, MacroKind::Derive),
                        _ => continue,
                    },
                    _ => continue,
                },
                _ => continue,
            };
            let helpers = match &attr.args {
                AttrArgs::List(metas) if kind == MacroKind::Derive => metas.iter().find_map(|m| {
                    let AttrMeta::List { name, items } = m else {
                        return None;
                    };
                    let words = items.iter().filter_map(|m| match m {
                        AttrMeta::Word(word) => Some(word.clone()),
                        _ => None,
                    });
                    (name == "attributes").then(|| words.collect())
                }),
                _ => None,
            };
            let mac = MacroRef::Proc(Rc::new(ProcMacro {
                krate: String::from(krate),
                edition: self.env.part.edition,
                function: function.clone(),
                kind,
                helpers: helpers.unwrap_or_default(),
            }));
            let mut names = self.env.names.borrow_mut();
            names.declare(p.place.module, name, mac, Vis::Pub);
        }
    }

    /// Expands an invocation of a macro in textual scope; others wait for all imports.
    fn call(&mut self, call: Call) {
        let is_ready = match &call.call.path[..] {
            [name] => call.place.text.get(name).is_some() && !call.place.text.is_open(name),
            _ => false,
        };
        let waiting = if is_ready {
            self.expand_call(call, false)
        } else {
            Some(call)
        };
        self.calls.extend(waiting);
    }

    /// Expands the waiting invocations until the names of the rest do not change. Those of
    /// procedural macros, which define macros rarely, come last and only if a name is missing.
    fn expand_calls(&mut self) {
        let (mut is_final, mut with_proc) = (false, false);
        while !self.calls.is_empty() {
            let mut waiting = Vec::new();
            let mut progress = false;
            for call in core::mem::take(&mut self.calls) {
                // An earlier invocation may still define the name.
                let is_open =
                    matches!(&call.call.path[..], [name] if call.place.text.is_open(name));
                if is_open && !is_final {
                    waiting.push(call);
                    continue;
                }
                match self.expand_call(call, with_proc) {
                    None => {
                        progress = true;
                        with_proc = false;
                    }
                    Some(call) => waiting.push(call),
                }
            }
            waiting.append(&mut self.calls);
            self.calls = waiting;
            if progress {
                is_final = false;
            } else if !is_final {
                is_final = true;
            } else if !with_proc && self.calls.iter().any(|c| self.resolve(c).is_none()) {
                with_proc = true;
            } else {
                return;
            }
        }
    }

    fn resolve(&self, call: &Call) -> Option<MacroRef> {
        self.env.called_macro(&call.call, &call.place)
    }

    /// Scans the expansion of `call` and keeps it for the parse. Gives the call back if its
    /// macro is not found, or is procedural while `with_proc` is not set.
    fn expand_call(&mut self, call: Call, with_proc: bool) -> Option<Call> {
        let Some(mac) = self.resolve(&call) else {
            return Some(call);
        };
        if matches!(mac, MacroRef::Proc(_)) && !with_proc {
            return Some(call);
        }
        let mut place = call.place;
        let p = Parser::new(self.env, Cow::Borrowed(&[]), place.clone());
        // The parse expands the macro again if there is an error, and reports it.
        if let Ok(Some(expansion)) = p.expand_items(&mac, &call.call) {
            place = place.inside_macro();
            if let Some(dirs) = &expansion.dirs {
                place.dirs = Rc::clone(dirs);
            }
            let (text, _) = self.stream(expansion.stream, &expansion.tokens, place);
            call.after.expanded(text);
            // The parse of a block does not know the positions in this scan.
            if call.at.0 != 0 {
                let mut expansions = self.env.expansions.borrow_mut();
                expansions.insert(call.at, expansion);
            }
        } else {
            call.after.expanded(place.text);
        }
        None
    }
}

/// The names that `#[macro_use]` lists; `Some(None)` stands for all.
fn macro_use_names(attrs: &[Attr]) -> Option<Option<Vec<String>>> {
    let is_macro_use = |a: &&Attr| a.path.last().is_some_and(|name| name == "macro_use");
    let AttrArgs::List(metas) = &attrs.iter().find(is_macro_use)?.args else {
        return Some(None);
    };
    let listed = metas.iter().filter_map(|m| match m {
        AttrMeta::Word(name) => Some(name.clone()),
        _ => None,
    });
    Some(Some(listed.collect()))
}
