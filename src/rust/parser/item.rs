//! Item-level parsing: `fn`, `struct`, `enum`, `union`, `type`, `const`,
//! `static`, `extern`, `impl`, `mod`, `use`, `macro_rules!`, and top-level
//! macro invocations.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::expand::{Invoked, MacroCall, misplaced_macro};
use super::expr::iterator_over;
use super::later::Wrap;
use super::scan::{Scanned, scan};
use super::{Parser, Place, is_segment};
use crate::rust::ast::*;
use crate::rust::builtin_attrs::Form;
use crate::rust::call_kind::{Abi, CallKind};
use crate::rust::cursor::{Cursor, Mark};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::{Context, Hygiene};
use crate::rust::links::{Link, ordinal_of};
use crate::rust::macro_names::{MacroKind, MacroRef, TextScope};
use crate::rust::macros;
use crate::rust::names;
use crate::rust::span::{Edition, Span};
use crate::rust::target_features::TargetFeatures;
use crate::rust::token::{Delim, FragGroup, Kw, Token, TokenKind};
use crate::rust::unstable::Unstable;

const WRONG_DEFAULT: &str = "`default` is only allowed on items in trait impls";

/// Where a function is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FnPlace {
    /// A module or a block.
    Free,
    Impl,
    Trait,
    /// An `extern` block.
    Extern,
    /// The type of a function pointer.
    Pointer,
}

impl FnPlace {
    /// Whether the function can have a body here.
    fn has_body(self) -> bool {
        matches!(self, Self::Free | Self::Impl | Self::Trait)
    }

    /// What else has such functions, for messages.
    fn noun(self) -> &'static str {
        match self {
            Self::Extern => "`extern` blocks",
            _ => "`trait`s or `impl`s",
        }
    }

    /// Whether the function can have the parameter `self`.
    fn has_self(self) -> bool {
        matches!(self, Self::Impl | Self::Trait)
    }
}

/// What a call of a function gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gives {
    Result,
    /// `async`: a future of the result.
    Future,
    /// `gen`: an iterator over the values that the body yields.
    Iterator,
}

impl Gives {
    fn word(self) -> &'static str {
        match self {
            Self::Iterator => "gen",
            Self::Result | Self::Future => "async",
        }
    }

    /// `impl Future<Output = ret>` or `impl Iterator<Item = ret>`
    fn type_of(self, ret: Option<TypeExpr>, span: Span) -> TypeExpr {
        let (path, name) = match self {
            Self::Iterator => (["iter", "Iterator"], "Item"),
            Self::Result | Self::Future => (["future", "Future"], "Output"),
        };
        let ret = ret.unwrap_or(TypeExpr {
            kind: TypeExprKind::Tuple(Vec::new()),
            span,
        });
        let bound = Bound::Trait(TraitBound {
            binder: Binder::new(),
            path: names::library(&path),
            args: GenericArgs::EMPTY,
            assocs: vec![AssocConstraint {
                name: String::from(name),
                args: GenericArgs::EMPTY,
                kind: AssocConstraintKind::Is(ret),
                span,
            }],
            span,
        });
        let kind = TypeExprKind::Impl(vec![bound]);
        TypeExpr { kind, span }
    }

    /// The body that makes the future or the iterator, which runs `body` after `moved`.
    /// `yield` gives its values to `out`.
    pub(super) fn body_of(
        self,
        body: Block,
        moved: Vec<Stmt>,
        out: Option<String>,
        span: Span,
    ) -> Block {
        let of_body = body.span;
        let value = match out {
            Some(out) => {
                let of = AsyncOf::Gen {
                    is_move: true,
                    owns_params: true,
                };
                iterator_over(&out, of, moved, block_expr(body), span)
            }
            None => Expr {
                kind: ExprKind::Async(Rc::new(AsyncExpr {
                    of: AsyncOf::Fn,
                    ret: None,
                    body: async_body(moved, body),
                })),
                span,
            },
        };
        Block {
            attrs: ThinVec::new(),
            items: None,
            stmts: Vec::new(),
            tail: Some(Box::new(value)),
            span: of_body,
        }
    }
}

/// What a module contains.
pub(super) struct Contents {
    /// The inner attributes.
    pub attrs: Vec<Attr>,
    pub items: Vec<Item>,
}

/// `extern crate self` needs another name (Reference, `items.extern-crate.self`), and its macros
/// are in scope without it.
fn check_extern_self(decl: &ExternCrateDecl, attrs: &[Attr], start: Span) -> Result<(), RustError> {
    if decl.name != "self" {
        return Ok(());
    }
    let error = |span, message| Err(RustError::new(Phase::Parse, span, message));
    if decl.alias.is_none() {
        return error(start, "`extern crate self;` requires renaming");
    }
    match attrs.iter().find(|a| a.path == ["macro_use"]) {
        Some(a) => error(
            a.span,
            "`#[macro_use]` is not supported on `extern crate self`",
        ),
        None => Ok(()),
    }
}

/// The body of a naked function that is declared at `start`, which has to be exactly one
/// `naked_asm!` (Reference, `attributes.codegen.naked.body`).
fn naked_body(mut block: Block, start: Span) -> Result<FnBody, RustError> {
    let only = match (block.stmts.pop(), block.tail.take()) {
        (None, Some(tail)) => Some(*tail),
        (Some(last), None) if block.stmts.is_empty() => match last.kind {
            StmtKind::Expr { expr, .. } => Some(expr),
            StmtKind::Let(_) => None,
        },
        _ => None,
    };
    let (message, span) = match only.map(|e| (e.kind, e.span)) {
        Some((ExprKind::NakedAsm(asm), _)) => return Ok(FnBody::Asm(Rc::from(asm))),
        Some((ExprKind::Block { block, .. }, _)) => return naked_body(*block, start),
        Some((ExprKind::InlineAsm(_), at)) => {
            ("the `asm!` macro is not allowed in naked functions", at)
        }
        _ => (
            "naked functions must contain a single `naked_asm!` invocation",
            start,
        ),
    };
    Err(RustError::new(Phase::Parse, span, message))
}

/// Parses an element of the body of an impl, a trait, or an `extern` block.
type Element<'a, T> = fn(&mut Parser<'a>, Vec<Attr>, &mut Vec<T>) -> Result<(), RustError>;

/// Makes the `impl Trait` type `t` a parameter in `generics`, which the source does not name.
fn hide_impl(t: &mut TypeExpr, generics: &mut Vec<GenericParam>) {
    let TypeExprKind::Impl(bounds) = &mut t.kind else {
        return;
    };
    let path = match bounds.iter().find(|b| b.is_trait()) {
        Some(Bound::Trait(b)) => &b.path[..],
        Some(Bound::Fn(f)) => &f.path,
        _ => &[],
    };
    let first = path.last().map_or("", String::as_str);
    let name = names::unique(&format!("impl {first}"), generics.len() as u32);
    let bounds = core::mem::take(bounds);
    t.kind = TypeExpr::ident(&name, t.span).kind;
    generics.push(GenericParam::Type(Box::new(TypeGenericParam {
        name,
        is_implicit: true,
        bounds,
        default: None,
        may_dangle: false,
        unstable: None,
        span: t.span,
    })));
}

/// Refuses a function that nobody implements, with `message`. The compiler does for intrinsics.
fn lacks_body(item: &Item, message: &str) -> Result<(), RustError> {
    match &item.kind {
        ItemKind::Fn(f) if f.body.is_none() && !has_attr(&item.attrs, "rustc_intrinsic") => {
            Err(RustError::new(Phase::Parse, item.span, message))
        }
        _ => Ok(()),
    }
}

/// `const NAME: Type = value;`, where the grammar needs no value.
struct ConstItem {
    name: String,
    ty: TypeExpr,
    value: Option<Part<Expr>>,
    span: Span,
}

/// `type Name<..>: Bounds where .. = Type where ..;`, where the grammar needs no type.
struct TypeItem {
    name: String,
    generics: GenericParams,
    bounds: Vec<Bound>,
    where_clause: WhereClause,
    value: Option<TypeExpr>,
    /// The place of the where clause after the type.
    late_where: Option<Span>,
    span: Span,
}

/// What declares fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldsOf {
    /// A struct or a union.
    Type,
    Variant,
}

impl<'a> Parser<'a> {
    pub(super) fn parse_file(&mut self) -> Result<Contents, RustError> {
        let attrs = self.parse_inner_attrs()?;
        let mut items = Vec::new();
        if !self.is_enabled(&attrs)? {
            return Ok(Contents { attrs, items });
        }
        let attrs = self.module_attrs(attrs)?;
        while !self.at_eof() {
            items.append(&mut self.parse_items_or_macro()?);
        }
        Ok(Contents { attrs, items })
    }

    /// The visibility where only the syntax has one (Reference,
    /// `items.traits.associated-visibility`, `items.enum.variant-visibility`).
    fn expect_no_vis(&mut self) -> Result<Vis, RustError> {
        let (start, is_written) = (self.cur().span, self.at_kw(Kw::Pub));
        let vis = self.parse_vis()?;
        if is_written && !self.is_dry() {
            let span = start.merge(self.prev_span());
            let message = "visibility qualifiers are not permitted here";
            return Err(RustError::new(Phase::Parse, span, message));
        }
        Ok(vis)
    }

    /// Refuses a static in a trait or an impl.
    fn expect_no_static(&self) -> Result<(), RustError> {
        if !self.at_kw(Kw::Static) {
            return Ok(());
        }
        let message = "associated `static` items are not allowed";
        Err(RustError::new(Phase::Parse, self.cur().span, message))
    }

    /// Refuses a visibility at `start` before a macro invocation.
    fn expect_no_vis_of_macro(&self, start: Span) -> Result<(), RustError> {
        let what = match self.at_macro_rules() {
            _ if self.cur().span == start => return Ok(()),
            true => "macro_rules",
            false if self.at_macro_call() => "macro",
            false => return Ok(()),
        };
        let message = format!("can't qualify {what} invocation with `pub`");
        Err(RustError::new(Phase::Parse, start, message))
    }

    /// The fields of variants are as visible as the enum.
    fn parse_field_vis(&mut self, of: FieldsOf) -> Result<Vis, RustError> {
        match of {
            FieldsOf::Type => self.parse_vis(),
            FieldsOf::Variant => self.expect_no_vis(),
        }
    }

    /// Parses one item, or a macro invocation, which stands for any number of items.
    pub(crate) fn parse_items_or_macro(&mut self) -> Result<Vec<Item>, RustError> {
        let first = self.cursor.mark();
        let attrs = self.parse_outer_attrs()?;
        self.parse_items_with_attrs(attrs, first)
    }

    /// The function of a procedural macro is a public one in the root of its crate (Reference,
    /// `macro.proc`). `start` is behind its attributes.
    fn check_macro_function(&self, item: &Item, f: &FnDecl, start: Span) {
        for attr in &item.attrs {
            let Some(kind) = MacroKind::of_function(attr) else {
                continue;
            };
            let marked = format!("functions tagged with `#[{}]` must", attr.path.join("::"));
            let is_in_root = self.place.module == self.env.root && !self.place.is_in_block;
            let (span, message) = if !is_in_root {
                let message = format!("{marked} currently reside in the root of the crate");
                (start, message)
            } else if item.vis != Vis::Pub {
                (start, format!("{marked} be `pub`"))
            } else if kind == MacroKind::Attr && ["cfg", "cfg_attr"].contains(&&*f.name) {
                let message = format!("name `{}` is reserved in attribute namespace", f.name);
                (f.name_span, message)
            } else {
                continue;
            };
            let error = RustError::new(Phase::Parse, span, message);
            self.env.errors.borrow_mut().push(error);
        }
    }

