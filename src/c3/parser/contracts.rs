//! Doc-comment `<* ... *>` contract parsing and declaration parameter validation.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::c3::ast::{
    ContractClause, ContractParamSpec, DocContractSpec, Expr, Param, ParamInOutMode, PrimType,
    TypeExprKind,
};
use crate::c3::lexer::{find_doc_directive_start, lex};
use crate::c3::span::Span;
use crate::c3::token::{Token, TokenKind};

impl Parser {
    pub(crate) fn validate_non_callable_contracts(
        &mut self,
        spec: &DocContractSpec,
        allow_plain_require: bool,
    ) {
        let Some(sp) = spec.span else {
            return;
        };
        if spec.has_non_require {
            self.err(
                sp,
                "'@param', '@return', '@return?', '@ensure', and '@pure' can only be used with functions and macros.",
            );
        }
        if spec.has_var_require {
            self.err(
                sp,
                "'@require' with variable references is only valid for functions, macros and function types.",
            );
        }
        if !allow_plain_require && !spec.clauses.is_empty() {
            self.err(sp, "No constraints are allowed here.");
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn validate_fn_params(
        &mut self,
        params: &[Param],
        is_variadic: bool,
        is_extern: bool,
        has_receiver: bool,
        is_interface_method: bool,
        is_lambda: bool,
        span: Span,
    ) {
        if is_variadic && !is_extern {
            self.err(
                span,
                "C-style variadic arguments '...' are not supported for regular functions.",
            );
        }
        if params.len() > 255 {
            self.err(span, "The number of params exceeded the maximum of 255.");
        }
        if has_receiver
            && ((params.is_empty() && is_variadic)
                || params
                    .first()
                    .is_some_and(|p| p.is_vararg_typed || p.is_vararg_untyped))
        {
            self.err(
                span,
                "The first parameter of a method must always be a regular argument, it cannot be a vaarg.",
            );
        }
        if params.len() == 1
            && params[0].name.is_none()
            && matches!(
                params[0].ty,
                Some(ref te) if matches!(te.kind, TypeExprKind::Prim(PrimType::Void))
            )
        {
            self.err(
                params[0].span,
                "C-style 'foo(void)' style argument declarations are not valid.",
            );
            return;
        }
        for (pi, p) in params.iter().enumerate() {
            if let Some(ref te) = p.ty {
                if matches!(te.kind, TypeExprKind::Prim(PrimType::Void)) {
                    self.err(p.span, "Parameters may not be of type 'void'.");
                }
                if matches!(te.kind, TypeExprKind::Optional(_)) {
                    self.err(p.span, "Parameters may not be optional.");
                }
            }
            if p.is_ref {
                if is_interface_method {
                    self.err(
                        p.span,
                        "Interface methods have an implicit self and cannot use '&' parameters.",
                    );
                } else if !has_receiver {
                    self.err(p.span, "Self parameters '&' are only allowed on methods.");
                } else if pi > 0 || p.ty.is_some() {
                    self.err(
                        p.span,
                        "A self parameter should always be untyped, please remove the type here.",
                    );
                }
            } else if p.ty.is_none()
                && !p.is_vararg_untyped
                && !is_lambda
                && (!has_receiver || pi > 0)
            {
                self.err(p.span, "Only typed parameters are allowed for functions.");
            }
        }
    }

    pub(crate) fn parse_doc_contract_spec(
        &mut self,
        body: &str,
        span: Span,
        spec: &mut DocContractSpec,
        ref_params: &mut Vec<String>,
    ) {
        spec.span.get_or_insert(span);
        let Some(dir_idx) = find_doc_directive_start(body) else {
            let prose = body.trim();
            if !prose.is_empty() && spec.description.is_none() {
                spec.description = Some(String::from(prose));
            }
            return;
        };
        let prose = body[..dir_idx].trim();
        if !prose.is_empty() && spec.description.is_none() {
            spec.description = Some(String::from(prose));
        }
        let dir_src = &body[dir_idx..];
        let toks = match lex(dir_src) {
            Ok(t) => t,
            Err(errs) => {
                for mut e in errs {
                    e.span = span;
                    self.errors.push(e);
                }
                return;
            }
        };
        let mut at_line_start = Vec::with_capacity(toks.len());
        for (i, tok) in toks.iter().enumerate() {
            if i == 0 {
                at_line_start.push(true);
            } else {
                let lo = (toks[i - 1].span.end as usize).min(dir_src.len());
                let hi = (tok.span.start as usize).min(dir_src.len());
                let has_nl = lo < hi && dir_src.as_bytes()[lo..hi].contains(&b'\n');
                at_line_start.push(has_nl);
            }
        }

        // The body starts after `<*`, verbatim from the file.
        let mut cur = DocStream {
            src: dir_src,
            base: span.start + 2 + dir_idx as u32,
            toks: &toks,
            line_starts: &at_line_start,
            pos: 0,
            doc_span: span,
        };
        let mut saw_return = false;
        while !cur.at_eof() {
            let dname = match cur.peek_kind().clone() {
                TokenKind::AtIdent(s) => {
                    cur.bump();
                    s
                }
                _ => {
                    self.err(span, "Expected a directive starting with '@' here.");
                    cur.skip_to_eol();
                    continue;
                }
            };
            match dname.as_str() {
                "param" => {
                    spec.has_non_require = true;
                    if !self.parse_doc_param_item(&mut cur, spec, ref_params) {
                        cur.skip_to_eol();
                        continue;
                    }
                }
                "require" => {
                    if !self.parse_doc_req_ens(&mut cur, false, spec) {
                        cur.skip_to_eol();
                        continue;
                    }
                }
                "ensure" => {
                    spec.has_non_require = true;
                    if !self.parse_doc_req_ens(&mut cur, true, spec) {
                        cur.skip_to_eol();
                        continue;
                    }
                }
                "return" => {
                    spec.has_non_require = true;
                    if !cur.at_eol() && *cur.peek_kind() == TokenKind::Question {
                        cur.bump();
                        if !self.parse_doc_opt_returns(&mut cur, spec) {
                            cur.skip_to_eol();
                            continue;
                        }
                    } else {
                        if saw_return {
                            self.err(
                                span,
                                "Only one '@return' directive is allowed per contract.",
                            );
                            cur.skip_to_eol();
                            continue;
                        }
                        saw_return = true;
                        spec.return_desc = cur.eat_joined_strings_multiline();
                    }
                }
                "pure" => {
                    spec.has_non_require = true;
                    if spec.is_pure {
                        self.err(span, "Multiple '@pure' declarations, please remove one.");
                    }
                    spec.is_pure = true;
                    let _ = cur.eat_joined_strings_multiline();
                }
                "deprecated" => {
                    if spec.is_deprecated {
                        self.err(
                            span,
                            "Only one '@deprecated' directive is allowed per contract.",
                        );
                    }
                    spec.is_deprecated = true;
                    let _ = cur.eat_joined_strings_multiline();
                }
                _ => {
                    let _ = cur.eat_joined_strings_multiline();
                    if !cur.at_eol() {
                        self.err(
                            span,
                            format!(
                                "Expected a string description for custom contract '@{dname}'."
                            ),
                        );
                        cur.skip_to_eol();
                        continue;
                    }
                }
            }
            if !cur.at_eol() {
                self.err(span, "Expected the end of the contract here.");
                cur.skip_to_eol();
            }
        }
    }

    fn parse_doc_param_item(
        &mut self,
        cur: &mut DocStream<'_>,
        spec: &mut DocContractSpec,
        ref_params: &mut Vec<String>,
    ) -> bool {
        let mut is_ref = false;
        let mut mode = ParamInOutMode::Any;
        if !cur.at_eol() && *cur.peek_kind() == TokenKind::LBracket {
            cur.bump();
            if !cur.at_eol() && *cur.peek_kind() == TokenKind::Amp {
                cur.bump();
                is_ref = true;
            }
            let m = match cur.peek_kind().clone() {
                TokenKind::Ident(ms) if !cur.at_eol() => {
                    cur.bump();
                    match ms.as_str() {
                        "in" => Some(ParamInOutMode::In),
                        "out" => Some(ParamInOutMode::Out),
                        "inout" => Some(ParamInOutMode::InOut),
                        "own" => Some(ParamInOutMode::Own),
                        "init" => Some(ParamInOutMode::Init),
                        "drop" => Some(ParamInOutMode::Drop),
                        _ => None,
                    }
                }
                _ => None,
            };
            let Some(parsed_mode) = m else {
                self.err(
                    cur.doc_span,
                    "'in', 'out', 'inout', 'init', 'drop' or 'own' was expected.",
                );
                return false;
            };
            mode = parsed_mode;
            if cur.at_eol() || *cur.peek_kind() != TokenKind::RBracket {
                self.err(cur.doc_span, "Expected ']' in '@param' modifier.");
                return false;
            }
            cur.bump();
        }
        if cur.at_eol() {
            self.err(cur.doc_span, "Expected a parameter name here.");
            return false;
        }
        let pname = match cur.peek_kind().clone() {
            TokenKind::Ident(s) => {
                cur.bump();
                if is_ref {
                    ref_params.push(s.clone());
                }
                s
            }
            TokenKind::CtIdent(s) | TokenKind::CtTypeIdent(s) => {
                cur.bump();
                format!("${s}")
            }
            TokenKind::HashIdent(s) => {
                cur.bump();
                format!("#{s}")
            }
            TokenKind::Ellipsis => {
                cur.bump();
                if is_ref || mode != ParamInOutMode::Any {
                    self.err(
                        cur.doc_span,
                        "Variadic parameters may not have any in-out modifiers.",
                    );
                    return false;
                }
                String::from("...")
            }
            TokenKind::TypeIdent(_) | TokenKind::ConstIdent(_) | TokenKind::CtConstIdent(_) => {
                self.err(cur.doc_span, "This is not a valid parameter name.");
                return false;
            }
            _ => {
                self.err(cur.doc_span, "Expected a parameter name here.");
                return false;
            }
        };
        if pname == "..." && spec.params.iter().any(|p| p.name == "...") {
            self.err(cur.doc_span, "Variadic '@param' may not be repeated.");
            return false;
        }
        let description = if cur.eat_colon_allow_nl() {
            let Some(desc) = cur.eat_joined_strings_multiline() else {
                self.err(cur.doc_span, "Expected a string after ':'.");
                return false;
            };
            Some(desc)
        } else if !cur.at_eol() {
            if matches!(cur.peek_kind(), TokenKind::StringLit(_)) {
                self.err(cur.doc_span, "Expected a ':' before the description.");
            } else if matches!(
                cur.peek_kind(),
                TokenKind::Ident(_) | TokenKind::TypeIdent(_)
            ) {
                self.err(
                    cur.doc_span,
                    "A string containing the parameter description was expected, did you forget enclosing the description in \"\" or ``?",
                );
            } else {
                self.err(
                    cur.doc_span,
                    "A string containing the description was expected after the parameter name.",
                );
            }
            return false;
        } else {
            None
        };
        spec.params.push(ContractParamSpec {
            name: pname,
            mode,
            is_ref,
            description,
            span: cur.doc_span,
        });
        true
    }

    fn parse_doc_req_ens(
        &mut self,
        cur: &mut DocStream<'_>,
        is_ensure: bool,
        spec: &mut DocContractSpec,
    ) -> bool {
        let mut param_filter: Option<String> = None;
        if !is_ensure && !cur.at_eol() && *cur.peek_kind() == TokenKind::LBracket {
            cur.bump();
            if cur.at_eol() {
                self.err(cur.doc_span, "Expected parameter name in '@require [...]'.");
                return false;
            }
            match cur.peek_kind().clone() {
                TokenKind::Ident(s) => {
                    param_filter = Some(s);
                    cur.bump();
                }
                TokenKind::CtIdent(s) | TokenKind::CtTypeIdent(s) => {
                    param_filter = Some(alloc::format!("${s}"));
                    cur.bump();
                }
                TokenKind::HashIdent(s) => {
                    param_filter = Some(alloc::format!("#{s}"));
                    cur.bump();
                }
                TokenKind::Ellipsis => {
                    param_filter = Some(String::from("..."));
                    cur.bump();
                }
                _ => {
                    self.err(cur.doc_span, "Invalid parameter name in '@require [...]'.");
                    return false;
                }
            }
            if cur.at_eol() || *cur.peek_kind() != TokenKind::RBracket {
                self.err(cur.doc_span, "Expected ']' in '@require [...]'.");
                return false;
            }
            cur.bump();
            spec.has_var_require = true;
        }
        let Some(cond_raw) = cur.take_expr_slice_to_colon_or_eol() else {
            self.err(cur.doc_span, "Expected contract expression.");
            return false;
        };
        let msg = if cur.eat_colon_allow_nl() {
            let Some(m) = cur.eat_joined_strings_multiline() else {
                self.err(cur.doc_span, "Expected a string after ':'.");
                return false;
            };
            Some(m)
        } else if !cur.at_eol() && matches!(cur.peek_kind(), TokenKind::StringLit(_)) {
            self.err(cur.doc_span, "Expected a ':' before the description.");
            return false;
        } else {
            None
        };
        let cond_src = if is_ensure {
            super::decl::rewrite_contract_return(cond_raw)
        } else {
            String::from(cond_raw)
        };
        let Some(mut sub) = cur.parser_over(cond_raw, &cond_src) else {
            self.err(
                cur.doc_span,
                format!("invalid syntax in contract `{cond_raw}`"),
            );
            return false;
        };
        let mut exprs = Vec::new();
        while !sub.at_eof() {
            exprs.push(sub.parse_expr());
            if !sub.eat(&TokenKind::Comma) {
                break;
            }
        }
        if sub.errors.is_empty() && sub.at_eof() && !exprs.is_empty() {
            let at = sub.src_base;
            for cond in exprs {
                let s0 = (cond.span.start.saturating_sub(at) as usize).min(cond_raw.len());
                let s1 = (cond.span.end.saturating_sub(at) as usize).min(cond_raw.len());
                let raw_piece = if s0 < s1 {
                    cond_raw[s0..s1].trim()
                } else {
                    cond_raw.trim()
                };
                let cond_text = String::from(raw_piece);
                spec.clauses.push(ContractClause {
                    is_ensure,
                    param_filter: param_filter.clone(),
                    cond,
                    cond_text,
                    msg: msg.clone(),
                    span: cur.doc_span,
                });
            }
            true
        } else {
            self.err(
                cur.doc_span,
                format!("invalid expression in contract `{cond_raw}`"),
            );
            false
        }
    }

    fn parse_doc_opt_returns(
        &mut self,
        cur: &mut DocStream<'_>,
        spec: &mut DocContractSpec,
    ) -> bool {
        let Some(raw) = cur.take_expr_slice_to_colon_or_eol() else {
            self.err(cur.doc_span, "Expected fault expression after '@return?'.");
            return false;
        };
        if cur.eat_colon_allow_nl() {
            let _ = cur.eat_joined_strings_multiline();
        } else if !cur.at_eol() && matches!(cur.peek_kind(), TokenKind::StringLit(_)) {
            self.err(cur.doc_span, "You need to use ':' before the description.");
            return false;
        }
        let Some(mut sub) = cur.parser_over(raw, raw) else {
            self.err(cur.doc_span, "Invalid syntax in '@return?'.");
            return false;
        };
        let mut exprs: Vec<Expr> = Vec::new();
        while !sub.at_eof() {
            exprs.push(sub.parse_expr());
            if !sub.eat(&TokenKind::Comma) {
                break;
            }
        }
        if !sub.errors.is_empty() || !sub.at_eof() || exprs.is_empty() {
            self.err(cur.doc_span, "Invalid expression in '@return?'.");
            return false;
        }
        spec.opt_returns.extend(exprs);
        true
    }
}

struct DocStream<'a> {
    src: &'a str,
    /// The file offset of `src`'s first byte.
    base: u32,
    toks: &'a [Token],
    line_starts: &'a [bool],
    pos: usize,
    doc_span: Span,
}

impl<'a> DocStream<'a> {
    /// A parser over `lexed`, the text of `raw` -- a slice of this stream --
    /// with an `@ensure`'s `return` written `__c3_ret_val`. Its tokens' spans
    /// are `raw`'s places in the file, so a diagnostic about the contract
    /// names its line; `None` when `lexed` does not lex.
    fn parser_over(&self, raw: &str, lexed: &str) -> Option<Parser> {
        let at = self.base + (raw.as_ptr() as usize - self.src.as_ptr() as usize) as u32;
        let renamed: Vec<u32> = (lexed.match_indices("__c3_ret_val"))
            .map(|(i, _)| i as u32)
            .collect();
        let longer = ("__c3_ret_val".len() - "return".len()) as u32;
        let place =
            |off: u32| at + off - longer * renamed.iter().filter(|&&i| i < off).count() as u32;
        let mut toks = lex(lexed).ok()?;
        for t in &mut toks {
            t.span = Span::new(place(t.span.start), place(t.span.end));
        }
        Some(Parser::new_at(toks, raw, at))
    }

