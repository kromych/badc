//! Top-level declaration parsing for the C3 frontend.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::c3c::ast::{
    AliasDecl, AliasTarget, AttrDefDecl, BitstructDecl, BitstructField, ConstDecl, ContractClause,
    CtIfTop, EnumDecl, EnumVariant, FaultDefDecl, FnBody, FnDecl, InterfaceDecl, MacroDecl,
    MacroParam, MacroParamKind, Param, StructDecl, StructMember, TopDecl, TypeExpr, TypeExprKind,
    TypedefDecl, VarDecl,
};
use crate::c3c::span::Span;
use crate::c3c::token::TokenKind;

impl Parser {
    pub(crate) fn parse_top_decls(&mut self, out: &mut Vec<TopDecl>) -> bool {
        let mut contracts = Vec::new();
        let mut ref_params = Vec::new();
        while let TokenKind::DocComment(body) = self.peek_kind().clone() {
            let sp = self.bump().span;
            self.parse_doc_contracts(&body, sp, &mut contracts, &mut ref_params);
        }
        let single = match self.peek_kind() {
            TokenKind::Extern => {
                self.bump(); // `extern`
                if *self.peek_kind() == TokenKind::Fn {
                    Some(TopDecl::Fn(self.parse_fn_decl(true, contracts, ref_params)))
                } else {
                    for gv in self.parse_global_var_decls(true) {
                        out.push(TopDecl::GlobalVar(gv));
                    }
                    return true;
                }
            }
            TokenKind::Fn => Some(TopDecl::Fn(
                self.parse_fn_decl(false, contracts, ref_params),
            )),
            TokenKind::Macro => Some(TopDecl::Macro(self.parse_macro_decl(ref_params))),
            TokenKind::Struct => Some(TopDecl::Struct(self.parse_struct_decl(false))),
            TokenKind::Union => Some(TopDecl::Struct(self.parse_struct_decl(true))),
            TokenKind::Enum => Some(TopDecl::Enum(self.parse_enum_decl(false))),
            TokenKind::Bitstruct => Some(TopDecl::Bitstruct(self.parse_bitstruct_decl())),
            TokenKind::Faultdef => Some(TopDecl::FaultDef(self.parse_faultdef_decl())),
            TokenKind::Ident(s) if s == "excuse" => {
                Some(TopDecl::FaultDef(self.parse_faultdef_decl()))
            }
            TokenKind::Alias => Some(TopDecl::Alias(self.parse_alias_decl())),
            TokenKind::Typedef => Some(TopDecl::Typedef(self.parse_typedef_decl())),
            TokenKind::Interface => Some(TopDecl::Interface(self.parse_interface_decl())),
            TokenKind::Const => Some(TopDecl::Const(self.parse_const_decl())),
            TokenKind::Constdef | TokenKind::Constset => {
                Some(TopDecl::Enum(self.parse_enum_decl(true)))
            }
            TokenKind::Attrdef => self.parse_attrdef().map(TopDecl::AttrDef),
            TokenKind::Ident(s) if s == "attrmacro" => self.parse_attrdef().map(TopDecl::AttrDef),
            TokenKind::CtIf => Some(TopDecl::CtIf(self.parse_ct_if_top())),
            TokenKind::CtSwitch => Some(self.parse_ct_switch_top()),
            TokenKind::CtError => {
                let start = self.bump().span;
                let msg = self.parse_expr();
                let end = self.expect(&TokenKind::Semi, "`;`");
                Some(TopDecl::CtError {
                    msg,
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
                let msg = if self.eat(&TokenKind::Comma) || self.eat(&TokenKind::Colon) {
                    Some(self.parse_expr())
                } else {
                    None
                };
                let end = self.expect(&TokenKind::Semi, "`;`");
                Some(TopDecl::CtAssert {
                    cond,
                    msg,
                    span: start.merge(end),
                })
            }
            TokenKind::Tlocal | TokenKind::Static => {
                for gv in self.parse_global_var_decls(false) {
                    out.push(TopDecl::GlobalVar(gv));
                }
                return true;
            }
            _ if self.looks_like_var_decl() => {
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

    fn parse_doc_contracts(
        &mut self,
        body: &str,
        span: Span,
        out: &mut Vec<ContractClause>,
        ref_params: &mut Vec<String>,
    ) {
        for raw_line in body.lines() {
            let line = raw_line.trim().trim_start_matches('*').trim();
            if let Some(p_rest) = line.strip_prefix("@param") {
                let p_rest = p_rest.trim();
                if let Some(after_lb) = p_rest.strip_prefix('[')
                    && let Some(rb) = after_lb.find(']')
                {
                    let mode = after_lb[..rb].trim();
                    if mode.starts_with('&') {
                        let tail = after_lb[rb + 1..].trim();
                        if let Some(pname) = tail
                            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                            .next()
                            && !pname.is_empty()
                        {
                            ref_params.push(String::from(pname));
                        }
                    }
                }
                continue;
            }
            let (is_ensure, rest) = if let Some(r) = line.strip_prefix("@require") {
                (false, r.trim())
            } else if let Some(r) = line.strip_prefix("@ensure") {
                (true, r.trim())
            } else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            // Optional leading `[param]` scope prefix on `@require [value] cond : "msg"`.
            let rest = if let Some(after_lb) = rest.strip_prefix('[')
                && let Some(rb) = after_lb.find(']')
            {
                after_lb[rb + 1..].trim()
            } else {
                rest
            };
            if rest.is_empty() {
                continue;
            }
            // Split optional trailing `: "message"` outside parens/quotes.
            let (cond_raw, msg) = split_contract_msg(rest);
            // Allow C3 `@ensure return >= 0` by rewriting standalone `return` -> `__c3_ret_val`.
            let cond_src = if is_ensure {
                rewrite_contract_return(cond_raw)
            } else {
                String::from(cond_raw)
            };
            let Ok(toks) = crate::c3c::lexer::lex(&cond_src) else {
                self.err(span, format!("invalid syntax in contract `{cond_raw}`"));
                continue;
            };
            let mut sub = Parser::new(toks);
            let mut exprs = Vec::new();
            while !sub.at_eof() {
                exprs.push(sub.parse_expr());
                if !sub.eat(&TokenKind::Comma) {
                    break;
                }
            }
            if sub.errors.is_empty() && sub.at_eof() && !exprs.is_empty() {
                for cond in exprs {
                    let s0 = (cond.span.start as usize).min(cond_src.len());
                    let s1 = (cond.span.end as usize).min(cond_src.len());
                    let raw_piece = if s0 < s1 {
                        cond_src[s0..s1].trim()
                    } else {
                        cond_raw.trim()
                    };
                    let cond_text = if is_ensure {
                        raw_piece.replace("__c3_ret_val", "return")
                    } else {
                        String::from(raw_piece)
                    };
                    out.push(ContractClause {
                        is_ensure,
                        cond,
                        cond_text,
                        msg: msg.clone(),
                        span,
                    });
                }
            } else {
                self.err(span, format!("invalid expression in contract `{cond_raw}`"));
            }
        }
    }

    pub(crate) fn parse_fn_decl(
        &mut self,
        is_extern: bool,
        contracts: Vec<ContractClause>,
        ref_params: Vec<String>,
    ) -> FnDecl {
        let start = self.expect(&TokenKind::Fn, "`fn`");
        let ret = self.parse_type();
        let (receiver_type, name) = self.parse_fn_name_and_receiver();
        let mut generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let (params, is_variadic) = self.parse_param_list();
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
                crate::c3c::ast::ExprKind::Call {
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
        let end = self.prev_span();
        FnDecl {
            is_extern,
            ret,
            receiver_type,
            name,
            generic_params,
            params,
            is_variadic,
            attrs,
            contracts,
            ref_params,
            body,
            span: start.merge(end),
        }
    }

    fn parse_fn_name_and_receiver(&mut self) -> (Option<TypeExpr>, String) {
        // Method syntax: `Type.method_name` (e.g., `Point.len`, `int[].sum`, `List{int}.push`).
        if self.looks_like_method_receiver() {
            let recv = self.parse_type();
            self.expect(&TokenKind::Dot, "`.`");
            let (name, _) = self.expect_any_ident("method name");
            (Some(recv), name)
        } else {
            let (name, _) = self.expect_any_ident("function name");
            (None, name)
        }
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
                        kind: TypeExprKind::Prim(crate::c3c::ast::PrimType::Any),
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

    fn parse_macro_decl(&mut self, ref_params: Vec<String>) -> MacroDecl {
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
        let (receiver_type, name) = if self.looks_like_method_receiver() {
            let recv = self.parse_type();
            self.expect(&TokenKind::Dot, "`.`");
            let is_at = matches!(self.peek_kind(), TokenKind::AtIdent(_));
            let (n, _) = self.expect_any_ident("macro name");
            (Some(recv), if is_at { format!("@{n}") } else { n })
        } else {
            let is_at = matches!(self.peek_kind(), TokenKind::AtIdent(_));
            let (n, _) = self.expect_any_ident("macro name");
            (None, if is_at { format!("@{n}") } else { n })
        };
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
                is_variadic = true;
                if self.eat(&TokenKind::Comma) || *self.peek_kind() == TokenKind::Semi {
                    continue;
                }
                break;
            }
            if matches!(
                self.peek_kind(),
                TokenKind::Ident(_) | TokenKind::CtIdent(_) | TokenKind::HashIdent(_)
            ) && *self.peek_at(1) == TokenKind::Ellipsis
            {
                let pstart = self.peek().span;
                let (pname, _) = self.expect_any_ident("variadic macro parameter");
                let pend = self.bump().span; // `...`
                is_variadic = true;
                params.push(MacroParam {
                    ty: None,
                    name: pname,
                    kind: MacroParamKind::Normal,
                    is_vararg_typed: true,
                    is_kw_only: false,
                    is_optional_ellipsis: false,
                    default: None,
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
                            let (bty, bp) = self.parse_body_param_item();
                            body_param_types.push(bty);
                            bparams.push(bp);
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                        self.expect(&TokenKind::RParen, "`)`");
                    }
                    body_param = Some(bparams);
                }
                break;
            }
            let pstart = self.peek().span;
            let (ty, kind, pname, param_vararg) = self.parse_macro_param();
            let trailing_vararg = self.eat(&TokenKind::Ellipsis);
            let is_vararg_typed = param_vararg || trailing_vararg;
            if is_vararg_typed {
                is_variadic = true;
            }
            let (default, is_optional_ellipsis) = if self.eat(&TokenKind::Eq) {
                if self.eat(&TokenKind::Ellipsis) {
                    (None, true)
                } else {
                    (Some(self.parse_expr()), false)
                }
            } else {
                (None, false)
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
                span: pstart.merge(pend),
            });
            if !self.eat(&TokenKind::Comma) && *self.peek_kind() != TokenKind::Semi {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`");
        if generic_params.is_empty() && *self.peek_kind() == TokenKind::Lt {
            generic_params = self.parse_optional_generic_params();
        }
        let attrs = self.parse_attributes();
        let body = if self.eat(&TokenKind::Implies) {
            let e = self.parse_expr();
            if matches!(
                e.kind,
                crate::c3c::ast::ExprKind::Call {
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
            body,
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_body_param_item(&mut self) -> (Option<TypeExpr>, String) {
        if self.eat(&TokenKind::Amp) {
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
        let _by_ref = self.eat(&TokenKind::Amp);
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
        matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::Ident(_)
        ) && matches!(self.peek_at(1), TokenKind::LParen | TokenKind::Lt)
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

    fn parse_struct_decl(&mut self, is_union: bool) -> StructDecl {
        let start = self.bump().span;
        let (name, _) = self.expect_any_ident("struct name");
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
            is_union,
            generic_params,
            interfaces,
            attrs,
            members,
            span: start.merge(end),
        }
    }

    fn parse_struct_members(&mut self) -> Vec<StructMember> {
        if *self.peek_kind() != TokenKind::LBrace {
            self.expect(&TokenKind::LBrace, "`{`");
            return Vec::new();
        }
        self.bump();
        let mut members = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            while matches!(self.peek_kind(), TokenKind::DocComment(_)) {
                self.bump();
            }
            if *self.peek_kind() == TokenKind::RBrace {
                break;
            }
            let before = self.pos;
            let mstart = self.peek().span;
            if *self.peek_kind() == TokenKind::Struct || *self.peek_kind() == TokenKind::Union {
                let sub_union = *self.peek_kind() == TokenKind::Union;
                self.bump();
                let name = if matches!(self.peek_kind(), TokenKind::Ident(_)) {
                    Some(self.expect_any_ident("member name").0)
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
                let name = if matches!(self.peek_kind(), TokenKind::Ident(_)) {
                    Some(self.expect_any_ident("bitstruct member name").0)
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
            let mut names = Vec::new();
            loop {
                let (fname, _) = self.expect_any_ident("field name");
                names.push(fname);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let attrs = self.parse_attributes();
            let end = self.expect(&TokenKind::Semi, "`;`");
            members.push(StructMember::Field {
                ty,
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
        let (name, _) = self.expect_any_ident("enum name");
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
                    let (pname, _) = self.expect_any_ident("associated value name");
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
                while matches!(self.peek_kind(), TokenKind::DocComment(_)) {
                    self.bump();
                }
                if *self.peek_kind() == TokenKind::RBrace {
                    break;
                }
                let vstart = self.peek().span;
                let (vname, _) = self.expect_any_ident("enum variant");
                let _vattrs = self.parse_attributes();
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
        let (name, _) = self.expect_any_ident("bitstruct name");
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
            while matches!(self.peek_kind(), TokenKind::DocComment(_)) {
                self.bump();
            }
            if *self.peek_kind() == TokenKind::RBrace {
                break;
            }
            let before = self.pos;
            let fstart = self.peek().span;
            let ty = self.parse_type();
            let (fname, _) = self.expect_any_ident("bitstruct field");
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
        let mut item_attrs = Vec::new();
        let mut attrs = Vec::new();
        let end = if self.eat(&TokenKind::LBrace) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                while matches!(self.peek_kind(), TokenKind::DocComment(_)) {
                    self.bump();
                }
                if *self.peek_kind() == TokenKind::RBrace {
                    break;
                }
                let (name, sp) = self.expect_any_ident("fault name");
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
                let (name, sp) = self.expect_any_ident("fault name");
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

    fn parse_alias_decl(&mut self) -> AliasDecl {
        let start = self.expect(&TokenKind::Alias, "`alias`");
        let is_at = matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
        );
        let (raw_name, _) = self.expect_any_ident("alias name");
        let name = if is_at {
            format!("@{raw_name}")
        } else {
            raw_name
        };
        let is_type_alias = !is_at
            && name
                .trim_start_matches('_')
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_uppercase());
        let generic_params = if *self.peek_kind() == TokenKind::Lt {
            self.parse_optional_generic_params()
        } else {
            Vec::new()
        };
        let mut attrs = self.parse_attributes();
        self.expect(&TokenKind::Eq, "`=`");
        let target = if self.eat(&TokenKind::Module) {
            let (path, _) = self.parse_path();
            AliasTarget::Path {
                path,
                generic_args: Vec::new(),
            }
        } else if is_type_alias {
            if *self.peek_kind() == TokenKind::Fn || self.starts_type() {
                AliasTarget::Type(self.parse_type())
            } else {
                let cond = self.parse_log_or();
                if self.eat(&TokenKind::Question) || self.eat(&TokenKind::CtTernary) {
                    let then_ty = self.parse_type();
                    self.expect(&TokenKind::Colon, "`:`");
                    let else_ty = self.parse_type();
                    AliasTarget::CondType {
                        cond,
                        then_ty,
                        else_ty,
                    }
                } else {
                    AliasTarget::ConstType(cond)
                }
            }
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
        let end = self.expect(&TokenKind::Semi, "`;`");
        AliasDecl {
            name,
            generic_params,
            target,
            attrs,
            span: start.merge(end),
        }
    }

    fn parse_typedef_decl(&mut self) -> TypedefDecl {
        let start = self.expect(&TokenKind::Typedef, "`typedef`");
        let (name, _) = self.expect_any_ident("typedef name");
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
        attrs.extend(self.parse_attributes());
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
        let (name, _) = self.expect_any_ident("interface name");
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
        let mut methods = Vec::new();
        let end = if self.eat(&TokenKind::LBrace) {
            while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
                let before = self.pos;
                let mut contracts = Vec::new();
                let mut ref_params = Vec::new();
                while let TokenKind::DocComment(body) = self.peek_kind().clone() {
                    let sp = self.bump().span;
                    self.parse_doc_contracts(&body, sp, &mut contracts, &mut ref_params);
                }
                if *self.peek_kind() == TokenKind::RBrace {
                    break;
                }
                methods.push(self.parse_fn_decl(false, contracts, ref_params));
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
        let (ty, name) = if matches!(self.peek_kind(), TokenKind::ConstIdent(_))
            && matches!(
                self.peek_at(1),
                TokenKind::Eq | TokenKind::AtIdent(_) | TokenKind::Lt
            ) {
            let (n, _) = self.expect_any_ident("constant name");
            (None, n)
        } else {
            let t = self.parse_type();
            let (n, _) = self.expect_any_ident("constant name");
            (Some(t), n)
        };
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
            let (name, _) = self.expect_any_ident("variable name");
            let mut attrs = self.parse_attributes();
            let init = if self.eat(&TokenKind::Eq) {
                Some(self.parse_expr())
            } else {
                None
            };
            attrs.extend(self.parse_attributes());
            let no_init = attrs.iter().any(|a| a.name == "noinit");
            let dend = self.prev_span();
            decls.push(VarDecl {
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
        if decls.len() > 1 {
            let shared_attrs = decls
                .last()
                .filter(|d| d.init.is_none() && !d.attrs.is_empty())
                .map(|d| d.attrs.clone());
            if let Some(shared) = shared_attrs {
                let last_idx = decls.len() - 1;
                for d in &mut decls[..last_idx] {
                    if d.init.is_none() && d.attrs.is_empty() {
                        d.attrs = shared.clone();
                        d.no_init = d.attrs.iter().any(|a| a.name == "noinit");
                    }
                }
            }
        }
        if let Some(last) = decls.last_mut() {
            last.span = last.span.merge(end);
        }
        decls
    }

    fn parse_ct_if_top(&mut self) -> CtIfTop {
        let start = self.expect(&TokenKind::CtIf, "`$if`");
        let cond = self.parse_expr();
        self.expect(&TokenKind::Colon, "`:`");
        let mut then_decls = Vec::new();
        while !self.at_eof() && !matches!(self.peek_kind(), TokenKind::CtElse | TokenKind::CtEndif)
        {
            let before = self.pos;
            if !self.parse_top_decls(&mut then_decls) && self.pos == before {
                self.bump();
            }
        }
        let mut else_decls = Vec::new();
        if self.eat(&TokenKind::CtElse) {
            self.eat(&TokenKind::Colon);
            while !self.at_eof() && *self.peek_kind() != TokenKind::CtEndif {
                let before = self.pos;
                if !self.parse_top_decls(&mut else_decls) && self.pos == before {
                    self.bump();
                }
            }
        }
        let end = self.expect(&TokenKind::CtEndif, "`$endif`");
        let _ = TypeExpr {
            kind: TypeExprKind::Prim(crate::c3c::ast::PrimType::Void),
            span: Span::DUMMY,
        };
        CtIfTop {
            cond,
            then_decls,
            else_decls,
            span: start.merge(end),
        }
    }

    fn parse_ct_switch_top(&mut self) -> TopDecl {
        let start = self.expect(&TokenKind::CtSwitch, "`$switch`");
        let expr = if *self.peek_kind() == TokenKind::Colon {
            None
        } else {
            Some(self.parse_expr())
        };
        self.eat(&TokenKind::Colon);
        let mut cases = Vec::new();
        let mut default = Vec::new();
        let mut fallthrough_to_default: Vec<Vec<crate::c3c::ast::CasePattern>> = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::CtEndswitch {
            if self.eat(&TokenKind::CtCase) {
                let mut pats = Vec::new();
                loop {
                    loop {
                        let e1 = self.parse_expr();
                        if self.eat(&TokenKind::DotDot) {
                            let e2 = self.parse_expr();
                            pats.push(crate::c3c::ast::CasePattern::Range(e1, e2));
                        } else {
                            pats.push(crate::c3c::ast::CasePattern::Single(e1));
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.eat(&TokenKind::Colon);
                    if !self.eat(&TokenKind::CtCase) {
                        break;
                    }
                }
                let mut decls = Vec::new();
                while !self.at_eof()
                    && !matches!(
                        self.peek_kind(),
                        TokenKind::CtCase | TokenKind::CtDefault | TokenKind::CtEndswitch
                    )
                {
                    let before = self.pos;
                    if !self.parse_top_decls(&mut decls) && self.pos == before {
                        self.bump();
                    }
                }
                if decls.is_empty() && *self.peek_kind() == TokenKind::CtDefault {
                    fallthrough_to_default.push(pats);
                } else {
                    cases.push((pats, decls));
                }
            } else if self.eat(&TokenKind::CtDefault) {
                self.eat(&TokenKind::Colon);
                let mut def_decls = Vec::new();
                while !self.at_eof()
                    && !matches!(
                        self.peek_kind(),
                        TokenKind::CtCase | TokenKind::CtDefault | TokenKind::CtEndswitch
                    )
                {
                    let before = self.pos;
                    if !self.parse_top_decls(&mut def_decls) && self.pos == before {
                        self.bump();
                    }
                }
                for fpats in fallthrough_to_default.drain(..) {
                    cases.push((fpats, def_decls.clone()));
                }
                default.extend(def_decls);
            } else {
                self.bump();
            }
        }
        let end = self.expect(&TokenKind::CtEndswitch, "`$endswitch`");
        TopDecl::CtSwitch {
            expr,
            cases,
            default,
            span: start.merge(end),
        }
    }

    fn parse_attrdef(&mut self) -> Option<AttrDefDecl> {
        let start = self.peek().span;
        self.bump(); // `attrdef` / `attrmacro`
        let name = match self.peek_kind().clone() {
            TokenKind::AtIdent(s) | TokenKind::AtTypeIdent(s) | TokenKind::AtConstIdent(s) => {
                self.bump();
                s
            }
            TokenKind::Ident(s) | TokenKind::TypeIdent(s) | TokenKind::ConstIdent(s) => {
                self.bump();
                s
            }
            _ => {
                while !self.at_eof() && !self.eat(&TokenKind::Semi) {
                    self.bump();
                }
                return None;
            }
        };
        let mut params = Vec::new();
        if self.eat(&TokenKind::LParen) {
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
            let _ = self.eat(&TokenKind::RParen);
        }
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
                    self.bump();
                }
            }
        } else {
            while !self.at_eof() && *self.peek_kind() != TokenKind::Semi {
                self.bump();
            }
        }
        let end = self.prev_span();
        let _ = self.eat(&TokenKind::Semi);
        Some(AttrDefDecl {
            name,
            params,
            body,
            span: start.merge(end),
        })
    }
}

fn split_contract_msg(rest: &str) -> (&str, Option<String>) {
    let bytes = rest.as_bytes();
    let mut depth = 0i32;
    let mut ternary_depth = 0i32;
    let mut in_str = false;
    let mut in_char = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if in_char {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'\'' {
                in_char = false;
            }
        } else {
            match b {
                b'"' => in_str = true,
                b'\'' => in_char = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b'?' if depth == 0 => {
                    // Distinguish ternary `?` from `??` / `???` / `?:`
                    if bytes.get(i + 1) == Some(&b'?') {
                        i += 2;
                        continue;
                    }
                    if bytes.get(i + 1) == Some(&b':') {
                        i += 2;
                        continue;
                    }
                    ternary_depth += 1;
                }
                b':' if depth == 0 => {
                    if bytes.get(i + 1) == Some(&b':') {
                        i += 2;
                        continue;
                    }
                    if ternary_depth > 0 {
                        ternary_depth -= 1;
                    } else {
                        let cond = rest[..i].trim();
                        let raw_msg = rest[i + 1..].trim();
                        let msg = raw_msg
                            .strip_prefix('"')
                            .and_then(|s| s.strip_suffix('"'))
                            .map(String::from)
                            .unwrap_or_else(|| String::from(raw_msg));
                        return (cond, Some(msg));
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    (rest.trim(), None)
}

fn rewrite_contract_return(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len() + 8);
    let mut chars = src.char_indices().peekable();
    let mut in_str = false;
    let mut in_char = false;
    while let Some((i, ch)) = chars.next() {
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
