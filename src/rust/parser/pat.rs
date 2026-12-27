//! Rust pattern parsing: wildcards, bindings, `@` subpatterns, literals,
//! ranges, structs, tuple structs, tuples, slices, references, and OR-patterns.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use super::expand::{CallSite, Invoked, misplaced_macro};
use crate::rust::ast::*;
use crate::rust::builtin_attrs::Form;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hygiene::Context;
use crate::rust::span::{Edition, Span};
use crate::rust::token::{FragGroup, Kw, Token, TokenKind};

/// An element of a tuple or slice pattern.
pub(super) enum PatElem {
    Pat(Pat),
    Rest(RestPat),
}

/// The number of patterns before `..`, and the latter.
type Rest = (usize, RestPat);

const ARBITRARY: &str = "arbitrary expressions aren't allowed in patterns";

/// What a pattern, or an end of a range in it, begins with.
enum Head {
    Lit(LitPat),
    Path(Vec<String>, PathArgs),
    Qualified(Box<QualifiedPathExpr>),
}

impl Head {
    fn into_expr(self, span: Span) -> Expr {
        let kind = match self {
            Head::Lit(lit) => return lit.into_expr(span),
            Head::Path(segs, args) => ExprKind::Path { segs, args },
            Head::Qualified(q) => ExprKind::QualifiedPath(q),
        };
        Expr { kind, span }
    }
}

impl<'a> Parser<'a> {
    /// Parse a top-level pattern, allowing a leading `|` and `p1 | p2` OR-patterns.
    pub(crate) fn parse_pat(&mut self) -> Result<Pat, RustError> {
        self.nested(Self::parse_pat_or)
    }

