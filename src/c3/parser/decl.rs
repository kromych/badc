//! Top-level declaration parsing for the C3 frontend.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::c3::ast::{
    AliasDecl, AliasTarget, AttrDefDecl, BitstructDecl, BitstructField, ConstDecl, CtIfTop,
    DocContractSpec, EnumDecl, EnumVariant, FaultDefDecl, FeatDefDecl, FnBody, FnDecl,
    InterfaceDecl, MacroDecl, MacroParam, MacroParamKind, Param, StructDecl, StructMember, TopDecl,
    TypeExpr, TypeExprKind, TypedefDecl, VarDecl,
};
use crate::c3::span::Span;
use crate::c3::token::TokenKind;

pub(crate) fn is_valid_const_name(s: &str) -> bool {
    !s.bytes().any(|b| b.is_ascii_lowercase()) && s.bytes().any(|b| b.is_ascii_uppercase())
}

impl Parser {
    /// C3 identifies types, constants and ordinary names by their case.
    /// Keep the lexer's classification through the declaration site, even
    /// when the name is never used.
    fn expect_type_decl_name(&mut self, kind: &str) -> (String, Span) {
        let span = self.peek().span;
        match self.peek_kind() {
            TokenKind::TypeIdent(_) => {}
            TokenKind::ConstIdent(_) => {
                self.err(span, format!("Names of {kind}s cannot be all uppercase."));
            }
            TokenKind::Ident(_) => {
                self.err(
                    span,
                    format!("Names of {kind}s must start with an uppercase letter."),
                );
            }
            token if token.as_ident_str().is_some() => {
                self.err(span, format!("Expected the name of the {kind}."));
            }
            _ => {}
        }
        self.expect_any_ident("type name")
    }

    fn expect_constant_decl_name(&mut self, kind: &str) -> (String, Span) {
        if !matches!(self.peek_kind(), TokenKind::ConstIdent(_))
            && self.peek_kind().as_ident_str().is_some()
        {
            self.err(
                self.peek().span,
                format!("Names of {kind}s must be all uppercase."),
            );
        }
        self.expect_any_ident(kind)
    }

    fn take_doc_contracts(&mut self) -> (Option<Box<DocContractSpec>>, Vec<String>) {
        let mut spec = DocContractSpec::default();
        let mut ref_params = Vec::new();
        let mut any = false;
        while let TokenKind::DocComment(body) = self.peek_kind().clone() {
            any = true;
            let sp = self.bump().span;
            self.parse_doc_contract_spec(&body, sp, &mut spec, &mut ref_params);
        }
        (any.then(|| Box::new(spec)), ref_params)
    }

    fn eat_member_docs_no_constraints(&mut self) {
        let (doc_opt, _) = self.take_doc_contracts();
        if let Some(spec) = doc_opt {
            self.validate_non_callable_contracts(&spec, false);
        }
    }

