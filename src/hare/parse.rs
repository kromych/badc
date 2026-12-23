use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::ast::*;
use super::error::{ErrorKind, HareError, HareResult, Loc};
use super::lex::Lexer;
use super::token::{Token, TokenKind};

/// Levels of the shared expression depth limit, 16 KiB of stack each, one Hare level takes:
/// a debug build measured up to 49 KB of stack for one `len(a[..` level on aarch64.
pub(crate) const NESTING_COST: u32 = 4;

/// The deepest nesting the parser and the checker walk: the shared expression
/// depth limit, fitted to the compile thread's stack, over [`NESTING_COST`].
pub(crate) fn depth_limit() -> u32 {
    crate::depth::expr_depth_limit() / NESTING_COST
}

type ForPredicate = (
    ForKind,
    Option<Box<Expr>>,
    Option<Box<Expr>>,
    Option<Box<Expr>>,
);

pub struct Parser<'a> {
    lex: Lexer<'a>,
    depth: u32,
    /// The binary, cast and postfix nodes built so far, and their count when
    /// the innermost expression or declaration being parsed began. A loop
    /// builds those chains, so the nesting depth does not bound their height.
    chain_nodes: u32,
    chain_start: u32,
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a str, file: usize) -> Self {
        Self {
            lex: Lexer::new(src, file),
            depth: 0,
            chain_nodes: 0,
            chain_start: 0,
        }
    }

    fn enter_depth(&mut self, loc: Loc) -> HareResult<()> {
        let most = depth_limit();
        if self.depth >= most {
            return self.err(loc, format!("nesting too deep: more than {most} levels"));
        }
        self.depth += 1;
        Ok(())
    }

    /// Count a node a chain adds: an expression holding more of them than
    /// a walk of its tree has stack for is refused.
    fn chain_node(&mut self, loc: Loc) -> HareResult<()> {
        self.chain_nodes += 1;
        let most = depth_limit();
        if self.chain_nodes - self.chain_start > most {
            return self.err(
                loc,
                format!("expression nesting too deep: more than {most} levels of operands"),
            );
        }
        Ok(())
    }

    fn err<T>(&self, loc: Loc, msg: impl Into<String>) -> HareResult<T> {
        Err(HareError::new(ErrorKind::Parse, loc, msg))
    }

    fn next(&mut self) -> HareResult<Token> {
        self.lex.next_token()
    }

    fn unlex(&mut self, tok: Token) {
        self.lex.unlex(tok);
    }

    fn peek(&mut self) -> HareResult<Token> {
        let tok = self.next()?;
        let copy = tok.clone();
        self.unlex(tok);
        Ok(copy)
    }

    fn eat(&mut self, kind: &TokenKind) -> HareResult<bool> {
        let tok = self.next()?;
        if &tok.kind == kind {
            Ok(true)
        } else {
            self.unlex(tok);
            Ok(false)
        }
    }

    fn want(&mut self, kind: &TokenKind, label: &str) -> HareResult<Loc> {
        let tok = self.next()?;
        if &tok.kind == kind {
            Ok(tok.loc)
        } else {
            self.err(tok.loc, format!("expected {label}, got {}", tok.kind))
        }
    }

    fn want_name(&mut self) -> HareResult<(Loc, String)> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Name(s) => Ok((tok.loc, s)),
            _ => self.err(tok.loc, format!("expected identifier, got {}", tok.kind)),
        }
    }

    pub fn parse_subunit(&mut self, file: usize) -> HareResult<Subunit> {
        let imports = self.parse_imports()?;
        let decls = self.parse_decls()?;
        let eof = self.next()?;
        if eof.kind != TokenKind::Eof {
            return self.err(eof.loc, format!("expected end of file, got {}", eof.kind));
        }
        Ok(Subunit {
            file,
            imports,
            decls,
        })
    }

    /// Parse a single `-D ident[:type]=value` define override.
    pub fn parse_define_decl(&mut self) -> HareResult<Decl> {
        let loc = self.lex.token_loc()?;
        let (ident, trailing) = self.parse_ident(None)?;
        if trailing {
            return self.err(loc, "trailing '::' in -D identifier");
        }
        let ty = if self.eat(&TokenKind::Colon)? {
            Some(self.parse_type(true)?)
        } else {
            None
        };
        self.want(&TokenKind::Equal, "'='")?;
        let init = self.parse_initializer()?;
        let eof = self.next()?;
        if eof.kind != TokenKind::Eof {
            return self.err(eof.loc, "trailing tokens in -D definition");
        }
        Ok(Decl {
            loc,
            exported: false,
            kind: DeclKind::Const { ident, ty, init },
        })
    }

    fn parse_ident(&mut self, first: Option<String>) -> HareResult<(Ident, bool)> {
        let mut parts = Vec::new();
        let mut have_seg = false;
        let mut total_len = 0usize;
        if let Some(s) = first {
            total_len += s.len();
            if total_len > 255 {
                let loc = self.lex.token_loc()?;
                return self.err(loc, "identifier exceeds maximum length");
            }
            parts.push(s);
            have_seg = true;
        }
        loop {
            let tok = self.next()?;
            match tok.kind {
                TokenKind::Name(s) => {
                    if have_seg {
                        self.unlex(Token {
                            kind: TokenKind::Name(s),
                            loc: tok.loc,
                        });
                        break;
                    }
                    total_len += s.len();
                    if total_len > 255 {
                        return self.err(tok.loc, "identifier exceeds maximum length");
                    }
                    parts.push(s);
                    have_seg = true;
                }
                TokenKind::DoubleColon => {
                    if !have_seg {
                        return self.err(tok.loc, "unexpected '::' in identifier");
                    }
                    total_len += 1;
                    if total_len > 255 {
                        return self.err(tok.loc, "identifier exceeds maximum length");
                    }
                    have_seg = false;
                }
                _ => {
                    self.unlex(tok);
                    break;
                }
            }
        }
        if parts.is_empty() {
            let loc = self.lex.token_loc()?;
            return self.err(loc, "expected identifier");
        }
        Ok((Ident(parts), !have_seg))
    }

    fn parse_imports(&mut self) -> HareResult<Vec<Import>> {
        let mut out = Vec::new();
        while self.eat(&TokenKind::Use)? {
            let loc = self.lex.token_loc()?;
            let (ident, trailing) = self.parse_ident(None)?;
            let (ident, mode) = if trailing {
                let tok = self.next()?;
                match tok.kind {
                    TokenKind::Lbrace => {
                        let members = self.parse_import_members()?;
                        (ident, ImportMode::Members(members))
                    }
                    TokenKind::Times => (ident, ImportMode::Wildcard),
                    _ => return self.err(tok.loc, "expected '{' or '*' after '::' in use"),
                }
            } else if ident.is_single() && self.eat(&TokenKind::Equal)? {
                let alias = ident.0.into_iter().next().unwrap();
                let (target, tr) = self.parse_ident(None)?;
                if tr {
                    return self.err(loc, "trailing '::' in import alias target");
                }
                (target, ImportMode::Alias(alias))
            } else {
                (ident, ImportMode::Normal)
            };
            self.want(&TokenKind::Semicolon, "';'")?;
            out.push(Import { loc, ident, mode });
        }
        Ok(out)
    }

    fn parse_import_members(&mut self) -> HareResult<Vec<(Loc, String)>> {
        let mut out = Vec::new();
        loop {
            let (loc, name) = self.want_name()?;
            out.push((loc, name));
            let tok = self.next()?;
            match tok.kind {
                TokenKind::Comma => {
                    if self.eat(&TokenKind::Rbrace)? {
                        break;
                    }
                }
                TokenKind::Rbrace => break,
                _ => return self.err(tok.loc, "expected ',' or '}' in use member list"),
            }
        }
        Ok(out)
    }

    fn parse_decls(&mut self) -> HareResult<Vec<Decl>> {
        let mut decls = Vec::new();
        loop {
            self.chain_start = self.chain_nodes;
            let tok = self.next()?;
            if tok.kind == TokenKind::Eof {
                self.unlex(tok);
                break;
            }
            if tok.kind == TokenKind::Static {
                let (cond, message) = self.parse_assert_args()?;
                self.want(&TokenKind::Semicolon, "';'")?;
                decls.push(Decl {
                    loc: tok.loc,
                    exported: false,
                    kind: DeclKind::StaticAssert { cond, message },
                });
                continue;
            }
            let exported = if tok.kind == TokenKind::Export {
                true
            } else {
                self.unlex(tok);
                false
            };
            let decl = self.parse_decl(exported)?;
            self.want(&TokenKind::Semicolon, "';'")?;
            decls.push(decl);
        }
        Ok(decls)
    }

    fn parse_decl(&mut self, exported: bool) -> HareResult<Decl> {
        let loc = self.lex.token_loc()?;
        let mut flags = FuncFlags::default();
        let mut threadlocal = false;
        let mut symbol = None;

        let tok = self.next()?;
        match tok.kind {
            TokenKind::AttrInit => flags.init = true,
            TokenKind::AttrFini => flags.fini = true,
            TokenKind::AttrTest => flags.test = true,
            TokenKind::AttrThreadlocal => threadlocal = true,
            TokenKind::AttrSymbol => {
                symbol = Some(self.parse_attr_symbol()?);
                threadlocal = self.eat(&TokenKind::AttrThreadlocal)?;
            }
            _ => self.unlex(tok),
        }

        let has_fn_flags = flags.init || flags.fini || flags.test;
        let tok = self.next()?;
        let kind = match tok.kind {
            TokenKind::Let | TokenKind::Const => {
                if has_fn_flags {
                    return self.err(tok.loc, "function attribute not allowed on global");
                }
                let is_const = tok.kind == TokenKind::Const;
                let (ident, tr) = self.parse_ident(None)?;
                if tr {
                    return self.err(tok.loc, "trailing '::' in declaration name");
                }
                let (ty, init) = self.parse_global_tail(false)?;
                DeclKind::Global {
                    is_const,
                    threadlocal,
                    symbol,
                    ident,
                    ty,
                    init,
                }
            }
            TokenKind::Def => {
                if has_fn_flags || symbol.is_some() || threadlocal {
                    return self.err(tok.loc, "attribute not allowed on def");
                }
                let (ident, tr) = self.parse_ident(None)?;
                if tr {
                    return self.err(tok.loc, "trailing '::' in def name");
                }
                let (ty, init) = self.parse_global_tail(true)?;
                DeclKind::Const {
                    ident,
                    ty,
                    init: init.unwrap(),
                }
            }
            TokenKind::Type => {
                if has_fn_flags || symbol.is_some() || threadlocal {
                    return self.err(tok.loc, "attribute not allowed on type");
                }
                let (ident, tr) = self.parse_ident(None)?;
                if tr {
                    return self.err(tok.loc, "trailing '::' in type name");
                }
                self.want(&TokenKind::Equal, "'='")?;
                let ty = if self.eat(&TokenKind::Enum)? {
                    self.parse_enum_type(tok.loc)?
                } else {
                    self.parse_type(false)?
                };
                DeclKind::Type { ident, ty }
            }
            TokenKind::Fn => {
                if threadlocal {
                    return self.err(tok.loc, "@threadlocal not allowed on fn");
                }
                let (ident, tr) = self.parse_ident(None)?;
                if tr {
                    return self.err(tok.loc, "trailing '::' in function name");
                }
                let proto = self.parse_prototype()?;
                let body = if self.eat(&TokenKind::Equal)? {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                DeclKind::Func {
                    flags,
                    symbol,
                    ident,
                    proto,
                    body,
                }
            }
            _ => return self.err(tok.loc, format!("expected declaration, got {}", tok.kind)),
        };
        Ok(Decl {
            loc,
            exported,
            kind,
        })
    }

    fn parse_global_tail(
        &mut self,
        require_init: bool,
    ) -> HareResult<(Option<TypeExpr>, Option<Expr>)> {
        if self.eat(&TokenKind::Colon)? {
            let ty = self.parse_type(true)?;
            let init = if self.eat(&TokenKind::Equal)? {
                Some(self.parse_initializer()?)
            } else if require_init {
                let loc = self.lex.token_loc()?;
                return self.err(loc, "def requires an initializer");
            } else {
                None
            };
            Ok((Some(ty), init))
        } else {
            self.want(&TokenKind::Equal, "'=' or ':'")?;
            let init = self.parse_initializer()?;
            Ok((None, Some(init)))
        }
    }

    fn parse_attr_symbol(&mut self) -> HareResult<String> {
        self.want(&TokenKind::Lparen, "'('")?;
        let tok = self.next()?;
        let (loc, bytes) = match tok.kind {
            TokenKind::StrLit(b) => (tok.loc, b),
            _ => return self.err(tok.loc, "expected string literal in @symbol"),
        };
        let mut all = bytes;
        loop {
            let next = self.next()?;
            if let TokenKind::StrLit(b) = next.kind {
                all.extend_from_slice(&b);
            } else {
                self.unlex(next);
                break;
            }
        }
        self.want(&TokenKind::Rparen, "')'")?;
        if all.is_empty() {
            return self.err(loc, "expected nonempty string literal in @symbol");
        }
        let s = String::from_utf8(all)
            .map_err(|_| HareError::new(ErrorKind::Parse, loc, "invalid UTF-8 in @symbol"))?;
        let first = s.as_bytes()[0];
        if !first.is_ascii() || first.is_ascii_digit() || first == b'$' {
            return self.err(loc, format!("invalid symbol '{s}'"));
        }
        for &b in s.as_bytes() {
            if !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$' | b'.')) {
                return self.err(loc, format!("invalid symbol '{s}'"));
            }
        }
        Ok(s)
    }

    fn parse_prototype(&mut self) -> HareResult<FuncType> {
        self.want(&TokenKind::Lparen, "'('")?;
        let mut params = Vec::new();
        let mut variadism = Variadism::None;
        loop {
            let tok = self.next()?;
            match tok.kind {
                TokenKind::Rparen => break,
                TokenKind::Ellipsis => {
                    variadism = Variadism::C;
                    self.want(&TokenKind::Rparen, "')'")?;
                    break;
                }
                TokenKind::Name(_) | TokenKind::Underscore => {
                    let name = match tok.kind {
                        TokenKind::Name(s) => s,
                        _ => String::from("_"),
                    };
                    self.want(&TokenKind::Colon, "':'")?;
                    let ty = self.parse_type(false)?;
                    let default_val = if self.eat(&TokenKind::Equal)? {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    params.push(FuncParam {
                        loc: tok.loc,
                        name,
                        ty,
                        default_val,
                    });
                }
                _ => return self.err(tok.loc, "expected parameter or ')'"),
            }
            let sep = self.next()?;
            match sep.kind {
                TokenKind::Comma => {}
                TokenKind::Ellipsis => {
                    variadism = Variadism::Hare;
                    self.want(&TokenKind::Rparen, "')'")?;
                    break;
                }
                TokenKind::Rparen => break,
                _ => return self.err(sep.loc, "expected ',', '...', or ')' in parameter list"),
            }
        }
        let result = Box::new(self.parse_type(false)?);
        Ok(FuncType {
            params,
            variadism,
            result,
        })
    }

    fn parse_type(&mut self, allow_contextual_array: bool) -> HareResult<TypeExpr> {
        let loc = self.lex.token_loc()?;
        self.enter_depth(loc)?;
        let res = self.parse_type_inner(allow_contextual_array);
        self.depth -= 1;
        res
    }

    fn parse_type_inner(&mut self, allow_contextual_array: bool) -> HareResult<TypeExpr> {
        let _ = self.eat(&TokenKind::Const)?;
        let tok = self.next()?;
        let loc = tok.loc;
        let kind = match tok.kind {
            TokenKind::Bool => TypeKind::Prim(PrimType::Bool),
            TokenKind::Done => TypeKind::Prim(PrimType::Done),
            TokenKind::F32 => TypeKind::Prim(PrimType::F32),
            TokenKind::F64 => TypeKind::Prim(PrimType::F64),
            TokenKind::I8 => TypeKind::Prim(PrimType::I8),
            TokenKind::I16 => TypeKind::Prim(PrimType::I16),
            TokenKind::I32 => TypeKind::Prim(PrimType::I32),
            TokenKind::I64 => TypeKind::Prim(PrimType::I64),
            TokenKind::Int => TypeKind::Prim(PrimType::Int),
            TokenKind::Never => TypeKind::Prim(PrimType::Never),
            TokenKind::Nomem => TypeKind::Prim(PrimType::Nomem),
            TokenKind::Opaque => TypeKind::Prim(PrimType::Opaque),
            TokenKind::Rune => TypeKind::Prim(PrimType::Rune),
            TokenKind::Size => TypeKind::Prim(PrimType::Size),
            TokenKind::Str => TypeKind::Prim(PrimType::Str),
            TokenKind::U8 => TypeKind::Prim(PrimType::U8),
            TokenKind::U16 => TypeKind::Prim(PrimType::U16),
            TokenKind::U32 => TypeKind::Prim(PrimType::U32),
            TokenKind::U64 => TypeKind::Prim(PrimType::U64),
            TokenKind::Uint => TypeKind::Prim(PrimType::Uint),
            TokenKind::Uintptr => TypeKind::Prim(PrimType::Uintptr),
            TokenKind::Valist => TypeKind::Prim(PrimType::Valist),
            TokenKind::Void => TypeKind::Prim(PrimType::Void),
            TokenKind::Lnot => TypeKind::Error(Box::new(self.parse_type(false)?)),
            TokenKind::Nullable => {
                self.want(&TokenKind::Times, "'*'")?;
                TypeKind::Pointer {
                    nullable: true,
                    referent: Box::new(self.parse_type(false)?),
                }
            }
            TokenKind::Times => TypeKind::Pointer {
                nullable: false,
                referent: Box::new(self.parse_type(false)?),
            },
            TokenKind::Struct => self.parse_struct_union_body(true)?,
            TokenKind::Union => self.parse_struct_union_body(false)?,
            TokenKind::Lparen => return self.parse_tagged_or_tuple_type(loc),
            TokenKind::Lbracket => self.parse_array_or_slice_type(allow_contextual_array)?,
            TokenKind::Fn => TypeKind::Func(self.parse_prototype()?),
            TokenKind::Name(s) => {
                let (id, tr) = self.parse_ident(Some(s))?;
                if tr {
                    return self.err(loc, "trailing '::' in type name");
                }
                TypeKind::Alias(id)
            }
            _ => return self.err(loc, format!("expected type, got {}", tok.kind)),
        };
        Ok(TypeExpr { loc, kind })
    }

    fn parse_enum_type(&mut self, loc: Loc) -> HareResult<TypeExpr> {
        let tok = self.next()?;
        let storage = match tok.kind {
            TokenKind::Lbrace => {
                self.unlex(tok);
                PrimType::Int
            }
            TokenKind::I8 => PrimType::I8,
            TokenKind::I16 => PrimType::I16,
            TokenKind::I32 => PrimType::I32,
            TokenKind::I64 => PrimType::I64,
            TokenKind::Int => PrimType::Int,
            TokenKind::U8 => PrimType::U8,
            TokenKind::U16 => PrimType::U16,
            TokenKind::U32 => PrimType::U32,
            TokenKind::U64 => PrimType::U64,
            TokenKind::Uint => PrimType::Uint,
            TokenKind::Size => PrimType::Size,
            TokenKind::Uintptr => PrimType::Uintptr,
            TokenKind::Rune => PrimType::Rune,
            _ => return self.err(tok.loc, "enum storage must be an integer or rune"),
        };
        self.want(&TokenKind::Lbrace, "'{'")?;
        let mut variants = Vec::new();
        loop {
            let (vloc, name) = self.want_name()?;
            let value = if self.eat(&TokenKind::Equal)? {
                Some(self.parse_expr()?)
            } else {
                None
            };
            variants.push(EnumVariantDecl {
                loc: vloc,
                name,
                value,
            });
            let sep = self.next()?;
            match sep.kind {
                TokenKind::Comma => {
                    if self.eat(&TokenKind::Rbrace)? {
                        break;
                    }
                }
                TokenKind::Rbrace => break,
                _ => return self.err(sep.loc, "expected ',' or '}' in enum"),
            }
        }
        Ok(TypeExpr {
            loc,
            kind: TypeKind::Enum { storage, variants },
        })
    }

    fn parse_struct_union_body(&mut self, is_struct: bool) -> HareResult<TypeKind> {
        let packed = if is_struct {
            self.eat(&TokenKind::AttrPacked)?
        } else {
            false
        };
        self.want(&TokenKind::Lbrace, "'{'")?;
        let mut fields = Vec::new();
        loop {
            let tok = self.next()?;
            let (floc, name, ty) = match tok.kind {
                TokenKind::Underscore => {
                    self.want(&TokenKind::Colon, "':'")?;
                    (tok.loc, Some(String::from("_")), self.parse_type(false)?)
                }
                TokenKind::Name(s) => {
                    if self.eat(&TokenKind::Colon)? {
                        (tok.loc, Some(s), self.parse_type(false)?)
                    } else {
                        let (id, tr) = self.parse_ident(Some(s))?;
                        if tr {
                            return self.err(tok.loc, "trailing '::' in embedded type");
                        }
                        (
                            tok.loc,
                            None,
                            TypeExpr {
                                loc: tok.loc,
                                kind: TypeKind::Alias(id),
                            },
                        )
                    }
                }
                TokenKind::Struct | TokenKind::Union => {
                    let loc = tok.loc;
                    self.unlex(tok);
                    (loc, None, self.parse_type(false)?)
                }
                _ => return self.err(tok.loc, "expected struct/union field"),
            };
            fields.push(StructFieldDecl {
                loc: floc,
                name,
                ty,
            });
            let sep = self.next()?;
            match sep.kind {
                TokenKind::Comma => {
                    if self.eat(&TokenKind::Rbrace)? {
                        break;
                    }
                }
                TokenKind::Rbrace => break,
                _ => return self.err(sep.loc, "expected ',' or '}' in struct/union"),
            }
        }
        Ok(if is_struct {
            TypeKind::Struct { packed, fields }
        } else {
            TypeKind::Union { fields }
        })
    }

    fn parse_tagged_or_tuple_type(&mut self, loc: Loc) -> HareResult<TypeExpr> {
        if self.eat(&TokenKind::Ellipsis)? {
            let first = self.parse_type(false)?;
            self.want(&TokenKind::Bor, "'|'")?;
            return self.parse_tagged_rest(loc, first, true);
        }
        let first = self.parse_type(false)?;
        let sep = self.next()?;
        match sep.kind {
            TokenKind::Bor => self.parse_tagged_rest(loc, first, false),
            TokenKind::Comma => self.parse_tuple_rest(loc, first),
            _ => self.err(sep.loc, "expected '|' or ',' in tagged/tuple type"),
        }
    }

    fn parse_tagged_rest(
        &mut self,
        loc: Loc,
        first: TypeExpr,
        first_unwrap: bool,
    ) -> HareResult<TypeExpr> {
        let mut members = vec![TaggedMember {
            ty: first,
            unwrap: first_unwrap,
        }];
        loop {
            let unwrap = self.eat(&TokenKind::Ellipsis)?;
            let ty = self.parse_type(false)?;
            members.push(TaggedMember { ty, unwrap });
            let sep = self.next()?;
            match sep.kind {
                TokenKind::Bor => {
                    if self.eat(&TokenKind::Rparen)? {
                        break;
                    }
                }
                TokenKind::Rparen => break,
                _ => return self.err(sep.loc, "expected '|' or ')' in tagged union"),
            }
        }
        Ok(TypeExpr {
            loc,
            kind: TypeKind::Tagged(members),
        })
    }

    fn parse_tuple_rest(&mut self, loc: Loc, first: TypeExpr) -> HareResult<TypeExpr> {
        let mut elems = vec![first];
        loop {
            elems.push(self.parse_type(false)?);
            let sep = self.next()?;
            match sep.kind {
                TokenKind::Comma => {
                    if self.eat(&TokenKind::Rparen)? {
                        break;
                    }
                }
                TokenKind::Rparen => break,
                _ => return self.err(sep.loc, "expected ',' or ')' in tuple type"),
            }
        }
        Ok(TypeExpr {
            loc,
            kind: TypeKind::Tuple(elems),
        })
    }

    fn parse_array_or_slice_type(&mut self, allow_contextual: bool) -> HareResult<TypeKind> {
        if self.eat(&TokenKind::Rbracket)? {
            return Ok(TypeKind::Slice(Box::new(self.parse_type(false)?)));
        }
        let len = if self.eat(&TokenKind::Times)? {
            self.want(&TokenKind::Rbracket, "']'")?;
            ArrayLen::Unbounded
        } else if self.eat(&TokenKind::Underscore)? {
            if !allow_contextual {
                let loc = self.lex.token_loc()?;
                return self.err(loc, "context-defined array not allowed here");
            }
            self.want(&TokenKind::Rbracket, "']'")?;
            ArrayLen::Contextual
        } else {
            let e = self.parse_expr()?;
            self.want(&TokenKind::Rbracket, "']'")?;
            ArrayLen::Bounded(Box::new(e))
        };
        Ok(TypeKind::Array {
            len,
            elem: Box::new(self.parse_type(false)?),
        })
    }

    fn parse_statement(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Let | TokenKind::Const | TokenKind::Def => {
                self.unlex(tok);
                self.parse_binding_list(false)
            }
            TokenKind::Static => self.parse_static_expr(tok.loc, true),
            TokenKind::Defer => {
                let inner = self.parse_expr()?;
                Ok(Expr {
                    loc: tok.loc,
                    kind: ExprKind::Defer(Box::new(inner)),
                })
            }
            _ => {
                self.unlex(tok);
                self.parse_expr()
            }
        }
    }

    fn parse_initializer(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        if tok.kind == TokenKind::AttrUndefined {
            return Ok(Expr {
                loc: tok.loc,
                kind: ExprKind::Undefined,
            });
        }
        self.unlex(tok);
        self.parse_expr()
    }

    pub fn parse_expr(&mut self) -> HareResult<Expr> {
        let loc = self.lex.token_loc()?;
        self.enter_depth(loc)?;
        let start = core::mem::replace(&mut self.chain_start, self.chain_nodes);
        let res = self.parse_expr_inner();
        self.chain_start = start;
        self.depth -= 1;
        res
    }

    fn parse_expr_inner(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Static => return self.parse_static_expr(tok.loc, false),
            TokenKind::Break | TokenKind::Continue | TokenKind::Return | TokenKind::Yield => {
                return self.parse_control_expr(tok);
            }
            TokenKind::For => return self.parse_for_expr(tok.loc),
            TokenKind::If => return self.parse_if_expr(tok.loc),
            TokenKind::Underscore => {
                self.want(&TokenKind::Equal, "'='")?;
                let val = self.parse_expr()?;
                return Ok(Expr {
                    loc: tok.loc,
                    kind: ExprKind::Assign {
                        op: None,
                        target: None,
                        value: Box::new(val),
                    },
                });
            }
            _ => self.unlex(tok),
        }

        let lhs = self.parse_unary_expr()?;
        let is_lvalue_candidate = matches!(
            &lhs.kind,
            ExprKind::Ident(_)
                | ExprKind::Field { .. }
                | ExprKind::TupleIndex { .. }
                | ExprKind::Index { .. }
                | ExprKind::Slice { .. }
                | ExprKind::Unary {
                    op: UnOp::Deref,
                    ..
                }
        );
        if is_lvalue_candidate {
            let next = self.next()?;
            if let Some(assign_op) = assign_op_of(&next.kind) {
                let rhs = self.parse_expr()?;
                return Ok(Expr {
                    loc: next.loc,
                    kind: ExprKind::Assign {
                        op: assign_op,
                        target: Some(Box::new(lhs)),
                        value: Box::new(rhs),
                    },
                });
            }
            self.unlex(next);
        }
        let lhs = self.parse_cast_tail(lhs)?;
        self.parse_bin_expr(lhs, 0)
    }

    fn parse_bin_expr(&mut self, mut lhs: Expr, min_prec: u8) -> HareResult<Expr> {
        loop {
            let tok = self.next()?;
            let Some((op, prec)) = binop_prec(&tok.kind) else {
                self.unlex(tok);
                break;
            };
            if prec < min_prec {
                self.unlex(tok);
                break;
            }
            self.chain_node(tok.loc)?;
            let rhs_base = self.parse_unary_expr()?;
            let mut rhs = self.parse_cast_tail(rhs_base)?;
            loop {
                let look = self.peek()?;
                let Some((_, next_prec)) = binop_prec(&look.kind) else {
                    break;
                };
                if next_prec <= prec {
                    break;
                }
                rhs = self.parse_bin_expr(rhs, next_prec)?;
            }
            lhs = Expr {
                loc: tok.loc,
                kind: ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            };
        }
        Ok(lhs)
    }

    fn parse_cast_tail(&mut self, mut val: Expr) -> HareResult<Expr> {
        loop {
            let tok = self.next()?;
            let kind = match tok.kind {
                TokenKind::Colon => CastKind::Cast,
                TokenKind::As => CastKind::Assert,
                TokenKind::Is => CastKind::Test,
                _ => {
                    self.unlex(tok);
                    break;
                }
            };
            self.chain_node(tok.loc)?;
            let ty = if kind != CastKind::Cast && self.eat(&TokenKind::Null)? {
                TypeExpr {
                    loc: tok.loc,
                    kind: TypeKind::Prim(PrimType::Null),
                }
            } else {
                self.parse_type(false)?
            };
            val = Expr {
                loc: tok.loc,
                kind: ExprKind::Cast {
                    kind,
                    value: Box::new(val),
                    ty,
                },
            };
        }
        Ok(val)
    }

    fn parse_unary_expr(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        let op = match tok.kind {
            TokenKind::Minus => Some(UnOp::Neg),
            TokenKind::Bnot => Some(UnOp::Bnot),
            TokenKind::Lnot => Some(UnOp::Lnot),
            TokenKind::Times => Some(UnOp::Deref),
            TokenKind::Band => Some(UnOp::Addr),
            TokenKind::Colon | TokenKind::Lbrace => {
                self.unlex(tok);
                return self.parse_compound_expr();
            }
            TokenKind::Match => return self.parse_match_expr(tok.loc),
            TokenKind::Switch => return self.parse_switch_expr(tok.loc),
            _ => None,
        };
        if let Some(op) = op {
            self.enter_depth(tok.loc)?;
            let operand = self.parse_unary_expr();
            self.depth -= 1;
            return Ok(Expr {
                loc: tok.loc,
                kind: ExprKind::Unary {
                    op,
                    operand: Box::new(operand?),
                },
            });
        }
        self.unlex(tok);
        let base = if matches!(
            self.peek()?.kind,
            TokenKind::Alloc
                | TokenKind::Free
                | TokenKind::Append
                | TokenKind::Insert
                | TokenKind::Delete
                | TokenKind::Static
                | TokenKind::Assert
                | TokenKind::Abort
                | TokenKind::Size
                | TokenKind::Align
                | TokenKind::Len
                | TokenKind::Offset
                | TokenKind::AttrDefined
                | TokenKind::Vastart
                | TokenKind::Vaarg
                | TokenKind::Vaend
        ) {
            self.parse_builtin_or_plain()?
        } else {
            self.parse_plain_expr()?
        };
        self.parse_postfix_tail(base)
    }

    fn parse_postfix_tail(&mut self, mut lhs: Expr) -> HareResult<Expr> {
        loop {
            let tok = self.next()?;
            if matches!(
                tok.kind,
                TokenKind::Lparen
                    | TokenKind::Dot
                    | TokenKind::Lbracket
                    | TokenKind::Question
                    | TokenKind::Lnot
            ) {
                self.chain_node(tok.loc)?;
            }
            match tok.kind {
                TokenKind::Lparen => lhs = self.parse_call_args(tok.loc, lhs)?,
                TokenKind::Dot => lhs = self.parse_dot_access(tok.loc, lhs)?,
                TokenKind::Lbracket => lhs = self.parse_index_or_slice(tok.loc, lhs)?,
                TokenKind::Question => {
                    lhs = Expr {
                        loc: tok.loc,
                        kind: ExprKind::Propagate {
                            value: Box::new(lhs),
                            abort: false,
                        },
                    };
                }
                TokenKind::Lnot => {
                    lhs = Expr {
                        loc: tok.loc,
                        kind: ExprKind::Propagate {
                            value: Box::new(lhs),
                            abort: true,
                        },
                    };
                }
                _ => {
                    self.unlex(tok);
                    break;
                }
            }
        }
        Ok(lhs)
    }

    fn parse_dot_access(&mut self, loc: Loc, obj: Expr) -> HareResult<Expr> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Name(name) => Ok(Expr {
                loc,
                kind: ExprKind::Field {
                    obj: Box::new(obj),
                    name,
                },
            }),
            TokenKind::IntLit { val, .. } => Ok(Expr {
                loc,
                kind: ExprKind::TupleIndex {
                    obj: Box::new(obj),
                    index: val,
                },
            }),
            _ => self.err(tok.loc, "expected field name or tuple index after '.'"),
        }
    }

    fn parse_call_args(&mut self, loc: Loc, callee: Expr) -> HareResult<Expr> {
        let mut args = Vec::new();
        let mut variadic_spread = false;
        if !self.eat(&TokenKind::Rparen)? {
            loop {
                args.push(self.parse_expr()?);
                let sep = self.next()?;
                match sep.kind {
                    TokenKind::Comma => {
                        if self.eat(&TokenKind::Rparen)? {
                            break;
                        }
                    }
                    TokenKind::Ellipsis => {
                        variadic_spread = true;
                        self.want(&TokenKind::Rparen, "')'")?;
                        break;
                    }
                    TokenKind::Rparen => break,
                    _ => return self.err(sep.loc, "expected ',', '...', or ')' in call"),
                }
            }
        }
        Ok(Expr {
            loc,
            kind: ExprKind::Call {
                callee: Box::new(callee),
                args,
                variadic_spread,
            },
        })
    }

    fn parse_index_or_slice(&mut self, loc: Loc, obj: Expr) -> HareResult<Expr> {
        if self.eat(&TokenKind::DoubleDot)? {
            let end = if self.eat(&TokenKind::Rbracket)? {
                None
            } else {
                let e = self.parse_expr()?;
                self.want(&TokenKind::Rbracket, "']'")?;
                Some(Box::new(e))
            };
            return Ok(Expr {
                loc,
                kind: ExprKind::Slice {
                    obj: Box::new(obj),
                    start: None,
                    end,
                },
            });
        }
        let start = self.parse_expr()?;
        if self.eat(&TokenKind::Rbracket)? {
            return Ok(Expr {
                loc,
                kind: ExprKind::Index {
                    obj: Box::new(obj),
                    index: Box::new(start),
                },
            });
        }
        self.want(&TokenKind::DoubleDot, "'..' or ']'")?;
        let end = if self.eat(&TokenKind::Rbracket)? {
            None
        } else {
            let e = self.parse_expr()?;
            self.want(&TokenKind::Rbracket, "']'")?;
            Some(Box::new(e))
        };
        Ok(Expr {
            loc,
            kind: ExprKind::Slice {
                obj: Box::new(obj),
                start: Some(Box::new(start)),
                end,
            },
        })
    }

    fn parse_builtin_or_plain(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        let loc = tok.loc;
        match tok.kind {
            TokenKind::Alloc => self.parse_alloc(loc),
            TokenKind::Free => {
                self.want(&TokenKind::Lparen, "'('")?;
                let inner = self.parse_expr()?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::Free(Box::new(inner)),
                })
            }
            TokenKind::Append => self.parse_append_insert(loc, false, false),
            TokenKind::Insert => self.parse_append_insert(loc, false, true),
            TokenKind::Delete => self.parse_delete(loc, false),
            TokenKind::Static => self.parse_static_expr(loc, false),
            TokenKind::Assert | TokenKind::Abort => {
                self.unlex(tok);
                let (cond, message) = self.parse_assert_args()?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::Assert {
                        cond: cond.map(Box::new),
                        message: message.map(Box::new),
                        is_static: false,
                    },
                })
            }
            TokenKind::Size => {
                self.want(&TokenKind::Lparen, "'('")?;
                let ty = self.parse_type(false)?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::SizeOf(ty),
                })
            }
            TokenKind::Align => {
                self.want(&TokenKind::Lparen, "'('")?;
                let ty = self.parse_type(false)?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::AlignOf(ty),
                })
            }
            TokenKind::Len => {
                self.want(&TokenKind::Lparen, "'('")?;
                let e = self.parse_expr()?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::LenOf(Box::new(e)),
                })
            }
            TokenKind::Offset => {
                self.want(&TokenKind::Lparen, "'('")?;
                let e = self.parse_expr()?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::OffsetOf(Box::new(e)),
                })
            }
            TokenKind::AttrDefined => {
                self.want(&TokenKind::Lparen, "'('")?;
                let (id, tr) = self.parse_ident(None)?;
                if tr {
                    return self.err(loc, "trailing '::' in @defined");
                }
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::Defined(id),
                })
            }
            TokenKind::Vastart => {
                self.want(&TokenKind::Lparen, "'('")?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::VaStart,
                })
            }
            TokenKind::Vaarg => {
                self.want(&TokenKind::Lparen, "'('")?;
                let ap = self.parse_object_selector()?;
                self.want(&TokenKind::Comma, "','")?;
                let ty = self.parse_type(false)?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::VaArg {
                        ap: Box::new(ap),
                        ty,
                    },
                })
            }
            TokenKind::Vaend => {
                self.want(&TokenKind::Lparen, "'('")?;
                let ap = self.parse_object_selector()?;
                self.want(&TokenKind::Rparen, "')'")?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::VaEnd(Box::new(ap)),
                })
            }
            _ => {
                self.unlex(tok);
                self.parse_plain_expr()
            }
        }
    }

    fn parse_object_selector(&mut self) -> HareResult<Expr> {
        let loc = self.lex.token_loc()?;
        let base = self.parse_builtin_or_plain()?;
        let e = self.parse_postfix_tail(base)?;
        match &e.kind {
            ExprKind::Ident(_)
            | ExprKind::Field { .. }
            | ExprKind::TupleIndex { .. }
            | ExprKind::Index { .. } => Ok(e),
            _ => self.err(
                loc,
                "expected object selector (identifier, indexing, or field access)",
            ),
        }
    }

    fn parse_plain_expr(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        let loc = tok.loc;
        match tok.kind {
            TokenKind::True => Ok(Expr {
                loc,
                kind: ExprKind::Bool(true),
            }),
            TokenKind::False => Ok(Expr {
                loc,
                kind: ExprKind::Bool(false),
            }),
            TokenKind::Null => Ok(Expr {
                loc,
                kind: ExprKind::Null,
            }),
            TokenKind::Void => Ok(Expr {
                loc,
                kind: ExprKind::Void,
            }),
            TokenKind::Done => Ok(Expr {
                loc,
                kind: ExprKind::Done,
            }),
            TokenKind::Nomem => Ok(Expr {
                loc,
                kind: ExprKind::Nomem,
            }),
            TokenKind::IntLit { val, suffix } => Ok(Expr {
                loc,
                kind: ExprKind::Int { val, suffix },
            }),
            TokenKind::FloatLit { val, suffix } => Ok(Expr {
                loc,
                kind: ExprKind::Float { val, suffix },
            }),
            TokenKind::RuneLit(ch) => Ok(Expr {
                loc,
                kind: ExprKind::Rune(ch),
            }),
            TokenKind::StrLit(mut bytes) => {
                loop {
                    let next = self.next()?;
                    if let TokenKind::StrLit(more) = next.kind {
                        bytes.extend_from_slice(&more);
                    } else {
                        self.unlex(next);
                        break;
                    }
                }
                if core::str::from_utf8(&bytes).is_err() {
                    return self.err(loc, "invalid UTF-8 in string literal");
                }
                Ok(Expr {
                    loc,
                    kind: ExprKind::Str(bytes),
                })
            }
            TokenKind::Name(s) => {
                let (id, tr) = self.parse_ident(Some(s))?;
                if tr {
                    return self.err(loc, "trailing '::' in identifier");
                }
                if self.peek()?.kind == TokenKind::Lbrace {
                    self.parse_struct_literal(loc, Some(id))
                } else {
                    Ok(Expr {
                        loc,
                        kind: ExprKind::Ident(id),
                    })
                }
            }
            TokenKind::Struct => self.parse_struct_literal(loc, None),
            TokenKind::Lbracket => self.parse_array_literal(loc),
            TokenKind::Lparen => {
                let first = self.parse_initializer()?;
                if self.eat(&TokenKind::Rparen)? {
                    if matches!(first.kind, ExprKind::Undefined) {
                        return self.err(first.loc, "@undefined is only allowed as an initializer");
                    }
                    return Ok(first);
                }
                self.want(&TokenKind::Comma, "')' or ','")?;
                let mut elems = vec![first];
                loop {
                    elems.push(self.parse_initializer()?);
                    let sep = self.next()?;
                    match sep.kind {
                        TokenKind::Comma => {
                            if self.eat(&TokenKind::Rparen)? {
                                break;
                            }
                        }
                        TokenKind::Rparen => break,
                        _ => return self.err(sep.loc, "expected ',' or ')' in tuple"),
                    }
                }
                Ok(Expr {
                    loc,
                    kind: ExprKind::Tuple(elems),
                })
            }
            _ => self.err(loc, format!("expected expression, got {}", tok.kind)),
        }
    }

    fn parse_array_literal(&mut self, loc: Loc) -> HareResult<Expr> {
        let mut elems = Vec::new();
        let mut expand = false;
        if !self.eat(&TokenKind::Rbracket)? {
            loop {
                elems.push(self.parse_initializer()?);
                let sep = self.next()?;
                match sep.kind {
                    TokenKind::Comma => {
                        if self.eat(&TokenKind::Rbracket)? {
                            break;
                        }
                    }
                    TokenKind::Ellipsis => {
                        expand = true;
                        self.want(&TokenKind::Rbracket, "']'")?;
                        break;
                    }
                    TokenKind::Rbracket => break,
                    _ => return self.err(sep.loc, "expected ',', '...', or ']' in array literal"),
                }
            }
        }
        Ok(Expr {
            loc,
            kind: ExprKind::Array { elems, expand },
        })
    }

    fn parse_struct_literal(&mut self, loc: Loc, ty: Option<Ident>) -> HareResult<Expr> {
        self.want(&TokenKind::Lbrace, "'{'")?;
        let mut fields = Vec::new();
        let mut autofill = false;
        let mut undefined = false;
        if !self.eat(&TokenKind::Rbrace)? {
            loop {
                let tok = self.next()?;
                match tok.kind {
                    TokenKind::AttrUndefined => {
                        self.want(&TokenKind::Ellipsis, "'...'")?;
                        if ty.is_none() {
                            return self.err(tok.loc, "cannot autofill anonymous struct");
                        }
                        autofill = true;
                        undefined = true;
                        self.want(&TokenKind::Rbrace, "'}'")?;
                        break;
                    }
                    TokenKind::Ellipsis => {
                        if ty.is_none() {
                            return self.err(tok.loc, "cannot autofill anonymous struct");
                        }
                        autofill = true;
                        self.want(&TokenKind::Rbrace, "'}'")?;
                        break;
                    }
                    TokenKind::Struct => {
                        let init = self.parse_struct_literal(tok.loc, None)?;
                        fields.push(StructFieldInit {
                            loc: tok.loc,
                            name: None,
                            ty: None,
                            init,
                        });
                    }
                    TokenKind::Name(s) => {
                        let next = self.next()?;
                        match next.kind {
                            TokenKind::Colon => {
                                let fty = self.parse_type(false)?;
                                self.want(&TokenKind::Equal, "'='")?;
                                let init = self.parse_initializer()?;
                                fields.push(StructFieldInit {
                                    loc: tok.loc,
                                    name: Some(s),
                                    ty: Some(fty),
                                    init,
                                });
                            }
                            TokenKind::Equal => {
                                let init = self.parse_initializer()?;
                                fields.push(StructFieldInit {
                                    loc: tok.loc,
                                    name: Some(s),
                                    ty: None,
                                    init,
                                });
                            }
                            _ => {
                                self.unlex(next);
                                let (id, tr) = self.parse_ident(Some(s))?;
                                if tr {
                                    return self.err(tok.loc, "trailing '::' in struct field");
                                }
                                let init = self.parse_struct_literal(tok.loc, Some(id))?;
                                fields.push(StructFieldInit {
                                    loc: tok.loc,
                                    name: None,
                                    ty: None,
                                    init,
                                });
                            }
                        }
                    }
                    _ => return self.err(tok.loc, "expected struct field initializer"),
                }
                let sep = self.next()?;
                match sep.kind {
                    TokenKind::Comma => {
                        if self.eat(&TokenKind::Rbrace)? {
                            break;
                        }
                    }
                    TokenKind::Rbrace => break,
                    _ => return self.err(sep.loc, "expected ',' or '}' in struct literal"),
                }
            }
        }
        Ok(Expr {
            loc,
            kind: ExprKind::Struct {
                ty,
                fields,
                autofill,
                undefined,
            },
        })
    }

    fn parse_alloc(&mut self, loc: Loc) -> HareResult<Expr> {
        self.want(&TokenKind::Lparen, "'('")?;
        let init = self.parse_initializer()?;
        let tok = self.next()?;
        let (kind, cap) = match tok.kind {
            TokenKind::Rparen => (AllocKind::Object, None),
            TokenKind::Comma => {
                let c = self.parse_expr()?;
                self.want(&TokenKind::Rparen, "')'")?;
                (AllocKind::Cap, Some(Box::new(c)))
            }
            TokenKind::Ellipsis => {
                self.want(&TokenKind::Rparen, "')'")?;
                (AllocKind::Copy, None)
            }
            _ => return self.err(tok.loc, "expected ',', '...', or ')' in alloc"),
        };
        Ok(Expr {
            loc,
            kind: ExprKind::Alloc {
                kind,
                init: Box::new(init),
                cap,
            },
        })
    }

    fn parse_append_insert(
        &mut self,
        loc: Loc,
        is_static: bool,
        is_insert: bool,
    ) -> HareResult<Expr> {
        self.want(&TokenKind::Lparen, "'('")?;
        let object = self.parse_object_selector()?;
        if is_insert && !matches!(object.kind, ExprKind::Index { .. }) {
            return self.err(object.loc, "expected indexing expression in insert");
        }
        self.want(&TokenKind::Comma, "','")?;
        let value = self.parse_initializer()?;
        let tok = self.next()?;
        let (is_multi, length) = match tok.kind {
            TokenKind::Rparen => (false, None),
            TokenKind::Ellipsis => {
                self.want(&TokenKind::Rparen, "')'")?;
                (true, None)
            }
            TokenKind::Comma => {
                let l = self.parse_expr()?;
                self.want(&TokenKind::Rparen, "')'")?;
                (false, Some(Box::new(l)))
            }
            _ => return self.err(tok.loc, "expected ',', '...', or ')' in append/insert"),
        };
        let kind = if is_insert {
            ExprKind::Insert {
                object: Box::new(object),
                value: Box::new(value),
                length,
                is_static,
                is_multi,
            }
        } else {
            ExprKind::Append {
                object: Box::new(object),
                value: Box::new(value),
                length,
                is_static,
                is_multi,
            }
        };
        Ok(Expr { loc, kind })
    }

    fn parse_delete(&mut self, loc: Loc, is_static: bool) -> HareResult<Expr> {
        self.want(&TokenKind::Lparen, "'('")?;
        let expr = self.parse_expr()?;
        self.want(&TokenKind::Rparen, "')'")?;
        Ok(Expr {
            loc,
            kind: ExprKind::Delete {
                expr: Box::new(expr),
                is_static,
            },
        })
    }

    fn parse_assert_args(&mut self) -> HareResult<(Option<Expr>, Option<Expr>)> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Assert => {
                self.want(&TokenKind::Lparen, "'('")?;
                let cond = self.parse_expr()?;
                let msg = if self.eat(&TokenKind::Comma)? {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.want(&TokenKind::Rparen, "')'")?;
                Ok((Some(cond), msg))
            }
            TokenKind::Abort => {
                self.want(&TokenKind::Lparen, "'('")?;
                let msg = if self.eat(&TokenKind::Rparen)? {
                    None
                } else {
                    let m = self.parse_expr()?;
                    self.want(&TokenKind::Rparen, "')'")?;
                    Some(m)
                };
                Ok((None, msg))
            }
            _ => self.err(tok.loc, "expected 'assert' or 'abort'"),
        }
    }

    fn parse_static_expr(&mut self, loc: Loc, allow_binding: bool) -> HareResult<Expr> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Let | TokenKind::Const if allow_binding => {
                self.unlex(tok);
                self.parse_binding_list(true)
            }
            TokenKind::Assert | TokenKind::Abort => {
                self.unlex(tok);
                let (cond, message) = self.parse_assert_args()?;
                Ok(Expr {
                    loc,
                    kind: ExprKind::Assert {
                        cond: cond.map(Box::new),
                        message: message.map(Box::new),
                        is_static: true,
                    },
                })
            }
            TokenKind::Append => {
                let e = self.parse_append_insert(loc, true, false)?;
                self.parse_postfix_tail(e)
            }
            TokenKind::Insert => {
                let e = self.parse_append_insert(loc, true, true)?;
                self.parse_postfix_tail(e)
            }
            TokenKind::Delete => {
                let e = self.parse_delete(loc, true)?;
                self.parse_postfix_tail(e)
            }
            _ => self.err(tok.loc, "unexpected token after 'static'"),
        }
    }

    fn parse_binding_list(&mut self, is_static: bool) -> HareResult<Expr> {
        let tok = self.next()?;
        let loc = tok.loc;
        let kind = match tok.kind {
            TokenKind::Let => BindingKind::Let,
            TokenKind::Const => BindingKind::Const,
            TokenKind::Def => BindingKind::Def,
            _ => return self.err(loc, "expected let, const, or def"),
        };
        let mut items = Vec::new();
        loop {
            let iloc = self.lex.token_loc()?;
            let pattern = self.parse_binding_pattern(kind == BindingKind::Def)?;
            let ty = if self.eat(&TokenKind::Colon)? {
                Some(self.parse_type(true)?)
            } else {
                None
            };
            self.want(&TokenKind::Equal, "'='")?;
            let init = self.parse_initializer()?;
            items.push(BindingItem {
                loc: iloc,
                pattern,
                ty,
                init,
            });
            if !self.eat(&TokenKind::Comma)? {
                break;
            }
        }
        Ok(Expr {
            loc,
            kind: ExprKind::Binding {
                kind,
                is_static,
                items,
            },
        })
    }

    fn parse_binding_pattern(&mut self, is_def: bool) -> HareResult<BindingPattern> {
        let tok = self.next()?;
        match tok.kind {
            TokenKind::Name(s) => Ok(BindingPattern::Single(Some(s))),
            TokenKind::Underscore => {
                if is_def {
                    return self.err(tok.loc, "cannot use '_' with def");
                }
                Ok(BindingPattern::Single(None))
            }
            TokenKind::Lparen => {
                if is_def {
                    return self.err(tok.loc, "cannot use tuple unpacking with def");
                }
                let mut names = Vec::new();
                loop {
                    let nt = self.next()?;
                    match nt.kind {
                        TokenKind::Name(s) => names.push(Some(s)),
                        TokenKind::Underscore => names.push(None),
                        _ => return self.err(nt.loc, "expected identifier or '_' in unpack"),
                    }
                    let sep = self.next()?;
                    match sep.kind {
                        TokenKind::Comma => {
                            if self.eat(&TokenKind::Rparen)? {
                                break;
                            }
                        }
                        TokenKind::Rparen => break,
                        _ => return self.err(sep.loc, "expected ',' or ')' in tuple unpack"),
                    }
                }
                Ok(BindingPattern::Tuple(names))
            }
            _ => self.err(tok.loc, "expected binding name"),
        }
    }

    fn parse_compound_expr(&mut self) -> HareResult<Expr> {
        let tok = self.next()?;
        let loc = tok.loc;
        let label = if tok.kind == TokenKind::Colon {
            let (_, name) = self.want_name()?;
            self.want(&TokenKind::Lbrace, "'{'")?;
            Some(name)
        } else {
            if tok.kind != TokenKind::Lbrace {
                return self.err(loc, "expected '{' or label");
            }
            None
        };
        if self.eat(&TokenKind::Rbrace)? {
            return self.err(loc, "cannot have empty block");
        }
        let mut stmts = Vec::new();
        let end = loop {
            stmts.push(self.parse_statement()?);
            self.want(&TokenKind::Semicolon, "';'")?;
            let end = self.peek()?.loc;
            if self.eat(&TokenKind::Rbrace)? {
                break end;
            }
        };
        Ok(Expr {
            loc,
            kind: ExprKind::Compound { label, stmts, end },
        })
    }

    fn parse_if_expr(&mut self, loc: Loc) -> HareResult<Expr> {
        self.want(&TokenKind::Lparen, "'('")?;
        let look = self.peek()?;
        let is_if_let = matches!(look.kind, TokenKind::Let | TokenKind::Const);
        let head = if is_if_let {
            self.parse_binding_list(false)?
        } else {
            self.parse_expr()?
        };
        self.want(&TokenKind::Rparen, "')'")?;
        let then_br = Box::new(self.parse_expr()?);
        let else_br = if self.eat(&TokenKind::Else)? {
            Some(Box::new(self.parse_expr()?))
        } else {
            None
        };
        let kind = if is_if_let {
            ExprKind::IfLet {
                binding: Box::new(head),
                then_br,
                else_br,
            }
        } else {
            ExprKind::If {
                cond: Box::new(head),
                then_br,
                else_br,
            }
        };
        Ok(Expr { loc, kind })
    }

    fn parse_for_expr(&mut self, loc: Loc) -> HareResult<Expr> {
        let label = if self.eat(&TokenKind::Colon)? {
            let (_, name) = self.want_name()?;
            Some(name)
        } else {
            None
        };
        self.want(&TokenKind::Lparen, "'('")?;
        let (kind, bindings, cond, afterthought) = self.parse_for_predicate()?;
        self.want(&TokenKind::Rparen, "')'")?;
        let body = Box::new(self.parse_expr()?);
        let else_br = if self.eat(&TokenKind::Else)? {
            Some(Box::new(self.parse_expr()?))
        } else {
            None
        };
        Ok(Expr {
            loc,
            kind: ExprKind::For {
                kind,
                label,
                bindings,
                cond,
                afterthought,
                body,
                else_br,
            },
        })
    }

    fn parse_for_predicate(&mut self) -> HareResult<ForPredicate> {
        let tok = self.next()?;
        let bkind = match tok.kind {
            TokenKind::Let => Some(BindingKind::Let),
            TokenKind::Const => Some(BindingKind::Const),
            _ => {
                self.unlex(tok);
                None
            }
        };
        let Some(bkind) = bkind else {
            let cond = self.parse_expr()?;
            let after = if self.eat(&TokenKind::Semicolon)? {
                Some(Box::new(self.parse_expr()?))
            } else {
                None
            };
            return Ok((ForKind::Accumulator, None, Some(Box::new(cond)), after));
        };

        let bloc = self.lex.token_loc()?;
        let mut items = Vec::new();
        let mut kind = ForKind::Accumulator;
        let mut found_kind = false;
        loop {
            let iloc = self.lex.token_loc()?;
            let pattern = self.parse_binding_pattern(false)?;
            let ty = if self.eat(&TokenKind::Colon)? {
                Some(self.parse_type(false)?)
            } else {
                None
            };
            if found_kind {
                self.want(&TokenKind::Equal, "'='")?;
            } else {
                found_kind = true;
                let op = self.next()?;
                kind = match op.kind {
                    TokenKind::DoubleDot => ForKind::EachValue,
                    TokenKind::Band => {
                        self.want(&TokenKind::DoubleDot, "'..'")?;
                        ForKind::EachPointer
                    }
                    TokenKind::Arrow => ForKind::EachIterator,
                    TokenKind::Equal => ForKind::Accumulator,
                    _ => return self.err(op.loc, "expected '..', '&..', '=>', or '=' in for"),
                };
            }
            let init = self.parse_expr()?;
            items.push(BindingItem {
                loc: iloc,
                pattern,
                ty,
                init,
            });
            if kind != ForKind::Accumulator {
                let bindings = Box::new(Expr {
                    loc: bloc,
                    kind: ExprKind::Binding {
                        kind: bkind,
                        is_static: false,
                        items,
                    },
                });
                return Ok((kind, Some(bindings), None, None));
            }
            if !self.eat(&TokenKind::Comma)? {
                break;
            }
        }
        self.want(&TokenKind::Semicolon, "';'")?;
        let cond = self.parse_expr()?;
        let after = if self.eat(&TokenKind::Semicolon)? {
            Some(Box::new(self.parse_expr()?))
        } else {
            None
        };
        let bindings = Box::new(Expr {
            loc: bloc,
            kind: ExprKind::Binding {
                kind: bkind,
                is_static: false,
                items,
            },
        });
        Ok((kind, Some(bindings), Some(Box::new(cond)), after))
    }

    fn parse_switch_expr(&mut self, loc: Loc) -> HareResult<Expr> {
        let label = if self.eat(&TokenKind::Colon)? {
            Some(self.want_name()?.1)
        } else {
            None
        };
        self.want(&TokenKind::Lparen, "'('")?;
        let value = Box::new(self.parse_expr()?);
        self.want(&TokenKind::Rparen, "')'")?;
        self.want(&TokenKind::Lbrace, "'{'")?;
        let mut cases = Vec::new();
        loop {
            let cloc = self.want(&TokenKind::Case, "'case'")?;
            let mut options = Vec::new();
            if !self.eat(&TokenKind::Arrow)? {
                loop {
                    options.push(self.parse_expr()?);
                    let sep = self.next()?;
                    match sep.kind {
                        TokenKind::Comma => {
                            if self.eat(&TokenKind::Arrow)? {
                                break;
                            }
                        }
                        TokenKind::Arrow => break,
                        _ => return self.err(sep.loc, "expected ',' or '=>' in switch case"),
                    }
                }
            }
            let body = self.parse_case_body(cloc)?;
            cases.push(SwitchCase {
                loc: cloc,
                options,
                body,
            });
            if self.eat(&TokenKind::Rbrace)? {
                break;
            }
        }
        Ok(Expr {
            loc,
            kind: ExprKind::Switch {
                label,
                value,
                cases,
            },
        })
    }

    fn parse_match_expr(&mut self, loc: Loc) -> HareResult<Expr> {
        let label = if self.eat(&TokenKind::Colon)? {
            Some(self.want_name()?.1)
        } else {
            None
        };
        self.want(&TokenKind::Lparen, "'('")?;
        let value = Box::new(self.parse_expr()?);
        self.want(&TokenKind::Rparen, "')'")?;
        self.want(&TokenKind::Lbrace, "'{'")?;
        let mut cases = Vec::new();
        loop {
            let cloc = self.want(&TokenKind::Case, "'case'")?;
            let tok = self.next()?;
            let (name, ty) = match tok.kind {
                TokenKind::Let => {
                    let (_, n) = self.want_name()?;
                    self.want(&TokenKind::Colon, "':'")?;
                    (Some(n), Some(self.parse_type(false)?))
                }
                TokenKind::Arrow => {
                    self.unlex(tok);
                    (None, None)
                }
                TokenKind::Null => (
                    None,
                    Some(TypeExpr {
                        loc: tok.loc,
                        kind: TypeKind::Prim(PrimType::Null),
                    }),
                ),
                _ => {
                    self.unlex(tok);
                    (None, Some(self.parse_type(false)?))
                }
            };
            self.want(&TokenKind::Arrow, "'=>'")?;
            let body = self.parse_case_body(cloc)?;
            cases.push(MatchCase {
                loc: cloc,
                name,
                ty,
                body,
            });
            if self.eat(&TokenKind::Rbrace)? {
                break;
            }
        }
        Ok(Expr {
            loc,
            kind: ExprKind::Match {
                label,
                value,
                cases,
            },
        })
    }

    fn parse_case_body(&mut self, cloc: Loc) -> HareResult<Vec<Expr>> {
        let look = self.peek()?;
        if matches!(look.kind, TokenKind::Case | TokenKind::Rbrace) {
            return self.err(cloc, "case cannot be empty");
        }
        let mut body = Vec::new();
        loop {
            body.push(self.parse_statement()?);
            self.want(&TokenKind::Semicolon, "';'")?;
            let next = self.peek()?;
            if matches!(next.kind, TokenKind::Case | TokenKind::Rbrace) {
                break;
            }
        }
        Ok(body)
    }

    fn parse_control_expr(&mut self, tok: Token) -> HareResult<Expr> {
        let loc = tok.loc;
        let look = self.peek()?;
        let ends = matches!(
            look.kind,
            TokenKind::Comma
                | TokenKind::Else
                | TokenKind::Rbrace
                | TokenKind::Rbracket
                | TokenKind::Rparen
                | TokenKind::Semicolon
        );
        if ends {
            return Ok(Expr {
                loc,
                kind: match tok.kind {
                    TokenKind::Break => ExprKind::Break {
                        label: None,
                        value: None,
                    },
                    TokenKind::Continue => ExprKind::Continue { label: None },
                    TokenKind::Return => ExprKind::Return { value: None },
                    TokenKind::Yield => ExprKind::Yield {
                        label: None,
                        value: None,
                    },
                    _ => unreachable!(),
                },
            });
        }
        if tok.kind != TokenKind::Return && self.eat(&TokenKind::Colon)? {
            let (_, label) = self.want_name()?;
            let value = if matches!(tok.kind, TokenKind::Yield | TokenKind::Break)
                && self.eat(&TokenKind::Comma)?
            {
                Some(Box::new(self.parse_expr()?))
            } else {
                None
            };
            return Ok(Expr {
                loc,
                kind: match tok.kind {
                    TokenKind::Break => ExprKind::Break {
                        label: Some(label),
                        value,
                    },
                    TokenKind::Continue => ExprKind::Continue { label: Some(label) },
                    TokenKind::Yield => ExprKind::Yield {
                        label: Some(label),
                        value,
                    },
                    _ => unreachable!(),
                },
            });
        }
        if tok.kind == TokenKind::Continue {
            return Ok(Expr {
                loc,
                kind: ExprKind::Continue { label: None },
            });
        }
        let val = Box::new(self.parse_expr()?);
        Ok(Expr {
            loc,
            kind: match tok.kind {
                TokenKind::Break => ExprKind::Break {
                    label: None,
                    value: Some(val),
                },
                TokenKind::Return => ExprKind::Return { value: Some(val) },
                TokenKind::Yield => ExprKind::Yield {
                    label: None,
                    value: Some(val),
                },
                _ => unreachable!(),
            },
        })
    }
}