    /// The patterns before `close` with the position of `..` among them, and whether a comma
    /// follows one.
    fn parse_pat_list(
        &mut self,
        close: &TokenKind,
    ) -> Result<(Vec<Pat>, Option<Rest>, bool), RustError> {
        let (mut pats, mut rest, mut has_comma) = (Vec::new(), None, false);
        while !self.at(close) && !self.at_eof() {
            match self.parse_pat_elem()? {
                PatElem::Pat(p) => pats.push(p),
                PatElem::Rest(another) if rest.is_some() => pats.push(another.into_pat()),
                PatElem::Rest(b) => rest = Some((pats.len(), b)),
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
            has_comma = true;
        }
        Ok((pats, rest, has_comma))
    }

    /// The position of `..` in a pattern that cannot bind what it stands for.
    fn unnamed_rest(&self, rest: Option<Rest>, span: Span) -> Result<Option<usize>, RustError> {
        match rest {
            Some((at, rest)) => match rest.binding {
                Some(b) if !self.is_dry() => {
                    let msg = format!("`{} @ ..` is only allowed in a slice pattern", b.name);
                    Err(RustError::new(Phase::Parse, span, msg))
                }
                _ => Ok(Some(at)),
            },
            None => Ok(None),
        }
    }

    /// A pattern, or `..` with an optional binding.
    pub(super) fn parse_pat_elem(&mut self) -> Result<PatElem, RustError> {
        let start = self.cursor.mark();
        let frag = self.eat(&TokenKind::FragOpen(FragGroup::Pat));
        let first = self.cur().span;
        let by_ref = self.eat_kw(Kw::Ref);
        let is_mut = self.eat_kw(Kw::Mut);
        let mut binding = None;
        if let TokenKind::Ident(name) = &self.cur().kind
            && self.peek(1).kind == TokenKind::At
        {
            binding = Some((name.clone(), self.cur().context));
            self.cursor.skip(2);
        }
        let is_binding = by_ref || is_mut || binding.is_some();
        if self.eat(&TokenKind::DotDot)
            && !self.at_pat_head()
            && !self.at(&TokenKind::Or)
            && is_binding == binding.is_some()
            && (!frag || self.eat(&TokenKind::FragClose(FragGroup::Pat)))
        {
            let binding = binding.map(|(name, context)| RestBinding {
                name: self.bind(&name, context),
                is_mut,
                by_ref,
            });
            let span = first.merge(self.prev_span());
            return Ok(PatElem::Rest(RestPat { span, binding }));
        }
        self.cursor.reset(start);
        self.parse_pat().map(PatElem::Pat)
    }

    fn parse_pat_or(&mut self) -> Result<Pat, RustError> {
        let _ = self.eat(&TokenKind::Or);
        let first = self.parse_pat_no_or()?;
        if !self.at(&TokenKind::Or) {
            return Ok(first);
        }
        let start = first.span;
        let mut alts = vec![first];
        while self.eat(&TokenKind::Or) {
            alts.push(self.parse_pat_no_or()?);
        }
        let end = alts.last().map_or(start, |p| p.span);
        Ok(Pat {
            kind: PatKind::Or(alts),
            span: start.merge(end),
        })
    }

    pub(crate) fn parse_pat_no_or(&mut self) -> Result<Pat, RustError> {
        let start = self.cur().span;
        let kind = match &self.cur().kind {
            TokenKind::FragOpen(FragGroup::Pat) => {
                self.advance();
                let p = self.parse_pat()?;
                self.expect(&TokenKind::FragClose(FragGroup::Pat))?;
                return Ok(p);
            }
            TokenKind::Ident(name) if name == "_" => {
                self.advance();
                PatKind::Wildcard
            }
            TokenKind::And | TokenKind::AndAnd => {
                self.eat_first(&TokenKind::And);
                self.parse_ref_pat()?
            }
            TokenKind::Kw(Kw::Ref | Kw::Mut) => {
                let by_ref = self.eat_kw(Kw::Ref);
                let is_mut = self.eat_kw(Kw::Mut);
                let context = self.cur().context;
                let (name, _) = self.expect_ident()?;
                self.parse_binding(by_ref, is_mut, &name, context)?
            }
            TokenKind::LParen => self.parse_tuple_pat(start)?,
            TokenKind::LBracket => self.parse_slice_pat()?,
            _ if self.at_range_op() => self.parse_range_pat(None)?,
            _ => {
                let context = self.cur().context;
                let head = self.parse_pat_head()?;
                if self.at_range_op() {
                    let lo = head.into_expr(start.merge(self.prev_span()));
                    self.parse_range_pat(Some(lo))?
                } else {
                    match head {
                        Head::Lit(lit) => PatKind::Lit(Box::new(lit)),
                        Head::Qualified(_)
                            if self.at(&TokenKind::LParen) || self.at(&TokenKind::LBrace) =>
                        {
                            return Err(RustError::new(
                                Phase::Parse,
                                start.merge(self.prev_span()),
                                "a qualified path cannot be followed by fields in a pattern",
                            ));
                        }
                        Head::Qualified(q) => PatKind::QualifiedPath(q),
                        Head::Path(segs, _) if self.at(&TokenKind::Bang) => {
                            return self.parse_pat_macro(segs, start, context);
                        }
                        Head::Path(segs, args) => {
                            self.parse_path_pat(segs, args, start, context)?
                        }
                    }
                }
            }
        };
        let span = start.merge(self.prev_span());
        Ok(Pat { kind, span })
    }

    /// What follows `&` in a reference pattern.
    fn parse_ref_pat(&mut self) -> Result<PatKind, RustError> {
        let mutable = self.eat_kw(Kw::Mut);
        let start = self.cursor.mark();
        let in_parens = self.at(&TokenKind::LParen);
        let inner = Box::new(self.parse_pat_no_or()?);
        // An old `&0...9` has one meaning.
        let is_old = |t: &Token| t.kind == TokenKind::DotDotDot;
        if !in_parens
            && matches!(inner.kind, PatKind::Range { .. })
            && !self.cursor.since(start).iter().any(is_old)
        {
            let message = "the range pattern here has ambiguous interpretation";
            return Err(RustError::new(Phase::Parse, inner.span, message));
        }
        Ok(PatKind::Ref { mutable, inner })
    }

    /// The binding `name` with an optional `@ subpattern`.
    fn parse_binding(
        &mut self,
        by_ref: bool,
        is_mut: bool,
        name: &str,
        context: Context,
    ) -> Result<PatKind, RustError> {
        let name = self.bind(name, context);
        let subpat = match self.eat(&TokenKind::At) {
            true => Some(Box::new(self.parse_pat_no_or()?)),
            false => None,
        };
        Ok(PatKind::Ident {
            is_mut,
            by_ref,
            name,
            subpat,
        })
    }

    /// Tuple pattern `(a, .., z)` or a pattern in parentheses.
    fn parse_tuple_pat(&mut self, start: Span) -> Result<PatKind, RustError> {
        self.expect(&TokenKind::LParen)?;
        let (mut elems, rest, has_comma) = self.parse_pat_list(&TokenKind::RParen)?;
        let end = self.expect(&TokenKind::RParen)?;
        let rest_pos = self.unnamed_rest(rest, start.merge(end))?.map(|r| r as u32);
        if elems.len() == 1 && !has_comma && rest_pos.is_none() {
            return Ok(elems.remove(0).kind);
        }
        Ok(PatKind::Tuple { elems, rest_pos })
    }

    /// Slice pattern `[a, rest @ .., b]`.
    fn parse_slice_pat(&mut self) -> Result<PatKind, RustError> {
        self.expect(&TokenKind::LBracket)?;
        let (mut prefix, rest, _) = self.parse_pat_list(&TokenKind::RBracket)?;
        self.expect(&TokenKind::RBracket)?;
        let (suffix, rest) = match rest {
            Some((at, rest)) => (prefix.split_off(at), Some(rest)),
            None => (Vec::new(), None),
        };
        Ok(PatKind::Slice(Box::new(SlicePat {
            prefix,
            rest,
            suffix,
        })))
    }

    fn at_range_op(&self) -> bool {
        use TokenKind::{DotDot, DotDotDot, DotDotEq};
        matches!(self.cur().kind, DotDot | DotDotEq | DotDotDot)
    }

    /// The range pattern whose operator comes next.
    fn parse_range_pat(&mut self, lo: Option<Expr>) -> Result<PatKind, RustError> {
        let op = self.bump();
        let inclusive = op.kind != TokenKind::DotDot;
        let is_old = op.kind == TokenKind::DotDotDot && op.span.edition() >= Edition::E2021;
        if is_old && !self.is_dry() {
            let msg = "`...` range patterns are deprecated";
            return Err(RustError::new(Phase::Parse, op.span, msg));
        }
        let hi = if self.at_pat_head() {
            let start = self.cur().span;
            let head = self.parse_pat_head()?;
            Some(Box::new(head.into_expr(start.merge(self.prev_span()))))
        } else if inclusive {
            let msg = "inclusive range with no end";
            return Err(RustError::new(Phase::Parse, op.span, msg));
        } else if lo.is_none() {
            return Ok(PatKind::Rest);
        } else {
            None
        };
        Ok(PatKind::Range {
            lo: lo.map(Box::new),
            hi,
            inclusive,
        })
    }

    /// Whether a literal or a path starts here.
    fn at_pat_head(&self) -> bool {
        match &self.cur().kind {
            TokenKind::Ident(name) => name != "_",
            TokenKind::IntLit { .. }
            | TokenKind::FloatLit { .. }
            | TokenKind::CharLit(_)
            | TokenKind::ByteLit(_)
            | TokenKind::StrLit(_)
            | TokenKind::RawStrLit(..)
            | TokenKind::ByteStrLit(_)
            | TokenKind::Minus
            | TokenKind::Kw(Kw::True | Kw::False)
            | TokenKind::Lt
            | TokenKind::Shl
            | TokenKind::FragOpen(FragGroup::Expr) => true,
            _ => self.is_path_start(),
        }
    }

    fn parse_pat_head(&mut self) -> Result<Head, RustError> {
        if self.at(&TokenKind::FragOpen(FragGroup::Expr)) {
            let first = self.cursor.mark();
            let start = self.advance();
            let head = self.parse_pat_head();
            if let Ok(Head::Lit(lit)) = head
                && self.eat(&TokenKind::FragClose(FragGroup::Expr))
            {
                return Ok(Head::Lit(lit));
            }
            // Another macro can still take the pattern as an expression.
            if self.is_dry() {
                self.cursor.reset(first);
                self.cursor.skip_tree();
                return Ok(Head::Lit(LitPat::Invalid(String::from(ARBITRARY))));
            }
            return Err(RustError::new(Phase::Parse, start, ARBITRARY));
        }
        if self.at(&TokenKind::FragOpen(FragGroup::Ty)) {
            return Err(self.misplaced_type("pattern"));
        }
        if let Some(lit) = self.try_parse_lit_pat()? {
            return Ok(Head::Lit(lit));
        }
        if let Some(q) = self.parse_qualified_expr()? {
            return Ok(Head::Qualified(q));
        }
        if self.is_path_start() {
            let style = self.path_style();
            let (mut segs, _) = self.parse_simple_path()?;
            let args = self.parse_path_args(&mut segs, style)?;
            return Ok(Head::Path(segs, args));
        }
        let found = self.cur().kind.to_source_string();
        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            format!("expected pattern, found `{found}`"),
        ))
    }

    /// A pattern that begins with a path: a tuple struct, struct, binding, or constant.
    fn parse_path_pat(
        &mut self,
        mut segs: Vec<String>,
        args: PathArgs,
        start: Span,
        context: Context,
    ) -> Result<PatKind, RustError> {
        if self.eat(&TokenKind::LParen) {
            let (elems, rest, _) = self.parse_pat_list(&TokenKind::RParen)?;
            let end = self.expect(&TokenKind::RParen)?;
            let rest_pos = self.unnamed_rest(rest, start.merge(end))?;
            return Ok(PatKind::TupleStruct(Box::new(TupleStructPat {
                path: segs,
                args,
                elems,
                rest_pos,
            })));
        }
        if self.at(&TokenKind::LBrace) {
            return self.parse_struct_pat(segs, args);
        }
        let (parent, own) = args.into_parts();
        if !own.is_absent() || parent.is_absent() && segs.len() > 1 {
            return Ok(PatKind::Path(segs, own));
        }
        let is_root = |name: &str| matches!(name, "Self" | "self" | "super" | "crate");
        if segs.len() == 1 && is_root(&segs[0]) {
            return Ok(PatKind::Path(segs, own));
        }
        let name = segs.pop().unwrap_or_default();
        if parent.is_absent() {
            return self.parse_binding(false, false, &name, context);
        }
        let kind = TypeExprKind::Path { segs, args: parent };
        let span = start.merge(self.prev_span());
        Ok(PatKind::QualifiedPath(Box::new(QualifiedPathExpr {
            self_ty: Box::new(TypeExpr { kind, span }),
            trait_path: None,
            trait_args: GenericArgs::EMPTY,
            item: name,
            ty_args: GenericArgs::EMPTY,
        })))
    }

    /// The fields in `Point { x, y: 0, .. }`.
    fn parse_struct_pat(
        &mut self,
        path: Vec<String>,
        args: PathArgs,
    ) -> Result<PatKind, RustError> {
        self.expect(&TokenKind::LBrace)?;
        let (mut fields, mut rest) = (Vec::new(), false);
        while !self.at(&TokenKind::RBrace) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            rest = self.eat(&TokenKind::DotDot);
            if rest {
                if !attrs.is_empty() {
                    let message = "expected identifier, found `..`";
                    return Err(RustError::new(Phase::Parse, self.prev_span(), message));
                }
                break;
            }
            let start = self.cur().span;
            let field = self.parse_field_pat(start)?;
            if self.is_active(&attrs, Form::PatternField)? {
                fields.push(field);
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(PatKind::Struct(Box::new(StructPat {
            path,
            ty_args: args.into_adt_args(),
            fields,
            rest,
        })))
    }

    /// `name: pattern`, `0: pattern`, or the binding `[ref] [mut] name`.
    fn parse_field_pat(&mut self, start: Span) -> Result<FieldPat, RustError> {
        let by_ref = self.eat_kw(Kw::Ref);
        let is_mut = self.eat_kw(Kw::Mut);
        let index = self.field_index().filter(|_| !by_ref && !is_mut);
        let context = self.cur().context;
        let name = match index {
            Some(value) => {
                self.advance();
                format!("{value}")
            }
            None => self.expect_ident()?.0,
        };
        let pat = if !by_ref && !is_mut && (index.is_some() || self.at(&TokenKind::Colon)) {
            self.expect(&TokenKind::Colon)?;
            self.parse_pat()?
        } else {
            let span = start.merge(self.prev_span());
            let kind = PatKind::Ident {
                is_mut,
                by_ref,
                name: self.bind(&name, context),
                subpat: None,
            };
            Pat { kind, span }
        };
        let span = start.merge(pat.span);
        Ok(FieldPat { name, pat, span })
    }

    /// The expansion of `path!(..)`, of which the path has been taken.
    fn parse_pat_macro(
        &mut self,
        path: Vec<String>,
        span: Span,
        context: Context,
    ) -> Result<Pat, RustError> {
        let call = self.finish_macro_call(path, CallSite { span, context })?;
        let span = call.site.span;
        if self.is_dry() {
            let kind = PatKind::Wildcard;
            return Ok(Pat { kind, span });
        }
        match self.invoke_macro(&call)? {
            Invoked::Expansion(mut sub) => {
                // The variables are those of the whole pattern.
                sub.bound = core::mem::take(&mut self.bound);
                sub.parse_expansion(&call.path, false, |sub| {
                    let pat = sub.parse_pat();
                    self.bound = core::mem::take(&mut sub.bound);
                    pat
                })
            }
            Invoked::Std(name) => {
                let value = self.eval_std_macro(name, call.args.clone(), span)?;
                let Some(lit) = LitPat::from_expr(value.kind) else {
                    return Err(misplaced_macro(&call, "a pattern"));
                };
                let kind = PatKind::Lit(Box::new(lit));
                Ok(Pat { kind, span })
            }
        }
    }

    fn try_parse_lit_pat(&mut self) -> Result<Option<LitPat>, RustError> {
        let neg = if self.at(&TokenKind::Minus)
            && matches!(
                self.peek(1).kind,
                TokenKind::IntLit { .. }
                    | TokenKind::FloatLit { .. }
                    | TokenKind::InvalidLit { .. }
            ) {
            self.advance();
            true
        } else {
            false
        };
        let pat = match self.cur().kind.clone() {
            TokenKind::IntLit { value, suffix, .. } => {
                self.advance();
                LitPat::Int { neg, value, suffix }
            }
            TokenKind::FloatLit { value, suffix, raw } => {
                self.advance();
                let lit = Box::new(FloatLitExpr { value, suffix, raw });
                LitPat::Float { neg, lit }
            }
            TokenKind::Kw(Kw::True) if !neg => {
                self.advance();
                LitPat::Bool(true)
            }
            TokenKind::Kw(Kw::False) if !neg => {
                self.advance();
                LitPat::Bool(false)
            }
            TokenKind::CharLit(c) if !neg => {
                self.advance();
                LitPat::Char(c)
            }
            TokenKind::ByteLit(b) if !neg => {
                self.advance();
                LitPat::Byte(b)
            }
            TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) if !neg => {
                self.advance();
                LitPat::Str(s)
            }
            TokenKind::ByteStrLit(b) if !neg => {
                self.advance();
                LitPat::ByteStr(b)
            }
            TokenKind::InvalidLit { reason, .. } => {
                self.advance();
                LitPat::Invalid(reason)
            }
            _ => return Ok(None),
        };
        Ok(Some(pat))
    }
}

