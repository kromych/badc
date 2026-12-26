use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{
    AsmElement, AsmStmt, AsmString, AstArena, BinaryOp, BlockBody, CaseBranch, CaseLabel,
    CompilationUnit, ConstDecl, ConstructorElement, Decl, DeclId, DeclKind, DefinitionModule,
    Designator, ElsifBranch, Export, Expr, ExprId, ExprKind, FieldList, FormalType, Ident, Import,
    LocalModule, ModuleBlock, ModuleUnit, ParamSection, ProcBlock, ProcBody, ProcDecl, ProcHeading,
    ProcTypeParam, QualIdent, Selector, Stmt, StmtId, StmtKind, Type, TypeDecl, TypeId, TypeKind,
    UnaryOp, UnitKind, VarDecl, VarSpec, Variant,
};
use super::diag::{ErrorKind, ParseError};
use super::lexer::lex_for_target;
use super::span::{LineMap, Span};
use super::token::{Dialect, Pragma, QuoteKind, Token, TokenKind};
use crate::badc_codegen::Target;

const MAX_PARSE_ERRORS: usize = 64;
pub const DEFAULT_MAX_NESTING_DEPTH: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseOptions {
    pub dialect: Dialect,
    pub max_nesting_depth: usize,
    pub defines: Vec<(String, String)>,
    pub undefines: Vec<String>,
    /// The number the unit's spans carry, which names its file.
    pub unit: u32,
    /// The target the conditional-compilation pragmas name; `None` names
    /// none.
    pub target: Option<Target>,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self::iso()
    }
}

impl ParseOptions {
    pub const fn iso() -> Self {
        Self {
            dialect: Dialect::Iso,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            defines: Vec::new(),
            undefines: Vec::new(),
            unit: 0,
            target: None,
        }
    }

    pub const fn pim() -> Self {
        Self {
            dialect: Dialect::Pim,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            defines: Vec::new(),
            undefines: Vec::new(),
            unit: 0,
            target: None,
        }
    }

    /// See [`Self::target`].
    pub const fn with_target(mut self, target: Target) -> Self {
        self.target = Some(target);
        self
    }

    pub const fn with_unit(mut self, unit: u32) -> Self {
        self.unit = unit;
        self
    }

    pub const fn with_max_nesting_depth(mut self, depth: usize) -> Self {
        self.max_nesting_depth = depth;
        self
    }

    pub fn with_define(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.defines.push((name.into(), value.into()));
        self
    }

    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.defines = defines;
        self
    }

    pub fn with_undefine(mut self, name: impl Into<String>) -> Self {
        self.undefines.push(name.into());
        self
    }

    pub fn with_undefines(mut self, undefines: Vec<String>) -> Self {
        self.undefines = undefines;
        self
    }
}

#[derive(Debug, Clone)]
pub struct ParseOutput {
    pub unit: Option<CompilationUnit>,
    pub errors: Vec<ParseError>,
    pub line_map: LineMap,
}

pub fn parse(source: &(impl AsRef<[u8]> + ?Sized)) -> Result<CompilationUnit, Vec<ParseError>> {
    parse_with_options(source, ParseOptions::default())
}

pub fn parse_with_options(
    source: &(impl AsRef<[u8]> + ?Sized),
    options: ParseOptions,
) -> Result<CompilationUnit, Vec<ParseError>> {
    let out = parse_recovering(source, options);
    if out.errors.is_empty() {
        Ok(out.unit.expect("error-free parse must produce a unit"))
    } else {
        Err(out.errors)
    }
}

/// Parse a source given as bytes; a string literal holds the bytes between its quotes.
pub fn parse_recovering(
    source: &(impl AsRef<[u8]> + ?Sized),
    options: ParseOptions,
) -> ParseOutput {
    let source = source.as_ref();
    let line_map = LineMap::new(source);
    let mut lexed = lex_for_target(
        source,
        options.dialect,
        options.target,
        &options.defines,
        &options.undefines,
    );
    let unit = options.unit;
    lexed.tokens.iter_mut().for_each(|t| t.span.unit = unit);
    lexed.pragmas.iter_mut().for_each(|p| p.span.unit = unit);
    lexed.errors.iter_mut().for_each(|e| e.span.unit = unit);
    let mut parser = Parser {
        source,
        tokens: lexed.tokens,
        pos: 0,
        options,
        arena: AstArena::default(),
        errors: lexed.errors,
        depth: 0,
        chain_nodes: 0,
        chain_start: 0,
        seq_depth: 0,
        module_body_seq: None,
        pragmas: lexed.pragmas,
    };
    let kind = parser.parse_compilation_unit();
    let unit = kind.map(|kind| {
        let span = match &kind {
            UnitKind::Definition(m) => m.span,
            UnitKind::Implementation(m) | UnitKind::Program(m) => m.span,
        };
        CompilationUnit {
            kind,
            dialect: parser.options.dialect,
            arena: parser.arena,
            pragmas: parser.pragmas,
            line_map: line_map.clone(),
            span,
        }
    });
    ParseOutput {
        unit,
        errors: parser.errors,
        line_map,
    }
}

struct Parser<'a> {
    source: &'a [u8],
    tokens: Vec<Token>,
    pos: usize,
    options: ParseOptions,
    arena: AstArena,
    errors: Vec<ParseError>,
    depth: usize,
    /// The binary operators parsed so far, and their count when the
    /// innermost simple expression being parsed began. A loop builds an
    /// operator chain, so the nesting depth does not bound its height.
    chain_nodes: u32,
    chain_start: u32,
    /// The statement sequences entered and not left, and the count at
    /// which the sequence is a module body's, where GNU Modula-2's PIM
    /// reads FINALLY as the start of the FINALLY section.
    seq_depth: u32,
    module_body_seq: Option<u32>,
    pragmas: Vec<Pragma>,
}