    /// Parses what follows `attrs`, which start at the token `first`.
    pub(crate) fn parse_items_with_attrs(
        &mut self,
        attrs: Vec<Attr>,
        first: Mark,
    ) -> Result<Vec<Item>, RustError> {
        let is_there = self.is_enabled(&attrs)?;
        if !is_there && self.skips_removed() {
            self.skip_item()?;
            return Ok(Vec::new());
        }
        if self.is_dry() || !is_there {
            self.parse_configured(first, is_there, |p| Ok(p.skim_item()?.then_some(())))?;
            return Ok(Vec::new());
        }
        if let Some(replaced) = self.replaced(&attrs, first)? {
            let mut items = self.parse_expanded_items(replaced.made)?;
            replaced.tested.mark(&mut items)?;
            items.append(&mut self.parse_expanded_items(replaced.derived)?);
            for (derive, item) in replaced.derives {
                items.push(self.parse_derives(&derive, item)?);
            }
            return Ok(items);
        }
        let (start, after) = (self.cur().span, self.cursor.mark());
        let vis = self.parse_vis()?;
        self.expect_no_vis_of_macro(start)?;
        if self.at_macro_rules() || self.at_decl_macro() {
            self.check_attrs(&attrs, Form::Macro)?;
        }
        if self.at_macro_rules() {
            let at = (self.stream, first);
            let scanned = self.env.rules.borrow_mut().remove(&at);
            let def = match scanned {
                Some(def) => {
                    self.skip_item()?;
                    def
                }
                None => Rc::new(self.parse_macro_rules(&attrs)?),
            };
            self.place.define(def);
            return Ok(Vec::new());
        }
        if self.at_decl_macro() {
            self.gate(Unstable::DeclMacro)?;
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
            self.check_attrs(&attrs, Form::MacroCall)?;
            return self.parse_macro_items(attrs, vis, start);
        }
        if self.at_kw(Kw::Mod) {
            return self.parse_module(attrs, vis, start);
        }
        let helpers = self.helpers_of(&attrs);
        let outer = core::mem::replace(&mut self.place.helpers, helpers);
        let item = self.parse_item_after_vis(FnPlace::Free, attrs, vis, start);
        let item = item.and_then(|item| {
            if let Some(ItemKind::TypeAlias(a)) = item.as_ref().map(|item| &item.kind)
                && let Some(at) = a.late_where
            {
                let message = "where clauses are not allowed after the type for type aliases";
                return Err(RustError::new(Phase::Parse, at, message));
            }
            if let Some(item) = &item {
                self.check_attrs(&item.attrs, form_of(&item.kind))?;
                match &item.kind {
                    ItemKind::Fn(f) => {
                        check_symbol(item, &f.name, &[&f.generics])?;
                        self.check_macro_function(item, f, start);
                    }
                    ItemKind::Static(s) => check_symbol(item, &s.name, &[])?,
                    _ => {}
                }
            }
            Ok(item)
        });
        self.place.helpers = outer;
        let Some(mut item) = item? else {
            return Ok(Vec::new());
        };
        lacks_body(&item, "free function without a body")?;
        let mut derived = self.expand_derives(&mut item, (first, after))?;
        derived.insert(0, item);
        Ok(derived)
    }

    /// Parses an item after its attributes as code that is no part of the program. The grammar
    /// applies to it all the same, unlike the rules for what it means. Returns whether the
    /// attributes inside of the item leave it.
    pub(super) fn skim_item(&mut self) -> Result<bool, RustError> {
        let start = self.cur().span;
        let vis = self.parse_vis()?;
        if self.at_macro_rules() || self.at_macro_call() {
            self.expect_no_vis_of_macro(start)?;
        }
        if self.at_macro_rules() {
            return self.parse_rules_parts().map(|_| true);
        }
        if self.at_decl_macro() {
            return self.skip_item().map(|_| true);
        }
        if self.at_macro_call() {
            return self.parse_item_macro_call().map(|_| true);
        }
        let is_module = |p: &Self, i: usize| p.peek(i).kind == TokenKind::Kw(Kw::Mod);
        if is_module(self, 0) || self.at_kw(Kw::Unsafe) && is_module(self, 1) {
            self.eat_kw(Kw::Unsafe);
            return self.skim_module();
        }
        let item = self.parse_item_after_vis(FnPlace::Free, Vec::new(), vis, start)?;
        Ok(item.is_some())
    }

