//! Recursive-descent parser for C3 source files.

mod contracts;
pub(crate) mod decl;
mod expr;
mod stmt;
mod ty;

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{Attribute, DocContractSpec, GenericParam, ImportDecl, ModuleFile, ModuleSection};
use super::diag::{C3Error, Phase};
use super::lexer::lex;
use super::span::Span;
use super::token::{Token, TokenKind};

/// A lowercase attribute is built in. Attribute macros have type names.
fn is_builtin_attribute(name: &str) -> bool {
    matches!(
        name,
        "align"
            | "allow_deprecated"
            | "asmname"
            | "benchmark"
            | "bigendian"
            | "builtin"
            | "callconv"
            | "cname"
            | "compact"
            | "const"
            | "constinit"
            | "deprecated"
            | "dynamic"
            | "export"
            | "feat"
            | "finalizer"
            | "format"
            | "if"
            | "init"
            | "inline"
            | "jump"
            | "link"
            | "littleendian"
            | "local"
            | "maydiscard"
            | "mustinit"
            | "naked"
            | "noalias"
            | "nodiscard"
            | "noinit"
            | "noinline"
            | "nopadding"
            | "norecurse"
            | "noredzone"
            | "noreturn"
            | "nosanitize"
            | "nostackprobe"
            | "nostackprotector"
            | "nostrip"
            | "obfuscate"
            | "operator"
            | "operator_r"
            | "operator_s"
            | "optional"
            | "overlap"
            | "packed"
            | "private"
            | "public"
            | "pure"
            | "reflect"
            | "safeinfer"
            | "safemacro"
            | "section"
            | "simd"
            | "stackprobe"
            | "stackprotector"
            | "tag"
            | "test"
            | "unused"
            | "used"
            | "wasm"
            | "weak"
            | "weaklink"
            | "winmain"
    )
}

/// Parse a C3 source string into a `ModuleFile`.
pub fn parse(source: &str) -> Result<ModuleFile, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new_with_src(tokens, source);
    let file = parser.parse_file();
    if parser.errors.is_empty() {
        Ok(file)
    } else {
        Err(parser.errors)
    }
}

/// Parse a C3 top-level declaration snippet produced by `$expand(...)`.
pub(crate) fn parse_top_decls_snippet(
    source: &str,
) -> Result<Vec<super::ast::TopDecl>, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new_with_src(tokens, source);
    let mut decls = Vec::new();
    while !parser.at_eof() && !parser.depth_exceeded {
        let before = parser.pos;
        let _ = parser.parse_top_decls(&mut decls);
        if parser.pos == before {
            parser.bump();
        }
    }
    if parser.errors.is_empty() {
        Ok(decls)
    } else {
        Err(parser.errors)
    }
}

/// Parse a C3 statement snippet produced by `$expand(...)`.
pub(crate) fn parse_stmts_snippet(source: &str) -> Result<Vec<super::ast::Stmt>, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new_with_src(tokens, source);
    let mut stmts = Vec::new();
    while !parser.at_eof() {
        let before = parser.pos;
        stmts.push(parser.parse_stmt());
        if parser.pos == before {
            parser.bump();
        }
    }
    if parser.errors.is_empty() {
        Ok(stmts)
    } else {
        Err(parser.errors)
    }
}

/// Parse a C3 expression snippet produced by `$expand(...)`.
pub(crate) fn parse_expr_snippet(source: &str) -> Result<super::ast::Expr, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new_with_src(tokens, source);
    let expr = parser.parse_expr();
    if !parser.at_eof() && parser.errors.is_empty() {
        parser.err(parser.peek().span, "Unexpected token after expression.");
    }
    if parser.errors.is_empty() {
        Ok(expr)
    } else {
        Err(parser.errors)
    }
}

#[cfg(debug_assertions)]
const MAX_PARSE_DEPTH: u32 = 64;
#[cfg(not(debug_assertions))]
const MAX_PARSE_DEPTH: u32 = 256;

const MAX_MODULE_NAME: usize = 31;
const MAX_MODULE_PATH: usize = 63;

pub(crate) struct Parser {
    pub(crate) src: String,
    /// The file offset of `src`'s first byte, for a parser over part of a file.
    pub(crate) src_base: u32,
    pub(crate) tokens: Vec<Token>,
    pub(crate) pos: usize,
    pub(crate) errors: Vec<C3Error>,
    pub(crate) depth: u32,
    pub(crate) depth_exceeded: bool,
    pub(crate) grouped_spans: BTreeSet<Span>,
}

