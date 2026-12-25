//! Transcription of the body of a rule.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefMut;

use super::{
    Binding, Bindings, ConcatArg, FragSpec, MacroDef, MetaVarExpr, RepKind, Site, TemplateItem,
};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::{Context, Contexts, Expansion, Hygiene};
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};

pub(super) fn transcribe(
    def: &MacroDef,
    body: &[TemplateItem],
    bindings: &Bindings,
    site: &Site<'_>,
) -> Result<Vec<Token>, RustError> {
    let mut contexts: RefMut<'_, Contexts> = site.contexts.borrow_mut();
    let krate = def.origin_crate.as_deref();
    let module = match def.hygiene {
        Hygiene::Definition(module) => Some(module),
        Hygiene::Mixed | Hygiene::Transparent => None,
    };
    let mut transcriber = Transcriber {
        bindings,
        site,
        expansion: Expansion::new(&mut contexts, def.id, krate, module),
        is_transparent: def.hygiene == Hygiene::Transparent,
        is_definition: module.is_some(),
        repetitions: Vec::new(),
        in_macro: false,
        out: Vec::new(),
    };
    transcriber.items(body)?;
    Ok(transcriber.out)
}

struct Transcriber<'a> {
    bindings: &'a Bindings,
    site: &'a Site<'a>,
    expansion: Expansion<'a>,
    is_transparent: bool,
    /// Whether all names in the body are looked up at its definition.
    is_definition: bool,
    /// The index and the count of each repetition around the current item.
    repetitions: Vec<(usize, usize)>,
    /// Whether the item belongs to the definition of another macro, whose metavariables stay.
    in_macro: bool,
    out: Vec<Token>,
}

impl<'a> Transcriber<'a> {
    fn push(&mut self, kind: TokenKind) {
        let context = self.expansion.mark(Context::default());
        self.out.push(Token {
            context,
            ..Token::new(kind, self.site.span)
        });
    }

    /// A token of the body.
    fn token(&mut self, token: &Token) {
        self.out.push(Token {
            span: self.site.span,
            context: match self.is_transparent {
                true => self.site.context,
                false => self.expansion.mark(token.context),
            },
            is_joint: false,
            ..token.clone()
        });
    }

    fn items(&mut self, items: &'a [TemplateItem]) -> Result<(), RustError> {
        for (i, item) in items.iter().enumerate() {
            match item {
                TemplateItem::Token(token) => match self.item_path(items, i, token) {
                    Some(path) => self.path(&path),
                    None if self.follows_crate(items, i) => {
                        let mut token = token.clone();
                        if let TokenKind::Ident(name) = &mut token.kind {
                            *name = names::item(name);
                        }
                        self.token(&token);
                    }
                    None => self.token(token),
                },
                TemplateItem::Group(delim, joint, group) => {
                    let outer = self.in_macro;
                    self.in_macro |= is_macro_body(&items[..i]);
                    let (open, close) = delimiters(*delim);
                    self.push(open);
                    self.end_joint(joint.0);
                    self.items(group)?;
                    self.push(close);
                    self.end_joint(joint.1);
                    self.in_macro = outer;
                }
                TemplateItem::MetaVar(name, token, span) => match self.bindings.get(name) {
                    Some(binding) => self.fragment(binding, name, *span)?,
                    None => {
                        self.push(TokenKind::Dollar);
                        self.push(token.clone());
                    }
                },
                TemplateItem::MetaVarExpr { expr, raw, span } => {
                    let Some(value) = self.metavar_expr(expr, *span)? else {
                        self.push(TokenKind::Dollar);
                        self.push(TokenKind::LBrace);
                        raw.iter().for_each(|token| self.token(token));
                        self.push(TokenKind::RBrace);
                        continue;
                    };
                    if let Some(value) = value {
                        self.push(value);
                    }
                }
                TemplateItem::Repeat {
                    items,
                    sep,
                    kind,
                    span,
                } => match self.repeat_count(items, *span)? {
                    Some(count) => {
                        for index in 0..count {
                            if let (1.., Some(separator)) = (index, sep) {
                                self.token(separator);
                            }
                            self.repetitions.push((index, count));
                            self.items(items)?;
                            self.repetitions.pop();
                        }
                    }
                    None => {
                        self.push(TokenKind::Dollar);
                        self.push(TokenKind::LParen);
                        self.items(items)?;
                        self.push(TokenKind::RParen);
                        sep.iter().for_each(|separator| self.token(separator));
                        self.push(match kind {
                            RepKind::ZeroOrMore => TokenKind::Star,
                            RepKind::OneOrMore => TokenKind::Plus,
                            RepKind::ZeroOrOne => TokenKind::Question,
                        });
                    }
                },
            }
        }
        Ok(())
    }

