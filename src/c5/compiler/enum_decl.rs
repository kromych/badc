//! Enum-declaration parser.
//!
//! `enum [Tag] [{ A, B = 5, C, ... }]` registers each constant as a
//! `Token::Num` symbol so subsequent references (in expressions, in
//! array dimensions via `parse_constant_int`, etc.) resolve to the
//! enumerated value. The tag lives in the scoped tag table with the
//! struct and union tags; its entry records the underlying integer type
//! the list chooses -- `int` when every value fits, wider / unsigned
//! otherwise, a narrower type for `__attribute__((packed))` -- which a
//! later `enum Tag` names. A definition also records an `EnumDef` for the
//! DWARF emitters; an untagged one is recorded under the empty name.
//!
//! Lives next to `compiler/mod.rs` because the cluster is
//! self-contained and the pair (`parse_enum_decl` -> `parse_enum_body`)
//! moves together. The constants loop reuses
//! `parse_constant_int` for explicit values like `B = 1 << 8`.

use super::stmt::BindingExt;
use crate::badc_codegen::diag::Code;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::symbol::{FnParams, FnType};
use crate::badc_codegen::types::EnumDef;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    enum_id_of, enum_ty, is_pointer_ty, rebase_enum_placeholder, struct_ty_for, unsigned_ty,
};

/// The definition of an enum tag, applied to the types an earlier use of
/// the tag built on its incomplete entry. Each applied tag is cleared, since
/// the placeholder is gone once rewritten.
pub(super) struct EnumCompletion {
    tag: u32,
    underlying: i64,
}

impl EnumCompletion {
    pub(super) fn ty(&self, ty: &mut i64, tag: &mut Option<u32>) {
        if *tag == Some(self.tag) {
            *ty = rebase_enum_placeholder(*ty, self.tag as usize, self.underlying);
            *tag = None;
        }
    }

    /// The parameter types `tags` marks with this enum's placeholder.
    pub(super) fn list(&self, types: &mut [i64], tags: &mut Vec<(usize, u32)>) {
        tags.retain(|&(pos, t)| {
            let own = t == self.tag;
            if own && let Some(ty) = types.get_mut(pos) {
                *ty = rebase_enum_placeholder(*ty, self.tag as usize, self.underlying);
            }
            !own
        });
    }

    /// The parameter types, and the function types the parameters that
    /// lead to one spell, the tag in turn.
    pub(super) fn params(&self, p: &mut FnParams) {
        self.list(&mut p.types, &mut p.enum_tags);
        for (_, f, _) in &mut p.fn_types {
            self.fn_type(f);
        }
    }

    /// A function type and the ones a returned pointer leads to.
    pub(super) fn fn_type(&self, f: &mut FnType) {
        self.params(&mut f.params);
        self.chain(&mut f.ret);
    }

    /// The function types a returned pointer leads to.
    pub(super) fn chain(&self, ret: &mut Option<(alloc::boxed::Box<FnType>, i64)>) {
        if let Some((f, _)) = ret {
            self.fn_type(f);
        }
    }
}

/// `(min, max, constants, symbols)` from a parsed enum body: the enumerator
/// value range that drives the packed underlying-type choice, the captured
/// name/value pairs the caller records for DWARF, and the constants' symbols.
type EnumBody = (i64, i64, alloc::vec::Vec<(String, i64)>, Vec<usize>);

/// The integer type compatible with an enum whose values span
/// `[min, max]`. C99 6.7.2.2p4 leaves the choice to the
/// implementation: `unsigned int` whenever no enumerator is negative
/// (widening to the 64-bit type `wide` when a value exceeds it) and `int`
/// otherwise, so an all-non-negative enum compares, divides, and converts
/// as an unsigned type.
fn enum_compatible_ty(min: i64, max: i64, wide: i64) -> i64 {
    if min < 0 {
        if min >= i32::MIN as i64 && max <= i32::MAX as i64 {
            Ty::Int as i64
        } else {
            wide
        }
    } else if max <= u32::MAX as i64 {
        unsigned_ty(Ty::Int as i64)
    } else {
        unsigned_ty(wide)
    }
}

