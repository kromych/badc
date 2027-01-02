//! Bodies of functions and values of constants that are parsed when something asks for them.
//!
//! A program uses few of the functions in the crates that it depends on. The parse of such a
//! crate leaves out each body in which nothing can have a meaning outside of it. That shows in
//! its tokens: none of them begins an item, and the macros that it calls make none and read
//! nothing besides their input.

use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::OnceCell;

use super::item::Gives;
use super::{CrateEnv, ParseEnv, Parser, Place, is_segment};
use crate::rust::ast::{Block, Expr, Stmt};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::{CrateId, Hygiene, MacroId};
use crate::rust::lexer;
use crate::rust::macro_names::{MacroKind, MacroRef, ModId, TextScope};
use crate::rust::macros::{MacroDef, TemplateItem, delimiters};
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::text::Text;
use crate::rust::token::{Kw, Token, TokenKind};

/// The macros of the library that read a file or the environment, or stand for an item.
const OPEN_MACROS: [&str; 6] = [
    "env",
    "global_asm",
    "include",
    "include_bytes",
    "include_str",
    "option_env",
];

/// The fewest tokens of a value that is worth to be left for later.
const MIN_VALUE: usize = 16;

/// The body of a function or the value of a constant that the parse of its crate has left out.
pub struct LaterPart<T> {
    env: Rc<CrateEnv>,
    place: Place,
    text: PartText,
    pub(super) wrap: Option<Wrap>,
    part: OnceCell<Result<Rc<T>, RustError>>,
}

impl<T> core::fmt::Debug for LaterPart<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("LaterPart")
    }
}

enum PartText {
    /// This part of a file.
    File(Span),
    /// Tokens of an expansion.
    Made(Rc<Vec<Token>>),
}

/// What an `async` or a `gen` function has around its body.
pub struct Wrap {
    pub(super) gives: Gives,
    pub(super) moved: Vec<Stmt>,
    /// The variable that gets the values of `yield`.
    pub(super) out: Option<String>,
    pub(super) span: Span,
}

/// What can be parsed after its crate.
pub trait Deferred: Sized {
    fn parse(p: &mut Parser<'_>, wrap: Option<&Wrap>) -> Result<Self, RustError>;
}

impl Deferred for Expr {
    fn parse(p: &mut Parser<'_>, _: Option<&Wrap>) -> Result<Self, RustError> {
        let value = p.parse_expr()?;
        match p.at_eof() {
            true => Ok(value),
            false => Err(p.missing("`;`")),
        }
    }
}

impl Deferred for Block {
    fn parse(p: &mut Parser<'_>, wrap: Option<&Wrap>) -> Result<Self, RustError> {
        let out = wrap.and_then(|wrap| wrap.out.clone());
        let block = p.yielding_to(out, Parser::parse_block)?;
        Ok(match wrap {
            None => block,
            Some(wrap) => {
                let (moved, out) = (wrap.moved.clone(), wrap.out.clone());
                wrap.gives.body_of(block, moved, out, wrap.span)
            }
        })
    }
}

impl<T: Deferred> LaterPart<T> {
    pub(crate) fn get(&self) -> Result<&Rc<T>, RustError> {
        let part = self.part.get_or_init(|| self.parse().map(Rc::new));
        part.as_ref().map_err(RustError::clone)
    }