impl<'a> Parser<'a> {
    fn current(&self) -> Token {
        self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn prev_span(&self) -> Span {
        if self.pos > 0 {
            self.tokens[self.pos - 1].span
        } else {
            self.current().span
        }
    }

    fn peek(&self) -> TokenKind {
        self.current().kind
    }

    fn at(&self, kind: TokenKind) -> bool {
        self.peek() == kind
    }

    fn advance(&mut self) -> Token {
        let tok = self.current();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn eat(&mut self, kind: TokenKind) -> Option<Token> {
        if self.at(kind) {
            Some(self.advance())
        } else {
            None
        }
    }

    fn expect(&mut self, kind: TokenKind) -> Result<Token, ()> {
        if self.at(kind) {
            Ok(self.advance())
        } else {
            let tok = self.current();
            self.error(
                ErrorKind::Syntax,
                tok.span,
                format!(
                    "expected {}, found {}",
                    kind.describe(),
                    tok.kind.describe()
                ),
            );
            Err(())
        }
    }

    fn expect_ident(&mut self) -> Result<Ident, ()> {
        let tok = self.current();
        if tok.kind == TokenKind::Ident {
            self.advance();
            Ok(Ident {
                name: String::from(tok.span.text(self.source)),
                span: tok.span,
            })
        } else {
            self.error(
                ErrorKind::Syntax,
                tok.span,
                format!("expected identifier, found {}", tok.kind.describe()),
            );
            Err(())
        }
    }

    fn error(&mut self, kind: ErrorKind, span: Span, msg: impl Into<String>) {
        if self.errors.len() < MAX_PARSE_ERRORS {
            self.errors.push(ParseError::new(kind, span, msg));
        }
    }

    fn enter_nested(&mut self, span: Span) -> Result<(), ()> {
        self.depth += 1;
        if self.depth > self.options.max_nesting_depth {
            self.depth -= 1;
            self.error(ErrorKind::Limit, span, "maximum nesting depth exceeded");
            return Err(());
        }
        Ok(())
    }

    fn leave_nested(&mut self) {
        self.depth -= 1;
    }

    /// Count an operator a chain adds: an expression holding more of them
    /// than a walk of its tree has stack for is refused.
    fn chain_node(&mut self, span: Span) -> Result<(), ()> {
        self.chain_nodes += 1;
        let most = crate::depth::expr_depth_limit();
        if self.chain_nodes - self.chain_start > most {
            self.error(
                ErrorKind::Limit,
                span,
                format!("expression nesting too deep: more than {most} levels of operands"),
            );
            return Err(());
        }
        Ok(())
    }

    fn check_closing_ident(&mut self, opening: &Ident, kind_name: &str) -> Span {
        match self.expect_ident() {
            Ok(closing) => {
                if closing.name != opening.name {
                    self.error(
                        ErrorKind::Syntax,
                        closing.span,
                        format!(
                            "closing identifier '{}' does not match {kind_name} '{}'",
                            closing.name, opening.name
                        ),
                    );
                }
                closing.span
            }
            Err(()) => self.current().span,
        }
    }

    fn sync_decl(&mut self) {
        while !matches!(
            self.peek(),
            TokenKind::Semicolon
                | TokenKind::Const
                | TokenKind::Type
                | TokenKind::Var
                | TokenKind::Procedure
                | TokenKind::Module
                | TokenKind::Begin
                | TokenKind::Finally
                | TokenKind::End
                | TokenKind::Eof
        ) {
            self.advance();
        }
        self.eat(TokenKind::Semicolon);
    }

    fn sync_stmt(&mut self) {
        while !matches!(
            self.peek(),
            TokenKind::Semicolon
                | TokenKind::End
                | TokenKind::Else
                | TokenKind::Elsif
                | TokenKind::Until
                | TokenKind::Bar
                | TokenKind::Except
                | TokenKind::Finally
                | TokenKind::Eof
        ) {
            self.advance();
        }
    }

    fn sync_field(&mut self) {
        while !matches!(
            self.peek(),
            TokenKind::Semicolon
                | TokenKind::End
                | TokenKind::Bar
                | TokenKind::Else
                | TokenKind::Eof
        ) {
            self.advance();
        }
    }

    fn parse_compilation_unit(&mut self) -> Option<UnitKind> {
        let is_foreign = self.peek() == TokenKind::Ident
            && self.current().span.text(self.source) == "FOREIGN"
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| t.kind == TokenKind::Module);
        let unit = match self.peek() {
            TokenKind::Definition => self.parse_definition_module().map(UnitKind::Definition),
            _ if is_foreign => self.parse_definition_module().map(UnitKind::Definition),
            TokenKind::Implementation => self.parse_module_unit(true).map(UnitKind::Implementation),
            TokenKind::Module => self.parse_module_unit(false).map(UnitKind::Program),
            _ => {
                let tok = self.current();
                self.error(
                    ErrorKind::Syntax,
                    tok.span,
                    format!(
                        "expected 'DEFINITION', 'IMPLEMENTATION', or 'MODULE', found {}",
                        tok.kind.describe()
                    ),
                );
                return None;
            }
        };
        if !self.at(TokenKind::Eof) {
            let tok = self.current();
            self.error(
                ErrorKind::Syntax,
                tok.span,
                format!(
                    "unexpected {} after end of compilation unit",
                    tok.kind.describe()
                ),
            );
        }
        unit
    }

    fn parse_definition_module(&mut self) -> Option<DefinitionModule> {
        let mut foreign = self.peek() == TokenKind::Ident
            && self.current().span.text(self.source) == "FOREIGN"
            || self.ack_foreign_directive();
        let start = if foreign {
            self.advance().span
        } else {
            self.expect(TokenKind::Definition).ok()?.span
        };
        if self.expect(TokenKind::Module).is_err() {
            return None;
        }
        let mut for_c = false;
        if self.at(TokenKind::For)
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| matches!(t.kind, TokenKind::StringLit(_)))
        {
            self.advance();
            for_c = matches!(self.advance().span.text(self.source), "\"C\"" | "'C'");
            foreign = true;
        } else {
            foreign |= self.eat_lang_tag().is_some();
        }
        let name = self.expect_ident().ok()?;
        let _ = self.expect(TokenKind::Semicolon);
        let imports = self.parse_imports();
        let export = if self.at(TokenKind::Export) {
            let exp = self.parse_export().ok();
            // ISO/IEC 10514-1 definition modules export everything they
            // declare; GNU Modula-2 also reads PIM's EXPORT QUALIFIED there.
            if self.options.dialect == Dialect::Iso
                && let Some(ref e) = exp
            {
                self.error(
                    ErrorKind::Dialect,
                    e.span,
                    "EXPORT list in DEFINITION MODULE is not allowed in ISO Modula-2",
                );
            }
            exp
        } else {
            None
        };

        let mut decls = Vec::new();
        while !matches!(self.peek(), TokenKind::End | TokenKind::Eof) {
            let before = self.pos;
            match self.peek() {
                TokenKind::Const => self.parse_const_section(&mut decls),
                TokenKind::Type => self.parse_type_section(&mut decls, true),
                TokenKind::Var => self.parse_var_section(&mut decls),
                TokenKind::Procedure => {
                    let p_start = self.current().span;
                    if let Ok(heading) = self.parse_proc_heading() {
                        let end = self
                            .expect(TokenKind::Semicolon)
                            .map(|t| t.span)
                            .unwrap_or(heading.span);
                        let id = self.arena.alloc_decl(Decl {
                            kind: DeclKind::Proc(ProcDecl {
                                heading,
                                body: ProcBody::Interface,
                            }),
                            span: p_start.merge(end),
                        });
                        decls.push(id);
                    } else {
                        self.sync_decl();
                    }
                }
                _ => {
                    let tok = self.current();
                    self.error(
                        ErrorKind::Syntax,
                        tok.span,
                        format!(
                            "expected 'CONST', 'TYPE', 'VAR', 'PROCEDURE', or 'END' in definition module, found {}",
                            tok.kind.describe()
                        ),
                    );
                    self.sync_decl();
                }
            }
            if self.pos == before && !matches!(self.peek(), TokenKind::End | TokenKind::Eof) {
                self.advance();
            }
        }

        let _ = self.expect(TokenKind::End);
        let end_id_span = self.check_closing_ident(&name, "module");
        let end_span = self
            .expect(TokenKind::Dot)
            .map(|t| t.span)
            .unwrap_or(end_id_span);

        Some(DefinitionModule {
            name,
            for_c,
            foreign,
            imports,
            export,
            decls,
            span: start.merge(end_span),
        })
    }

    fn parse_module_unit(&mut self, is_impl: bool) -> Option<ModuleUnit> {
        let start = if is_impl {
            self.expect(TokenKind::Implementation).ok()?.span
        } else {
            self.current().span
        };
        if self.expect(TokenKind::Module).is_err() {
            return None;
        }
        if is_impl {
            self.eat_lang_tag();
        }
        let name = self.expect_ident().ok()?;
        let priority = self.parse_opt_priority();
        let _ = self.expect(TokenKind::Semicolon);
        let imports = self.parse_imports();
        let block = self.parse_module_block();
        let end_id_span = self.check_closing_ident(&name, "module");
        let end_span = self
            .expect(TokenKind::Dot)
            .map(|t| t.span)
            .unwrap_or(end_id_span);

        Some(ModuleUnit {
            name,
            priority,
            imports,
            block,
            span: start.merge(end_span),
        })
    }

    fn parse_opt_priority(&mut self) -> Option<ExprId> {
        self.eat(TokenKind::LBracket)?;
        let expr = self.parse_expr().ok();
        let _ = self.expect(TokenKind::RBracket);
        expr
    }

    fn parse_imports(&mut self) -> Vec<Import> {
        let mut imports = Vec::new();
        while matches!(self.peek(), TokenKind::From | TokenKind::Import) {
            let before = self.pos;
            match self.parse_import() {
                Ok(imp) => imports.push(imp),
                Err(()) => self.sync_decl(),
            }
            if self.pos == before {
                self.advance();
            }
        }
        imports
    }

    fn parse_import(&mut self) -> Result<Import, ()> {
        let start = self.current().span;
        let from = if self.eat(TokenKind::From).is_some() {
            Some(self.expect_ident()?)
        } else {
            None
        };
        self.expect(TokenKind::Import)?;
        let names = self.parse_ident_list()?;
        let end = self.expect(TokenKind::Semicolon)?.span;
        Ok(Import {
            from,
            names,
            span: start.merge(end),
        })
    }