    pub(crate) fn parse_top_decls(&mut self, out: &mut Vec<TopDecl>) -> bool {
        let (doc_opt, ref_params) = self.take_doc_contracts();
        if doc_opt.is_some() && (self.at_eof() || *self.peek_kind() == TokenKind::Module) {
            return true;
        }
        let single = match self.peek_kind() {
            TokenKind::Extern => {
                self.bump(); // `extern`
                if *self.peek_kind() == TokenKind::Fn {
                    Some(TopDecl::Fn(
                        self.parse_fn_decl(true, doc_opt, ref_params, false),
                    ))
                } else {
                    if let Some(ref spec) = doc_opt {
                        self.validate_non_callable_contracts(spec, false);
                    }
                    for gv in self.parse_global_var_decls(true) {
                        out.push(TopDecl::GlobalVar(gv));
                    }
                    return true;
                }
            }
            TokenKind::Fn => Some(TopDecl::Fn(
                self.parse_fn_decl(false, doc_opt, ref_params, false),
            )),
            TokenKind::Macro => Some(TopDecl::Macro(self.parse_macro_decl(doc_opt, ref_params))),
            TokenKind::Struct => Some(TopDecl::Struct(self.parse_struct_decl(false, doc_opt))),
            TokenKind::Union => Some(TopDecl::Struct(self.parse_struct_decl(true, doc_opt))),
            TokenKind::Enum => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                Some(TopDecl::Enum(self.parse_enum_decl(false)))
            }
            TokenKind::Bitstruct => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                Some(TopDecl::Bitstruct(self.parse_bitstruct_decl()))
            }
            TokenKind::Faultdef => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                Some(TopDecl::FaultDef(self.parse_faultdef_decl()))
            }
            TokenKind::Ident(s) if s == "excuse" => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                Some(TopDecl::FaultDef(self.parse_faultdef_decl()))
            }
            TokenKind::Alias => Some(TopDecl::Alias(self.parse_alias_decl(doc_opt))),
            TokenKind::Typedef => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, true);
                }
                Some(TopDecl::Typedef(self.parse_typedef_decl()))
            }
            TokenKind::Interface => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, true);
                }
                Some(TopDecl::Interface(self.parse_interface_decl()))
            }
            TokenKind::Const => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                Some(TopDecl::Const(self.parse_const_decl()))
            }
            TokenKind::Constdef | TokenKind::Constset => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                Some(TopDecl::Enum(self.parse_enum_decl(true)))
            }
            TokenKind::Attrdef => return self.parse_attrdef_into(out),
            TokenKind::Ident(s) if s == "attrmacro" => return self.parse_attrdef_into(out),
            TokenKind::CtIf => Some(TopDecl::CtIf(self.parse_ct_if_top())),
            TokenKind::CtSwitch => Some(self.parse_ct_switch_top()),
            TokenKind::CtError => {
                let start = self.bump().span;
                let (msg, args) = self.parse_ct_message();
                let end = self.expect(&TokenKind::Semi, "`;`");
                Some(TopDecl::CtAssert {
                    cond: None,
                    msg: Some(msg),
                    args,
                    span: start.merge(end),
                })
            }
            TokenKind::CtEcho => {
                let start = self.bump().span;
                let expr = self.parse_expr();
                let end = self.expect(&TokenKind::Semi, "`;`");
                Some(TopDecl::CtEcho {
                    expr,
                    span: start.merge(end),
                })
            }
            TokenKind::CtIdent(s) if s == "featdef" => {
                if let Some(spec) = doc_opt
                    && !spec.clauses.is_empty()
                {
                    let at = spec.span.unwrap_or(self.peek().span);
                    self.err(
                        at,
                        "Contracts are only used for modules, functions and macros.",
                    );
                }
                Some(TopDecl::FeatDef(self.parse_featdef()))
            }
            TokenKind::CtIdent(s) if s == "expand" => {
                let start = self.bump().span;
                self.expect(&TokenKind::LParen, "`(`");
                let expr = self.parse_expr();
                let mut end = self.expect(&TokenKind::RParen, "`)`");
                if self.eat(&TokenKind::Semi) {
                    end = self.prev_span();
                }
                Some(TopDecl::CtExpand {
                    expr,
                    span: start.merge(end),
                })
            }
            TokenKind::CtAssert => {
                let start = self.bump().span;
                let cond = self.parse_expr();
                let (msg, args) = if self.eat(&TokenKind::Comma) || self.eat(&TokenKind::Colon) {
                    let (m, args) = self.parse_ct_message();
                    (Some(m), args)
                } else {
                    (None, Vec::new())
                };
                let end = self.expect(&TokenKind::Semi, "`;`");
                Some(TopDecl::CtAssert {
                    cond: Some(cond),
                    msg,
                    args,
                    span: start.merge(end),
                })
            }
            TokenKind::Tlocal | TokenKind::Static => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                for gv in self.parse_global_var_decls(false) {
                    out.push(TopDecl::GlobalVar(gv));
                }
                return true;
            }
            _ if self.looks_like_var_decl() => {
                if let Some(ref spec) = doc_opt {
                    self.validate_non_callable_contracts(spec, false);
                }
                for gv in self.parse_global_var_decls(false) {
                    out.push(TopDecl::GlobalVar(gv));
                }
                return true;
            }
            _ => None,
        };
        if let Some(d) = single {
            out.push(d);
            true
        } else {
            false
        }
    }

    fn parse_featdef(&mut self) -> FeatDefDecl {
        let start = self.bump().span;
        let name = match self.peek_kind().clone() {
            TokenKind::ConstIdent(n) => {
                self.bump();
                n
            }
            _ => {
                let at = self.peek().span;
                self.err(at, "Expected a feature name, like '$featdef MY_FEATURE;'.");
                while !self.at_eof() && !self.eat(&TokenKind::Semi) {
                    self.bump();
                }
                return FeatDefDecl {
                    name: String::new(),
                    derived: None,
                    span: start.merge(self.prev_span()),
                };
            }
        };
        let derived = self.eat(&TokenKind::Eq).then(|| self.parse_expr());
        let end = self.expect(&TokenKind::Semi, "`;`");
        FeatDefDecl {
            name,
            derived,
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_fn_decl(
        &mut self,
        is_extern: bool,
        doc_contracts: Option<Box<DocContractSpec>>,
        ref_params: Vec<String>,
        is_interface_method: bool,
    ) -> FnDecl {
        let start = self.expect(&TokenKind::Fn, "`fn`");
        let ret = self.parse_type();
        let (receiver_type, name) = self.parse_callable_name(false);
        let name_span = self.prev_span();
        let mut generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let (params, is_variadic) = self.parse_param_list();
        self.validate_fn_params(
            &params,
            is_variadic,
            is_extern,
            receiver_type.is_some(),
            is_interface_method,
            false,
            start,
        );
        if let Some(ref spec) = doc_contracts {
            let has_va = is_variadic
                || params
                    .iter()
                    .any(|p| p.is_vararg_typed || p.is_vararg_untyped);
            for cp in &spec.params {
                if cp.name == "..." && !has_va {
                    self.err(
                        cp.span,
                        "Variadic '@param ...' is only allowed on variadic functions and macros.",
                    );
                }
            }
        }
        if generic_params.is_empty() && *self.peek_kind() == TokenKind::Lt {
            generic_params = self.parse_optional_generic_params();
        }
        let attrs = self.parse_attributes();
        let body = if self.eat(&TokenKind::Semi) {
            None
        } else if self.eat(&TokenKind::Implies) {
            let e = self.parse_expr();
            if matches!(
                e.kind,
                crate::c3::ast::ExprKind::Call {
                    trailing_body: Some(_),
                    ..
                }
            ) {
                self.eat(&TokenKind::Semi);
            } else {
                self.expect(&TokenKind::Semi, "`;`");
            }
            Some(FnBody::Expr(e))
        } else {
            let (stmts, bspan) = self.parse_block_stmts();
            Some(FnBody::Block(stmts, bspan))
        };
        let contracts = doc_contracts
            .as_ref()
            .map(|d| d.clauses.clone())
            .unwrap_or_default();
        let end = self.prev_span();
        FnDecl {
            is_extern,
            ret,
            receiver_type,
            name,
            name_span,
            generic_params,
            params,
            is_variadic,
            attrs,
            contracts,
            ref_params,
            doc_contracts,
            body,
            span: start.merge(end),
        }
    }

    fn parse_callable_name(&mut self, is_macro: bool) -> (Option<TypeExpr>, String) {
        let receiver = self.looks_like_method_receiver().then(|| {
            let ty = self.parse_type();
            self.expect(&TokenKind::Dot, "`.`");
            ty
        });
        let span = self.peek().span;
        let is_at = is_macro && matches!(self.peek_kind(), TokenKind::AtIdent(_));
        if self.peek_kind().is_primitive_type() {
            let name = self.source_text(span.start, span.end);
            self.bump();
            if is_macro {
                self.err(span, "A type name was expected here.");
            } else {
                self.err(
                    span,
                    format!("A function name may not use a reserved type name like '{name}'."),
                );
            }
            return (receiver, name);
        }
        match self.peek_kind() {
            TokenKind::Ident(name) if name != "_" => {}
            _ if is_at => {}
            TokenKind::TypeIdent(_) if receiver.is_none() => {
                self.err(span, "A function name must start with lower case, as names starting with upper case are reserved for types.");
            }
            TokenKind::ConstIdent(_)
            | TokenKind::AtTypeIdent(_)
            | TokenKind::AtConstIdent(_)
            | TokenKind::Ident(_)
                if receiver.is_none() =>
            {
                self.err(span, "A type name was expected here.");
            }
            _ if self.peek_kind().as_ident_str().is_some() => {
                self.err(
                    span,
                    if is_macro {
                        "Expected a macro name here, e.g. '@someName' or 'someName'."
                    } else {
                        "Expected a function name here, e.g. 'someName'."
                    },
                );
            }
            _ => {}
        }
        let (name, _) = self.expect_any_ident(if is_macro {
            "macro name"
        } else {
            "function name"
        });
        (receiver, if is_at { format!("@{name}") } else { name })
    }

    fn looks_like_method_receiver(&self) -> bool {
        if !self.starts_type() {
            return false;
        }
        // Look ahead past a receiver type for `.ident(`.
        let mut idx = self.pos;
        match self.tokens.get(idx).map(|t| &t.kind) {
            Some(k) if k.is_primitive_type() => idx += 1,
            Some(TokenKind::TypeIdent(_)) | Some(TokenKind::CtTypeIdent(_)) => {
                idx += 1;
                if matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::LBrace)
                ) {
                    let mut depth = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && depth > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBrace => depth += 1,
                            TokenKind::RBrace => depth -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
            }
            Some(TokenKind::Ident(_)) => {
                while matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::Ident(_))
                ) && matches!(
                    self.tokens.get(idx + 1).map(|t| &t.kind),
                    Some(TokenKind::Scope)
                ) {
                    idx += 2;
                }
                if !matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::TypeIdent(_))
                ) {
                    return false;
                }
                idx += 1;
            }
            _ => return false,
        }
        loop {
            match self.tokens.get(idx).map(|t| &t.kind) {
                Some(TokenKind::Star) => idx += 1,
                Some(TokenKind::LBracket) => {
                    let mut depth = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && depth > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBracket => depth += 1,
                            TokenKind::RBracket => depth -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
                Some(TokenKind::LVec) => {
                    idx += 1;
                    while idx < self.tokens.len() && self.tokens[idx].kind != TokenKind::RVec {
                        idx += 1;
                    }
                    if idx < self.tokens.len() {
                        idx += 1;
                    }
                }
                Some(TokenKind::AtIdent(s)) if s == "simd" => idx += 1,
                _ => break,
            }
        }
        matches!(self.tokens.get(idx).map(|t| &t.kind), Some(TokenKind::Dot))
    }

    pub(crate) fn parse_param_list(&mut self) -> (Vec<Param>, bool) {
        self.expect(&TokenKind::LParen, "`(`");
        let mut params = Vec::new();
        let mut is_variadic = false;
        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
            let pstart = self.peek().span;
            if self.eat(&TokenKind::Ellipsis) {
                is_variadic = true;
                // Optional `...` only, or named `...`
                break;
            }
            // Untyped `any...` shorthand parameter: `fn void foo(String fmt, args...)`
            if matches!(self.peek_kind(), TokenKind::Ident(_))
                && *self.peek_at(1) == TokenKind::Ellipsis
            {
                let (name, nspan) = self.expect_any_ident("parameter name");
                let esp = self.bump().span; // `...`
                params.push(Param {
                    ty: Some(TypeExpr {
                        kind: TypeExprKind::Prim(crate::c3::ast::PrimType::Any),
                        span: nspan,
                    }),
                    name: Some(name),
                    is_ref: false,
                    is_vararg_typed: true,
                    is_vararg_untyped: true,
                    attrs: Vec::new(),
                    default: None,
                    span: pstart.merge(esp),
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
                continue;
            }
            // Method `&self` or `self` shorthand parameter
            if self.eat(&TokenKind::Amp) {
                let (name, nspan) = self.expect_any_ident("parameter name");
                params.push(Param {
                    ty: None,
                    name: Some(name),
                    is_ref: true,
                    is_vararg_typed: false,
                    is_vararg_untyped: false,
                    attrs: Vec::new(),
                    default: None,
                    span: pstart.merge(nspan),
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
                continue;
            }
            if matches!(self.peek_kind(), TokenKind::Ident(_))
                && matches!(
                    self.peek_at(1),
                    TokenKind::Comma | TokenKind::RParen | TokenKind::Eq
                )
            {
                let (name, span) = self.expect_any_ident("parameter name");
                let default = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr())
                } else {
                    None
                };
                params.push(Param {
                    ty: None,
                    name: Some(name),
                    is_ref: false,
                    is_vararg_typed: false,
                    is_vararg_untyped: false,
                    attrs: Vec::new(),
                    default,
                    span,
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
                continue;
            }
            let ty = self.parse_type();
            let is_vararg_typed = self.eat(&TokenKind::Ellipsis);
            let is_ref = self.eat(&TokenKind::Amp);
            let name = if matches!(self.peek_kind(), TokenKind::Ident(_)) {
                let (n, _) = self.expect_any_ident("parameter name");
                Some(n)
            } else if self.peek_kind().is_primitive_type() {
                let span = self.bump().span;
                self.err(span, "Expected a parameter.");
                None
            } else {
                None
            };
            let pattrs = self.parse_attributes();
            let default = if self.eat(&TokenKind::Eq) {
                Some(self.parse_expr())
            } else {
                None
            };
            let pend = self.prev_span();
            params.push(Param {
                ty: Some(ty),
                name,
                is_ref,
                is_vararg_typed,
                is_vararg_untyped: false,
                attrs: pattrs,
                default,
                span: pstart.merge(pend),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`");
        (params, is_variadic)
    }

    fn parse_macro_decl(
        &mut self,
        doc_contracts: Option<Box<DocContractSpec>>,
        ref_params: Vec<String>,
    ) -> MacroDecl {
        let start = self.expect(&TokenKind::Macro, "`macro`");
        // Optional return type: `macro int foo(...)` vs `macro foo(...)` vs `macro @foo(...)`
        let ret = if !self.is_macro_name_next()
            && self.starts_type()
            && !self.looks_like_method_receiver()
        {
            Some(self.parse_type())
        } else {
            None
        };
        let (receiver_type, name) = self.parse_callable_name(true);
        let mut generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        self.expect(&TokenKind::LParen, "`(`");
        let mut params = Vec::new();
        let mut is_variadic = false;
        let mut body_param = None;
        let mut body_param_types = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
            if self.eat(&TokenKind::Ellipsis) {
                if receiver_type.is_some() && params.is_empty() {
                    self.err(
                        self.prev_span(),
                        "The first parameter to this method must be a regular argument, not '...'.",
                    );
                }
                is_variadic = true;
                if self.eat(&TokenKind::Comma) || *self.peek_kind() == TokenKind::Semi {
                    continue;
                }
                break;
            }
            if matches!(
                self.peek_kind(),
                TokenKind::Ident(_)
                    | TokenKind::CtIdent(_)
                    | TokenKind::CtConstIdent(_)
                    | TokenKind::HashIdent(_)
            ) && *self.peek_at(1) == TokenKind::Ellipsis
            {
                let pstart = self.peek().span;
                let is_ct_va = matches!(
                    self.peek_kind(),
                    TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
                );
                let is_hash_va = matches!(self.peek_kind(), TokenKind::HashIdent(_));
                let (pname, _) = self.expect_any_ident("variadic macro parameter");
                let pend = self.bump().span; // `...`
                if is_ct_va {
                    self.err(
                        pstart.merge(pend),
                        "Untyped constant vaargs are not supported. Use raw macro vaargs instead.",
                    );
                } else if is_hash_va {
                    self.err(
                        pstart.merge(pend),
                        "Expression parameters may not be vaargs, use untyped macro vaargs '...' instead.",
                    );
                } else if receiver_type.is_some() && params.is_empty() {
                    self.err(
                        pstart.merge(pend),
                        "The first parameter to this method must be a regular argument.",
                    );
                }
                is_variadic = true;
                params.push(MacroParam {
                    ty: None,
                    name: pname,
                    kind: MacroParamKind::Normal,
                    is_vararg_typed: true,
                    is_kw_only: false,
                    is_optional_ellipsis: false,
                    default: None,
                    default_text: String::new(),
                    span: pstart.merge(pend),
                });
                if !self.eat(&TokenKind::Comma) && *self.peek_kind() != TokenKind::Semi {
                    break;
                }
                continue;
            }
            if self.eat(&TokenKind::Semi) {
                if matches!(self.peek_kind(), TokenKind::AtIdent(_)) {
                    self.bump();
                    let mut bparams = Vec::new();
                    if self.eat(&TokenKind::LParen) {
                        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                            let (bty, bp) = self.parse_body_param_item(true);
                            body_param_types.push(bty);
                            bparams.push(bp);
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                        self.expect(&TokenKind::RParen, "`)`");
                    }
                    body_param = Some(bparams);
                } else {
                    self.err(
                        self.peek().span,
                        "Expected '@body' after ';' in macro parameter list.",
                    );
                }
                break;
            }
            let pstart = self.peek().span;
            let (ty, kind, pname, param_vararg) = self.parse_macro_param();
            let trailing_vararg = self.eat(&TokenKind::Ellipsis);
            let is_vararg_typed = param_vararg || trailing_vararg;
            if is_vararg_typed {
                is_variadic = true;
                if kind == MacroParamKind::Expr {
                    self.err(
                        pstart.merge(self.prev_span()),
                        "Expression parameters may not be vaargs, use untyped macro vaargs '...' instead.",
                    );
                } else if pname.is_empty() {
                    self.err(
                        pstart.merge(self.prev_span()),
                        "Typed macro vaargs must have a parameter name.",
                    );
                } else if receiver_type.is_some() && params.is_empty() {
                    self.err(
                        pstart.merge(self.prev_span()),
                        "The first parameter to this method must be a regular argument.",
                    );
                }
            }
            if kind == MacroParamKind::Ref && (receiver_type.is_none() || !params.is_empty()) {
                self.err(pstart, "Self parameters are only allowed on methods.");
            }
            if let Some(ref te) = ty {
                if matches!(te.kind, TypeExprKind::Prim(crate::c3::ast::PrimType::Void)) {
                    self.err(pstart, "Parameters may not be of type 'void'.");
                }
                if matches!(te.kind, TypeExprKind::Optional(_)) {
                    self.err(pstart, "Parameters may not be optional.");
                }
            }
            let (default, default_text, is_optional_ellipsis) = if self.eat(&TokenKind::Eq) {
                if self.eat(&TokenKind::Ellipsis) {
                    (None, String::new(), true)
                } else {
                    let (e, text) = self.parse_expr_with_text();
                    (Some(e), text, false)
                }
            } else {
                (None, String::new(), false)
            };
            let pend = self.prev_span();
            params.push(MacroParam {
                ty,
                name: pname,
                kind,
                is_vararg_typed,
                is_kw_only: is_variadic && !is_vararg_typed,
                is_optional_ellipsis,
                default,
                default_text,
                span: pstart.merge(pend),
            });
            if !self.eat(&TokenKind::Comma) && *self.peek_kind() != TokenKind::Semi {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`");
        if params.len() > 255 {
            self.err(start, "The number of params exceeded the maximum of 255.");
        }
        if receiver_type.is_some() && params.is_empty() {
            self.err(start, "A method must start with an argument.");
        }
        if generic_params.is_empty() && *self.peek_kind() == TokenKind::Lt {
            generic_params = self.parse_optional_generic_params();
        }
        let attrs = self.parse_attributes();
        let body = if self.eat(&TokenKind::Implies) {
            let e = self.parse_expr();
            if matches!(
                e.kind,
                crate::c3::ast::ExprKind::Call {
                    trailing_body: Some(_),
                    ..
                }
            ) {
                self.eat(&TokenKind::Semi);
            } else {
                self.expect(&TokenKind::Semi, "`;`");
            }
            FnBody::Expr(e)
        } else {
            let (stmts, bspan) = self.parse_block_stmts();
            FnBody::Block(stmts, bspan)
        };
        let end = self.prev_span();
        MacroDecl {
            ret,
            receiver_type,
            name,
            generic_params,
            params,
            is_variadic,
            body_param,
            body_param_types,
            attrs,
            ref_params,
            doc_contracts,
            body,
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_body_param_item(&mut self, is_decl: bool) -> (Option<TypeExpr>, String) {
        if self.eat(&TokenKind::Amp) {
            if is_decl {
                self.err(
                    self.prev_span(),
                    "Body parameters cannot be '&' parameters.",
                );
            }
            let (n, _) = self.expect_any_ident("body parameter");
            return (None, n);
        }
        if matches!(
            self.peek_kind(),
            TokenKind::Ident(_)
                | TokenKind::CtIdent(_)
                | TokenKind::CtConstIdent(_)
                | TokenKind::CtTypeIdent(_)
                | TokenKind::HashIdent(_)
        ) && matches!(self.peek_at(1), TokenKind::Comma | TokenKind::RParen)
        {
            let is_ct = matches!(
                self.peek_kind(),
                TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_) | TokenKind::CtTypeIdent(_)
            );
            let is_hash = matches!(self.peek_kind(), TokenKind::HashIdent(_));
            let (n, _) = self.expect_any_ident("body parameter");
            let formatted = if is_ct {
                format!("${n}")
            } else if is_hash {
                format!("#{n}")
            } else {
                n
            };
            return (None, formatted);
        }
        let bty = self.parse_type();
        if self.eat(&TokenKind::Amp) && is_decl {
            self.err(
                self.prev_span(),
                "Body parameters cannot be '&' parameters.",
            );
        }
        if matches!(self.peek_kind(), TokenKind::Comma | TokenKind::RParen) {
            return (Some(bty), String::new());
        }
        let is_ct = matches!(
            self.peek_kind(),
            TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_) | TokenKind::CtTypeIdent(_)
        );
        let is_hash = matches!(self.peek_kind(), TokenKind::HashIdent(_));
        let (n, _) = self.expect_any_ident("body parameter");
        let formatted = if is_ct {
            format!("${n}")
        } else if is_hash {
            format!("#{n}")
        } else {
            n
        };
        (Some(bty), formatted)
    }

    fn is_macro_name_next(&self) -> bool {
        (matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::Ident(_)
        ) || self.peek_kind().is_primitive_type())
            && matches!(self.peek_at(1), TokenKind::LParen | TokenKind::Lt)
    }

    fn parse_macro_param(&mut self) -> (Option<TypeExpr>, MacroParamKind, String, bool) {
        match self.peek_kind() {
            TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_) => {
                let (n, _) = self.expect_any_ident("macro parameter");
                (None, MacroParamKind::CtValue, format!("${n}"), false)
            }
            TokenKind::CtTypeIdent(_) => {
                let (n, _) = self.expect_any_ident("macro type parameter");
                (None, MacroParamKind::CtType, format!("${n}"), false)
            }
            TokenKind::HashIdent(_) => {
                let (n, _) = self.expect_any_ident("macro expr parameter");
                (None, MacroParamKind::Expr, format!("#{n}"), false)
            }
            TokenKind::Amp => {
                self.bump();
                let (n, _) = self.expect_any_ident("macro ref parameter");
                (None, MacroParamKind::Ref, n, false)
            }
            _ => {
                // Either `Type name` / `Type $name` / `Type #name` or untyped `name`.
                if matches!(self.peek_kind(), TokenKind::Ident(_))
                    && matches!(
                        self.peek_at(1),
                        TokenKind::Comma | TokenKind::RParen | TokenKind::Semi | TokenKind::Eq
                    )
                {
                    let (n, _) = self.expect_any_ident("macro parameter");
                    return (None, MacroParamKind::Normal, n, false);
                }
                let ty = self.parse_type();
                let is_vararg_typed = self.eat(&TokenKind::Ellipsis);
                let kind = match self.peek_kind() {
                    TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_) => MacroParamKind::CtValue,
                    TokenKind::HashIdent(_) => MacroParamKind::Expr,
                    TokenKind::Amp => {
                        self.bump();
                        MacroParamKind::Ref
                    }
                    _ => MacroParamKind::Normal,
                };
                let (n, _) = if matches!(
                    self.peek_kind(),
                    TokenKind::Comma | TokenKind::RParen | TokenKind::Semi | TokenKind::Eq
                ) {
                    (String::new(), self.prev_span())
                } else {
                    self.expect_any_ident("macro parameter name")
                };
                let n = if kind == MacroParamKind::CtValue {
                    format!("${n}")
                } else if kind == MacroParamKind::Expr {
                    format!("#{n}")
                } else {
                    n
                };
                (Some(ty), kind, n, is_vararg_typed)
            }
        }
    }

    fn parse_struct_decl(
        &mut self,
        is_union: bool,
        doc_contracts: Option<Box<DocContractSpec>>,
    ) -> StructDecl {
        if let Some(ref spec) = doc_contracts {
            self.validate_non_callable_contracts(spec, true);
        }
        let start = self.bump().span;
        let (name, name_span) =
            self.expect_type_decl_name(if is_union { "union" } else { "struct" });
        let mut generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let mut interfaces = Vec::new();
        if self.eat(&TokenKind::LParen) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                interfaces.push(self.parse_type());
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, "`)`");
        }
        if generic_params.is_empty() && *self.peek_kind() == TokenKind::Lt {
            generic_params = self.parse_optional_generic_params();
        }
        let attrs = self.parse_attributes();
        let members = self.parse_struct_members();
        let end = self.prev_span();
        StructDecl {
            name,
            name_span,
            is_union,
            generic_params,
            interfaces,
            attrs,
            doc_contracts,
            members,
            span: start.merge(end),
        }
    }

    /// A field or associated value is always a lower-case identifier.
    /// The lexer also uses Ident for the placeholder.
    fn expect_member_name(&mut self, msg: &str) -> String {
        let token = self.peek_kind();
        if token.is_primitive_type() {
            let span = self.bump().span;
            self.err(span, msg);
            return self.source_text(span.start, span.end);
        }
        if token.as_ident_str().is_some() && !matches!(token, TokenKind::Ident(name) if name != "_")
        {
            self.err(self.peek().span, msg);
        }
        self.expect_any_ident("member name").0
    }

    fn parse_struct_members(&mut self) -> Vec<StructMember> {
        if *self.peek_kind() != TokenKind::LBrace {
            self.expect(&TokenKind::LBrace, "`{`");
            return Vec::new();
        }
        self.bump();
        let mut members = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            self.eat_member_docs_no_constraints();
            if *self.peek_kind() == TokenKind::RBrace {
                break;
            }
            let before = self.pos;
            let mstart = self.peek().span;
            if *self.peek_kind() == TokenKind::Struct || *self.peek_kind() == TokenKind::Union {
                let sub_union = *self.peek_kind() == TokenKind::Union;
                self.bump();
                let name = if matches!(
                    self.peek_kind(),
                    TokenKind::Ident(_) | TokenKind::TypeIdent(_) | TokenKind::ConstIdent(_)
                ) {
                    Some(self.expect_member_name("The name of an inner struct or union must be a name starting with a lowercase letter."))
                } else {
                    None
                };
                let sub_attrs = self.parse_attributes();
                let sub_members = self.parse_struct_members();
                let end = self.prev_span();
                members.push(StructMember::AnonSub {
                    is_union: sub_union,
                    name,
                    members: sub_members,
                    attrs: sub_attrs,
                    span: mstart.merge(end),
                });
                continue;
            }
            if self.eat(&TokenKind::Bitstruct) {
                let name =
                    if matches!(
                        self.peek_kind(),
                        TokenKind::Ident(_) | TokenKind::TypeIdent(_) | TokenKind::ConstIdent(_)
                    ) {
                        Some(self.expect_member_name(
                            "Expected a field name with an initial lower case.",
                        ))
                    } else {
                        None
                    };
                self.expect(&TokenKind::Colon, "`:`");
                let backing = self.parse_type();
                let battrs = self.parse_attributes();
                let fields = self.parse_bitstruct_fields();
                let end = self.prev_span();
                members.push(StructMember::BitstructInline {
                    name,
                    backing,
                    fields,
                    attrs: battrs,
                    span: mstart.merge(end),
                });
                continue;
            }
            let is_inline = self.eat(&TokenKind::Inline);
            let ty = self.parse_type();
            let name_span = self.peek().span;
            let mut names = Vec::new();
            loop {
                let msg =
                    if !names.is_empty() && matches!(self.peek_kind(), TokenKind::TypeIdent(_)) {
                        "Did you accidentally use ',' rather than ';' between your declarations?"
                    } else {
                        "A valid member name was expected here."
                    };
                names.push(self.expect_member_name(msg));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let attrs = self.parse_attributes();
            let end = self.expect(&TokenKind::Semi, "`;`");
            members.push(StructMember::Field {
                ty,
                name_span,
                names,
                is_inline,
                attrs,
                span: mstart.merge(end),
            });
            if self.pos == before {
                self.bump();
            }
        }
        self.expect(&TokenKind::RBrace, "`}`");
        members
    }

    fn parse_enum_decl(&mut self, is_constset: bool) -> EnumDecl {
        let start = self.bump().span; // `enum`, `constdef`, or `constset`
        let (name, _) = self.expect_type_decl_name(if is_constset { "constset" } else { "enum" });
        let mut interfaces = Vec::new();
        if self.eat(&TokenKind::LParen) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                interfaces.push(self.parse_type());
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, "`)`");
        }
        let mut backing = None;
        let mut is_inline_backing = false;
        let mut assoc_params = Vec::new();
        if self.eat(&TokenKind::Colon) {
            if self.eat(&TokenKind::Inline) {
                is_inline_backing = true;
            }
            if self.eat(&TokenKind::Const) {
                // `enum Foo : const int`
            }
            if *self.peek_kind() != TokenKind::LParen && *self.peek_kind() != TokenKind::LBrace {
                backing = Some(self.parse_type());
            }
            if self.eat(&TokenKind::LParen) {
                while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                    let pty = self.parse_type();
                    let pname = self
                        .expect_member_name("Expected a name starting with a lower-case letter.");
                    assoc_params.push((pty, pname));
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen, "`)`");
            }
        }
        let attrs = self.parse_attributes();
        let mut variants = Vec::new();
        let end = if self.eat(&TokenKind::LBrace) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                self.eat_member_docs_no_constraints();
                if *self.peek_kind() == TokenKind::RBrace {
                    break;
                }
                let vstart = self.peek().span;
                let (vname, _) = self.expect_constant_decl_name("enum constant");
                let vattrs = self.parse_attributes();
                for va in &vattrs {
                    if matches!(va.name.as_str(), "local" | "private" | "public") {
                        self.err(va.span, format!("'@{}' cannot be used here.", va.name));
                    }
                }
                let mut value = None;
                let mut assoc_values = Vec::new();
                if self.eat(&TokenKind::Eq) {
                    if !assoc_params.is_empty() && self.eat(&TokenKind::LBrace) {
                        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                            assoc_values.push(self.parse_expr());
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                        self.expect(&TokenKind::RBrace, "`}`");
                    } else if !assoc_params.is_empty() {
                        assoc_values.push(self.parse_expr());
                    } else {
                        value = Some(self.parse_expr());
                    }
                } else if self.eat(&TokenKind::LBrace) {
                    while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                        assoc_values.push(self.parse_expr());
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RBrace, "`}`");
                } else if self.eat(&TokenKind::LParen) {
                    while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                        assoc_values.push(self.parse_expr());
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`");
                }
                let vend = self.prev_span();
                variants.push(EnumVariant {
                    name: vname,
                    attrs: vattrs,
                    value,
                    assoc_values,
                    span: vstart.merge(vend),
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBrace, "`}`")
        } else {
            self.expect(&TokenKind::LBrace, "`{`")
        };
        if !is_constset && variants.is_empty() {
            self.err(end, "An enum must have at least one value.");
        }
        EnumDecl {
            name,
            is_constset,
            is_inline_backing,
            interfaces,
            backing,
            assoc_params,
            attrs,
            variants,
            span: start.merge(end),
        }
    }

    fn parse_bitstruct_decl(&mut self) -> BitstructDecl {
        let start = self.expect(&TokenKind::Bitstruct, "`bitstruct`");
        let (name, name_span) = self.expect_type_decl_name("bitstruct");
        let mut interfaces = Vec::new();
        if self.eat(&TokenKind::LParen) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                interfaces.push(self.parse_type());
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, "`)`");
        }
        self.expect(&TokenKind::Colon, "`:`");
        let backing = self.parse_type();
        let attrs = self.parse_attributes();
        let fields = self.parse_bitstruct_fields();
        let end = self.prev_span();
        BitstructDecl {
            name,
            name_span,
            interfaces,
            backing,
            attrs,
            fields,
            span: start.merge(end),
        }
    }

    fn parse_bitstruct_fields(&mut self) -> Vec<BitstructField> {
        if *self.peek_kind() != TokenKind::LBrace {
            self.expect(&TokenKind::LBrace, "`{`");
            return Vec::new();
        }
        self.bump();
        let mut fields = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            self.eat_member_docs_no_constraints();
            if *self.peek_kind() == TokenKind::RBrace {
                break;
            }
            let before = self.pos;
            let fstart = self.peek().span;
            let ty = self.parse_type();
            let fname =
                self.expect_member_name("Expected a field name with an initial lower case.");
            let (bit_lo, bit_hi) = if self.eat(&TokenKind::Colon) {
                let lo = self.parse_expr();
                let hi = if self.eat(&TokenKind::DotDot) {
                    Some(self.parse_expr())
                } else {
                    None
                };
                (Some(lo), hi)
            } else {
                (None, None)
            };
            let fattrs = self.parse_attributes();
            let fend = self.expect(&TokenKind::Semi, "`;`");
            fields.push(BitstructField {
                ty,
                name: fname,
                bit_lo,
                bit_hi,
                attrs: fattrs,
                span: fstart.merge(fend),
            });
            if self.pos == before {
                self.bump();
            }
        }
        self.expect(&TokenKind::RBrace, "`}`");
        fields
    }

    fn parse_faultdef_decl(&mut self) -> FaultDefDecl {
        let start = self.bump().span; // `faultdef` or `excuse`
        let mut names = Vec::new();
        let mut seen = BTreeSet::new();
        let mut item_attrs = Vec::new();
        let mut attrs = Vec::new();
        let end = if self.eat(&TokenKind::LBrace) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                self.eat_member_docs_no_constraints();
                if *self.peek_kind() == TokenKind::RBrace {
                    break;
                }
                let (name, sp) = self.expect_constant_decl_name("fault");
                if !seen.insert(name.clone()) {
                    self.err(
                        sp,
                        format!("Fault `{name}` would shadow a previous declaration."),
                    );
                }
                let fattrs = self.parse_attributes();
                names.push((name, sp));
                item_attrs.push(fattrs);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let rb = self.expect(&TokenKind::RBrace, "`}`");
            attrs = self.parse_attributes();
            self.eat(&TokenKind::Semi);
            rb
        } else {
            loop {
                self.eat_member_docs_no_constraints();
                let (name, sp) = self.expect_constant_decl_name("fault");
                if !seen.insert(name.clone()) {
                    self.err(
                        sp,
                        format!("Fault `{name}` would shadow a previous declaration."),
                    );
                }
                let fattrs = self.parse_attributes();
                names.push((name, sp));
                item_attrs.push(fattrs);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            attrs.extend(self.parse_attributes());
            self.expect(&TokenKind::Semi, "`;`")
        };
        FaultDefDecl {
            names,
            item_attrs,
            attrs,
            span: start.merge(end),
        }
    }

    fn parse_alias_type_or_condition(&mut self) -> AliasTarget {
        let cond = self.parse_log_or();
        let lazy = self.eat(&TokenKind::CtTernary);
        if lazy || self.eat(&TokenKind::Question) {
            let then_ty = self.parse_type();
            self.expect(&TokenKind::Colon, "`:`");
            let else_ty = self.parse_type();
            AliasTarget::CondType {
                cond,
                lazy,
                then_ty,
                else_ty,
            }
        } else {
            AliasTarget::ConstType(cond)
        }
    }

    fn parse_alias_decl(&mut self, doc_contracts: Option<Box<DocContractSpec>>) -> AliasDecl {
        let start = self.expect(&TokenKind::Alias, "`alias`");
        let is_at = matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
        );
        let name_tok_kind = self.peek_kind().clone();
        let (raw_name, name_sp) = self.expect_any_ident("alias name");
        let name = if is_at {
            format!("@{raw_name}")
        } else {
            raw_name.clone()
        };
        let is_type_alias = !is_at
            && name
                .trim_start_matches('_')
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_uppercase())
            && !is_valid_const_name(&name);
        let generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let mut attrs = self.parse_attributes();
        self.expect(&TokenKind::Eq, "`=`");
        let target = if self.eat(&TokenKind::Module) {
            if !matches!(name_tok_kind, TokenKind::Ident(_)) {
                self.err(name_sp, "A (lower case) module name was expected here.");
            }
            let (path, _) = self.parse_module_path(true);
            AliasTarget::Module(path)
        } else if *self.peek_kind() == TokenKind::Fn || self.starts_type() {
            // A type may start an expression, e.g. Record::size == 4 ? int : long.
            let saved = self.pos;
            let saved_errs = self.errors.len();
            let te = self.parse_type();
            if self.errors.len() == saved_errs
                && matches!(
                    self.peek_kind(),
                    TokenKind::Semi | TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_)
                )
            {
                AliasTarget::Type(te)
            } else {
                self.pos = saved;
                self.errors.truncate(saved_errs);
                if is_type_alias {
                    self.parse_alias_type_or_condition()
                } else {
                    AliasTarget::Expr(self.parse_expr())
                }
            }
        } else if is_type_alias {
            self.parse_alias_type_or_condition()
        } else {
            let saved = self.pos;
            let saved_errs = self.errors.len();
            let (path, _) = self.parse_path();
            let mut generic_args = Vec::new();
            if *self.peek_kind() == TokenKind::LBrace && self.looks_like_generic_args() {
                generic_args = self.parse_generic_args().0;
            }
            if self.errors.len() == saved_errs
                && matches!(
                    self.peek_kind(),
                    TokenKind::Semi | TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_)
                )
            {
                AliasTarget::Path { path, generic_args }
            } else {
                self.pos = saved;
                self.errors.truncate(saved_errs);
                AliasTarget::Expr(self.parse_expr())
            }
        };
        attrs.extend(self.parse_attributes());
        if matches!(target, AliasTarget::Module(_))
            && (!attrs.is_empty() || !generic_params.is_empty())
        {
            self.err(
                start,
                "Module aliases cannot have attributes or generic parameters.",
            );
        }
        if let Some(ref spec) = doc_contracts {
            let is_fn_type_alias = matches!(
                target,
                AliasTarget::Type(TypeExpr {
                    kind: TypeExprKind::FnPtr { .. },
                    ..
                })
            );
            if !is_fn_type_alias {
                self.validate_non_callable_contracts(spec, true);
            }
        }
        let end = self.expect(&TokenKind::Semi, "`;`");
        AliasDecl {
            name,
            generic_params,
            target,
            attrs,
            doc_contracts,
            span: start.merge(end),
        }
    }

    fn parse_typedef_decl(&mut self) -> TypedefDecl {
        let start = self.expect(&TokenKind::Typedef, "`typedef`");
        let (name, _) = self.expect_type_decl_name("distinct type");
        let mut generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let mut interfaces = Vec::new();
        if self.eat(&TokenKind::LParen) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                interfaces.push(self.parse_type());
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, "`)`");
        }
        if generic_params.is_empty() && *self.peek_kind() == TokenKind::Lt {
            generic_params = self.parse_optional_generic_params();
        }
        let mut attrs = self.parse_attributes();
        self.expect(&TokenKind::Eq, "`=`");
        let is_inline = self.eat(&TokenKind::Inline);
        let target = self.parse_type();
        let trailing_attrs = self.parse_attributes();
        for ta in &trailing_attrs {
            if ta.name != "align" {
                self.err(
                    ta.span,
                    "Expected only '@align' attribute after typedef target type.",
                );
            }
        }
        attrs.extend(trailing_attrs);
        let end = self.expect(&TokenKind::Semi, "`;`");
        TypedefDecl {
            name,
            generic_params,
            interfaces,
            is_inline,
            target,
            attrs,
            span: start.merge(end),
        }
    }

    fn parse_interface_decl(&mut self) -> InterfaceDecl {
        let start = self.expect(&TokenKind::Interface, "`interface`");
        let (name, _) = self.expect_type_decl_name("interface");
        let generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let mut parents = Vec::new();
        if self.eat(&TokenKind::Colon) {
            loop {
                parents.push(self.parse_type());
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        let attrs = self.parse_attributes();
        let mut methods: Vec<FnDecl> = Vec::new();
        let mut seen_methods = BTreeSet::new();
        let end = if self.eat(&TokenKind::LBrace) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                let before = self.pos;
                let (doc_opt, ref_params) = self.take_doc_contracts();
                if *self.peek_kind() == TokenKind::RBrace {
                    break;
                }
                let m = self.parse_fn_decl(false, doc_opt, ref_params, true);
                if m.body.is_some() {
                    self.err(m.span, "An interface method cannot have a body.");
                }
                if matches!(m.name.as_str(), "type" | "ptr") {
                    self.err(
                        m.span,
                        format!(
                            "Interface method `{}` would shadow the built-in property '.{}'.",
                            m.name, m.name
                        ),
                    );
                }
                if !seen_methods.insert(m.name.clone()) {
                    self.err(
                        m.span,
                        format!("Duplicate definition of method `{}`.", m.name),
                    );
                }
                methods.push(m);
                if self.pos == before {
                    self.bump();
                }
            }
            self.expect(&TokenKind::RBrace, "`}`")
        } else {
            self.expect(&TokenKind::LBrace, "`{`")
        };
        InterfaceDecl {
            name,
            generic_params,
            parents,
            methods,
            attrs,
            span: start.merge(end),
        }
    }

    fn parse_const_decl(&mut self) -> ConstDecl {
        let start = self.expect(&TokenKind::Const, "`const`");
        let (ty, name, nsp) = if matches!(self.peek_kind(), TokenKind::ConstIdent(_))
            && matches!(
                self.peek_at(1),
                TokenKind::Eq | TokenKind::AtIdent(_) | TokenKind::Lt
            ) {
            let (n, sp) = self.expect_any_ident("constant name");
            (None, n, sp)
        } else {
            let t = self.parse_type();
            let (n, sp) = self.expect_any_ident("constant name");
            (Some(t), n, sp)
        };
        if !is_valid_const_name(&name) {
            self.err(nsp, "Constant names must be all uppercase.");
        }
        let mut generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let mut attrs = self.parse_attributes();
        if generic_params.is_empty() && *self.peek_kind() == TokenKind::Lt {
            generic_params = self.parse_optional_generic_params();
        }
        self.expect(&TokenKind::Eq, "`=`");
        let value = self.parse_expr();
        attrs.extend(self.parse_attributes());
        let end = self.expect(&TokenKind::Semi, "`;`");
        ConstDecl {
            ty,
            name,
            name_span: nsp,
            generic_params,
            value,
            attrs,
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_global_var_decls(&mut self, is_extern: bool) -> Vec<VarDecl> {
        let start = self.peek().span;
        let mut is_static = false;
        let mut is_tlocal = false;
        let mut is_const = false;
        loop {
            if self.eat(&TokenKind::Static) {
                self.err(
                    self.prev_span(),
                    "'static' is only used on local variables, not globals.",
                );
                is_static = true;
            } else if self.eat(&TokenKind::Tlocal) {
                is_tlocal = true;
            } else if self.eat(&TokenKind::Const) {
                is_const = true;
            } else {
                break;
            }
        }
        let ty = self.parse_type();
        let mut decls = Vec::new();
        loop {
            let dstart = if decls.is_empty() {
                start
            } else {
                self.peek().span
            };
            let (name, nsp) = self.expect_variable_name(true);
            if is_const && !is_valid_const_name(&name) {
                self.err(nsp, "Constant names must be all uppercase.");
            }
            let mut attrs = self.parse_attributes();
            let init = if self.eat(&TokenKind::Eq) {
                Some(self.parse_expr())
            } else {
                None
            };
            attrs.extend(self.parse_attributes());
            let no_init = attrs.iter().any(|a| a.name == "noinit");
            if is_extern && init.is_some() {
                self.err(nsp, "Extern globals may not have initializers.");
            }
            if no_init && init.is_some() {
                self.err(nsp, "'@noinit' variables may not have initializers.");
            }
            let dend = self.prev_span();
            decls.push(VarDecl {
                name_span: nsp,
                ty: Some(ty.clone()),
                name,
                is_static,
                is_tlocal,
                is_extern,
                is_const,
                no_init,
                attrs,
                init,
                span: dstart.merge(dend),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::Semi, "`;`");
        self.finish_var_decls(&mut decls, true);
        if let Some(last) = decls.last_mut() {
            last.span = last.span.merge(end);
        }
        decls
    }

    /// A variable declaration can share a type and trailing attributes,
    /// but only a single declarator can have an initializer. The entries
    /// in a `for` header are separate declarations or expressions.
    pub(super) fn finish_var_decls(&mut self, decls: &mut [VarDecl], global: bool) {
        let Some((last, preceding)) = decls.split_last_mut() else {
            return;
        };
        if preceding.is_empty() {
            return;
        }
        for (i, decl) in preceding.iter().chain(core::iter::once(&*last)).enumerate() {
            if let Some(init) = &decl.init {
                let msg = match (global, i) {
                    (true, 0) => "Expected ';'",
                    (true, _) => "Initialization is not allowed with multiple declarations.",
                    (false, _) => "Multiple variable declarations cannot use initialization.",
                };
                self.err(init.span, msg);
                return;
            }
            if i < preceding.len()
                && let Some(attr) = decl.attrs.last()
            {
                self.err(
                    attr.span,
                    if global {
                        "Expected ';'"
                    } else {
                        "Multiple variable declarations must have attributes at the end."
                    },
                );
                return;
            }
        }
        if !last.attrs.is_empty() {
            for d in preceding {
                d.attrs.clone_from(&last.attrs);
                d.no_init = last.no_init;
            }
        }
    }

    fn parse_ct_if_top(&mut self) -> CtIfTop {
        let start = self.expect(&TokenKind::CtIf, "`$if`");
        let cond = self.parse_expr();
        self.expect(&TokenKind::Colon, "`:`");
        let mut then_decls = Vec::new();
        while !self.at_eof()
            && !self.depth_exceeded
            && !matches!(self.peek_kind(), TokenKind::CtElse | TokenKind::CtEndif)
        {
            let before = self.pos;
            let _ = self.parse_top_decls(&mut then_decls);
            if self.pos == before {
                self.bump();
            }
        }
        let mut else_decls = Vec::new();
        if self.eat(&TokenKind::CtElse) {
            self.eat(&TokenKind::Colon);
            while !self.at_eof() && !self.depth_exceeded && *self.peek_kind() != TokenKind::CtEndif
            {
                let before = self.pos;
                let _ = self.parse_top_decls(&mut else_decls);
                if self.pos == before {
                    self.bump();
                }
            }
        }
        let end = self.expect(&TokenKind::CtEndif, "`$endif`");
        CtIfTop {
            cond,
            then_decls,
            else_decls,
            span: start.merge(end),
        }
    }

    fn parse_ct_switch_top(&mut self) -> TopDecl {
        let start = self.expect(&TokenKind::CtSwitch, "`$switch`");
        let (expr, cases, default, end) = self.parse_ct_switch_branches(|p, out| {
            let before = p.pos;
            let _ = p.parse_top_decls(out);
            if p.pos == before {
                p.bump();
            }
        });
        TopDecl::CtSwitch {
            expr,
            cases,
            default,
            span: start.merge(end),
        }
    }

    fn parse_attrdef_into(&mut self, out: &mut Vec<TopDecl>) -> bool {
        let start = self.peek().span;
        self.bump(); // `attrdef` / `attrmacro`
        let name = match self.peek_kind().clone() {
            TokenKind::AtTypeIdent(s) => {
                self.bump();
                s
            }
            _ => {
                self.err(
                    self.peek().span,
                    "Expected an '@AttrName' (starting with '@' and an uppercase letter).",
                );
                while !self.at_eof() && !self.eat(&TokenKind::Semi) {
                    self.bump();
                }
                return true;
            }
        };
        let mut params = Vec::new();
        if self.eat(&TokenKind::LParen) {
            if *self.peek_kind() == TokenKind::RParen {
                self.err(self.peek().span, "At least one parameter was expected.");
            }
            while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                // Optional type before param name (`String name` or `name`)
                let first = self.peek_kind().clone();
                if matches!(
                    first,
                    TokenKind::Ident(_) | TokenKind::TypeIdent(_) | TokenKind::CtIdent(_)
                ) {
                    let s1 = match first {
                        TokenKind::Ident(s) | TokenKind::TypeIdent(s) | TokenKind::CtIdent(s) => s,
                        _ => unreachable!(),
                    };
                    self.bump();
                    if let TokenKind::Ident(s2) | TokenKind::CtIdent(s2) = self.peek_kind().clone()
                    {
                        self.bump();
                        params.push(s2);
                    } else {
                        params.push(s1);
                    }
                } else {
                    self.bump();
                }
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen, "`)`");
        }
        let _decl_attrs = self.parse_attributes();
        let mut body = Vec::new();
        if self.eat(&TokenKind::Eq) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::Semi {
                if matches!(
                    self.peek_kind(),
                    TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
                ) {
                    let attrs = self.parse_attributes();
                    body.extend(attrs);
                    let _ = self.eat(&TokenKind::Comma);
                } else {
                    self.err(
                        self.peek().span,
                        "Expected an attribute in `attrmacro` body.",
                    );
                    self.bump();
                }
            }
            if body.is_empty() {
                self.err(self.peek().span, "Expected a list of attributes.");
            }
        }
        let end = self.expect(&TokenKind::Semi, "`;`");
        out.push(TopDecl::AttrDef(AttrDefDecl {
            name,
            params,
            body,
            span: start.merge(end),
        }));
        true
    }
}

pub(crate) fn rewrite_contract_return(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len() + 8);
    let mut chars = src.char_indices().peekable();
    let mut in_str = false;
    let mut in_char = false;
    let mut in_raw = false;
    while let Some((i, ch)) = chars.next() {
        if in_raw {
            out.push(ch);
            if ch == '`' {
                if chars.peek().is_some_and(|&(_, next)| next == '`') {
                    if let Some((_, esc)) = chars.next() {
                        out.push(esc);
                    }
                } else {
                    in_raw = false;
                }
            }
            continue;
        }
        if in_str {
            out.push(ch);
            if ch == '\\' {
                if let Some((_, esc)) = chars.next() {
                    out.push(esc);
                }
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        if in_char {
            out.push(ch);
            if ch == '\\' {
                if let Some((_, esc)) = chars.next() {
                    out.push(esc);
                }
            } else if ch == '\'' {
                in_char = false;
            }
            continue;
        }
        if ch == '"' {
            in_str = true;
            out.push(ch);
            continue;
        }
        if ch == '\'' {
            in_char = true;
            out.push(ch);
            continue;
        }
        if ch == '`' {
            in_raw = true;
            out.push(ch);
            continue;
        }
        if ch == 'r' && src[i..].starts_with("return") {
            let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let next_ok = i + 6 >= bytes.len()
                || !(bytes[i + 6].is_ascii_alphanumeric() || bytes[i + 6] == b'_');
            if prev_ok && next_ok {
                out.push_str("__c3_ret_val");
                for _ in 0..5 {
                    chars.next();
                }
                continue;
            }
        }
        out.push(ch);
    }
    out
}