    fn parse(&self) -> Result<T, RustError> {
        let env = ParseEnv {
            of: Rc::clone(&self.env),
            host: None,
        };
        let tokens = match &self.text {
            PartText::File(span) => Rc::new(env.lex_part(*span)?),
            PartText::Made(tokens) => Rc::clone(tokens),
        };
        let mut p = Parser::new(&env, tokens.into(), self.place.clone());
        let part = T::parse(&mut p, self.wrap.as_ref())?;
        if let Some(error) = env.errors.take().into_iter().next() {
            return Err(error);
        }
        if let Some(item) = p.blocks.borrow().first().and_then(|b| b.items.first()) {
            // The driver sees the mark and parses all of it with the crates.
            self.env.sources.has_hidden_items.set(true);
            let message = "a macro makes an item of tokens that do not look like one";
            return Err(RustError::new(Phase::Parse, item.span, message));
        }
        Ok(part)
    }
}

/// What tokens can bring into the function that has them.
#[derive(Default)]
pub(super) struct Reach {
    /// Whether they can declare something with a meaning outside of a body.
    is_open: bool,
    /// The names with which their paths begin, without the words that mean no crate, and whether
    /// each can be one of a crate even if it is that of a module.
    roots: Vec<(Text, bool)>,
    /// The paths of the macros that they call.
    calls: Vec<Vec<String>>,
}

/// Whether the token `i` begins an item, or is what a macro can make one of.
fn begins_item(tokens: &[Token], i: usize) -> bool {
    let next = |kinds: &[TokenKind]| tokens.get(i + 1).is_some_and(|t| kinds.contains(&t.kind));
    let next_is = |word: &str| tokens.get(i + 1).is_some_and(|t| t.is_word(word));
    let before = i.checked_sub(1).map(|i| &tokens[i]);
    let is_after = |kind: TokenKind| before.is_some_and(|t| t.kind == kind);
    let at_closure =
        || next(&[TokenKind::Or, TokenKind::OrOr, TokenKind::Kw(Kw::Move)]) || next_is("async");
    match &tokens[i].kind {
        TokenKind::Kw(word) => match word {
            Kw::Enum | Kw::Impl | Kw::Mod | Kw::Struct | Kw::Trait | Kw::Type => true,
            // `use<'a>` is a part of a type.
            Kw::Use => !next(&[TokenKind::Lt]),
            Kw::Fn => !next(&[TokenKind::LParen]),
            Kw::Static => !at_closure(),
            Kw::Const => {
                let is_pointer =
                    is_after(TokenKind::Star) || before.is_some_and(|t| t.is_word("raw"));
                !is_pointer && !next(&[TokenKind::LBrace]) && !at_closure()
            }
            Kw::Extern => {
                let block = tokens.get(i + 2).map(|t| &t.kind);
                next(&[TokenKind::Kw(Kw::Crate), TokenKind::LBrace])
                    || block == Some(&TokenKind::LBrace)
            }
            _ => false,
        },
        TokenKind::Ident(name) if !tokens[i].is_raw => match name.as_str() {
            "macro" | "macro_rules" => true,
            "union" => {
                let is_member = is_after(TokenKind::Dot) || is_after(TokenKind::ColonColon);
                !is_member && !next(&[TokenKind::LParen])
            }
            _ => false,
        },
        _ => false,
    }
}

/// Whether the attribute at the `#` that is the token `i` can only concern what it stands at.
fn is_plain_attribute(tokens: &[Token], i: usize) -> bool {
    let Some([open, name]) = tokens.get(i + 1..i + 3) else {
        return false;
    };
    let known = [
        "allow", "cfg", "clippy", "deny", "expect", "forbid", "inline", "rustfmt", "warn",
    ];
    open.kind == TokenKind::LBracket && known.iter().any(|word| name.is_word(word))
}

impl Reach {
    /// That of `tokens`, in which `$crate` stands for `krate`.
    fn of(tokens: &[Token], krate: &str) -> Self {
        let mut reach = Self::default();
        let kind = |i: usize| tokens.get(i).map(|t| &t.kind);
        let mut i = 0;
        while i < tokens.len() {
            let is_attribute = tokens[i].kind == TokenKind::Pound;
            if begins_item(tokens, i) || is_attribute && !is_plain_attribute(tokens, i) {
                reach.is_open = true;
                return reach;
            }
            let is_absolute = tokens[i].kind == TokenKind::ColonColon;
            let first = i + usize::from(is_absolute);
            if !kind(first).is_some_and(is_segment) {
                i += 1;
                continue;
            }
            // A path up to its generic arguments, or a word.
            let goes_on = |i: usize| {
                kind(i) == Some(&TokenKind::ColonColon)
                    && kind(i + 1).is_some_and(is_segment)
                    && !begins_item(tokens, i + 1)
            };
            i = first + 1;
            while goes_on(i) {
                i += 2;
            }
            let is_path = i > first + 1 || kind(i) == Some(&TokenKind::ColonColon);
            let is_call = kind(i) == Some(&TokenKind::Bang)
                && kind(i + 1).is_some_and(|k| k.is_open_delim().is_some());
            if is_path {
                let root = match &tokens[first].kind {
                    TokenKind::Ident(name) => Some(name.clone()),
                    TokenKind::Kw(Kw::DollarCrate) => Some(krate.into()),
                    _ => None,
                };
                reach
                    .roots
                    .extend(root.map(|root| (root, is_absolute || is_call)));
            }
            if is_call && first > 0 && kind(first - 1) == Some(&TokenKind::Dollar) {
                reach.is_open = true;
                return reach;
            }
            if is_call {
                let names = tokens[first..i].iter().step_by(2).map(|t| match &t.kind {
                    TokenKind::Ident(name) => name.into(),
                    TokenKind::Kw(Kw::DollarCrate) => krate.into(),
                    TokenKind::Kw(word) => word.as_str().into(),
                    _ => String::new(),
                });
                let start = is_absolute.then(String::new).into_iter();
                reach.calls.push(start.chain(names).collect());
            }
        }
        reach
    }

