//! Item-level parsing: `fn`, `struct`, `enum`, `union`, `type`, `const`,
//! `static`, `extern`, `impl`, `mod`, `use`, `macro_rules!`, and top-level
//! macro invocations.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{DeferredItemMacro, Parser};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::macros;
use crate::rust::span::Span;
use crate::rust::token::{Delim, Kw, TokenKind};

impl<'a> Parser<'a> {
    pub(crate) fn parse_crate(&mut self) -> Result<Crate, Vec<RustError>> {
        let attrs = match self.parse_inner_attrs() {
            Ok(a) => a,
            Err(e) => return Err(alloc::vec![e]),
        };
        if !self.cfg.attrs_enabled(&attrs) {
            return Ok(Crate {
                attrs,
                items: Vec::new(),
            });
        }
        let prev_defer = self.allow_defer_item_macros;
        self.allow_defer_item_macros = true;
        let mut items = Vec::new();
        while !self.at_eof() {
            match self.parse_items_or_macro() {
                Ok(mut more) => items.append(&mut more),
                Err(e) => {
                    self.errors.push(e);
                    break;
                }
            }
        }
        if self.errors.is_empty()
            && let Err(e) = self.resolve_deferred_item_macros(&mut items)
        {
            self.errors.push(e);
        }
        self.allow_defer_item_macros = prev_defer;
        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }
        Ok(Crate { attrs, items })
    }

    /// Resolve deferred item-level macro invocations to a fixed point so macros
    /// invoked earlier in a module can expand macros generated later in the
    /// same module (e.g. `ctor`'s `__ctor_parse_internal!(__ctor_features, ...)`
    /// before `__declare_features!(ctor: __ctor_features; ...)`).
    fn resolve_deferred_item_macros(&mut self, items: &mut Vec<Item>) -> Result<(), RustError> {
        loop {
            let pending = core::mem::take(&mut self.deferred_item_macros);
            if pending.is_empty() {
                return Ok(());
            }
            let mut resolved_any = false;
            let mut still_pending = Vec::new();
            for d in pending {
                let prev_origin = core::mem::replace(
                    &mut self.active_macro_origin_crate,
                    d.active_macro_origin_crate.clone(),
                );
                let expanded_opt = if let Some(def) = self.lookup_macro_path(&d.segs) {
                    let expanded = match self.expand_user_macro(&def, &d.arg_toks, d.full_span) {
                        Ok(toks) => toks,
                        Err(e) => {
                            self.active_macro_origin_crate = prev_origin;
                            return Err(e);
                        }
                    };
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    let mut sub_items = Vec::new();
                    while !sub.at_eof() {
                        match sub.parse_items_or_macro() {
                            Ok(mut more) => sub_items.append(&mut more),
                            Err(e) => {
                                self.active_macro_origin_crate = prev_origin;
                                return Err(e);
                            }
                        }
                    }
                    self.merge_sub_macros(sub);
                    Some(sub_items)
                } else {
                    match self.try_expand_func_proc_macro(&d.segs, &d.arg_toks, d.full_span) {
                        Ok(Some(expanded)) => {
                            let mut sub = self.sub_parser_for_proc_macro(expanded);
                            let mut sub_items = Vec::new();
                            while !sub.at_eof() {
                                match sub.parse_items_or_macro() {
                                    Ok(mut more) => sub_items.append(&mut more),
                                    Err(e) => {
                                        self.active_macro_origin_crate = prev_origin;
                                        return Err(e);
                                    }
                                }
                            }
                            self.merge_sub_macros(sub);
                            Some(sub_items)
                        }
                        Ok(None) => None,
                        Err(e) => {
                            self.active_macro_origin_crate = prev_origin;
                            return Err(e);
                        }
                    }
                };
                self.active_macro_origin_crate = prev_origin;
                if let Some(mut more) = expanded_opt {
                    items.append(&mut more);
                    resolved_any = true;
                } else {
                    still_pending.push(d);
                }
            }
            if !resolved_any {
                let first = still_pending.into_iter().next().unwrap();
                return Err(RustError::new(
                    Phase::Macro,
                    first.full_span,
                    format!("unknown macro `{}!`", first.segs.join("::")),
                ));
            }
            still_pending.append(&mut self.deferred_item_macros);
            self.deferred_item_macros = still_pending;
        }
    }

    /// Skip a balanced `{ ... }` block without constructing AST nodes (used
    /// for `#[cfg(...)]`-disabled item bodies).
    fn skip_balanced_braces(&mut self) -> Result<Span, RustError> {
        let start = self.expect(&TokenKind::LBrace)?;
        let mut depth: usize = 1;
        while depth > 0 && !self.at_eof() {
            match self.cur().kind {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => depth -= 1,
                _ => {}
            }
            self.bump();
        }
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        Ok(start.merge(end))
    }

    /// Parse one item, or a macro invocation expanding to zero or more items.
    pub(crate) fn parse_items_or_macro(&mut self) -> Result<Vec<Item>, RustError> {
        let item_tok_start = self.pos;
        let attrs = self.parse_outer_attrs()?;
        self.parse_items_with_attrs_from(attrs, item_tok_start)
    }

    pub(crate) fn parse_items_with_attrs(
        &mut self,
        attrs: Vec<Attr>,
    ) -> Result<Vec<Item>, RustError> {
        let item_tok_start = self.pos;
        self.parse_items_with_attrs_from(attrs, item_tok_start)
    }

    fn parse_items_with_attrs_from(
        &mut self,
        attrs: Vec<Attr>,
        item_tok_start: usize,
    ) -> Result<Vec<Item>, RustError> {
        let start = self.cur().span;
        let vis = self.parse_vis()?;

        // `macro_rules! name { ... }`
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
            && self.peek(1).kind == TokenKind::Bang
        {
            self.bump();
            self.bump();
            let (name, _) = self.expect_ident()?;
            let (delim, body_toks, body_span) = self.parse_delim_group()?;
            if delim != Delim::Brace {
                self.expect(&TokenKind::Semi)?;
            }
            let full_span = start.merge(body_span);
            let mut def = macros::parse_macro_rules_body(name, &body_toks, full_span)?;
            def.origin_crate = self.crate_name.map(String::from);
            def.local_inner_macros = attrs.iter().any(|a| {
                a.path.last().map(String::as_str) == Some("macro_export")
                    && matches!(
                        &a.args,
                        AttrArgs::List(items)
                            if items.iter().any(|m| matches!(m, AttrMeta::Word(w) if w == "local_inner_macros"))
                    )
            });
            if self.cfg.attrs_enabled(&attrs) {
                let is_exported = attrs
                    .iter()
                    .any(|a| a.path.last().map(String::as_str) == Some("macro_export"));
                self.define_macro(def.clone());
                if is_exported {
                    alloc::rc::Rc::make_mut(&mut self.exported_macros)
                        .insert(def.name.clone(), def.clone());
                }
                return Ok(alloc::vec![Item {
                    attrs,
                    vis,
                    kind: ItemKind::MacroDef(Box::new(def)),
                    span: full_span,
                }]);
            }
            return Ok(Vec::new());
        }

        // Declarative macro 2.0 (`#![feature(decl_macro)]`):
        // `pub macro name(pat) { body }` or `pub macro name { (pat) => { body }, ... }`.
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "macro")
            && matches!(self.peek(1).kind, TokenKind::Ident(_))
            && matches!(
                self.peek(2).kind,
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace
            )
        {
            self.bump(); // `macro`
            let (name, _) = self.expect_ident()?;
            let (first_delim, first_toks, first_span) = self.parse_delim_group()?;
            let (full_span, mut def) = if first_delim != Delim::Brace || self.at(&TokenKind::LBrace)
            {
                let (_, body_toks, body_span) = self.parse_delim_group()?;
                let full_span = start.merge(body_span);
                let def =
                    macros::parse_decl_macro_single_arm(name, &first_toks, &body_toks, full_span)?;
                (full_span, def)
            } else {
                let full_span = start.merge(first_span);
                let def = macros::parse_macro_rules_body(name, &first_toks, full_span)?;
                (full_span, def)
            };
            def.origin_crate = self.crate_name.map(String::from);
            let is_non_opaque = attrs.iter().any(|a| {
                a.path.last().map(String::as_str) == Some("rustc_macro_transparency")
                    && matches!(&a.args, AttrArgs::EqStr(s) if s == "semiopaque" || s == "transparent")
            });
            if !is_non_opaque {
                def.def_imports = alloc::rc::Rc::clone(&self.cur_use_imports);
            }
            if self.cfg.attrs_enabled(&attrs) {
                self.define_macro(def.clone());
                if vis != Vis::Private {
                    self.insert_exported_macro(def.name.clone(), def.clone());
                }
                return Ok(alloc::vec![Item {
                    attrs,
                    vis,
                    kind: ItemKind::MacroDef(Box::new(def)),
                    span: full_span,
                }]);
            }
            return Ok(Vec::new());
        }

        // Top-level macro invocation: `ident!(...)` or path-qualified `a::b::mac!{...}`.
        if self.is_path_start() {
            let save = self.pos;
            if let Ok((segs, mspan)) = self.parse_simple_path()
                && self.at(&TokenKind::Bang)
            {
                self.bump(); // `!`
                let (delim, arg_toks, grp_span) = self.parse_delim_group()?;
                if delim != Delim::Brace {
                    let _ = self.eat(&TokenKind::Semi);
                }
                let full_span = mspan.merge(grp_span);
                if self.skip_macros || !self.cfg.attrs_enabled(&attrs) {
                    return Ok(Vec::new());
                }
                let mname = segs.last().map(String::as_str).unwrap_or("");
                if Self::is_builtin_macro_path(&segs) && mname == "compile_error" {
                    let _ = self.eval_builtin_macro_expr(mname, arg_toks, full_span)?;
                    return Ok(Vec::new());
                }
                if Self::is_builtin_macro_path(&segs) && mname == "cfg_select" {
                    let selected = self.eval_cfg_select_tokens(arg_toks, full_span)?;
                    let mut sub = self.sub_parser(selected, self.macro_depth + 1);
                    let mut items = Vec::new();
                    while !sub.at_eof() {
                        items.extend(sub.parse_items_or_macro()?);
                    }
                    self.merge_sub_macros(sub);
                    return Ok(items);
                }
                if mname == "thread_local"
                    && (Self::is_builtin_macro_path(&segs)
                        || self.lookup_macro_path(&segs).is_none())
                {
                    return self.expand_thread_local_macro(arg_toks, full_span);
                }
                if Self::is_builtin_macro_path(&segs) && mname == "global_asm" {
                    let asm_expr = self.parse_asm_macro(arg_toks, full_span)?;
                    if let ExprKind::InlineAsm(ia) = asm_expr.kind {
                        let InlineAsmExpr {
                            templates,
                            operands,
                            options,
                            ..
                        } = *ia;
                        return Ok(alloc::vec![Item {
                            attrs,
                            vis,
                            kind: ItemKind::GlobalAsm(Box::new(GlobalAsmDecl {
                                templates,
                                operands,
                                options,
                            })),
                            span: full_span,
                        }]);
                    }
                    return Ok(Vec::new());
                }
                if Self::is_builtin_macro_path(&segs) && mname == "include" {
                    let mut path_sub = self.sub_parser(arg_toks, self.macro_depth + 1);
                    let path_expr = path_sub.parse_expr()?;
                    let path_str = match path_expr.kind {
                        ExprKind::StrLit(s) => s,
                        _ => {
                            return Err(RustError::new(
                                Phase::Macro,
                                full_span,
                                "include! argument must evaluate to a string literal",
                            ));
                        }
                    };
                    let Some((inc_display, inc_src)) =
                        self.file_loader.and_then(|loader| loader(&path_str))
                    else {
                        return Err(RustError::new(
                            Phase::Macro,
                            full_span,
                            format!("cannot include file `{path_str}`"),
                        ));
                    };
                    return self.parse_included_items(&inc_display, &inc_src, true);
                }
                if let Some(def) = self.lookup_macro_path_ex(&segs, false) {
                    let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    let mut items = Vec::new();
                    while !sub.at_eof() {
                        items.extend(sub.parse_items_or_macro()?);
                    }
                    // Propagate any macros defined or exported by the expansion into the current scope.
                    self.merge_sub_macros(sub);
                    return Ok(items);
                }
                if mname == "bitflags" {
                    return self.expand_bitflags_macro(arg_toks, full_span);
                }
                if let Some(expanded) =
                    self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                {
                    let mut sub = self.sub_parser_for_proc_macro(expanded);
                    let mut items = Vec::new();
                    while !sub.at_eof() {
                        items.extend(sub.parse_items_or_macro()?);
                    }
                    self.merge_sub_macros(sub);
                    return Ok(items);
                }
                if let Some(def) = self.lookup_macro_path_ex(&segs, true) {
                    let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    let mut items = Vec::new();
                    while !sub.at_eof() {
                        items.extend(sub.parse_items_or_macro()?);
                    }
                    self.merge_sub_macros(sub);
                    return Ok(items);
                }
                if self.allow_defer_item_macros {
                    self.deferred_item_macros.push(DeferredItemMacro {
                        segs,
                        arg_toks,
                        full_span,
                        active_macro_origin_crate: self.active_macro_origin_crate.clone(),
                    });
                    return Ok(Vec::new());
                }
                return Err(RustError::new(
                    Phase::Macro,
                    full_span,
                    format!("unknown macro `{}!`", segs.join("::")),
                ));
            }
            self.pos = save;
        }

        let enabled = !self.skip_macros && self.cfg.attrs_enabled(&attrs);
        let prev_skip = self.skip_macros;
        let prev_defer = self.allow_defer_item_macros;
        if !enabled {
            self.skip_macros = true;
        }
        self.allow_defer_item_macros = false;
        let item_res = self.parse_item_after_vis(attrs, vis, start);
        self.skip_macros = prev_skip;
        self.allow_defer_item_macros = prev_defer;
        let item = item_res?;
        if !enabled {
            return Ok(Vec::new());
        }
        if let ItemKind::Use(tree) = &item.kind {
            self.import_use_macros(tree, !matches!(item.vis, Vis::Private));
        } else if let ItemKind::ExternCrate(__ec) = &item.kind
            && let ExternCrateDecl { name, alias } = __ec.as_ref()
        {
            if let Some(al) = alias
                && al != "_"
            {
                alloc::rc::Rc::make_mut(&mut self.crate_aliases).insert(al.clone(), name.clone());
                self.replay_pending_use_macros();
            }
            self.import_extern_crate_macros(&item.attrs, name);
        }
        if !self.disable_builtin_bitfield
            && let Some(expanded) = self.try_expand_bitfield_struct(&item)?
        {
            return Ok(expanded);
        }
        let item_tok_end = self.pos;
        let local_item_name: Option<&str> = match &item.kind {
            ItemKind::Struct(d) => Some(&d.name),
            ItemKind::Enum(d) => Some(&d.name),
            ItemKind::Union(d) => Some(&d.name),
            ItemKind::TypeAlias(__ta) => {
                let TypeAliasDecl { name, .. } = __ta.as_ref();
                Some(name.as_str())
            }
            ItemKind::Trait(d) => Some(&d.name),
            ItemKind::Fn(d) => Some(&d.name),
            ItemKind::Const(d) => Some(&d.name),
            ItemKind::Static(d) => Some(&d.name),
            _ => None,
        };
        if let Some(iname) = local_item_name {
            let mut full = Vec::with_capacity(2 + self.mod_prefix.len());
            full.push(String::from("self"));
            full.extend(self.mod_prefix.iter().cloned());
            full.push(String::from(iname));
            alloc::rc::Rc::make_mut(&mut self.cur_use_imports).insert(String::from(iname), full);
        }
        if matches!(
            item.kind,
            ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Union(_)
        ) && item_tok_start < item_tok_end
        {
            let mut extra_items = Vec::new();
            let mut derive_defs: Vec<macros::MacroDef> = Vec::new();
            for attr in &item.attrs {
                if attr.path.last().map(String::as_str) == Some("derive")
                    && let AttrArgs::List(metas) = &attr.args
                {
                    for m in metas {
                        if let AttrMeta::Word(w) = m {
                            let segs: Vec<String> = w
                                .trim_start_matches("::")
                                .split("::")
                                .map(String::from)
                                .collect();
                            if let Some(def) = self.lookup_macro_path(&segs)
                                && def.is_macro_derive
                            {
                                derive_defs.push(def);
                            }
                        }
                    }
                }
            }
            if !derive_defs.is_empty() {
                let raw_toks = self.tokens[item_tok_start..item_tok_end].to_vec();
                for def in derive_defs {
                    if let Ok(expanded) = self.expand_user_macro(&def, &raw_toks, item.span) {
                        let mut sub = self.sub_parser_for_macro(expanded, &def);
                        while !sub.at_eof() {
                            match sub.parse_items_or_macro() {
                                Ok(mut parsed) => extra_items.append(&mut parsed),
                                Err(_) => break,
                            }
                        }
                        self.merge_sub_macros(sub);
                    }
                }
            }
            if !extra_items.is_empty() {
                let mut out = alloc::vec![item];
                out.extend(extra_items);
                return Ok(out);
            }
        }
        Ok(alloc::vec![item])
    }

    pub(crate) fn parse_item(&mut self) -> Result<Item, RustError> {
        let attrs = self.parse_outer_attrs()?;
        let start = self.cur().span;
        let vis = self.parse_vis()?;
        self.parse_item_after_vis(attrs, vis, start)
    }

    fn parse_item_after_vis(
        &mut self,
        attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Item, RustError> {
        // Specialization (`#![feature(min_specialization)]`): contextual `default` prefix
        // on `impl`, `fn`, `const`, or `type` items.
        let is_default_item = matches!(&self.cur().kind, TokenKind::Ident(s) if s == "default")
            && (matches!(
                self.peek(1).kind,
                TokenKind::Kw(Kw::Impl | Kw::Unsafe | Kw::Fn | Kw::Const | Kw::Type | Kw::Extern)
            ) || matches!(&self.peek(1).kind, TokenKind::Ident(s2) if s2 == "async"));
        if is_default_item {
            self.bump();
        }
        if self.at_kw(Kw::Struct) {
            let decl = self.parse_struct_decl()?;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Struct(Box::new(decl)),
                span,
            });
        }
        if self.at_kw(Kw::Enum) {
            let decl = self.parse_enum_decl()?;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Enum(Box::new(decl)),
                span,
            });
        }
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "union")
            && matches!(self.peek(1).kind, TokenKind::Ident(_))
        {
            let decl = self.parse_union_decl()?;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Union(Box::new(decl)),
                span,
            });
        }
        if self.at_kw(Kw::Type) {
            self.bump();
            let (name, _) = self.expect_ident()?;
            let mut generics = self.parse_generic_params()?;
            self.parse_where_clause(&mut generics)?;
            self.expect(&TokenKind::Eq)?;
            let ty = self.parse_type()?;
            self.parse_where_clause(&mut generics)?;
            let end = self.expect(&TokenKind::Semi)?;
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::TypeAlias(Box::new(TypeAliasDecl { name, generics, ty })),
                span: start.merge(end),
            });
        }
        if self.at_kw(Kw::Static) {
            let decl = self.parse_static_decl(false)?;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Static(Box::new(decl)),
                span,
            });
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
            let decl = self.parse_const_decl()?;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Const(Box::new(decl)),
                span,
            });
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
            let mut decl = self.parse_trait_decl()?;
            decl.is_auto = is_auto;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Trait(Box::new(decl)),
                span,
            });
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
            let mut decl = self.parse_impl_block(c1 || c2)?;
            if is_default_item {
                decl.is_default = true;
            }
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Impl(Box::new(decl)),
                span,
            });
        }
        if self.at_kw(Kw::Extern) && self.peek(1).kind == TokenKind::Kw(Kw::Crate) {
            self.bump(); // extern
            self.bump(); // crate
            let name = if self.eat_kw(Kw::SelfLower) {
                String::from("self")
            } else {
                self.expect_ident()?.0
            };
            let alias = if self.eat_kw(Kw::As) {
                let (a, _) = self.expect_ident()?;
                Some(a)
            } else {
                None
            };
            let end = self.expect(&TokenKind::Semi)?;
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::ExternCrate(Box::new(ExternCrateDecl { name, alias })),
                span: start.merge(end),
            });
        }
        if self.at_kw(Kw::Mod) {
            return self.parse_mod_item(attrs, vis, start);
        }
        if self.at_kw(Kw::Use) {
            self.bump();
            let tree = self.parse_use_tree()?;
            let end = self.expect(&TokenKind::Semi)?;
            if self.cfg.attrs_enabled(&attrs) {
                self.record_use_imports(&tree);
            }
            if vis != Vis::Private && self.cfg.attrs_enabled(&attrs) {
                self.register_pub_use_macros(&tree);
            }
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Use(Box::new(tree)),
                span: start.merge(end),
            });
        }
        // `extern ["C"] { ... }` block (including Edition 2024 `unsafe extern "C" { ... }`).
        if self.is_extern_block_start() {
            let block = self.parse_extern_block()?;
            let span = start.merge(block.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::ExternBlock(Box::new(block)),
                span,
            });
        }
        // Function declaration: `[const] [unsafe] [extern ["C"]] fn ...`
        if self.is_fn_start() {
            let decl = self.parse_fn_decl(false)?;
            let span = start.merge(decl.span);
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Fn(Box::new(decl)),
                span,
            });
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

    pub(super) fn parse_fn_decl(&mut self, is_extern_item: bool) -> Result<FnDecl, RustError> {
        self.parse_fn_decl_ex(is_extern_item, false)
    }

    fn parse_fn_decl_ex(
        &mut self,
        is_extern_item: bool,
        allow_anon_param: bool,
    ) -> Result<FnDecl, RustError> {
        let start = self.cur().span;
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
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        self.expect(&TokenKind::LParen)?;

        let mut params = Vec::new();
        let mut is_variadic = false;
        let mut impl_param_idx = 0usize;
        while !self.at(&TokenKind::RParen) && !self.at_eof() {
            let pattrs = self.parse_outer_attrs()?;
            let param_enabled = self.cfg.attrs_enabled(&pattrs);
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
                    {
                        params.push(FnParam::SelfParam {
                            is_ref: true,
                            is_mut: *mutable,
                            span: pspan.merge(end),
                        });
                    } else {
                        let ty = desugar_arg_impl_trait(raw_ty, &mut generics, &mut impl_param_idx);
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
                let save_pos = self.pos;
                let mut anon_ty: Option<TypeExpr> = None;
                let mut parsed_pat: Option<Pat> = None;
                match self.parse_pat() {
                    Ok(p) => {
                        if self.eat(&TokenKind::Colon) {
                            parsed_pat = Some(p);
                        } else if allow_anon_param {
                            self.pos = save_pos;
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
                            self.pos = save_pos;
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
                        let ty = desugar_arg_impl_trait(raw_ty, &mut generics, &mut impl_param_idx);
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
                        let ty = desugar_arg_impl_trait(raw_ty, &mut generics, &mut impl_param_idx);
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
        let (where_assoc_bounds, where_trait_bounds) = self.parse_where_clause(&mut generics)?;
        let (body, end) = if is_extern_item || self.at(&TokenKind::Semi) {
            let end = self.expect(&TokenKind::Semi)?;
            (None, end)
        } else if self.skip_macros && self.at(&TokenKind::LBrace) {
            let span = self.skip_balanced_braces()?;
            (
                Some(Block {
                    stmts: Vec::new(),
                    tail: None,
                    span,
                }),
                span,
            )
        } else {
            let blk = self.parse_block()?;
            let end = blk.span;
            (Some(blk), end)
        };
        let (body, ret) = if is_async {
            let out_te = ret.clone().unwrap_or(TypeExpr {
                kind: TypeExprKind::Tuple(Vec::new()),
                span: start.merge(end),
            });
            let fut_ret = Some(TypeExpr {
                kind: TypeExprKind::ImplTrait(Box::new(ImplTraitTypeExpr {
                    bounds: alloc::vec![alloc::vec![
                        String::new(),
                        String::from("core"),
                        String::from("future"),
                        String::from("Future"),
                    ]],
                    bound_args: Vec::new(),
                    assoc_bounds: alloc::vec![(
                        alloc::vec![
                            String::new(),
                            String::from("core"),
                            String::from("future"),
                            String::from("Future"),
                        ],
                        String::from("Output"),
                        out_te.clone(),
                    )],
                })),
                span: start.merge(end),
            });
            let wrapped_body = body.map(|blk| {
                let bsp = blk.span;
                let async_expr = Expr {
                    kind: ExprKind::Async(Box::new(AsyncExpr {
                        is_move: true,
                        ret: Some(Box::new(out_te.clone())),
                        body: blk,
                        capture_all_locals: true,
                    })),
                    span: bsp,
                };
                Block {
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
            generics,
            where_assoc_bounds,
            where_trait_bounds,
            is_unsafe,
            is_const,
            abi,
            params,
            is_variadic,
            ret,
            body: body.map(alloc::rc::Rc::new),
            span: start.merge(end),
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

    fn parse_struct_decl(&mut self) -> Result<StructDecl, RustError> {
        let start = self.expect_kw(Kw::Struct)?;
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        let (kind, end) = if self.at(&TokenKind::LParen) {
            let (fields, _) = self.parse_tuple_fields()?;
            self.parse_where_clause(&mut generics)?;
            let end = self.expect(&TokenKind::Semi)?;
            (StructKind::Tuple(fields), end)
        } else {
            self.parse_where_clause(&mut generics)?;
            if self.at(&TokenKind::LBrace) {
                let (fields, end) = self.parse_named_fields()?;
                (StructKind::Named(fields), end)
            } else {
                let end = self.expect(&TokenKind::Semi)?;
                (StructKind::Unit, end)
            }
        };
        Ok(StructDecl {
            name,
            generics,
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
            if self.cfg.attrs_enabled(&attrs) {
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
            if self.cfg.attrs_enabled(&attrs) {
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

    fn parse_enum_decl(&mut self) -> Result<EnumDecl, RustError> {
        let start = self.expect_kw(Kw::Enum)?;
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        self.parse_where_clause(&mut generics)?;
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
            if self.cfg.attrs_enabled(&attrs) {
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
            variants,
            span: start.merge(end),
        })
    }

    fn parse_union_decl(&mut self) -> Result<UnionDecl, RustError> {
        let start = self.bump().span; // contextual keyword `union`
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        self.parse_where_clause(&mut generics)?;
        let (fields, end) = self.parse_named_fields()?;
        Ok(UnionDecl {
            name,
            generics,
            fields,
            span: start.merge(end),
        })
    }

    fn parse_const_decl(&mut self) -> Result<ConstDecl, RustError> {
        let start = self.expect_kw(Kw::Const)?;
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::Colon)?;
        let ty = self.parse_type()?;
        self.expect(&TokenKind::Eq)?;
        let init = self.parse_expr()?;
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
    ) -> Result<StaticDecl, RustError> {
        let start = self.expect_kw(Kw::Static)?;
        let is_mut = self.eat_kw(Kw::Mut);
        let (name, _) = self.expect_ident()?;
        self.expect(&TokenKind::Colon)?;
        let ty = self.parse_type()?;
        let init = if is_extern_item || self.at(&TokenKind::Semi) {
            None
        } else {
            self.expect(&TokenKind::Eq)?;
            Some(self.parse_expr()?)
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
        if self.skip_macros && self.at(&TokenKind::LBrace) {
            let end = self.skip_balanced_braces()?;
            return Ok(ExternBlock {
                abi,
                items: Vec::new(),
                span: start.merge(end),
            });
        }
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut items = Vec::new();
        self.parse_extern_items_into(&mut items, true)?;
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(ExternBlock {
            abi,
            items,
            span: start.merge(end),
        })
    }

    fn parse_extern_items_into(
        &mut self,
        items: &mut Vec<Item>,
        stop_at_rbrace: bool,
    ) -> Result<(), RustError> {
        while !(stop_at_rbrace && self.at(&TokenKind::RBrace)) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let enabled = !self.skip_macros && self.cfg.attrs_enabled(&attrs);
            // Allow macro invocations inside `extern "..." { ... }` blocks (e.g. `ring`'s `prefixed_item!`).
            if self.is_path_start()
                && !self.at_kw(Kw::Pub)
                && !self.at_kw(Kw::Static)
                && !self.at_kw(Kw::Fn)
                && !self.at_kw(Kw::Unsafe)
                && !self.at_kw(Kw::Extern)
                && !matches!(&self.cur().kind, TokenKind::Ident(s) if s == "safe")
            {
                let save = self.pos;
                if let Ok((segs, pspan)) = self.parse_simple_path()
                    && self.eat(&TokenKind::Bang)
                    && let Ok((delim, arg_toks, grp_span)) = self.parse_delim_group()
                {
                    if delim != Delim::Brace {
                        let _ = self.eat(&TokenKind::Semi);
                    }
                    let full_span = pspan.merge(grp_span);
                    if !enabled {
                        continue;
                    }
                    let mname = segs.last().map(String::as_str).unwrap_or("");
                    if Self::is_builtin_macro_path(&segs) && mname == "cfg_select" {
                        let selected = self.eval_cfg_select_tokens(arg_toks, full_span)?;
                        if !selected.is_empty() {
                            let mut sub = self.sub_parser(selected, self.macro_depth + 1);
                            sub.parse_extern_items_into(items, false)?;
                        }
                        continue;
                    }
                    if let Some(def) = self.lookup_macro_path(&segs) {
                        let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                        if !expanded.is_empty() {
                            let mut sub = self.sub_parser_for_macro(expanded, &def);
                            sub.parse_extern_items_into(items, false)?;
                        }
                        continue;
                    }
                    if let Some(expanded) =
                        self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                    {
                        if !expanded.is_empty() {
                            let mut sub = self.sub_parser_for_proc_macro(expanded);
                            sub.parse_extern_items_into(items, false)?;
                        }
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Macro,
                        full_span,
                        format!("unknown macro `{}!`", segs.join("::")),
                    ));
                }
                self.pos = save;
            }
            let istart = self.cur().span;
            let vis = self.parse_vis()?;
            // Edition 2024 `safe` / `unsafe` item qualifier inside `unsafe extern { ... }`.
            if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "safe")
                || self.at_kw(Kw::Unsafe)
            {
                self.bump();
            }
            if self.at_kw(Kw::Static) {
                let sdecl = self.parse_static_decl(true)?;
                let span = istart.merge(sdecl.span);
                if enabled {
                    items.push(Item {
                        attrs,
                        vis,
                        kind: ItemKind::Static(Box::new(sdecl)),
                        span,
                    });
                }
            } else if self.at_kw(Kw::Type) {
                self.bump();
                let (name, _) = self.expect_ident()?;
                let end = self.expect(&TokenKind::Semi)?;
                if enabled {
                    items.push(Item {
                        attrs,
                        vis,
                        kind: ItemKind::Struct(Box::new(StructDecl {
                            name,
                            generics: Vec::new(),
                            kind: StructKind::Unit,
                            span: istart.merge(end),
                        })),
                        span: istart.merge(end),
                    });
                }
            } else {
                let fdecl = self.parse_fn_decl(true)?;
                let span = istart.merge(fdecl.span);
                if enabled {
                    items.push(Item {
                        attrs,
                        vis,
                        kind: ItemKind::Fn(Box::new(fdecl)),
                        span,
                    });
                }
            }
        }
        Ok(())
    }

    fn parse_trait_decl(&mut self) -> Result<TraitDecl, RustError> {
        let start = self.expect_kw(Kw::Trait)?;
        let (name, _) = self.expect_ident()?;
        let mut generics = self.parse_generic_params()?;
        if self.eat(&TokenKind::Eq) {
            let (supertrait_fn_bound, supertraits, supertrait_bound_args, assoc_bounds) =
                self.parse_bounds()?;
            let supertrait_assocs = assoc_bounds
                .into_iter()
                .map(|(_, aname, ate)| (aname, ate))
                .collect();
            self.parse_where_clause(&mut generics)?;
            let end = self.expect(&TokenKind::Semi)?;
            return Ok(TraitDecl {
                name,
                generics,
                supertraits,
                supertrait_bound_args,
                supertrait_assocs,
                supertrait_fn_bound,
                items: Vec::new(),
                is_alias: true,
                is_auto: false,
                span: start.merge(end),
            });
        }
        let (supertrait_fn_bound, supertraits, supertrait_bound_args, supertrait_assocs) =
            if self.eat(&TokenKind::Colon) {
                let (fn_bound, bounds, bound_args, assoc_bounds) = self.parse_bounds()?;
                let assocs = assoc_bounds
                    .into_iter()
                    .map(|(_, aname, ate)| (aname, ate))
                    .collect();
                (fn_bound, bounds, bound_args, assocs)
            } else {
                (None, Vec::new(), Vec::new(), Vec::new())
            };
        self.parse_where_clause(&mut generics)?;
        if self.skip_macros && self.at(&TokenKind::LBrace) {
            let end = self.skip_balanced_braces()?;
            return Ok(TraitDecl {
                name,
                generics,
                supertraits,
                supertrait_bound_args,
                supertrait_assocs,
                supertrait_fn_bound,
                items: Vec::new(),
                is_alias: false,
                is_auto: false,
                span: start.merge(end),
            });
        }
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut items = Vec::new();
        self.parse_trait_items_into(&mut items, true)?;
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(TraitDecl {
            name,
            generics,
            supertraits,
            supertrait_bound_args,
            supertrait_assocs,
            supertrait_fn_bound,
            items,
            is_alias: false,
            is_auto: false,
            span: start.merge(end),
        })
    }

    fn parse_trait_items_into(
        &mut self,
        items: &mut Vec<TraitItem>,
        stop_at_rbrace: bool,
    ) -> Result<(), RustError> {
        while !(stop_at_rbrace && self.at(&TokenKind::RBrace)) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let enabled = self.cfg.attrs_enabled(&attrs);
            // Allow macro invocations inside trait bodies (e.g. `private_decl! {}`, `cfg_select! { ... }`).
            if self.is_path_start()
                && !self.at_kw(Kw::Pub)
                && !self.at_kw(Kw::Type)
                && !self.at_kw(Kw::Const)
                && !self.at_kw(Kw::Fn)
                && !self.at_kw(Kw::Unsafe)
                && !self.at_kw(Kw::Extern)
            {
                let save = self.pos;
                if let Ok((segs, pspan)) = self.parse_simple_path()
                    && self.eat(&TokenKind::Bang)
                    && let Ok((delim, arg_toks, grp_span)) = self.parse_delim_group()
                {
                    if delim != Delim::Brace {
                        let _ = self.eat(&TokenKind::Semi);
                    }
                    let full_span = pspan.merge(grp_span);
                    if !enabled || self.skip_macros {
                        continue;
                    }
                    let mname = segs.last().map(String::as_str).unwrap_or("");
                    if Self::is_builtin_macro_path(&segs) && mname == "cfg_select" {
                        let selected = self.eval_cfg_select_tokens(arg_toks, full_span)?;
                        if !selected.is_empty() {
                            let mut sub = self.sub_parser(selected, self.macro_depth + 1);
                            sub.parse_trait_items_into(items, false)?;
                        }
                        continue;
                    }
                    if let Some(def) = self.lookup_macro_path(&segs) {
                        let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                        if !expanded.is_empty() {
                            let mut sub = self.sub_parser_for_macro(expanded, &def);
                            sub.parse_trait_items_into(items, false)?;
                        }
                        continue;
                    }
                    if let Some(expanded) =
                        self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                    {
                        if !expanded.is_empty() {
                            let mut sub = self.sub_parser_for_proc_macro(expanded);
                            sub.parse_trait_items_into(items, false)?;
                        }
                        continue;
                    }
                    return Err(RustError::new(
                        Phase::Macro,
                        full_span,
                        format!("unknown macro `{}!`", segs.join("::")),
                    ));
                }
                self.pos = save;
            }
            let _vis = self.parse_vis()?;
            if self.at_kw(Kw::Type) {
                let tstart = self.bump().span;
                let (tname, _) = self.expect_ident()?;
                let generics = self.parse_generic_params()?;
                let trait_bound_args = if self.eat(&TokenKind::Colon) {
                    let (_, traits, mut targs, _) = self.parse_bounds()?;
                    for tpath in traits {
                        if !targs.iter().any(|(p, _)| p == &tpath) {
                            targs.push((tpath, Vec::new()));
                        }
                    }
                    targs
                } else {
                    Vec::new()
                };
                let default = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let mut empty_gen = Vec::new();
                self.parse_where_clause(&mut empty_gen)?;
                let tend = self.expect(&TokenKind::Semi)?;
                if enabled {
                    items.push(TraitItem::Type {
                        name: tname,
                        generics,
                        trait_bound_args,
                        default,
                        span: tstart.merge(tend),
                    });
                }
            } else if self.at_kw(Kw::Const)
                && self.peek(1).kind != TokenKind::Kw(Kw::Fn)
                && !(self.peek(1).kind == TokenKind::Kw(Kw::Unsafe)
                    && self.peek(2).kind == TokenKind::Kw(Kw::Fn))
            {
                let cstart = self.bump().span;
                let (cname, _) = self.expect_ident()?;
                self.expect(&TokenKind::Colon)?;
                let cty = self.parse_type()?;
                let default = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                let cend = self.expect(&TokenKind::Semi)?;
                if enabled {
                    items.push(TraitItem::Const {
                        name: cname,
                        ty: cty,
                        default,
                        span: cstart.merge(cend),
                    });
                }
            } else {
                let fdecl = self.parse_fn_decl_ex(false, true)?;
                if enabled {
                    items.push(TraitItem::Fn(fdecl));
                }
            }
        }
        Ok(())
    }

    fn parse_impl_block(&mut self, mut is_const_impl: bool) -> Result<ImplBlock, RustError> {
        let start = self.expect_kw(Kw::Impl)?;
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
        let (where_assoc_bounds, where_trait_bounds) = self.parse_where_clause(&mut generics)?;
        if self.skip_macros && self.at(&TokenKind::LBrace) {
            let end = self.skip_balanced_braces()?;
            return Ok(ImplBlock {
                is_negative,
                is_default: false,
                generics,
                where_assoc_bounds,
                where_trait_bounds,
                trait_path,
                target,
                items: Vec::new(),
                span: start.merge(end),
            });
        }
        self.expect(&TokenKind::LBrace)?;
        let _ = self.parse_inner_attrs()?;
        let mut items = Vec::new();
        let mut has_default_item = false;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            // Detect `default fn` / `default const` / `default type` (including inside macros
            // like `hashbrown`'s `default_fn!`) so specialization prioritizes non-default impls.
            let look_start = self.pos;
            let mut parsed = self.parse_items_or_macro()?;
            if is_const_impl {
                for item in &mut parsed {
                    if let ItemKind::Fn(f) = &mut item.kind {
                        f.is_const = true;
                    }
                }
            }
            if self.tokens[look_start..self.pos].iter().any(
                |t| matches!(&t.kind, TokenKind::Ident(s) if s == "default" || s == "default_fn"),
            ) {
                has_default_item = true;
            }
            items.extend(parsed);
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(ImplBlock {
            is_negative,
            is_default: has_default_item,
            generics,
            where_assoc_bounds,
            where_trait_bounds,
            trait_path,
            target,
            items,
            span: start.merge(end),
        })
    }

    /// Expand `thread_local! { #[attrs] vis static NAME: Ty = init; ... }` into
    /// lazy-initialized `::core::thread::LocalKey<Ty>` statics.
    pub(crate) fn expand_thread_local_macro(
        &mut self,
        arg_toks: Vec<crate::rust::token::Token>,
        span: Span,
    ) -> Result<Vec<Item>, RustError> {
        let mut sub = self.sub_parser(arg_toks, self.macro_depth + 1);
        let mut out = Vec::new();
        while !sub.at_eof() {
            let attrs = sub.parse_outer_attrs()?;
            let vis = sub.parse_vis()?;
            sub.expect_kw(Kw::Static)?;
            let (name, nspan) = sub.expect_ident()?;
            sub.expect(&TokenKind::Colon)?;
            let ty = sub.parse_type()?;
            sub.expect(&TokenKind::Eq)?;
            let init = if sub.at_kw(Kw::Const) && sub.peek(1).kind == TokenKind::LBrace {
                sub.bump();
                let blk = sub.parse_block()?;
                let bsp = blk.span;
                Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(blk),
                    },
                    span: bsp,
                }
            } else {
                sub.parse_expr()?
            };
            let _ = sub.eat(&TokenKind::Semi);
            if !sub.cfg.attrs_enabled(&attrs) {
                continue;
            }
            let sp = nspan.merge(init.span);
            let helper_name = format!("__tls_get_{}_{}", name, sp.start);
            let ptr_const_ty = TypeExpr {
                kind: TypeExprKind::Ptr {
                    mutable: false,
                    inner: Box::new(ty.clone()),
                },
                span: sp,
            };
            let cell_ty = TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![
                        String::new(),
                        String::from("core"),
                        String::from("thread"),
                        String::from("__TlsCell"),
                    ],
                    args: ThinVec::new(),
                },
                span: sp,
            };
            let cell_static = Item {
                attrs: Vec::new(),
                vis: Vis::Private,
                kind: ItemKind::Static(Box::new(StaticDecl {
                    name: String::from("__CELL"),
                    is_mut: false,
                    ty: cell_ty,
                    init: Some(Expr {
                        kind: ExprKind::Call {
                            callee: Box::new(Expr {
                                kind: ExprKind::Path {
                                    segs: alloc::vec![
                                        String::new(),
                                        String::from("core"),
                                        String::from("thread"),
                                        String::from("__TlsCell"),
                                        String::from("new"),
                                    ],
                                    args: PathArgs::EMPTY,
                                },
                                span: sp,
                            }),
                            args: Vec::new(),
                        },
                        span: sp,
                    }),
                    span: sp,
                })),
                span: sp,
            };
            let init_fn = Item {
                attrs: Vec::new(),
                vis: Vis::Private,
                kind: ItemKind::Fn(Box::new(FnDecl {
                    name: String::from("__init"),
                    generics: Vec::new(),
                    where_assoc_bounds: Vec::new(),
                    where_trait_bounds: Vec::new(),
                    params: Vec::new(),
                    ret: Some(ty.clone()),
                    is_const: false,
                    is_unsafe: false,
                    is_variadic: false,
                    abi: None,
                    body: Some(alloc::rc::Rc::new(Block {
                        stmts: Vec::new(),
                        tail: Some(Box::new(init)),
                        span: sp,
                    })),
                    span: sp,
                })),
                span: sp,
            };
            let get_or_init_call = Expr {
                kind: ExprKind::Call {
                    callee: Box::new(Expr {
                        kind: ExprKind::Path {
                            segs: alloc::vec![
                                String::new(),
                                String::from("core"),
                                String::from("thread"),
                                String::from("__tls_get_or_init"),
                            ],
                            args: PathArgs::new(
                                Vec::new(),
                                alloc::vec![GenericArg::Type(ty.clone())],
                            ),
                        },
                        span: sp,
                    }),
                    args: alloc::vec![
                        Expr {
                            kind: ExprKind::Unary {
                                op: crate::rust::ast::UnaryOp::AddrOf,
                                expr: Box::new(Expr {
                                    kind: ExprKind::Path {
                                        segs: alloc::vec![String::from("__CELL")],
                                        args: PathArgs::EMPTY
                                    },
                                    span: sp,
                                }),
                            },
                            span: sp,
                        },
                        Expr {
                            kind: ExprKind::Path {
                                segs: alloc::vec![String::from("__init")],
                                args: PathArgs::EMPTY
                            },
                            span: sp,
                        },
                    ],
                },
                span: sp,
            };
            let helper_fn = Item {
                attrs: Vec::new(),
                vis: Vis::Private,
                kind: ItemKind::Fn(Box::new(FnDecl {
                    name: helper_name.clone(),
                    generics: Vec::new(),
                    where_assoc_bounds: Vec::new(),
                    where_trait_bounds: Vec::new(),
                    params: Vec::new(),
                    ret: Some(ptr_const_ty),
                    is_const: false,
                    is_unsafe: false,
                    is_variadic: false,
                    abi: None,
                    body: Some(alloc::rc::Rc::new(Block {
                        stmts: alloc::vec![
                            Stmt {
                                kind: StmtKind::Item(Box::new(cell_static)),
                                span: sp,
                            },
                            Stmt {
                                kind: StmtKind::Item(Box::new(init_fn)),
                                span: sp,
                            },
                        ],
                        tail: Some(Box::new(get_or_init_call)),
                        span: sp,
                    })),
                    span: sp,
                })),
                span: sp,
            };
            let local_key_ty = TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![
                        String::new(),
                        String::from("core"),
                        String::from("thread"),
                        String::from("LocalKey"),
                    ],
                    args: alloc::vec![GenericArg::Type(ty)].into(),
                },
                span: sp,
            };
            let key_init = Expr {
                kind: ExprKind::StructLit(Box::new(StructLitExpr {
                    path: alloc::vec![
                        String::new(),
                        String::from("core"),
                        String::from("thread"),
                        String::from("LocalKey"),
                    ],
                    ty_args: Vec::new(),
                    fields: alloc::vec![(
                        String::from("__get"),
                        Expr {
                            kind: ExprKind::Path {
                                segs: alloc::vec![helper_name],
                                args: PathArgs::EMPTY
                            },
                            span: sp,
                        },
                    )],
                    base: None,
                })),
                span: sp,
            };
            out.push(helper_fn);
            out.push(Item {
                attrs,
                vis,
                kind: ItemKind::Static(Box::new(StaticDecl {
                    name,
                    is_mut: false,
                    ty: local_key_ty,
                    init: Some(key_init),
                    span: sp,
                })),
                span: span.merge(sp),
            });
        }
        Ok(out)
    }

    /// Expand a `bitflags! { #[derive(...)] pub struct Name: Repr { const A = ...; ... } }` block.
    fn expand_bitflags_macro(
        &mut self,
        arg_toks: Vec<crate::rust::token::Token>,
        span: Span,
    ) -> Result<Vec<Item>, RustError> {
        let mut sub = self.sub_parser(arg_toks, self.macro_depth + 1);
        let mut out = Vec::new();
        while !sub.at_eof() {
            let attrs = sub.parse_outer_attrs()?;
            let vis = sub.parse_vis()?;
            sub.expect_kw(Kw::Struct)?;
            let (name, _) = sub.expect_ident()?;
            sub.expect(&TokenKind::Colon)?;
            let repr_ty = sub.parse_type()?;
            sub.expect(&TokenKind::LBrace)?;
            let mut consts = Vec::new();
            while !sub.at(&TokenKind::RBrace) && !sub.at_eof() {
                let cattrs = sub.parse_outer_attrs()?;
                let _cvis = sub.parse_vis()?;
                sub.expect_kw(Kw::Const)?;
                let (cname, _) = sub.expect_ident()?;
                sub.expect(&TokenKind::Eq)?;
                let init = sub.parse_expr()?;
                let cend = sub.expect(&TokenKind::Semi)?;
                if sub.cfg.attrs_enabled(&cattrs) {
                    consts.push((cname, init, cend));
                }
            }
            let _ = sub.expect(&TokenKind::RBrace)?;
            if !sub.cfg.attrs_enabled(&attrs) {
                continue;
            }
            let self_ty = TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![name.clone()],
                    args: ThinVec::new(),
                },
                span,
            };
            // `pub struct Name(pub Repr);`
            out.push(Item {
                attrs,
                vis,
                kind: ItemKind::Struct(Box::new(StructDecl {
                    name: name.clone(),
                    generics: Vec::new(),
                    kind: StructKind::Tuple(alloc::vec![TupleFieldDecl {
                        attrs: Vec::new(),
                        vis: Vis::Pub,
                        ty: repr_ty.clone(),
                        span,
                    }]),
                    span,
                })),
                span,
            });
            // `impl Name { const FLAG = Name(expr); empty(), from_bits_retain(), bits(), contains(), intersects(), is_empty() }`
            let mut impl_items = Vec::new();
            for (cname, cinit, cspan) in consts {
                let wrapped = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Path {
                                segs: alloc::vec![name.clone()],
                                args: PathArgs::EMPTY,
                            },
                            span: cspan,
                        }),
                        args: alloc::vec![cinit],
                    },
                    span: cspan,
                };
                impl_items.push(Item {
                    attrs: Vec::new(),
                    vis: Vis::Pub,
                    kind: ItemKind::Const(Box::new(ConstDecl {
                        name: cname,
                        ty: self_ty.clone(),
                        init: wrapped,
                        span: cspan,
                    })),
                    span: cspan,
                });
            }
            // Synthesize standard bitflags inherent methods by parsing a tiny snippet.
            let repr_str = match &repr_ty.kind {
                TypeExprKind::Path { segs, .. } => segs.join("::"),
                _ => String::from("u64"),
            };
            let methods_src = format!(
                "impl {name} {{\n\
                    pub const fn empty() -> Self {{ Self(0) }}\n\
                    pub const fn from_bits_retain(bits: {repr_str}) -> Self {{ Self(bits) }}\n\
                    pub const fn bits(&self) -> {repr_str} {{ self.0 }}\n\
                    pub const fn is_empty(&self) -> bool {{ self.0 == 0 }}\n\
                    pub const fn contains(&self, other: Self) -> bool {{ (self.0 & other.0) == other.0 }}\n\
                    pub const fn intersects(&self, other: Self) -> bool {{ (self.0 & other.0) != 0 }}\n\
                }}"
            );
            let mtoks = crate::rust::lexer::lex(&methods_src).map_err(|mut es| es.remove(0))?;
            let mut mp = self.sub_parser(mtoks, self.macro_depth + 1);
            if let Ok(mut parsed) = mp.parse_items_or_macro()
                && let Some(Item {
                    kind: ItemKind::Impl(mut ib),
                    ..
                }) = parsed.pop()
            {
                impl_items.append(&mut ib.items);
            }
            out.push(Item {
                attrs: Vec::new(),
                vis: Vis::Private,
                kind: ItemKind::Impl(Box::new(ImplBlock {
                    is_negative: false,
                    is_default: false,
                    generics: Vec::new(),
                    where_assoc_bounds: Vec::new(),
                    where_trait_bounds: Vec::new(),
                    trait_path: None,
                    target: self_ty,
                    items: impl_items,
                    span,
                })),
                span,
            });
        }
        Ok(out)
    }

    fn parse_mod_item(
        &mut self,
        attrs: Vec<Attr>,
        vis: Vis,
        start: Span,
    ) -> Result<Item, RustError> {
        self.expect_kw(Kw::Mod)?;
        let (name, _) = self.expect_ident()?;
        let is_macro_use = has_attr(&attrs, "macro_use");
        if self.eat(&TokenKind::Semi) {
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            // Eagerly load external `#[macro_use] mod foo;` files (or external modules
            // containing inner `#![macro_use]`) so macros defined in them are available
            // to subsequent items in the parent file.
            if !self.skip_macros && self.cfg.attrs_enabled(&attrs) {
                let explicit_path = extract_path_attr(&attrs);
                if let Some((child_display, child_src)) = self
                    .mod_loader
                    .and_then(|loader| loader(&self.mod_prefix, &name, explicit_path.as_deref()))
                    && (is_macro_use || child_src.contains("#![macro_use]"))
                {
                    self.mod_prefix.push(name.clone());
                    let res = self.parse_included_items(&child_display, &child_src, false);
                    self.mod_prefix.pop();
                    let items = res?;
                    return Ok(Item {
                        attrs,
                        vis,
                        kind: ItemKind::Mod(Box::new(ModDecl {
                            name,
                            items: Some(items),
                        })),
                        span: start.merge(end),
                    });
                }
            }
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Mod(Box::new(ModDecl { name, items: None })),
                span: start.merge(end),
            });
        }
        if self.skip_macros && self.at(&TokenKind::LBrace) {
            let end = self.skip_balanced_braces()?;
            return Ok(Item {
                attrs,
                vis,
                kind: ItemKind::Mod(Box::new(ModDecl {
                    name,
                    items: Some(Vec::new()),
                })),
                span: start.merge(end),
            });
        }
        let has_non_builtin_attr = attrs.iter().any(|a| {
            let first = a.path.first().map(String::as_str).unwrap_or("");
            let last = a.path.last().map(String::as_str).unwrap_or("");
            if matches!(
                first,
                "clippy" | "rustfmt" | "rustc" | "diagnostic" | "core" | "std"
            ) {
                return false;
            }
            if a.path.len() >= 2 {
                return true;
            }
            !matches!(
                last,
                "allow"
                    | "warn"
                    | "deny"
                    | "forbid"
                    | "expect"
                    | "cfg"
                    | "cfg_attr"
                    | "doc"
                    | "deprecated"
                    | "must_use"
                    | "inline"
                    | "cold"
                    | "track_caller"
                    | "test"
                    | "ignore"
                    | "should_panic"
                    | "bench"
                    | "macro_use"
                    | "macro_export"
                    | "path"
                    | "no_mangle"
                    | "export_name"
                    | "link_section"
                    | "repr"
                    | "derive"
                    | "automatically_derived"
                    | "non_exhaustive"
                    | "feature"
                    | "recursion_limit"
                    | "used"
                    | "no_std"
            )
        });
        let body_save = self.pos;
        let saved_err_len = self.errors.len();
        self.expect(&TokenKind::LBrace)?;
        let inline_path = extract_path_attr(&attrs);
        let pushed_prefix = match inline_path.as_deref() {
            Some(".") | Some("") => false,
            Some(ep) => {
                self.mod_prefix.push(String::from(ep));
                true
            }
            None => {
                self.mod_prefix.push(name.clone());
                true
            }
        };
        let saved_use_imports = alloc::rc::Rc::clone(&self.cur_use_imports);
        self.cur_use_imports = alloc::rc::Rc::new(alloc::collections::BTreeMap::new());
        self.push_macro_scope();
        let inner_attrs = self.parse_inner_attrs()?;
        let is_macro_use = is_macro_use
            || inner_attrs
                .iter()
                .any(|a| a.path.last().map(String::as_str) == Some("macro_use"));
        let outer_deferred = core::mem::take(&mut self.deferred_item_macros);
        let prev_defer = self.allow_defer_item_macros;
        self.allow_defer_item_macros = true;
        let mut items = Vec::new();
        let mut body_err: Option<RustError> = None;
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            match self.parse_items_or_macro() {
                Ok(mut more) => items.append(&mut more),
                Err(e) => {
                    body_err = Some(e);
                    break;
                }
            }
        }
        let defer_res = if let Some(e) = body_err {
            Err(e)
        } else {
            self.resolve_deferred_item_macros(&mut items)
        };
        self.deferred_item_macros = outer_deferred;
        self.allow_defer_item_macros = prev_defer;
        if let Err(e) = defer_res {
            self.cur_use_imports = saved_use_imports;
            if self.macros.len() > 1 {
                self.macros.pop();
            }
            if pushed_prefix {
                self.mod_prefix.pop();
            }
            if has_non_builtin_attr {
                self.pos = body_save;
                self.errors.truncate(saved_err_len);
                let end = self.skip_balanced_braces()?;
                return Ok(Item {
                    attrs,
                    vis,
                    kind: ItemKind::Mod(Box::new(ModDecl {
                        name,
                        items: Some(Vec::new()),
                    })),
                    span: start.merge(end),
                });
            }
            return Err(e);
        }
        self.cur_use_imports = saved_use_imports;
        let popped = if self.macros.len() > 1 {
            self.macros.pop()
        } else {
            None
        };
        let has_external_children = items
            .iter()
            .any(|it| matches!(&it.kind, ItemKind::Mod(__md) if matches!(__md.as_ref(), ModDecl { items: None, .. })));
        if (is_macro_use || has_external_children)
            && self.cfg.attrs_enabled(&attrs)
            && let Some(scope) = popped
        {
            for def in alloc::rc::Rc::unwrap_or_clone(scope).into_values() {
                self.define_macro(def);
            }
        }
        if pushed_prefix {
            self.mod_prefix.pop();
        }
        if !self.skip_macros && self.cfg.attrs_enabled(&attrs) {
            self.replay_pending_use_macros();
        }
        let end = self.expect(&TokenKind::RBrace)?;
        Ok(Item {
            attrs,
            vis,
            kind: ItemKind::Mod(Box::new(ModDecl {
                name,
                items: Some(items),
            })),
            span: start.merge(end),
        })
    }

    pub(super) fn record_use_imports(&mut self, tree: &UseTree) {
        fn collect(
            prefix: &[String],
            tree: &UseTree,
            out: &mut alloc::collections::BTreeMap<String, Vec<String>>,
        ) {
            match tree {
                UseTree::Path { prefix: seg, rest } => {
                    let mut p = prefix.to_vec();
                    if !seg.is_empty() {
                        p.push(seg.clone());
                    }
                    collect(&p, rest, out);
                }
                UseTree::Group(list) => {
                    for t in list {
                        collect(prefix, t, out);
                    }
                }
                UseTree::Name { name, alias } => {
                    if prefix.is_empty() || name == "_" {
                        return;
                    }
                    let mut full = prefix.to_vec();
                    let local = if name == "self" {
                        alias
                            .as_ref()
                            .or_else(|| full.last())
                            .cloned()
                            .unwrap_or_default()
                    } else {
                        full.push(name.clone());
                        alias.as_ref().unwrap_or(name).clone()
                    };
                    if !local.is_empty() && local != "_" {
                        out.insert(local, full);
                    }
                }
                UseTree::Glob => {}
            }
        }
        let mut added = alloc::collections::BTreeMap::new();
        collect(&[], tree, &mut added);
        if !added.is_empty() {
            let map = alloc::rc::Rc::make_mut(&mut self.cur_use_imports);
            for (k, v) in added {
                map.insert(k, v);
            }
        }
    }

    fn register_pub_use_macros(&mut self, tree: &UseTree) {
        match tree {
            UseTree::Path { rest, .. } => self.register_pub_use_macros(rest),
            UseTree::Group(list) => {
                for t in list {
                    self.register_pub_use_macros(t);
                }
            }
            UseTree::Name { name, alias } => {
                let export_name = alias.as_ref().unwrap_or(name).clone();
                if let Some(mut def) = self.lookup_macro(name) {
                    def.name = export_name.clone();
                    self.insert_exported_macro(export_name.clone(), def.clone());
                    if let Some(root) = self.macros.first_mut() {
                        alloc::rc::Rc::make_mut(root)
                            .entry(export_name)
                            .or_insert(def);
                    }
                } else if matches!(
                    name.as_str(),
                    "eprintln"
                        | "println"
                        | "print"
                        | "eprint"
                        | "format"
                        | "format_args"
                        | "write"
                        | "writeln"
                        | "panic"
                        | "todo"
                        | "unimplemented"
                        | "unreachable"
                        | "assert"
                        | "assert_eq"
                        | "assert_ne"
                        | "debug_assert"
                        | "debug_assert_eq"
                        | "debug_assert_ne"
                        | "assert_matches"
                        | "debug_assert_matches"
                        | "matches"
                        | "ready"
                        | "try"
                        | "vec"
                        | "cfg"
                        | "concat"
                        | "stringify"
                ) {
                    let src = format!("(($($__a:tt)*) => {{ {name}!($($__a)*) }};)");
                    if let Ok(toks) = crate::rust::lexer::lex(&src)
                        && toks.len() >= 2
                        && let Ok(def) = crate::rust::macros::parse_macro_rules_body(
                            export_name.clone(),
                            &toks[1..toks.len() - 1],
                            Span::DUMMY,
                        )
                    {
                        alloc::rc::Rc::make_mut(&mut self.exported_macros)
                            .insert(export_name.clone(), def.clone());
                        if let Some(root) = self.macros.first_mut() {
                            alloc::rc::Rc::make_mut(root)
                                .entry(export_name)
                                .or_insert(def);
                        }
                    }
                }
            }
            UseTree::Glob => {}
        }
    }

    fn parse_included_items(
        &mut self,
        file_name: &str,
        source: &str,
        tag_include_dir: bool,
    ) -> Result<Vec<Item>, RustError> {
        let tokens = crate::rust::lexer::lex(source).map_err(|mut es| {
            let mut e = es.remove(0);
            e.file = Some(String::from(file_name));
            e
        })?;
        let line_map = crate::rust::span::LineMap::new(source);
        let inc_dir = file_name.rfind(['/', '\\']).map(|i| &file_name[..i]);
        let parent_loader = self.file_loader;
        let nested_loader = |raw: &str| {
            let loader = parent_loader?;
            let is_win_abs = raw.as_bytes().get(1) == Some(&b':');
            if !raw.starts_with('/')
                && !raw.starts_with('\\')
                && !is_win_abs
                && let Some(dir) = inc_dir
            {
                let sep = if dir.contains('\\') { '\\' } else { '/' };
                let joined = if sep == '\\' && raw.contains('/') {
                    alloc::format!("{dir}\\{}", raw.replace('/', "\\"))
                } else {
                    alloc::format!("{dir}{sep}{raw}")
                };
                if let Some(res) = loader(&joined) {
                    return Some(res);
                }
            }
            loader(raw)
        };
        let parent_bytes_loader = self.bytes_loader;
        let nested_bytes_loader = |raw: &str| {
            let loader = parent_bytes_loader?;
            let is_win_abs = raw.as_bytes().get(1) == Some(&b':');
            if !raw.starts_with('/')
                && !raw.starts_with('\\')
                && !is_win_abs
                && let Some(dir) = inc_dir
            {
                let sep = if dir.contains('\\') { '\\' } else { '/' };
                let joined = if sep == '\\' && raw.contains('/') {
                    alloc::format!("{dir}\\{}", raw.replace('/', "\\"))
                } else {
                    alloc::format!("{dir}{sep}{raw}")
                };
                if let Some(res) = loader(&joined) {
                    return Some(res);
                }
            }
            loader(raw)
        };
        let parent_mod_loader = self.mod_loader;
        let nested_mod_loader = |prefix: &[String], mname: &str, explicit_path: Option<&str>| {
            if tag_include_dir
                && let Some(dir) = inc_dir
                && let Some(fl) = parent_loader
            {
                let sep = if dir.contains('\\') { '\\' } else { '/' };
                let sep_str = if sep == '\\' { "\\" } else { "/" };
                let base = if prefix.is_empty() {
                    String::from(dir)
                } else {
                    alloc::format!("{dir}{sep}{}", prefix.join(sep_str))
                };
                if let Some(ep) = explicit_path {
                    let ep_norm = if sep == '\\' && ep.contains('/') {
                        ep.replace('/', "\\")
                    } else {
                        String::from(ep)
                    };
                    let p1 = alloc::format!("{base}{sep}{ep_norm}");
                    if let Some(res) = fl(&p1) {
                        return Some(res);
                    }
                    let p2 = alloc::format!("{dir}{sep}{ep_norm}");
                    if let Some(res) = fl(&p2) {
                        return Some(res);
                    }
                } else {
                    let c1 = alloc::format!("{base}{sep}{mname}.rs");
                    if let Some(res) = fl(&c1) {
                        return Some(res);
                    }
                    let c2 = alloc::format!("{base}{sep}{mname}{sep}mod.rs");
                    if let Some(res) = fl(&c2) {
                        return Some(res);
                    }
                }
            }
            parent_mod_loader.and_then(|ml| ml(prefix, mname, explicit_path))
        };
        let env = super::ParseEnv {
            crate_name: self.crate_name,
            mod_prefix: &[],
            extern_macros: self.extern_macros,
            initial_macros: None,
            mod_loader: if parent_mod_loader.is_some()
                || (tag_include_dir && parent_loader.is_some())
            {
                Some(&nested_mod_loader as super::ModLoaderFn<'_>)
            } else {
                None
            },
            file_loader: parent_loader.map(|_| &nested_loader as super::FileLoaderFn<'_>),
            bytes_loader: parent_bytes_loader
                .map(|_| &nested_bytes_loader as super::BytesLoaderFn<'_>),
            env_loader: self.env_loader,
            proc_macro_expander: self.proc_macro_expander,
            disable_builtin_bitfield: self.disable_builtin_bitfield,
            macro_recursion_limit: Some(self.macro_recursion_limit),
        };
        let mut child = Parser::new_with_env(tokens, file_name, &line_map, self.cfg, &env);
        child.file_mod_prefix = self.file_mod_prefix.clone();
        child.mod_prefix = self.mod_prefix.clone();
        child.macros = self.macros.clone();
        child.exported_macros = self.exported_macros.clone();
        child.crate_aliases = alloc::rc::Rc::clone(&self.crate_aliases);
        child.macro_depth = self.macro_depth + 1;
        child.macro_recursion_limit = self.macro_recursion_limit;
        let mut parsed = child.parse_crate().map_err(|mut es| {
            let mut e = es.remove(0);
            if e.file.is_none() {
                e.file = Some(String::from(file_name));
            }
            e
        })?;
        self.merge_sub_macros(child);
        if tag_include_dir && let Some(dir) = inc_dir {
            tag_mod_include_dir(&mut parsed.items, dir);
        }
        Ok(parsed.items)
    }

    fn import_use_macros(&mut self, tree: &UseTree, is_pub: bool) {
        let mut prefix = Vec::new();
        let mut alias_added = false;
        let resolved = self.collect_use_macros(tree, &mut prefix, is_pub, &mut alias_added);
        if alias_added {
            self.replay_pending_use_macros();
        }
        if !resolved && self.pending_use_macros.len() < 128 {
            self.pending_use_macros.push((tree.clone(), is_pub));
        }
    }

    fn replay_pending_use_macros(&mut self) {
        if self.pending_use_macros.is_empty() {
            return;
        }
        let pending = core::mem::take(&mut self.pending_use_macros);
        let mut still_pending = Vec::new();
        for (tree, is_pub) in pending {
            let mut prefix = Vec::new();
            let mut alias_added = false;
            if !self.collect_use_macros(&tree, &mut prefix, is_pub, &mut alias_added) {
                still_pending.push((tree, is_pub));
            }
        }
        self.pending_use_macros = still_pending;
    }

    fn collect_use_macros(
        &mut self,
        tree: &UseTree,
        prefix: &mut Vec<String>,
        is_pub: bool,
        alias_added: &mut bool,
    ) -> bool {
        match tree {
            UseTree::Path { prefix: seg, rest } => {
                prefix.push(seg.clone());
                let ok = self.collect_use_macros(rest, prefix, is_pub, alias_added);
                prefix.pop();
                ok
            }
            UseTree::Group(list) => {
                let mut all_ok = true;
                for item in list {
                    if !self.collect_use_macros(item, prefix, is_pub, alias_added) {
                        all_ok = false;
                    }
                }
                all_ok
            }
            UseTree::Glob => {
                let trimmed = if prefix.first().is_some_and(String::is_empty) {
                    &prefix[1..]
                } else {
                    &prefix[..]
                };
                if let Some(first) = trimmed.first() {
                    if first == "self" || first == "super" {
                        let mut target_mp = self.full_mod_prefix();
                        let mut rest_idx = 0usize;
                        while rest_idx < trimmed.len() {
                            match trimmed[rest_idx].as_str() {
                                "self" => rest_idx += 1,
                                "super" => {
                                    target_mp.pop();
                                    rest_idx += 1;
                                }
                                _ => break,
                            }
                        }
                        target_mp.extend(trimmed[rest_idx..].iter().cloned());
                        let mod_prefix = if target_mp.is_empty() {
                            None
                        } else {
                            Some(alloc::format!("{}::", target_mp.join("::")))
                        };
                        let mut matched_defs: Vec<(String, macros::MacroDef)> = Vec::new();
                        for (k, def) in self.exported_macros.as_ref() {
                            let leaf = if let Some(ref mp) = mod_prefix {
                                let Some(rest) = k.strip_prefix(mp.as_str()) else {
                                    continue;
                                };
                                if rest.contains("::") {
                                    continue;
                                }
                                rest
                            } else {
                                if k.contains("::") {
                                    continue;
                                }
                                k.as_str()
                            };
                            matched_defs.push((String::from(leaf), def.clone()));
                        }
                        if matched_defs.is_empty()
                            && let Some(cname) = self.crate_name
                            && let Some(ext) = self.extern_macros
                            && let Some(crate_macros) = ext.get(cname)
                        {
                            for (k, def) in crate_macros {
                                let leaf = if let Some(ref mp) = mod_prefix {
                                    let Some(rest) = k.strip_prefix(mp.as_str()) else {
                                        continue;
                                    };
                                    if rest.contains("::") {
                                        continue;
                                    }
                                    rest
                                } else {
                                    if k.contains("::") {
                                        continue;
                                    }
                                    k.as_str()
                                };
                                matched_defs.push((String::from(leaf), def.clone()));
                            }
                        }
                        if !matched_defs.is_empty() {
                            let full_mp = self.full_mod_prefix();
                            for (leaf, mut d) in matched_defs {
                                d.name = leaf.clone();
                                self.define_macro(d.clone());
                                if is_pub {
                                    let exp = alloc::rc::Rc::make_mut(&mut self.exported_macros);
                                    if full_mp.is_empty() {
                                        exp.insert(leaf, d);
                                    } else {
                                        let qkey = alloc::format!("{}::{leaf}", full_mp.join("::"));
                                        exp.insert(qkey, d);
                                    }
                                }
                            }
                            return true;
                        }
                        return false;
                    }
                    if first == "crate" {
                        if let Some(cname) = self.crate_name
                            && let Some(ext) = self.extern_macros
                            && let Some(crate_macros) = ext.get(cname)
                        {
                            let mod_prefix = if trimmed.len() >= 2 {
                                Some(alloc::format!("{}::", trimmed[1..].join("::")))
                            } else {
                                None
                            };
                            let mut matched = false;
                            for (k, def) in crate_macros {
                                let leaf = if let Some(ref mp) = mod_prefix {
                                    let Some(rest) = k.strip_prefix(mp.as_str()) else {
                                        continue;
                                    };
                                    if rest.contains("::") {
                                        continue;
                                    }
                                    rest
                                } else {
                                    if k.contains("::") {
                                        continue;
                                    }
                                    k.as_str()
                                };
                                matched = true;
                                if self.lookup_macro(leaf).is_none() {
                                    let mut d = def.clone();
                                    d.name = String::from(leaf);
                                    self.define_macro(d);
                                }
                                if is_pub {
                                    let full_mp = self.full_mod_prefix();
                                    let exp = alloc::rc::Rc::make_mut(&mut self.exported_macros);
                                    let make_def = || {
                                        let mut d = def.clone();
                                        d.name = String::from(leaf);
                                        d
                                    };
                                    if full_mp.is_empty() {
                                        exp.entry(String::from(leaf)).or_insert_with(make_def);
                                    } else {
                                        let qkey = alloc::format!("{}::{leaf}", full_mp.join("::"));
                                        exp.entry(qkey).or_insert_with(make_def);
                                    }
                                }
                            }
                            return matched;
                        }
                        return false;
                    }
                    let cname = self
                        .crate_aliases
                        .get(first)
                        .map(String::as_str)
                        .unwrap_or(first.as_str());
                    if let Some(ext) = self.extern_macros
                        && let Some(crate_macros) = ext.get(cname)
                    {
                        let full_mp = self.full_mod_prefix();
                        for (k, def) in crate_macros {
                            if k.contains("::") {
                                continue;
                            }
                            self.define_macro(def.clone());
                            if is_pub {
                                let exp = alloc::rc::Rc::make_mut(&mut self.exported_macros);
                                if full_mp.is_empty() {
                                    exp.entry(def.name.clone()).or_insert_with(|| def.clone());
                                } else {
                                    let qkey =
                                        alloc::format!("{}::{}", full_mp.join("::"), def.name);
                                    exp.entry(qkey).or_insert_with(|| def.clone());
                                }
                            }
                        }
                        return true;
                    }
                }
                false
            }
            UseTree::Name { name, alias } => {
                let mut full = prefix.clone();
                if name != "self" {
                    full.push(name.clone());
                }
                let trimmed: &[String] = if full.first().is_some_and(String::is_empty) {
                    &full[1..]
                } else {
                    &full[..]
                };
                if trimmed.len() == 1 {
                    if let Some(al) = alias {
                        let target = self
                            .crate_aliases
                            .get(&trimmed[0])
                            .cloned()
                            .unwrap_or_else(|| trimmed[0].clone());
                        if let Some(ext) = self.extern_macros
                            && let Some(crate_macros) = ext.get(&target)
                        {
                            alloc::rc::Rc::make_mut(&mut self.crate_aliases)
                                .insert(al.clone(), target.clone());
                            if is_pub {
                                let full_mp = self.full_mod_prefix();
                                let exp = alloc::rc::Rc::make_mut(&mut self.exported_macros);
                                for (k, def) in crate_macros {
                                    let qkey = if full_mp.is_empty() {
                                        alloc::format!("{al}::{k}")
                                    } else {
                                        alloc::format!("{}::{al}::{k}", full_mp.join("::"))
                                    };
                                    exp.insert(qkey, def.clone());
                                }
                            }
                            *alias_added = true;
                            return true;
                        }
                        if let Some(mut def) = self.lookup_macro(&trimmed[0]) {
                            def.name = al.clone();
                            self.define_macro(def.clone());
                            if is_pub {
                                self.insert_exported_macro(def.name.clone(), def);
                            }
                            return true;
                        }
                    }
                    return true;
                }
                if trimmed.is_empty() {
                    return true;
                }
                let local_name = alias.as_deref().unwrap_or(trimmed.last().unwrap().as_str());
                let orig_name = trimmed.last().unwrap().as_str();
                if let Some(mut def) = self.lookup_macro_path_ex(&full, false) {
                    def.name = String::from(local_name);
                    self.define_macro(def.clone());
                    if is_pub {
                        self.insert_exported_macro(def.name.clone(), def);
                    }
                    true
                } else if alias.is_some()
                    && Self::is_builtin_macro_path(trimmed)
                    && matches!(
                        orig_name,
                        "is_aarch64_feature_detected"
                            | "is_x86_feature_detected"
                            | "cfg"
                            | "concat"
                            | "stringify"
                            | "env"
                            | "option_env"
                            | "include_str"
                            | "include_bytes"
                            | "file"
                            | "line"
                            | "column"
                            | "module_path"
                            | "compile_error"
                            | "format_args"
                            | "format"
                            | "print"
                            | "println"
                            | "eprint"
                            | "eprintln"
                            | "write"
                            | "writeln"
                            | "panic"
                            | "assert"
                            | "assert_eq"
                            | "assert_ne"
                            | "debug_assert"
                            | "debug_assert_eq"
                            | "debug_assert_ne"
                            | "assert_matches"
                            | "debug_assert_matches"
                            | "unreachable"
                            | "unimplemented"
                            | "todo"
                            | "matches"
                            | "ready"
                            | "try"
                            | "vec"
                            | "dbg"
                            | "cfg_select"
                    )
                {
                    use crate::rust::macros::{
                        FragSpec, MacroDef, MacroRule, MatcherItem, RepKind, TemplateItem,
                    };
                    use crate::rust::token::Token;
                    let sp = Span::DUMMY;
                    let def = MacroDef {
                        name: String::from(local_name),
                        origin_crate: None,
                        local_inner_macros: false,
                        is_macro_derive: false,
                        def_imports: alloc::rc::Rc::new(alloc::collections::BTreeMap::new()),
                        rules: alloc::rc::Rc::new(alloc::vec![MacroRule {
                            matcher: alloc::vec![MatcherItem::Repeat {
                                items: alloc::vec![MatcherItem::MetaVar {
                                    name: String::from("__t"),
                                    frag: FragSpec::Tt,
                                }],
                                sep: None,
                                kind: RepKind::ZeroOrMore,
                            }],
                            template: alloc::vec![
                                TemplateItem::Token(Token::new(
                                    TokenKind::Ident(String::from(orig_name)),
                                    sp,
                                )),
                                TemplateItem::Token(Token::new(TokenKind::Bang, sp)),
                                TemplateItem::Group(
                                    Delim::Paren,
                                    sp,
                                    alloc::vec![TemplateItem::Repeat {
                                        items: alloc::vec![TemplateItem::MetaVar(
                                            String::from("__t"),
                                            TokenKind::Ident(String::from("__t")),
                                            sp,
                                        )],
                                        sep: None,
                                        kind: RepKind::ZeroOrMore,
                                        span: sp,
                                    }],
                                ),
                            ],
                        }]),
                        span: sp,
                    };
                    self.define_macro(def.clone());
                    if is_pub {
                        self.insert_exported_macro(def.name.clone(), def);
                    }
                    true
                } else {
                    if trimmed.len() >= 2 && self.proc_macro_expander.is_some() {
                        let mut target = trimmed.to_vec();
                        if let Some(aliased) = self.crate_aliases.get(&target[0]) {
                            target[0] = aliased.clone();
                        }
                        let full_mp = self.full_mod_prefix();
                        let aliases = alloc::rc::Rc::make_mut(&mut self.proc_macro_aliases);
                        if !full_mp.is_empty() {
                            let qkey = alloc::format!("{}::{local_name}", full_mp.join("::"));
                            aliases.insert(qkey, target.clone());
                        }
                        aliases.insert(String::from(local_name), target);
                    }
                    false
                }
            }
        }
    }

    pub(super) fn parse_use_tree(&mut self) -> Result<UseTree, RustError> {
        let leading_abs = self.eat(&TokenKind::ColonColon);
        let tree = self.parse_use_tree_inner()?;
        if leading_abs {
            Ok(UseTree::Path {
                prefix: String::new(),
                rest: Box::new(tree),
            })
        } else {
            Ok(tree)
        }
    }

    fn parse_use_tree_inner(&mut self) -> Result<UseTree, RustError> {
        while matches!(
            self.cur().kind,
            TokenKind::FragOpen(_) | TokenKind::FragClose(_)
        ) {
            self.bump();
        }
        let _ = self.eat(&TokenKind::ColonColon);
        if self.eat(&TokenKind::Star) {
            return Ok(UseTree::Glob);
        }
        if self.eat(&TokenKind::LBrace) {
            let mut list = Vec::new();
            while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                list.push(self.parse_use_tree_inner()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBrace)?;
            return Ok(UseTree::Group(list));
        }
        let (seg, _) = self.expect_path_seg()?;
        while matches!(
            self.cur().kind,
            TokenKind::FragOpen(_) | TokenKind::FragClose(_)
        ) {
            self.bump();
        }
        if self.eat(&TokenKind::ColonColon) {
            let rest = self.parse_use_tree_inner()?;
            Ok(UseTree::Path {
                prefix: seg,
                rest: Box::new(rest),
            })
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

    /// Expand `#[bitfield(Repr)] struct Name { #[bits(W)] field: Ty, ... }` into a
    /// newtype wrapper `struct Name(pub Repr)` plus `from_bits`/`into_bits`/getter methods.
    fn try_expand_bitfield_struct(&mut self, item: &Item) -> Result<Option<Vec<Item>>, RustError> {
        let repr_name = item.attrs.iter().find_map(|a| {
            if a.path.last().map(String::as_str) == Some("bitfield")
                && let AttrArgs::List(metas) = &a.args
                && let Some(AttrMeta::Word(w)) = metas.first()
            {
                Some(w.clone())
            } else {
                None
            }
        });
        let Some(repr_str) = repr_name else {
            return Ok(None);
        };
        let ItemKind::Struct(sd) = &item.kind else {
            return Ok(None);
        };
        let StructKind::Named(fields) = &sd.kind else {
            return Ok(None);
        };

        let span = item.span;
        let name = &sd.name;
        let kept_attrs: Vec<Attr> = item
            .attrs
            .iter()
            .filter(|a| a.path.last().map(String::as_str) != Some("bitfield"))
            .cloned()
            .collect();
        let repr_ty = TypeExpr {
            kind: TypeExprKind::Path {
                segs: alloc::vec![repr_str.clone()],
                args: ThinVec::new(),
            },
            span,
        };
        let struct_item = Item {
            attrs: kept_attrs,
            vis: item.vis,
            kind: ItemKind::Struct(Box::new(StructDecl {
                name: name.clone(),
                generics: Vec::new(),
                kind: StructKind::Tuple(alloc::vec![TupleFieldDecl {
                    attrs: Vec::new(),
                    vis: Vis::Pub,
                    ty: repr_ty,
                    span,
                }]),
                span,
            })),
            span,
        };

        let mut methods = format!(
            "impl {name} {{\n\
                pub const fn from_bits(bits: {repr_str}) -> Self {{ Self(bits) }}\n\
                pub const fn into_bits(self) -> {repr_str} {{ self.0 }}\n\
                pub const fn new() -> Self {{ Self(0) }}\n"
        );
        let mut bit_off: u64 = 0;
        for f in fields {
            let fty_str = match &f.ty.kind {
                TypeExprKind::Path { segs, .. } => segs.join("::"),
                _ => repr_str.clone(),
            };
            let width: u64 = f
                .attrs
                .iter()
                .find_map(|a| {
                    if a.path.last().map(String::as_str) == Some("bits")
                        && let AttrArgs::List(metas) = &a.args
                        && let Some(AttrMeta::Int(n)) = metas.first()
                    {
                        Some(*n as u64)
                    } else {
                        None
                    }
                })
                .unwrap_or(match fty_str.as_str() {
                    "bool" => 1,
                    "u8" | "i8" => 8,
                    "u16" | "i16" => 16,
                    "u32" | "i32" => 32,
                    "u64" | "i64" => 64,
                    _ => 32,
                });
            if f.name != "_" && !f.name.starts_with("__") {
                if fty_str == "bool" {
                    methods.push_str(&format!(
                        "pub const fn {}(&self) -> bool {{ ((self.0 >> {bit_off}) & 1) != 0 }}\n",
                        f.name
                    ));
                } else {
                    let mask: u128 = if width >= 64 {
                        u64::MAX as u128
                    } else {
                        (1u128 << width) - 1
                    };
                    methods.push_str(&format!(
                        "pub const fn {}(&self) -> {fty_str} {{ (((self.0 >> {bit_off}) & {mask}) as {fty_str}) }}\n",
                        f.name
                    ));
                }
            }
            bit_off += width;
        }
        methods.push_str("}\n");

        let mtoks = crate::rust::lexer::lex(&methods).map_err(|mut es| es.remove(0))?;
        let mut mp = self.sub_parser(mtoks, self.macro_depth + 1);
        let mut out = alloc::vec![struct_item];
        while !mp.at_eof() {
            out.extend(mp.parse_items_or_macro()?);
        }
        Ok(Some(out))
    }
}

fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs
        .iter()
        .any(|a| a.path.last().map(String::as_str) == Some(name))
}

fn extract_path_attr(attrs: &[Attr]) -> Option<String> {
    attrs.iter().find_map(|a| {
        if a.path.len() == 1
            && a.path[0] == "path"
            && let AttrArgs::EqStr(s) = &a.args
        {
            Some(s.clone())
        } else {
            None
        }
    })
}

fn desugar_arg_impl_trait(
    ty: TypeExpr,
    generics: &mut Vec<GenericParam>,
    counter: &mut usize,
) -> TypeExpr {
    let span = ty.span;
    match ty.kind {
        TypeExprKind::ImplFn(fb) => {
            let gname = format!("__impl_fn_{}", *counter);
            *counter += 1;
            generics.push(GenericParam::Type(Box::new(TypeGenericParam {
                name: gname.clone(),
                fn_bound: Some(*fb),
                trait_bounds: Vec::new(),
                trait_bound_args: Vec::new(),
                assoc_bounds: Vec::new(),
                default: None,
                span,
            })));
            TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![gname],
                    args: ThinVec::new(),
                },
                span,
            }
        }
        TypeExprKind::ImplTrait(__it) => {
            let ImplTraitTypeExpr {
                bounds,
                bound_args,
                assoc_bounds,
            } = *__it;
            let bound_args = bound_args
                .into_iter()
                .map(|(p, args)| {
                    (
                        p,
                        args.into_iter()
                            .map(|a| match a {
                                GenericArg::Type(t) => {
                                    GenericArg::Type(desugar_arg_impl_trait(t, generics, counter))
                                }
                                other => other,
                            })
                            .collect(),
                    )
                })
                .collect();
            let assoc_bounds = assoc_bounds
                .into_iter()
                .map(|(p, n, t)| (p, n, desugar_arg_impl_trait(t, generics, counter)))
                .collect();
            let gname = format!("__impl_tr_{}", *counter);
            *counter += 1;
            generics.push(GenericParam::Type(Box::new(TypeGenericParam {
                name: gname.clone(),
                fn_bound: None,
                trait_bounds: bounds,
                trait_bound_args: bound_args,
                assoc_bounds,
                default: None,
                span,
            })));
            TypeExpr {
                kind: TypeExprKind::Path {
                    segs: alloc::vec![gname],
                    args: ThinVec::new(),
                },
                span,
            }
        }
        TypeExprKind::DynTrait(__dt) => {
            let DynTraitTypeExpr {
                path,
                args,
                assoc_bindings,
                fn_bound,
            } = *__dt;
            TypeExpr {
                kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                    path,
                    args: args
                        .into_iter()
                        .map(|a| match a {
                            GenericArg::Type(t) => {
                                GenericArg::Type(desugar_arg_impl_trait(t, generics, counter))
                            }
                            other => other,
                        })
                        .collect(),
                    assoc_bindings: assoc_bindings
                        .into_iter()
                        .map(|(n, t)| (n, desugar_arg_impl_trait(t, generics, counter)))
                        .collect(),
                    fn_bound,
                })),
                span,
            }
        }
        TypeExprKind::Ref { mutable, inner } => TypeExpr {
            kind: TypeExprKind::Ref {
                mutable,
                inner: Box::new(desugar_arg_impl_trait(*inner, generics, counter)),
            },
            span,
        },
        TypeExprKind::Ptr { mutable, inner } => TypeExpr {
            kind: TypeExprKind::Ptr {
                mutable,
                inner: Box::new(desugar_arg_impl_trait(*inner, generics, counter)),
            },
            span,
        },
        TypeExprKind::Tuple(elems) => TypeExpr {
            kind: TypeExprKind::Tuple(
                elems
                    .into_iter()
                    .map(|e| desugar_arg_impl_trait(e, generics, counter))
                    .collect(),
            ),
            span,
        },
        TypeExprKind::Slice(inner) => TypeExpr {
            kind: TypeExprKind::Slice(Box::new(desugar_arg_impl_trait(*inner, generics, counter))),
            span,
        },
        TypeExprKind::Array(inner, len) => TypeExpr {
            kind: TypeExprKind::Array(
                Box::new(desugar_arg_impl_trait(*inner, generics, counter)),
                len,
            ),
            span,
        },
        TypeExprKind::Path { segs, args } => TypeExpr {
            kind: TypeExprKind::Path {
                segs,
                args: args
                    .into_iter()
                    .map(|a| match a {
                        GenericArg::Type(t) => {
                            GenericArg::Type(desugar_arg_impl_trait(t, generics, counter))
                        }
                        other => other,
                    })
                    .collect(),
            },
            span,
        },
        other => TypeExpr { kind: other, span },
    }
}

fn tag_mod_include_dir(items: &mut [Item], dir: &str) {
    for item in items {
        if let ItemKind::Mod(__md) = &mut item.kind
            && let ModDecl { items: sub, .. } = __md.as_mut()
        {
            let already_tagged = item
                .attrs
                .iter()
                .any(|a| a.path.len() == 1 && a.path[0] == "__badc_include_dir");
            if !already_tagged {
                item.attrs.push(Attr {
                    path: alloc::vec![String::from("__badc_include_dir")],
                    args: AttrArgs::EqStr(String::from(dir)),
                    span: item.span,
                });
            }
            if let Some(inner) = sub {
                tag_mod_include_dir(inner, dir);
            }
        }
    }
}
