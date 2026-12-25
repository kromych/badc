//! Struct / union bodies.
//!
//! `parse_aggregate_base_type` dispatches here on `struct Tag { ... }` /
//! `union Tag { ... }` at a base-type position. The body parse consumes the
//! member list and lays it out: nothing outside this module reads the
//! layout state, so the bit-packing rules stay in one place.

use crate::c5::token::is_decl_modifier;
use alloc::format;
use alloc::vec::Vec;

use super::super::token::Token;
use super::Compiler;
use super::decl_base;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{AnonBitfield, AnonMember, StructField};
use crate::badc_codegen::types::{
    as_long_double, is_pointer_ty, is_struct_value_ty, long_double_ty, round_up, struct_id_of,
    struct_ty_for,
};

/// The running layout of one aggregate body: the next offset, the alignment
/// maxima its members contribute, and the bit cursor of the current bitfield
/// run (C99 6.7.2.1).
struct AggregateLayout {
    offset: usize,
    /// Running max member alignment, which is the aggregate's own.
    align: usize,
    /// The part of it that alignment attributes contribute; the automatic-
    /// storage placement decision reads it off the StructDef.
    explicit: usize,
    /// The same max with every alignment attribute and packing request
    /// removed -- the floor a variable-level `aligned(N)` cannot go below.
    natural: usize,
    /// Inside a run of bitfields sharing a storage unit.
    bf_active: bool,
    /// Next free bit, measured from the start of the aggregate.
    bf_bit_cursor: usize,
    /// A packed bit-field awaits its access window (`bit_unit_size` 0).
    windows_to_fit: bool,
}

impl Default for AggregateLayout {
    fn default() -> Self {
        Self {
            offset: 0,
            align: 1,
            explicit: 0,
            natural: 1,
            bf_active: false,
            bf_bit_cursor: 0,
            windows_to_fit: false,
        }
    }
}

/// The type prefix one member group shares, and the carriers a declarator
/// through it reads.
struct MemberBase {
    field_base: i64,
    /// The enum tag the base names before the tag's definition.
    incomplete_enum_tag: Option<u32>,
    anon_aggregate_inner_id: Option<usize>,
    group_align: usize,
    /// `_Alignas` among the specifiers, which no bit-field may carry.
    group_alignas: i64,
    /// `packed` among the specifiers, which packs every declarator.
    group_packed: bool,
    base_spelling: crate::badc_codegen::symbol::DeclSpelling,
    type_align_override: usize,
    /// The specifiers name no type: each declarator takes `int`.
    implicit_int: bool,
}

/// How a packed re-layout clamps its members: the attribute drops every
/// member's natural alignment to 1 and lets an explicit `aligned(N)`
/// stand; `#pragma pack(N)` keeps each member's placed alignment, which
/// the member placer already clamped to N, request included.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Packing {
    Attribute,
    Pragma(usize),
}

/// What the group's specifiers and this declarator fix about a member's
/// placement, before its own type is consulted.
struct MemberShape {
    is_union: bool,
    /// The bit-field width: 0 for a member that is not one, and for an
    /// unnamed one that only closes the storage unit.
    bit_width: u32,
    /// `__attribute__((packed))` on the aggregate or on the member.
    attr_packed: bool,
    /// Alignment the group's attribute asks for.
    group_align: usize,
    /// Alignment this declarator's own attribute asks for.
    decl_align: usize,
    /// Alignment a typedef base carries; it replaces the natural one.
    type_align_override: usize,
}

/// Where a member landed: its offset and placement alignment, and for a
/// bitfield the bit position and the storage unit its extraction reads
/// (C99 6.7.2.1p11).
struct MemberPlacement {
    offset: usize,
    align: usize,
    /// The alignment attributes on the member ask for; in the MS layout
    /// also what its type requires, which no packing lowers.
    required: usize,
    bit_offset: u32,
    bit_width: u32,
    bit_unit: usize,
}

impl Compiler {
    /// Parse a `struct Name { ... }` / `union Name { ... }` body and lay it
    /// out. A member is placed at its own alignment, or at the `aligned(N)` /
    /// `_Alignas(N)` one it asks for; the aggregate takes the maximum. A
    /// union places every member at offset 0 and takes the maximum size.
    ///
    /// On entry `tk` is `{`; on exit it is the token after the closing `}`.
    ///
    /// Returns the entry the body filled and, for a C23 redefinition of a
    /// tag the scope already defined, that definition, which
    /// [`Self::settle_tag_redefinition`] compares once the attributes after
    /// the body applied.
    pub(super) fn parse_aggregate_body(
        &mut self,
        name: &str,
        is_union: bool,
        packed: bool,
    ) -> Result<(usize, Option<usize>), C5Error> {
        // The attributes preceding the tag (`__declspec(align(16)) struct S
        // { ... } s;`) and the type carriers belong to the enclosing
        // declaration; each member declaration starts from its own, so a
        // `const` in a member's parameter list leaves `s` unqualified.
        let decl_attrs = core::mem::take(&mut self.pending.attrs);
        let carriers = self.pending.take_decl_type_carriers();
        self.zig_body(true);
        let r = self.parse_aggregate_body_inner(name, is_union, packed);
        self.zig_body(false);
        self.pending.restore_decl_type_carriers(carriers);
        self.pending.attrs = decl_attrs;
        r
    }