    fn of_macro(def: &MacroDef, own: &CrateId) -> Self {
        let krate = match &def.krate {
            CrateId::Other(name) if def.krate != *own => names::crate_root(name),
            _ => String::from("crate"),
        };
        let mut tokens = Vec::new();
        for rule in def.rules.iter() {
            flatten(&rule.template, &mut tokens);
            tokens.push(Token::new(TokenKind::Semi, def.span));
        }
        Self::of(&tokens, &krate)
    }
}

/// Adds the tokens of a template, with each variable as `$name`.
fn flatten(items: &[TemplateItem], out: &mut Vec<Token>) {
    for item in items {
        match item {
            TemplateItem::Token(token) => out.push(token.clone()),
            TemplateItem::Group(delim, _, inner) => {
                let (open, close) = delimiters(*delim);
                out.push(Token::new(open, Span::DUMMY));
                flatten(inner, out);
                out.push(Token::new(close, Span::DUMMY));
            }
            TemplateItem::MetaVar(var, _, span) => {
                out.push(Token::new(TokenKind::Dollar, *span));
                out.push(Token::new(
                    TokenKind::Ident(var.name.as_str().into()),
                    *span,
                ));
            }
            TemplateItem::MetaVarExpr { raw, .. } => out.extend(raw.iter().cloned()),
            TemplateItem::Repeat { items, sep, .. } => {
                flatten(items, out);
                out.extend(sep.iter().cloned());
            }
        }
    }
}

impl ParseEnv<'_> {
    fn lex_part(&self, span: Span) -> Result<Vec<Token>, RustError> {
        let Some((_, source)) = self.sources.find(span.start()) else {
            return Ok(Vec::new());
        };
        let tokens = lexer::lex_part(&source, span);
        let first = |errors: Vec<RustError>| errors.into_iter().next();
        let unknown = || RustError::new(Phase::Lex, span, "the text of the body has changed");
        tokens.map_err(|errors| first(errors).unwrap_or_else(unknown))
    }

    fn reach_of(&self, def: &Rc<MacroDef>) -> Rc<Reach> {
        let known = self.reaches.borrow().get(&def.id).cloned();
        known.unwrap_or_else(|| {
            let reach = Rc::new(Reach::of_macro(def, &self.crate_id()));
            self.reaches.borrow_mut().insert(def.id, Rc::clone(&reach));
            reach
        })
    }
}

