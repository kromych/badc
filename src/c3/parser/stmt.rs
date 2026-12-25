//! Statement parsing for the C3 frontend.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::c3::ast::{
    CasePattern, DeferKind, Expr, ExprKind, IfCond, Stmt, StmtKind, SwitchCase, TryChainElem,
    VarDecl,
};
use crate::c3::span::Span;
use crate::c3::token::TokenKind;

impl Parser {
    pub(crate) fn parse_block_stmts(&mut self) -> (Vec<Stmt>, Span) {
        let start = self.expect(&TokenKind::LBrace, "`{`");
        let mut stmts = Vec::new();
        while !self.at_eof() && !self.depth_exceeded && *self.peek_kind() != TokenKind::RBrace {
            let before = self.pos;
            stmts.push(self.parse_stmt());
            if self.pos == before {
                self.bump();
            }
        }
        let end = self.expect(&TokenKind::RBrace, "`}`");
        (stmts, start.merge(end))
    }

    pub(crate) fn parse_stmt(&mut self) -> Stmt {
        if !self.enter_depth() {
            return Stmt {
                kind: StmtKind::Empty,
                span: self.peek().span,
            };
        }
        let res = self.parse_stmt_inner();
        self.leave_depth();
        res
    }

    fn parse_stmt_inner(&mut self) -> Stmt {
        while matches!(self.peek_kind(), TokenKind::DocComment(_)) {
            self.bump();
        }
        let start = self.peek().span;
        // C3 supports `LABEL: for/while/do/switch/if/foreach`
        let label = if matches!(self.peek_kind(), TokenKind::ConstIdent(_))
            && *self.peek_at(1) == TokenKind::Colon
        {
            let (l, _) = self.expect_any_ident("label");
            self.bump(); // `:`
            Some(l)
        } else {
            None
        };

        match self.peek_kind() {
            TokenKind::Semi => {
                self.bump();
                Stmt {
                    kind: StmtKind::Empty,
                    span: start,
                }
            }
            TokenKind::LBrace => {
                let (stmts, span) = self.parse_block_stmts();
                Stmt {
                    kind: StmtKind::Block(stmts),
                    span,
                }
            }
            TokenKind::Return => self.parse_return_stmt(start),
            TokenKind::If => self.parse_if_stmt(start, label),
            TokenKind::While => self.parse_while_stmt(start, label),
            TokenKind::Do => self.parse_do_stmt(start, label),
            TokenKind::For => self.parse_for_stmt(start, label),
            TokenKind::Foreach => self.parse_foreach_stmt(start, label, false),
            TokenKind::ForeachR => self.parse_foreach_stmt(start, label, true),
            TokenKind::Switch => self.parse_switch_stmt(start, label),
            TokenKind::Break => {
                self.bump();
                let lbl = if matches!(self.peek_kind(), TokenKind::ConstIdent(_)) {
                    Some(self.expect_any_ident("label").0)
                } else {
                    None
                };
                let end = self.expect(&TokenKind::Semi, "`;`");
                Stmt {
                    kind: StmtKind::Break(lbl),
                    span: start.merge(end),
                }
            }
            TokenKind::Continue => {
                self.bump();
                let lbl = if matches!(self.peek_kind(), TokenKind::ConstIdent(_)) {
                    Some(self.expect_any_ident("label").0)
                } else {
                    None
                };
                let end = self.expect(&TokenKind::Semi, "`;`");
                Stmt {
                    kind: StmtKind::Continue(lbl),
                    span: start.merge(end),
                }
            }
            TokenKind::Nextcase => self.parse_nextcase_stmt(start),
            TokenKind::Defer => self.parse_defer_stmt(start),
            TokenKind::Asm => self.parse_asm_stmt(start),
            TokenKind::Assert => self.parse_assert_stmt(start, false),
            TokenKind::CtAssert => self.parse_assert_stmt(start, true),
            TokenKind::CtIdent(s) if s == "featdef" => {
                self.err(start, "$featdef is only valid at the top level.");
                while !self.at_eof() && !self.eat(&TokenKind::Semi) {
                    self.bump();
                }
                Stmt {
                    kind: StmtKind::Empty,
                    span: start.merge(self.prev_span()),
                }
            }
            TokenKind::CtIf => self.parse_ct_if_stmt(start),
            TokenKind::CtFor => self.parse_ct_for_stmt(start),
            TokenKind::CtForeach => self.parse_ct_foreach_stmt(start),
            TokenKind::CtSwitch => self.parse_ct_switch_stmt(start),
            TokenKind::CtError => {
                self.bump();
                let (msg, args) = self.parse_ct_message();
                let end = self.expect(&TokenKind::Semi, "`;`");
                Stmt {
                    kind: StmtKind::CtAssert {
                        cond: None,
                        msg: Some(msg),
                        args,
                    },
                    span: start.merge(end),
                }
            }
            TokenKind::CtEcho => {
                self.bump();
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::Semi, "`;`");
                Stmt {
                    kind: StmtKind::CtEcho(e),
                    span: start.merge(end),
                }
            }
            _ if self.looks_like_var_decl() => self.parse_local_var_stmt(start),
            _ => {
                let expr = self.parse_expr();
                let end = if matches!(
                    expr.kind,
                    ExprKind::Call {
                        trailing_body: Some(_),
                        ..
                    }
                ) {
                    self.eat(&TokenKind::Semi);
                    self.prev_span()
                } else {
                    self.expect(&TokenKind::Semi, "`;`")
                };
                Stmt {
                    kind: StmtKind::Expr(expr),
                    span: start.merge(end),
                }
            }
        }
    }

    fn parse_return_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `return`
        if self.eat(&TokenKind::Semi) {
            return Stmt {
                kind: StmtKind::Return(None),
                span: start.merge(self.prev_span()),
            };
        }
        let val = self.parse_expr();
        let end = self.expect(&TokenKind::Semi, "`;`");
        Stmt {
            kind: StmtKind::Return(Some(val)),
            span: start.merge(end),
        }
    }

    fn parse_optional_inline_label(&mut self, prev: Option<String>) -> Option<String> {
        if prev.is_some() {
            return prev;
        }
        if matches!(self.peek_kind(), TokenKind::ConstIdent(_))
            && *self.peek_at(1) == TokenKind::Colon
        {
            let (l, _) = self.expect_any_ident("label");
            self.bump();
            Some(l)
        } else {
            None
        }
    }

    fn parse_if_cond(&mut self) -> IfCond {
        if *self.peek_kind() == TokenKind::Try {
            let saved = self.pos;
            self.bump();
            if self.looks_like_try_bind() {
                let ty = if self.looks_like_typed_var_bind() {
                    Some(self.parse_type())
                } else {
                    None
                };
                let (name, _) = self.expect_any_ident("variable name");
                self.expect(&TokenKind::Eq, "`=`");
                let expr = self.parse_equality();
                let mut chain = Vec::new();
                while self.eat(&TokenKind::AmpAmp) {
                    if *self.peek_kind() == TokenKind::Try {
                        let ts = self.pos;
                        self.bump();
                        if self.looks_like_try_bind() {
                            let cty = if self.looks_like_typed_var_bind() {
                                Some(self.parse_type())
                            } else {
                                None
                            };
                            let (cname, _) = self.expect_any_ident("variable name");
                            self.expect(&TokenKind::Eq, "`=`");
                            let cexpr = self.parse_equality();
                            chain.push(TryChainElem::Bind {
                                ty: cty,
                                name: cname,
                                expr: cexpr,
                            });
                            continue;
                        }
                        self.pos = ts;
                    }
                    chain.push(TryChainElem::Cond(self.parse_equality()));
                }
                return IfCond::TryBind {
                    ty,
                    name,
                    expr,
                    chain,
                };
            }
            self.pos = saved;
            return IfCond::Expr(self.parse_comma_expr());
        }
        if *self.peek_kind() == TokenKind::Catch {
            let saved = self.pos;
            self.bump();
            if *self.peek_kind() == TokenKind::Fault
                && matches!(self.peek_at(1), TokenKind::Ident(_))
                && *self.peek_at(2) == TokenKind::Eq
            {
                self.bump(); // `fault`
            }
            if matches!(self.peek_kind(), TokenKind::Ident(_)) && *self.peek_at(1) == TokenKind::Eq
            {
                let (name, _) = self.expect_any_ident("fault variable");
                self.bump(); // `=`
                let expr = self.parse_expr();
                let mut extra_exprs = Vec::new();
                while self.eat(&TokenKind::Comma) {
                    extra_exprs.push(self.parse_expr());
                }
                return IfCond::CatchBind {
                    name: Some(name),
                    expr,
                    extra_exprs,
                };
            }
            let saved_errs = self.errors.len();
            let first = self.parse_expr();
            if self.errors.len() == saved_errs && self.eat(&TokenKind::Comma) {
                let mut extra_exprs = alloc::vec![self.parse_expr()];
                while self.eat(&TokenKind::Comma) {
                    extra_exprs.push(self.parse_expr());
                }
                return IfCond::CatchBind {
                    name: None,
                    expr: first,
                    extra_exprs,
                };
            }
            self.pos = saved;
            self.errors.truncate(saved_errs);
            return IfCond::Expr(self.parse_comma_expr());
        }
        if self.eat(&TokenKind::Var) {
            let (name, _) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let expr = self.parse_expr();
            let extra = if self.eat(&TokenKind::Comma) {
                Some(Box::new(self.parse_comma_expr()))
            } else {
                None
            };
            return IfCond::VarBind {
                ty: None,
                name,
                expr,
                extra,
            };
        }
        if self.looks_like_typed_var_bind() {
            let ty = self.parse_type();
            let (name, _) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let expr = self.parse_expr();
            let extra = if self.eat(&TokenKind::Comma) {
                Some(Box::new(self.parse_comma_expr()))
            } else {
                None
            };
            return IfCond::VarBind {
                ty: Some(ty),
                name,
                expr,
                extra,
            };
        }
        IfCond::Expr(self.parse_comma_expr())
    }

    pub(crate) fn looks_like_typed_var_bind(&self) -> bool {
        if !self.starts_type() {
            return false;
        }
        let mut idx = 1usize;
        if matches!(
            self.peek_kind(),
            TokenKind::CtTypeof | TokenKind::CtTypefrom
        ) && *self.peek_at(idx) == TokenKind::LParen
        {
            let mut d = 1usize;
            idx += 1;
            while d > 0 && !matches!(self.peek_at(idx), TokenKind::Eof) {
                match self.peek_at(idx) {
                    TokenKind::LParen => d += 1,
                    TokenKind::RParen => d -= 1,
                    _ => {}
                }
                idx += 1;
            }
        } else if matches!(self.peek_kind(), TokenKind::Ident(_)) {
            while matches!(self.peek_at(idx), TokenKind::Scope) {
                idx += 2;
            }
        }
        loop {
            match self.peek_at(idx) {
                TokenKind::Star | TokenKind::Question => idx += 1,
                TokenKind::LBracket => {
                    let mut d = 1usize;
                    idx += 1;
                    while d > 0 && !matches!(self.peek_at(idx), TokenKind::Eof) {
                        match self.peek_at(idx) {
                            TokenKind::LBracket => d += 1,
                            TokenKind::RBracket => d -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
                TokenKind::LVec => {
                    idx += 1;
                    while !matches!(self.peek_at(idx), TokenKind::RVec | TokenKind::Eof) {
                        idx += 1;
                    }
                    idx += 1;
                }
                TokenKind::LBrace => {
                    let mut d = 1usize;
                    idx += 1;
                    while d > 0 && !matches!(self.peek_at(idx), TokenKind::Eof) {
                        match self.peek_at(idx) {
                            TokenKind::LBrace => d += 1,
                            TokenKind::RBrace => d -= 1,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
                TokenKind::AtIdent(s) if s == "simd" => idx += 1,
                _ => break,
            }
        }
        matches!(
            self.peek_at(idx),
            TokenKind::Ident(_) | TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
        ) && *self.peek_at(idx + 1) == TokenKind::Eq
    }

    fn looks_like_try_bind(&self) -> bool {
        if matches!(self.peek_kind(), TokenKind::Ident(_)) && *self.peek_at(1) == TokenKind::Eq {
            return true;
        }
        self.looks_like_typed_var_bind()
    }

    fn check_cond_unparenthesized_assign(&mut self, cond: &IfCond) {
        if let IfCond::Expr(e) = cond {
            let target = match &e.kind {
                ExprKind::Comma(items) => items.last().unwrap_or(e),
                _ => e,
            };
            if matches!(
                target.kind,
                ExprKind::Assign {
                    op: crate::c3::ast::AssignOp::Assign,
                    ..
                }
            ) && !self.grouped_spans.contains(&target.span)
            {
                self.err(
                    target.span,
                    "An assignment in a conditional must have an extra parenthesis.",
                );
            }
        }
    }

    fn check_not_bare_defer(&mut self, stmt: &Stmt) {
        if matches!(stmt.kind, StmtKind::Defer { .. }) {
            self.err(
                stmt.span,
                "'defer' is not allowed as a single statement without '{ }'.",
            );
        }
    }

    fn parse_if_stmt(&mut self, start: Span, label: Option<String>) -> Stmt {
        self.bump(); // `if`
        let label = self.parse_optional_inline_label(label);
        self.expect(&TokenKind::LParen, "`(`");
        let cond = self.parse_if_cond();
        self.check_cond_unparenthesized_assign(&cond);
        let rp = self.expect(&TokenKind::RParen, "`)`");
        let next_line = *self.peek_kind() != TokenKind::LBrace
            && self.count_newlines_between(rp, self.peek().span) > 0;
        let then_br = Box::new(self.parse_stmt());
        if next_line {
            let at = match &then_br.kind {
                StmtKind::Return(Some(value)) => value.span,
                StmtKind::Return(None) => self.prev_span(),
                _ => then_br.span,
            };
            self.err(
                at,
                "The 'then' part of a single line if-statement must start on the same line as the 'if' or use '{ }'.",
            );
        }
        self.check_not_bare_defer(&then_br);
        let else_br = if self.eat(&TokenKind::Else) {
            let eb = Box::new(self.parse_stmt());
            self.check_not_bare_defer(&eb);
            if !matches!(then_br.kind, StmtKind::Block(_)) {
                self.err(
                    then_br.span,
                    "if-statements with an 'else' must use '{ }' even around a single statement.",
                );
            }
            match &eb.kind {
                StmtKind::Block(_) => {}
                StmtKind::If {
                    then_br: else_then, ..
                } => {
                    if !matches!(else_then.kind, StmtKind::Block(_)) {
                        self.err(
                            else_then.span,
                            "An 'else if' must use '{ }' even around a single statement.",
                        );
                    }
                }
                _ => {
                    self.err(
                        eb.span,
                        "An 'else' must use '{ }' even around a single statement.",
                    );
                }
            }
            Some(eb)
        } else {
            None
        };
        let end = self.prev_span();
        Stmt {
            kind: StmtKind::If {
                label,
                cond,
                then_br,
                else_br,
            },
            span: start.merge(end),
        }
    }

    fn parse_while_stmt(&mut self, start: Span, label: Option<String>) -> Stmt {
        self.bump(); // `while`
        let label = self.parse_optional_inline_label(label);
        self.expect(&TokenKind::LParen, "`(`");
        let cond = self.parse_if_cond();
        self.check_cond_unparenthesized_assign(&cond);
        let rp = self.expect(&TokenKind::RParen, "`)`");
        let body_tok_sp = self.peek().span;
        let body = Box::new(self.parse_stmt());
        self.check_not_bare_defer(&body);
        if !matches!(body.kind, StmtKind::Block(_))
            && self.count_newlines_between(rp, body_tok_sp) > 0
        {
            self.err(
                body.span,
                "A single statement after 'while' must be placed on the same line, or be enclosed in {}.",
            );
        }
        let end = self.prev_span();
        Stmt {
            kind: StmtKind::While { label, cond, body },
            span: start.merge(end),
        }
    }

    fn parse_do_stmt(&mut self, start: Span, label: Option<String>) -> Stmt {
        self.bump(); // `do`
        let label = self.parse_optional_inline_label(label);
        let body = Box::new(self.parse_stmt());
        if !matches!(body.kind, StmtKind::Block(_)) {
            self.err(
                body.span,
                "A 'do' statement body must be enclosed in '{ }'.",
            );
        }
        let cond = if self.eat(&TokenKind::While) {
            self.expect(&TokenKind::LParen, "`(`");
            let c = self.parse_expr();
            self.expect(&TokenKind::RParen, "`)`");
            self.expect(&TokenKind::Semi, "`;`");
            Some(c)
        } else {
            self.eat(&TokenKind::Semi);
            None
        };
        let end = self.prev_span();
        Stmt {
            kind: StmtKind::DoWhile { label, body, cond },
            span: start.merge(end),
        }
    }

    fn parse_for_clauses(
        &mut self,
        has_paren: bool,
    ) -> (
        Option<Box<Stmt>>,
        Option<crate::c3::ast::Expr>,
        Option<crate::c3::ast::Expr>,
    ) {
        let init = if self.eat(&TokenKind::Semi) {
            None
        } else {
            let mut init_stmts = Vec::new();
            let istart = self.peek().span;
            loop {
                if *self.peek_kind() == TokenKind::Var || self.looks_like_var_decl() {
                    let vstart = self.peek().span;
                    let ty = if self.eat(&TokenKind::Var) {
                        None
                    } else {
                        Some(self.parse_type())
                    };
                    let is_ct = matches!(
                        self.peek_kind(),
                        TokenKind::CtIdent(_)
                            | TokenKind::CtConstIdent(_)
                            | TokenKind::CtTypeIdent(_)
                    );
                    let (raw, nsp) = self.expect_any_ident("variable name");
                    let name = if is_ct { format!("${raw}") } else { raw };
                    let attrs = self.parse_attributes();
                    let no_init = attrs.iter().any(|a| a.name == "noinit");
                    let init_e = if self.eat(&TokenKind::Eq) {
                        Some(self.parse_expr())
                    } else {
                        None
                    };
                    let vend = self.prev_span();
                    init_stmts.push(Stmt {
                        kind: StmtKind::VarDecl(VarDecl {
                            name_span: nsp,
                            ty,
                            name,
                            is_static: false,
                            is_tlocal: false,
                            is_extern: false,
                            is_const: false,
                            no_init,
                            attrs,
                            init: init_e,
                            span: vstart.merge(vend),
                        }),
                        span: vstart.merge(vend),
                    });
                } else {
                    let e = self.parse_expr();
                    let sp = e.span;
                    init_stmts.push(Stmt {
                        kind: StmtKind::Expr(e),
                        span: sp,
                    });
                }
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let iend = self.expect(&TokenKind::Semi, "`;`");
            if init_stmts.len() == 1 {
                init_stmts.pop().map(Box::new)
            } else {
                Some(Box::new(Stmt {
                    kind: StmtKind::Block(init_stmts),
                    span: istart.merge(iend),
                }))
            }
        };
        let cond = if self.eat(&TokenKind::Semi) {
            None
        } else if *self.peek_kind() == TokenKind::Var || self.looks_like_typed_var_bind() {
            let vstart = self.peek().span;
            let ty = if self.eat(&TokenKind::Var) {
                None
            } else {
                Some(self.parse_type())
            };
            let (name, nsp) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let val = self.parse_expr();
            let vend = val.span;
            self.expect(&TokenKind::Semi, "`;`");
            let vdecl = Stmt {
                kind: StmtKind::VarDecl(VarDecl {
                    name_span: nsp,
                    ty,
                    name: name.clone(),
                    is_static: false,
                    is_tlocal: false,
                    is_extern: false,
                    is_const: false,
                    no_init: false,
                    attrs: Vec::new(),
                    init: Some(val),
                    span: vstart.merge(vend),
                }),
                span: vstart.merge(vend),
            };
            let ident_e = crate::c3::ast::Expr {
                kind: crate::c3::ast::ExprKind::Ident(name),
                span: nsp,
            };
            Some(crate::c3::ast::Expr {
                kind: crate::c3::ast::ExprKind::StmtExpr(alloc::vec![
                    vdecl,
                    Stmt {
                        kind: StmtKind::Expr(ident_e),
                        span: nsp,
                    },
                ]),
                span: vstart.merge(vend),
            })
        } else {
            let c = self.parse_comma_expr();
            self.expect(&TokenKind::Semi, "`;`");
            Some(c)
        };
        let step = if (has_paren && *self.peek_kind() == TokenKind::RParen)
            || (!has_paren && *self.peek_kind() == TokenKind::Colon)
        {
            None
        } else {
            Some(self.parse_comma_expr())
        };
        (init, cond, step)
    }

    fn parse_for_stmt(&mut self, start: Span, label: Option<String>) -> Stmt {
        self.bump(); // `for`
        let label = self.parse_optional_inline_label(label);
        self.expect(&TokenKind::LParen, "`(`");
        let (init, cond, step) = self.parse_for_clauses(true);
        let rp = self.expect(&TokenKind::RParen, "`)`");
        let body_tok_sp = self.peek().span;
        let body = Box::new(self.parse_stmt());
        self.check_not_bare_defer(&body);
        if !matches!(body.kind, StmtKind::Block(_))
            && self.count_newlines_between(rp, body_tok_sp) > 0
        {
            self.err(
                body.span,
                "A single statement after 'for' must be placed on the same line, or be enclosed in {}.",
            );
        }
        let end = self.prev_span();
        Stmt {
            kind: StmtKind::For {
                label,
                init,
                cond,
                step,
                body,
            },
            span: start.merge(end),
        }
    }

    fn parse_foreach_stmt(&mut self, start: Span, label: Option<String>, reverse: bool) -> Stmt {
        self.bump(); // `foreach` or `foreach_r`
        let label = self.parse_optional_inline_label(label);
        self.expect(&TokenKind::LParen, "`(`");

        // Parse 1 or 2 bindings before `:`:
        // `(v : coll)`, `(&v : coll)`, `(int v : coll)`, `(i, v : coll)`, `(usz i, int &v : coll)`
        let (ty1, ref1, name1) = self.parse_foreach_binding();
        let (index_var, elem_ty, elem_by_ref, elem_name) = if self.eat(&TokenKind::Comma) {
            let (ty2, ref2, name2) = self.parse_foreach_binding();
            (Some((ty1, name1)), ty2, ref2, name2)
        } else {
            (None, ty1, ref1, name1)
        };
        self.expect(&TokenKind::Colon, "`:`");
        let collection = self.parse_expr();
        self.expect(&TokenKind::RParen, "`)`");
        let body = Box::new(self.parse_stmt());
        self.check_not_bare_defer(&body);
        let end = self.prev_span();
        Stmt {
            kind: StmtKind::Foreach {
                label,
                reverse,
                index_var,
                elem_ty,
                elem_by_ref,
                elem_name,
                collection,
                body,
            },
            span: start.merge(end),
        }
    }

    fn parse_foreach_binding(&mut self) -> (Option<crate::c3::ast::TypeExpr>, bool, String) {
        if self.eat(&TokenKind::Amp) {
            let (n, _) = self.expect_any_ident("foreach variable");
            return (None, true, n);
        }
        if matches!(self.peek_kind(), TokenKind::Ident(_))
            && matches!(self.peek_at(1), TokenKind::Comma | TokenKind::Colon)
        {
            let (n, _) = self.expect_any_ident("foreach variable");
            return (None, false, n);
        }
        let ty = self.parse_type();
        let by_ref = self.eat(&TokenKind::Amp);
        let (n, _) = self.expect_any_ident("foreach variable");
        (Some(ty), by_ref, n)
    }

    fn parse_switch_stmt(&mut self, start: Span, label: Option<String>) -> Stmt {
        self.bump(); // `switch`
        let label = self.parse_optional_inline_label(label);
        let mut prefix_decl: Option<Stmt> = None;
        let expr = if self.eat(&TokenKind::LParen) {
            let e = if *self.peek_kind() == TokenKind::RParen {
                None
            } else if self.looks_like_typed_var_bind() || *self.peek_kind() == TokenKind::Var {
                let vstart = self.peek().span;
                let ty = if self.eat(&TokenKind::Var) {
                    None
                } else {
                    Some(self.parse_type())
                };
                let (name, nsp) = self.expect_any_ident("variable name");
                self.expect(&TokenKind::Eq, "`=`");
                let init = self.parse_expr();
                let vend = init.span;
                prefix_decl = Some(Stmt {
                    kind: StmtKind::VarDecl(VarDecl {
                        name_span: nsp,
                        ty,
                        name: name.clone(),
                        is_static: false,
                        is_tlocal: false,
                        is_extern: false,
                        is_const: false,
                        no_init: false,
                        attrs: Vec::new(),
                        init: Some(init),
                        span: vstart.merge(vend),
                    }),
                    span: vstart.merge(vend),
                });
                Some(crate::c3::ast::Expr {
                    kind: crate::c3::ast::ExprKind::Ident(name),
                    span: nsp,
                })
            } else {
                Some(self.parse_expr())
            };
            self.expect(&TokenKind::RParen, "`)`");
            e
        } else {
            None
        };
        let attrs = self.parse_attributes();
        self.expect(&TokenKind::LBrace, "`{`");
        let mut cases = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            let cstart = self.peek().span;
            let mut patterns = Vec::new();
            let colon_span = if self.eat(&TokenKind::Default) {
                self.expect(&TokenKind::Colon, "`:`")
            } else if self.eat(&TokenKind::Case) {
                let first_pattern = self.peek().span;
                loop {
                    if self.starts_type()
                        && !matches!(self.peek_kind(), TokenKind::ConstIdent(_))
                        && matches!(self.peek_at(1), TokenKind::Colon | TokenKind::Comma)
                    {
                        patterns.push(CasePattern::Type(self.parse_type()));
                    } else {
                        let e1 = self.parse_expr();
                        if self.eat(&TokenKind::DotDot) {
                            let e2 = self.parse_expr();
                            patterns.push(CasePattern::Range(e1, e2));
                        } else {
                            patterns.push(CasePattern::Single(e1));
                        }
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                    // Continue to the colon for recovery, reporting only the first comma.
                    if patterns.len() == 1 {
                        self.err(first_pattern, "Missing ':' after case");
                    }
                }
                self.expect(&TokenKind::Colon, "`:`")
            } else {
                let sp = self.peek().span;
                self.err(sp, "expected `case` or `default` inside `switch`");
                self.bump();
                continue;
            };
            let mut stmts = Vec::new();
            while !self.at_eof()
                && !matches!(
                    self.peek_kind(),
                    TokenKind::Case | TokenKind::Default | TokenKind::RBrace
                )
            {
                let before = self.pos;
                stmts.push(self.parse_stmt());
                if self.pos == before {
                    self.bump();
                }
            }
            if stmts.is_empty()
                && matches!(self.peek_kind(), TokenKind::Case | TokenKind::Default)
                && self.count_newlines_between(colon_span, self.peek().span) > 1
            {
                self.err(
                    colon_span,
                    "Fallthrough cases may not have empty lines between them.",
                );
            }
            let cend = self.prev_span();
            cases.push(SwitchCase {
                patterns,
                stmts,
                span: cstart.merge(cend),
            });
        }
        let end = self.expect(&TokenKind::RBrace, "`}`");
        let sw = Stmt {
            kind: StmtKind::Switch {
                label,
                expr,
                attrs,
                cases,
            },
            span: start.merge(end),
        };
        if let Some(pd) = prefix_decl {
            Stmt {
                kind: StmtKind::Block(alloc::vec![pd, sw]),
                span: start.merge(end),
            }
        } else {
            sw
        }
    }

    fn parse_nextcase_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `nextcase`
        let label = if matches!(self.peek_kind(), TokenKind::ConstIdent(_))
            && *self.peek_at(1) == TokenKind::Colon
        {
            let (l, _) = self.expect_any_ident("label");
            self.bump();
            Some(l)
        } else {
            None
        };
        let (target, is_default) = if *self.peek_kind() == TokenKind::Semi {
            (None, false)
        } else if self.eat(&TokenKind::Default) {
            (None, true)
        } else {
            (Some(self.parse_expr()), false)
        };
        let end = self.expect(&TokenKind::Semi, "`;`");
        Stmt {
            kind: StmtKind::Nextcase {
                label,
                target,
                is_default,
            },
            span: start.merge(end),
        }
    }

    fn parse_defer_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `defer`
        let (kind, catch_var) = if self.eat(&TokenKind::Try) {
            (DeferKind::Try, None)
        } else if self.eat(&TokenKind::Catch) {
            (DeferKind::Catch, None)
        } else if *self.peek_kind() == TokenKind::LParen && *self.peek_at(1) == TokenKind::Catch {
            self.bump(); // `(`
            self.bump(); // `catch`
            let cv = if let TokenKind::Ident(name) = self.peek_kind().clone() {
                self.bump();
                Some(name)
            } else {
                None
            };
            self.expect(&TokenKind::RParen, "`)`");
            (DeferKind::Catch, cv)
        } else {
            (DeferKind::Always, None)
        };
        let body = Box::new(self.parse_stmt());
        self.check_not_bare_defer(&body);
        let end = self.prev_span();
        Stmt {
            kind: StmtKind::Defer {
                kind,
                catch_var,
                body,
            },
            span: start.merge(end),
        }
    }

    fn parse_asm_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `asm`
        let _asm_attrs = self.parse_attributes();
        let mut template = Vec::new();
        let mut outputs = Vec::new();
        let mut inputs = Vec::new();
        let mut clobbers: Vec<String> = Vec::new();
        if self.eat(&TokenKind::LParen) {
            if let TokenKind::StringLit(bytes) = self.peek_kind().clone() {
                self.bump();
                template.extend_from_slice(&bytes);
                while let TokenKind::StringLit(more) = self.peek_kind().clone() {
                    self.bump();
                    template.extend_from_slice(&more);
                }
            }
            // Optional extended operands `: outputs : inputs : clobbers`
            if self.eat(&TokenKind::Colon) {
                while !self.at_eof()
                    && !matches!(self.peek_kind(), TokenKind::Colon | TokenKind::RParen)
                {
                    let constraint = match self.peek_kind().clone() {
                        TokenKind::StringLit(b) => {
                            self.bump();
                            String::from_utf8(b).unwrap_or_default()
                        }
                        _ => break,
                    };
                    self.expect(&TokenKind::LParen, "`(`");
                    let e = self.parse_expr();
                    self.expect(&TokenKind::RParen, "`)`");
                    outputs.push((constraint, e));
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                if self.eat(&TokenKind::Colon) {
                    while !self.at_eof()
                        && !matches!(self.peek_kind(), TokenKind::Colon | TokenKind::RParen)
                    {
                        let constraint = match self.peek_kind().clone() {
                            TokenKind::StringLit(b) => {
                                self.bump();
                                String::from_utf8(b).unwrap_or_default()
                            }
                            _ => break,
                        };
                        self.expect(&TokenKind::LParen, "`(`");
                        let e = self.parse_expr();
                        self.expect(&TokenKind::RParen, "`)`");
                        inputs.push((constraint, e));
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Colon) {
                        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                            if let TokenKind::StringLit(b) = self.peek_kind().clone() {
                                self.bump();
                                if let Ok(s) = String::from_utf8(b) {
                                    clobbers.push(s);
                                }
                            } else {
                                self.bump();
                            }
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                }
            }
            self.expect(&TokenKind::RParen, "`)`");
            let _trailing_attrs = self.parse_attributes();
            let end = self.expect(&TokenKind::Semi, "`;`");
            return Stmt {
                kind: StmtKind::InlineAsm {
                    template,
                    outputs,
                    inputs,
                    clobbers,
                    block: false,
                },
                span: start.merge(end),
            };
        }
        // C3 `asm { ... }` block form (with `$var` operand lowering to `%N` + constraints).
        if self.eat(&TokenKind::LBrace) {
            return self.parse_c3_asm_block(start);
        }
        Stmt {
            kind: StmtKind::Empty,
            span: start,
        }
    }

    /// An `asm { }` block as its `;`-delimited lines of tokens; its operand
    /// syntax is the target's, so the lowering waits for analysis.
    fn parse_c3_asm_block(&mut self, start: Span) -> Stmt {
        let mut lines: Vec<Vec<crate::c3::token::Token>> = Vec::new();
        let mut cur_line: Vec<crate::c3::token::Token> = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            let tok = self.bump();
            if tok.kind == TokenKind::Semi {
                if !cur_line.is_empty() {
                    lines.push(core::mem::take(&mut cur_line));
                }
            } else {
                cur_line.push(tok);
            }
        }
        if !cur_line.is_empty() {
            lines.push(cur_line);
        }
        let end = self.expect(&TokenKind::RBrace, "`}`");
        Stmt {
            kind: StmtKind::AsmBlock(lines),
            span: start.merge(end),
        }
    }

    /// Lower an `asm { }` block's `lines` to an asm statement for an AArch64
    /// target (`a64`) or an x86-64 one. Each variable the block names is bound
    /// read-write: loaded into its register before the block and stored back
    /// after it, whichever operands the instructions write.
    pub(crate) fn lower_c3_asm_block(
        &mut self,
        lines: &[Vec<crate::c3::token::Token>],
        span: Span,
        a64: bool,
    ) -> Stmt {
        if c3_asm_uses_structured_intel(lines) {
            return self.lower_c3_structured_asm(lines, span, a64);
        }

        enum AsmPiece {
            Text(String),
            Var(usize),
        }
        let mut vars: Vec<(String, Span)> = Vec::new();
        let mut pieces: Vec<AsmPiece> = Vec::new();

        for (li, line) in lines.iter().enumerate() {
            if li > 0 {
                pieces.push(AsmPiece::Text(String::from("\n")));
            }
            let mut need_space = false;
            for (ti, tok) in line.iter().enumerate() {
                if ti > 0 && tok.kind == TokenKind::Comma {
                    pieces.push(AsmPiece::Text(String::from(", ")));
                    need_space = false;
                    continue;
                }
                match &tok.kind {
                    TokenKind::CtIdent(v)
                    | TokenKind::CtConstIdent(v)
                    | TokenKind::CtTypeIdent(v) => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        let vidx = vars.iter().position(|x| x.0 == *v).unwrap_or_else(|| {
                            vars.push((v.clone(), tok.span));
                            vars.len() - 1
                        });
                        pieces.push(AsmPiece::Var(vidx));
                        need_space = true;
                    }
                    TokenKind::Dollar => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        pieces.push(AsmPiece::Text(String::from("$")));
                        need_space = false;
                    }
                    TokenKind::Percent => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        pieces.push(AsmPiece::Text(String::from("%%")));
                        need_space = false;
                    }
                    TokenKind::Hash => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        pieces.push(AsmPiece::Text(String::from("#")));
                        need_space = false;
                    }
                    TokenKind::LBracket => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        pieces.push(AsmPiece::Text(String::from("[")));
                        need_space = false;
                    }
                    TokenKind::RBracket => {
                        pieces.push(AsmPiece::Text(String::from("]")));
                        need_space = true;
                    }
                    TokenKind::LParen => {
                        pieces.push(AsmPiece::Text(String::from("(")));
                        need_space = false;
                    }
                    TokenKind::RParen => {
                        pieces.push(AsmPiece::Text(String::from(")")));
                        need_space = true;
                    }
                    TokenKind::Colon => {
                        pieces.push(AsmPiece::Text(String::from(":")));
                        need_space = false;
                    }
                    TokenKind::Plus => {
                        pieces.push(AsmPiece::Text(String::from("+")));
                        need_space = false;
                    }
                    TokenKind::Minus => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        pieces.push(AsmPiece::Text(String::from("-")));
                        need_space = false;
                    }
                    TokenKind::Star => {
                        pieces.push(AsmPiece::Text(String::from("*")));
                        need_space = false;
                    }
                    TokenKind::Dot => {
                        pieces.push(AsmPiece::Text(String::from(".")));
                        need_space = false;
                    }
                    TokenKind::IntLit(v, _) => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        pieces.push(AsmPiece::Text(format!("{v}")));
                        need_space = true;
                    }
                    TokenKind::StringLit(b) => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        if let Ok(s) = core::str::from_utf8(b) {
                            pieces.push(AsmPiece::Text(String::from(s)));
                        }
                        need_space = true;
                    }
                    k => {
                        if let Some(s) = k.as_ident_str() {
                            if need_space {
                                pieces.push(AsmPiece::Text(String::from(" ")));
                            }
                            pieces.push(AsmPiece::Text(String::from(s)));
                            need_space = true;
                        }
                    }
                }
            }
        }

        let mut text = String::new();
        for p in pieces {
            match p {
                AsmPiece::Text(s) => text.push_str(&s),
                AsmPiece::Var(vi) => text.push_str(&format!("%{vi}")),
            }
        }
        asm_block_stmt(text, vars, Vec::new(), span)
    }

    fn parse_comma_expr(&mut self) -> crate::c3::ast::Expr {
        let first = self.parse_expr();
        if !self.eat(&TokenKind::Comma) {
            return first;
        }
        let start = first.span;
        let mut exprs = alloc::vec![first];
        loop {
            exprs.push(self.parse_expr());
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = exprs.last().map(|e| e.span).unwrap_or(start);
        crate::c3::ast::Expr {
            kind: crate::c3::ast::ExprKind::Comma(exprs),
            span: start.merge(end),
        }
    }

    /// The message of `$error` or `$assert` and its format arguments.
    pub(crate) fn parse_ct_message(&mut self) -> (Expr, Vec<Expr>) {
        let msg = self.parse_expr();
        let mut args = Vec::new();
        while self.eat(&TokenKind::Comma) {
            args.push(self.parse_expr());
        }
        (msg, args)
    }

    fn parse_assert_stmt(&mut self, start: Span, is_ct: bool) -> Stmt {
        self.bump(); // `assert` or `$assert`
        if !is_ct && self.eat(&TokenKind::LParen) {
            let c = self.parse_expr();
            let mut args = Vec::new();
            let msg = if (self.eat(&TokenKind::Comma) || self.eat(&TokenKind::Colon))
                && *self.peek_kind() != TokenKind::RParen
            {
                let m = self.parse_expr();
                while self.eat(&TokenKind::Comma) && *self.peek_kind() != TokenKind::RParen {
                    args.push(self.parse_expr());
                }
                Some(m)
            } else {
                None
            };
            self.expect(&TokenKind::RParen, "`)`");
            let _trailing_attrs = self.parse_attributes();
            let end = self.expect(&TokenKind::Semi, "`;`");
            return Stmt {
                kind: StmtKind::Assert { cond: c, msg, args },
                span: start.merge(end),
            };
        }
        let cond = self.parse_expr();
        let mut args = Vec::new();
        let msg = if self.eat(&TokenKind::Comma) || self.eat(&TokenKind::Colon) {
            let m = self.parse_expr();
            while self.eat(&TokenKind::Comma) {
                args.push(self.parse_expr());
            }
            Some(m)
        } else {
            None
        };
        let end = self.expect(&TokenKind::Semi, "`;`");
        let kind = if is_ct {
            StmtKind::CtAssert {
                cond: Some(cond),
                msg,
                args,
            }
        } else {
            StmtKind::Assert { cond, msg, args }
        };
        Stmt {
            kind,
            span: start.merge(end),
        }
    }

    fn parse_ct_if_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `$if`
        let cond = self.parse_expr();
        self.expect(&TokenKind::Colon, "`:`");
        let mut then_stmts = Vec::new();
        while !self.at_eof() && !matches!(self.peek_kind(), TokenKind::CtElse | TokenKind::CtEndif)
        {
            let before = self.pos;
            then_stmts.push(self.parse_stmt());
            if self.pos == before {
                self.bump();
            }
        }
        let mut else_stmts = Vec::new();
        if self.eat(&TokenKind::CtElse) {
            self.eat(&TokenKind::Colon);
            while !self.at_eof() && *self.peek_kind() != TokenKind::CtEndif {
                let before = self.pos;
                else_stmts.push(self.parse_stmt());
                if self.pos == before {
                    self.bump();
                }
            }
        }
        let end = self.expect(&TokenKind::CtEndif, "`$endif`");
        Stmt {
            kind: StmtKind::CtIf {
                cond,
                then_stmts,
                else_stmts,
            },
            span: start.merge(end),
        }
    }

    fn parse_ct_for_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `$for`
        let has_paren = self.eat(&TokenKind::LParen);
        let (init, cond, step) = self.parse_for_clauses(has_paren);
        if has_paren {
            self.expect(&TokenKind::RParen, "`)`");
        }
        self.eat(&TokenKind::Colon);
        let mut body = Vec::new();
        while !self.at_eof() && !self.depth_exceeded && *self.peek_kind() != TokenKind::CtEndfor {
            let before = self.pos;
            body.push(self.parse_stmt());
            if self.pos == before {
                self.bump();
            }
        }
        let end = self.expect(&TokenKind::CtEndfor, "`$endfor`");
        Stmt {
            kind: StmtKind::CtFor {
                init,
                cond,
                step,
                body,
            },
            span: start.merge(end),
        }
    }

    fn parse_ct_foreach_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `$foreach`
        let has_paren = self.eat(&TokenKind::LParen);
        let first_ct = matches!(
            self.peek_kind(),
            TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
        );
        let (first, _) = self.expect_any_ident("compile-time loop variable");
        let first = if first_ct { format!("${first}") } else { first };
        let (idx_var, val_var) = if self.eat(&TokenKind::Comma) {
            let second_ct = matches!(
                self.peek_kind(),
                TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_)
            );
            let (second, _) = self.expect_any_ident("compile-time loop variable");
            let second = if second_ct {
                format!("${second}")
            } else {
                second
            };
            (Some(first), second)
        } else {
            (None, first)
        };
        self.expect(&TokenKind::Colon, "`:`");
        let iterable = self.parse_expr();
        if has_paren {
            self.expect(&TokenKind::RParen, "`)`");
        }
        self.eat(&TokenKind::Colon);
        let mut body = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::CtEndforeach {
            let before = self.pos;
            body.push(self.parse_stmt());
            if self.pos == before {
                self.bump();
            }
        }
        let end = self.expect(&TokenKind::CtEndforeach, "`$endforeach`");
        Stmt {
            kind: StmtKind::CtForeach {
                idx_var,
                val_var,
                iterable,
                body,
            },
            span: start.merge(end),
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn parse_ct_switch_branches<T: Clone>(
        &mut self,
        mut parse_item: impl FnMut(&mut Self, &mut Vec<T>),
    ) -> (
        Option<crate::c3::ast::Expr>,
        Vec<(Vec<CasePattern>, Vec<T>)>,
        Vec<T>,
        Span,
    ) {
        let expr = if *self.peek_kind() == TokenKind::Colon {
            None
        } else {
            Some(self.parse_expr())
        };
        self.eat(&TokenKind::Colon);
        let mut cases = Vec::new();
        let mut default = Vec::new();
        let mut fallthrough_to_default: Vec<Vec<CasePattern>> = Vec::new();
        let mut saw_default: Option<Span> = None;
        while !self.at_eof() && !self.depth_exceeded && *self.peek_kind() != TokenKind::CtEndswitch
        {
            if self.eat(&TokenKind::CtCase) {
                if let Some(dsp) = saw_default {
                    self.err(dsp, "$default must be last in a $switch.");
                }
                let mut pats = Vec::new();
                loop {
                    loop {
                        let e1 = self.parse_expr();
                        if self.eat(&TokenKind::DotDot) {
                            let e2 = self.parse_expr();
                            pats.push(CasePattern::Range(e1, e2));
                        } else {
                            pats.push(CasePattern::Single(e1));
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
                let mut items = Vec::new();
                while !self.at_eof()
                    && !self.depth_exceeded
                    && !matches!(
                        self.peek_kind(),
                        TokenKind::CtCase | TokenKind::CtDefault | TokenKind::CtEndswitch
                    )
                {
                    parse_item(self, &mut items);
                }
                if items.is_empty() && *self.peek_kind() == TokenKind::CtDefault {
                    fallthrough_to_default.push(pats);
                } else {
                    cases.push((pats, items));
                }
            } else if self.eat(&TokenKind::CtDefault) {
                let cur_dsp = self.prev_span();
                if let Some(dsp) = saw_default {
                    self.err(dsp, "$default must be last in a $switch.");
                } else {
                    saw_default = Some(cur_dsp);
                }
                self.eat(&TokenKind::Colon);
                let mut def_items = Vec::new();
                while !self.at_eof()
                    && !self.depth_exceeded
                    && !matches!(
                        self.peek_kind(),
                        TokenKind::CtCase | TokenKind::CtDefault | TokenKind::CtEndswitch
                    )
                {
                    parse_item(self, &mut def_items);
                }
                for fpats in fallthrough_to_default.drain(..) {
                    cases.push((fpats, def_items.clone()));
                }
                default.extend(def_items);
            } else {
                self.bump();
            }
        }
        let end = self.expect(&TokenKind::CtEndswitch, "`$endswitch`");
        (expr, cases, default, end)
    }

    fn parse_ct_switch_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `$switch`
        let (expr, cases, default, end) = self.parse_ct_switch_branches(|p, out| {
            let before = p.pos;
            out.push(p.parse_stmt());
            if p.pos == before {
                p.bump();
            }
        });
        Stmt {
            kind: StmtKind::CtSwitch {
                expr,
                cases,
                default,
            },
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_local_var_stmt(&mut self, start: Span) -> Stmt {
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
        if self.eat(&TokenKind::Var)
            || (is_const
                && matches!(self.peek_kind(), TokenKind::ConstIdent(_))
                && matches!(self.peek_at(1), TokenKind::Eq | TokenKind::AtIdent(_)))
        {
            let is_ct = matches!(
                self.peek_kind(),
                TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_) | TokenKind::CtTypeIdent(_)
            );
            let (raw, nsp) = self.expect_any_ident("variable name");
            let name = if is_ct { format!("${raw}") } else { raw };
            if is_const && !is_ct && !super::decl::is_valid_const_name(&name) {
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
            if no_init && init.is_some() {
                self.err(nsp, "'@noinit' variables may not have initializers.");
            }
            let end = self.expect(&TokenKind::Semi, "`;`");
            return Stmt {
                kind: StmtKind::VarDecl(VarDecl {
                    name_span: nsp,
                    ty: None,
                    name,
                    is_static,
                    is_tlocal,
                    is_extern: false,
                    is_const,
                    no_init,
                    attrs,
                    init,
                    span: start.merge(end),
                }),
                span: start.merge(end),
            };
        }
        let cur_ty = self.parse_type();
        let mut decls = Vec::new();
        loop {
            let dstart = self.peek().span;
            if !decls.is_empty() && self.looks_like_var_decl() {
                self.err(dstart, "A type cannot be used as a variable name, you must use a different identifier.");
                self.parse_type();
            }
            let is_ct = matches!(
                self.peek_kind(),
                TokenKind::CtIdent(_) | TokenKind::CtConstIdent(_) | TokenKind::CtTypeIdent(_)
            );
            let (raw, nsp) = self.expect_any_ident("variable name");
            let name = if is_ct { format!("${raw}") } else { raw };
            if is_const && !is_ct && !super::decl::is_valid_const_name(&name) {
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
            if no_init && init.is_some() {
                self.err(nsp, "'@noinit' variables may not have initializers.");
            }
            let dend = self.prev_span();
            decls.push(VarDecl {
                name_span: nsp,
                ty: Some(cur_ty.clone()),
                name,
                is_static,
                is_tlocal,
                is_extern: false,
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
        self.finish_var_decls(&mut decls, false);
        if decls.len() == 1 {
            Stmt {
                kind: StmtKind::VarDecl(decls.pop().unwrap()),
                span: start.merge(end),
            }
        } else {
            Stmt {
                kind: StmtKind::MultiVarDecl(decls),
                span: start.merge(end),
            }
        }
    }

    /// The C3 operand syntax: destination first, `$reg` a register, a plain
    /// identifier a variable, `[...]` an address and `(expr)` a value. The
    /// x86-64 lowering writes the operands in AT&T order.
    fn lower_c3_structured_asm(
        &mut self,
        lines: &[Vec<crate::c3::token::Token>],
        span: Span,
        is_arm: bool,
    ) -> Stmt {
        use crate::c3::ast::{TypeExpr, TypeExprKind, UnaryOp};
        enum Piece {
            Text(String),
            Var(usize),
            ExprIn(usize),
        }
        let mut vars: Vec<(String, Span)> = Vec::new();
        let mut extra_inputs: Vec<(String, Expr)> = Vec::new();
        let mut pieces: Vec<Piece> = Vec::new();

        for (li, line) in lines.iter().enumerate() {
            if li > 0 {
                pieces.push(Piece::Text(String::from("\n")));
            }
            let mnemonic = line
                .first()
                .and_then(|t| match &t.kind {
                    TokenKind::Int => Some("int"),
                    other => other.as_ident_str(),
                })
                .unwrap_or("");
            pieces.push(Piece::Text(String::from(mnemonic)));
            if line.len() <= 1 {
                continue;
            }
            let mut raw_ops: Vec<&[crate::c3::token::Token]> = Vec::new();
            let mut seg_start = 1usize;
            let mut depth = 0usize;
            for i in 1..line.len() {
                match line[i].kind {
                    TokenKind::LParen | TokenKind::LBracket => depth += 1,
                    TokenKind::RParen | TokenKind::RBracket => depth = depth.saturating_sub(1),
                    TokenKind::Comma if depth == 0 => {
                        raw_ops.push(&line[seg_start..i]);
                        seg_start = i + 1;
                    }
                    _ => {}
                }
            }
            if seg_start <= line.len() {
                raw_ops.push(&line[seg_start..]);
            }
            let mut op_pieces_list: Vec<Vec<Piece>> = Vec::with_capacity(raw_ops.len());
            for op_toks in &raw_ops {
                let mut cur: Vec<Piece> = Vec::new();
                if op_toks.len() == 1 {
                    match &op_toks[0].kind {
                        TokenKind::CtIdent(r) if is_hw_asm_reg(r) => {
                            cur.push(Piece::Text(if is_arm {
                                r.clone()
                            } else {
                                format!("%%{r}")
                            }));
                        }
                        TokenKind::IntLit(v, _) => {
                            cur.push(Piece::Text(if is_arm {
                                format!("#{v}")
                            } else {
                                format!("${v}")
                            }));
                        }
                        TokenKind::Ident(v) | TokenKind::CtIdent(v) => {
                            if is_hw_asm_reg(v) {
                                cur.push(Piece::Text(if is_arm {
                                    v.clone()
                                } else {
                                    format!("%%{v}")
                                }));
                            } else {
                                let vidx =
                                    vars.iter().position(|x| x.0 == *v).unwrap_or_else(|| {
                                        vars.push((v.clone(), op_toks[0].span));
                                        vars.len() - 1
                                    });
                                cur.push(Piece::Var(vidx));
                            }
                        }
                        _ => {}
                    }
                } else if op_toks.first().is_some_and(|t| t.kind == TokenKind::LParen)
                    && op_toks.last().is_some_and(|t| t.kind == TokenKind::RParen)
                {
                    let mut sub = op_toks[1..op_toks.len() - 1].to_vec();
                    let sp = op_toks[0].span;
                    sub.push(crate::c3::token::Token {
                        kind: TokenKind::Eof,
                        span: sp,
                    });
                    let mut sub_p = Parser::new(sub);
                    let e = sub_p.parse_expr();
                    if !sub_p.at_eof() {
                        sub_p.err(sub_p.peek().span, "unexpected token in asm expression");
                    }
                    self.errors.extend(sub_p.errors);
                    let idx = extra_inputs.len();
                    extra_inputs.push((String::from("r"), e));
                    cur.push(Piece::ExprIn(idx));
                } else if op_toks
                    .first()
                    .is_some_and(|t| t.kind == TokenKind::LBracket)
                    && op_toks
                        .last()
                        .is_some_and(|t| t.kind == TokenKind::RBracket)
                {
                    let inner = &op_toks[1..op_toks.len() - 1];
                    let sp = op_toks[0].span;
                    if inner.len() == 2
                        && inner[0].kind == TokenKind::Amp
                        && let Some(v) = inner[1].kind.as_ident_str()
                    {
                        let addr_e = Expr {
                            kind: ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr: Box::new(Expr {
                                    kind: ExprKind::Ident(String::from(v)),
                                    span: inner[1].span,
                                }),
                            },
                            span: sp,
                        };
                        let idx = extra_inputs.len();
                        extra_inputs.push((String::from("r"), addr_e));
                        if is_arm {
                            cur.push(Piece::Text(String::from("[")));
                            cur.push(Piece::ExprIn(idx));
                            cur.push(Piece::Text(String::from("]")));
                        } else {
                            cur.push(Piece::Text(String::from("(")));
                            cur.push(Piece::ExprIn(idx));
                            cur.push(Piece::Text(String::from(")")));
                        }
                    } else if inner.len() == 1 {
                        if let TokenKind::CtIdent(r) = &inner[0].kind
                            && is_hw_asm_reg(r)
                        {
                            cur.push(Piece::Text(if is_arm {
                                format!("[{r}]")
                            } else {
                                format!("(%%{r})")
                            }));
                        } else if let Some(v) = inner[0].kind.as_ident_str() {
                            let cast_e = Expr {
                                kind: ExprKind::Cast {
                                    ty: TypeExpr {
                                        kind: TypeExprKind::Prim(crate::c3::ast::PrimType::Uptr),
                                        span: inner[0].span,
                                    },
                                    expr: Box::new(Expr {
                                        kind: ExprKind::Ident(String::from(v)),
                                        span: inner[0].span,
                                    }),
                                },
                                span: sp,
                            };
                            let idx = extra_inputs.len();
                            extra_inputs.push((String::from("r"), cast_e));
                            if is_arm {
                                cur.push(Piece::Text(String::from("[")));
                                cur.push(Piece::ExprIn(idx));
                                cur.push(Piece::Text(String::from("]")));
                            } else {
                                cur.push(Piece::Text(String::from("(")));
                                cur.push(Piece::ExprIn(idx));
                                cur.push(Piece::Text(String::from(")")));
                            }
                        }
                    } else if inner.len() == 3
                        && let TokenKind::CtIdent(r) = &inner[0].kind
                        && is_hw_asm_reg(r)
                        && matches!(inner[1].kind, TokenKind::Plus | TokenKind::Minus)
                        && let TokenKind::IntLit(disp, _) = inner[2].kind
                    {
                        let sign = if inner[1].kind == TokenKind::Minus {
                            "-"
                        } else {
                            ""
                        };
                        cur.push(Piece::Text(if is_arm {
                            format!("[{r}, #{sign}{disp}]")
                        } else {
                            format!("{sign}{disp}(%%{r})")
                        }));
                    } else if inner.len() == 7
                        && let Some(base_v) = inner[0].kind.as_ident_str()
                        && inner[1].kind == TokenKind::Plus
                        && let Some(idx_v) = inner[2].kind.as_ident_str()
                        && inner[3].kind == TokenKind::Star
                        && let TokenKind::IntLit(scale, _) = inner[4].kind
                        && matches!(inner[5].kind, TokenKind::Plus | TokenKind::Minus)
                        && let TokenKind::IntLit(disp, _) = inner[6].kind
                    {
                        let b_in = extra_inputs.len();
                        extra_inputs.push((
                            String::from("r"),
                            Expr {
                                kind: ExprKind::Ident(String::from(base_v)),
                                span: inner[0].span,
                            },
                        ));
                        let i_in = extra_inputs.len();
                        extra_inputs.push((
                            String::from("r"),
                            Expr {
                                kind: ExprKind::Ident(String::from(idx_v)),
                                span: inner[2].span,
                            },
                        ));
                        let sign = if inner[5].kind == TokenKind::Minus {
                            "-"
                        } else {
                            ""
                        };
                        cur.push(Piece::Text(format!("{sign}{disp}(")));
                        cur.push(Piece::ExprIn(b_in));
                        cur.push(Piece::Text(String::from(",")));
                        cur.push(Piece::ExprIn(i_in));
                        cur.push(Piece::Text(format!(",{scale})")));
                    }
                }
                op_pieces_list.push(cur);
            }
            if !is_arm && op_pieces_list.len() >= 2 {
                op_pieces_list.reverse();
            }
            pieces.push(Piece::Text(String::from(" ")));
            for (i, op_ps) in op_pieces_list.into_iter().enumerate() {
                if i > 0 {
                    pieces.push(Piece::Text(String::from(", ")));
                }
                pieces.extend(op_ps);
            }
        }

        let n_out = vars.len();
        let mut text = String::new();
        for p in pieces {
            match p {
                Piece::Text(s) => text.push_str(&s),
                Piece::Var(vi) => text.push_str(&format!("%{vi}")),
                Piece::ExprIn(ei) => text.push_str(&format!("%{}", n_out + ei)),
            }
        }
        asm_block_stmt(text, vars, extra_inputs, span)
    }
}

/// The asm statement of an `asm { }` block: each of `vars` a read-write
/// operand `%0`.., then `inputs`.
fn asm_block_stmt(
    template: String,
    vars: Vec<(String, Span)>,
    inputs: Vec<(String, Expr)>,
    span: Span,
) -> Stmt {
    let outputs = (vars.into_iter())
        .map(|(name, span)| {
            let e = Expr {
                kind: ExprKind::Ident(name),
                span,
            };
            (String::from("+r"), e)
        })
        .collect();
    Stmt {
        kind: StmtKind::InlineAsm {
            template: template.into_bytes(),
            outputs,
            inputs,
            clobbers: alloc::vec![String::from("memory")],
            block: true,
        },
        span,
    }
}

fn c3_asm_uses_structured_intel(lines: &[Vec<crate::c3::token::Token>]) -> bool {
    for line in lines {
        for (i, tok) in line.iter().enumerate() {
            if i == 0 {
                continue;
            }
            match &tok.kind {
                TokenKind::CtIdent(r) if is_hw_asm_reg(r) => return true,
                TokenKind::LBracket | TokenKind::LParen | TokenKind::IntLit(_, _) => return true,
                TokenKind::Ident(s) if !is_hw_asm_reg(s) => return true,
                _ => {}
            }
        }
    }
    false
}

fn is_hw_asm_reg(r: &str) -> bool {
    if matches!(
        r,
        "rax"
            | "rbx"
            | "rcx"
            | "rdx"
            | "rsi"
            | "rdi"
            | "rbp"
            | "rsp"
            | "eax"
            | "ebx"
            | "ecx"
            | "edx"
            | "esi"
            | "edi"
            | "ebp"
            | "esp"
            | "ax"
            | "bx"
            | "cx"
            | "dx"
            | "si"
            | "di"
            | "bp"
            | "sp"
            | "al"
            | "bl"
            | "cl"
            | "dl"
            | "ah"
            | "bh"
            | "ch"
            | "dh"
            | "sil"
            | "dil"
            | "bpl"
            | "spl"
            | "cr0"
            | "cr2"
            | "cr3"
            | "cr4"
            | "cr8"
            | "lr"
            | "xzr"
            | "wzr"
    ) {
        return true;
    }
    if let Some(rest) = r
        .strip_prefix("r")
        .or_else(|| r.strip_prefix("xmm"))
        .or_else(|| r.strip_prefix("ymm"))
        .or_else(|| r.strip_prefix("zmm"))
        .or_else(|| r.strip_prefix("x"))
        .or_else(|| r.strip_prefix("w"))
    {
        let digits = rest
            .strip_suffix('d')
            .or_else(|| rest.strip_suffix('w'))
            .or_else(|| rest.strip_suffix('b'))
            .unwrap_or(rest);
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = digits.parse::<u32>()
        {
            return n <= 31;
        }
    }
    false
}
