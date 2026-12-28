//! Forms that can have attributes, and what `cfg` leaves of them (Reference, `cfg.attr`).

use alloc::vec::Vec;

use super::{Mode, Parser};
use crate::rust::ast::Attr;
use crate::rust::builtin_attrs::Form;
use crate::rust::cursor::Mark;
use crate::rust::diag::RustError;
use crate::rust::token::{Token, TokenKind};

/// What a derive macro sees in the place of some tokens of its item.
pub(super) struct Edit {
    first: Mark,
    end: Mark,
    with: Vec<Token>,
}

impl Parser<'_> {
    /// Parses forms with attributes between commas, up to `close`.
    pub(super) fn parse_forms<T>(
        &mut self,
        close: &TokenKind,
        form: impl Fn(&Self) -> Form,
        mut parse: impl FnMut(&mut Self, Vec<Attr>) -> Result<T, RustError>,
    ) -> Result<Vec<T>, RustError> {
        let mut forms = Vec::new();
        while !self.at_first(close) && !self.at_eof() {
            forms.extend(self.parse_form(&form, &mut parse)?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(forms)
    }

    /// Parses attributes and the form that they are on. Gives nothing if `cfg` removes it.
    pub(super) fn parse_form<T>(
        &mut self,
        form: impl FnOnce(&Self) -> Form,
        parse: impl FnOnce(&mut Self, Vec<Attr>) -> Result<T, RustError>,
    ) -> Result<Option<T>, RustError> {
        let first = self.cursor.mark();
        let attrs = self.parse_outer_attrs()?;
        let is_there = self.is_active(&attrs, form(self))?;
        self.parse_configured(first, is_there, |p| parse(p, attrs).map(Some))
    }

    /// Parses a form whose attributes start at `first`. It is a part of the program if `is_there`,
    /// unless `parse` gives nothing: attributes inside of the form can remove it as well.
    pub(super) fn parse_configured<T>(
        &mut self,
        first: Mark,
        is_there: bool,
        parse: impl FnOnce(&mut Self) -> Result<Option<T>, RustError>,
    ) -> Result<Option<T>, RustError> {
        let outer = self.leave_program(!is_there);
        let parsed = parse(self);
        self.mode = outer;
        let parsed = parsed?.filter(|_| is_there);
        if parsed.is_none() {
            self.leave_out(first);
        }
        Ok(parsed)
    }

    /// Hides from derive macros what starts at `first`, with the comma after it.
    pub(super) fn leave_out(&mut self, first: Mark) {
        if self.mode != Mode::DeriveInput {
            return;
        }
        let here = self.cursor.mark();
        self.eat(&TokenKind::Comma);
        let end = self.cursor.mark();
        self.cursor.reset(here);
        self.edits.retain(|edit| edit.first < first);
        self.edits.push(Edit {
            first,
            end,
            with: Vec::new(),
        });
    }

    /// Shows derive macros the attribute that starts at `first` as `cfg` leaves it.
    pub(super) fn show_attr(&mut self, attr: &Attr, first: Mark) -> Result<(), RustError> {
        if self.mode != Mode::DeriveInput || !["cfg", "cfg_attr"].iter().any(|n| attr.path == [*n])
        {
            return Ok(());
        }
        let mut with = Vec::new();
        self.active_attributes(&self.cursor.since(first), &mut with)?;
        let end = self.cursor.mark();
        self.edits.push(Edit {
            first,
            end,
            with: without_cfg(&with).cloned().collect(),
        });
        Ok(())
    }

    /// The tokens of an item without its outer attributes as derive macros see them: what `cfg`
    /// removes is not there.
    pub(super) fn derive_input(&self, item: &[Token]) -> Result<Vec<Token>, RustError> {
        let mut sub = self.sub_parser_slice(item);
        sub.mode = Mode::DeriveInput;
        sub.skim_item()?;
        let (mut out, mut at) = (Vec::with_capacity(item.len()), Mark::START);
        for edit in core::mem::take(&mut sub.edits) {
            out.extend_from_slice(&sub.cursor.between(at, edit.first));
            out.extend(edit.with);
            at = edit.end;
        }
        out.extend_from_slice(&sub.cursor.from(at));
        Ok(out)
    }
}

/// The tokens of the attributes that are not `cfg`.
pub(super) fn without_cfg(attrs: &[(Attr, Vec<Token>)]) -> impl Iterator<Item = &Token> {
    let attrs = attrs.iter().filter(|(attr, _)| attr.path != ["cfg"]);
    attrs.flat_map(|(_, tokens)| tokens)
}