    fn end_joint(&mut self, is_joint: bool) {
        if let Some(last) = self.out.last_mut() {
            last.is_joint = is_joint;
        }
    }

    /// Appends what a metavariable stands for. An expression, a type, or a pattern stays a unit.
    fn fragment(&mut self, binding: &Binding, name: &str, span: Span) -> Result<(), RustError> {
        let (tokens, frag) = self.lookup(binding, name, span)?;
        if tokens.is_empty() {
            return Ok(());
        }
        let group = frag.group_tag().filter(|group| {
            let is_unit = matches!(group, FragGroup::Ty | FragGroup::Expr) || tokens.len() > 1;
            is_unit && !is_group(tokens, *group)
        });
        if let Some(group) = group {
            self.push(TokenKind::FragOpen(group));
        }
        self.out.extend_from_slice(tokens);
        if let Some(group) = group {
            self.push(TokenKind::FragClose(group));
        } else if frag != FragSpec::Tt {
            self.end_joint(false);
        }
        Ok(())
    }

    /// The tokens of a metavariable in the current repetitions.
    fn lookup<'b>(
        &self,
        mut binding: &'b Binding,
        name: &str,
        span: Span,
    ) -> Result<(&'b [Token], FragSpec), RustError> {
        let mut repetitions = self.repetitions.iter();
        loop {
            let elements = match binding {
                Binding::Single { tokens, frag } => return Ok((tokens, *frag)),
                Binding::Seq(elements) => elements,
            };
            let Some(&(index, _)) = repetitions.next() else {
                let message = format!("variable `{name}` is still repeating at this depth");
                return Err(RustError::new(Phase::Macro, span, message));
            };
            let Some(element) = elements.get(index) else {
                let message = format!("repetition index out of range for `${name}`");
                return Err(RustError::new(Phase::Macro, span, message));
            };
            binding = element;
        }
    }

    /// How often a repetition of `items` runs: as often as the metavariables in it repeat;
    /// `None` if there are none.
    fn repeat_count(&self, items: &[TemplateItem], span: Span) -> Result<Option<usize>, RustError> {
        let mut names = Vec::new();
        metavariables(items, &mut names);
        let mut found: Option<(usize, &str)> = None;
        for name in names {
            let mut binding = self.bindings.get(name);
            for &(index, _) in &self.repetitions {
                binding = match binding {
                    Some(Binding::Seq(elements)) => elements.get(index),
                    _ => None,
                };
            }
            let Some(Binding::Seq(elements)) = binding else {
                continue;
            };
            match found {
                Some((count, other)) if count != elements.len() => {
                    let message = format!(
                        "meta-variable `{name}` repeats {} times, but `{other}` repeats {count} times",
                        elements.len()
                    );
                    return Err(RustError::new(Phase::Macro, span, message));
                }
                _ => found = Some((elements.len(), name)),
            }
        }
        Ok(found.map(|(count, _)| count))
    }

    /// The value of `${..}`, `Some(None)` if it stands for nothing, or `None` if it belongs to
    /// the definition of another macro.
    fn metavar_expr(
        &self,
        expr: &MetaVarExpr,
        span: Span,
    ) -> Result<Option<Option<TokenKind>>, RustError> {
        let literal = |value: usize| {
            let (value, suffix) = (value as u128, None);
            Ok(Some(Some(TokenKind::IntLit { value, suffix })))
        };
        let around = |depth: &usize| {
            let level = self.repetitions.len().checked_sub(1 + depth);
            level.map(|level| self.repetitions[level])
        };
        match expr {
            MetaVarExpr::Ignore(name) => Ok(self.bindings.contains_key(name).then_some(None)),
            MetaVarExpr::Index(depth) | MetaVarExpr::Len(depth) => match around(depth) {
                Some((index, _)) if matches!(expr, MetaVarExpr::Index(_)) => literal(index),
                Some((_, count)) => literal(count),
                None if self.in_macro => Ok(None),
                None => {
                    let message = "depth parameter of a metavariable expression is out of bounds";
                    Err(RustError::new(Phase::Macro, span, message))
                }
            },
            MetaVarExpr::Count(name, depth) => {
                let Some(mut binding) = self.bindings.get(name) else {
                    return Ok(None);
                };
                for &(index, _) in &self.repetitions {
                    match binding {
                        Binding::Seq(elements) if index < elements.len() => {
                            binding = &elements[index];
                        }
                        _ => break,
                    }
                }
                literal(count_at_depth(binding, *depth))
            }
            MetaVarExpr::Concat { args, as_str } => {
                let mut text = String::new();
                for arg in args {
                    match arg {
                        ConcatArg::Ident(part) | ConcatArg::Literal(part) => text += part,
                        ConcatArg::MetaVar(name, span) => match self.bindings.get(name) {
                            Some(binding) => {
                                let (tokens, _) = self.lookup(binding, name, *span)?;
                                text += &concat_part(tokens, *span)?;
                            }
                            None => return Ok(None),
                        },
                    }
                }
                Ok(Some(Some(match as_str {
                    true => TokenKind::StrLit(text),
                    false => TokenKind::Ident(text),
                })))
            }
        }
    }

    /// The path of the name `token`, number `i` of `items`, if it means an item at the
    /// definition site of a `macro` item and can be the start of a path here.
    /// TODO: fields and methods in the body of a `macro` item belong to its definition site as
    /// well, and so do items that glob imports provide there.
    fn item_path(&self, items: &[TemplateItem], i: usize, token: &Token) -> Option<Vec<String>> {
        let TokenKind::Ident(name) = &token.kind else {
            return None;
        };
        let path = (self.site.path_of)(name)?;
        let kind = |i: Option<usize>| match i.and_then(|i| items.get(i)) {
            Some(TemplateItem::Token(token)) => Some(&token.kind),
            _ => None,
        };
        let is_declared = match kind(i.checked_sub(1)) {
            Some(TokenKind::Dot | TokenKind::ColonColon | TokenKind::At) => true,
            Some(TokenKind::Kw(kw)) => matches!(
                kw,
                Kw::Fn
                    | Kw::Struct
                    | Kw::Enum
                    | Kw::Type
                    | Kw::Trait
                    | Kw::Mod
                    | Kw::Const
                    | Kw::Static
                    | Kw::Let
                    | Kw::Mut
                    | Kw::Ref
            ),
            _ => false,
        };
        let is_other = match kind(Some(i + 1)) {
            // The context of a macro's name tells where it is looked up.
            Some(TokenKind::Colon | TokenKind::Bang) => true,
            Some(TokenKind::ColonColon) => false,
            // `str` is the type also where the module `str` is imported.
            _ => is_primitive_type(name),
        };
        (!is_declared && !is_other).then_some(path)
    }

    /// Whether the token `i` of the body of a `macro` item is the first name of a path of items
    /// that starts with `$crate`. The mark of that name lets the path go through what is private
    /// at the invocation.
    fn follows_crate(&self, items: &[TemplateItem], i: usize) -> bool {
        let kind = |i: usize| match items.get(i) {
            Some(TemplateItem::Token(token)) => Some(&token.kind),
            _ => None,
        };
        let is_first = self.is_definition
            && i >= 2
            && kind(i - 2) == Some(&TokenKind::Kw(Kw::DollarCrate))
            && matches!(kind(i), Some(TokenKind::Ident(_)));
        let mut end = i + 1;
        while kind(end) == Some(&TokenKind::ColonColon) {
            end += 2;
        }
        is_first && crate::rust::next() && kind(end) != Some(&TokenKind::Bang)
    }

    /// Writes the path of an item of the definition site, whose last name is marked: the item
    /// can be private there.
    fn path(&mut self, path: &[String]) {
        for (i, segment) in path.iter().enumerate() {
            if i > 0 {
                self.push(TokenKind::ColonColon);
            }
            match (i, segment.as_str()) {
                (0, "") => {}
                (0, "crate") => self.push(TokenKind::Kw(Kw::DollarCrate)),
                // The old checker knows the mark of a plain name only.
                _ if i + 1 == path.len() && (i == 0 || crate::rust::next()) => {
                    self.push(TokenKind::Ident(names::item(segment)));
                }
                _ => self.push(TokenKind::Ident(segment.clone())),
            }
        }
    }
}