/// The type of an enumerator constant while its list is parsed: `int` when
/// the value fits (C99 6.7.2.2p3), otherwise the value's own type.
fn enumerator_constant_ty(v: i64, wide: i64) -> i64 {
    if v >= i32::MIN as i64 && v <= i32::MAX as i64 {
        Ty::Int as i64
    } else {
        enum_compatible_ty(v, v, wide)
    }
}

impl Compiler {
    /// Parse an `enum` type reference / definition and return the enumerated
    /// type -- its underlying integer type with the enum's identity -- or,
    /// with the tag, the tag's entry when it has no definition yet. A plain
    /// enum takes `enum_compatible_ty` (C99 6.7.2.2p4 leaves the choice
    /// open; `int` when every value fits); an `enum __attribute__((packed))`
    /// (per-enum `-fshort-enums`) uses the smallest integer type holding its
    /// enumerators, which changes the layout of any struct that embeds it,
    /// so the size is honored here.
    pub(super) fn parse_enum_decl(&mut self) -> Result<(i64, Option<u32>), C5Error> {
        self.next()?;
        // An attribute may sit between `enum` and the tag / body
        // (`enum __attribute__((packed)) { ... }`) or after the tag; either
        // position sets `packed`.
        let (mut packed, head) = self.own_deprecated(Self::skip_attribute_specifiers)?;
        // Optional tag name; a definition registers its `EnumDef` under
        // it, empty for an untagged enum.
        let name_at = self.site();
        let tag_name = if self.lex.tk == Token::Id {
            let name = self.symbols[self.lex.curr_id_idx].name.clone();
            self.next()?;
            Some(name)
        } else {
            None
        };
        let (after_name, named) = self.own_deprecated(Self::skip_attribute_specifiers)?;
        packed |= after_name;
        let mut deprecated = head.or(named);
        if self.lex.tk == '{' {
            // Read again after a rewind: in the scope that holds its
            // enumerators the type the first reading made; where that scope
            // closed, the same entry, completed again with its enumerators.
            let reread = self.reread_tag_body();
            if let Some((id, true)) = reread
                && let Some(underlying) = self.structs[id].enum_underlying
                && (tag_name.is_some() || self.enumerators_visible(id))
            {
                self.skip_reread_tag_body();
                self.skip_attribute_specifiers()?;
                return Ok((enum_ty(underlying, id), None));
            }
            let at = self.lex.tok_start();
            if let Some(name) = &tag_name
                && let Some(id) = self.find_tag_in_current_scope(name)
                && self.structs[id].enum_underlying.is_some()
                && self.structs[id].is_enum
                && self.std.c23_keywords()
            {
                return self.redefine_enum(id, name, packed);
            }
            // The tag's scope begins before the list (C99 6.2.1p7). An
            // untagged enumeration is a type of its own all the same
            // (6.7.2.2p4), on an entry no tag names.
            let id = match (&tag_name, reread) {
                (_, Some((id, _))) => {
                    if let Some(name) = &tag_name {
                        self.tag_scopes.bind(name, id);
                    }
                    self.structs[id].enum_underlying = None;
                    id
                }
                (Some(name), None) => self.define_enum_tag(name)?,
                (None, None) => {
                    self.structs
                        .push(crate::badc_codegen::types::StructDef::incomplete_tag(
                            "", false, true,
                        ));
                    self.structs.len() - 1
                }
            };
            let (min, max, captured, constants) = self.parse_enum_body(id)?;
            self.record_tag_body(at, id);
            // An attribute after the closing brace binds to the enum type
            // (`enum E { ... } __attribute__((packed))`).
            let (post, post_deprecated) = self.own_deprecated(Self::skip_attribute_specifiers)?;
            packed |= post;
            self.deprecate_tag(id, "", deprecated.take().or(post_deprecated));
            let underlying = self.enum_underlying_ty(min, max, packed)?;
            if !captured.is_empty() && reread.is_none() {
                self.enums.push(EnumDef {
                    name: tag_name.unwrap_or_default(),
                    constants: captured,
                    underlying_ty: underlying,
                    tag_id: Some(id),
                });
            }
            // Once the list ends, every constant of an enumeration with a
            // value outside `int` has the enumerated type (C23 6.7.2.2,
            // applied in every mode); the others are `int`.
            let ty = enum_ty(underlying, id);
            let wider_than_int = min < i32::MIN as i64 || max > i32::MAX as i64;
            for idx in constants {
                self.symbols[idx].type_ = if wider_than_int { ty } else { Ty::Int as i64 };
            }
            if self.is_ms_forward_enum(id)
                && self.size_of_type(underlying) != 4
                && self.enum_sized_before_definition(id)
            {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "an enumeration an object or member was declared with before its definition must have the size of `int`",
                ));
            }
            self.structs[id].enum_underlying = Some(underlying);
            self.complete_enum_placeholders(id as u32, underlying);
            self.zig_block_tag(id);
            return Ok((ty, None));
        }
        let Some(name) = tag_name else {
            return Err(self.compile_err(Code::SYNTAX, "enum name or `{` expected"));
        };
        // `enum Tag` names the visible tag's type: the integer type its
        // definition chose, so a packed enum keeps its sub-int width, with
        // the tag's identity. With no tag visible, GNU C declares an
        // incomplete enum here, which C99 6.7.2.3p2 does not allow.
        let id = match self.find_tag(&name) {
            Some(id) => {
                self.check_tag_kind(id, "enum")?;
                id
            }
            None => self.declare_tag(&name, false, true),
        };
        match deprecated {
            Some(_) => self.deprecate_tag(id, "", deprecated),
            None if self.lex.tk != ';' => self.note_tag_use(id, name_at),
            None => {}
        }
        if let Some(underlying) = self.structs[id].enum_underlying {
            return Ok((enum_ty(underlying, id), None));
        }
        // The incomplete type is the tag's entry, which the checks for an
        // incomplete struct reject where a complete type is required. The
        // declarations built on it record the tag, and the definition
        // rewrites their types.
        let tag = id as u32;
        if !self.enum_placeholder_tags.contains(&tag) {
            self.enum_placeholder_tags.push(tag);
        }
        // cl types such an enum `int` until its definition.
        if self.is_ms_forward_enum(id) {
            return Ok((enum_ty(Ty::Int as i64, id), Some(tag)));
        }
        Ok((struct_ty_for(id), Some(tag)))
    }

    /// The integer type the definition of an enum whose values span
    /// `[min, max]` chooses, under its `mode` and `packed` attributes.
    fn enum_underlying_ty(&mut self, min: i64, max: i64, packed: bool) -> Result<i64, C5Error> {
        self.pending.attrs.transparent_union = false;
        let Some(m) = self.pending.attrs.mode.take() else {
            return Ok(if packed {
                Self::packed_enum_underlying_ty(min, max, self.enum_wide_ty())
            } else {
                enum_compatible_ty(min, max, self.enum_wide_ty())
            });
        };
        // `mode(M)` fixes the enum's width outright; the enumerators must fit.
        let base = enum_compatible_ty(min, max, self.enum_wide_ty());
        let ty = self.apply_mode_to_type(base, m)?;
        let bits = self.size_of_type(ty) as u32 * 8;
        let fits = if min < 0 {
            bits >= 64 || (min >= -(1i64 << (bits - 1)) && max < (1i64 << (bits - 1)))
        } else {
            bits >= 64 || max < (1i64 << bits)
        };
        if !fits {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "specified mode too small for enumerated values",
            ));
        }
        Ok(ty)
    }

    /// From C23 a definition of an enum its scope already defined is taken
    /// when it lists the same enumerators with the same values and chooses
    /// the same type (C23 6.7.2.3, 6.2.7; under `-std=c23` only); the
    /// enumerators keep their first declaration. On entry `tk` is `{`.
    fn redefine_enum(
        &mut self,
        id: usize,
        name: &str,
        packed: bool,
    ) -> Result<(i64, Option<u32>), C5Error> {
        let conflict = |c: &Self| {
            c.compile_err(
                Code::INVALID_DECLARATION,
                alloc::format!("enum `{name}` redefined with different enumerators"),
            )
        };
        self.next()?; // consume `{`
        let (mut i, mut min, mut max) = (0i64, i64::MAX, i64::MIN);
        let mut seen: Vec<usize> = Vec::new();
        while self.lex.tk != '}' {
            if self.lex.tk != Token::Id {
                return Err(self.compile_err(Code::SYNTAX, "bad enum identifier"));
            }
            let idx = self.lex.curr_id_idx;
            self.next()?;
            self.skip_attribute_specifiers()?;
            if self.lex.tk == Token::Assign {
                self.next()?;
                i = self.parse_constant_int()?;
            }
            let s = &self.symbols[idx];
            if s.class != Token::Num as i64
                || s.enumeration != Some(id as u32)
                || s.val != i
                || seen.contains(&idx)
            {
                return Err(conflict(self));
            }
            seen.push(idx);
            (min, max) = (min.min(i), max.max(i));
            i += 1;
            self.list_separator('}', "enumerator")?;
        }
        self.next()?; // consume `}`
        let packed = self.skip_attribute_specifiers()? || packed;
        let total = self
            .symbols
            .iter()
            .filter(|s| s.class == Token::Num as i64 && s.enumeration == Some(id as u32))
            .count();
        if seen.is_empty() {
            (min, max) = (0, 0);
        }
        let underlying = self.enum_underlying_ty(min, max, packed)?;
        if seen.len() != total || self.structs[id].enum_underlying != Some(underlying) {
            return Err(conflict(self));
        }
        Ok((enum_ty(underlying, id), None))
    }

    /// Whether an enumerator of the enumeration `id` is in scope.
    fn enumerators_visible(&self, id: usize) -> bool {
        (self.symbols.iter())
            .any(|s| s.class == Token::Num as i64 && s.enumeration == Some(id as u32))
    }

    /// The tag entry an enum definition completes: a declaration of the tag
    /// in the current scope, or a fresh one that hides any outer tag.
    fn define_enum_tag(&mut self, name: &str) -> Result<usize, C5Error> {
        let Some(id) = self.find_tag_in_current_scope(name) else {
            return Ok(self.declare_tag(name, false, true));
        };
        self.check_tag_kind(id, "enum")?;
        if self.structs[id].enum_underlying.is_some() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                alloc::format!("enum `{name}` already defined"),
            ));
        }
        Ok(id)
    }

    /// C99 6.7.2.2p4: the definition of enum tag `tag` completes the type
    /// its earlier uses named through the tag's entry. Rewrites the
    /// objects, functions, parameters and members declared through it,
    /// the outer bindings an open scope shadows, and the function types the
    /// declarations of an identifier with linkage keep. A tentative definition
    /// declared through it is sized when the unit ends.
    fn complete_enum_placeholders(&mut self, tag: u32, underlying: i64) {
        let Some(at) = self.enum_placeholder_tags.iter().position(|&t| t == tag) else {
            return;
        };
        self.enum_placeholder_tags.swap_remove(at);
        let c = EnumCompletion { tag, underlying };
        for s in &mut self.symbols {
            c.ty(&mut s.type_, &mut s.incomplete_enum_tag);
            c.fn_type(&mut s.fn_type);
            s.outer.complete_enum(&c);
        }
        for b in self.block_scopes.iter_mut().flatten() {
            b.complete_enum(&c);
        }
        for f in self.structs.iter_mut().flat_map(|s| s.fields.iter_mut()) {
            c.ty(&mut f.ty, &mut f.enum_tag);
            c.fn_type(&mut f.fn_type);
        }
        for e in self.linked_entities.values_mut() {
            e.complete_enum(&c);
        }
    }

    /// Whether a member or an automatic object declared before the
    /// enumeration `id`'s definition has the enumerated type itself, so its
    /// storage was laid out with the placeholder's size. (A tentative
    /// definition is sized when the unit ends.)
    fn enum_sized_before_definition(&self, id: usize) -> bool {
        let tag = Some(id as u32);
        let sized = |ty: i64| !is_pointer_ty(ty) && enum_id_of(ty) == Some(id);
        self.symbols
            .iter()
            .any(|s| s.incomplete_enum_tag == tag && s.class == Token::Loc as i64 && sized(s.type_))
            || self
                .structs
                .iter()
                .flat_map(|s| s.fields.iter())
                .any(|f| f.enum_tag == tag && sized(f.ty))
    }

    /// The 64-bit type an enum widens to: `long` where it is 64 bits wide,
    /// `long long` where `long` is 32.
    fn enum_wide_ty(&self) -> i64 {
        if self.target.long_width_bytes() == 8 {
            Ty::Long as i64
        } else {
            Ty::LongLong as i64
        }
    }

    /// The smallest integer type that represents `[min, max]`, the GNU C
    /// packed-enum rule: unsigned when all enumerators are
    /// non-negative (sized by `max`), signed otherwise (sized by range).
    fn packed_enum_underlying_ty(min: i64, max: i64, wide: i64) -> i64 {
        if min >= 0 {
            if max <= 0xFF {
                unsigned_ty(Ty::Char as i64)
            } else if max <= 0xFFFF {
                unsigned_ty(Ty::Short as i64)
            } else if max <= 0xFFFF_FFFF {
                unsigned_ty(Ty::Int as i64)
            } else {
                unsigned_ty(wide)
            }
        } else if min >= -128 && max <= 127 {
            Ty::Char as i64
        } else if min >= -32768 && max <= 32767 {
            Ty::Short as i64
        } else if min >= i32::MIN as i64 && max <= i32::MAX as i64 {
            Ty::Int as i64
        } else {
            wide
        }
    }

    /// Parse `{ A, B = 5, C, ... }` -- the constants list of an
    /// `enum`. On entry tk is `{`; on exit the closing `}` has
    /// been consumed. Each constant is registered as a
    /// `Token::Num`-class symbol with `val` set to its enumerated
    /// value, so subsequent uses (including in array dimensions
    /// via `parse_constant_int`) resolve correctly; once the list ends,
    /// each records its enumeration `id`.
    pub(super) fn parse_enum_body(&mut self, id: usize) -> Result<EnumBody, C5Error> {
        self.next()?; // consume `{`
        let mut i: i64 = 0;
        let mut captured: alloc::vec::Vec<(String, i64)> = alloc::vec::Vec::new();
        let mut sym_indexes: alloc::vec::Vec<usize> = alloc::vec::Vec::new();
        while self.lex.tk != '}' {
            if self.lex.tk != Token::Id {
                return Err(self.compile_err(Code::SYNTAX, "bad enum identifier"));
            }
            let idx = self.lex.curr_id_idx;
            let name = self.symbols[idx].name.clone();
            self.next()?;
            // C23 6.7.2.2p1 and GNU C: attributes may follow the name.
            let outer = self.pending.attrs.deprecated.take();
            self.skip_attribute_specifiers()?;
            let deprecated = core::mem::replace(&mut self.pending.attrs.deprecated, outer);
            if self.lex.tk == Token::Assign {
                self.next()?;
                // Constant expression -- handles literals, unary
                // signs, parens, casts, shifts (`1 << 8`), the
                // conditional operator, and identifiers bound to
                // prior `Token::Num` enum entries / `#define`d
                // constants.
                i = self.parse_constant_int()?;
            }
            // Inside a function the enumerator has block scope (C99
            // 6.2.1p4): a name the current scope already declared is a
            // redeclaration (6.7p3); otherwise the outer binding is
            // saved and restored at scope exit. File scope binds
            // permanently.
            let idx = self.claim_file_scope_name(idx);
            self.rebind_scoped(idx)?;
            self.symbols[idx].binding.deprecated = deprecated;
            self.symbols[idx].class = Token::Num as i64;
            self.symbols[idx].incomplete_enum_tag = None;
            self.symbols[idx].enumeration = None;
            // During the body the constant carries its value's own type
            // so a reference from a later enumerator converts correctly;
            // `parse_enum_decl` restamps the list once the type is known.
            self.symbols[idx].type_ = enumerator_constant_ty(i, self.enum_wide_ty());
            self.symbols[idx].val = i;
            captured.push((name, i));
            sym_indexes.push(idx);
            i += 1;
            self.list_separator('}', "enumerator")?;
        }
        self.next()?; // consume `}`
        // Value range drives the packed-enum underlying-type choice; the
        // caller records the resulting EnumDef once packedness is known.
        let min = captured.iter().map(|&(_, v)| v).min().unwrap_or(0);
        let max = captured.iter().map(|&(_, v)| v).max().unwrap_or(0);
        for &idx in &sym_indexes {
            self.symbols[idx].enumeration = Some(id as u32);
        }
        Ok((min, max, captured, sym_indexes))
    }
}