    /// Consume a pending `__attribute__((aligned(N)))` / `_Alignas(N)`
    /// carried by a member and validate it. Struct layout honors any
    /// power-of-two alignment up to `MAX_STATIC_ALIGN`, which is what the
    /// data section and static-object placement can realize; an automatic
    /// object of such a type is diagnosed at its declaration instead.
    fn take_member_align(&mut self) -> Result<i64, C5Error> {
        let m_align = core::mem::take(&mut self.pending.attrs.align);
        self.pending.attrs.alignas = 0;
        if m_align > 0 && !(m_align as usize).is_power_of_two() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("member alignment {m_align} is not a power of two"),
            ));
        }
        if m_align > crate::badc_codegen::target::MAX_STATIC_ALIGN as i64 {
            return Err(self.compile_err(
                Code::LIMIT,
                format!(
                    "member alignment {m_align} is not supported (at most {})",
                    crate::badc_codegen::target::MAX_STATIC_ALIGN
                ),
            ));
        }
        Ok(m_align)
    }

    fn parse_aggregate_body_inner(
        &mut self,
        name: &str,
        is_union: bool,
        packed: bool,
    ) -> Result<(usize, Option<usize>), C5Error> {
        let at = self.lex.tok_start();
        let (struct_id, prior) = match self.reread_tag_body() {
            Some((id, true)) => {
                self.skip_reread_tag_body();
                return Ok((id, None));
            }
            // The first reading's scope closed: the entry is laid out again,
            // and what the body declares is declared in this scope.
            Some((id, false)) => {
                self.tag_scopes.bind(name, id);
                self.structs[id] =
                    crate::badc_codegen::types::StructDef::incomplete_tag(name, is_union, false);
                (id, None)
            }
            None => self.register_aggregate_tag(name, is_union)?,
        };
        self.next()?; // consume `{`

        let mut layout = AggregateLayout::default();

        while self.lex.tk != '}' {
            // C11 6.7.2.1: a static_assert-declaration may appear in the
            // struct-declaration-list. It declares no member, so handle
            // it before the field-type parse and continue.
            if self.lex.tk == Token::StaticAssert {
                self.parse_static_assert()?;
                continue;
            }
            // An empty struct-declaration (a stray `;`) declares no
            // member: an extension, as C99 6.7.2.1 has no such form.
            if self.lex.tk == ';' {
                self.next()?;
                continue;
            }
            self.pending.attrs = super::DeclAttrs::default();
            let base = self.parse_member_base_type(name)?;
            if let Some(inner_id) = base.anon_aggregate_inner_id
                && self.lex.tk == ';'
            {
                self.promote_unnamed_member(struct_id, inner_id, is_union, packed, &mut layout)?;
                self.next()?; // consume `;`
                continue;
            }

            self.parse_member_declarators(struct_id, &base, is_union, packed, &mut layout)?;

            if self.lex.tk != ';' {
                return Err(self.compile_err(Code::SYNTAX, "semicolon expected after struct field"));
            }
            self.next()?;
        }
        self.next()?; // consume `}`
        if prior.is_none() {
            self.record_tag_body(at, struct_id);
        }
        self.finish_aggregate_layout(struct_id, &layout, packed);
        Ok((struct_id, prior))
    }

    /// The type a body read into `id` defines: `id`, or for a redefinition
    /// of `prior` that definition when the two are compatible.
    pub(super) fn settle_tag_redefinition(
        &self,
        id: usize,
        prior: Option<usize>,
    ) -> Result<usize, C5Error> {
        let Some(prior) = prior else {
            return Ok(id);
        };
        if !self.aggregates_compatible(prior, id) {
            let p = &self.structs[prior];
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!(
                    "{} `{}` redefined with different members",
                    p.keyword(),
                    p.name
                ),
            ));
        }
        Ok(prior)
    }

    /// C23 6.2.7p1: two structure or union definitions are compatible when
    /// their members correspond one to one, in order, with the same names,
    /// compatible types and bit-field widths. A member of an untagged type
    /// each definition spells anew has two distinct types; an anonymous
    /// member's members compare as members. The layouts, which follow from
    /// that and from the attributes, must also agree.
    fn aggregates_compatible(&self, a: usize, b: usize) -> bool {
        let (x, y) = (&self.structs[a], &self.structs[b]);
        let same_shape = x.name == y.name
            && (x.is_union, x.is_vector, x.is_array) == (y.is_union, y.is_vector, y.is_array)
            && (x.size, x.align, x.fields.len()) == (y.size, y.align, y.fields.len());
        same_shape
            && x.fields.iter().zip(&y.fields).all(|(f, g)| {
                (
                    &f.name,
                    f.ty,
                    f.offset,
                    f.bit_offset,
                    f.bit_width,
                    f.array_size,
                ) == (
                    &g.name,
                    g.ty,
                    g.offset,
                    g.bit_offset,
                    g.bit_width,
                    g.array_size,
                ) && f.array_dims == g.array_dims
            })
    }

    /// The comma-separated declarators sharing one type prefix. Each is
    /// routed through `parse_declarator`, so a function-pointer member
    /// (`int (*cmp)(int, int);`) and an array member (`int counts[8];`) parse
    /// under the same rules as a local or a global.
    fn parse_member_declarators(
        &mut self,
        struct_id: usize,
        base: &MemberBase,
        is_union: bool,
        packed: bool,
        layout: &mut AggregateLayout,
    ) -> Result<(), C5Error> {
        let &MemberBase {
            field_base,
            incomplete_enum_tag,
            group_align,
            group_alignas,
            group_packed,
            base_spelling,
            type_align_override,
            implicit_int,
            ..
        } = base;
        // A function-pointer typedef base (`fn_t a, b;`) seeds its lineage
        // into `self.pending` once, and the per-declarator `.take()` below
        // would leave the later declarators without it; capture it here and
        // re-seed each iteration.
        let base_field_fn_ptr_indirection = self.pending.fn_ptr_indirection;
        let base_field_fn_ptr_ret_indirection = self.pending.fn_ptr_ret_indirection;
        let base_field_is_function_type = self.pending.base_is_function_type;
        // A function-pointer typedef base (`fn_t cb;`) seeds its function
        // type once; a nested base-type parse inside `parse_declarator`
        // would clear it, and the per-declarator `.take()` zeros it for
        // declarators after the first. Capture and re-seed each iteration
        // so a typedef'd fn-pointer field inherits it the same way a local
        // does (an inline declarator prototype still overrides it).
        let base_field_fn_type = self.pending.fn_ptr_type.clone();
        let spec_attrs = self.pending.attrs.clone();
        loop {
            self.pending.attrs = spec_attrs.clone();
            // Anonymous bitfield (`int :N;`) -- skips a name and
            // just reserves bits for padding. Detected by `:`
            // appearing in declarator position.
            if self.lex.tk == ':' {
                self.pending.attrs.packed = false;
                if implicit_int {
                    let what = super::decl_base::ImplicitInt::Declarator(usize::MAX);
                    self.report_implicit_int(what, self.site())?;
                }
                if group_alignas > 0 {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "alignment specified for an unnamed bit-field",
                    ));
                }
                let width = self.parse_bitfield_width(field_base, false)?;
                self.pending.attrs.transparent_union = false;
                let mut unit_ty = field_base;
                if let Some(m) = self.pending.attrs.mode.take() {
                    unit_ty = self.apply_mode_to_type(unit_ty, m)?;
                }
                let own_packed = core::mem::take(&mut self.pending.attrs.packed);
                let shape = MemberShape {
                    is_union,
                    bit_width: width,
                    attr_packed: packed || group_packed || own_packed,
                    group_align,
                    decl_align: self.take_member_align()?.max(0) as usize,
                    type_align_override,
                };
                self.place_anonymous_bitfield(struct_id, unit_ty, &shape, layout);
                if self.lex.tk == ',' {
                    self.next()?;
                    continue;
                }
                break;
            }

            self.pending.fn_ptr_indirection = base_field_fn_ptr_indirection;
            self.pending.fn_ptr_ret_indirection = base_field_fn_ptr_ret_indirection;
            self.pending.base_is_function_type = base_field_is_function_type;
            self.pending.fn_ptr_type = base_field_fn_type.clone();
            self.pending.attrs.packed = group_packed;
            let saved_member_ctx = self.pending.in_member_declarator;
            self.pending.in_member_declarator = true;
            self.pending.member_decl_save = None;
            let declarator_at = self.site();
            let declared = self.parse_named_declarator(field_base);
            self.pending.in_member_declarator = saved_member_ctx;
            let (id_idx, mut field_ty, mut field_array_size, mut field_zero_len) = declared?;
            if implicit_int {
                let what = super::decl_base::ImplicitInt::Declarator(id_idx);
                self.report_implicit_int(what, declarator_at)?;
            }
            // A member may carry a trailing attribute
            // (`int x __attribute__((aligned(16)));`,
            // `int x __attribute__((deprecated));`). Member-level
            // `packed` clamps this field's alignment to 1 (it both
            // removes the field's leading padding and keeps it from
            // raising the aggregate's alignment), independent of a
            // struct-level `packed`.
            self.skip_attribute_specifiers()?;
            let bit_width = if self.lex.tk == ':' {
                // The 128-bit integer shares the aggregate machinery
                // but is a scalar type, so it takes a bitfield like
                // any other integer type.
                if is_struct_value_ty(field_ty) && !self.is_int128_ty(field_ty) {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "aggregate fields cannot also be bitfields",
                    ));
                }
                // C11 6.7.5p2.
                if group_alignas > 0 || self.pending.attrs.alignas > 0 {
                    let name = self.symbols[id_idx].name.clone();
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        format!("alignment specified for bit-field `{name}`"),
                    ));
                }
                self.parse_bitfield_width(field_ty, true)?
            } else {
                0
            };
            self.pending.attrs.transparent_union = false;
            // An attribute after the bit-field width types the member too.
            field_ty = self.apply_pending_type_attributes(field_ty)?;
            let deprecated = self.pending.attrs.deprecated.clone();
            let name = self.symbols[id_idx].name.clone();
            self.deprecate_tag(struct_id, &name, deprecated);
            self.settle_deprecated(None);
            let field_packed = core::mem::take(&mut self.pending.attrs.packed);
            let alignas = group_alignas.max(self.pending.attrs.alignas) as u32;
            let m_align = self.take_member_align()?;
            // Alignment for this declarator only (a comma-list peer
            // without its own attribute keeps the group alignment).
            let decl_align = if m_align > 0 { m_align as usize } else { 0 };
            // A typedef whose alias is an array contributes
            // its dimension when the declarator stayed at the
            // typedef's element type (`jmp_buf b;` ->
            // `long b[64];`). A declarator that derived a
            // pointer from it (`jmp_buf *p;`) points to the
            // array; the array dimension is part of the
            // pointee and must not re-apply.
            // Peek the carrier without clearing so every
            // field in a comma list sees the dimension; the
            // carrier is reset when the next field's base
            // type is parsed.
            let typedef_dim = self.pending.typedef_base_array_size;
            // A declarator-added dimension over an element whose
            // typedef-carried alignment exceeds its size cannot tile.
            self.check_array_elem_align(
                field_array_size,
                field_ty,
                typedef_dim,
                type_align_override as i64,
            )?;
            // `!= 0` rather than `> 0`: the `-1` count covers both the
            // zero-length (`typedef T A[0]`) and deferred
            // (`typedef T A[]`) aliases, and a member of either
            // occupies no storage while still placing at the element
            // type's alignment.
            if typedef_dim != 0 && field_array_size == 0 && !self.pending.base_array_taken {
                field_array_size = typedef_dim;
                field_zero_len = typedef_dim < 0 && self.pending.typedef_base_zero_len;
                if id_idx != usize::MAX {
                    self.apply_typedef_array_dims(id_idx);
                }
            }
            // Capture the fn-pointer lineage tag from the
            // declarator (set by the function-pointer branch
            // of `parse_declarator`) into the field record so
            // a later `s.cb(...)` / `(*s.cb)(...)` access can
            // recognize the C99 6.3.2.1p4 decay no-op. Always
            // consume the side-channel: leaking it across the
            // closing `}` would mistreat the typedef name in
            // `typedef struct { ... } T;` as a fn-pointer
            // alias.
            let field_fn_ptr_indirection = self.pending.fn_ptr_indirection.take().unwrap_or(0);
            let field_fn_ptr_ret_indirection =
                core::mem::take(&mut self.pending.fn_ptr_ret_indirection);
            // The function type a function-pointer member leads to, its
            // convention included (`efi_status_t (__efiapi *exit)(...)`).
            let field_fn_type = self.take_decl_fn_type()?.unwrap_or_default();
            let is_aggregate_value = is_struct_value_ty(field_ty);
            // C99 6.7.2.1: a member must have complete type, and an
            // array of an incomplete type is itself incomplete. Only a
            // forward-declared tag is incomplete; size cannot stand in
            // for that, since a complete empty `struct {}` and a struct
            // whose only member is a flexible array both have size 0.
            let field_name = self.symbols[id_idx].name.clone();
            if let Some(t) = self
                .sve_type_of(field_ty)
                .and_then(|_| self.sizeless_spelling(field_ty))
            {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("field `{field_name}` has sizeless type `{t}`"),
                ));
            }
            if is_aggregate_value && self.incomplete_aggregate_tag(field_ty).is_some() {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("field `{field_name}` has incomplete type"),
                ));
            }
            // C99 6.7.2.1p8: no member has a variably modified type.
            if self.vla_value_slot(field_ty).is_some() {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("field `{field_name}` has a variably modified type"),
                ));
            }

            if bit_width > 0 && field_array_size != 0 {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "array fields cannot also be bitfields",
                ));
            }
            let shape = MemberShape {
                is_union,
                bit_width,
                attr_packed: packed || field_packed,
                group_align,
                decl_align,
                type_align_override,
            };
            let placement = self.place_member_field(field_ty, field_array_size, &shape, layout)?;
            let field_offset = placement.offset;
            let placed_align = placement.align;
            let bit_offset = placement.bit_offset;
            let bit_width = placement.bit_width;
            let bit_unit = placement.bit_unit;

            let field_inner_array_size = self.symbols[id_idx].inner_array_size;
            let field_array_dims = core::mem::take(&mut self.symbols[id_idx].array_dims);
            // The member's shape is now in the field record; hand the
            // ordinary-namespace symbol back to whatever declared it.
            if let Some((idx, saved)) = self.pending.member_decl_save.take() {
                self.symbols[idx] = *saved;
            }
            let field_spelling = self.decl_spelling(base_spelling);
            let enum_tag = incomplete_enum_tag.filter(|&t| {
                crate::badc_codegen::types::is_pointer_ty(field_ty)
                    || self.is_ms_forward_enum(t as usize)
            });
            self.zig_note_field(struct_id);
            self.structs[struct_id].fields.push(StructField {
                name: field_name,
                offset: field_offset,
                ty: field_ty,
                enum_tag,
                array_size: field_array_size,
                inner_array_size: field_inner_array_size,
                array_dims: field_array_dims,
                zero_len: field_zero_len,
                bit_offset,
                bit_width,
                bit_unit_size: if bit_width > 0 { bit_unit as u8 } else { 0 },
                fn_ptr_indirection: field_fn_ptr_indirection,
                fn_ptr_ret_indirection: field_fn_ptr_ret_indirection,
                fn_type: field_fn_type,
                anon_union_group: 0,
                anon_struct_group: 0,
                alignas,
                explicit_align: placement.required as u32,
                type_align: if bit_width > 0 {
                    type_align_override as u32
                } else {
                    0
                },
                align: placed_align as u32,
                packed: shape.attr_packed,
                decl_spelling: field_spelling,
            });

            if self.lex.tk == ',' {
                self.next()?;
                continue;
            }
            break;
        }
        Ok(())
    }

    /// An anonymous bitfield (`int :N;`) reserves bits without naming a
    /// member. A zero width aligns the next member to the next boundary of
    /// the declared type's alignment (C99 6.7.2.1p11).
    fn place_anonymous_bitfield(
        &mut self,
        struct_id: usize,
        field_base: i64,
        shape: &MemberShape,
        layout: &mut AggregateLayout,
    ) {
        let &MemberShape {
            is_union,
            bit_width: width,
            attr_packed: packed,
            group_align,
            decl_align,
            type_align_override,
        } = shape;
        let explicit = group_align.max(decl_align);
        let unit = self.size_of_type(field_base).max(1);
        let ms_align = if packed {
            1
        } else {
            self.align_of_type(field_base).min(self.lex.current_pack())
        };
        // Recorded so the post-body `packed` re-lay reproduces
        // the same placement: the member has no name, so
        // `fields` cannot carry it.
        let mut record = AnonBitfield {
            before: self.structs[struct_id].fields.len() as u32,
            width,
            unit: unit.min(u8::MAX as usize) as u8,
            align: ms_align.clamp(1, u8::MAX as usize) as u8,
            explicit_align: explicit as u32,
            type_align: type_align_override as u32,
            bit_start: 0,
            packed,
        };
        let type_align = record.declared_align();
        if width == 0 {
            // C99 6.7.2.1p11: a width-zero bitfield aligns
            // the next field to the start of the next
            // storage unit of the bitfield's base type.
            if !is_union {
                if !layout.bf_active {
                    layout.bf_bit_cursor = layout.offset * 8;
                }
                layout.bf_bit_cursor = round_up(layout.bf_bit_cursor, type_align.max(explicit) * 8);
                layout.offset = layout.offset.max(layout.bf_bit_cursor / 8);
            }
            layout.bf_active = false;
        } else if is_union {
            // A union member occupies its own storage from
            // offset 0; the bits round up to whole bytes.
            layout.offset = layout.offset.max((width as usize).div_ceil(8));
        } else {
            align_bit_cursor(layout, explicit);
            if packed {
                layout.bf_bit_cursor += width as usize;
                layout.offset = layout.offset.max(layout.bf_bit_cursor.div_ceil(8));
            } else {
                let gcc = self.target.gcc_bitfields();
                place_bitfield(layout, unit, type_align, width, gcc);
            }
            record.bit_start = (layout.bf_bit_cursor - width as usize) as u32;
        }
        self.structs[struct_id].anon_bitfields.push(record);
        // Whether an unnamed bit-field's declared type raises
        // the aggregate's alignment is target-defined. Where
        // it does, a non-zero width is still clamped by
        // `packed` / `#pragma pack`, while the width-zero form
        // keeps its boundary regardless.
        if self.target.align_anon_bitfield() {
            let cap = if width == 0 {
                crate::badc_codegen::target::MAX_STATIC_ALIGN
            } else if packed {
                1
            } else {
                self.lex.current_pack()
            };
            layout.align = layout.align.max(type_align.min(cap)).max(explicit);
        }
    }

    /// The width after a bit-field's `:`, which C99 6.7.2.1p3 bounds by the
    /// width of `ty` and allows to be 0 only for an unnamed one, and the GNU
    /// attribute list that may follow it.
    fn parse_bitfield_width(&mut self, ty: i64, named: bool) -> Result<u32, C5Error> {
        // C11 6.7.2.1p5: no atomic type is among the bit-field types.
        if self.quals.is_atomic_object_ty(ty) {
            return Err(self.compile_err(Code::INVALID_DECLARATION, "bit-field has atomic type"));
        }
        self.next()?; // `:`
        let n = self.parse_constant_int()?;
        if n < 0 || (named && n == 0) {
            let want = if named { "positive" } else { "non-negative" };
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("bitfield width must be {want} (got {n})"),
            ));
        }
        let type_bits = (self.size_of_type(ty).max(1) * 8) as i64;
        if n > type_bits {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("bitfield width {n} exceeds the {type_bits}-bit declared type"),
            ));
        }
        if self.lex.tk == Token::Attribute
            && self.symbols[self.lex.curr_id_idx]
                .name
                .starts_with("__attribute")
        {
            self.skip_attribute_specifiers()?;
        }
        Ok(n as u32)
    }

    /// Place one member: a bitfield at the running bit cursor, any other at
    /// its own alignment. Both advance the layout.
    fn place_member_field(
        &mut self,
        field_ty: i64,
        field_array_size: i64,
        shape: &MemberShape,
        layout: &mut AggregateLayout,
    ) -> Result<MemberPlacement, C5Error> {
        let &MemberShape {
            is_union,
            bit_width,
            attr_packed,
            group_align,
            decl_align,
            type_align_override,
        } = shape;
        let mut bit_offset: u32 = 0;
        let mut bit_unit: usize = 0;
        let placed_align: usize;
        let required: usize;
        let ms = self.target.ms_layout();
        let field_offset: usize;
        // `int x:N` packs N bits into a shared storage unit; the layout's bit
        // cursor says whether a run of them is already open.
        // Storage-unit width (bytes) the extraction reads for a
        // bitfield; the declared type's size. Zero for a
        // non-bitfield field.
        // Placement alignment of a non-bitfield member, recorded on
        // the field so `__alignof__` on a member lvalue reports it.
        if bit_width > 0 {
            // GCC's layout takes a typedef's alignment either way, MS a raise.
            let pack = self.lex.current_pack();
            let size = self.size_of_type(field_ty).max(1);
            let natural = self.align_of_type(field_ty);
            let type_align = if type_align_override > 0 {
                type_align_override
            } else {
                natural
            };
            required = group_align.max(decl_align);
            let typedef_raise = if ms { type_align_override } else { 0 };
            placed_align = if attr_packed {
                1
            } else if ms {
                natural.min(pack)
            } else {
                type_align.min(pack)
            }
            .max(required)
            .max(typedef_raise);
            layout.explicit = layout
                .explicit
                .max(if ms { required } else { required.min(pack) });
            layout.align = layout.align.max(required);
            if is_union {
                // C99 6.7.2.1: a union bitfield takes the bytes its bits
                // reach and aligns the union to its type, which pads it to
                // the whole unit unless that alignment is lowered.
                field_offset = 0;
                bit_offset = 0;
                let unit_align = if attr_packed { 1 } else { type_align };
                layout.offset = layout.offset.max((bit_width as usize).div_ceil(8));
                layout.align = layout.align.max(unit_align);
                if unit_align < size {
                    layout.windows_to_fit = true;
                } else {
                    bit_unit = size;
                }
            } else if attr_packed {
                // The next bit, whatever units it straddles, and no
                // alignment; the access window is fitted to the final size.
                align_bit_cursor(layout, required);
                field_offset = layout.bf_bit_cursor / 8;
                bit_offset = (layout.bf_bit_cursor % 8) as u32;
                layout.bf_bit_cursor += bit_width as usize;
                layout.offset = layout.offset.max(layout.bf_bit_cursor.div_ceil(8));
                layout.windows_to_fit = true;
            } else {
                // C99 6.7.2.1p11 / p13: the bitfield's
                // addressable storage unit is implementation
                // defined. Place it at the running bit cursor,
                // its addressable unit sized at the declared
                // type; under a lowered alignment its access window
                // is fitted to the final size.
                align_bit_cursor(layout, required);
                let gcc = self.target.gcc_bitfields();
                (field_offset, bit_offset) =
                    place_bitfield(layout, size, type_align, bit_width, gcc);
                if type_align < size {
                    layout.windows_to_fit = true;
                } else {
                    bit_unit = size;
                }
                layout.align = layout.align.max(type_align);
            }
        } else {
            // Regular (non-bitfield) field. Seal any pending
            // bitfield run so the next byte is correctly
            // aligned for a new field.
            layout.bf_active = false;

            // `__attribute__((packed))` and `#pragma pack(N)` clamp different
            // things: the attribute drops a member's natural alignment to 1
            // and leaves an explicit `aligned(N)` on that member standing,
            // while the pragma clamps the finished value, explicit request
            // included.
            let pack = self.lex.current_pack();
            let elem_size = self.size_of_type(field_ty);
            // A complete but empty `struct {}` member contributes no
            // storage (GNU C), so the following member shares its
            // offset -- which is what the `__DECLARE_FLEX_ARRAY`
            // idiom (`struct {} __empty; T arr[];`) relies on. Its
            // alignment still applies: an empty type carrying
            // `aligned(N)` places the member, and raises the
            // containing type, at N. MSVC gives the type storage.
            let is_empty_aggregate = is_struct_value_ty(field_ty)
                && self.structs[struct_id_of(field_ty)].fields.is_empty()
                && !self.target.ms_layout();
            let field_storage = if is_empty_aggregate {
                0
            } else if field_array_size > 0 {
                self.element_count(field_array_size, elem_size as i64)? as usize
            } else if field_array_size < 0 {
                // Flexible array member (`T v[]`, C99
                // 6.7.2.1p16): contributes no storage to the
                // struct size (it may still raise the struct's
                // alignment via `field_align` below).
                0
            } else {
                elem_size
            };
            // `aligned(N)` raises the field above its natural
            // alignment; `#pragma pack(N)` then lowers the result,
            // explicit attribute included (an `aligned(64)` member
            // under `pack(1)` has alignment 1). A pack request above
            // 16 packs nothing. A typedef's explicit type alignment
            // replaces the field's natural alignment (it may lower
            // it), except through a pointer declarator or under
            // `packed`, which drops a type attribute to 1 (a member
            // `_Alignas` survives packing via `decl_align`).
            let typedef_align = type_align_override > 0 && !is_pointer_ty(field_ty);
            let natural_align = if attr_packed {
                1
            } else if typedef_align && !ms {
                type_align_override
            } else {
                self.align_of_type(field_ty)
            };
            // The field's explicit alignment sources; a nested
            // aggregate contributes its own attribute-derived part.
            let mut fe = group_align.max(decl_align);
            if typedef_align && (ms || !attr_packed) {
                fe = fe.max(type_align_override);
            }
            if is_struct_value_ty(field_ty) {
                fe = fe.max(self.structs[struct_id_of(field_ty)].explicit_align as usize);
            }
            // The MS layout packs only the natural alignment: what the
            // member or its type asks for stands (MSVC's `align` rule).
            let field_align = if ms {
                natural_align.min(pack).max(fe)
            } else {
                natural_align.max(group_align).max(decl_align).min(pack)
            };
            placed_align = field_align;
            required = if ms { fe } else { group_align.max(decl_align) };
            if field_align > layout.align {
                layout.align = field_align;
            }
            layout.natural = layout.natural.max(self.unattributed_align_of(field_ty));
            let fe = if ms { fe } else { fe.min(pack) };
            layout.explicit = layout.explicit.max(fe.min(field_align.max(1)));
            field_offset = if is_union {
                0
            } else {
                layout.offset = round_up(layout.offset, field_align);
                let off = layout.offset;
                // Each term is at most `PTRDIFF_MAX`, so the sum does not wrap.
                layout.offset += field_storage;
                off
            };
            if is_union && field_storage > layout.offset {
                layout.offset = field_storage;
            }
            if layout.offset > crate::badc_codegen::types::MAX_OBJECT_BYTES as usize {
                let kind = if is_union { "union" } else { "structure" };
                return Err(self.compile_err(
                    Code::LIMIT,
                    alloc::format!("size of the {kind} is too large"),
                ));
            }
        }
        Ok(MemberPlacement {
            offset: field_offset,
            align: placed_align,
            required,
            bit_offset,
            bit_width,
            bit_unit,
        })
    }

    /// Pre-register the tag, or recycle a forward declaration of it, so a
    /// self-referential pointer member finds the aggregate mid-definition.
    /// C99 6.2.1: only a tag in the same scope makes this a redefinition; one
    /// in an outer scope is shadowed by the declaration here.
    ///
    /// From C23 a definition of a tag the scope already defined is taken
    /// when the two are compatible (C23 6.7.2.3, under `-std=c23` and not
    /// before): the body is read into an entry no tag names, returned with
    /// the prior definition to compare.
    fn register_aggregate_tag(
        &mut self,
        name: &str,
        is_union: bool,
    ) -> Result<(usize, Option<usize>), C5Error> {
        // Pre-register or recycle a forward declaration so
        // self-referential pointer fields can find this aggregate
        // mid-definition. C99 6.2.1: only a tag in the SAME scope
        // makes this a redefinition; a tag of the same name in an
        // outer scope is shadowed by a fresh declaration here.
        let keyword = if is_union { "union" } else { "struct" };
        let struct_id = match self.find_tag_in_current_scope(name) {
            Some(id) => {
                self.check_tag_kind(id, keyword)?;
                if !self.structs[id].fields.is_empty() {
                    if self.std.c23_keywords() {
                        self.structs
                            .push(crate::badc_codegen::types::StructDef::incomplete_tag(
                                name, is_union, false,
                            ));
                        return Ok((self.structs.len() - 1, Some(id)));
                    }
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        format!("{keyword} `{name}` already defined"),
                    ));
                }
                id
            }
            None => self.declare_tag(name, is_union, false),
        };
        Ok((struct_id, None))
    }

    /// The type prefix of one member group: the specifiers, the type they
    /// name, and the carriers a declarator through it reads (C99 6.7.2.1).
    fn parse_member_base_type(&mut self, name: &str) -> Result<MemberBase, C5Error> {
        // This reader seeds the carriers itself; clear what the previous
        // member group left, or `jmp_buf env;` before `int code;` would make
        // the scalar an array. TODO: route the specifiers through
        // `parse_decl_specifiers`, which resets them on entry.
        self.pending.clear_base_array();
        self.pending.type_align = 0;
        let _ = self.take_base_spelling();
        let mut mods = decl_base::IntModifiers::default();
        // A `struct` / `union` prefix whose members promote into the
        // enclosing aggregate when no declarator follows: C11 6.7.2.1p13 for
        // the untagged form, the unnamed-field extension gcc spells
        // `-fms-extensions` for a tagged one. The promotion is decided after
        // the prefix parse, on whether a `;` follows.
        let mut anon_aggregate_inner_id: Option<usize> = None;
        let mut atomic_field_base: Option<i64> = None;
        // `__attribute__((aligned(N)))` before the declarator raises the
        // alignment of every member of the group; a per-declarator one adds
        // to it at placement.
        let mut group_align: usize = 0;
        let mut group_alignas = 0;
        let mut group_packed = false;
        // C99 6.7.2p2 admits the qualifiers in any order, so a leading
        // `volatile int x;` folds like the trailing spelling.
        let mut leading_quals: i64 = 0;
        let mut saw_qualifier = false;
        while is_decl_modifier(self.lex.tk) {
            if self.lex.tk == Token::Attribute {
                group_packed |= self.skip_attribute_specifiers()?;
                group_alignas = group_alignas.max(self.pending.attrs.alignas);
                let m_align = self.take_member_align()?;
                if m_align > 0 {
                    group_align = group_align.max(m_align as usize);
                }
                continue;
            }
            if self.lex_is_atomic_specifier() {
                // C11 6.7.2.4 atomic type specifier `_Atomic(type-name)`
                // as a field base type, distinct from the `_Atomic`
                // qualifier below.
                atomic_field_base = self.try_parse_atomic_type_specifier()?;
                continue;
            }
            if self.try_consume_int_modifier(&mut mods)? {
                continue;
            }
            leading_quals |= self.lex_qualifier_bits();
            self.pending.spell_base_const |= self.lex_is_const_qual();
            self.pending.spell_base_restrict |= self.lex_is_restrict_qual();
            saw_qualifier = true;
            self.next()?;
        }
        let mut implicit_int = false;
        let mut incomplete_enum_tag = None;
        let field_base_tok = self.lex.tk;
        let mut field_base = if let Some(inner) = atomic_field_base {
            inner
        } else if self.lex.tk == Token::Typeof {
            // `typeof ( ... ) member;` (C23 6.7.2.5): the operand's
            // type is the member's type.
            self.parse_typeof_specifier()?
        } else if self.lex.tk == Token::Int {
            self.next()?;
            mods.int_base()
        } else if self.lex.tk == Token::Char {
            self.next()?;
            mods.char_tag(self.lex.char_signed)
        } else if self.lex.tk == Token::Void {
            self.next()?;
            // `void *p;` / `void (*fp)(...);` fields. Bare
            // `void m;` is a constraint violation (incomplete
            // type) c5 doesn't reject here; such a field just
            // allocates 1 byte, per the representation.
            crate::badc_codegen::types::void_ty()
        } else if self.lex.tk == Token::Float {
            self.next()?;
            Ty::Float as i64
        } else if self.lex.tk == Token::Double {
            self.next()?;
            if mods.saw_long() {
                long_double_ty()
            } else {
                Ty::Double as i64
            }
        } else if self.lex.tk == Token::Struct || self.lex.tk == Token::Union {
            let (ty, inner_id) = self.parse_nested_aggregate_member(name)?;
            anon_aggregate_inner_id = Some(inner_id);
            ty
        } else if self.lex.tk == Token::Enum {
            // C99 6.7.2.2: an `enum X` field takes the enum's type, which
            // a bit-field of it reads with; the shared parse_enum_decl
            // captures the tag + body for DWARF.
            let (enum_field_ty, tag) = self.parse_enum_decl()?;
            incomplete_enum_tag = tag;
            enum_field_ty
        } else if self.is_lex_int128_spelling() {
            // GNU C `__int128` / `__uint128_t` field: a 16-byte type.
            // Needed for kernel-UAPI structs (`asm/sigcontext.h`).
            let tag = self.lex_int128_tag(mods.saw_unsigned);
            self.zig_spell_implicit_typedef(tag);
            self.next()?;
            tag
        } else if self.is_lex_va_list_spelling() {
            // `__builtin_va_list` field: the target's `va_list`
            // representation.
            let tag = self.builtin_va_list_tag();
            self.zig_spell_implicit_typedef(tag);
            self.next()?;
            tag
        } else if let Some(sve) = self.lex_sve_type() {
            let tag = self.sve_type_tag(sve);
            self.next()?;
            tag
        } else if !mods.saw_int_mod && self.is_lex_typedef_name() {
            // C99 6.7.2p2 forbids combining a typedef-name with `unsigned` /
            // `short` / `long` / `signed`, so after an int modifier the
            // identifier is the member's declarator name, not a type specifier.
            // A member takes what a variable declared through the alias does.
            let (ty, tag) = self.typedef_name_base_type()?;
            incomplete_enum_tag = tag;
            // A structure or union typedef with no declarator promotes its
            // members as the tagged form does (`-fms-extensions`).
            if is_struct_value_ty(ty)
                && self.pending.typedef_base_array_size == 0
                && !self.structs[struct_id_of(ty)].is_vector
            {
                anon_aggregate_inner_id = Some(struct_id_of(ty));
            }
            ty
        } else if mods.saw_int_mod {
            mods.int_base()
        } else if saw_qualifier {
            implicit_int = true;
            self.implicit_int_base_type()?
        } else {
            return Err(self.compile_err(Code::SYNTAX, "type expected in struct field"));
        };

        // Trailing specifiers: C99 6.7.2p2 admits any order, so
        // `int long` / `char unsigned` fields re-derive the base
        // tag from the folded modifiers. An attribute among them applies
        // to every declarator; a nested type's own `packed` does not.
        self.pending.attrs.packed = false;
        let (saw_int_mod, trailing_quals) =
            self.consume_trailing_decl_modifiers(&mut mods, None)?;
        group_packed |= core::mem::take(&mut self.pending.attrs.packed);
        group_alignas = group_alignas.max(self.pending.attrs.alignas);
        group_align = group_align.max(self.take_member_align()?.max(0) as usize);
        if saw_int_mod {
            if field_base_tok == Token::Int {
                field_base = mods.int_base();
            } else if field_base_tok == Token::Char {
                field_base = mods.char_tag(self.lex.char_signed);
            } else if field_base_tok == Token::Double && mods.saw_long() {
                // `double long m;` -- the trailing-modifier spelling.
                field_base = as_long_double(field_base);
            }
        }
        // `vector_size(N)` among the specifiers makes the base type a vector,
        // as for any other declaration, so a pointer declarator points to one.
        field_base = self.apply_pending_vector_size(field_base)?;
        self.adopt_base_addr_space(field_base);
        field_base = self
            .quals
            .apply_qual_bits(field_base, leading_quals | trailing_quals);
        self.record_atomic_type(field_base);
        let base_spelling = self.take_base_spelling();

        // A GNU `aligned(N)` carried by a typedef base replaces the member's
        // natural alignment, so a reducing attribute lowers it; a pointer
        // declarator through the alias keeps pointer alignment.
        let type_align_override = core::mem::take(&mut self.pending.type_align) as usize;

        Ok(MemberBase {
            field_base,
            incomplete_enum_tag,
            anon_aggregate_inner_id,
            group_align,
            group_alignas,
            group_packed,
            base_spelling,
            type_align_override,
            implicit_int,
        })
    }

    /// A nested `struct` / `union` member type. Three shapes reach here:
    /// a definition, a tag use, and an untagged body, which registers under
    /// a synthetic tag naming the outer aggregate. Returns the type and the
    /// registered id, which the caller keeps as the promotion candidate a
    /// declarator-less member becomes (C11 6.7.2.1p13).
    fn parse_nested_aggregate_member(&mut self, name: &str) -> Result<(i64, usize), C5Error> {
        let keyword = self.lex.tok_start();
        let nested_is_union = self.lex.tk == Token::Union;
        self.next()?;
        let (nested_packed, head) = self.own_deprecated(Self::skip_attribute_specifiers)?;
        let name_at = self.site();
        // Three shapes: `struct Foo { ... }` (named definition),
        // `struct Foo` (type use), and `struct { ... }` (no tag,
        // registered under a synthesized unique tag). Any of them
        // with no declarator -- next token `;` -- is an unnamed
        // member whose fields promote into the enclosing
        // aggregate.
        let mut inner_anonymous = false;
        let inner_name = if self.lex.tk == Token::Id {
            let name = self.symbols[self.lex.curr_id_idx].name.clone();
            self.next()?;
            name
        } else if self.lex.tk == '{' {
            let kind = if nested_is_union {
                "anon_union"
            } else {
                "anon_struct"
            };
            inner_anonymous = true;
            format!("__{kind}_{}_in_{}", self.structs.len(), name)
        } else {
            return Err(
                self.compile_err(Code::SYNTAX, "aggregate name or `{` expected in field type")
            );
        };
        let inner_id = if self.lex.tk == '{' {
            let site = inner_anonymous.then(|| self.anonymous_type_site(keyword));
            let (id, prior) =
                self.parse_aggregate_body(&inner_name, nested_is_union, nested_packed)?;
            self.structs[id].is_anonymous = inner_anonymous;
            if let Some(site) = site {
                self.quals.locate_untagged_type(id, site);
            }
            let ((), post) = self.own_deprecated(|c| c.apply_post_body_attributes(id))?;
            let id = self.settle_tag_redefinition(id, prior)?;
            self.deprecate_tag(id, "", head.or(post));
            self.zig_block_tag(id);
            id
        } else {
            let id = self.find_or_forward_declare_struct(&inner_name, nested_is_union, false)?;
            match head {
                Some(_) => self.deprecate_tag(id, "", head),
                None => self.note_tag_use(id, name_at),
            }
            id
        };
        Ok((struct_ty_for(inner_id), inner_id))
    }

    /// An unnamed member (a struct / union type prefix with no declarator):
    /// its fields promote into the enclosing aggregate's namespace, rebased
    /// onto the member's offset, so `li.LowPart` names them. Untagged is
    /// C11 6.7.2.1p13; tagged is the `-fms-extensions` unnamed-field
    /// extension, which requires a complete type.
    fn promote_unnamed_member(
        &mut self,
        struct_id: usize,
        inner_id: usize,
        is_union: bool,
        packed: bool,
        layout: &mut AggregateLayout,
    ) -> Result<(), C5Error> {
        if !self.structs[inner_id].is_complete {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "unnamed field has incomplete type",
            ));
        }
        // Seal any pending bitfield run -- the
        // anonymous aggregate is a regular field
        // from the cursor's perspective.
        layout.bf_active = false;

        let inner_size = self.structs[inner_id].size;
        let pack = if packed { 1 } else { self.lex.current_pack() };
        let mut inner_align = self.structs[inner_id].align.min(pack);
        if self.target.ms_layout() {
            inner_align = inner_align.max(self.structs[inner_id].explicit_align as usize);
        }
        if inner_align > layout.align {
            layout.align = inner_align;
        }
        layout.explicit = layout
            .explicit
            .max((self.structs[inner_id].explicit_align as usize).min(inner_align.max(1)));
        layout.natural = layout.natural.max(self.structs[inner_id].natural_align);
        let base_offset = if is_union {
            0
        } else {
            layout.offset = round_up(layout.offset, inner_align);
            let off = layout.offset;
            layout.offset += inner_size;
            off
        };
        if is_union && inner_size > layout.offset {
            layout.offset = inner_size;
        }

        // Copy each inner field into the outer
        // struct's field list, rebased onto
        // `base_offset`. Cloning here (rather than
        // taking by reference) sidesteps the borrow
        // conflict between reading `self.structs[inner_id]`
        // and mutating `self.structs[struct_id]`.
        let inner_fields = self.structs[inner_id].fields.clone();
        // The promoted entries are one member for layout.
        let first = self.structs[struct_id].fields.len() as u32;
        self.structs[struct_id].anon_members.push(AnonMember {
            first,
            count: inner_fields.len() as u32,
            offset: base_offset,
            size: inner_size,
            inner: inner_id,
        });
        for inner_field in inner_fields {
            // Reject name collisions early -- C11
            // says the merged namespace must be
            // unambiguous. Real MSVC silently picks
            // the FIRST one but warns; we mirror
            // that by silently shadowing here too.
            // The `LARGE_INTEGER` shape relies on
            // exactly this (anon-struct LowPart and
            // named-`u`-struct LowPart coexist
            // because the latter is qualified).
            // Members of one anonymous union share a single
            // positional initializer slot; tag them with the
            // inner aggregate's id so the initializer groups
            // them. Anonymous-struct members keep distinct
            // positions, so they propagate any group tag they
            // already carry (a union nested inside).
            // An anonymous union groups its members so a brace
            // selects one; an anonymous struct groups its members
            // so a brace fills them all in order. Tag with the
            // matching id and propagate any group the inner field
            // already carries (a nested anonymous aggregate).
            let (union_group, struct_group) = if self.structs[inner_id].is_union {
                (inner_id as u32 + 1, inner_field.anon_struct_group)
            } else {
                (inner_field.anon_union_group, inner_id as u32 + 1)
            };
            self.structs[struct_id].fields.push(StructField {
                name: inner_field.name,
                offset: base_offset + inner_field.offset,
                ty: inner_field.ty,
                enum_tag: inner_field.enum_tag,
                array_size: inner_field.array_size,
                inner_array_size: inner_field.inner_array_size,
                array_dims: inner_field.array_dims,
                zero_len: inner_field.zero_len,
                bit_offset: inner_field.bit_offset,
                bit_width: inner_field.bit_width,
                bit_unit_size: inner_field.bit_unit_size,
                fn_ptr_indirection: inner_field.fn_ptr_indirection,
                fn_ptr_ret_indirection: inner_field.fn_ptr_ret_indirection,
                fn_type: inner_field.fn_type,
                anon_union_group: union_group,
                anon_struct_group: struct_group,
                alignas: inner_field.alignas,
                explicit_align: inner_field.explicit_align,
                type_align: inner_field.type_align,
                align: inner_field.align,
                packed: inner_field.packed,
                decl_spelling: inner_field.decl_spelling,
            });
        }

        Ok(())
    }

    /// Close the body: cap the aggregate's alignment at what static
    /// placement honors, pad its tail to that alignment, and record the
    /// finished layout on the StructDef.
    fn finish_aggregate_layout(
        &mut self,
        struct_id: usize,
        layout: &AggregateLayout,
        packed: bool,
    ) {
        // Struct alignment tops out at `MAX_STATIC_ALIGN` -- the widest the
        // data section and static-object placement honor. `#pragma pack(N)`
        // further clamps the cap; field-level clamping above already prevents
        // the member alignment from exceeding pack, but cap here too so an empty
        // struct under `pack(1)` still ends up with align=1.
        // NOTE: an automatic (stack) object of an over-aligned type is
        // rejected at its declaration -- the frame uses 8-byte slots and
        // does not realign. Struct layout, static locals and globals honor
        // the full range.
        let pack = if self.target.ms_layout() {
            usize::MAX
        } else {
            self.lex.current_pack()
        };
        let struct_align = layout
            .align
            .min(crate::badc_codegen::target::MAX_STATIC_ALIGN)
            .min(pack)
            .max(self.anon_zero_bitfield_align(struct_id))
            .max(self.pragma_bitfield_align(struct_id));
        // Pad the struct's tail up to its alignment so consecutive
        // elements of an array preserve every field's natural
        // alignment. A struct with no named member -- empty, or holding
        // only a zero-width bitfield -- has size 0: that is the GNU C
        // empty-struct extension (C++ floors it at 1, C does not), and
        // the `sizeof(struct { int:-!!(e); })` compile-time assertion
        // idiom depends on the 0.
        let total = round_up(layout.offset, struct_align);
        self.structs[struct_id].size = total;
        self.structs[struct_id].align = struct_align;
        self.structs[struct_id].explicit_align = layout.explicit.min(struct_align) as u32;
        self.structs[struct_id].natural_align = layout
            .natural
            .min(crate::badc_codegen::target::MAX_STATIC_ALIGN);
        self.structs[struct_id].member_align = struct_align;
        self.structs[struct_id].is_complete = true;
        if layout.windows_to_fit {
            self.fit_bitfield_windows(struct_id, false);
        }
        // The leading spelling lays out exactly like the trailing one.
        // Threading `packed` into the per-member alignment above covers a
        // non-bitfield member; the bit-level packing and the alignment-1
        // result come from the same re-lay the trailing form runs.
        if packed {
            self.repack_struct(struct_id, Packing::Attribute);
        } else if self.target.ms_layout() && self.has_bitfield_members(struct_id) {
            self.ms_relayout(struct_id, self.lex.pragma_pack().map(Packing::Pragma));
        } else if let Some(pack) = self.lex.pragma_pack()
            && self.has_bitfield_members(struct_id)
        {
            // Bit-fields are placed contiguously, straddling storage
            // units, whenever a pack pragma is in effect, whatever its
            // value; the natural placement above is the one that bumps a
            // field to the next unit of its type.
            self.repack_struct(struct_id, Packing::Pragma(pack));
        }
    }

    fn has_bitfield_members(&self, struct_id: usize) -> bool {
        let s = &self.structs[struct_id];
        !s.anon_bitfields.is_empty() || s.fields.iter().any(|f| f.bit_width > 0)
    }

    /// Apply the attributes trailing an aggregate body
    /// (`struct S { ... } __attribute__((packed, aligned(64)));`) to the
    /// already-laid-out struct. `packed` re-lays the fields; an
    /// `aligned(N)` raises the aggregate's alignment and its tail
    /// padding, and every other attribute leaves the layout alone.
    pub(super) fn apply_post_body_attributes(&mut self, struct_id: usize) -> Result<(), C5Error> {
        if self.skip_attribute_specifiers()? {
            self.repack_struct(struct_id, Packing::Attribute);
        }
        let transparent = core::mem::take(&mut self.pending.attrs.transparent_union);
        if core::mem::take(&mut self.pending.attrs.designated_init) {
            self.mark_designated_init(struct_id)?;
        }
        let req = self.take_member_align()?;
        if req > 0 {
            let align = self.structs[struct_id].align.max(req as usize);
            self.structs[struct_id].align = align;
            self.structs[struct_id].size = round_up(self.structs[struct_id].size, align);
            self.structs[struct_id].explicit_align =
                self.structs[struct_id].explicit_align.max(req as u32);
        }
        if transparent {
            self.mark_transparent_union(struct_id);
        }
        // MSVC gives a C aggregate with no storage size 4, or its
        // alignment where an explicit one of at least 4 applies; the
        // alignment stays.
        let s = &mut self.structs[struct_id];
        if self.target.ms_layout() && s.is_complete && s.size == 0 {
            s.size = if s.explicit_align >= 4 { s.align } else { 4 };
        }
        Ok(())
    }

    /// GNU `designated_init`, valid on a struct type only.
    pub(super) fn mark_designated_init(&mut self, struct_id: usize) -> Result<(), C5Error> {
        if self.structs[struct_id].is_union {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`designated_init` applies to a struct type only",
            ));
        }
        self.structs[struct_id].designated_init = true;
        Ok(())
    }

    /// Honor or discard a `transparent_union` request on the aggregate.
    /// The attribute holds only when the union is passed as its first
    /// member is: a non-floating, non-bitfield first member whose storage
    /// covers every member; otherwise the
    /// attribute is ignored with a warning. An incomplete union (a typedef
    /// alias of a forward declaration) cannot be checked and takes the
    /// flag as declared.
    pub(super) fn mark_transparent_union(&mut self, struct_id: usize) {
        let def = &self.structs[struct_id];
        if def.is_union && !def.is_complete {
            self.structs[struct_id].is_transparent_union = true;
            return;
        }
        let n = def.fields.len();
        let honored = def.is_union
            && n > 0
            && def.fields[0].bit_width == 0
            && !crate::badc_codegen::types::is_floating_scalar(def.fields[0].ty)
            && (0..n)
                .map(|i| self.packed_member_storage(struct_id, i))
                .max()
                == Some(self.packed_member_storage(struct_id, 0));
        if honored {
            self.structs[struct_id].is_transparent_union = true;
        } else {
            self.warn_at(
                Code::ATTRIBUTES,
                self.site(),
                alloc::string::String::from("`transparent_union` attribute ignored"),
            );
        }
    }

    /// Re-lay a struct's fields with `__attribute__((packed))`
    /// semantics: no inter-member padding and an alignment of 1. Used
    /// when the attribute marker follows the body, after the fields were
    /// placed at their natural alignment. A union only loses its tail
    /// padding (members already sit at offset 0). Bitfields pack at the
    /// bit level with no storage-unit padding (the GNU C packed
    /// layout; C99 6.7.2.1p11 leaves the unit implementation-defined);
    /// a non-bitfield member starts at the next byte boundary.
    /// A member carrying an explicit `aligned(N)` keeps that boundary:
    /// `packed` removes natural padding, not a requested alignment.
    pub(super) fn repack_struct(&mut self, struct_id: usize, packing: Packing) {
        if packing == Packing::Attribute {
            let s = &mut self.structs[struct_id];
            s.fields.iter_mut().for_each(|f| f.packed = true);
            s.anon_bitfields.iter_mut().for_each(|b| b.packed = true);
        }
        if self.target.ms_layout() {
            self.ms_relayout(struct_id, Some(packing));
            return;
        }
        if packing == Packing::Attribute {
            self.structs[struct_id].align = 1;
            self.structs[struct_id].explicit_align = 0;
        }
        if self.structs[struct_id].is_union {
            self.repack_union(struct_id, packing);
            return;
        }
        let n = self.structs[struct_id].fields.len();
        let mut bit_cursor = 0usize;
        let mut max_explicit_align = self.anon_zero_bitfield_align(struct_id);
        let mut bitfields: Vec<(usize, usize)> = Vec::new();
        let anon = self.structs[struct_id].anon_bitfields.clone();
        if packing == Packing::Attribute && self.target.align_anon_bitfield() {
            for a in &anon {
                max_explicit_align = max_explicit_align.max(a.explicit_align as usize);
            }
        }
        let mut anon_pos = 0usize;
        let members = self.structs[struct_id].anon_members.clone();
        let mut mem_pos = 0usize;
        let mut i = 0usize;
        loop {
            // Replay the unnamed bit-fields declared before this member
            // so the packed layout reserves the same bits the natural
            // one did (C99 6.7.2.1p11).
            while anon_pos < anon.len() && anon[anon_pos].before as usize <= i {
                bit_cursor = self.repack_anon_bitfield(struct_id, bit_cursor, anon_pos, packing);
                anon_pos += 1;
            }
            // A member promoted from an anonymous struct/union moves as a
            // block: packing removes the padding between this aggregate's
            // members, not the padding inside a member's type, so the
            // entries keep their relative offsets, the cursor advances by
            // the member type's size, and the entries' own alignment
            // requests do not reach this aggregate.
            if mem_pos < members.len() && members[mem_pos].first as usize <= i {
                let m = members[mem_pos];
                let mut base = bit_cursor.div_ceil(8);
                if let Packing::Pragma(pack) = packing {
                    base = round_up(base, self.structs[m.inner].align.min(pack).max(1));
                }
                bit_cursor = self.move_anon_member(struct_id, mem_pos, base) * 8;
                mem_pos += 1;
                i = i.max(m.first as usize + m.count as usize);
                continue;
            }
            if i >= n {
                break;
            }

            let (ty, array_size, bit_width, explicit_align, placed_align) = {
                let f = &self.structs[struct_id].fields[i];
                (
                    f.ty,
                    f.array_size,
                    f.bit_width,
                    f.explicit_align as usize,
                    f.align as usize,
                )
            };
            if bit_width > 0 {
                let request = self.packed_request(explicit_align, packing);
                if request > 0 {
                    bit_cursor = round_up(bit_cursor, request * 8);
                }
                if packing == Packing::Attribute {
                    max_explicit_align = max_explicit_align.max(explicit_align);
                }
                bitfields.push((i, bit_cursor));
                bit_cursor += bit_width as usize;
                i += 1;
                continue;
            }
            // Under the attribute an explicit `aligned(N)` survives packing:
            // it still places the member on its boundary and still raises
            // the aggregate. Under the pragma the member keeps the placed
            // alignment, already clamped to the pack value.
            let member_align = match packing {
                Packing::Attribute => explicit_align.max(1),
                Packing::Pragma(_) => placed_align.max(1),
            };
            let offset = round_up(bit_cursor.div_ceil(8), member_align);
            if explicit_align > 1 {
                max_explicit_align = max_explicit_align.max(explicit_align);
            }
            self.structs[struct_id].fields[i].offset = offset;
            self.structs[struct_id].fields[i].align = member_align as u32;
            let storage = if array_size > 0 {
                self.size_of_type(ty) * array_size as usize
            } else if array_size < 0 {
                0
            } else {
                self.size_of_type(ty)
            };
            bit_cursor = (offset + storage) * 8;
            i += 1;
        }
        // Unnamed bit-fields trailing the last named member.
        while anon_pos < anon.len() {
            bit_cursor = self.repack_anon_bitfield(struct_id, bit_cursor, anon_pos, packing);
            anon_pos += 1;
        }
        let size = bit_cursor.div_ceil(8);
        for (i, bit_start) in bitfields {
            let f = &mut self.structs[struct_id].fields[i];
            f.offset = bit_start / 8;
            f.bit_offset = (bit_start % 8) as u32;
        }
        self.finish_repack(struct_id, packing, size, max_explicit_align);
        self.fit_bitfield_windows(struct_id, true);
    }

    /// Each bitfield's addressable unit after a packed re-layout: the
    /// smallest 1/2/4/8/16-byte window covering its bits, slid back when it
    /// would extend past the aggregate's tail (a packed aggregate has no
    /// tail padding to absorb the read-modify-write span). Where no window
    /// fits inside the aggregate, or the bits of a 128-bit field starting
    /// past its first byte's bit 0 reach a 17th byte, the unit is the 3 to
    /// 17 bytes the field spans, which an access reaches in power-of-two
    /// pieces.
    fn fit_bitfield_windows(&mut self, struct_id: usize, refit_all: bool) {
        let size = self.structs[struct_id].size;
        for f in &mut self.structs[struct_id].fields {
            if f.bit_width == 0 || (!refit_all && f.bit_unit_size != 0) {
                continue;
            }
            let bit_start = f.offset * 8 + f.bit_offset as usize;
            let span = (bit_start % 8 + f.bit_width as usize).div_ceil(8);
            let mut unit = span.next_power_of_two();
            let mut off = bit_start / 8;
            if unit > size || unit > 16 {
                unit = span;
            } else if off + unit > size {
                off = size - unit;
            }
            f.offset = off;
            f.bit_offset = (bit_start - off * 8) as u32;
            f.bit_unit_size = unit as u8;
        }
    }

    /// The aggregate's alignment and tail padding after a packed
    /// re-layout. Under the attribute a surviving explicit member
    /// alignment is all that raises the aggregate, so an array of it
    /// keeps every member on its requested boundary; under the pragma
    /// the alignment the body closed with, clamped to the pack value,
    /// stands.
    fn finish_repack(
        &mut self,
        struct_id: usize,
        packing: Packing,
        size: usize,
        max_explicit_align: usize,
    ) {
        let align = match packing {
            Packing::Attribute => {
                let align = max_explicit_align.max(self.pragma_bitfield_align(struct_id));
                self.structs[struct_id].align = align;
                self.structs[struct_id].member_align = align;
                self.structs[struct_id].explicit_align = if max_explicit_align > 1 {
                    max_explicit_align as u32
                } else {
                    0
                };
                align
            }
            Packing::Pragma(_) => self.structs[struct_id].align.max(1),
        };
        self.structs[struct_id].size = round_up(size, align);
    }

    /// Re-size a union whose body was followed by
    /// `__attribute__((packed))`. Its members already sit at offset 0,
    /// so packing only drops the tail padding the natural alignment
    /// added: the size becomes the widest member's storage. A member
    /// carrying an explicit `aligned(N)` keeps raising the union.
    fn repack_union(&mut self, struct_id: usize, packing: Packing) {
        let n = self.structs[struct_id].fields.len();
        let members = self.structs[struct_id].anon_members.clone();
        let mut mem_pos = 0usize;
        let mut max_explicit_align = 1usize;
        let mut size = 0usize;
        let mut i = 0usize;
        loop {
            // A promoted anonymous member spans its own type's size, tail
            // padding included.
            if mem_pos < members.len() && members[mem_pos].first as usize <= i {
                let m = members[mem_pos];
                mem_pos += 1;
                size = size.max(m.offset + m.size);
                i = i.max(m.first as usize + m.count as usize);
                continue;
            }
            if i >= n {
                break;
            }
            let f = &self.structs[struct_id].fields[i];
            let (offset, bit_end, explicit_align) = (
                f.offset,
                f.bit_offset as usize + f.bit_width as usize,
                f.explicit_align as usize,
            );
            max_explicit_align = max_explicit_align.max(explicit_align);
            let storage = if bit_end > 0 {
                bit_end.div_ceil(8)
            } else {
                self.packed_member_storage(struct_id, i)
            };
            size = size.max(offset + storage);
            i += 1;
        }
        // An unnamed bit-field is a union member too: it occupies its
        // own storage from offset 0.
        for a in &self.structs[struct_id].anon_bitfields {
            size = size.max((a.width as usize).div_ceil(8));
            if packing == Packing::Attribute && self.target.align_anon_bitfield() {
                max_explicit_align = max_explicit_align.max(a.explicit_align as usize);
            }
        }
        self.finish_repack(struct_id, packing, size, max_explicit_align);
        self.fit_bitfield_windows(struct_id, true);
    }

    /// Lay out an aggregate holding bit-fields by the MS rules ([`MsCursor`]).
    /// The pragma's value caps a promoted member's alignment; the attribute
    /// drops every alignment but a requested one to 1.
    fn ms_relayout(&mut self, struct_id: usize, packing: Option<Packing>) {
        let attr = packing == Some(Packing::Attribute);
        let cap = match packing {
            Some(Packing::Attribute) => 1,
            Some(Packing::Pragma(pack)) => pack,
            None => usize::MAX,
        };
        let n = self.structs[struct_id].fields.len();
        let anon = self.structs[struct_id].anon_bitfields.clone();
        let members = self.structs[struct_id].anon_members.clone();
        let mut cur = MsCursor::new(self.structs[struct_id].is_union);
        let (mut anon_pos, mut mem_pos, mut i) = (0usize, 0usize, 0usize);
        let mut requested = 0usize;
        loop {
            while anon_pos < anon.len() && anon[anon_pos].before as usize <= i {
                let a = anon[anon_pos];
                anon_pos += 1;
                let align = if attr { 1 } else { a.align as usize }
                    .max(a.explicit_align as usize)
                    .max(a.type_align as usize);
                let round = ms_unit_round(
                    packing,
                    align,
                    a.explicit_align as usize,
                    (a.unit as usize).max(a.type_align as usize),
                );
                if a.width == 0 {
                    cur.close(a.unit as usize, align, round);
                } else {
                    let (offset, bit) =
                        cur.bitfield(a.unit as usize, align, round, a.width as usize);
                    self.structs[struct_id].anon_bitfields[anon_pos - 1].bit_start =
                        (offset * 8) as u32 + bit;
                }
            }
            if mem_pos < members.len() && members[mem_pos].first as usize <= i {
                let m = members[mem_pos];
                let inner = &self.structs[m.inner];
                let align = inner.align.min(cap).max(inner.explicit_align as usize);
                let base = cur.member(m.size, align.max(1));
                self.move_anon_member(struct_id, mem_pos, base);
                mem_pos += 1;
                i = i.max(m.first as usize + m.count as usize);
                continue;
            }
            if i >= n {
                break;
            }
            let f = &self.structs[struct_id].fields[i];
            let (ty, width) = (f.ty, f.bit_width as usize);
            let (request, type_align) = (f.explicit_align as usize, f.type_align as usize);
            let align = if attr {
                request.max(type_align)
            } else {
                f.align as usize
            }
            .max(1);
            if width > 0 {
                requested = requested.max(request);
                let unit = self.size_of_type(ty).max(1);
                let round = ms_unit_round(packing, align, request, unit.max(type_align));
                let (offset, bit) = cur.bitfield(unit, align, round, width);
                let f = &mut self.structs[struct_id].fields[i];
                f.offset = offset;
                f.bit_offset = bit;
                f.bit_unit_size = unit as u8;
            } else {
                let storage = self.packed_member_storage(struct_id, i);
                let offset = cur.member(storage, align);
                let f = &mut self.structs[struct_id].fields[i];
                f.offset = offset;
                f.align = align as u32;
            }
            i += 1;
        }
        let align = cur.align.min(crate::badc_codegen::target::MAX_STATIC_ALIGN);
        let sd = &mut self.structs[struct_id];
        sd.size = round_up(cur.size, cur.round.min(align));
        sd.align = align;
        sd.member_align = align;
        sd.explicit_align = if attr {
            if align > 1 { align as u32 } else { 0 }
        } else {
            (sd.explicit_align as usize).max(requested).min(align) as u32
        };
    }

    /// Alignment an aggregate's width-zero unnamed bit-fields impose, or
    /// 1 when there are none. On the targets that align to unnamed
    /// bit-fields, this boundary survives `packed` / `#pragma pack`,
    /// unlike the one a non-zero width contributes.
    fn anon_zero_bitfield_align(&self, struct_id: usize) -> usize {
        if !self.target.align_anon_bitfield() {
            return 1;
        }
        self.structs[struct_id]
            .anon_bitfields
            .iter()
            .filter(|a| a.width == 0)
            .map(|a| {
                a.declared_align()
                    .max(a.explicit_align as usize)
                    .min(crate::badc_codegen::target::MAX_STATIC_ALIGN)
            })
            .max()
            .unwrap_or(1)
    }

    /// What the bit-fields declared in the aggregate's own body raise it to
    /// under `#pragma pack(N)` outside the MS layout: gcc and clang take the
    /// smaller of N and the declared type's alignment for each named one,
    /// and for each unnamed one of non-zero width where the target aligns to
    /// those, with or without `packed`. 1 when no pragma is in effect.
    fn pragma_bitfield_align(&self, struct_id: usize) -> usize {
        let Some(pack) = self.lex.pragma_pack().filter(|_| !self.target.ms_layout()) else {
            return 1;
        };
        let s = &self.structs[struct_id];
        let promoted = |i: usize| {
            s.anon_members
                .iter()
                .any(|m| (m.first as usize..(m.first + m.count) as usize).contains(&i))
        };
        let named = s
            .fields
            .iter()
            .enumerate()
            .filter(|&(i, f)| f.bit_width > 0 && !promoted(i));
        let named = named.map(|(_, f)| match f.type_align {
            0 => self.align_of_type(f.ty),
            a => a as usize,
        });
        let unnamed = s
            .anon_bitfields
            .iter()
            .filter(|a| a.width > 0 && self.target.align_anon_bitfield())
            .map(|a| a.declared_align());
        named.chain(unnamed).map(|a| a.min(pack)).max().unwrap_or(1)
    }

    /// Advance a packed layout's bit cursor over one unnamed bit-field: a
    /// non-zero width reserves exactly that many bits (packing leaves no
    /// storage-unit padding) from the boundary `packed_request` leaves it,
    /// a zero width rounds up to the next boundary of the declared type or
    /// of its request, whichever is wider.
    fn repack_anon_bitfield(
        &mut self,
        struct_id: usize,
        bit_cursor: usize,
        idx: usize,
        packing: Packing,
    ) -> usize {
        let a = self.structs[struct_id].anon_bitfields[idx];
        if a.width == 0 {
            let align = a.declared_align().max(a.explicit_align as usize).max(1);
            return round_up(bit_cursor, align * 8);
        }
        let start = match self.packed_request(a.explicit_align as usize, packing) {
            0 => bit_cursor,
            align => round_up(bit_cursor, align * 8),
        };
        self.structs[struct_id].anon_bitfields[idx].bit_start = start as u32;
        start + a.width as usize
    }

    /// The boundary a packed re-lay keeps for a non-zero-width bit-field
    /// that asks for `align`, 0 for none: all of it under the attribute,
    /// what the target's toolchain keeps under the pragma.
    fn packed_request(&self, align: usize, packing: Packing) -> usize {
        match packing {
            Packing::Attribute => align,
            Packing::Pragma(pack) if self.target.gcc_bitfields() || align <= pack => {
                align.min(pack)
            }
            Packing::Pragma(_) => 0,
        }
    }

    /// Rebase promoted anonymous member `idx` and its entries onto `base`,
    /// preserving the entries' offsets relative to the member's start, and
    /// return the byte just past it.
    fn move_anon_member(&mut self, struct_id: usize, idx: usize, base: usize) -> usize {
        let m = self.structs[struct_id].anon_members[idx];
        let entries = m.first as usize..(m.first + m.count) as usize;
        for field in &mut self.structs[struct_id].fields[entries] {
            field.offset = field.offset - m.offset + base;
        }
        self.structs[struct_id].anon_members[idx].offset = base;
        base + m.size
    }

    /// Byte storage a non-bitfield member occupies in a packed layout:
    /// element size times count for an array, zero for a flexible-array
    /// member, the type size otherwise.
    fn packed_member_storage(&self, struct_id: usize, i: usize) -> usize {
        let f = &self.structs[struct_id].fields[i];
        let (ty, array_size) = (f.ty, f.array_size);
        if array_size > 0 {
            self.size_of_type(ty) * array_size as usize
        } else if array_size < 0 {
            0
        } else {
            self.size_of_type(ty)
        }
    }
}