    fn parse_export(&mut self) -> Result<Export, ()> {
        let start = self.expect(TokenKind::Export)?.span;
        let qualified = self.eat(TokenKind::Qualified).is_some();
        if !qualified
            && self.at(TokenKind::Ident)
            && self.current().span.text(self.source) == "UNQUALIFIED"
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| t.kind == TokenKind::Ident)
        {
            self.advance();
        }
        let names = self.parse_ident_list()?;
        let end = self.expect(TokenKind::Semicolon)?.span;
        Ok(Export {
            qualified,
            names,
            span: start.merge(end),
        })
    }

    fn parse_ident_list(&mut self) -> Result<Vec<Ident>, ()> {
        let mut names = Vec::new();
        names.push(self.expect_ident()?);
        while self.eat(TokenKind::Comma).is_some() {
            names.push(self.expect_ident()?);
        }
        Ok(names)
    }

    fn parse_qual_ident(&mut self) -> Result<QualIdent, ()> {
        let first = self.expect_ident()?;
        self.parse_qual_ident_tail(first)
    }

    fn parse_qual_ident_tail(&mut self, first: Ident) -> Result<QualIdent, ()> {
        let mut span = first.span;
        let mut parts = Vec::new();
        parts.push(first);
        while self.eat(TokenKind::Dot).is_some() {
            let next = self.expect_ident()?;
            span = span.merge(next.span);
            parts.push(next);
        }
        Ok(QualIdent { parts, span })
    }

    fn parse_module_block(&mut self) -> ModuleBlock {
        let start = self.current().span;
        let decls = self.parse_decls();
        let init = if self.at(TokenKind::Begin) {
            let outer = self.module_body_seq.replace(self.seq_depth + 1);
            let body = self.parse_block_body(TokenKind::Begin);
            self.module_body_seq = outer;
            Some(body)
        } else {
            None
        };
        self.retag_finally(false);
        let finally = if self.at(TokenKind::Finally) {
            Some(self.parse_block_body(TokenKind::Finally))
        } else {
            None
        };
        let end = self
            .expect(TokenKind::End)
            .map(|t| t.span)
            .unwrap_or_else(|()| self.current().span);
        ModuleBlock {
            decls,
            init,
            finally,
            span: start.merge(end),
        }
    }

    fn parse_proc_block(&mut self) -> ProcBlock {
        let start = self.current().span;
        let decls = self.parse_decls();
        let body = if self.at(TokenKind::Begin) {
            Some(self.parse_block_body(TokenKind::Begin))
        } else {
            None
        };
        if self.at(TokenKind::Finally) {
            let tok = self.current();
            self.error(
                ErrorKind::Syntax,
                tok.span,
                "'FINALLY' section is only valid in modules, not procedures",
            );
            let _ = self.parse_block_body(TokenKind::Finally);
        }
        let end = self
            .expect(TokenKind::End)
            .map(|t| t.span)
            .unwrap_or_else(|()| self.current().span);
        ProcBlock {
            decls,
            body,
            span: start.merge(end),
        }
    }

    fn parse_block_body(&mut self, opener: TokenKind) -> BlockBody {
        let start = self.advance().span;
        debug_assert!(matches!(opener, TokenKind::Begin | TokenKind::Finally));
        let normal = self.parse_stmt_seq();
        let except = if self.eat(TokenKind::Except).is_some() {
            Some(self.parse_stmt_seq())
        } else {
            None
        };
        let end = self.prev_span();
        BlockBody {
            normal,
            except,
            span: start.merge(end),
        }
    }

    fn parse_decls(&mut self) -> Vec<DeclId> {
        let mut decls = Vec::new();
        self.retag_finally(false);
        while !matches!(
            self.peek(),
            TokenKind::Begin | TokenKind::Finally | TokenKind::End | TokenKind::Eof
        ) {
            let before = self.pos;
            match self.peek() {
                TokenKind::Const => self.parse_const_section(&mut decls),
                TokenKind::Type => self.parse_type_section(&mut decls, false),
                TokenKind::Var => self.parse_var_section(&mut decls),
                TokenKind::Procedure => {
                    if let Ok(id) = self.parse_proc_decl() {
                        decls.push(id);
                    } else {
                        self.sync_decl();
                    }
                }
                TokenKind::Module => {
                    if let Ok(id) = self.parse_local_module() {
                        decls.push(id);
                    } else {
                        self.sync_decl();
                    }
                }
                _ => {
                    let tok = self.current();
                    self.error(
                        ErrorKind::Syntax,
                        tok.span,
                        format!(
                            "expected declaration, 'BEGIN', or 'END', found {}",
                            tok.kind.describe()
                        ),
                    );
                    self.sync_decl();
                }
            }
            if self.pos == before
                && !matches!(
                    self.peek(),
                    TokenKind::Begin | TokenKind::Finally | TokenKind::End | TokenKind::Eof
                )
            {
                self.advance();
            }
            self.retag_finally(false);
        }
        decls
    }

    fn parse_const_section(&mut self, decls: &mut Vec<DeclId>) {
        self.advance();
        while self.at(TokenKind::Ident) && !self.at_finally_section() {
            let before = self.pos;
            if let Ok(id) = self.parse_const_decl() {
                decls.push(id);
            } else {
                self.sync_decl();
            }
            if self.pos == before {
                self.advance();
            }
        }
    }

    fn parse_const_decl(&mut self) -> Result<DeclId, ()> {
        let name = self.expect_ident()?;
        let start = name.span;
        self.expect(TokenKind::Eq)?;
        let value = if self.options.dialect.gm2()
            && self.ident_at(0) == Some("__ATTRIBUTE__")
            && self.ident_at(1) == Some("__BUILTIN__")
        {
            self.parse_real_property()?
        } else {
            self.parse_expr()?
        };
        let end = self.expect(TokenKind::Semicolon)?.span;
        Ok(self.arena.alloc_decl(Decl {
            kind: DeclKind::Const(ConstDecl { name, value }),
            span: start.merge(end),
        }))
    }

    /// The GNU LowLong, LowReal and LowShort definition modules declare
    /// constants as `__ATTRIBUTE__ __BUILTIN__ (( <type, property> ))`.
    fn parse_real_property(&mut self) -> Result<ExprId, ()> {
        let start = self.advance().span;
        self.advance();
        self.expect(TokenKind::LParen)?;
        self.expect(TokenKind::LParen)?;
        self.expect(TokenKind::Lt)?;
        let ty = self.parse_qual_ident()?;
        self.expect(TokenKind::Comma)?;
        let property = self.expect_ident()?;
        self.expect(TokenKind::Gt)?;
        self.expect(TokenKind::RParen)?;
        let end = self.expect(TokenKind::RParen)?.span;
        Ok(self.arena.alloc_expr(Expr {
            kind: ExprKind::RealProperty { ty, property },
            span: start.merge(end),
        }))
    }

    fn parse_type_section(&mut self, decls: &mut Vec<DeclId>, allow_opaque: bool) {
        self.advance();
        while self.at(TokenKind::Ident) && !self.at_finally_section() {
            let before = self.pos;
            if let Ok(id) = self.parse_type_decl(allow_opaque) {
                decls.push(id);
            } else {
                self.sync_decl();
            }
            if self.pos == before {
                self.advance();
            }
        }
    }

    fn parse_type_decl(&mut self, allow_opaque: bool) -> Result<DeclId, ()> {
        let name = self.expect_ident()?;
        let start = name.span;
        let ty = if allow_opaque && self.at(TokenKind::Semicolon) {
            None
        } else {
            self.expect(TokenKind::Eq)?;
            Some(self.parse_declared_type()?)
        };
        let end = self.expect(TokenKind::Semicolon)?.span;
        Ok(self.arena.alloc_decl(Decl {
            kind: DeclKind::Type(TypeDecl { name, ty }),
            span: start.merge(end),
        }))
    }

    fn parse_var_section(&mut self, decls: &mut Vec<DeclId>) {
        self.advance();
        while self.at(TokenKind::Ident) && !self.at_finally_section() {
            let before = self.pos;
            if let Ok(id) = self.parse_var_decl() {
                decls.push(id);
            } else {
                self.sync_decl();
            }
            if self.pos == before {
                self.advance();
            }
        }
    }

    fn parse_var_decl(&mut self) -> Result<DeclId, ()> {
        let mut vars = Vec::new();
        let first = self.parse_var_spec()?;
        let start = first.span;
        vars.push(first);
        while self.eat(TokenKind::Comma).is_some() {
            vars.push(self.parse_var_spec()?);
        }
        self.expect(TokenKind::Colon)?;
        let ty = self.parse_declared_type()?;
        let end = self.expect(TokenKind::Semicolon)?.span;
        Ok(self.arena.alloc_decl(Decl {
            kind: DeclKind::Var(VarDecl { vars, ty }),
            span: start.merge(end),
        }))
    }

    /// Evaluates ACK's `(*$Foreign*)` if it is the last comment before the current token.
    fn ack_foreign_directive(&mut self) -> bool {
        let start = self.current().span.start;
        let Some(p) = self.pragmas.iter_mut().rev().find(|p| p.span.end <= start) else {
            return false;
        };
        let (from, to) = (p.span.start as usize, p.span.end as usize);
        let directive = self.source[from..].starts_with(b"(*$Foreign")
            && self.source[to..start as usize]
                .iter()
                .all(u8::is_ascii_whitespace);
        p.evaluated |= directive;
        directive
    }

    /// A bracketed language tag or attribute list (`["C"]`, `[2]`,
    /// `[EXPORT, OSCall]`): the closing bracket's span, and whether the tag
    /// names the C convention -- XDS's `"C"` or `"StdCall"`.
    fn eat_lang_tag(&mut self) -> Option<(Span, bool)> {
        if !self.at(TokenKind::LBracket) {
            return None;
        }
        let mut i = self.pos + 1;
        let mut count = 0usize;
        let mut c_name = false;
        loop {
            let tok = *self.tokens.get(i)?;
            match tok.kind {
                TokenKind::StringLit(quote) => {
                    let lang = self.string_content(tok, quote);
                    c_name |=
                        lang.eq_ignore_ascii_case(b"C") || lang.eq_ignore_ascii_case(b"StdCall");
                    i += 1;
                }
                TokenKind::IntLit { .. } | TokenKind::Export => {
                    i += 1;
                }
                TokenKind::Ident => {
                    i += 1;
                    while self.tokens.get(i).is_some_and(|t| t.kind == TokenKind::Dot)
                        && self
                            .tokens
                            .get(i + 1)
                            .is_some_and(|t| t.kind == TokenKind::Ident)
                    {
                        i += 2;
                    }
                }
                _ => return None,
            }
            count += 1;
            if self
                .tokens
                .get(i)
                .is_some_and(|t| t.kind == TokenKind::Comma)
            {
                i += 1;
                continue;
            }
            break;
        }
        if count > 0
            && let Some(rb) = self.tokens.get(i)
            && rb.kind == TokenKind::RBracket
        {
            let span = rb.span;
            self.pos = i + 1;
            Some((span, c_name))
        } else {
            None
        }
    }

    fn parse_var_spec(&mut self) -> Result<VarSpec, ()> {
        let name = self.expect_ident()?;
        let mut span = name.span;
        let address = if self.eat(TokenKind::LBracket).is_some() {
            let expr = self.parse_expr()?;
            let rb = self.expect(TokenKind::RBracket)?;
            span = span.merge(rb.span);
            Some(expr)
        } else {
            None
        };
        if let Some(minus) = self.eat(TokenKind::Minus) {
            span = span.merge(minus.span);
        }
        Ok(VarSpec {
            name,
            address,
            span,
        })
    }

    fn parse_proc_decl(&mut self) -> Result<DeclId, ()> {
        let start = self.current().span;
        self.enter_nested(start)?;
        let res = self.parse_proc_decl_inner(start);
        self.leave_nested();
        res
    }

    fn parse_proc_decl_inner(&mut self, start: Span) -> Result<DeclId, ()> {
        let heading = self.parse_proc_heading()?;
        self.expect(TokenKind::Semicolon)?;
        let (body, end_span) = if self.eat(TokenKind::Forward).is_some() {
            let semi = self.expect(TokenKind::Semicolon)?;
            (ProcBody::Forward, semi.span)
        } else {
            let block = self.parse_proc_block();
            let id_span = self.check_closing_ident(&heading.name, "procedure");
            let semi_span = self
                .expect(TokenKind::Semicolon)
                .map(|t| t.span)
                .unwrap_or(id_span);
            (ProcBody::Defined(block), semi_span)
        };
        Ok(self.arena.alloc_decl(Decl {
            kind: DeclKind::Proc(ProcDecl { heading, body }),
            span: start.merge(end_span),
        }))
    }

    fn parse_proc_heading(&mut self) -> Result<ProcHeading, ()> {
        let start = self.expect(TokenKind::Procedure)?.span;
        let mut c_name = self.eat_lang_tag().is_some_and(|(_, c)| c);
        if self.options.dialect.gm2() {
            self.skip_builtin_mark();
        }
        let name = self.expect_ident()?;
        let mut end = name.span;
        let mut params = Vec::new();
        let mut is_variadic = false;
        let mut return_type = None;
        let mut optional_return = false;

        if self.eat(TokenKind::LParen).is_some() {
            if !self.at(TokenKind::RParen) {
                loop {
                    if self.at(TokenKind::DotDot)
                        && self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| t.kind == TokenKind::Dot)
                    {
                        self.advance();
                        self.advance();
                        is_variadic = true;
                        break;
                    }
                    if self.at(TokenKind::Ident)
                        && self.current().span.text(self.source) == "SEQ"
                        && self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| t.kind == TokenKind::Ident)
                    {
                        self.advance();
                        let _ = self.expect_ident()?;
                        self.expect(TokenKind::Colon)?;
                        let _ = self.parse_formal_type()?;
                        is_variadic = true;
                        break;
                    }
                    if self.options.dialect.gm2() && self.at(TokenKind::LBracket) {
                        params.push(self.parse_optional_section()?);
                        break;
                    }
                    params.push(self.parse_fp_section()?);
                    if self.eat(TokenKind::Semicolon).is_none() {
                        break;
                    }
                }
            }
            end = self.expect(TokenKind::RParen)?.span;
            if self.eat(TokenKind::Colon).is_some() {
                let (ret, optional, ret_end) = self.parse_formal_return()?;
                end = ret_end;
                return_type = Some(ret);
                optional_return = optional;
            }
        }
        if let Some((attr_end, c)) = self.eat_lang_tag() {
            end = attr_end;
            c_name |= c;
        }
        if let Some(attr_end) = self.heading_attribute("noreturn")? {
            end = attr_end;
        }

        Ok(ProcHeading {
            name,
            params,
            is_variadic,
            return_type,
            optional_return,
            c_name,
            span: start.merge(end),
        })
    }

    fn ident_at(&self, offset: usize) -> Option<&str> {
        self.tokens
            .get(self.pos + offset)
            .filter(|t| t.kind == TokenKind::Ident)
            .map(|t| t.span.text(self.source))
    }

    /// Skip GNU Modula-2's mark of a procedure the compiler may expand as a
    /// built-in: `__BUILTIN__` or `__INLINE__` in a definition module,
    /// `__ATTRIBUTE__ __BUILTIN__ ((name))` in an implementation. The mark
    /// changes no meaning, and the procedure is called as declared.
    fn skip_builtin_mark(&mut self) {
        let kind = |p: &Self, k: usize| p.tokens.get(p.pos + k).map(|t| t.kind);
        let skip = match self.ident_at(0) {
            Some("__BUILTIN__" | "__INLINE__") if self.ident_at(1).is_some() => 1,
            Some("__ATTRIBUTE__")
                if self.ident_at(1) == Some("__BUILTIN__")
                    && kind(self, 2) == Some(TokenKind::LParen)
                    && kind(self, 3) == Some(TokenKind::LParen)
                    && self.ident_at(4).is_some()
                    && kind(self, 5) == Some(TokenKind::RParen)
                    && kind(self, 6) == Some(TokenKind::RParen) =>
            {
                7
            }
            _ => 0,
        };
        for _ in 0..skip {
            self.advance();
        }
    }

    /// The result type after `:`, and whether it is written `[T]`: under
    /// GNU Modula-2's extensions an optional result, which a call may
    /// discard.
    fn parse_formal_return(&mut self) -> Result<(QualIdent, bool, Span), ()> {
        if self.options.dialect.gm2() && self.eat(TokenKind::LBracket).is_some() {
            let ret = self.parse_qual_ident()?;
            let end = self.expect(TokenKind::RBracket)?.span;
            return Ok((ret, true, end));
        }
        let ret = self.parse_qual_ident()?;
        let end = ret.span;
        Ok((ret, false, end))
    }

    fn parse_fp_section(&mut self) -> Result<ParamSection, ()> {
        let start = self.current().span;
        let is_var = self.eat(TokenKind::Var).is_some();
        let allow_nil = is_var && self.eat_var_nil_tag();
        let mut names = Vec::new();
        names.push(self.expect_ident()?);
        let _ = self.eat(TokenKind::Minus);
        while self.eat(TokenKind::Comma).is_some() {
            names.push(self.expect_ident()?);
            let _ = self.eat(TokenKind::Minus);
        }
        self.expect(TokenKind::Colon)?;
        let ty = self.parse_formal_type()?;
        let span = start.merge(ty.span);
        Ok(ParamSection {
            is_var,
            allow_nil,
            names,
            ty,
            optional: false,
            default: None,
            span,
        })
    }

    /// GNU Modula-2's optional parameter, `[x: T = v]` or `[x: T]`, the
    /// last of a heading's sections: one value parameter and its default.
    fn parse_optional_section(&mut self) -> Result<ParamSection, ()> {
        let start = self.expect(TokenKind::LBracket)?.span;
        let name = self.expect_ident()?;
        self.expect(TokenKind::Colon)?;
        let ty = self.parse_formal_type()?;
        let default = match self.eat(TokenKind::Eq) {
            Some(_) => Some(self.parse_expr()?),
            None => None,
        };
        let end = self.expect(TokenKind::RBracket)?.span;
        Ok(ParamSection {
            is_var: false,
            allow_nil: false,
            names: alloc::vec![name],
            ty,
            optional: true,
            default,
            span: start.merge(end),
        })
    }

    fn eat_var_nil_tag(&mut self) -> bool {
        if self.at(TokenKind::LBracket)
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| t.kind == TokenKind::Ident && t.span.text(self.source) == "NIL")
            && self
                .tokens
                .get(self.pos + 2)
                .is_some_and(|t| t.kind == TokenKind::RBracket)
        {
            self.pos += 3;
            true
        } else {
            false
        }
    }

    /// Only noreturn applies to a heading, and only unused to a parameter.
    fn heading_attribute(&mut self, allowed: &str) -> Result<Option<Span>, ()> {
        if !self.options.dialect.gm2() || !self.at(TokenKind::PragmaOpen) {
            return Ok(None);
        }
        self.advance();
        let name = self.expect_ident()?;
        if name.name != allowed {
            self.error(
                ErrorKind::Syntax,
                name.span,
                format!(
                    "only pragma '{allowed}' is allowed here, found '{}'",
                    name.name
                ),
            );
            return Err(());
        }
        Ok(Some(self.expect(TokenKind::PragmaEnd)?.span))
    }

    fn parse_formal_type(&mut self) -> Result<FormalType, ()> {
        let start = self.current().span;
        let mut dims: u32 = 0;
        while self.eat(TokenKind::Array).is_some() {
            self.expect(TokenKind::Of)?;
            dims += 1;
        }
        let base = self.parse_qual_ident()?;
        let end = self.heading_attribute("unused")?.unwrap_or(base.span);
        let span = start.merge(end);
        if dims > 1 && self.options.dialect.pim() {
            self.error(
                ErrorKind::Dialect,
                span,
                "multi-dimensional open array formal parameters require ISO Modula-2",
            );
        }
        Ok(FormalType {
            open_array_dims: dims,
            base,
            span,
        })
    }

    fn parse_local_module(&mut self) -> Result<DeclId, ()> {
        let start = self.current().span;
        self.enter_nested(start)?;
        let res = self.parse_local_module_inner(start);
        self.leave_nested();
        res
    }

    fn parse_local_module_inner(&mut self, start: Span) -> Result<DeclId, ()> {
        self.expect(TokenKind::Module)?;
        let name = self.expect_ident()?;
        let priority = self.parse_opt_priority();
        self.expect(TokenKind::Semicolon)?;
        let imports = self.parse_imports();
        let export = if self.at(TokenKind::Export) {
            Some(self.parse_export()?)
        } else {
            None
        };
        let block = self.parse_module_block();
        let id_span = self.check_closing_ident(&name, "module");
        let end = self
            .expect(TokenKind::Semicolon)
            .map(|t| t.span)
            .unwrap_or(id_span);
        Ok(self.arena.alloc_decl(Decl {
            kind: DeclKind::LocalModule(LocalModule {
                name,
                priority,
                imports,
                export,
                block,
            }),
            span: start.merge(end),
        }))
    }

    /// The type of a TYPE, variable or field declaration, with gm2's
    /// `<* bytealignment (n) *>` after it.
    fn parse_declared_type(&mut self) -> Result<TypeId, ()> {
        let inner = self.parse_type()?;
        let align = self.parse_byte_alignment()?;
        Ok(self.aligned(inner, align))
    }

    /// A field's type, with gm2's `<* name [ ( n ) ] {, ...} *>` after it:
    /// the first `bytealignment (n)` applies and `unused` forbids selection.
    fn parse_field_type(&mut self) -> Result<(TypeId, bool), ()> {
        let inner = self.parse_type()?;
        if self.eat(TokenKind::PragmaOpen).is_none() {
            return Ok((inner, false));
        }
        let mut align = None;
        let mut unused = false;
        loop {
            let name = self.expect_ident()?;
            let arg = if self.eat(TokenKind::LParen).is_some() {
                let e = self.parse_expr()?;
                self.expect(TokenKind::RParen)?;
                Some(e)
            } else {
                None
            };
            let refused = match (name.name.as_str(), arg) {
                ("bytealignment", Some(e)) => {
                    align.get_or_insert(e);
                    None
                }
                ("bytealignment", None) => Some(String::from(
                    "expecting an expression with the pragma 'bytealignment'",
                )),
                ("unused", None) => {
                    unused = self.options.dialect.gm2();
                    None
                }
                ("unused", Some(_)) => Some(String::from(
                    "not expecting pragma 'unused' to contain an expression",
                )),
                ("noreturn", _) => Some(String::from(
                    "cannot use pragma 'noreturn' on a record field",
                )),
                (other, _) => Some(format!("unknown pragma '{other}'")),
            };
            if let Some(msg) = refused {
                self.error(ErrorKind::Syntax, name.span, msg);
                return Err(());
            }
            if self.eat(TokenKind::Comma).is_none() {
                break;
            }
        }
        self.expect(TokenKind::PragmaEnd)?;
        Ok((self.aligned(inner, align), unused))
    }

    fn aligned(&mut self, inner: TypeId, align: Option<ExprId>) -> TypeId {
        let Some(align) = align else {
            return inner;
        };
        let span = self.arena.types[inner.index()].span.merge(self.prev_span());
        self.arena.alloc_type(Type {
            kind: TypeKind::Aligned { inner, align },
            span,
        })
    }

    /// `<* bytealignment ( ConstExpression ) *>`, when one is next.
    fn parse_byte_alignment(&mut self) -> Result<Option<ExprId>, ()> {
        if self.eat(TokenKind::PragmaOpen).is_none() {
            return Ok(None);
        }
        let name = self.expect_ident()?;
        if name.name != "bytealignment" {
            let msg = format!(
                "expecting bytealignment identifier, rather than {}",
                name.name
            );
            self.error(ErrorKind::Syntax, name.span, msg);
            return Err(());
        }
        self.expect(TokenKind::LParen)?;
        let align = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::PragmaEnd)?;
        Ok(Some(align))
    }

    fn parse_type(&mut self) -> Result<TypeId, ()> {
        let start = self.current().span;
        self.enter_nested(start)?;
        let res = self.parse_type_inner();
        self.leave_nested();
        res
    }

    fn parse_type_inner(&mut self) -> Result<TypeId, ()> {
        match self.peek() {
            TokenKind::Array => {
                let start = self.advance().span;
                let mut indices = Vec::new();
                if self.eat(TokenKind::Of).is_none() {
                    indices.push(self.parse_simple_type()?);
                    while self.eat(TokenKind::Comma).is_some() {
                        indices.push(self.parse_simple_type()?);
                    }
                    self.expect(TokenKind::Of)?;
                }
                let elem = self.parse_type()?;
                let end = self.arena.types[elem.index()].span;
                Ok(self.arena.alloc_type(Type {
                    kind: TypeKind::Array { indices, elem },
                    span: start.merge(end),
                }))
            }
            TokenKind::Record => {
                let start = self.advance().span;
                let default_align = self.parse_byte_alignment()?;
                let fields = self.parse_field_list_seq();
                let end = self.expect(TokenKind::End)?.span;
                Ok(self.arena.alloc_type(Type {
                    kind: TypeKind::Record {
                        fields,
                        default_align,
                    },
                    span: start.merge(end),
                }))
            }
            TokenKind::Set | TokenKind::PackedSet => {
                let tok = self.advance();
                let packed = tok.kind == TokenKind::PackedSet;
                self.expect(TokenKind::Of)?;
                let base = self.parse_simple_type()?;
                let end = self.arena.types[base.index()].span;
                Ok(self.arena.alloc_type(Type {
                    kind: TypeKind::Set { packed, base },
                    span: tok.span.merge(end),
                }))
            }
            TokenKind::Pointer => {
                let start = self.advance().span;
                self.expect(TokenKind::To)?;
                let target = self.parse_type()?;
                let end = self.arena.types[target.index()].span;
                Ok(self.arena.alloc_type(Type {
                    kind: TypeKind::Pointer { target },
                    span: start.merge(end),
                }))
            }
            TokenKind::Procedure => self.parse_proc_type(),
            _ => self.parse_simple_type(),
        }
    }

    fn parse_simple_type(&mut self) -> Result<TypeId, ()> {
        match self.peek() {
            TokenKind::LParen => {
                let start = self.advance().span;
                let names = self.parse_ident_list()?;
                let end = self.expect(TokenKind::RParen)?.span;
                Ok(self.arena.alloc_type(Type {
                    kind: TypeKind::Enum(names),
                    span: start.merge(end),
                }))
            }
            TokenKind::LBracket => self.parse_subrange(None),
            TokenKind::Ident => {
                let qual = self.parse_qual_ident()?;
                if self.at(TokenKind::LBracket) {
                    self.parse_subrange(Some(qual))
                } else {
                    let span = qual.span;
                    Ok(self.arena.alloc_type(Type {
                        kind: TypeKind::Named(qual),
                        span,
                    }))
                }
            }
            _ => {
                let tok = self.current();
                self.error(
                    ErrorKind::Syntax,
                    tok.span,
                    format!("expected type, found {}", tok.kind.describe()),
                );
                Err(())
            }
        }
    }

    fn parse_subrange(&mut self, base: Option<QualIdent>) -> Result<TypeId, ()> {
        let lb = self.expect(TokenKind::LBracket)?;
        let start = base.as_ref().map(|q| q.span).unwrap_or(lb.span);
        let low = self.parse_expr()?;
        self.expect(TokenKind::DotDot)?;
        let high = self.parse_expr()?;
        let rb = self.expect(TokenKind::RBracket)?;
        Ok(self.arena.alloc_type(Type {
            kind: TypeKind::Subrange { base, low, high },
            span: start.merge(rb.span),
        }))
    }

    fn parse_proc_type(&mut self) -> Result<TypeId, ()> {
        let start = self.expect(TokenKind::Procedure)?.span;
        self.eat_lang_tag();
        let mut end = start;
        let mut params = Vec::new();
        let mut return_type = None;
        let mut optional_return = false;

        if self.eat(TokenKind::LParen).is_some() {
            if !self.at(TokenKind::RParen) {
                loop {
                    if self.at(TokenKind::DotDot)
                        && self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| t.kind == TokenKind::Dot)
                    {
                        self.advance();
                        self.advance();
                        break;
                    }
                    if self.at(TokenKind::Ident)
                        && self.current().span.text(self.source) == "SEQ"
                        && self
                            .tokens
                            .get(self.pos + 1)
                            .is_some_and(|t| matches!(t.kind, TokenKind::Ident | TokenKind::Array))
                    {
                        self.advance();
                        let _ = self.parse_formal_type()?;
                        break;
                    }
                    let p_start = self.current().span;
                    let is_var = self.eat(TokenKind::Var).is_some();
                    let allow_nil = is_var && self.eat_var_nil_tag();
                    let ty = self.parse_formal_type()?;
                    let p_span = p_start.merge(ty.span);
                    params.push(ProcTypeParam {
                        is_var,
                        allow_nil,
                        ty,
                        span: p_span,
                    });
                    if self.eat(TokenKind::Comma).is_none() {
                        let semi_vararg = self.at(TokenKind::Semicolon)
                            && self.tokens.get(self.pos + 1).is_some_and(|t| {
                                (t.kind == TokenKind::DotDot
                                    && self
                                        .tokens
                                        .get(self.pos + 2)
                                        .is_some_and(|t2| t2.kind == TokenKind::Dot))
                                    || (t.kind == TokenKind::Ident
                                        && t.span.text(self.source) == "SEQ"
                                        && self.tokens.get(self.pos + 2).is_some_and(|t2| {
                                            matches!(t2.kind, TokenKind::Ident | TokenKind::Array)
                                        }))
                            });
                        if semi_vararg {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
            }
            end = self.expect(TokenKind::RParen)?.span;
            if self.eat(TokenKind::Colon).is_some() {
                let (ret, optional, ret_end) = self.parse_formal_return()?;
                end = ret_end;
                return_type = Some(ret);
                optional_return = optional;
            }
        }
        if let Some((attr_end, _)) = self.eat_lang_tag() {
            end = attr_end;
        }

        Ok(self.arena.alloc_type(Type {
            kind: TypeKind::Procedure {
                params,
                return_type,
                optional_return,
            },
            span: start.merge(end),
        }))
    }

    fn parse_field_list_seq(&mut self) -> Vec<FieldList> {
        let mut fields = Vec::new();
        loop {
            while self.eat(TokenKind::Semicolon).is_some() {}
            if matches!(
                self.peek(),
                TokenKind::End | TokenKind::Bar | TokenKind::Else | TokenKind::Eof
            ) {
                break;
            }
            let before = self.pos;
            let parsed = match self.peek() {
                TokenKind::Case => self.parse_variant_field_list(),
                TokenKind::Ident => self.parse_fixed_field_list(),
                _ => {
                    let tok = self.current();
                    self.error(
                        ErrorKind::Syntax,
                        tok.span,
                        format!(
                            "expected field declaration, 'CASE', or 'END', found {}",
                            tok.kind.describe()
                        ),
                    );
                    Err(())
                }
            };
            match parsed {
                Ok(fl) => {
                    fields.push(fl);
                    if self.eat(TokenKind::Semicolon).is_some() {
                        continue;
                    }
                    if matches!(
                        self.peek(),
                        TokenKind::End | TokenKind::Bar | TokenKind::Else | TokenKind::Eof
                    ) {
                        break;
                    }
                    let tok = self.current();
                    self.error(
                        ErrorKind::Syntax,
                        tok.span,
                        format!(
                            "expected ';' or 'END' after field declaration, found {}",
                            tok.kind.describe()
                        ),
                    );
                    self.sync_field();
                }
                Err(()) => self.sync_field(),
            }
            if self.pos == before
                && !matches!(
                    self.peek(),
                    TokenKind::End | TokenKind::Bar | TokenKind::Else | TokenKind::Eof
                )
            {
                self.advance();
            }
        }
        fields
    }

    fn parse_fixed_field_list(&mut self) -> Result<FieldList, ()> {
        let names = self.parse_ident_list()?;
        let start = names[0].span;
        self.expect(TokenKind::Colon)?;
        let (ty, unused) = self.parse_field_type()?;
        let end = self.prev_span();
        Ok(FieldList::Fixed {
            names,
            ty,
            unused,
            span: start.merge(end),
        })
    }

    fn parse_variant_field_list(&mut self) -> Result<FieldList, ()> {
        let start = self.current().span;
        self.enter_nested(start)?;
        let res = self.parse_variant_field_list_inner();
        self.leave_nested();
        res
    }

    fn parse_variant_field_list_inner(&mut self) -> Result<FieldList, ()> {
        let start = self.expect(TokenKind::Case)?.span;
        let (tag, tag_type) = if self.eat(TokenKind::Colon).is_some() {
            (None, self.parse_qual_ident()?)
        } else {
            let first = self.expect_ident()?;
            if self.eat(TokenKind::Colon).is_some() {
                (Some(first), self.parse_qual_ident()?)
            } else {
                let qual = self.parse_qual_ident_tail(first)?;
                if self.options.dialect == Dialect::Iso {
                    self.error(
                        ErrorKind::Dialect,
                        qual.span,
                        "untagged variant record requires ':' before tag type in ISO Modula-2",
                    );
                }
                (None, qual)
            }
        };
        self.expect(TokenKind::Of)?;

        let mut variants = Vec::new();
        loop {
            if !matches!(
                self.peek(),
                TokenKind::Bar | TokenKind::Else | TokenKind::End | TokenKind::Eof
            ) {
                let v_start = self.current().span;
                match self.parse_case_label_list().and_then(|labels| {
                    self.expect(TokenKind::Colon)?;
                    Ok(labels)
                }) {
                    Ok(labels) => {
                        let fields = self.parse_field_list_seq();
                        let v_end = self.prev_span();
                        variants.push(Variant {
                            labels,
                            fields,
                            span: v_start.merge(v_end),
                        });
                    }
                    Err(()) => {
                        while !matches!(
                            self.peek(),
                            TokenKind::Bar | TokenKind::Else | TokenKind::End | TokenKind::Eof
                        ) {
                            self.advance();
                        }
                    }
                }
            }
            if self.eat(TokenKind::Bar).is_none() {
                break;
            }
        }

        let else_fields = if self.eat(TokenKind::Else).is_some() {
            Some(self.parse_field_list_seq())
        } else {
            None
        };
        let end = self.expect(TokenKind::End)?.span;
        Ok(FieldList::Variant {
            tag,
            tag_type,
            variants,
            else_fields,
            span: start.merge(end),
        })
    }

    fn parse_stmt_seq(&mut self) -> Vec<StmtId> {
        self.seq_depth += 1;
        let stmts = self.parse_stmt_seq_items();
        self.seq_depth -= 1;
        stmts
    }

    fn parse_stmt_seq_items(&mut self) -> Vec<StmtId> {
        let mut stmts = Vec::new();
        loop {
            while self.eat(TokenKind::Semicolon).is_some() {}
            if self.at_body_seq_end() {
                break;
            }
            let before = self.pos;
            match self.parse_stmt() {
                Ok(id) => {
                    stmts.push(id);
                    if self.eat(TokenKind::Semicolon).is_some() {
                        continue;
                    }
                    if self.at_body_seq_end() {
                        break;
                    }
                    let tok = self.current();
                    self.error(
                        ErrorKind::Syntax,
                        tok.span,
                        format!(
                            "expected ';' after statement, found {}",
                            tok.kind.describe()
                        ),
                    );
                    self.sync_stmt();
                }
                Err(()) => self.sync_stmt(),
            }
            if self.pos == before && !self.at_stmt_seq_end() {
                self.advance();
            }
        }
        stmts
    }

    /// Under GNU Modula-2's PIM, which reserves FINALLY where ISO does,
    /// read the identifier FINALLY as the keyword where a module body's
    /// FINALLY section can start: after the declarations, or at a statement
    /// of the module body's own sequence (`at_statement`) unless a
    /// designator statement continues it. PIM keeps it an identifier
    /// everywhere else.
    fn retag_finally(&mut self, at_statement: bool) {
        if self.options.dialect != Dialect::Gm2Pim
            || !self.at(TokenKind::Ident)
            || self.current().span.text(self.source) != "FINALLY"
        {
            return;
        }
        let next = self.tokens.get(self.pos + 1).map(|t| t.kind);
        let continues = matches!(
            next,
            Some(
                TokenKind::Assign
                    | TokenKind::LParen
                    | TokenKind::Dot
                    | TokenKind::LBracket
                    | TokenKind::Caret
            )
        );
        if !(at_statement && continues) {
            self.tokens[self.pos].kind = TokenKind::Finally;
        }
    }

    /// Under GNU Modula-2's PIM, whether the identifier FINALLY here starts
    /// the FINALLY section instead of naming a constant, type or variable:
    /// no `=`, `,` or `:` follows it.
    fn at_finally_section(&self) -> bool {
        self.options.dialect == Dialect::Gm2Pim
            && self.current().span.text(self.source) == "FINALLY"
            && !matches!(
                self.tokens.get(self.pos + 1).map(|t| t.kind),
                Some(TokenKind::Eq | TokenKind::Comma | TokenKind::Colon)
            )
    }

    /// `at_stmt_seq_end`, reading FINALLY first in a module body's sequence.
    fn at_body_seq_end(&mut self) -> bool {
        if self.module_body_seq == Some(self.seq_depth) {
            self.retag_finally(true);
        }
        self.at_stmt_seq_end()
    }

    fn at_stmt_seq_end(&self) -> bool {
        matches!(
            self.peek(),
            TokenKind::End
                | TokenKind::Else
                | TokenKind::Elsif
                | TokenKind::Until
                | TokenKind::Bar
                | TokenKind::Except
                | TokenKind::Finally
                | TokenKind::Eof
        )
    }

    fn parse_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.current().span;
        self.enter_nested(start)?;
        let res = self.parse_stmt_inner();
        self.leave_nested();
        res
    }

    fn parse_stmt_inner(&mut self) -> Result<StmtId, ()> {
        match self.peek() {
            TokenKind::Ident => self.parse_assign_or_call(),
            TokenKind::If => self.parse_if_stmt(),
            TokenKind::Case => self.parse_case_stmt(),
            TokenKind::While => self.parse_while_stmt(),
            TokenKind::Repeat => self.parse_repeat_stmt(),
            TokenKind::Loop => self.parse_loop_stmt(),
            TokenKind::For => self.parse_for_stmt(),
            TokenKind::With => self.parse_with_stmt(),
            TokenKind::Asm => self.parse_asm_stmt(),
            TokenKind::Exit => {
                let span = self.advance().span;
                Ok(self.arena.alloc_stmt(Stmt {
                    kind: StmtKind::Exit,
                    span,
                }))
            }
            TokenKind::Return => {
                let start = self.advance().span;
                let (value, end) = if self.can_start_expr() {
                    let expr = self.parse_expr()?;
                    let end = self.arena.exprs[expr.index()].span;
                    (Some(expr), end)
                } else {
                    (None, start)
                };
                Ok(self.arena.alloc_stmt(Stmt {
                    kind: StmtKind::Return(value),
                    span: start.merge(end),
                }))
            }
            TokenKind::Retry => {
                let span = self.advance().span;
                Ok(self.arena.alloc_stmt(Stmt {
                    kind: StmtKind::Retry,
                    span,
                }))
            }
            _ => {
                let tok = self.current();
                self.error(
                    ErrorKind::Syntax,
                    tok.span,
                    format!("expected statement, found {}", tok.kind.describe()),
                );
                Err(())
            }
        }
    }

    fn parse_assign_or_call(&mut self) -> Result<StmtId, ()> {
        // `FUNC <call>;`, an extension, calls a function procedure and discards
        // its result
        // of a function procedure in statement position.
        if self.at(TokenKind::Ident)
            && self.current().span.text(self.source) == "FUNC"
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|t| t.kind == TokenKind::Ident)
        {
            let func_span = self.advance().span;
            return self.parse_discard_call(func_span);
        }
        let target = self.parse_designator()?;
        let start = target.span;
        if self.at(TokenKind::Ident)
            && target.base.name == "SYSTEM"
            && matches!(
                target.selectors.as_slice(),
                [Selector::Field(f)] if f.name == "FUNC"
            )
        {
            return self.parse_discard_call(start);
        }
        if self.eat(TokenKind::Assign).is_some() {
            let value = self.parse_expr()?;
            let end = self.arena.exprs[value.index()].span;
            Ok(self.arena.alloc_stmt(Stmt {
                kind: StmtKind::Assign { target, value },
                span: start.merge(end),
            }))
        } else if self.at(TokenKind::LParen) {
            let (args, end) = self.parse_actual_params()?;
            Ok(self.arena.alloc_stmt(Stmt {
                kind: StmtKind::Call {
                    callee: target,
                    args,
                    has_parens: true,
                    discard_result: false,
                },
                span: start.merge(end),
            }))
        } else {
            Ok(self.arena.alloc_stmt(Stmt {
                kind: StmtKind::Call {
                    callee: target,
                    args: Vec::new(),
                    has_parens: false,
                    discard_result: false,
                },
                span: start,
            }))
        }
    }

    fn parse_discard_call(&mut self, start: Span) -> Result<StmtId, ()> {
        let callee = self.parse_designator()?;
        if self.at(TokenKind::LParen) {
            let (args, end) = self.parse_actual_params()?;
            Ok(self.arena.alloc_stmt(Stmt {
                kind: StmtKind::Call {
                    callee,
                    args,
                    has_parens: true,
                    discard_result: true,
                },
                span: start.merge(end),
            }))
        } else {
            let end = callee.span;
            Ok(self.arena.alloc_stmt(Stmt {
                kind: StmtKind::Call {
                    callee,
                    args: Vec::new(),
                    has_parens: false,
                    discard_result: true,
                },
                span: start.merge(end),
            }))
        }
    }

    fn parse_if_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::If)?.span;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::Then)?;
        let then_body = self.parse_stmt_seq();
        let mut elsifs = Vec::new();
        while self.at(TokenKind::Elsif) {
            let ef_start = self.advance().span;
            let ef_cond = self.parse_expr()?;
            self.expect(TokenKind::Then)?;
            let ef_body = self.parse_stmt_seq();
            let ef_end = self.prev_span();
            elsifs.push(ElsifBranch {
                cond: ef_cond,
                body: ef_body,
                span: ef_start.merge(ef_end),
            });
        }
        let else_body = if self.eat(TokenKind::Else).is_some() {
            Some(self.parse_stmt_seq())
        } else {
            None
        };
        let end = self.expect(TokenKind::End)?.span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            },
            span: start.merge(end),
        }))
    }

    fn parse_case_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::Case)?.span;
        let expr = self.parse_expr()?;
        self.expect(TokenKind::Of)?;

        let mut branches = Vec::new();
        loop {
            if !matches!(
                self.peek(),
                TokenKind::Bar | TokenKind::Else | TokenKind::End | TokenKind::Eof
            ) {
                let b_start = self.current().span;
                match self.parse_case_label_list().and_then(|labels| {
                    self.expect(TokenKind::Colon)?;
                    Ok(labels)
                }) {
                    Ok(labels) => {
                        let body = self.parse_stmt_seq();
                        let b_end = self.prev_span();
                        branches.push(CaseBranch {
                            labels,
                            body,
                            span: b_start.merge(b_end),
                        });
                    }
                    Err(()) => {
                        while !matches!(
                            self.peek(),
                            TokenKind::Bar | TokenKind::Else | TokenKind::End | TokenKind::Eof
                        ) {
                            self.advance();
                        }
                    }
                }
            }
            if self.eat(TokenKind::Bar).is_none() {
                break;
            }
        }

        let else_body = if self.eat(TokenKind::Else).is_some() {
            Some(self.parse_stmt_seq())
        } else {
            None
        };
        let end = self.expect(TokenKind::End)?.span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::Case {
                expr,
                branches,
                else_body,
            },
            span: start.merge(end),
        }))
    }

    fn parse_case_label_list(&mut self) -> Result<Vec<CaseLabel>, ()> {
        let mut labels = Vec::new();
        loop {
            let low = self.parse_expr()?;
            let low_span = self.arena.exprs[low.index()].span;
            if self.eat(TokenKind::DotDot).is_some() {
                let high = self.parse_expr()?;
                let high_span = self.arena.exprs[high.index()].span;
                labels.push(CaseLabel::Range {
                    low,
                    high,
                    span: low_span.merge(high_span),
                });
            } else {
                labels.push(CaseLabel::Single(low));
            }
            if self.eat(TokenKind::Comma).is_none() {
                break;
            }
        }
        Ok(labels)
    }

    fn parse_while_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::While)?.span;
        let cond = self.parse_expr()?;
        self.expect(TokenKind::Do)?;
        let body = self.parse_stmt_seq();
        let end = self.expect(TokenKind::End)?.span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::While { cond, body },
            span: start.merge(end),
        }))
    }

    fn parse_repeat_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::Repeat)?.span;
        let body = self.parse_stmt_seq();
        self.expect(TokenKind::Until)?;
        let until = self.parse_expr()?;
        let end = self.arena.exprs[until.index()].span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::Repeat { body, until },
            span: start.merge(end),
        }))
    }

    fn parse_loop_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::Loop)?.span;
        let body = self.parse_stmt_seq();
        let end = self.expect(TokenKind::End)?.span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::Loop { body },
            span: start.merge(end),
        }))
    }

    fn parse_for_stmt(&mut self) -> Result<StmtId, ()> {
        let start_span = self.expect(TokenKind::For)?.span;
        let var = self.expect_ident()?;
        self.expect(TokenKind::Assign)?;
        let start = self.parse_expr()?;
        self.expect(TokenKind::To)?;
        let end = self.parse_expr()?;
        let step = if self.eat(TokenKind::By).is_some() {
            Some(self.parse_expr()?)
        } else {
            None
        };
        self.expect(TokenKind::Do)?;
        let body = self.parse_stmt_seq();
        let end_span = self.expect(TokenKind::End)?.span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            },
            span: start_span.merge(end_span),
        }))
    }

    fn parse_with_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::With)?.span;
        let target = self.parse_designator()?;
        self.expect(TokenKind::Do)?;
        let body = self.parse_stmt_seq();
        let end = self.expect(TokenKind::End)?.span;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::With { target, body },
            span: start.merge(end),
        }))
    }

    /// GNU Modula-2's assembly statement (the gm2 manual's EBNF):
    /// `AsmStatement := 'ASM' ['VOLATILE'] '(' AsmOperands ')'`,
    /// `AsmOperands := string [':' AsmList [':' AsmList [':' TrashList]]]`,
    /// `AsmList := [AsmElement] {',' AsmElement}`,
    /// `AsmElement := ['[' Ident ']'] string '(' Expression ')'` and
    /// `TrashList := [string] {',' string}`.
    fn parse_asm_stmt(&mut self) -> Result<StmtId, ()> {
        let start = self.expect(TokenKind::Asm)?.span;
        let volatile = self.eat(TokenKind::Volatile).is_some();
        self.expect(TokenKind::LParen)?;
        let template = self.expect_asm_string()?;
        let mut lists: [Vec<AsmElement>; 2] = [Vec::new(), Vec::new()];
        let mut clobbers = Vec::new();
        let mut sections = 0;
        while sections < 3 && self.eat(TokenKind::Colon).is_some() {
            if sections == 2 {
                if matches!(self.peek(), TokenKind::StringLit(_)) {
                    clobbers.push(self.expect_asm_string()?);
                    while self.eat(TokenKind::Comma).is_some() {
                        clobbers.push(self.expect_asm_string()?);
                    }
                }
            } else if matches!(self.peek(), TokenKind::StringLit(_) | TokenKind::LBracket) {
                lists[sections].push(self.parse_asm_element()?);
                while self.eat(TokenKind::Comma).is_some() {
                    lists[sections].push(self.parse_asm_element()?);
                }
            }
            sections += 1;
        }
        let end = self.expect(TokenKind::RParen)?.span;
        let [outputs, inputs] = lists;
        Ok(self.arena.alloc_stmt(Stmt {
            kind: StmtKind::Asm(AsmStmt {
                volatile,
                template,
                outputs,
                inputs,
                clobbers,
                basic: sections == 0,
            }),
            span: start.merge(end),
        }))
    }

    fn parse_asm_element(&mut self) -> Result<AsmElement, ()> {
        let start = self.current().span;
        let name = if self.eat(TokenKind::LBracket).is_some() {
            let name = self.expect_ident()?;
            self.expect(TokenKind::RBracket)?;
            Some(name)
        } else {
            None
        };
        let constraint = self.expect_asm_string()?;
        self.expect(TokenKind::LParen)?;
        let expr = self.parse_expr()?;
        let end = self.expect(TokenKind::RParen)?.span;
        Ok(AsmElement {
            name,
            constraint,
            expr,
            span: start.merge(end),
        })
    }

    fn expect_asm_string(&mut self) -> Result<AsmString, ()> {
        let tok = self.current();
        let TokenKind::StringLit(quote) = tok.kind else {
            self.error(
                ErrorKind::Syntax,
                tok.span,
                format!("expected string literal, found {}", tok.kind.describe()),
            );
            return Err(());
        };
        self.advance();
        Ok(AsmString {
            value: String::from_utf8_lossy(&self.string_content(tok, quote)).into_owned(),
            span: tok.span,
        })
    }

    fn can_start_expr(&self) -> bool {
        matches!(
            self.peek(),
            TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::Not
                | TokenKind::LParen
                | TokenKind::LBrace
                | TokenKind::Array
                | TokenKind::Ident
                | TokenKind::IntLit { .. }
                | TokenKind::RealLit(_)
                | TokenKind::CharLit(_)
                | TokenKind::StringLit(_)
        )
    }

    fn parse_expr(&mut self) -> Result<ExprId, ()> {
        let lhs = self.parse_simple_expr()?;
        let rel = match self.peek() {
            TokenKind::Eq => BinaryOp::Eq,
            TokenKind::Ne => BinaryOp::Ne,
            TokenKind::Lt => BinaryOp::Lt,
            TokenKind::Le => BinaryOp::Le,
            TokenKind::Gt => BinaryOp::Gt,
            TokenKind::Ge => BinaryOp::Ge,
            TokenKind::In => BinaryOp::In,
            _ => return Ok(lhs),
        };
        self.advance();
        let rhs = self.parse_simple_expr()?;
        let span = self.arena.exprs[lhs.index()]
            .span
            .merge(self.arena.exprs[rhs.index()].span);
        Ok(self.arena.alloc_expr(Expr {
            kind: ExprKind::Binary { op: rel, lhs, rhs },
            span,
        }))
    }

    fn parse_simple_expr(&mut self) -> Result<ExprId, ()> {
        let start = core::mem::replace(&mut self.chain_start, self.chain_nodes);
        let res = self.parse_simple_expr_inner();
        self.chain_start = start;
        res
    }

    fn parse_simple_expr_inner(&mut self) -> Result<ExprId, ()> {
        let unary = match self.peek() {
            TokenKind::Plus => Some((UnaryOp::Plus, self.advance().span)),
            TokenKind::Minus => Some((UnaryOp::Minus, self.advance().span)),
            _ => None,
        };
        let mut lhs = self.parse_term()?;
        if let Some((op, sign_span)) = unary {
            let span = sign_span.merge(self.arena.exprs[lhs.index()].span);
            lhs = self.arena.alloc_expr(Expr {
                kind: ExprKind::Unary { op, operand: lhs },
                span,
            });
        }
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                TokenKind::Or => BinaryOp::Or,
                TokenKind::Ident => match self.current().span.text(self.source) {
                    "BOR" => BinaryOp::BitOr,
                    "BXOR" => BinaryOp::BitXor,
                    _ => break,
                },
                _ => break,
            };
            self.chain_node(self.current().span)?;
            self.advance();
            let rhs = self.parse_term()?;
            let span = self.arena.exprs[lhs.index()]
                .span
                .merge(self.arena.exprs[rhs.index()].span);
            lhs = self.arena.alloc_expr(Expr {
                kind: ExprKind::Binary { op, lhs, rhs },
                span,
            });
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<ExprId, ()> {
        let mut lhs = self.parse_factor()?;
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::RealDiv,
                TokenKind::Div => BinaryOp::IntDiv,
                TokenKind::Mod => BinaryOp::Mod,
                TokenKind::Rem => BinaryOp::Rem,
                TokenKind::And => BinaryOp::And,
                TokenKind::Ident if self.current().span.text(self.source) == "BAND" => {
                    BinaryOp::BitAnd
                }
                _ => break,
            };
            self.chain_node(self.current().span)?;
            self.advance();
            let rhs = self.parse_factor()?;
            let span = self.arena.exprs[lhs.index()]
                .span
                .merge(self.arena.exprs[rhs.index()].span);
            lhs = self.arena.alloc_expr(Expr {
                kind: ExprKind::Binary { op, lhs, rhs },
                span,
            });
        }
        Ok(lhs)
    }

    fn parse_factor(&mut self) -> Result<ExprId, ()> {
        let start = self.current().span;
        self.enter_nested(start)?;
        let res = self.parse_factor_inner();
        self.leave_nested();
        res
    }

    fn parse_factor_inner(&mut self) -> Result<ExprId, ()> {
        let tok = self.current();
        match tok.kind {
            TokenKind::IntLit { value, radix } => {
                self.advance();
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::Int { value, radix },
                    span: tok.span,
                }))
            }
            TokenKind::RealLit(_) => {
                self.advance();
                let text = &self.source[tok.span.start as usize..tok.span.end as usize];
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::Real(String::from_utf8_lossy(text).into_owned()),
                    span: tok.span,
                }))
            }
            TokenKind::CharLit(c) => {
                self.advance();
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::Char(c),
                    span: tok.span,
                }))
            }
            TokenKind::StringLit(quote) => {
                self.advance();
                let value = self.string_content(tok, quote);
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::String { value, quote },
                    span: tok.span,
                }))
            }
            TokenKind::LBrace => self.parse_constructor(None),
            TokenKind::Array => {
                self.advance();
                self.expect(TokenKind::Of)?;
                let elem_ty = self.parse_qual_ident()?;
                let (elements, rb) = self.parse_constructor_body()?;
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::OpenArrayCtor { elem_ty, elements },
                    span: tok.span.merge(rb),
                }))
            }
            TokenKind::Not => {
                self.advance();
                let operand = self.parse_factor()?;
                let end = self.arena.exprs[operand.index()].span;
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Not,
                        operand,
                    },
                    span: tok.span.merge(end),
                }))
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                let end = self.expect(TokenKind::RParen)?.span;
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::Paren(inner),
                    span: tok.span.merge(end),
                }))
            }
            TokenKind::Ident
                if tok.span.text(self.source) == "BNOT"
                    && self.tokens.get(self.pos + 1).is_some_and(|t| {
                        matches!(
                            t.kind,
                            TokenKind::Ident
                                | TokenKind::IntLit { .. }
                                | TokenKind::CharLit(_)
                                | TokenKind::LParen
                                | TokenKind::Not
                        )
                    }) =>
            {
                self.advance();
                let operand = self.parse_factor()?;
                let end = self.arena.exprs[operand.index()].span;
                Ok(self.arena.alloc_expr(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::BitNot,
                        operand,
                    },
                    span: tok.span.merge(end),
                }))
            }
            TokenKind::Ident => {
                let desig = self.parse_designator()?;
                if self.at(TokenKind::LBrace) {
                    match desig.into_qual_ident() {
                        Ok(qual) => self.parse_constructor(Some(qual)),
                        Err(d) => {
                            self.error(
                                ErrorKind::Syntax,
                                d.span,
                                "value constructor type must be a qualified identifier",
                            );
                            self.parse_constructor(None)
                        }
                    }
                } else if self.at(TokenKind::LParen) {
                    let start = desig.span;
                    let (args, end) = self.parse_actual_params()?;
                    Ok(self.arena.alloc_expr(Expr {
                        kind: ExprKind::Call {
                            callee: desig,
                            args,
                        },
                        span: start.merge(end),
                    }))
                } else {
                    let span = desig.span;
                    Ok(self.arena.alloc_expr(Expr {
                        kind: ExprKind::Designator(desig),
                        span,
                    }))
                }
            }
            _ => {
                self.error(
                    ErrorKind::Syntax,
                    tok.span,
                    format!("expected expression, found {}", tok.kind.describe()),
                );
                Err(())
            }
        }
    }

    /// The bytes between a string literal's quotes, one per source byte.
    fn string_content(&self, tok: Token, quote: QuoteKind) -> Vec<u8> {
        let s = (tok.span.start as usize).min(self.source.len());
        let e = (tok.span.end as usize).min(self.source.len()).max(s);
        let raw = &self.source[s..e];
        let q = match quote {
            QuoteKind::Single => b'\'',
            QuoteKind::Double => b'"',
        };
        let inner = raw.strip_prefix(&[q]).unwrap_or(raw);
        let inner = inner.strip_suffix(&[q]).unwrap_or(inner);
        inner.to_vec()
    }

    fn parse_constructor(&mut self, ty: Option<QualIdent>) -> Result<ExprId, ()> {
        let lb_span = self.current().span;
        let start = ty.as_ref().map(|q| q.span).unwrap_or(lb_span);
        let (elements, rb) = self.parse_constructor_body()?;
        Ok(self.arena.alloc_expr(Expr {
            kind: ExprKind::Constructor { ty, elements },
            span: start.merge(rb),
        }))
    }

    fn parse_constructor_body(&mut self) -> Result<(Vec<ConstructorElement>, Span), ()> {
        self.expect(TokenKind::LBrace)?;
        let mut elements = Vec::new();
        if !self.at(TokenKind::RBrace) {
            loop {
                let first = self.parse_expr()?;
                let first_span = self.arena.exprs[first.index()].span;
                if self.eat(TokenKind::DotDot).is_some() {
                    let high = self.parse_expr()?;
                    let high_span = self.arena.exprs[high.index()].span;
                    elements.push(ConstructorElement::Range {
                        low: first,
                        high,
                        span: first_span.merge(high_span),
                    });
                } else if let Some(by_tok) = self.eat(TokenKind::By) {
                    if self.options.dialect.pim() {
                        self.error(
                            ErrorKind::Dialect,
                            by_tok.span,
                            "repetition with 'BY' in value constructors requires ISO Modula-2",
                        );
                    }
                    let count = self.parse_expr()?;
                    let count_span = self.arena.exprs[count.index()].span;
                    elements.push(ConstructorElement::Repeated {
                        value: first,
                        count,
                        span: first_span.merge(count_span),
                    });
                } else {
                    elements.push(ConstructorElement::Single(first));
                }
                if self.eat(TokenKind::Comma).is_none() {
                    break;
                }
            }
        }
        let rb = self.expect(TokenKind::RBrace)?.span;
        Ok((elements, rb))
    }

    fn parse_designator(&mut self) -> Result<Designator, ()> {
        let base = self.expect_ident()?;
        let mut span = base.span;
        let mut selectors = Vec::new();
        loop {
            match self.peek() {
                TokenKind::Dot => {
                    self.advance();
                    let field = self.expect_ident()?;
                    span = span.merge(field.span);
                    selectors.push(Selector::Field(field));
                }
                TokenKind::LBracket => {
                    let lb = self.advance().span;
                    let mut indices = Vec::new();
                    indices.push(self.parse_expr()?);
                    while self.eat(TokenKind::Comma).is_some() {
                        indices.push(self.parse_expr()?);
                    }
                    let rb = self.expect(TokenKind::RBracket)?.span;
                    let sel_span = lb.merge(rb);
                    span = span.merge(sel_span);
                    selectors.push(Selector::Index {
                        indices,
                        span: sel_span,
                    });
                }
                TokenKind::Caret => {
                    let tok = self.advance();
                    span = span.merge(tok.span);
                    selectors.push(Selector::Deref { span: tok.span });
                }
                _ => break,
            }
        }
        Ok(Designator {
            base,
            selectors,
            span,
        })
    }

    fn parse_actual_params(&mut self) -> Result<(Vec<ExprId>, Span), ()> {
        self.expect(TokenKind::LParen)?;
        let mut args = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                args.push(self.parse_expr()?);
                if self.eat(TokenKind::Comma).is_none() {
                    break;
                }
            }
        }
        let rp = self.expect(TokenKind::RParen)?;
        Ok((args, rp.span))
    }
}