    fn skim_module(&mut self) -> Result<bool, RustError> {
        self.expect_kw(Kw::Mod)?;
        self.expect_ident()?;
        if self.eat(&TokenKind::Semi) {
            return Ok(true);
        }
        self.expect(&TokenKind::LBrace)?;
        let attrs = self.parse_inner_attrs()?;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            self.parse_items_or_macro()?;
        }
        self.expect(&TokenKind::RBrace)?;
        self.is_enabled(&attrs)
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
        if call.delim != Delim::Brace && !self.eat(&TokenKind::Semi) {
            let message = "macros that expand to items must be delimited with braces or followed \
                           by a semicolon";
            return Err(RustError::new(Phase::Parse, call.site.span, message));
        }
        Ok(call)
    }

    fn parse_macro_items(
        &mut self,
        attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Vec<Item>, RustError> {
        let at = self.position();
        let call = self.parse_item_macro_call()?;
        let scanned = self.env.expansions.borrow_mut().remove(&at);
        if let Some(made) = scanned {
            self.check_name(&call.path, MacroKind::Bang, call.site)?;
            return self.parse_expanded_items(made);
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
                    attrs: attrs.into(),
                    vis,
                    is_default: false,
                    kind: ItemKind::GlobalAsm(asm),
                    span,
                    within: self.place.within,
                    blocks: ThinVec::new(),
                }])
            }
            mac => {
                let Some(made) = self.expand_items(&mac, &call)? else {
                    return Err(misplaced_macro(&call, "an item"));
                };
                let made = Scanned::new(self.env, made, &self.place);
                self.parse_expanded_items(made)
            }
        }
    }

    /// Parses the elements of a body up to its end. `element` parses one; an invocation stands
    /// for the elements of its expansion.
    fn parse_body<T>(
        &mut self,
        elements: &mut Vec<T>,
        element: Element<'a, T>,
    ) -> Result<(), RustError> {
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let first = self.cursor.mark();
            let attrs = self.parse_outer_attrs()?;
            let is_there = self.is_enabled(&attrs)?;
            if !is_there && self.skips_removed() {
                self.skip_item()?;
            } else if self.is_dry() || !is_there {
                self.parse_configured(first, is_there, |p| {
                    if p.at_macro_call() {
                        return p.parse_item_macro_call().map(|_| Some(()));
                    }
                    let mut parsed = Vec::new();
                    element(p, attrs, &mut parsed)?;
                    Ok(parsed.pop().map(drop))
                })?;
            } else if let Some(replaced) = self.expand_attribute_macro(&attrs, first)? {
                for made in [replaced.made, replaced.derived] {
                    self.parser_of(made).parse_body(elements, element)?;
                }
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
                        "async" | "auto" | "default" | "gen" | "safe" | "union"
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

    /// Whether nothing looks at the grammar of the code that `cfg` removes here.
    fn skips_removed(&self) -> bool {
        self.env.leaves_parts && !self.is_dry()
    }

    /// Skips an item, whose tokens need not form a valid one. Returns the positions of the
    /// `macro_rules!` items with attributes in it: `#[macro_export]` exports them.
    pub(super) fn skip_item(&mut self) -> Result<Vec<Mark>, RustError> {
        let start = self.cursor.mark();
        self.skip_to_next_item()?;
        let end = self.cursor.mark();
        self.cursor.reset(start);
        let found = nested_macros(&mut self.cursor, end);
        self.cursor.reset(end);
        Ok(found)
    }

    fn skip_to_next_item(&mut self) -> Result<(), RustError> {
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
                    return Ok(());
                }
                TokenKind::LBrace if !to_semi && angles == 0 => {
                    self.cursor.skip_group();
                    return Ok(());
                }
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => {
                    self.cursor.skip_group();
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
        self.at_word("macro_rules")
            && self.peek(1).kind == TokenKind::Bang
            && matches!(self.peek(2).kind, TokenKind::Ident(_))
    }

    /// The name and the rules of a `macro_rules!` item.
    fn parse_rules_parts(&mut self) -> Result<(String, Vec<Token>, Span), RustError> {
        self.advance();
        self.expect(&TokenKind::Bang)?;
        let (name, _) = self.expect_ident()?;
        let (delim, body, end) = self.parse_delim_group()?;
        if delim != Delim::Brace {
            self.expect(&TokenKind::Semi)?;
        }
        Ok((name, body, end))
    }

    /// Parses `macro_rules! name { ... }`.
    pub(super) fn parse_macro_rules(
        &mut self,
        attrs: &[Attr],
    ) -> Result<macros::MacroDef, RustError> {
        let start = self.cur().span;
        let (name, body, end) = self.parse_rules_parts()?;
        self.gate_rules(&body)?;
        let edition = start.edition();
        let span = start.merge(end);
        let mut def =
            macros::parse_macro_rules_body(name, &body, (span, &TokenKind::Semi), edition)?;
        (def.krate, def.within) = (self.env.crate_id(), self.place.within);
        def.is_exported = has_attr(attrs, "macro_export");
        def.allowed = allowed_by(attrs).into();
        let is_local_inner = |a: &Attr| {
            a.path.last().is_some_and(|p| p == "macro_export")
                && a.args.words().any(|w| w == "local_inner_macros")
        };
        if attrs.iter().any(is_local_inner) {
            def.qualify_inner_macros();
        }
        Ok(def)
    }

    /// Reports what is unstable in the rules of a `macro_rules!`.
    fn gate_rules(&self, body: &[Token]) -> Result<(), RustError> {
        let mut i = 0;
        while let Some(token) = body.get(i) {
            let next = body.get(i + 1).map(|t| &t.kind);
            let part = match (&token.kind, next) {
                (TokenKind::Dollar, Some(TokenKind::Dollar)) => Some(Unstable::MetaVarExpr),
                (TokenKind::Dollar, Some(TokenKind::LBrace)) => {
                    let name = body.get(i + 2).map(|t| &t.kind);
                    Some(match name {
                        Some(TokenKind::Ident(name)) if name == "concat" => Unstable::MetaVarConcat,
                        _ => Unstable::MetaVarExpr,
                    })
                }
                _ => None,
            };
            if let Some(part) = part {
                self.gate_at(part, (token.span, token.context))?;
                i += 1;
            }
            i += 1;
        }
        let mut rules = Cursor::over(body);
        let mut is_first = true;
        while !rules.is_at_end() {
            let part = match &rules.cur().kind {
                TokenKind::Ident(name) if is_first && name == "attr" => Some(Unstable::MacroAttr),
                TokenKind::Ident(name) if is_first && name == "derive" => {
                    Some(Unstable::MacroDerive)
                }
                _ => None,
            };
            if let Some(part) = part {
                self.gate_at(part, (rules.cur().span, rules.cur().context))?;
            }
            is_first = rules.cur().kind == TokenKind::Semi;
            rules.skip_tree();
        }
        Ok(())
    }

    pub(super) fn at_decl_macro(&self) -> bool {
        self.at_word("macro")
            && matches!(self.peek(1).kind, TokenKind::Ident(_))
            && self.peek(2).kind.is_open_delim().is_some()
    }

    /// Parses `macro name(pattern) { body }` or `macro name { (pattern) => { body }, ... }`.
    pub(super) fn parse_decl_macro(
        &mut self,
        attrs: &[Attr],
    ) -> Result<macros::MacroDef, RustError> {
        let start = self.advance();
        let (name, _) = self.expect_ident()?;
        let (delim, pattern, end) = self.parse_delim_group()?;
        let edition = start.edition();
        let mut def = if delim != Delim::Brace || self.at(&TokenKind::LBrace) {
            let (_, body, end) = self.parse_delim_group()?;
            let span = start.merge(end);
            macros::parse_decl_macro_single_arm(name, &pattern, &body, span, edition)?
        } else {
            macros::parse_macro_rules_body(
                name,
                &pattern,
                (start.merge(end), &TokenKind::Comma),
                edition,
            )?
        };
        (def.krate, def.within) = (self.env.crate_id(), self.place.within);
        def.allowed = allowed_by(attrs).into();
        let is_transparency = |a: &&Attr| a.path == ["rustc_macro_transparency"];
        let transparency = attrs.iter().find(is_transparency);
        def.hygiene = match transparency.and_then(|a| a.args.text()) {
            Some("transparent") => Hygiene::Transparent,
            Some("semiopaque") => Hygiene::Mixed,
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
            true => Some(self.expect_ident_or_underscore()?.0),
            false => None,
        };
        let end = self.expect(&TokenKind::Semi)?;
        Ok((ExternCrateDecl { name, alias }, end))
    }

    /// Takes the `default` that marks an `impl`, or an item of one, that others can specialize.
    fn eat_default(&mut self) -> bool {
        let is_default = self.at_word("default")
            && match &self.peek(1).kind {
                TokenKind::Kw(kw) => matches!(
                    kw,
                    Kw::Impl | Kw::Unsafe | Kw::Fn | Kw::Const | Kw::Type | Kw::Extern
                ),
                _ => self.fn_modifier(1).is_some(),
            };
        if is_default {
            self.advance();
        }
        is_default
    }

    /// Refuses items that only a module or a block can have.
    fn expect_no_free_item(&self, place: FnPlace) -> Result<(), RustError> {
        let next = usize::from(self.at_kw(Kw::Unsafe));
        let what = match &self.peek(next).kind {
            TokenKind::Kw(Kw::Struct) => "struct",
            TokenKind::Kw(Kw::Enum) => "enum",
            TokenKind::Kw(Kw::Trait) => "trait",
            TokenKind::Kw(Kw::Impl) => "implementation",
            TokenKind::Kw(Kw::Mod) => "module",
            TokenKind::Kw(Kw::Use) => "`use` import",
            TokenKind::Kw(Kw::Extern) if self.is_extern_block_start() => "extern block",
            TokenKind::Kw(Kw::Extern) if self.peek(1).kind == TokenKind::Kw(Kw::Crate) => {
                "extern crate"
            }
            TokenKind::Ident(_)
                if self.at_word("union") && matches!(self.peek(1).kind, TokenKind::Ident(_)) =>
            {
                "union"
            }
            _ if self.at_macro_rules() => "macro definition",
            _ => return Ok(()),
        };
        let message = format!("{what} is not supported in {}", place.noun());
        Err(RustError::new(Phase::Parse, self.cur().span, message))
    }

    /// Takes a `default`, which only the items of impls can have.
    fn eat_wrong_default(&mut self) -> Result<(), RustError> {
        let span = self.cur().span;
        if self.eat_default() && !self.is_dry() {
            return Err(RustError::new(Phase::Parse, span, WRONG_DEFAULT));
        }
        Ok(())
    }

    /// Parses an item of a module, a block, or an impl.
    pub(super) fn parse_item_after_vis(
        &mut self,
        place: FnPlace,
        mut attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Option<Item>, RustError> {
        let has_vis = self.cur().span != start;
        let first = (self.cur().span, self.cur().context);
        let is_default = self.eat_default();
        let of_impl = place == FnPlace::Impl;
        if is_default && !of_impl && !self.at_kw(Kw::Impl) && !self.is_dry() {
            return Err(RustError::new(Phase::Parse, first.0, WRONG_DEFAULT));
        }
        if is_default {
            self.gate_at(Unstable::Specialization, first)?;
        }
        if of_impl {
            self.expect_no_free_item(place)?;
        }
        let (outer, before) = (self.blocks.borrow().len(), attrs.len());
        let item = self.in_item(|p| p.parse_item_kind(place, &mut attrs, start));
        let blocks = self.blocks.borrow_mut().split_off(outer);
        if let Ok(Some((ItemKind::Impl(decl), span))) = &item
            && is_default
            && decl.trait_path.is_none()
        {
            let message = "inherent impls cannot be default";
            return Err(RustError::new(Phase::Parse, *span, message));
        }
        let Some((mut kind, span)) = item? else {
            return Ok(None);
        };
        if !self.is_enabled(&attrs[before..])? {
            return Ok(None);
        }
        let has_no_vis = matches!(kind, ItemKind::Impl(_) | ItemKind::ExternBlock(_));
        if has_vis && has_no_vis && !self.is_dry() {
            let message = "visibility qualifiers are not permitted here";
            return Err(RustError::new(Phase::Parse, start, message));
        }
        match &mut kind {
            ItemKind::Fn(decl) if !self.is_dry() => {
                Self::check_variadic(decl, &attrs)?;
                check_tracked(decl.call.abi, &attrs)?;
                decl.unstable = feature_of(&attrs, "unstable");
                decl.unstable_in_constants = feature_of(&attrs, "rustc_const_unstable");
            }
            ItemKind::Trait(decl) => {
                (decl.message, decl.notes) = unimplemented(&attrs);
                if has_attr(&attrs, "rustc_deny_explicit_impl") {
                    decl.implementers = Implementers::Compiler;
                }
            }
            _ => {}
        }
        if let ItemKind::Impl(decl) = &mut kind {
            decl.is_default = is_default;
        }
        Ok(Some(Item {
            attrs: attrs.into(),
            vis,
            is_default,
            kind,
            span,
            within: self.place.within,
            blocks: blocks.into(),
        }))
    }

    /// Runs `parse` on an item, which does not see the locals around it.
    fn in_item<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> T {
        let outer = (self.place.text.clone(), core::mem::take(&mut self.bound));
        self.place.text.enter_item();
        let parsed = self.yielding_to(None, parse);
        (self.place.text, self.bound) = outer;
        parsed
    }

    /// The attributes inside of the body of the item are added to `attrs`. Gives nothing for an
    /// item in removed code that has no meaning.
    fn parse_item_kind(
        &mut self,
        place: FnPlace,
        attrs: &mut Vec<Attr>,
        start: Span,
    ) -> Result<Option<(ItemKind, Span)>, RustError> {
        if self.at_kw(Kw::Struct) {
            let (decl, end) = self.parse_struct_decl()?;
            return Ok(Some((ItemKind::Adt(Box::new(decl)), start.merge(end))));
        }
        if self.at_kw(Kw::Enum) {
            let (decl, end) = self.parse_enum_decl()?;
            return Ok(Some((ItemKind::Adt(Box::new(decl)), start.merge(end))));
        }
        if self.at_word("union") && matches!(self.peek(1).kind, TokenKind::Ident(_)) {
            let (decl, end) = self.parse_union_decl()?;
            return Ok(Some((ItemKind::Adt(Box::new(decl)), start.merge(end))));
        }
        if self.at_kw(Kw::Type) {
            let item = self.parse_type_item(start)?;
            let Some(ty) = item.value else {
                return self.without_value("type alias", item.span);
            };
            if !item.bounds.is_empty() && !self.is_dry() {
                let message = "bounds on `type`s in this context have no effect";
                return Err(RustError::new(Phase::Parse, item.span, message));
            }
            let decl = TypeAliasDecl {
                name: item.name,
                generics: item.generics,
                where_clause: item.where_clause,
                late_where: item.late_where,
                ty,
            };
            return Ok(Some((ItemKind::TypeAlias(Box::new(decl)), item.span)));
        }
        if self.at_kw(Kw::Static) {
            let decl = self.parse_static_decl(false, start)?;
            let span = decl.span;
            return Ok(Some((ItemKind::Static(Box::new(decl)), span)));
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
            let item = self.parse_const(start)?;
            let Some(init) = item.value else {
                return self.without_value("constant item", item.span);
            };
            let decl = ConstDecl {
                name: item.name,
                ty: item.ty,
                init,
                span: item.span,
            };
            return Ok(Some((ItemKind::Const(Box::new(decl)), item.span)));
        }
        let implementers = self.parse_implementers()?;
        let is_const_trait = is_const_trait || self.at_kw(Kw::Const) && implementers.is_some();
        let is_trait_start = implementers.is_some()
            || self.at_kw(Kw::Trait)
            || is_const_trait
            || (self.at_word("auto") && self.peek(1).kind == TokenKind::Kw(Kw::Trait))
            || (self.at_kw(Kw::Unsafe)
                && (self.peek(1).kind == TokenKind::Kw(Kw::Trait)
                    || (self.peek(1).is_word("auto")
                        && self.peek(2).kind == TokenKind::Kw(Kw::Trait))
                    || (self.peek(1).kind == TokenKind::Kw(Kw::Const)
                        && self.peek(2).kind == TokenKind::Kw(Kw::Trait))));
        if is_trait_start {
            if is_const_trait {
                self.gate(Unstable::ConstTrait)?;
            }
            let _ = self.eat_kw(Kw::Const);
            let is_unsafe = self.eat_kw(Kw::Unsafe);
            let _ = self.eat_kw(Kw::Const);
            let is_auto = if self.at_word("auto") {
                self.gate(Unstable::AutoTrait)?;
                self.advance();
                true
            } else {
                false
            };
            let mut decl = self.parse_trait_decl(attrs, start)?;
            decl.is_auto = is_auto;
            decl.is_unsafe = is_unsafe;
            if let Some((by, span)) = implementers {
                if decl.is_alias {
                    let message = "trait aliases cannot be `impl`-restricted";
                    return Err(RustError::new(Phase::Parse, span, message));
                }
                decl.implementers = by;
            }
            let span = decl.span;
            return Ok(Some((ItemKind::Trait(Box::new(decl)), span)));
        }
        if self.at_kw(Kw::Impl)
            || is_const_impl
            || (self.at_kw(Kw::Unsafe)
                && (self.peek(1).kind == TokenKind::Kw(Kw::Impl)
                    || (self.peek(1).kind == TokenKind::Kw(Kw::Const)
                        && self.peek(2).kind == TokenKind::Kw(Kw::Impl))))
        {
            let c1 = self.eat_kw(Kw::Const);
            let is_unsafe = self.eat_kw(Kw::Unsafe);
            let c2 = self.eat_kw(Kw::Const);
            let mut decl = self.parse_impl_block(attrs, c1 || c2, start)?;
            if is_unsafe && decl.trait_path.is_none() {
                let message = "inherent impls cannot be unsafe";
                return Err(RustError::new(Phase::Parse, decl.span, message));
            }
            decl.is_unsafe = is_unsafe;
            let span = decl.span;
            return Ok(Some((ItemKind::Impl(Box::new(decl)), span)));
        }
        if self.at_kw(Kw::Extern) && self.peek(1).kind == TokenKind::Kw(Kw::Crate) {
            let (decl, end) = self.parse_extern_crate()?;
            if !self.is_dry() {
                check_extern_self(&decl, attrs, start)?;
                if has_attr(attrs, "macro_use") && self.place.module != self.env.root {
                    let message = "an `extern crate` loading macros must be at the crate root";
                    return Err(RustError::new(Phase::Parse, start, message));
                }
                self.env.note_root(&decl.name, None);
            }
            return Ok(Some((
                ItemKind::ExternCrate(Box::new(decl)),
                start.merge(end),
            )));
        }
        if self.at_kw(Kw::Use) {
            self.advance();
            let tree = self.parse_use_tree()?;
            let end = self.expect(&TokenKind::Semi)?;
            if !self.is_dry() {
                self.check_imports(&tree)?;
            }
            return Ok(Some((ItemKind::Use(Box::new(tree)), start.merge(end))));
        }
        // `extern ["C"] { ... }` block (including Edition 2024 `unsafe extern "C" { ... }`).
        if self.is_extern_block_start() {
            let block = self.parse_extern_block(attrs)?;
            let span = block.span;
            return Ok(Some((ItemKind::ExternBlock(Box::new(block)), span)));
        }
        // Function declaration: `[const] [unsafe] [extern ["C"]] fn ...`
        if self.is_fn_start() {
            let decl = self.parse_fn_decl(place, attrs, start)?;
            let span = decl.span;
            return Ok(Some((ItemKind::Fn(Box::new(decl)), span)));
        }

        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            format!("expected item, found {}", self.cur().description()),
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

    /// The word before `fn` that changes what a call gives, if it is the token at `i`.
    fn fn_modifier(&self, i: usize) -> Option<Gives> {
        let token = self.peek(i);
        if token.is_word("async") {
            return Some(Gives::Future);
        }
        let next = &self.peek(i + 1).kind;
        let is_fn = matches!(next, TokenKind::Kw(Kw::Fn | Kw::Unsafe | Kw::Extern));
        (is_fn && token.is_word_since("gen", Edition::E2024)).then_some(Gives::Iterator)
    }

    pub(super) fn is_fn_start(&self) -> bool {
        self.fn_keyword().is_some()
    }

    /// The position of `fn` behind the qualifiers of a function that starts here.
    pub(super) fn fn_keyword(&self) -> Option<usize> {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::Kw(Kw::Const) {
            idx += 1;
        }
        if self.fn_modifier(idx).is_some() {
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
        (self.peek(idx).kind == TokenKind::Kw(Kw::Fn)).then_some(idx)
    }

    /// Takes the `...` that ends the parameters of a C-variadic function. The parameter begins
    /// at `start`.
    fn parse_variadic_end(&mut self, start: Span) -> Result<(), RustError> {
        let span = start.merge(self.expect(&TokenKind::DotDotDot)?);
        if self.is_dry() {
            return Ok(());
        }
        self.eat(&TokenKind::Comma);
        if self.at(&TokenKind::RParen) {
            return Ok(());
        }
        let message = "`...` must be the last argument of a C-variadic function";
        Err(RustError::new(Phase::Parse, span, message))
    }

    /// Checks what a C-variadic function with these attributes has to be, unless it is an item of
    /// an `extern` block.
    fn check_variadic(decl: &FnDecl, attrs: &[Attr]) -> Result<(), RustError> {
        let call = decl.call;
        if !call.is_variadic {
            return Ok(());
        }
        let abi = call.abi.name();
        let has_list = match abi {
            "C" | "C-unwind" => true,
            "sysv64" | "win64" | "efiapi" | "aapcs" => has_attr(attrs, "naked"),
            _ => false,
        };
        let message = if decl.is_const {
            "c-variadic const function definitions are unstable".into()
        } else if call.abi == Abi::RUST {
            "`...` is not supported for non-extern functions".into()
        } else if !has_list {
            format!("`...` is not supported for `extern \"{abi}\"` functions")
        } else if !call.is_unsafe {
            "functions with a C variable argument list must be unsafe".into()
        } else {
            return Ok(());
        };
        let span = match decl.params.last() {
            Some(FnParam::Variadic { span, .. }) if !decl.is_const => *span,
            _ => decl.span,
        };
        Err(RustError::new(Phase::Parse, span, message))
    }

    /// The parameters of a function with their parentheses, and whether `...` ends them. Each
    /// `impl Trait` in their types becomes a parameter in `generics`.
    fn parse_params(
        &mut self,
        place: FnPlace,
        generics: &mut Vec<GenericParam>,
    ) -> Result<(Vec<FnParam>, bool), RustError> {
        // A type that a macro puts there can come from another crate.
        let edition = self.expect(&TokenKind::LParen)?.edition();
        let mut is_first = true;
        let parsed = self.parse_forms(
            &TokenKind::RParen,
            |_| Form::Param,
            |p, _| {
                let (start, is_first) = (p.cur().span, core::mem::take(&mut is_first));
                if !p.at(&TokenKind::DotDotDot) {
                    return p.parse_param(is_first, place, edition).map(Some);
                }
                p.parse_variadic_end(start)?;
                if place.has_body() && !p.is_dry() {
                    let message = "missing pattern for `...` argument";
                    return Err(RustError::new(Phase::Parse, start, message));
                }
                Ok(None)
            },
        )?;
        self.expect(&TokenKind::RParen)?;
        let is_variadic = matches!(parsed.last(), Some(Some(FnParam::Variadic { .. }) | None));
        let mut params = Vec::with_capacity(parsed.len());
        for mut param in parsed.into_iter().flatten() {
            match &mut param {
                // A foreign function has no parameters for types.
                FnParam::Typed { ty, .. } if place.has_body() => {
                    ty.for_each_impl(&mut |t| hide_impl(t, generics));
                }
                // Only a body can use the list.
                FnParam::Variadic { .. } if !place.has_body() => continue,
                _ => {}
            }
            params.push(param);
        }
        Ok((params, is_variadic))
    }

    /// The types of a function pointer's parameters, which are not variables, and whether `...`
    /// ends them.
    pub(super) fn parse_pointer_params(&mut self) -> Result<(Vec<TypeExpr>, bool), RustError> {
        let outer = core::mem::take(&mut self.bound);
        let (params, is_variadic) = self.parse_params(FnPlace::Pointer, &mut Vec::new())?;
        self.bound = outer;
        if !self.is_dry() {
            check_plain_params(&params, FnPlace::Pointer)?;
        }
        let mut types = Vec::with_capacity(params.len());
        for param in params {
            match param {
                FnParam::Typed { ty, .. } => types.push(ty),
                FnParam::SelfParam { .. } | FnParam::Variadic { .. } => {}
            }
        }
        Ok((types, is_variadic))
    }

    /// Reads the name `self` of a parameter, which only code from the same place can use.
    fn bind_self(&mut self) -> Result<Span, RustError> {
        let context = self.cur().context;
        let span = self.expect_kw(Kw::SelfLower)?;
        self.bind("self", context);
        Ok(span)
    }

    /// A parameter of a function in this `place` and of this edition.
    fn parse_param(
        &mut self,
        is_first: bool,
        place: FnPlace,
        edition: Edition,
    ) -> Result<FnParam, RustError> {
        let start = self.cur().span;
        if self.is_self_param() || self.is_typed_self_param() {
            let message = match is_first {
                false => "unexpected `self` parameter in function",
                true => "`self` parameter is only allowed in associated functions",
            };
            if !(is_first && (place.has_self() || self.is_dry())) {
                return Err(RustError::new(Phase::Parse, start, message));
            }
        }
        if self.is_self_param() {
            let by = match self.eat(&TokenKind::And) {
                true => SelfBy::Ref {
                    lifetime: self.parse_lifetime().map(Box::new),
                    mutable: self.eat_kw(Kw::Mut),
                },
                false => SelfBy::Value {
                    is_mut: self.eat_kw(Kw::Mut),
                },
            };
            let span = start.merge(self.bind_self()?);
            if self.at(&TokenKind::Colon) {
                let message = "type not allowed for shorthand `self` parameter";
                return Err(RustError::new(Phase::Parse, span, message));
            }
            return Ok(FnParam::SelfParam { by, span });
        }
        if self.is_typed_self_param() {
            let is_mut = self.eat_kw(Kw::Mut);
            let pat = Pat {
                kind: PatKind::Ident {
                    is_mut,
                    by_ref: false,
                    name: String::from("self"),
                    subpat: None,
                },
                span: start.merge(self.bind_self()?),
            };
            self.expect(&TokenKind::Colon)?;
            let mut ty = self.parse_type()?;
            let span = start.merge(ty.span);
            let is_self = |t: &TypeExpr| t.as_ident() == Some("Self");
            let by = match &mut ty.kind {
                TypeExprKind::Ref {
                    lifetime,
                    mutable,
                    inner,
                } if is_self(inner) && !is_mut => SelfBy::Ref {
                    lifetime: lifetime.take(),
                    mutable: *mutable,
                },
                TypeExprKind::Path { segs, args } if *segs == ["Self"] && args.is_absent() => {
                    SelfBy::Value { is_mut }
                }
                _ => return Ok(FnParam::Typed { pat, ty, span }),
            };
            return Ok(FnParam::SelfParam { by, span });
        }
        // Where a type alone can be a parameter
        let unnamed = match place {
            FnPlace::Trait if edition == Edition::E2015 => Some("methods without bodies"),
            FnPlace::Pointer => Some("function pointer types"),
            _ => None,
        };
        if let Some(place) = unnamed.filter(|_| !self.is_plain_param()) {
            let ty = self.parse_type()?;
            let span = start.merge(ty.span);
            if self.at(&TokenKind::Colon) {
                let message = format!("patterns aren't allowed in {place}");
                return Err(RustError::new(Phase::Parse, span, message));
            }
            let kind = PatKind::Wildcard;
            let pat = Pat { kind, span: start };
            return Ok(FnParam::Typed { pat, ty, span });
        }
        let has_alternatives = self.at(&TokenKind::Or);
        let pat = match has_alternatives {
            true => self.parse_pat()?,
            false => self.nested(Self::parse_pat_no_or)?,
        };
        if has_alternatives || self.at(&TokenKind::Or) {
            let message = "function parameters require top-level or-patterns in parentheses";
            return Err(RustError::new(Phase::Parse, start, message));
        }
        self.expect(&TokenKind::Colon)?;
        let end = self.cur().span;
        if self.at(&TokenKind::DotDotDot) {
            self.parse_variadic_end(start)?;
            let span = start.merge(end);
            return Ok(FnParam::Variadic { pat, span });
        }
        let ty = self.parse_type()?;
        let span = start.merge(ty.span);
        Ok(FnParam::Typed { pat, ty, span })
    }

    /// Whether a parameter with a name comes next, where a type alone can be one.
    fn is_plain_param(&self) -> bool {
        use TokenKind::{And, AndAnd, Colon, FragOpen, Ident};
        let name = match self.cur().kind {
            FragOpen(FragGroup::Pat) => return true,
            And | AndAnd | TokenKind::Kw(Kw::Mut) => 1,
            _ => 0,
        };
        matches!(self.peek(name).kind, Ident(_)) && self.peek(name + 1).kind == Colon
    }

    /// Refuses qualifiers that a function cannot have (Reference, `items.fn.syntax`).
    fn check_fn_qualifiers(
        &self,
        place: FnPlace,
        start: Span,
        (is_const, gives): (bool, Gives),
    ) -> Result<(), RustError> {
        let message;
        let message = match place {
            _ if gives == Gives::Future && start.edition() < Edition::E2018 => {
                "`async fn` is not permitted in Rust 2015"
            }
            _ if self.is_dry() => return Ok(()),
            _ if is_const && gives != Gives::Result => {
                message = format!("functions cannot be both `const` and `{}`", gives.word());
                &message
            }
            FnPlace::Extern if is_const => {
                "functions in `extern` blocks cannot have `const` qualifier"
            }
            FnPlace::Trait if is_const => "functions in traits cannot be declared const",
            _ => return Ok(()),
        };
        Err(RustError::new(Phase::Parse, start, message))
    }

    /// Parses a function whose item begins at `start`.
    fn parse_fn_decl(
        &mut self,
        place: FnPlace,
        attrs: &mut Vec<Attr>,
        start: Span,
    ) -> Result<FnDecl, RustError> {
        if self.at_word("final") {
            self.gate(Unstable::FinalFn)?;
            self.advance();
        }
        let is_const = self.eat_kw(Kw::Const);
        let gives = self.fn_modifier(0).unwrap_or(Gives::Result);
        match gives {
            Gives::Result => {}
            Gives::Future => drop(self.advance()),
            Gives::Iterator => {
                self.gate(Unstable::GenBlock)?;
                self.advance();
            }
        }
        self.check_fn_qualifiers(place, start, (is_const, gives))?;
        let mut call = CallKind {
            is_unsafe: self.eat_kw(Kw::Unsafe),
            ..CallKind::default()
        };
        if self.eat_kw(Kw::Extern) {
            call.abi = self.parse_abi()?;
        }
        self.expect_kw(Kw::Fn)?;
        let (name, name_span) = self.expect_ident()?;
        let mut generics = self.parse_open_generics()?;
        if let (FnPlace::Extern, Some(p)) = (place, generics.first()) {
            let (kind, span) = match p {
                GenericParam::Type(p) => ("type", p.span),
                GenericParam::Const(p) => ("const", p.span),
            };
            let message = format!("foreign items may not have {kind} parameters");
            return Err(RustError::new(Phase::Parse, span, message));
        }
        let mut params;
        (params, call.is_variadic) = self.parse_params(place, &mut generics)?;
        if gives != Gives::Result && call.is_variadic {
            let message = format!("functions cannot be both `{}` and C-variadic", gives.word());
            return Err(RustError::new(Phase::Parse, start, message));
        }
        let ret = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else if self.at(&TokenKind::Colon) {
            let message = "return types are denoted using `->`";
            return Err(RustError::new(Phase::Parse, self.cur().span, message));
        } else {
            None
        };
        let where_clause = self.parse_where_clause()?;
        let out = (gives == Gives::Iterator).then(|| self.unique_name("out"));
        let is_naked = !self.is_dry() && has_attr(attrs, "naked");
        let mut later = None;
        let (body, end) = if place == FnPlace::Extern || self.at(&TokenKind::Semi) {
            let end = self.expect(&TokenKind::Semi)?;
            if !self.is_dry() {
                check_plain_params(&params, place)?;
            }
            (None, end)
        } else {
            self.declare_bound();
            let left = if is_naked { None } else { self.leave_body() };
            if let Some((body, end)) = left {
                later = body;
                (None, end)
            } else {
                let mut blk = self.yielding_to(out.clone(), Self::parse_block)?;
                attrs.extend(core::mem::take(&mut blk.attrs));
                let end = blk.span;
                (Some(blk), end)
            }
        };
        if is_naked {
            self.check_naked(&params, call.abi, attrs, start)?;
        }
        let (body, ret) = match gives {
            Gives::Result => (body, ret),
            Gives::Future | Gives::Iterator => {
                let span = start.merge(end);
                let moved = moved_params(&mut params);
                let ret = Some(gives.type_of(ret, span));
                if let Some(later) = &mut later {
                    later.wrap = Some(Wrap {
                        gives,
                        moved,
                        out,
                        span,
                    });
                    (None, ret)
                } else {
                    (body.map(|b| gives.body_of(b, moved, out, span)), ret)
                }
            }
        };
        let body = match (later, body) {
            (Some(later), _) => Some(FnBody::Block(Part::Later(Rc::new(later)))),
            (None, Some(block)) if is_naked => Some(naked_body(block, start)?),
            (None, body) => body.map(FnBody::from),
        };
        Ok(FnDecl {
            name,
            name_span,
            generics,
            where_clause,
            call,
            is_const,
            params: params.into(),
            ret,
            body,
            span: start.merge(end),
            unstable: None,
            unstable_in_constants: None,
            features: self.target_features(place, attrs, call.is_unsafe)?,
        })
    }

    /// Checks the parameters and the other attributes of a naked function, whose code the
    /// compiler adds nothing to (Reference, `attributes.codegen.naked`).
    fn check_naked(
        &self,
        params: &[FnParam],
        abi: Abi,
        attrs: &[Attr],
        start: Span,
    ) -> Result<(), RustError> {
        let error = |span, message| Err(RustError::new(Phase::Parse, span, message));
        let excluded = ["inline", "track_caller"];
        if let Some(attr) = attrs
            .iter()
            .find(|a| excluded.iter().any(|&name| a.path == [name]))
        {
            return error(attr.span, "attribute incompatible with `#[unsafe(naked)]`");
        }
        for param in params {
            if let FnParam::Typed { pat, .. } = param
                && !matches!(
                    pat.kind,
                    PatKind::Wildcard
                        | PatKind::Ident {
                            is_mut: false,
                            by_ref: false,
                            subpat: None,
                            ..
                        }
                )
            {
                return error(
                    pat.span,
                    "patterns not allowed in naked function parameters",
                );
            }
        }
        match abi == Abi::RUST {
            true => self.gate_at(Unstable::NakedRustAbi, (start, Context::default())),
            false => Ok(()),
        }
    }

    /// The features of the processor that a function with these attributes enables.
    fn target_features(
        &self,
        place: FnPlace,
        attrs: &[Attr],
        is_unsafe: bool,
    ) -> Result<TargetFeatures, RustError> {
        let own = attrs.iter().find(|a| a.path == ["target_feature"]);
        let Some(attr) = own.filter(|_| !self.is_dry()) else {
            return Ok(TargetFeatures::default());
        };
        let has = |feature: &str| self.has_feature(feature) || self.is_from_library(attr.context);
        let features = TargetFeatures::of(attrs, self.env.cfg.target, has)?;
        let is_inlined = |a: &&Attr| a.path == ["inline"] && a.args.words().eq(["always"]);
        let inlined = attrs.iter().find(is_inlined);
        if let Some(inlined) = inlined.filter(|_| !features.is_empty()) {
            let message = "cannot use `#[inline(always)]` with `#[target_feature]`";
            return Err(RustError::new(Phase::Parse, inlined.span, message));
        }
        if place == FnPlace::Trait && !is_unsafe {
            check_safe_method(&features, attrs)?;
        }
        Ok(features)
    }

    fn is_self_param(&self) -> bool {
        let mut idx = 0;
        let is_ref = self.peek(idx).kind == TokenKind::And;
        if is_ref {
            idx += 1;
            if matches!(self.peek(idx).kind, TokenKind::Lifetime(_)) {
                idx += 1;
            }
        }
        if self.peek(idx).kind == TokenKind::Kw(Kw::Mut) {
            idx += 1;
        }
        self.peek(idx).kind == TokenKind::Kw(Kw::SelfLower)
            && (is_ref || self.peek(idx + 1).kind != TokenKind::Colon)
    }

    fn is_typed_self_param(&self) -> bool {
        let mut idx = 0;
        if self.peek(idx).kind == TokenKind::Kw(Kw::Mut) {
            idx += 1;
        }
        self.peek(idx).kind == TokenKind::Kw(Kw::SelfLower)
            && self.peek(idx + 1).kind == TokenKind::Colon
    }

    /// The declaration of a struct, and where it ends.
    fn parse_struct_decl(&mut self) -> Result<(AdtDecl, Span), RustError> {
        self.expect_kw(Kw::Struct)?;
        let (name, name_span) = self.expect_ident()?;
        let generics = self.parse_generic_params()?;
        let where_clause;
        let (kind, end) = if self.at(&TokenKind::LParen) {
            let (fields, _) = self.parse_tuple_fields(FieldsOf::Type)?;
            where_clause = self.parse_where_clause()?;
            let end = self.expect(&TokenKind::Semi)?;
            (StructKind::Tuple(fields), end)
        } else {
            where_clause = self.parse_where_clause()?;
            if self.at(&TokenKind::LBrace) {
                let (fields, end) = self.parse_named_fields(FieldsOf::Type)?;
                (StructKind::Named(fields), end)
            } else {
                let end = self.expect(&TokenKind::Semi)?;
                (StructKind::Unit, end)
            }
        };
        let decl = AdtDecl {
            name,
            name_span,
            generics,
            where_clause,
            body: AdtBody::Struct(kind),
        };
        Ok((decl, end))
    }

    fn parse_named_fields(&mut self, of: FieldsOf) -> Result<(Vec<FieldDecl>, Span), RustError> {
        self.expect(&TokenKind::LBrace)?;
        let fields = self.parse_forms(
            &TokenKind::RBrace,
            |_| Form::Field,
            |p, attrs| {
                let start = p.cur().span;
                let vis = p.parse_field_vis(of)?;
                let (name, _) = p.expect_ident()?;
                p.expect(&TokenKind::Colon)?;
                let ty = p.parse_type()?;
                if p.at(&TokenKind::Eq) {
                    p.gate(Unstable::DefaultFieldValue)?;
                }
                let default = match p.eat(&TokenKind::Eq) {
                    true => Some(p.parse_expr()?),
                    false => None,
                };
                let end = default.as_ref().map_or(ty.span, |d| d.span);
                Ok(FieldDecl {
                    attrs,
                    vis,
                    name,
                    ty,
                    default,
                    span: start.merge(end),
                })
            },
        )?;
        let end = self.expect(&TokenKind::RBrace)?;
        Ok((fields, end))
    }

    fn parse_tuple_fields(
        &mut self,
        of: FieldsOf,
    ) -> Result<(Vec<TupleFieldDecl>, Span), RustError> {
        self.expect(&TokenKind::LParen)?;
        let fields = self.parse_forms(
            &TokenKind::RParen,
            |_| Form::Field,
            |p, attrs| {
                let start = p.cur().span;
                let vis = p.parse_field_vis(of)?;
                let ty = p.parse_type()?;
                Ok(TupleFieldDecl {
                    attrs,
                    vis,
                    span: start.merge(ty.span),
                    ty,
                })
            },
        )?;
        let end = self.expect(&TokenKind::RParen)?;
        Ok((fields, end))
    }

    /// The declaration of an enum, and where it ends.
    fn parse_enum_decl(&mut self) -> Result<(AdtDecl, Span), RustError> {
        self.expect_kw(Kw::Enum)?;
        let (name, name_span) = self.expect_ident()?;
        let generics = self.parse_generic_params()?;
        let where_clause = self.parse_where_clause()?;
        self.expect(&TokenKind::LBrace)?;
        let variants = self.parse_forms(
            &TokenKind::RBrace,
            |_| Form::Variant,
            |p, attrs| p.parse_variant(attrs),
        )?;
        let end = self.expect(&TokenKind::RBrace)?;
        let decl = AdtDecl {
            name,
            name_span,
            generics,
            where_clause,
            body: AdtBody::Enum(variants),
        };
        Ok((decl, end))
    }

    fn parse_variant(&mut self, attrs: Vec<Attr>) -> Result<VariantDecl, RustError> {
        let start = self.cur().span;
        self.expect_no_vis()?;
        let (name, mut end) = self.expect_ident()?;
        let kind = if self.at(&TokenKind::LBrace) {
            let (fields, close) = self.parse_named_fields(FieldsOf::Variant)?;
            end = close;
            StructKind::Named(fields)
        } else if self.at(&TokenKind::LParen) {
            let (fields, close) = self.parse_tuple_fields(FieldsOf::Variant)?;
            end = close;
            StructKind::Tuple(fields)
        } else {
            StructKind::Unit
        };
        let discriminant = match self.eat(&TokenKind::Eq) {
            true => Some(self.parse_expr()?),
            false => None,
        };
        let end = discriminant.as_ref().map_or(end, |value| value.span);
        let is_default = attrs
            .iter()
            .any(|a| a.path.last().map(String::as_str) == Some("default"));
        Ok(VariantDecl {
            attrs,
            name,
            kind,
            discriminant,
            is_default,
            span: start.merge(end),
        })
    }

    /// The declaration of a union, and where it ends.
    fn parse_union_decl(&mut self) -> Result<(AdtDecl, Span), RustError> {
        self.advance(); // contextual keyword `union`
        let (name, name_span) = self.expect_ident()?;
        let generics = self.parse_generic_params()?;
        let where_clause = self.parse_where_clause()?;
        let (fields, end) = self.parse_named_fields(FieldsOf::Type)?;
        let decl = AdtDecl {
            name,
            name_span,
            generics,
            where_clause,
            body: AdtBody::Union(fields),
        };
        Ok((decl, end))
    }

    /// The constant of a trait or impl, which has a name.
    fn parse_assoc_const(&mut self, start: Span) -> Result<ConstItem, RustError> {
        let name = self.peek(1);
        let is_unnamed = matches!(&name.kind, TokenKind::Ident(n) if n == "_");
        if is_unnamed && !self.is_dry() {
            let message = "`const` items in this context need a name";
            return Err(RustError::new(Phase::Parse, name.span, message));
        }
        self.parse_const(start)
    }

    fn parse_const(&mut self, start: Span) -> Result<ConstItem, RustError> {
        self.expect_kw(Kw::Const)?;
        let (name, at) = self.expect_ident_or_underscore()?;
        self.colon_of_type("const", at)?;
        let ty = self.parse_type()?;
        let value = match self.eat(&TokenKind::Eq) {
            true => Some(self.parse_value()?),
            false => None,
        };
        let span = start.merge(self.expect(&TokenKind::Semi)?);
        Ok(ConstItem {
            name,
            ty,
            value,
            span,
        })
    }

    /// Parses the value of a constant or a static, up to the `;` behind it.
    fn parse_value(&mut self) -> Result<Part<Expr>, RustError> {
        match self.leave_value() {
            Some(value) => Ok(Part::Later(Rc::new(value))),
            None => self.parse_expr().map(Part::from),
        }
    }

    fn parse_type_item(&mut self, start: Span) -> Result<TypeItem, RustError> {
        self.expect_kw(Kw::Type)?;
        let (name, _) = self.expect_ident()?;
        let generics = self.parse_generic_params()?;
        let bounds = match self.eat(&TokenKind::Colon) {
            true => self.parse_bounds()?,
            false => Vec::new(),
        };
        let mut where_clause = self.parse_where_clause()?;
        let (mut value, mut late_where) = (None, None);
        if self.eat(&TokenKind::Eq) {
            value = Some(self.parse_type()?);
            late_where = self.at_kw(Kw::Where).then(|| self.cur().span);
            where_clause.append(self.parse_where_clause()?);
        }
        let span = start.merge(self.expect(&TokenKind::Semi)?);
        Ok(TypeItem {
            name,
            generics,
            bounds,
            where_clause,
            value,
            late_where,
            span,
        })
    }

    /// An item that has to have a value here: the error says that `what` lacks it. In code that is
    /// no part of the program, it is nothing.
    fn without_value<T>(&self, what: &str, span: Span) -> Result<Option<T>, RustError> {
        match self.is_dry() {
            true => Ok(None),
            false => {
                let message = format!("{what} without body");
                Err(RustError::new(Phase::Parse, span, message))
            }
        }
    }

    /// Takes the `:` before the type of an item of the kind `what`, whose name is at `name`.
    fn colon_of_type(&mut self, what: &str, name: Span) -> Result<(), RustError> {
        if self.at(&TokenKind::Eq) {
            let message = format!("missing type for `{what}` item");
            return Err(RustError::new(Phase::Parse, name.end_of(0), message));
        }
        self.expect(&TokenKind::Colon).map(drop)
    }

    pub(super) fn parse_static_decl(
        &mut self,
        is_extern_item: bool,
        start: Span,
    ) -> Result<StaticDecl, RustError> {
        self.expect_kw(Kw::Static)?;
        let is_mut = self.eat_kw(Kw::Mut);
        let (name, at) = self.expect_ident()?;
        self.colon_of_type("static", at)?;
        let ty = self.parse_type()?;
        let init = if is_extern_item || self.at(&TokenKind::Semi) {
            None
        } else {
            self.expect(&TokenKind::Eq)?;
            Some(self.parse_value()?)
        };
        let end = self.expect(&TokenKind::Semi)?;
        Ok(StaticDecl {
            name,
            is_mut,
            is_unsafe: false,
            ty,
            init,
            span: start.merge(end),
        })
    }

    /// Parses what can follow `extern`: the name of a calling convention.
    pub(super) fn parse_abi(&mut self) -> Result<Abi, RustError> {
        let (TokenKind::StrLit(name) | TokenKind::RawStrLit(name, _)) = &self.cur().kind else {
            return Ok(Abi::C);
        };
        if let Some(part) = Unstable::abi(name) {
            self.gate(part)?;
        }
        let abi = match Abi::named(name) {
            _ if self.is_dry() => Ok(Abi::C),
            Some(abi) if abi.is_supported(self.env.cfg.target) => Ok(abi),
            Some(_) => Err(format!(
                "\"{name}\" is not a supported ABI for the current target"
            )),
            None => Err(format!("invalid ABI: found `{name}`")),
        };
        let span = self.cur().span;
        self.advance();
        abi.map_err(|message| RustError::new(Phase::Parse, span, message))
    }

    fn parse_extern_block(&mut self, attrs: &mut Vec<Attr>) -> Result<ExternBlock, RustError> {
        let start = self.cur().span;
        let is_unsafe = self.eat_kw(Kw::Unsafe);
        self.expect_kw(Kw::Extern)?;
        let abi = self.parse_abi()?;
        self.expect(&TokenKind::LBrace)?;
        attrs.append(&mut self.parse_inner_attrs()?);
        let mut items = Vec::new();
        self.parse_body(&mut items, Self::parse_extern_item)?;
        let end = self.expect(&TokenKind::RBrace)?;
        let (mut links, mut wasm_module) = (Vec::new(), None);
        for attr in attrs.iter().filter(|a| a.path == ["link"]) {
            if self.is_dry() {
                continue;
            }
            match Link::parse(attr, &self.env.cfg)? {
                Some(Link::Library(library)) => links.push(library),
                Some(Link::WasmModule(module)) => wasm_module = Some(module),
                None => {}
            }
        }
        for item in &mut items {
            let form = match &mut item.kind {
                ForeignKind::Fn(f) if f.name == "main" => {
                    let message = "the `main` function cannot be declared in an `extern` block";
                    return Err(RustError::new(Phase::Parse, item.span, message));
                }
                ForeignKind::Fn(f) if f.call.is_variadic && !abi.has_variadic() => {
                    let abi = abi.name();
                    let message = format!(
                        "C-variadic functions with the \"{abi}\" calling convention are not \
                         supported"
                    );
                    return Err(RustError::new(Phase::Parse, item.span, message));
                }
                ForeignKind::Fn(f) => {
                    f.call.abi = abi;
                    Form::ForeignFn
                }
                ForeignKind::Static(_) => Form::ForeignStatic,
                ForeignKind::Type(_) => Form::ForeignType,
            };
            self.check_attrs(&item.attrs, form)?;
            check_tracked(abi, &item.attrs)?;
            item.ordinal = ordinal_of(&item.attrs, &links)?;
        }
        Ok(ExternBlock {
            is_unsafe,
            links,
            wasm_module,
            items,
            span: start.merge(end),
        })
    }

    fn parse_extern_item(
        &mut self,
        attrs: Vec<Attr>,
        items: &mut Vec<ForeignItem>,
    ) -> Result<(), RustError> {
        let start = self.cur().span;
        let vis = self.parse_vis()?;
        self.eat_wrong_default()?;
        self.expect_no_free_item(FnPlace::Extern)?;
        let is_safe = self.at_word("safe");
        let is_qualified = is_safe || self.at_kw(Kw::Unsafe);
        if is_qualified {
            self.advance();
        }
        let (kind, span) = if self.at_kw(Kw::Static) {
            let mut decl = self.parse_static_decl(true, start)?;
            decl.is_unsafe = !is_safe;
            let span = decl.span;
            (ForeignKind::Static(Box::new(decl)), span)
        } else if self.at_kw(Kw::Type) && !is_qualified {
            self.gate(Unstable::ExternType)?;
            let item = self.parse_type_item(start)?;
            let excess = [
                (!item.bounds.is_empty(), "bounds"),
                (!item.generics.is_empty(), "generic parameters"),
                (!item.generics.lifetimes.is_empty(), "generic parameters"),
                (!item.where_clause.is_empty(), "`where` clauses"),
                (item.value.is_some(), "a body"),
            ];
            let excess = excess.iter().find(|(is_there, _)| *is_there);
            if let Some((_, what)) = excess.filter(|_| !self.is_dry()) {
                let message = format!("`type`s inside `extern` blocks cannot have {what}");
                return Err(RustError::new(Phase::Parse, item.span, message));
            }
            (ForeignKind::Type(item.name), item.span)
        } else {
            let mut decl = self.parse_fn_decl(FnPlace::Extern, &mut Vec::new(), start)?;
            decl.call.is_unsafe = !is_safe;
            let span = decl.span;
            (ForeignKind::Fn(Box::new(decl)), span)
        };
        let within = self.place.within;
        items.push(ForeignItem {
            attrs: attrs.into(),
            decl: Decl { vis, within },
            kind,
            is_qualified,
            ordinal: None,
            span,
        });
        Ok(())
    }

    fn parse_trait_decl(
        &mut self,
        attrs: &mut Vec<Attr>,
        start: Span,
    ) -> Result<TraitDecl, RustError> {
        let first = (self.cur().span, self.cur().context);
        self.expect_kw(Kw::Trait)?;
        let (name, _) = self.expect_ident()?;
        let generics = self.parse_generic_params()?;
        let is_alias = self.eat(&TokenKind::Eq);
        if is_alias {
            self.gate_at(Unstable::TraitAlias, first)?;
        }
        let mut bounds = Vec::new();
        if is_alias || self.eat(&TokenKind::Colon) {
            bounds = self.parse_bounds()?;
        }
        let where_clause = self.parse_where_clause()?;
        let mut items = Vec::new();
        let end = if is_alias {
            self.expect(&TokenKind::Semi)?
        } else {
            self.expect(&TokenKind::LBrace)?;
            attrs.append(&mut self.parse_inner_attrs()?);
            self.parse_body(&mut items, |p, attrs, items| {
                p.in_item(|p| p.parse_trait_item(attrs, items))
            })?;
            self.expect(&TokenKind::RBrace)?
        };
        for (attrs, item) in &items {
            let form = match item {
                TraitItem::Fn(f) if f.body.is_none() => Form::RequiredMethod,
                TraitItem::Fn(_) => Form::ProvidedMethod,
                TraitItem::Const { .. } => Form::AssocConst,
                TraitItem::Type { .. } => Form::AssocType,
            };
            self.check_attrs(attrs, form)?;
        }
        let (item_attrs, items) = items.into_iter().unzip();
        Ok(TraitDecl {
            name,
            generics,
            bounds,
            where_clause,
            items,
            item_attrs,
            is_alias,
            message: None,
            notes: Vec::new(),
            is_auto: false,
            is_unsafe: false,
            implementers: Implementers::Anyone,
            span: start.merge(end),
        })
    }

    /// The modules that can implement a trait, if `impl(path)` before one starts here.
    fn parse_implementers(&mut self) -> Result<Option<(Implementers, Span)>, RustError> {
        if !self.at_kw(Kw::Impl) || self.peek(1).kind != TokenKind::LParen {
            return Ok(None);
        }
        // The type of an impl can be in parentheses.
        let start = self.cursor.mark();
        self.cursor.skip(1);
        self.cursor.skip_group();
        while self.at_kw(Kw::Const) || self.at_kw(Kw::Unsafe) || self.at_word("auto") {
            self.cursor.skip(1);
        }
        let is_trait = self.at_kw(Kw::Trait);
        self.cursor.reset(start);
        if !is_trait {
            return Ok(None);
        }
        self.gate(Unstable::ImplRestriction)?;
        let first = self.advance();
        if !self.at_scope() {
            let (at, message) = (self.peek(1).span, "incorrect `impl` restriction");
            return Err(RustError::new(Phase::Parse, at, message));
        }
        let vis = self.parse_scope("trait implementation")?;
        let span = first.merge(self.prev_span());
        Ok(Some((Implementers::Within(vis), span)))
    }

    fn parse_trait_item(
        &mut self,
        mut attrs: Vec<Attr>,
        items: &mut Vec<(Vec<Attr>, TraitItem)>,
    ) -> Result<(), RustError> {
        let (start, before) = (self.cur().span, attrs.len());
        self.expect_no_vis()?;
        self.eat_wrong_default()?;
        self.expect_no_static()?;
        self.expect_no_free_item(FnPlace::Trait)?;
        let first = (self.cur().span, self.cur().context);
        let item = if self.at_kw(Kw::Type) {
            let item = self.parse_type_item(start)?;
            if item.value.is_some() {
                self.gate_at(Unstable::AssocTypeDefault, first)?;
            }
            TraitItem::Type {
                name: item.name,
                generics: item.generics,
                bounds: item.bounds,
                where_clause: item.where_clause,
                default: item.value,
                span: item.span,
            }
        } else if self.at_kw(Kw::Const) && !self.is_fn_start() {
            let item = self.parse_assoc_const(start)?;
            TraitItem::Const {
                name: item.name,
                ty: item.ty,
                default: item.value,
                span: item.span,
            }
        } else {
            let mut decl = self.parse_fn_decl(FnPlace::Trait, &mut attrs, start)?;
            if !self.is_enabled(&attrs[before..])? {
                return Ok(());
            }
            if !self.is_dry() {
                Self::check_variadic(&decl, &attrs)?;
                check_tracked(decl.call.abi, &attrs)?;
            }
            decl.unstable = feature_of(&attrs, "unstable");
            TraitItem::Fn(decl)
        };
        items.push((attrs, item));
        Ok(())
    }

    /// The generic parameters of a function or an impl. Each `impl Trait` in their bounds is
    /// another one.
    fn parse_open_generics(&mut self) -> Result<GenericParams, RustError> {
        let mut generics = self.parse_generic_params()?;
        for i in 0..generics.len() {
            let GenericParam::Type(p) = &mut generics.params[i] else {
                continue;
            };
            let mut bounds = core::mem::take(&mut p.bounds);
            for b in &mut bounds {
                b.for_each_impl(true, &mut |t| hide_impl(t, &mut generics));
            }
            if let GenericParam::Type(p) = &mut generics.params[i] {
                p.bounds = bounds;
            }
        }
        Ok(generics)
    }

    /// Whether a type like `<T as Trait>::Name` and no generic parameters come next, where both can.
    pub(super) fn at_qualified_type(&self) -> bool {
        use TokenKind::{Colon, Comma, Eq, Gt, Ident, Kw, Lifetime, Lt, Pound};
        let is_params = match &self.peek(1).kind {
            Gt | Pound | Lifetime(_) | Kw(crate::rust::token::Kw::Const) => true,
            Ident(_) => matches!(self.peek(2).kind, Gt | Comma | Colon | Eq),
            _ => false,
        };
        self.at(&Lt) && !is_params
    }

    fn parse_impl_block(
        &mut self,
        attrs: &mut Vec<Attr>,
        mut is_const_impl: bool,
        start: Span,
    ) -> Result<ImplBlock, RustError> {
        self.expect_kw(Kw::Impl)?;
        let generics = match self.at_qualified_type() {
            true => GenericParams::default(),
            false => self.parse_open_generics()?,
        };
        // `#![feature(const_trait_impl)]`: optional `const` / `[const]` trait impl qualifier.
        if self.at_kw(Kw::Const) || self.at(&TokenKind::LBracket) {
            let is_const = self.at_kw(Kw::Const) || self.peek(1).kind == TokenKind::Kw(Kw::Const);
            if is_const {
                self.gate(Unstable::ConstTrait)?;
            }
        }
        if self.at_kw(Kw::Const) {
            is_const_impl = true;
            self.advance();
        } else if self.at(&TokenKind::LBracket)
            && self.peek(1).kind == TokenKind::Kw(Kw::Const)
            && self.peek(2).kind == TokenKind::RBracket
        {
            is_const_impl = true;
            self.advance();
            self.advance();
            self.advance();
        }
        // `!` alone is a type.
        let is_type = matches!(
            self.peek(1).kind,
            TokenKind::LBrace | TokenKind::Kw(Kw::For | Kw::Where)
        );
        if self.at(&TokenKind::Bang) && !is_type {
            self.gate(Unstable::NegativeImpl)?;
        }
        let is_negative = !is_type && self.eat(&TokenKind::Bang);
        let first_ty = self.parse_type()?;
        let trait_span = first_ty.span;
        let (trait_path, target) = if self.eat_kw(Kw::For) {
            let tp = match first_ty.kind {
                TypeExprKind::Path { segs, args } => (segs, args),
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
        self.expect(&TokenKind::LBrace)?;
        attrs.append(&mut self.parse_inner_attrs()?);
        let mut items: Vec<Item> = Vec::new();
        let of_trait = trait_path.is_some();
        let item: Element<'a, Item> = match trait_path {
            Some(_) => |p, attrs, items| {
                let start = p.cur().span;
                let vis = p.expect_no_vis()?;
                p.expect_no_static()?;
                items.extend(p.parse_item_after_vis(FnPlace::Impl, attrs, vis, start)?);
                Ok(())
            },
            None => |p, attrs, items| {
                let start = p.cur().span;
                let vis = p.parse_vis()?;
                p.expect_no_static()?;
                items.extend(p.parse_item_after_vis(FnPlace::Impl, attrs, vis, start)?);
                Ok(())
            },
        };
        self.parse_body(&mut items, item)?;
        for item in &mut items {
            let form = match item.kind {
                ItemKind::Fn(_) if of_trait => Form::ImplMethod,
                ItemKind::Fn(_) => Form::Method,
                ItemKind::Const(_) => Form::AssocConst,
                _ => Form::AssocType,
            };
            self.check_attrs(&item.attrs, form)?;
            if let ItemKind::Fn(f) = &item.kind {
                if of_trait && !f.call.is_unsafe {
                    check_safe_method(&f.features, &item.attrs)?;
                }
                check_symbol(item, &f.name, &[&f.generics, &generics])?;
            }
            if matches!(item.kind, ItemKind::TypeAlias(_)) && !of_trait {
                let message = "inherent associated types are unstable";
                return Err(RustError::new(Phase::Parse, item.span, message));
            }
            if let ItemKind::TypeAlias(a) = &item.kind
                && let Some(at) = a.ty.first_impl()
            {
                self.gate_at(Unstable::AssocTypeOpaque, (at, Context::default()))?;
            }
            lacks_body(item, "associated function in `impl` without body")?;
            if let ItemKind::Fn(f) = &mut item.kind {
                if f.is_const && trait_path.is_some() {
                    let message = "functions in trait impls cannot be declared const";
                    return Err(RustError::new(Phase::Parse, item.span, message));
                }
                f.is_const |= is_const_impl;
            }
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(ImplBlock {
            is_unsafe: false,
            is_negative,
            is_default: false,
            is_derived: false,
            generics,
            where_clause,
            trait_path,
            trait_span,
            target,
            items,
            span: start.merge(end),
        })
    }

    /// Moves to the items of the inline module `name`; `path` is the value of the `#[path]`
    /// before it, which can also be in it. Returns the place of its declaration and its inner
    /// attributes.
    pub(super) fn enter_module(
        &mut self,
        name: &str,
        path: Option<&str>,
    ) -> (Place, Result<Vec<Attr>, RustError>) {
        let module = self.env.names.borrow_mut().child(self.place.module, name);
        let mut inner = Place {
            module,
            dirs: Rc::new(self.place.dirs.inline(name, path)),
            ..self.place.clone()
        };
        inner.text.enter_module();
        let outer = core::mem::replace(&mut self.place, inner);
        let attrs = self.parse_inner_attrs();
        let own = attrs.as_deref().ok().and_then(path_attr);
        if path.is_none() && own.is_some() {
            self.place.dirs = Rc::new(outer.dirs.inline(name, own));
        }
        (outer, attrs)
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
            let (outer, attrs) = self.enter_module(&name, path);
            let (attrs, mut items) = (attrs?, Vec::new());
            if !self.is_enabled(&attrs)? {
                self.place = outer;
                self.cursor.reset(open);
                self.cursor.skip_group();
                return Ok(Vec::new());
            }
            let attrs = self.module_attrs(attrs)?;
            while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                items.append(&mut self.parse_items_or_macro()?);
            }
            span = span.merge(self.expect(&TokenKind::RBrace)?);
            contents = Contents { attrs, items };
            after = core::mem::replace(&mut self.place, outer).text;
        }
        if !self.is_enabled(&contents.attrs)? {
            return Ok(Vec::new());
        }
        if has_attr(&attrs, "macro_use") || has_attr(&contents.attrs, "macro_use") {
            self.place.text = after;
        }
        let (mut attrs, mut inner) = (attrs, contents.attrs);
        attrs.append(&mut inner);
        self.check_attrs(&attrs, Form::Module)?;
        let items = contents.items;
        Ok(vec![Item {
            attrs: attrs.into(),
            vis,
            is_default: false,
            kind: ItemKind::Mod(Box::new(ModDecl { name, items })),
            span,
            within: self.place.within,
            blocks: ThinVec::new(),
        }])
    }

    /// Parses the file of `mod name;`. Returns also the textual scope at its end.
    fn parse_module_file(
        &mut self,
        name: &str,
        path: Option<&str>,
        span: Span,
    ) -> Result<(Contents, TextScope), Vec<RustError>> {
        let module = self.env.names.borrow_mut().child(self.place.module, name);
        let mut place = Place {
            module,
            ..self.place.clone()
        };
        place.text.enter_module();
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
        let mut sub = Parser::new(self.env, file.tokens.into(), place);
        sub.stream = file.stream;
        let contents = sub.parse_file()?;
        Ok((contents, sub.place.text))
    }

    /// Imports cannot refer to generic parameters (Reference, `items.use.path.disallowed`).
    fn check_imports(&self, tree: &UseTree) -> Result<(), RustError> {
        if !self.env.names.borrow().is_block(self.place.module) {
            return Ok(());
        }
        for (path, _) in tree.imports() {
            let first = path.names().first();
            if first.is_some_and(|name| self.place.text.has_param(name)) {
                let message = "imports cannot refer to type parameters";
                return Err(RustError::new(Phase::Parse, path.place(0), message));
            }
        }
        Ok(())
    }

    pub(super) fn parse_use_tree(&mut self) -> Result<UseTree, RustError> {
        let tree = self.parse_use_subtree(true)?;
        if self.is_dry() {
            return Ok(tree);
        }
        for (path, binds) in tree.imports() {
            // `use a::super::{self};`
            let is_keyword = |n: &str| matches!(n, "self" | "super" | "crate");
            if matches!(&binds, Binds::Name(n) if is_keyword(n)) {
                let last = path.names().len().checked_sub(1);
                let at = last.map_or(self.prev_span(), |i| path.place(i));
                let message = "imports need to be explicitly named";
                return Err(RustError::new(Phase::Parse, at, message));
            }
        }
        if !self.is_dry() {
            self.env.note_imports(&tree, None);
        }
        Ok(tree)
    }

    /// Parses a part of an import. No name comes before the first one.
    fn parse_use_subtree(&mut self, is_first: bool) -> Result<UseTree, RustError> {
        if !is_first && !self.is_dry() {
            self.expect_no_root()?;
        }
        // The path can begin with a substituted type.
        self.eat(&TokenKind::FragOpen(FragGroup::Ty));
        let span = self.cur().span;
        let is_relative = matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Star);
        let root = match self.eat_path_root() {
            None if is_first && is_relative && self.starts_at_root(span) => {
                Some(String::from(names::ROOT))
            }
            root => root.filter(|_| is_first),
        };
        let tree = self.parse_use_tree_after(is_first && root.is_none())?;
        Ok(match root {
            Some(text) => UseTree::Path {
                prefix: SpannedName { text, span },
                rest: Box::new(tree),
            },
            None => tree,
        })
    }

    fn expect_no_root(&self) -> Result<(), RustError> {
        if !self.at(&TokenKind::ColonColon) {
            return Ok(());
        }
        let message = "the crate root in paths can only be used in start position";
        Err(RustError::new(Phase::Parse, self.cur().span, message))
    }

    fn parse_use_tree_after(&mut self, is_first: bool) -> Result<UseTree, RustError> {
        let at = self.cur().span;
        if self.eat(&TokenKind::Star) {
            if is_first && !self.is_dry() {
                let message = "cannot glob-import all possible crates";
                return Err(RustError::new(Phase::Parse, at, message));
            }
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
        let span = self.cur().span;
        let root = self.eat_dollar_crate();
        let is_root = root.is_some();
        let text = match root {
            Some(root) => root,
            None => self.expect_path_seg()?.0,
        };
        let name = SpannedName { text, span };
        self.eat(&TokenKind::FragClose(FragGroup::Ty));
        if self.eat(&TokenKind::ColonColon) {
            self.expect_no_root()?;
            let rest = Box::new(self.parse_use_subtree(false)?);
            return Ok(UseTree::Path { prefix: name, rest });
        }
        let alias = match self.eat_kw(Kw::As) {
            true => Some(self.expect_ident_or_underscore()?.0),
            false => None,
        };
        if is_first && is_root && alias.is_none() && !self.is_dry() {
            let message = "imports need to be explicitly named";
            return Err(RustError::new(Phase::Parse, at, message));
        }
        Ok(UseTree::Name { name, alias })
    }
}

/// Checks that the parameters of a function without a body have no patterns.
fn check_plain_params(params: &[FnParam], place: FnPlace) -> Result<(), RustError> {
    let (place, allows_mut) = match place {
        FnPlace::Extern => ("foreign function declarations", false),
        FnPlace::Pointer => ("function pointer types", false),
        FnPlace::Free | FnPlace::Impl | FnPlace::Trait => ("functions without bodies", true),
    };
    for param in params {
        let (FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. }) = param else {
            continue;
        };
        let is_plain = match &pat.kind {
            PatKind::Wildcard => true,
            PatKind::Ident {
                is_mut,
                by_ref,
                subpat,
                ..
            } => !by_ref && subpat.is_none() && (allows_mut || !is_mut),
            _ => false,
        };
        if !is_plain {
            let message = format!("patterns aren't allowed in {place}");
            return Err(RustError::new(Phase::Parse, pat.span, message));
        }
    }
    Ok(())
}

/// The statements that move the parameters of an `async` function into variables of its body.
/// They are dropped like the parameters of another function, and also if nothing uses them.
fn moved_params(params: &mut [FnParam]) -> Vec<Stmt> {
    let mut stmts = Vec::with_capacity(params.len());
    for (i, param) in params.iter_mut().enumerate() {
        match param {
            FnParam::SelfParam { by, span } => {
                let is_mut = match by {
                    SelfBy::Value { is_mut } => core::mem::take(is_mut),
                    SelfBy::Ref { .. } => false,
                };
                let mut pat = variable("self", is_mut, *span);
                move_param(i, &mut pat, *span, &mut stmts);
            }
            FnParam::Typed { pat, span, .. } | FnParam::Variadic { pat, span } => {
                move_param(i, pat, *span, &mut stmts);
            }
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
            // The pattern can bind by a mutable reference.
            let name = names::unique("", index as u32);
            declare(variable(&name, true, span), &name);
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
            attrs: ThinVec::new(),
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

/// Refuses a symbol of its own for an item that can have several, or a name that a symbol cannot
/// have (Reference, `abi.no_mangle`).
fn check_symbol(item: &Item, name: &str, of: &[&GenericParams]) -> Result<(), RustError> {
    let is = |a: &Attr, name: &str| a.path == [name];
    let gives_symbol = |a: &&Attr| is(a, "no_mangle") || is(a, "export_name");
    let Some(attr) = item.attrs.iter().find(gives_symbol) else {
        return Ok(());
    };
    let message = match name.is_ascii() || !is(attr, "no_mangle") {
        _ if of.iter().any(|generics| !generics.is_empty()) => {
            "functions generic over types or consts must be mangled"
        }
        true => return Ok(()),
        false => "`#[no_mangle]` requires ASCII identifier",
    };
    Err(RustError::new(Phase::Parse, item.span, message))
}

/// Refuses features on a safe method of a trait: who calls it cannot know of them (Reference,
/// `attributes.codegen.target_feature.allowed-positions`).
fn check_safe_method(features: &TargetFeatures, attrs: &[Attr]) -> Result<(), RustError> {
    let own = attrs.iter().find(|a| a.path == ["target_feature"]);
    let Some(attr) = own.filter(|_| !features.is_empty()) else {
        return Ok(());
    };
    let message = "`#[target_feature(..)]` cannot be applied to safe trait method";
    Err(RustError::new(Phase::Parse, attr.span, message))
}

/// Refuses `#[track_caller]` for a function with this ABI if that is not the one of Rust.
pub(super) fn check_tracked(abi: Abi, attrs: &[Attr]) -> Result<(), RustError> {
    match attrs.iter().find(|a| a.path == ["track_caller"]) {
        Some(attr) if abi != Abi::RUST => {
            let message = "`#[track_caller]` can only be used with the Rust ABI";
            Err(RustError::new(Phase::Parse, attr.span, message))
        }
        _ => Ok(()),
    }
}

/// The unstable features that a macro with these attributes can use.
pub(super) fn allowed_by(attrs: &[Attr]) -> Vec<String> {
    let mut attrs = attrs.iter();
    let own = attrs.find(|a| a.path == ["allow_internal_unstable"]);
    own.map_or_else(Vec::new, |a| a.args.words().collect())
}

/// The form of an item outside of traits, impls, and extern blocks.
fn form_of(kind: &ItemKind) -> Form {
    match kind {
        ItemKind::Fn(_) => Form::Fn,
        ItemKind::Adt(d) | ItemKind::Derives(d) => match d.body {
            AdtBody::Struct(_) => Form::Struct,
            AdtBody::Enum(_) => Form::Enum,
            AdtBody::Union(_) => Form::Union,
        },
        ItemKind::TypeAlias(_) => Form::TypeAlias,
        ItemKind::Const(_) => Form::Const,
        ItemKind::Static(_) => Form::Static,
        ItemKind::ExternBlock(_) => Form::ExternBlock,
        ItemKind::Trait(_) => Form::Trait,
        ItemKind::ExternCrate(_) => Form::ExternCrate,
        ItemKind::Impl(i) if i.trait_path.is_some() => Form::TraitImpl,
        ItemKind::Impl(_) => Form::InherentImpl,
        ItemKind::Mod(_) => Form::Module,
        ItemKind::Use(_) => Form::Use,
        ItemKind::GlobalAsm(_) => Form::GlobalAsm,
    }
}

pub(super) fn block_expr(b: Block) -> Expr {
    Expr {
        span: b.span,
        kind: ExprKind::Block {
            label: None,
            is_unsafe: false,
            block: Box::new(b),
        },
    }
}

/// The value of `#[path = ".."]`.
pub(super) fn path_attr(attrs: &[Attr]) -> Option<&str> {
    let is_it = |a: &&Attr| a.path == ["path"];
    attrs.iter().filter(is_it).find_map(|a| a.args.text())
}

/// The places before `end` of the attributes of `macro_rules!` items.
fn nested_macros(c: &mut Cursor<'_>, end: Mark) -> Vec<Mark> {
    let mut found = Vec::new();
    let mut attrs = None;
    c.skip(1);
    while c.mark() < end && !c.is_at_end() {
        let at = c.mark();
        if matches!(c.cur().kind, TokenKind::Pound) && matches!(c.peek(1).kind, TokenKind::LBracket)
        {
            attrs.get_or_insert(at);
            c.skip(1);
            c.eat_group(Delim::Bracket);
            continue;
        }
        if let Some(first) = attrs.take()
            && c.cur().is_word("macro_rules")
        {
            found.push(first);
        }
        c.skip(1);
    }
    found
}