impl Parser {
    pub(crate) fn new(tokens: Vec<Token>) -> Self {
        Self::new_with_src(tokens, "")
    }

    pub(crate) fn new_with_src(tokens: Vec<Token>, src: &str) -> Self {
        Self::new_at(tokens, src, 0)
    }

    /// A parser over `src`, the part of a file from offset `base`, whose
    /// tokens' spans are file offsets.
    pub(crate) fn new_at(tokens: Vec<Token>, src: &str, base: u32) -> Self {
        Self {
            src: String::from(src),
            src_base: base,
            tokens,
            pos: 0,
            errors: Vec::new(),
            depth: 0,
            depth_exceeded: false,
            grouped_spans: BTreeSet::new(),
        }
    }

    /// The source text from file offset `lo` to `hi`.
    pub(crate) fn source_text(&self, lo: u32, hi: u32) -> String {
        let lo = lo.saturating_sub(self.src_base) as usize;
        let hi = hi.saturating_sub(self.src_base) as usize;
        self.src.get(lo..hi).map(String::from).unwrap_or_default()
    }

    /// An expression and its source text.
    pub(crate) fn parse_expr_with_text(&mut self) -> (super::ast::Expr, String) {
        let lo = self.peek().span.start;
        let e = self.parse_expr();
        let text = self.source_text(lo, self.prev_span().end);
        (e, text)
    }

    pub(crate) fn count_newlines_between(&self, a: Span, b: Span) -> usize {
        let bytes = self.src.as_bytes();
        let lo = (a.end.saturating_sub(self.src_base) as usize).min(bytes.len());
        let hi = (b.start.saturating_sub(self.src_base) as usize).min(bytes.len());
        if lo >= hi {
            return 0;
        }
        bytes[lo..hi].iter().filter(|&&c| c == b'\n').count()
    }

    pub(crate) fn enter_depth(&mut self) -> bool {
        if self.depth >= MAX_PARSE_DEPTH || self.depth_exceeded {
            if !self.depth_exceeded {
                self.depth_exceeded = true;
                self.err(self.peek().span, "nesting depth limit exceeded");
            }
            return false;
        }
        self.depth += 1;
        true
    }