    fn at_eof(&self) -> bool {
        matches!(
            self.toks.get(self.pos).map(|t| &t.kind),
            None | Some(TokenKind::Eof)
        )
    }

    fn at_eol(&self) -> bool {
        self.at_eof() || self.line_starts.get(self.pos).copied().unwrap_or(true)
    }

    fn peek_kind(&self) -> &TokenKind {
        self.toks
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn bump(&mut self) -> &Token {
        let t = &self.toks[self.pos];
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }

    fn skip_to_eol(&mut self) {
        if !self.at_eof() && self.line_starts.get(self.pos).copied().unwrap_or(false) {
            self.bump();
        }
        while !self.at_eof() && !self.line_starts.get(self.pos).copied().unwrap_or(true) {
            self.bump();
        }
    }

    fn eat_colon_allow_nl(&mut self) -> bool {
        if !self.at_eof() && *self.peek_kind() == TokenKind::Colon {
            self.bump();
            return true;
        }
        false
    }

    fn eat_joined_strings_multiline(&mut self) -> Option<String> {
        if self.at_eof() || !matches!(self.peek_kind(), TokenKind::StringLit(_)) {
            return None;
        }
        let mut bytes = Vec::new();
        while !self.at_eof() {
            if let TokenKind::StringLit(b) = self.peek_kind().clone() {
                self.bump();
                bytes.extend_from_slice(&b);
            } else {
                break;
            }
        }
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn take_expr_slice_to_colon_or_eol(&mut self) -> Option<&'a str> {
        if self.at_eol() {
            return None;
        }
        let start_byte = self.toks[self.pos].span.start as usize;
        let mut end_byte = start_byte;
        let mut depth = 0i32;
        let mut ternary = 0i32;
        let mut started = false;
        let mut prev_ends_non_str_expr = false;
        while !self.at_eof() {
            if started && depth == 0 && self.line_starts[self.pos] {
                break;
            }
            match self.peek_kind() {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth = (depth - 1).max(0);
                }
                TokenKind::Question if depth == 0 => {
                    let next_is_semi_or_comma =
                        matches!(
                            self.toks.get(self.pos + 1).map(|t| &t.kind),
                            Some(TokenKind::Comma | TokenKind::Colon | TokenKind::QuestQuest)
                        ) || self.line_starts.get(self.pos + 1).copied().unwrap_or(true);
                    if !next_is_semi_or_comma {
                        ternary += 1;
                    }
                }
                TokenKind::Colon if depth == 0 => {
                    if ternary > 0 {
                        ternary -= 1;
                    } else {
                        break;
                    }
                }
                TokenKind::StringLit(_) if depth == 0 && prev_ends_non_str_expr => {
                    break;
                }
                _ => {}
            }
            prev_ends_non_str_expr = matches!(
                self.peek_kind(),
                TokenKind::Ident(_)
                    | TokenKind::TypeIdent(_)
                    | TokenKind::ConstIdent(_)
                    | TokenKind::CtIdent(_)
                    | TokenKind::CtConstIdent(_)
                    | TokenKind::CtTypeIdent(_)
                    | TokenKind::HashIdent(_)
                    | TokenKind::IntLit(_, _)
                    | TokenKind::FloatLit(_, _)
                    | TokenKind::CharLit(_, _)
                    | TokenKind::True
                    | TokenKind::False
                    | TokenKind::Null
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::RBrace
                    | TokenKind::Bang
                    | TokenKind::BangBang
                    | TokenKind::Tilde
                    | TokenKind::PlusPlus
                    | TokenKind::MinusMinus
            );
            end_byte = self.toks[self.pos].span.end as usize;
            self.bump();
            started = true;
        }
        if !started || start_byte >= end_byte || end_byte > self.src.len() {
            None
        } else {
            Some(self.src[start_byte..end_byte].trim())
        }
    }
}