/// The running MS layout of one aggregate. A bit-field opens a storage unit
/// of its declared type, shared by the bit-fields directly following it while
/// they fit and their type has the same size; a width-zero one counts only
/// while a unit is open, and a union's bit-fields do not raise its alignment.
/// `unit` is the open unit's size, 0 when none, and `left` its free bits;
/// the size rounds up to `round` ([`ms_unit_round`]).
struct MsCursor {
    is_union: bool,
    size: usize,
    align: usize,
    round: usize,
    unit: usize,
    left: usize,
}

/// The boundary a bit-field's unit placed at `align` pads the aggregate to:
/// under `#pragma pack(N)` cl.exe pads to N for the type (`type_align`, a
/// typedef's included) and fully for a member's `aligned`; clang, to `align`.
fn ms_unit_round(
    packing: Option<Packing>,
    align: usize,
    request: usize,
    type_align: usize,
) -> usize {
    match packing {
        Some(Packing::Pragma(pack)) => request.max(type_align.min(pack)),
        _ => align,
    }
}

impl MsCursor {
    fn new(is_union: bool) -> Self {
        Self {
            is_union,
            size: 0,
            align: 1,
            round: 1,
            unit: 0,
            left: 0,
        }
    }

    /// Returns the unit's offset and the field's bit offset in it.
    fn bitfield(&mut self, unit: usize, align: usize, round: usize, width: usize) -> (usize, u32) {
        if self.is_union {
            self.size = self.size.max(unit);
            self.unit = unit;
            return (0, 0);
        }
        if self.unit == unit && width <= self.left {
            let bit = unit * 8 - self.left;
            self.left -= width;
            return (self.size - unit, bit as u32);
        }
        let offset = round_up(self.size, align);
        self.size = offset + unit;
        self.align = self.align.max(align);
        self.round = self.round.max(round);
        self.unit = unit;
        self.left = unit * 8 - width;
        (offset, 0)
    }