impl LitPat {
    fn into_expr(self, span: Span) -> Expr {
        let (is_neg, kind) = match self {
            LitPat::Int { neg, value, suffix } => {
                let value = IntLitVal::new(value);
                (neg, ExprKind::IntLit { value, suffix })
            }
            LitPat::Float { neg, lit } => (neg, ExprKind::FloatLit(lit)),
            LitPat::Bool(b) => (false, ExprKind::BoolLit(b)),
            LitPat::Char(c) => (false, ExprKind::CharLit(c)),
            LitPat::Byte(b) => (false, ExprKind::ByteLit(b)),
            LitPat::Str(s) => (false, ExprKind::StrLit(s)),
            LitPat::ByteStr(b) => (false, ExprKind::ByteStrLit(b)),
            LitPat::Invalid(reason) => (false, ExprKind::InvalidLit(reason)),
        };
        let lit = Expr { kind, span };
        if !is_neg {
            return lit;
        }
        let (op, expr) = (UnaryOp::Neg, Box::new(lit));
        let kind = ExprKind::Unary { op, expr };
        Expr { kind, span }
    }

    fn from_expr(kind: ExprKind) -> Option<LitPat> {
        Some(match kind {
            ExprKind::StrLit(s) => LitPat::Str(s),
            ExprKind::ByteStrLit(b) => LitPat::ByteStr(b),
            ExprKind::BoolLit(b) => LitPat::Bool(b),
            ExprKind::CharLit(c) => LitPat::Char(c),
            ExprKind::ByteLit(b) => LitPat::Byte(b),
            ExprKind::InvalidLit(reason) => LitPat::Invalid(reason),
            ExprKind::IntLit { value, suffix } => LitPat::Int {
                neg: false,
                value: value.get(),
                suffix,
            },
            _ => return None,
        })
    }
}