fn is_primitive_type(name: &str) -> bool {
    matches!(
        name,
        "bool" | "char" | "str" | "isize" | "usize" | "f16" | "f32" | "f64" | "f128"
    ) || matches!(
        name,
        "i8" | "i16" | "i32" | "i64" | "i128" | "u8" | "u16" | "u32" | "u64" | "u128"
    )
}

fn delimiters(delim: Delim) -> (TokenKind, TokenKind) {
    match delim {
        Delim::Paren => (TokenKind::LParen, TokenKind::RParen),
        Delim::Bracket => (TokenKind::LBracket, TokenKind::RBracket),
        Delim::Brace => (TokenKind::LBrace, TokenKind::RBrace),
    }
}

/// Whether a group after `before` has the rules of a macro: `macro_rules! name`.
fn is_macro_body(before: &[TemplateItem]) -> bool {
    matches!(
        before,
        [.., TemplateItem::Token(rules), TemplateItem::Token(bang), _]
            if bang.kind == TokenKind::Bang
                && matches!(&rules.kind, TokenKind::Ident(name) if name == "macro_rules")
    )
}

/// Whether `tokens` are one invisible group of the kind `group`.
fn is_group(tokens: &[Token], group: FragGroup) -> bool {
    let mut depth = 0;
    let end = tokens.iter().position(|token| {
        match token.kind {
            TokenKind::FragOpen(_) => depth += 1,
            TokenKind::FragClose(_) => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    end == Some(tokens.len() - 1) && tokens[0].kind == TokenKind::FragOpen(group)
}

/// The text of the fragment `tokens` in `${concat(..)}`.
fn concat_part(tokens: &[Token], span: Span) -> Result<String, RustError> {
    let is_mark = |t: &&Token| matches!(t.kind, TokenKind::FragOpen(_) | TokenKind::FragClose(_));
    let mut parts = tokens.iter().filter(|t| !is_mark(t));
    let part = match (parts.next(), parts.next()) {
        (Some(token), None) => match &token.kind {
            TokenKind::Ident(text) | TokenKind::StrLit(text) | TokenKind::RawStrLit(text, _) => {
                Some(text.clone())
            }
            TokenKind::Kw(kw) => Some(kw.as_str().into()),
            TokenKind::CharLit(c) => Some(String::from(*c)),
            TokenKind::IntLit { suffix: None, .. } => Some(token.to_source_string()),
            _ => None,
        },
        _ => None,
    };
    part.ok_or_else(|| {
        let message = "a metavariable in `${concat(..)}` must be an identifier or a literal";
        RustError::new(Phase::Macro, span, message)
    })
}

/// The number of fragments of a metavariable, or of its repetitions `depth` levels down.
fn count_at_depth(binding: &Binding, depth: Option<usize>) -> usize {
    match (binding, depth) {
        (Binding::Single { .. }, _) => 1,
        (Binding::Seq(elements), Some(0)) => elements.len(),
        (Binding::Seq(elements), depth) => {
            let depth = depth.map(|depth| depth - 1);
            elements.iter().map(|e| count_at_depth(e, depth)).sum()
        }
    }
}

/// The names of the metavariables in `items`.
fn metavariables<'a>(items: &'a [TemplateItem], names: &mut Vec<&'a str>) {
    for item in items {
        match item {
            TemplateItem::MetaVar(name, ..) => names.push(name),
            TemplateItem::MetaVarExpr { expr, .. } => match expr {
                MetaVarExpr::Ignore(name) => names.push(name),
                MetaVarExpr::Concat { args, .. } => {
                    names.extend(args.iter().filter_map(|arg| match arg {
                        ConcatArg::MetaVar(name, _) => Some(name.as_str()),
                        _ => None,
                    }))
                }
                _ => {}
            },
            TemplateItem::Group(_, _, items) | TemplateItem::Repeat { items, .. } => {
                metavariables(items, names);
            }
            TemplateItem::Token(_) => {}
        }
    }
}
