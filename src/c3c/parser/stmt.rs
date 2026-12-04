//! Statement parsing for the C3 frontend.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::c3c::ast::{
    CasePattern, DeferKind, Expr, ExprKind, IfCond, Stmt, StmtKind, SwitchCase, TryChainElem,
    VarDecl,
};
use crate::c3c::span::Span;
use crate::c3c::token::TokenKind;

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
            TokenKind::CtIf => self.parse_ct_if_stmt(start),
            TokenKind::CtFor => self.parse_ct_for_stmt(start),
            TokenKind::CtForeach => self.parse_ct_foreach_stmt(start),
            TokenKind::CtSwitch => self.parse_ct_switch_stmt(start),
            TokenKind::CtError => {
                self.bump();
                let e = self.parse_expr();
                let end = self.expect(&TokenKind::Semi, "`;`");
                Stmt {
                    kind: StmtKind::CtError(e),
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
            TokenKind::CtTypeof | TokenKind::CtTypefrom | TokenKind::CtEvalType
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
                    op: crate::c3c::ast::AssignOp::Assign,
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
        self.expect(&TokenKind::RParen, "`)`");
        let then_br = Box::new(self.parse_stmt());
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

    fn parse_for_stmt(&mut self, start: Span, label: Option<String>) -> Stmt {
        self.bump(); // `for`
        let label = self.parse_optional_inline_label(label);
        self.expect(&TokenKind::LParen, "`(`");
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
                    let (raw, _) = self.expect_any_ident("variable name");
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
                Some(Box::new(init_stmts.pop().unwrap()))
            } else {
                Some(Box::new(Stmt {
                    kind: StmtKind::Block(init_stmts),
                    span: istart.merge(iend),
                }))
            }
        };
        let cond = if self.eat(&TokenKind::Semi) {
            None
        } else if self.eat(&TokenKind::Var) {
            let vstart = self.prev_span();
            let (name, nsp) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let val = self.parse_expr();
            let vend = val.span;
            self.expect(&TokenKind::Semi, "`;`");
            let vdecl = Stmt {
                kind: StmtKind::VarDecl(VarDecl {
                    ty: None,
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
            let ident_e = crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::Ident(name),
                span: nsp,
            };
            Some(crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::StmtExpr(alloc::vec![
                    vdecl,
                    Stmt {
                        kind: StmtKind::Expr(ident_e),
                        span: nsp,
                    },
                ]),
                span: vstart.merge(vend),
            })
        } else if self.looks_like_typed_var_bind() {
            let vstart = self.peek().span;
            let ty = self.parse_type();
            let (name, nsp) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let val = self.parse_expr();
            let vend = val.span;
            self.expect(&TokenKind::Semi, "`;`");
            let vdecl = Stmt {
                kind: StmtKind::VarDecl(VarDecl {
                    ty: Some(ty),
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
            let ident_e = crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::Ident(name),
                span: nsp,
            };
            Some(crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::StmtExpr(alloc::vec![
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
        let step = if *self.peek_kind() == TokenKind::RParen {
            None
        } else {
            Some(self.parse_comma_expr())
        };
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

    fn parse_foreach_binding(&mut self) -> (Option<crate::c3c::ast::TypeExpr>, bool, String) {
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
                Some(crate::c3c::ast::Expr {
                    kind: crate::c3c::ast::ExprKind::Ident(name),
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

    fn parse_c3_asm_block(&mut self, start: Span) -> Stmt {
        // Collect raw tokens split into `;`-delimited lines so we know operand count per line
        // and can deduplicate `$var` operands across the entire asm block.
        let mut lines: Vec<Vec<crate::c3c::token::Token>> = Vec::new();
        let mut cur_line: Vec<crate::c3c::token::Token> = Vec::new();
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

        if c3_asm_uses_structured_intel(&lines) {
            return self.lower_c3_structured_asm(&lines, start.merge(end));
        }

        enum AsmPiece {
            Text(String),
            Var(usize),
        }
        struct AsmVar {
            name: String,
            span: Span,
            read: bool,
            written: bool,
        }
        let mut vars: Vec<AsmVar> = Vec::new();
        let mut pieces: Vec<AsmPiece> = Vec::new();

        for (li, line) in lines.iter().enumerate() {
            if li > 0 {
                pieces.push(AsmPiece::Text(String::from("\n")));
            }
            let mnemonic = line
                .first()
                .and_then(|t| t.kind.as_ident_str())
                .unwrap_or("");
            let operand_count = line.iter().filter(|t| t.kind == TokenKind::Comma).count() + 1;
            let att_dst_last = is_att_dst_last_mnemonic(mnemonic);
            let dst_is_rw = is_rw_dst_mnemonic(mnemonic);
            let dst_is_wo = is_wo_dst_mnemonic(mnemonic);
            let dst_op_idx = if att_dst_last {
                operand_count.saturating_sub(1)
            } else {
                0
            };

            let mut need_space = false;
            let mut operand_pos = 0usize;
            for (ti, tok) in line.iter().enumerate() {
                if ti > 0 && tok.kind == TokenKind::Comma {
                    pieces.push(AsmPiece::Text(String::from(", ")));
                    need_space = false;
                    operand_pos += 1;
                    continue;
                }
                match &tok.kind {
                    TokenKind::CtIdent(v)
                    | TokenKind::CtConstIdent(v)
                    | TokenKind::CtTypeIdent(v) => {
                        if need_space {
                            pieces.push(AsmPiece::Text(String::from(" ")));
                        }
                        let is_dst = ti > 0 && operand_pos == dst_op_idx;
                        let writes = is_dst && (dst_is_wo || dst_is_rw);
                        let reads = !is_dst || dst_is_rw || (!dst_is_wo && !dst_is_rw);
                        let vidx = if let Some(pos) = vars.iter().position(|x| x.name == *v) {
                            vars[pos].read |= reads;
                            vars[pos].written |= writes;
                            pos
                        } else {
                            let pos = vars.len();
                            vars.push(AsmVar {
                                name: v.clone(),
                                span: tok.span,
                                read: reads,
                                written: writes,
                            });
                            pos
                        };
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

        let mut outputs: Vec<(String, Expr)> = Vec::new();
        let mut inputs: Vec<(String, Expr)> = Vec::new();
        let mut var_slot: Vec<(bool, usize)> = Vec::with_capacity(vars.len());
        for v in vars {
            let expr = Expr {
                kind: ExprKind::Ident(v.name),
                span: v.span,
            };
            if v.written {
                let idx = outputs.len();
                let c = if v.read { "+r" } else { "=r" };
                outputs.push((String::from(c), expr));
                var_slot.push((true, idx));
            } else {
                let idx = inputs.len();
                inputs.push((String::from("r"), expr));
                var_slot.push((false, idx));
            }
        }
        let n_out = outputs.len();
        let mut text = String::new();
        for p in pieces {
            match p {
                AsmPiece::Text(s) => text.push_str(&s),
                AsmPiece::Var(vi) => {
                    let (is_out, idx) = var_slot[vi];
                    let num = if is_out { idx } else { n_out + idx };
                    text.push_str(&format!("%{num}"));
                }
            }
        }
        Stmt {
            kind: StmtKind::InlineAsm {
                template: text.into_bytes(),
                outputs,
                inputs,
                clobbers: alloc::vec![String::from("memory")],
            },
            span: start.merge(end),
        }
    }

    fn parse_comma_expr(&mut self) -> crate::c3c::ast::Expr {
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
        crate::c3c::ast::Expr {
            kind: crate::c3c::ast::ExprKind::Comma(exprs),
            span: start.merge(end),
        }
    }

    fn parse_assert_stmt(&mut self, start: Span, is_ct: bool) -> Stmt {
        self.bump(); // `assert` or `$assert`
        if !is_ct && self.eat(&TokenKind::LParen) {
            let c = self.parse_expr();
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
            StmtKind::CtAssert { cond, msg }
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
                    let (raw, _) = self.expect_any_ident("variable name");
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
                Some(Box::new(init_stmts.pop().unwrap()))
            } else {
                Some(Box::new(Stmt {
                    kind: StmtKind::Block(init_stmts),
                    span: istart.merge(iend),
                }))
            }
        };
        let cond = if self.eat(&TokenKind::Semi) {
            None
        } else if self.eat(&TokenKind::Var) {
            let vstart = self.prev_span();
            let (name, nsp) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let val = self.parse_expr();
            let vend = val.span;
            self.expect(&TokenKind::Semi, "`;`");
            let vdecl = Stmt {
                kind: StmtKind::VarDecl(VarDecl {
                    ty: None,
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
            let ident_e = crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::Ident(name),
                span: nsp,
            };
            Some(crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::StmtExpr(alloc::vec![
                    vdecl,
                    Stmt {
                        kind: StmtKind::Expr(ident_e),
                        span: nsp,
                    },
                ]),
                span: vstart.merge(vend),
            })
        } else if self.looks_like_typed_var_bind() {
            let vstart = self.peek().span;
            let ty = self.parse_type();
            let (name, nsp) = self.expect_any_ident("variable name");
            self.expect(&TokenKind::Eq, "`=`");
            let val = self.parse_expr();
            let vend = val.span;
            self.expect(&TokenKind::Semi, "`;`");
            let vdecl = Stmt {
                kind: StmtKind::VarDecl(VarDecl {
                    ty: Some(ty),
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
            let ident_e = crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::Ident(name),
                span: nsp,
            };
            Some(crate::c3c::ast::Expr {
                kind: crate::c3c::ast::ExprKind::StmtExpr(alloc::vec![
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
        if has_paren {
            self.expect(&TokenKind::RParen, "`)`");
        }
        self.eat(&TokenKind::Colon);
        let mut body = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::CtEndfor {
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

    fn parse_ct_switch_stmt(&mut self, start: Span) -> Stmt {
        self.bump(); // `$switch`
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
        while !self.at_eof() && *self.peek_kind() != TokenKind::CtEndswitch {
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
                let mut stmts = Vec::new();
                while !self.at_eof()
                    && !matches!(
                        self.peek_kind(),
                        TokenKind::CtCase | TokenKind::CtDefault | TokenKind::CtEndswitch
                    )
                {
                    let before = self.pos;
                    stmts.push(self.parse_stmt());
                    if self.pos == before {
                        self.bump();
                    }
                }
                if stmts.is_empty() && *self.peek_kind() == TokenKind::CtDefault {
                    fallthrough_to_default.push(pats);
                } else {
                    cases.push((pats, stmts));
                }
            } else if self.eat(&TokenKind::CtDefault) {
                let cur_dsp = self.prev_span();
                if let Some(dsp) = saw_default {
                    self.err(dsp, "$default must be last in a $switch.");
                } else {
                    saw_default = Some(cur_dsp);
                }
                self.eat(&TokenKind::Colon);
                let mut def_stmts = Vec::new();
                while !self.at_eof()
                    && !matches!(
                        self.peek_kind(),
                        TokenKind::CtCase | TokenKind::CtDefault | TokenKind::CtEndswitch
                    )
                {
                    let before = self.pos;
                    def_stmts.push(self.parse_stmt());
                    if self.pos == before {
                        self.bump();
                    }
                }
                for fpats in fallthrough_to_default.drain(..) {
                    cases.push((fpats, def_stmts.clone()));
                }
                default.extend(def_stmts);
            } else {
                self.bump();
            }
        }
        let end = self.expect(&TokenKind::CtEndswitch, "`$endswitch`");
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
        let mut cur_ty = self.parse_type();
        let mut decls = Vec::new();
        loop {
            let dstart = self.peek().span;
            if !decls.is_empty() && self.looks_like_var_decl() {
                cur_ty = self.parse_type();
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

    fn lower_c3_structured_asm(
        &mut self,
        lines: &[Vec<crate::c3c::token::Token>],
        span: Span,
    ) -> Stmt {
        use crate::c3c::ast::{TypeExpr, TypeExprKind, UnaryOp};
        enum Piece {
            Text(String),
            Var(usize),
            ExprIn(usize),
        }
        struct VarOp {
            name: String,
            span: Span,
            read: bool,
            written: bool,
        }
        let mut vars: Vec<VarOp> = Vec::new();
        let mut extra_inputs: Vec<(String, Expr)> = Vec::new();
        let mut clobbers: Vec<String> = alloc::vec![String::from("memory")];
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
            let mut raw_ops: Vec<&[crate::c3c::token::Token]> = Vec::new();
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
            let is_arm = is_aarch64_only_mnemonic(mnemonic);
            let dst_rw = is_c3_asm_dst_rw(mnemonic);
            let dst_wo = is_c3_asm_dst_wo(mnemonic);
            let mut op_pieces_list: Vec<Vec<Piece>> = Vec::with_capacity(raw_ops.len());
            for (oi, op_toks) in raw_ops.iter().enumerate() {
                let is_dst = oi == 0;
                let mut cur: Vec<Piece> = Vec::new();
                if op_toks.len() == 1 {
                    match &op_toks[0].kind {
                        TokenKind::CtIdent(r) if is_hw_asm_reg(r) => {
                            if is_dst
                                && (dst_wo || dst_rw)
                                && let Some(cl) = hw_reg_clobber_root(r)
                                && !clobbers.iter().any(|c| c == cl)
                            {
                                clobbers.push(String::from(cl));
                            }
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
                                let writes = is_dst && (dst_wo || dst_rw);
                                let reads = !is_dst || dst_rw || (!dst_wo && !dst_rw);
                                let vidx = if let Some(p) = vars.iter().position(|x| x.name == *v) {
                                    vars[p].read |= reads;
                                    vars[p].written |= writes;
                                    p
                                } else {
                                    let p = vars.len();
                                    vars.push(VarOp {
                                        name: v.clone(),
                                        span: op_toks[0].span,
                                        read: reads,
                                        written: writes,
                                    });
                                    p
                                };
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
                    sub.push(crate::c3c::token::Token {
                        kind: TokenKind::Eof,
                        span: sp,
                    });
                    let mut sub_p = Parser::new(sub);
                    let e = sub_p.parse_expr();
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
                                        kind: TypeExprKind::Prim(crate::c3c::ast::PrimType::Uptr),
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

        let mut outputs: Vec<(String, Expr)> = Vec::new();
        let mut inputs: Vec<(String, Expr)> = Vec::new();
        let mut var_slot: Vec<(bool, usize)> = Vec::with_capacity(vars.len());
        for v in vars {
            let expr = Expr {
                kind: ExprKind::Ident(v.name),
                span: v.span,
            };
            if v.written {
                let idx = outputs.len();
                let c = if v.read { "+&r" } else { "=&r" };
                outputs.push((String::from(c), expr));
                var_slot.push((true, idx));
            } else {
                let idx = inputs.len();
                inputs.push((String::from("r"), expr));
                var_slot.push((false, idx));
            }
        }
        let extra_base = inputs.len();
        inputs.extend(extra_inputs);
        let n_out = outputs.len();
        let mut text = String::new();
        for p in pieces {
            match p {
                Piece::Text(s) => text.push_str(&s),
                Piece::Var(vi) => {
                    let (is_out, idx) = var_slot[vi];
                    let num = if is_out { idx } else { n_out + idx };
                    text.push_str(&format!("%{num}"));
                }
                Piece::ExprIn(ei) => {
                    let num = n_out + extra_base + ei;
                    text.push_str(&format!("%{num}"));
                }
            }
        }
        Stmt {
            kind: StmtKind::InlineAsm {
                template: text.into_bytes(),
                outputs,
                inputs,
                clobbers,
            },
            span,
        }
    }
}

fn c3_asm_uses_structured_intel(lines: &[Vec<crate::c3c::token::Token>]) -> bool {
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

fn is_aarch64_only_mnemonic(op: &str) -> bool {
    matches!(
        op,
        "ldr" | "ldrb" | "ldrh" | "str" | "strb" | "strh" | "orr" | "eor" | "svc"
    )
}

fn is_c3_asm_dst_wo(op: &str) -> bool {
    op.starts_with("mov")
        || op.starts_with("lea")
        || op.starts_with("pop")
        || op.starts_with("vadd")
        || op == "in"
}

fn is_c3_asm_dst_rw(op: &str) -> bool {
    op.starts_with("add")
        || op.starts_with("adc")
        || op.starts_with("sub")
        || op.starts_with("sbb")
        || op.starts_with("xor")
        || op.starts_with("and")
        || op.starts_with("or")
        || op.starts_with("imul")
        || op.starts_with("shl")
        || op.starts_with("shr")
        || op.starts_with("sar")
        || op.starts_with("inc")
        || op.starts_with("dec")
        || op.starts_with("neg")
        || op.starts_with("not")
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
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(n) = digits.parse::<u32>() {
                return n <= 31;
            }
        }
    }
    false
}

fn hw_reg_clobber_root(r: &str) -> Option<&'static str> {
    match r {
        "rax" | "eax" | "ax" | "al" | "ah" => Some("rax"),
        "rbx" | "ebx" | "bx" | "bl" | "bh" => Some("rbx"),
        "rcx" | "ecx" | "cx" | "cl" | "ch" => Some("rcx"),
        "rdx" | "edx" | "dx" | "dl" | "dh" => Some("rdx"),
        "rsi" | "esi" | "si" | "sil" => Some("rsi"),
        "rdi" | "edi" | "di" | "dil" => Some("rdi"),
        "r8" | "r8d" | "r8w" | "r8b" => Some("r8"),
        "r9" | "r9d" | "r9w" | "r9b" => Some("r9"),
        "r10" | "r10d" | "r10w" | "r10b" => Some("r10"),
        "r11" | "r11d" | "r11w" | "r11b" => Some("r11"),
        "r12" | "r12d" | "r12w" | "r12b" => Some("r12"),
        "r13" | "r13d" | "r13w" | "r13b" => Some("r13"),
        "r14" | "r14d" | "r14w" | "r14b" => Some("r14"),
        "r15" | "r15d" | "r15w" | "r15b" => Some("r15"),
        "xmm0" => Some("xmm0"),
        "xmm1" => Some("xmm1"),
        "xmm2" => Some("xmm2"),
        "xmm3" => Some("xmm3"),
        "xmm4" => Some("xmm4"),
        "xmm5" => Some("xmm5"),
        "xmm6" => Some("xmm6"),
        "xmm7" => Some("xmm7"),
        _ => None,
    }
}

fn is_att_dst_last_mnemonic(op: &str) -> bool {
    matches!(
        op,
        "movb"
            | "movw"
            | "movl"
            | "movq"
            | "leal"
            | "leaq"
            | "addb"
            | "addw"
            | "addl"
            | "addq"
            | "subb"
            | "subw"
            | "subl"
            | "subq"
            | "xorb"
            | "xorw"
            | "xorl"
            | "xorq"
            | "andb"
            | "andw"
            | "andl"
            | "andq"
            | "orb"
            | "orw"
            | "orl"
            | "orq"
            | "imull"
            | "imulq"
            | "shll"
            | "shlq"
            | "shrl"
            | "shrq"
            | "sarl"
            | "sarq"
    )
}

fn is_wo_dst_mnemonic(op: &str) -> bool {
    matches!(
        op,
        "mov"
            | "movb"
            | "movw"
            | "movl"
            | "movq"
            | "lea"
            | "leal"
            | "leaq"
            | "ldr"
            | "ldrb"
            | "ldrh"
            | "add"
            | "sub"
            | "mul"
            | "and"
            | "orr"
            | "eor"
    )
}

fn is_rw_dst_mnemonic(op: &str) -> bool {
    matches!(
        op,
        "addb"
            | "addw"
            | "addl"
            | "addq"
            | "subb"
            | "subw"
            | "subl"
            | "subq"
            | "xorb"
            | "xorw"
            | "xorl"
            | "xorq"
            | "andb"
            | "andw"
            | "andl"
            | "andq"
            | "orb"
            | "orw"
            | "orl"
            | "orq"
            | "imull"
            | "imulq"
            | "shll"
            | "shlq"
            | "shrl"
            | "shrq"
            | "sarl"
            | "sarq"
            | "inc"
            | "incl"
            | "incq"
            | "dec"
            | "decl"
            | "decq"
            | "neg"
            | "negl"
            | "negq"
            | "not"
            | "notl"
            | "notq"
    )
}
