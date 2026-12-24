//! Macro invocations: the macro that a name refers to, and what it expands to.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::files::ModuleFile;
use super::scan::scan;
use super::{Expansion, Parser};
use crate::rust::ast::{Attr, AttrArgs, AttrMeta, ExprKind, Item};
use crate::rust::cursor::Mark;
use crate::rust::diag::{Phase, RustError};
use crate::rust::lexer;
use crate::rust::macro_names::{MacroKind, MacroRef, ProcMacro};
use crate::rust::span::Span;
use crate::rust::token::{Token, TokenKind};

/// What an invocation stands for.
pub(crate) enum Invoked<'a> {
    /// The macro of the standard library with this name, which the parser evaluates on the
    /// arguments.
    Std(&'static str, Vec<Token>),
    /// The parser over the expansion.
    Expansion(Parser<'a>),
}

/// The attributes of the language, which no macro can shadow, except those that take part in
/// the resolution of macro names.
const BUILTIN_ATTRIBUTES: &[&str] = &[
    "allow",
    "automatically_derived",
    "cfg",
    "cold",
    "deny",
    "deprecated",
    "derive",
    "doc",
    "expect",
    "export_name",
    "forbid",
    "ignore",
    "inline",
    "link",
    "link_name",
    "link_section",
    "macro_export",
    "macro_use",
    "must_use",
    "no_mangle",
    "non_exhaustive",
    "path",
    "repr",
    "should_panic",
    "target_feature",
    "test",
    "track_caller",
    "unsafe",
    "used",
    "warn",
];

impl<'a> Parser<'a> {
    pub(crate) fn resolve_macro(&self, segs: &[String], kind: MacroKind) -> Option<MacroRef> {
        let names = self.env.names.borrow();
        names.resolve(self.place.module, &self.place.text, segs, kind)
    }

    pub(super) fn find_macro(&self, segs: &[String], span: Span) -> Result<MacroRef, RustError> {
        let found = self.resolve_macro(segs, MacroKind::Bang);
        found.ok_or_else(|| unknown_macro(&format!("macro `{}!`", segs.join("::")), span))
    }

    /// The parser over an expansion in the place of the invocation.
    pub(super) fn expansion(&self, tokens: Vec<Token>) -> Parser<'a> {
        let mut sub = self.sub_parser(tokens);
        sub.place.depth += 1;
        sub
    }

    pub(crate) fn invoke_macro(
        &self,
        segs: &[String],
        args: Vec<Token>,
        span: Span,
    ) -> Result<Invoked<'a>, RustError> {
        let expansion = match self.find_macro(segs, span)? {
            MacroRef::Std("cfg_select", _) => self.eval_cfg_select(args, span)?,
            MacroRef::Std(name, _) => return Ok(Invoked::Std(name, args)),
            mac => self.expand_macro(&mac, &args, span)?,
        };
        Ok(Invoked::Expansion(self.expansion(expansion)))
    }

    /// The items that an invocation of `mac` stands for, unless the parse makes them itself.
    pub(super) fn expand_items(
        &self,
        mac: &MacroRef,
        args: Vec<Token>,
        span: Span,
    ) -> Result<Option<Expansion>, RustError> {
        let (mut dirs, mut stream) = (None, 0);
        let tokens = match mac {
            MacroRef::Std("include", _) => {
                let file = self.included_file(args, span)?;
                (dirs, stream) = (Some(file.dirs), file.stream);
                file.tokens
            }
            MacroRef::Std("cfg_select", _) => self.eval_cfg_select(args, span)?,
            MacroRef::Std(..) => return Ok(None),
            mac => self.expand_macro(mac, &args, span)?,
        };
        if stream == 0 {
            stream = self.env.new_stream();
        }
        Ok(Some(Expansion {
            stream,
            tokens,
            dirs,
        }))
    }

    /// The parser over the items of an expansion that is scanned.
    pub(super) fn parser_of_items(&self, items: Expansion) -> Parser<'a> {
        let mut sub = self.expansion(items.tokens);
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
        parse: impl FnOnce(&mut Self) -> Result<T, RustError>,
    ) -> Result<T, RustError> {
        let parsed = parse(&mut self)?;
        let _ = self.eat(&TokenKind::Semi);
        if self.at_eof() {
            return Ok(parsed);
        }
        let (name, rest) = (segs.join("::"), self.cur().kind.to_source_string());
        let message = format!("the expansion of `{name}!` does not end before `{rest}`");
        Err(RustError::new(Phase::Macro, self.cur().span, message))
    }

    /// The expansion of a macro that is not of the standard library.
    pub(crate) fn expand_macro(
        &self,
        mac: &MacroRef,
        args: &[Token],
        span: Span,
    ) -> Result<Vec<Token>, RustError> {
        match mac {
            MacroRef::Rules(def) => self.expand_user_macro(def, args, span),
            MacroRef::Proc(mac) => self.expand_proc_macro(mac, args, None, span),
            MacroRef::Std(..) => Ok(Vec::new()),
        }
    }

    /// Runs a procedural macro; `item` is what an attribute applies to.
    fn expand_proc_macro(
        &self,
        mac: &ProcMacro,
        args: &[Token],
        item: Option<&[Token]>,
        span: Span,
    ) -> Result<Vec<Token>, RustError> {
        let fail = |why: &str| {
            let message = format!("procedural macro `{}`: {why}", mac.function);
            RustError::new(Phase::Macro, span, message)
        };
        self.check_depth(&mac.function, span)?;
        let host = self.env.host.ok_or_else(|| fail("not available"))?;
        let item = item.map(proc_macro_input);
        let source = host
            .expand(mac, &proc_macro_input(args), item.as_deref())
            .map_err(|why| fail(&why))?;
        let mut tokens = lexer::lex_text(&source)
            .map_err(|errors| fail(&format!("invalid expansion: {}", first(errors).message)))?;
        if tokens.last().is_some_and(|t| t.kind == TokenKind::Eof) {
            tokens.pop();
        }
        // TODO: keep the positions of the tokens that the macro got.
        for token in &mut tokens {
            token.span = span;
        }
        Ok(tokens)
    }

    fn proc_attribute(&self, attr: &Attr) -> Option<Rc<ProcMacro>> {
        if attr.path.len() == 1 && BUILTIN_ATTRIBUTES.contains(&attr.path[0].as_str()) {
            return None;
        }
        match self.resolve_macro(&attr.path, MacroKind::Attr) {
            Some(MacroRef::Proc(mac)) => Some(mac),
            _ => None,
        }
    }

    fn is_derive(&self, attr: &Attr) -> bool {
        matches!(attr.args, AttrArgs::List(_))
            && matches!(
                self.resolve_macro(&attr.path, MacroKind::Attr),
                Some(MacroRef::Std("derive" | "derive_const", _))
            )
    }

    /// Applies the first of `attrs`, which start at the token `first`, that is a procedural
    /// macro to the item after them. The parser over the expansion takes the place of the item.
    pub(super) fn expand_attribute_macro(
        &mut self,
        attrs: &[Attr],
        first: Mark,
    ) -> Result<Option<Parser<'a>>, RustError> {
        if !attrs.iter().any(|a| self.proc_attribute(a).is_some()) {
            return Ok(None);
        }
        let start = self.cursor.mark();
        let mut active = Vec::new();
        self.active_attributes(&self.cursor.since(first), &mut active)?;
        self.skip_item()?;
        let body = &*self.cursor.since(start);
        let item = |attrs: &[(Attr, Vec<Token>)]| {
            let attrs = attrs.iter().flat_map(|(_, tokens)| tokens);
            attrs.chain(body).cloned().collect::<Vec<_>>()
        };
        let (mut derived, mut derives) = (Vec::new(), 0);
        for i in 0..active.len() {
            let span = active[i].0.span;
            if let Some(mac) = self.proc_attribute(&active[i].0) {
                let (_, attr) = active.remove(i);
                let open = attr[2..]
                    .iter()
                    .position(|t| t.kind.is_open_delim().is_some());
                let args = open.map_or(&[][..], |open| &attr[open + 3..attr.len() - 2]);
                let mut out = self.expand_proc_macro(&mac, args, Some(&item(&active)), span)?;
                out.append(&mut derived);
                return Ok(Some(self.scanned_items(out)));
            }
            // A derive before the attribute sees the item as it is written.
            if self.is_derive(&active[i].0) {
                derives += 1;
                let (procs, rest) = self.split_derive(&active[i].1, span)?;
                let input = self.derive_input(&item(&active), derives)?;
                for mac in procs {
                    derived.append(&mut self.expand_proc_macro(&mac, &input, None, span)?);
                }
                active[i].1 = rest;
            }
        }
        Ok(None)
    }

    /// Expands the procedural derives of `item`, which starts at the token `first`. Those of the
    /// standard library stay in its attributes.
    pub(super) fn expand_derives(
        &mut self,
        item: &mut Item,
        first: Mark,
    ) -> Result<Vec<Item>, RustError> {
        let (mut procs, mut derives) = (Vec::new(), 0);
        for attr in &mut item.attrs {
            if !self.is_derive(attr) {
                continue;
            }
            derives += 1;
            let AttrArgs::List(metas) = &mut attr.args else {
                continue;
            };
            let mut kept = Vec::new();
            for meta in core::mem::take(metas) {
                let AttrMeta::Word(path) = &meta else {
                    continue;
                };
                let segs: Vec<String> = path.split("::").map(String::from).collect();
                match self.resolve_macro(&segs, MacroKind::Derive) {
                    Some(MacroRef::Proc(mac)) => procs.push((mac, attr.span, derives)),
                    Some(MacroRef::Std(name, _)) => kept.push(AttrMeta::Word(String::from(name))),
                    Some(MacroRef::Rules(_)) => kept.push(meta),
                    None => {
                        let what = format!("derive macro `{path}`");
                        return Err(unknown_macro(&what, attr.span));
                    }
                }
            }
            *metas = kept;
        }
        if procs.is_empty() {
            return Ok(Vec::new());
        }
        let mut derived = Vec::new();
        for (mac, span, derives) in procs {
            let input = self.derive_input(&self.cursor.since(first), derives)?;
            derived.append(&mut self.expand_proc_macro(&mac, &input, None, span)?);
        }
        let sub = self.scanned_items(derived);
        self.parse_expanded_items(sub)
    }

    /// The parser over items that a macro made during the parse, after their scan.
    pub(super) fn scanned_items(&self, tokens: Vec<Token>) -> Parser<'a> {
        let mut sub = self.expansion(tokens);
        sub.stream = self.env.new_stream();
        scan(self.env, sub.stream, sub.cursor.all(), sub.place.clone());
        sub
    }

    /// Splits `#[derive(..)]` into the procedural macros that it names and an attribute with
    /// the rest.
    fn split_derive(
        &self,
        attr: &[Token],
        span: Span,
    ) -> Result<(Vec<Rc<ProcMacro>>, Vec<Token>), RustError> {
        let open = attr.iter().position(|t| t.kind == TokenKind::LParen);
        let open = open.unwrap_or(attr.len() - 2);
        let (head, tail) = (&attr[..=open], &attr[attr.len() - 2..]);
        let (mut procs, mut rest) = (Vec::new(), head.to_vec());
        for part in split_at_commas(&attr[open + 1..attr.len() - 2]) {
            let mut sub = self.sub_parser_slice(part);
            let (segs, _) = sub.parse_simple_path()?;
            match self.resolve_macro(&segs, MacroKind::Derive) {
                Some(MacroRef::Proc(mac)) => procs.push(mac),
                _ => {
                    rest.extend_from_slice(part);
                    rest.push(Token::new(TokenKind::Comma, span));
                }
            }
        }
        rest.extend_from_slice(tail);
        Ok((procs, rest))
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
            } else if self.env.cfg.attrs_enabled(&attrs) {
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
        self.skip_delimited_group();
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
                self.skip_delimited_group();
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
            let [pound, open, _, _, inner @ .., _, close] = tokens else {
                continue;
            };
            let mut parts = split_at_commas(inner);
            let Some(predicate) = parts.next() else {
                continue;
            };
            let mut predicate = self.sub_parser_slice(predicate);
            if self.env.cfg.eval_meta(&predicate.parse_attr_meta()?) {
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

fn first(mut errors: Vec<RustError>) -> RustError {
    errors.swap_remove(0)
}

fn unknown_macro(what: &str, span: Span) -> RustError {
    RustError::new(Phase::Macro, span, format!("unknown {what}"))
}

pub(super) fn misplaced_macro(segs: &[String], place: &str, span: Span) -> RustError {
    let message = format!("`{}!` does not expand to {place}", segs.join("::"));
    RustError::new(Phase::Macro, span, message)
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

/// The source text of macro arguments. Adjacent punctuation stays joined, and the characters
/// 2 and 3 enclose the invisible groups.
fn proc_macro_input(args: &[Token]) -> String {
    let is_punct = |s: &str| {
        let punct = |b: u8| b.is_ascii_punctuation() && !b"\"'()[]{}_\\`".contains(&b);
        !s.is_empty() && s.bytes().all(punct)
    };
    let mut out = String::new();
    // Whether the previous token is punctuation that the next one can follow without a space.
    let mut is_joint = false;
    for token in args {
        let text = match &token.kind {
            TokenKind::Eof => continue,
            TokenKind::FragOpen(_) | TokenKind::FragClose(_) => {
                let is_open = matches!(token.kind, TokenKind::FragOpen(_));
                out.push(if is_open { '\x02' } else { '\x03' });
                is_joint = false;
                continue;
            }
            _ => token.to_source_string(),
        };
        let punct = is_punct(&text);
        // Two tokens must not make up the start of a comment.
        let is_comment = out.ends_with('/') && text.starts_with(['/', '*']);
        if !out.is_empty() && !(is_joint && punct && !is_comment) {
            out.push(' ');
        }
        out.push_str(&text);
        is_joint = punct && token.is_joint;
    }
    out
}