fn assign_op_of(kind: &TokenKind) -> Option<Option<BinOp>> {
    use TokenKind::*;
    Some(match kind {
        Equal => None,
        PlusEq => Some(BinOp::Add),
        MinusEq => Some(BinOp::Sub),
        TimesEq => Some(BinOp::Mul),
        DivEq => Some(BinOp::Div),
        ModEq => Some(BinOp::Mod),
        BandEq => Some(BinOp::Band),
        BorEq => Some(BinOp::Bor),
        BxorEq => Some(BinOp::Bxor),
        LshiftEq => Some(BinOp::Shl),
        RshiftEq => Some(BinOp::Shr),
        LandEq => Some(BinOp::Land),
        LorEq => Some(BinOp::Lor),
        LxorEq => Some(BinOp::Lxor),
        _ => return None,
    })
}

fn binop_prec(kind: &TokenKind) -> Option<(BinOp, u8)> {
    use TokenKind::*;
    Some(match kind {
        Lor => (BinOp::Lor, 0),
        Lxor => (BinOp::Lxor, 1),
        Land => (BinOp::Land, 2),
        Lequal => (BinOp::Eq, 3),
        Nequal => (BinOp::Ne, 3),
        Less => (BinOp::Lt, 4),
        LessEq => (BinOp::Le, 4),
        Greater => (BinOp::Gt, 4),
        GreaterEq => (BinOp::Ge, 4),
        Bor => (BinOp::Bor, 5),
        Bxor => (BinOp::Bxor, 6),
        Band => (BinOp::Band, 7),
        Lshift => (BinOp::Shl, 8),
        Rshift => (BinOp::Shr, 8),
        Plus => (BinOp::Add, 9),
        Minus => (BinOp::Sub, 9),
        Times => (BinOp::Mul, 10),
        Div => (BinOp::Div, 10),
        Mod => (BinOp::Mod, 10),
        _ => return None,
    })
}