impl Parser<'_> {
    /// The body that comes next, past which this moves, and its place, if its parse can wait.
    /// There is no body if this only looks for the end of the function.
    pub(super) fn leave_body(&mut self) -> Option<(Option<LaterPart<Block>>, Span)> {
        if !self.env.leaves_parts || !self.at(&TokenKind::LBrace) {
            return None;
        }
        if self.is_dry() {
            let start = self.cur().span;
            self.cursor.skip_group();
            return Some((None, start.merge(self.prev_span())));
        }
        let (body, span) = self.leave(1, |p| p.cursor.skip_group())?;
        Some((Some(body), span))
    }

    /// The same for the value of a constant, up to the `;` behind it.
    pub(super) fn leave_value(&mut self) -> Option<LaterPart<Expr>> {
        let to_end = |p: &mut Self| {
            while !p.at(&TokenKind::Semi) && !p.at_eof() {
                p.cursor.skip_tree();
            }
        };
        self.leave(MIN_VALUE, to_end).map(|(value, _)| value)
    }

    /// Leaves out what `skip` moves past, if it has at least `min` tokens.
    fn leave<T>(
        &mut self,
        min: usize,
        skip: impl FnOnce(&mut Self),
    ) -> Option<(LaterPart<T>, Span)> {
        if !self.env.leaves_parts || self.is_dry() {
            return None;
        }
        let start = self.cursor.mark();
        skip(self);
        let tokens = self.cursor.between(start, self.cursor.end());
        if tokens.len() < min || !self.is_closed(&tokens) {
            drop(tokens);
            self.cursor.reset(start);
            return None;
        }
        let span = tokens[0].span.merge(tokens[tokens.len() - 1].span);
        let text = match self.place.depth {
            0 => PartText::File(span),
            _ => PartText::Made(Rc::new(tokens.into_owned())),
        };
        let part = LaterPart {
            env: Rc::clone(&self.env.of),
            place: self.place.clone(),
            text,
            wrap: None,
            part: OnceCell::new(),
        };
        Some((part, span))
    }

    /// Whether nothing in `tokens` has a meaning outside of them. Notes the crates that they
    /// can use.
    fn is_closed(&self, tokens: &[Token]) -> bool {
        // What to look at, with the module in which its names are looked up, if that is not here.
        let mut open: Vec<(Rc<Reach>, Option<ModId>)> =
            alloc::vec![(Rc::new(Reach::of(tokens, "crate")), None)];
        let (mut seen, mut all) = (BTreeSet::<MacroId>::new(), Vec::new());
        while let Some((reach, at)) = open.pop() {
            if reach.is_open {
                return false;
            }
            for path in &reach.calls {
                let names = self.env.names.borrow();
                let (module, text) = match at {
                    Some(module) => (module, &TextScope::default()),
                    None => (self.place.module, &self.place.text),
                };
                let found = names.resolve(module, text, path, MacroKind::Bang);
                let found = found.map(|mac| names.with_rules(mac, self.env.part.edition));
                match found {
                    Some(MacroRef::Rules(def)) => {
                        if seen.insert(def.id) {
                            let at = match def.hygiene {
                                Hygiene::Definition(module) => Some(module),
                                _ => at,
                            };
                            open.push((self.env.reach_of(&def), at));
                        }
                    }
                    Some(MacroRef::Std(name, _)) if !OPEN_MACROS.contains(&name) => {}
                    _ => return false,
                }
            }
            all.push((reach, at.unwrap_or(self.place.module)));
        }
        for (reach, at) in &all {
            for (root, is_crate) in &reach.roots {
                self.env.note_root(root, (!is_crate).then_some(*at));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::cell::RefCell;

    use super::super::{CfgContext, CrateEnv, ParseEnv};
    use crate::badc_codegen::target::Target;
    use crate::rust::LibrarySources;
    use crate::rust::ast::{FnBody, FnDecl, ItemKind, Part};
    use crate::rust::diag::RustError;
    use crate::rust::macro_names::MacroNames;
    use crate::rust::span::{Origin, SourceMap};

    /// The functions and constants of a crate, each with whether its body waits, and the first
    /// names of the paths in it.
    type Parts = (Vec<(String, bool)>, Vec<String>);

    /// Those of a crate that another one uses.
    fn parts(text: &str) -> Result<Parts, Vec<RustError>> {
        let sources = Rc::new(SourceMap::default());
        sources.add_library(&LibrarySources::default(), Target::host())?;
        let names = Rc::new(RefCell::new(MacroNames::new(&sources)?));
        let source = sources.add("lib.rs", text, Origin::Extern)?;
        let mut env = CrateEnv::new(&sources, &names, CfgContext::for_target(Target::host()));
        env.leaves_parts = true;
        env.part = Origin::Extern.into();
        let krate = ParseEnv::new(env, None).parse(&source)?;
        let mut found = Vec::new();
        for item in &krate.items {
            match &item.kind {
                ItemKind::Fn(f) => found.push((f.name.clone(), waits(f))),
                ItemKind::Const(c) => {
                    found.push((c.name.clone(), matches!(c.init, Part::Later(_))));
                    c.init.get()?;
                }
                _ => {}
            }
        }
        Ok((found, krate.path_roots.into_iter().collect()))
    }

    /// Whether the body waits. Parses it.
    fn waits(f: &FnDecl) -> bool {
        let Some(FnBody::Block(body)) = &f.body else {
            panic!("`{}` has no body", f.name);
        };
        let block = body.get().unwrap_or_else(|e| panic!("`{}`: {e:?}", f.name));
        assert!(
            block.tail.is_some() || !block.stmts.is_empty(),
            "{}",
            f.name
        );
        matches!(body, Part::Later(_))
    }

    #[test]
    fn a_body_waits_unless_it_can_declare_something() {
        let text = r#"
            macro_rules! add { ($a:expr) => { $a + 1 }; }
            macro_rules! item { ($name:ident) => { struct $name; }; }
            macro_rules! calls_item { ($name:ident) => { item!($name) }; }
            macro_rules! any { ($($t:tt)*) => { $($t)* }; }
            macro_rules! call { ($m:ident) => { $m!(A) }; }
            fn plain(x: u8) -> u8 { let f: fn(u8) -> u8 = |y| y; f(x) }
            fn paths() { first::f(); ::second::g::<third::T>(); self::h(); let _ = local; }
            fn standard(x: u8) { println!("{x}"); assert!(x > 1, "{}", fourth::text()); }
            fn rules() -> u8 { add!(add!(1)) }
            fn words(p: *const u8) { let r#union = p; const { 1 }; let impl_a = 1; }
            fn captures() -> impl Sized + use<> { 0 }
            async fn later(x: u8) -> u8 { x }
            fn has_struct() { struct S; let _ = S; }
            fn has_impl() { impl T for u8 {} 1; }
            fn has_use() { use a::b; b() }
            fn has_const() { const A: u8 = 1; A; }
            fn has_fn() { fn inner() {} inner() }
            fn has_macro() { macro_rules! m { () => {} } m!(); 1; }
            fn makes_item() { calls_item!(A); 1; }
            fn passes_item() { any!(struct B;); 1; }
            fn calls_given() { call!(item); 1; }
            macro_rules! of_env { () => { option_env!("A") }; }
            fn reads() { let _ = option_env!("A"); }
            fn calls_reader() { let _ = of_env!(); }
            const LONG: [u8; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
            const SHORT: u8 = 1 + 2;
            const BLOCK: () = { impl T for u16 {} let _ = [1, 2, 3, 4, 5, 6, 7, 8, 9]; };
        "#;
        let (found, roots) = parts(text).unwrap();
        let waiting: Vec<&str> = found
            .iter()
            .filter(|(_, w)| *w)
            .map(|(n, _)| &**n)
            .collect();
        let expected = [
            "plain", "paths", "standard", "rules", "words", "captures", "later", "LONG",
        ];
        assert_eq!(waiting, expected);
        let at_once: Vec<&str> = found
            .iter()
            .filter(|(_, w)| !*w)
            .map(|(n, _)| &**n)
            .collect();
        let expected = [
            "has_struct",
            "has_impl",
            "has_use",
            "has_const",
            "has_fn",
            "has_macro",
            "makes_item",
            "passes_item",
            "calls_given",
            "reads",
            "calls_reader",
            "SHORT",
            "BLOCK",
        ];
        assert_eq!(at_once, expected);
        for root in ["first", "second", "third", "fourth", "a"] {
            assert!(
                roots.iter().any(|r| r == root),
                "{root} is not in {roots:?}"
            );
        }
    }

    /// Nothing looks at the grammar of what `cfg` removes, and an error in a body waits with it.
    #[test]
    fn errors_wait_with_what_has_them() {
        let text = "#[cfg(any())] fn f() { let ; } struct S; impl S { #[cfg(any())] fn g() { ) } }";
        assert!(parts(&text.replace(" )", "")).is_ok());
        let (found, _) = parts("fn good() { 1; }").unwrap();
        assert_eq!(found, [("good".into(), true)]);
        let sources = Rc::new(SourceMap::default());
        sources
            .add_library(&LibrarySources::default(), Target::host())
            .unwrap();
        let names = Rc::new(RefCell::new(MacroNames::new(&sources).unwrap()));
        let source = sources
            .add("lib.rs", "fn bad() { let = 1; }", Origin::Extern)
            .unwrap();
        let mut env = CrateEnv::new(&sources, &names, CfgContext::for_target(Target::host()));
        env.leaves_parts = true;
        let krate = ParseEnv::new(env, None).parse(&source).unwrap();
        let ItemKind::Fn(bad) = &krate.items[0].kind else {
            panic!("no function");
        };
        let Some(FnBody::Block(body)) = &bad.body else {
            panic!("no body");
        };
        let error = body.get().unwrap_err();
        assert_eq!(sources.place(error.span).as_deref(), Some("lib.rs:1:16"));
    }
}
