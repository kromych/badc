//! Generic arguments of path segments, and paths qualified by a type.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{FragGroup, Kw, Token, TokenKind};

/// Where a path stands. Generic arguments follow `::` in an expression or a pattern.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PathStyle {
    Type,
    Expr,
}

impl Parser<'_> {
    /// The style of the path of an expression or a pattern that starts here. A substituted path
    /// is written like that of a type.
    pub(super) fn path_style(&self) -> PathStyle {
        match self.cursor.starts(FragGroup::Path) {
            true => PathStyle::Type,
            false => PathStyle::Expr,
        }
    }

    fn at_item_segment(&self) -> bool {
        self.at(&TokenKind::ColonColon) && matches!(self.peek(1).kind, TokenKind::Ident(_))
    }

    /// The generic arguments after a path segment, if there are any.
    pub(super) fn parse_segment_args(
        &mut self,
        style: PathStyle,
    ) -> Result<GenericArgs, RustError> {
        let opens = |t: &Token| matches!(t.kind, TokenKind::Lt | TokenKind::Shl);
        if self.at(&TokenKind::ColonColon) && opens(self.peek(1)) {
            self.advance();
        } else if style == PathStyle::Expr || !opens(self.cur()) {
            return Ok(GenericArgs::EMPTY);
        }
        self.parse_type_generic_args()
    }

    /// The generic arguments after `segs`, and the segments after them: `::<u8>::Some`. They
    /// belong to the last segment or to the one before it.
    pub(super) fn parse_path_args(
        &mut self,
        segs: &mut Vec<String>,
        style: PathStyle,
    ) -> Result<PathArgs, RustError> {
        let mut parent = GenericArgs::EMPTY;
        let mut own = self.parse_segment_args(style)?;
        while self.at_item_segment() {
            if !parent.is_absent() {
                let msg = "generic arguments are not allowed on this segment of a path";
                return Err(RustError::new(Phase::Parse, self.prev_span(), msg));
            }
            self.advance();
            segs.push(self.expect_ident()?.0);
            parent = core::mem::take(&mut own);
            own = self.parse_segment_args(style)?;
        }
        Ok(PathArgs::new(parent, own))
    }

    /// `Type as Trait>::Item` after the opening angle, and the segments that follow. Each of
    /// them names an item of the type before it.
    pub(super) fn parse_qualified(
        &mut self,
        start: Span,
        style: PathStyle,
    ) -> Result<(QualifiedTypeExpr, Span), RustError> {
        let self_ty = self.parse_type()?;
        let (mut trait_path, mut trait_args) = (None, GenericArgs::EMPTY);
        if self.eat_kw(Kw::As) {
            let is_fragment = self.eat(&TokenKind::FragOpen(FragGroup::Ty));
            trait_path = Some(self.parse_simple_path()?.0);
            trait_args = self.parse_segment_args(PathStyle::Type)?;
            if is_fragment {
                self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
            }
        }
        self.expect_first(&TokenKind::Gt)?;
        self.expect(&TokenKind::ColonColon)?;
        let mut item = self.parse_item_of(self_ty, style)?;
        (item.trait_path, item.trait_args) = (trait_path, trait_args);
        let mut span = start.merge(self.prev_span());
        while self.at_item_segment() {
            self.advance();
            let kind = TypeExprKind::Qualified(Box::new(item));
            item = self.parse_item_of(TypeExpr { kind, span }, style)?;
            span = start.merge(self.prev_span());
        }
        Ok((item, span))
    }

    fn parse_item_of(
        &mut self,
        self_ty: TypeExpr,
        style: PathStyle,
    ) -> Result<QualifiedTypeExpr, RustError> {
        let (assoc, _) = self.expect_ident()?;
        Ok(QualifiedTypeExpr {
            self_ty: Box::new(self_ty),
            trait_path: None,
            trait_args: GenericArgs::EMPTY,
            assoc,
            args: self.parse_segment_args(style)?,
        })
    }

    /// `T<A>::Item`, where `ty` is what precedes the first `::`.
    pub(super) fn parse_projections(&mut self, mut ty: TypeExpr) -> Result<TypeExpr, RustError> {
        while self.at_item_segment() {
            self.advance();
            let start = ty.span;
            let item = self.parse_item_of(ty, PathStyle::Type)?;
            ty = TypeExpr {
                kind: TypeExprKind::Qualified(Box::new(item)),
                span: start.merge(self.prev_span()),
            };
        }
        Ok(ty)
    }

    /// `<Type as Trait>::item::<Args>` in an expression or a pattern.
    pub(super) fn parse_qualified_expr(
        &mut self,
    ) -> Result<Option<Box<QualifiedPathExpr>>, RustError> {
        let start = self.cur().span;
        if !self.at_generic_args() {
            return Ok(None);
        }
        self.eat_first(&TokenKind::Lt);
        let (q, _) = self.parse_qualified(start, PathStyle::Expr)?;
        Ok(Some(Box::new(QualifiedPathExpr {
            self_ty: q.self_ty,
            trait_path: q.trait_path,
            trait_args: q.trait_args,
            item: q.assoc,
            ty_args: q.args,
        })))
    }

    /// The error for a `ty` fragment where something else has to begin.
    pub(super) fn misplaced_type(&mut self, expected: &str) -> RustError {
        match self.parse_type() {
            Ok(ty) => {
                let msg = alloc::format!("expected {expected}, found `ty` metavariable");
                RustError::new(Phase::Parse, ty.span, msg)
            }
            Err(e) => e,
        }
    }
}