    pub(crate) fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub(crate) fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("non-empty token stream"))
    }

    pub(crate) fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    pub(crate) fn peek_at(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    pub(crate) fn at_eof(&self) -> bool {
        matches!(self.peek_kind(), TokenKind::Eof)
    }

    pub(crate) fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    pub(crate) fn prev_span(&self) -> Span {
        if self.pos > 0 {
            self.tokens[self.pos - 1].span
        } else {
            Span::DUMMY
        }
    }

    pub(crate) fn eat(&mut self, expected: &TokenKind) -> bool {
        if self.peek_kind() == expected {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, expected: &TokenKind, label: &str) -> Span {
        if self.peek_kind() == expected {
            self.bump().span
        } else {
            let span = self.peek().span;
            self.err(
                span,
                format!("expected {label}, found `{:?}`", self.peek_kind()),
            );
            span
        }
    }

    pub(crate) fn err(&mut self, span: Span, msg: impl Into<String>) {
        self.errors.push(C3Error::new(Phase::Parse, span, msg));
    }

    pub(crate) fn expect_any_ident(&mut self, label: &str) -> (String, Span) {
        let tok = self.peek().clone();
        if let Some(s) = tok.kind.as_ident_str() {
            let name = String::from(s);
            self.bump();
            (name, tok.span)
        } else {
            self.err(
                tok.span,
                format!("expected {label}, found `{:?}`", tok.kind),
            );
            (String::from("<error>"), tok.span)
        }
    }

    pub(crate) fn parse_path(&mut self) -> (Vec<String>, Span) {
        let first_at = matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
        );
        let (first, first_span) = self.expect_any_ident("identifier");
        let first = if first_at { format!("@{first}") } else { first };
        let mut segs = alloc::vec![first];
        let mut span = first_span;
        while self.eat(&TokenKind::Scope) {
            let seg_at = matches!(
                self.peek_kind(),
                TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
            );
            let (seg, seg_span) = self.expect_any_ident("path segment");
            let seg = if seg_at { format!("@{seg}") } else { seg };
            segs.push(seg);
            span = span.merge(seg_span);
        }
        (segs, span)
    }

    pub(crate) fn parse_module_path(&mut self, check_limits: bool) -> (Vec<String>, Span) {
        let mut segs = Vec::new();
        let start = self.peek().span;
        let mut span = start;
        loop {
            let tok = self.peek().clone();
            match tok.kind {
                TokenKind::Ident(s) => {
                    self.bump();
                    if check_limits && s.len() > MAX_MODULE_NAME {
                        self.err(
                            tok.span,
                            format!(
                                "The module name is too long ({} > {MAX_MODULE_NAME}).",
                                s.len()
                            ),
                        );
                    }
                    segs.push(s);
                    span = span.merge(tok.span);
                }
                TokenKind::TypeIdent(_) | TokenKind::ConstIdent(_) => {
                    self.bump();
                    self.err(
                        tok.span,
                        "The elements of a module path must consist of only lower case letters, 0-9 and '_'.",
                    );
                    segs.push(String::from("<error>"));
                    span = span.merge(tok.span);
                }
                _ => {
                    self.err(tok.span, "Expected a lower case module path segment here.");
                    segs.push(String::from("<error>"));
                    break;
                }
            }
            if !self.eat(&TokenKind::Scope) {
                break;
            }
        }
        if check_limits {
            let joined_len: usize =
                segs.iter().map(|s| s.len()).sum::<usize>() + segs.len().saturating_sub(1) * 2;
            if joined_len > MAX_MODULE_PATH {
                self.err(
                    span,
                    format!("The full module path is too long ({joined_len} > {MAX_MODULE_PATH})."),
                );
            }
        }
        (segs, span)
    }

    pub(crate) fn parse_attributes(&mut self) -> Vec<Attribute> {
        let mut attrs = Vec::new();
        while matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
        ) {
            let tok = self.bump();
            let name = String::from(tok.kind.as_ident_str().unwrap_or(""));
            if matches!(tok.kind, TokenKind::AtIdent(_)) && !is_builtin_attribute(&name) {
                self.err(tok.span, "This is not a known valid attribute name.");
            }
            let mut span = tok.span;
            let mut args = Vec::new();
            if self.eat(&TokenKind::LParen) {
                if *self.peek_kind() == TokenKind::RParen {
                    self.err(self.peek().span, "An expression was expected.");
                } else if matches!(name.as_str(), "operator" | "operator_s" | "operator_r") {
                    let op_start = self.peek().span;
                    let op = self.parse_operator_attr_arg();
                    if op.is_some() && *self.peek_kind() != TokenKind::RParen {
                        self.err(op_start, "'operator' requires an operator type argument.");
                        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                            self.bump();
                        }
                    } else if let Some(op_str) = op {
                        args.push(crate::c3::ast::Expr {
                            kind: crate::c3::ast::ExprKind::StringLit(op_str.into_bytes()),
                            span: op_start.merge(self.prev_span()),
                        });
                    } else {
                        self.err(op_start, "Invalid operator in `@operator`.");
                        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                            self.bump();
                        }
                    }
                } else {
                    while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                        args.push(self.parse_expr());
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                let end = self.expect(&TokenKind::RParen, "`)`");
                span = span.merge(end);
            }
            if name == "feat" {
                for arg in &args {
                    self.check_feature_operands(arg);
                }
            }
            attrs.push(Attribute { name, args, span });
        }
        attrs
    }

    /// A feature expression is feature names joined by `!`, `&` and `|`.
    pub(crate) fn check_feature_operands(&mut self, e: &crate::c3::ast::Expr) {
        use crate::c3::ast::{BinaryOp, ExprKind, UnaryOp};
        match &e.kind {
            ExprKind::Ident(name) if decl::is_valid_const_name(name) => {}
            ExprKind::Ident(_) => self.err(
                e.span,
                "A feature name was expected here, features are all uppercase, like 'FOO'.",
            ),
            ExprKind::Path { .. } => self.err(
                e.span,
                "A feature name cannot have a path, did you want to use `@if` instead?",
            ),
            ExprKind::Unary {
                op: UnaryOp::LogNot,
                expr,
            } => self.check_feature_operands(expr),
            ExprKind::Binary {
                op: BinaryOp::BitAnd | BinaryOp::BitOr,
                lhs,
                rhs,
            } => {
                self.check_feature_operands(lhs);
                self.check_feature_operands(rhs);
            }
            _ => self.err(
                e.span,
                "One or more feature names were expected here, like '@feat(MY_FEATURE)'. \
                 Arbitrary expressions are only valid when using `@if`.",
            ),
        }
    }

    fn parse_operator_attr_arg(&mut self) -> Option<String> {
        let s = match self.peek_kind() {
            TokenKind::LBracket => {
                self.bump();
                self.expect(&TokenKind::RBracket, "`]`");
                if self.eat(&TokenKind::Eq) {
                    "[]="
                } else {
                    "[]"
                }
            }
            TokenKind::Amp => {
                self.bump();
                if self.eat(&TokenKind::LBracket) {
                    self.expect(&TokenKind::RBracket, "`]`");
                    "&[]"
                } else {
                    "&"
                }
            }
            TokenKind::Ident(n) if n == "len" => {
                self.bump();
                "len"
            }
            TokenKind::Plus => {
                self.bump();
                "+"
            }
            TokenKind::Minus => {
                self.bump();
                "-"
            }
            TokenKind::Star => {
                self.bump();
                "*"
            }
            TokenKind::Slash => {
                self.bump();
                "/"
            }
            TokenKind::Percent => {
                self.bump();
                "%"
            }
            TokenKind::Pipe => {
                self.bump();
                "|"
            }
            TokenKind::Caret => {
                self.bump();
                "^"
            }
            TokenKind::Tilde => {
                self.bump();
                "~"
            }
            TokenKind::Shl => {
                self.bump();
                "<<"
            }
            TokenKind::Shr => {
                self.bump();
                ">>"
            }
            TokenKind::EqEq => {
                self.bump();
                "=="
            }
            TokenKind::BangEq => {
                self.bump();
                "!="
            }
            TokenKind::Lt => {
                self.bump();
                "<"
            }
            TokenKind::LtEq => {
                self.bump();
                "<="
            }
            TokenKind::Gt => {
                self.bump();
                ">"
            }
            TokenKind::GtEq => {
                self.bump();
                ">="
            }
            TokenKind::PlusEq => {
                self.bump();
                "+="
            }
            TokenKind::MinusEq => {
                self.bump();
                "-="
            }
            TokenKind::StarEq => {
                self.bump();
                "*="
            }
            TokenKind::SlashEq => {
                self.bump();
                "/="
            }
            TokenKind::PercentEq => {
                self.bump();
                "%="
            }
            TokenKind::AmpEq => {
                self.bump();
                "&="
            }
            TokenKind::PipeEq => {
                self.bump();
                "|="
            }
            TokenKind::CaretEq => {
                self.bump();
                "^="
            }
            TokenKind::ShlEq => {
                self.bump();
                "<<="
            }
            TokenKind::ShrEq => {
                self.bump();
                ">>="
            }
            _ => return None,
        };
        Some(String::from(s))
    }

    pub(crate) fn synchronize_top(&mut self) {
        while !self.at_eof() {
            if matches!(
                self.peek_kind(),
                TokenKind::Module
                    | TokenKind::Import
                    | TokenKind::Fn
                    | TokenKind::Extern
                    | TokenKind::Macro
                    | TokenKind::Struct
                    | TokenKind::Union
                    | TokenKind::Enum
                    | TokenKind::Bitstruct
                    | TokenKind::Faultdef
                    | TokenKind::Alias
                    | TokenKind::Typedef
                    | TokenKind::Interface
                    | TokenKind::Const
                    | TokenKind::Tlocal
                    | TokenKind::CtIf
            ) {
                return;
            }
            if self.eat(&TokenKind::Semi) || self.eat(&TokenKind::RBrace) {
                return;
            }
            self.bump();
        }
    }

    fn parse_file(&mut self) -> ModuleFile {
        let mut sections: Vec<ModuleSection> = Vec::new();
        while !self.at_eof() {
            let before = self.pos;
            sections.push(self.parse_section());
            if self.pos == before {
                self.bump();
            }
        }
        // A file whose first declarations precede any `module` is one module.
        if let [first, second, ..] = sections.as_slice()
            && first.name.is_empty()
            && !second.name.is_empty()
            && !(first.decls.is_empty() && first.imports.is_empty())
        {
            let at = first.span;
            self.err(
                at,
                "This file begins with an auto-generated module, which isn't compatible with \
                 having other module sections, please start the file with an explicit 'module'.",
            );
        }
        ModuleFile { sections }
    }

    fn parse_section(&mut self) -> ModuleSection {
        let start = self.peek().span;
        let mut name = Vec::new();
        let mut generic_params = Vec::new();
        let mut attrs = Vec::new();
        let mut sec_docs: Option<Box<DocContractSpec>> = None;

        if matches!(self.peek_kind(), TokenKind::DocComment(_)) {
            let saved = self.pos;
            let mut scan = self.pos;
            while matches!(
                self.tokens.get(scan).map(|t| &t.kind),
                Some(TokenKind::DocComment(_))
            ) {
                scan += 1;
            }
            if matches!(
                self.tokens.get(scan).map(|t| &t.kind),
                Some(TokenKind::Module)
            ) {
                let mut spec = DocContractSpec::default();
                let mut ref_params = Vec::new();
                while let TokenKind::DocComment(body) = self.peek_kind().clone() {
                    let sp = self.bump().span;
                    self.parse_doc_contract_spec(&body, sp, &mut spec, &mut ref_params);
                }
                self.validate_non_callable_contracts(&spec, true);
                sec_docs = Some(Box::new(spec));
            } else {
                self.pos = saved;
            }
        }
        if self.eat(&TokenKind::Module) {
            let (segs, _) = self.parse_module_path(true);
            name = segs;
            generic_params = self.parse_optional_generic_params();
            if generic_params.is_empty()
                && let Some(ref spec) = sec_docs
                && !spec.clauses.is_empty()
            {
                self.err(
                    spec.span.unwrap_or(start),
                    "Contracts on `module` are only allowed on generic modules.",
                );
            }
            attrs = self.parse_attributes();
            self.expect(&TokenKind::Semi, "`;`");
        }

        let mut imports = Vec::new();
        let mut decls = Vec::new();
        while !self.at_eof() && !self.depth_exceeded && *self.peek_kind() != TokenKind::Module {
            if self.eat(&TokenKind::Import) {
                self.parse_import_list(&mut imports);
            } else {
                let before = self.pos;
                let parsed = self.parse_top_decls(&mut decls);
                if self.pos == before {
                    if !parsed {
                        let sp = self.peek().span;
                        self.err(
                            sp,
                            format!("unexpected token at top level: `{:?}`", self.peek_kind()),
                        );
                    }
                    self.bump();
                    self.synchronize_top();
                }
            }
        }
        let end = self.prev_span();
        ModuleSection {
            name,
            generic_params,
            attrs,
            doc_contracts: sec_docs,
            imports,
            decls,
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_optional_generic_params(&mut self) -> Vec<GenericParam> {
        let close = if self.eat(&TokenKind::Lt) {
            TokenKind::Gt
        } else if self.eat(&TokenKind::LBrace) {
            TokenKind::RBrace
        } else {
            return Vec::new();
        };
        let mut generic_params = Vec::new();
        while !self.at_eof() && *self.peek_kind() != close {
            let before = self.pos;
            let is_type = matches!(self.peek_kind(), TokenKind::TypeIdent(_));
            let (pname, pspan) = self.expect_any_ident("generic parameter");
            generic_params.push(GenericParam {
                name: pname,
                is_type,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                self.bump();
            }
        }
        let label = if close == TokenKind::Gt { "`>`" } else { "`}`" };
        self.expect(&close, label);
        generic_params
    }

    fn parse_import_list(&mut self, out: &mut Vec<ImportDecl>) {
        let mut pending = Vec::new();
        loop {
            let (path, span) = self.parse_module_path(true);
            let is_recursive = true;
            let mut is_recursive = is_recursive;
            let item_attrs = self.parse_attributes();
            let item_public = item_attrs.iter().any(|a| a.name == "public");
            if item_attrs.iter().any(|a| a.name == "norecurse") {
                is_recursive = false;
            }
            pending.push((path, is_recursive, item_public, span));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let attrs = self.parse_attributes();
        let trailing_public = attrs.iter().any(|a| a.name == "public");
        let trailing_norecurse = attrs.iter().any(|a| a.name == "norecurse");
        self.expect(&TokenKind::Semi, "`;`");
        for (path, is_recursive, item_public, span) in pending {
            if out.iter().any(|prev| prev.path == path) {
                self.err(span, "Module imported more than once.");
            }
            out.push(ImportDecl {
                path,
                is_public: item_public || trailing_public,
                is_recursive: is_recursive && !trailing_norecurse,
                span,
            });
        }
    }
}