    fn close(&mut self, unit: usize, align: usize, round: usize) {
        if self.unit != 0 {
            if self.is_union {
                self.size = self.size.max(unit);
            } else {
                self.size = round_up(self.size, align);
                self.align = self.align.max(align);
                self.round = self.round.max(round);
            }
        }
        self.unit = 0;
    }

    fn member(&mut self, storage: usize, align: usize) -> usize {
        self.unit = 0;
        self.align = self.align.max(align);
        self.round = self.round.max(align);
        if self.is_union {
            self.size = self.size.max(storage);
            return 0;
        }
        let offset = round_up(self.size, align);
        self.size = offset + storage;
        offset
    }
}

/// Open the bit-field run if none is open and move its cursor to the next
/// `align`-byte boundary, which an alignment request of 0 leaves alone.
fn align_bit_cursor(layout: &mut AggregateLayout, align: usize) {
    if !layout.bf_active {
        layout.bf_bit_cursor = layout.offset * 8;
        layout.bf_active = true;
    }
    if align > 0 {
        layout.bf_bit_cursor = round_up(layout.bf_bit_cursor, align * 8);
    }
}

/// Place a bitfield of `width` bits whose declared type has `size` bytes
/// and `align` alignment at the layout's running bit cursor. It moves to
/// the next `align` boundary when its bits would reach past `size` bytes
/// from the boundary before (the SysV AMD64 / AAPCS64 rule, where the two
/// agree unless a typedef aligns the type), and under `gcc` also when
/// `align` exceeds `size`. Returns the offset of that boundary and the
/// field's bit offset from it.
fn place_bitfield(
    layout: &mut AggregateLayout,
    size: usize,
    align: usize,
    width: u32,
    gcc: bool,
) -> (usize, u32) {
    if !layout.bf_active {
        layout.bf_bit_cursor = layout.offset * 8;
        layout.bf_active = true;
    }
    let align_bits = align * 8;
    let cursor = layout.bf_bit_cursor;
    if (gcc && align > size) || cursor % align_bits + width as usize > size * 8 {
        layout.bf_bit_cursor = round_up(cursor, align_bits);
    }
    let field_offset = layout.bf_bit_cursor / align_bits * align;
    let bit_offset = (layout.bf_bit_cursor - field_offset * 8) as u32;
    layout.bf_bit_cursor += width as usize;
    layout.offset = layout.offset.max(layout.bf_bit_cursor.div_ceil(8));
    (field_offset, bit_offset)
}
