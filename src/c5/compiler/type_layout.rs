//! Type / layout helpers: sizes, alignments, struct lookup, and the
//! "is this token a type?" predicate.
//!
//! All read-mostly inspectors over the compiler's `structs` table
//! plus the lexer's current-token state. Centralized here so the
//! per-`ty` size/align/slot rules and the target-dependent `long`
//! width override live in one place; callers across the parser
//! family reach for these via `self.size_of_type(...)` etc.

use crate::badc_codegen::diag::Code;
use crate::c5::token::is_type_start_token;
use alloc::string::ToString;
use alloc::vec::Vec;

use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::{Target, VaListX64};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{StructDef, StructField};
use crate::badc_codegen::types::{
    add_ptr_level, is_floating_scalar, is_long_double_scalar, is_pointer_ty, is_struct_ty,
    is_struct_value_ty, pointee_size_no_struct, strip_unsigned, struct_id_of, struct_ptr_depth,
    struct_ty_for, unsigned_ty, usual_arith_common_ty, with_signedness_of,
};

/// gcc's name of the type of an x86-64 `va_list`.
pub(super) fn va_list_name(form: VaListX64) -> &'static str {
    match form {
        VaListX64::SysV => "__builtin_sysv_va_list",
        VaListX64::Ms => "__builtin_ms_va_list",
    }
}

impl Compiler {
    /// Element size in bytes for a pointer type. Pointer-to-struct
    /// looks up the struct's real size; everything else falls back
    /// to the static [`pointee_size_no_struct`] (1 for `char*`, 8
    /// for any other pointer level), with one target-dependent
    /// override: `long *` is 4 bytes on LLP64 (Windows) and 8
    /// bytes on LP64 (Linux / macOS).
    pub(super) fn pointee_size(&self, ptr_ty: i64) -> i64 {
        if is_pointer_ty(ptr_ty)
            && self
                .quals
                .is_atomic_object_ty(self.quals.pointee_ty(ptr_ty))
        {
            return self.size_of_type(self.quals.pointee_ty(ptr_ty)) as i64;
        }
        if is_struct_ty(ptr_ty) && struct_ptr_depth(ptr_ty) == 1 {
            // Single-level pointer-to-struct: the pointee is the
            // struct value, whose size lives in the struct table.
            return self.structs[struct_id_of(ptr_ty)].size as i64;
        }
        let stripped = strip_unsigned(ptr_ty);
        if stripped == add_ptr_level(Ty::Long as i64) && self.target.long_width_bytes() == 4 {
            return 4;
        }
        // `long double *` strides by the storage size (16 on the wide
        // targets); deeper pointer levels stride by the pointer size.
        if crate::badc_codegen::types::is_long_double_ty(ptr_ty)
            && stripped == add_ptr_level(Ty::Double as i64)
        {
            return self.target.long_double().size() as i64;
        }
        pointee_size_no_struct(ptr_ty, self.target)
    }

    /// True if pointer arithmetic on `ptr_ty` scales the offset by
    /// the pointee's byte size: any size but one, zero included -- an
    /// element of a zero-length array or an empty structure occupies no
    /// bytes, so the pointer does not move.
    pub(super) fn is_ptr_scaling_nontrivial(&self, ptr_ty: i64) -> bool {
        is_pointer_ty(ptr_ty) && self.pointee_size(ptr_ty) != 1
    }

    /// True when the value the parser just produced is a function
    /// designator or a pointer to a function: its expression's function
    /// type, or the lineage an identifier load seeds. The additive
    /// operators step it by one byte, as GNU C does by giving a function
    /// type size 1; C99 6.5.6p2 admits pointers to object types only.
    pub(super) fn value_is_function_pointer(&self) -> bool {
        (self.pending.fn_ptr_chain_depth == 0 && !self.pending.fn_ptr_depth_is_array_elem)
            || self
                .ast_acc
                .and_then(|id| self.expr_fn(id))
                .is_some_and(|(_, d)| d <= 1)
    }

    /// Step size used by `++` / `--` on a value of `ty`: the
    /// pointee size for a pointer (so `p++` advances by exactly
    /// `sizeof(*p)`), or `1` for any non-pointer scalar.
    pub(super) fn pointee_step(&self, ty: i64) -> i64 {
        if is_pointer_ty(ty) {
            self.pointee_size(ty)
        } else {
            1
        }
    }

    /// Look up a tag in scope, searching from the innermost block
    /// outward (C99 6.2.1: tags have block scope). Struct, union and
    /// enum tags share one name space (6.2.3), so an inner tag of any
    /// kind shadows an outer one declared at a wider scope.
    pub(super) fn find_tag(&self, name: &str) -> Option<usize> {
        self.tag_scopes.find(name)
    }

    /// The visible struct or union tag `name`; an enum tag hides it.
    pub(super) fn find_struct_id(&self, name: &str) -> Option<usize> {
        self.find_tag(name).filter(|&id| !self.structs[id].is_enum)
    }

    /// Look up a tag only in the current (innermost) scope. A definition
    /// uses this to decide whether the tag is a redefinition (same scope)
    /// or a fresh declaration shadowing an outer one.
    pub(super) fn find_tag_in_current_scope(&self, name: &str) -> Option<usize> {
        self.tag_scopes.find_in_current(name)
    }

    /// C99 6.7.2.3p2: every declaration of a tag uses the keyword that
    /// declared it.
    pub(super) fn check_tag_kind(&self, id: usize, keyword: &str) -> Result<(), C5Error> {
        let s = &self.structs[id];
        if s.keyword() == keyword {
            return Ok(());
        }
        Err(self.compile_err(
            Code::INVALID_DECLARATION,
            alloc::format!(
                "`{keyword} {}` does not match the earlier `{} {}`",
                s.name,
                s.keyword(),
                s.name
            ),
        ))
    }

    /// A fresh incomplete tag declared in the current scope.
    /// The entry of the tag definition at the current `{` when a rewound
    /// parse read it first, and whether the current scope still binds it.
    pub(super) fn reread_tag_body(&self) -> Option<(usize, bool)> {
        let &(id, _) = self.tag_bodies.get(&self.lex.tok_start())?;
        let name = &self.structs[id].name;
        let bound = name.is_empty() || self.find_tag_in_current_scope(name) == Some(id);
        Some((id, bound))
    }

    /// Move the lexer past the `}` of the definition at the current `{`,
    /// which a rewound parse read into the entry the current scope binds.
    pub(super) fn skip_reread_tag_body(&mut self) {
        let past = self.tag_bodies[&self.lex.tok_start()].1.clone();
        self.restore_lex(past);
    }

    /// Record the definition whose `{` was at `at` and whose `}` the lexer
    /// has just passed.
    pub(super) fn record_tag_body(&mut self, at: usize, id: usize) {
        self.tag_bodies.insert(at, (id, self.lex.snapshot()));
    }

    pub(super) fn declare_tag(&mut self, name: &str, is_union: bool, is_enum: bool) -> usize {
        self.structs
            .push(StructDef::incomplete_tag(name, is_union, is_enum));
        let id = self.structs.len() - 1;
        self.tag_scopes.bind(name, id);
        id
    }

    /// The visible struct or union tag `name`, or a fresh forward
    /// declaration of it. Used by every type-position that mentions
    /// `struct Foo` before the struct's body has been seen -- common
    /// idioms like `typedef struct Foo Foo;` and `struct Foo *p;` rely
    /// on this. `standalone` is the `struct Foo;` declaration, which
    /// declares the tag in the current scope whatever an outer scope
    /// holds (C99 6.7.2.3p7).
    pub(super) fn find_or_forward_declare_struct(
        &mut self,
        name: &str,
        is_union: bool,
        standalone: bool,
    ) -> Result<usize, C5Error> {
        let found = if standalone {
            self.find_tag_in_current_scope(name)
        } else {
            self.find_tag(name)
        };
        if let Some(id) = found {
            self.check_tag_kind(id, if is_union { "union" } else { "struct" })?;
            return Ok(id);
        }
        Ok(self.declare_tag(name, is_union, false))
    }

    /// Rewrite `ty` into the type named by a `__attribute__((mode(M)))`
    /// spec of `(bytes, is_float)`, keeping the operand's signedness.
    /// Only scalar operands have a machine mode; anything else is an error.
    pub(super) fn apply_mode_to_type(&mut self, ty: i64, m: (u8, bool)) -> Result<i64, C5Error> {
        let (bytes, is_float) = m;
        let floating = is_floating_scalar(ty);
        if is_pointer_ty(ty) || (is_struct_ty(ty) && !self.is_int128_ty(ty)) || is_float != floating
        {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`mode` applied to an inappropriate type",
            ));
        }
        if is_float {
            return Ok(match bytes {
                4 => Ty::Float as i64,
                _ => Ty::Double as i64,
            });
        }
        let base = match bytes {
            1 => Ty::Char as i64,
            2 => Ty::Short as i64,
            4 => Ty::Int as i64,
            8 => Ty::LongLong as i64,
            _ => self.builtin_int128_tag(),
        };
        Ok(with_signedness_of(base, ty))
    }

    /// The ACLE SVE type the current identifier names on AArch64.
    pub(super) fn lex_sve_type(&self) -> Option<crate::badc_codegen::types::SveType> {
        (self.lex.tk == Token::Id && self.target.is_aarch64())
            .then(|| {
                crate::badc_codegen::types::SveType::of_name(
                    &self.symbols[self.lex.curr_id_idx].name,
                )
            })
            .flatten()
    }

    /// The tag of SVE type `sve`, registered on first use as an incomplete
    /// entry under its builtin name.
    pub(super) fn sve_type_tag(&mut self, sve: crate::badc_codegen::types::SveType) -> i64 {
        let name = sve.builtin_name();
        if let Some(id) = self
            .structs
            .iter()
            .position(|s| s.sve.is_some() && s.name == name)
        {
            return struct_ty_for(id);
        }
        self.structs.push(StructDef {
            sve: Some(sve),
            ..StructDef::incomplete_tag(&name, false, false)
        });
        struct_ty_for(self.structs.len() - 1)
    }

    /// The SVE type `ty` is, as a value.
    pub(super) fn sve_type_of(&self, ty: i64) -> Option<crate::badc_codegen::types::SveType> {
        self.incomplete_aggregate_tag(ty)
            .and_then(|id| self.structs[id].sve)
    }

    /// The names whose symbols carry `STO_AARCH64_VARIANT_PCS` (AAELF64):
    /// those `.variant_pcs` marks in file-scope asm, and each function the
    /// unit defines or references that follows the SVE PCS: its type takes
    /// or returns an SVE value, or names `aarch64_sve_pcs`.
    pub(super) fn variant_pcs_names(&mut self) -> Vec<alloc::string::String> {
        let mut names = core::mem::take(&mut self.assembly.asm_variant_pcs);
        if !matches!(self.target, Target::ElfAarch64(_)) {
            return names;
        }
        let sve = |t: i64| self.sve_type_of(t).is_some();
        for s in &self.symbols {
            let function = s.class == Token::Fun as i64 || s.class == Token::Sys as i64;
            let used = s.defined_here || s.binding.was_referenced;
            let pcs = s.fn_type.conv == crate::badc_codegen::target::CallConv::Sve
                || sve(s.type_)
                || s.params().iter().any(|&t| sve(t));
            if function && used && pcs {
                let name = alloc::string::String::from(s.link_name());
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }

    /// The spelling of `ty` where it is sizeless, which the diagnostics
    /// of an incomplete type name instead.
    pub(super) fn sizeless_spelling(&self, ty: i64) -> Option<alloc::string::String> {
        let tag = is_struct_ty(ty).then(|| &self.structs[struct_id_of(ty)])?;
        tag.sve.map(|_| tag.name.clone())
    }

    /// The rejection of `what` named `name` of the SVE type `ty`. With
    /// static storage duration the ACLE gives it no such type.
    pub(super) fn sizeless_object_err(
        &self,
        what: &str,
        name: &str,
        ty: i64,
        statik: bool,
    ) -> C5Error {
        let t = self.quals.format_type(ty, &self.structs);
        let msg = if statik {
            alloc::format!("{what} `{name}` has sizeless type `{t}` and static storage duration")
        } else {
            // TODO: a variadic definition's named SVE parameters, which its
            // register save area does not hold.
            alloc::format!(
                "{what} `{name}` of a variadic definition has SVE type `{t}`, which badc \
                 does not compile yet"
            )
        };
        self.compile_err(Code::INVALID_DECLARATION, msg)
    }

    /// True when the current identifier is a spelling of the GNU C 128-bit
    /// integer type: `__int128`, `__int128_t`, or `__uint128_t`.
    pub(super) fn is_lex_int128_spelling(&self) -> bool {
        self.lex.tk == Token::Id
            && matches!(
                self.symbols[self.lex.curr_id_idx].name.as_str(),
                "__int128" | "__int128_t" | "__uint128_t"
            )
    }

    /// Type tag for the 128-bit integer (`__int128` / `__uint128_t`).
    /// badc models it as a 16-byte aggregate `{ long long; long long; }`:
    /// declarations, struct / array layout, `sizeof`, and by-value copies
    /// go through the struct machinery. The operators are expanded by the
    /// walker over the two 64-bit halves, so the type stays an integer
    /// type to the front end (see `arith_common_ty`). Two `long long`
    /// fields make it exactly 16 bytes on every target (LLP64 `long`
    /// would be 8). Registered once, on first use.
    pub(super) fn builtin_int128_tag(&mut self) -> i64 {
        if let Some(id) = self.structs.iter().position(|s| s.is_int128()) {
            return struct_ty_for(id);
        }
        let half = |name: &str, offset: usize| StructField {
            name: name.to_string(),
            offset,
            ty: Ty::LongLong as i64,
            array_size: 0,
            inner_array_size: 0,
            array_dims: alloc::vec::Vec::new(),
            zero_len: false,
            bit_offset: 0,
            bit_width: 0,
            bit_unit_size: 0,
            fn_ptr_indirection: 0,
            fn_ptr_ret_indirection: 0,
            fn_type: crate::badc_codegen::symbol::FnType::default(),
            enum_tag: None,
            anon_union_group: 0,
            anon_struct_group: 0,
            alignas: 0,
            explicit_align: 0,
            type_align: 0,
            align: 0,
            packed: false,
            decl_spelling: Default::default(),
        };
        self.structs.push(StructDef {
            name: "__int128".to_string(),
            size: 16,
            // `__int128` takes 16-byte alignment on every target that
            // provides it, which the member offsets of a containing struct
            // and the x86-64 / AArch64 argument classification both
            // depend on.
            align: 16,
            explicit_align: 0,
            natural_align: 16,
            member_align: 16,
            fields: alloc::vec![half("__lo", 0), half("__hi", 8)],
            anon_bitfields: Vec::new(),
            anon_members: Vec::new(),
            is_complete: true,
            is_union: false,
            is_vector: false,
            is_array: false,
            is_anonymous: false,
            is_transparent_union: false,
            designated_init: false,
            cast_named: false,
            vla_size_slot: None,
            is_enum: false,
            enum_underlying: None,
            sve: None,
            string_view: false,
            spelled_name: false,
            tagged: false,
            debug_set: None,
        });
        struct_ty_for(self.structs.len() - 1)
    }

    /// The platform whose `va_list` the current identifier names. On x86-64
    /// gcc's names of the lists of both conventions are types as well, except
    /// where the program has a typedef of that name.
    pub(super) fn lex_va_list(&self) -> Option<Target> {
        if self.lex.tk != Token::Id {
            return None;
        }
        let symbol = &self.symbols[self.lex.curr_id_idx];
        if symbol.name == "__builtin_va_list" {
            return Some(self.target);
        }
        if !self.target.is_x86_64() || symbol.class == Token::Typedef as i64 {
            return None;
        }
        [VaListX64::SysV, VaListX64::Ms]
            .into_iter()
            .find(|&form| symbol.name == va_list_name(form))
            .map(|form| self.target.abi_row(form.conv()))
    }

    /// The form of the `va_list` operand of type `ty`, `None` where the
    /// target has a single form.
    pub(super) fn va_list_form(&self, ty: i64) -> Option<VaListX64> {
        self.target.is_x86_64().then_some(if is_struct_ty(ty) {
            VaListX64::SysV
        } else {
            VaListX64::Ms
        })
    }

    /// System V AMD64 3.5.7 defines `va_list` as an array of one record.
    /// AAPCS64 Appendix B defines it as the record itself.
    fn va_list_is_array(row: Target) -> bool {
        matches!(row, Target::ElfX64(_))
    }

    pub(super) fn builtin_va_list_tag(&mut self, row: Target) -> i64 {
        if Self::va_list_is_array(row) {
            self.pending.set_base_array(1, Vec::new(), false);
        }
        self.va_list_base_tag(row)
    }

    /// A library builtin takes the adjusted parameter type (C17 6.7.6.3p7)
    /// without setting the array bound on a declaration in progress.
    pub(super) fn va_list_param_ty(&mut self) -> i64 {
        let tag = self.va_list_base_tag(self.target);
        if Self::va_list_is_array(self.target) {
            self.ptr_level(tag)
        } else {
            tag
        }
    }

    /// The record or pointer cursor underlying the `va_list` of `row`.
    fn va_list_base_tag(&mut self, row: Target) -> i64 {
        let ptr = self.ptr_level(crate::badc_codegen::types::void_ty());
        let uint = unsigned_ty(Ty::Int as i64);
        let (tag, fields, size): (&str, &[(&str, usize, i64)], usize) = match row {
            Target::ElfX64(_) => (
                "__va_list_tag",
                &[
                    ("gp_offset", 0, uint),
                    ("fp_offset", 4, uint),
                    ("overflow_arg_area", 8, ptr),
                    ("reg_save_area", 16, ptr),
                ],
                24,
            ),
            Target::ElfAarch64(_) => (
                "__va_list",
                &[
                    ("__stack", 0, ptr),
                    ("__gr_top", 8, ptr),
                    ("__vr_top", 16, ptr),
                    ("__gr_offs", 24, Ty::Int as i64),
                    ("__vr_offs", 28, Ty::Int as i64),
                ],
                32,
            ),
            _ => {
                return self.ptr_level(crate::badc_codegen::types::plain_char_ty(
                    self.lex.char_signed,
                ));
            }
        };
        if let Some(id) = self.va_list_record {
            return struct_ty_for(id);
        }
        // Aro declares the record's members unnamed.
        let named = self.zig.is_none();
        let field = |(name, offset, ty): &(&str, usize, i64)| StructField {
            name: if named {
                name.to_string()
            } else {
                Default::default()
            },
            offset: *offset,
            ty: *ty,
            array_size: 0,
            inner_array_size: 0,
            array_dims: Vec::new(),
            zero_len: false,
            bit_offset: 0,
            bit_width: 0,
            bit_unit_size: 0,
            fn_ptr_indirection: 0,
            fn_ptr_ret_indirection: 0,
            fn_type: crate::badc_codegen::symbol::FnType::default(),
            enum_tag: None,
            anon_union_group: 0,
            anon_struct_group: 0,
            alignas: 0,
            explicit_align: 0,
            type_align: 0,
            align: 0,
            packed: false,
            decl_spelling: Default::default(),
        };
        self.va_list_record = Some(self.structs.len());
        self.structs.push(StructDef {
            name: tag.to_string(),
            size,
            align: 8,
            explicit_align: 0,
            natural_align: 8,
            member_align: 8,
            fields: fields.iter().map(field).collect(),
            anon_bitfields: Vec::new(),
            anon_members: Vec::new(),
            is_complete: true,
            is_union: false,
            is_vector: false,
            is_array: false,
            is_anonymous: false,
            is_transparent_union: false,
            designated_init: false,
            cast_named: false,
            vla_size_slot: None,
            is_enum: false,
            enum_underlying: None,
            sve: None,
            string_view: false,
            spelled_name: false,
            tagged: false,
            debug_set: None,
        });
        struct_ty_for(self.structs.len() - 1)
    }

    /// Tag for the int128 spelling at the current (unconsumed) token:
    /// the `__int128` struct tag, with `UNSIGNED_BIT` for the
    /// `__uint128_t` spelling or a preceding `unsigned` modifier.
    pub(super) fn lex_int128_tag(&mut self, saw_unsigned: bool) -> i64 {
        let unsigned =
            saw_unsigned || self.symbols[self.lex.curr_id_idx].name.as_str() == "__uint128_t";
        let tag = self.builtin_int128_tag();
        if unsigned { unsigned_ty(tag) } else { tag }
    }

    /// True when `t` is the 128-bit `__int128` as a value (not a
    /// pointer to one). Mirrors the walker's `is_int128_value_ty`; used to
    /// widen a scalar assigned to an `__int128` lvalue.
    pub(super) fn is_int128_ty(&self, t: i64) -> bool {
        if !is_struct_ty(t) || struct_ptr_depth(t) != 0 {
            return false;
        }
        let id = struct_id_of(t);
        self.structs.get(id).is_some_and(|s| s.is_int128())
    }

    /// True when a member of type `t` is an aggregate the initializer
    /// traversal descends into. The 128-bit integer reuses the aggregate
    /// layout machinery but initializes as a single scalar leaf, so a
    /// brace list must not spend a sibling's value on its halves.
    pub(super) fn is_traversable_aggregate_ty(&self, t: i64) -> bool {
        is_struct_value_ty(t) && !self.is_int128_ty(t)
    }

    /// C99 6.3.1.8 usual arithmetic conversions, with the 128-bit
    /// integer ranked above every standard integer type. Two 128-bit
    /// operands take the unsigned flavor when either is unsigned; a
    /// 128-bit operand against a narrower type keeps its own
    /// signedness, since it represents every value of that type.
    pub(super) fn arith_common_ty(&self, a: i64, b: i64) -> i64 {
        match (self.is_int128_ty(a), self.is_int128_ty(b)) {
            (true, true) => with_signedness_of(a, b),
            (true, false) => a,
            (false, true) => b,
            (false, false) => usual_arith_common_ty(a, b, self.target),
        }
    }

    /// The type a pending `vector_size(N)` attribute makes of `ty`, or `ty`
    /// when none is pending. As in GNU C, a vector of `N` bytes replaces the
    /// innermost element type through the pointer, array and function
    /// derivations; the element is an integer type other than `_Bool`, or a
    /// floating type.
    pub(super) fn apply_pending_vector_size(&mut self, ty: i64) -> Result<i64, C5Error> {
        let n = core::mem::take(&mut self.pending.attrs.vector_size);
        if n <= 0 {
            return Ok(ty);
        }
        self.vectorize_innermost(ty, n)
    }

    /// `ty` with its innermost element type made a vector of `n` bytes, each
    /// derivation keeping its qualifiers.
    fn vectorize_innermost(&mut self, ty: i64, n: i64) -> Result<i64, C5Error> {
        use crate::badc_codegen::types::{
            add_ptr_levels, derivation_quals, ptr_depth_of, strip_ptr_levels, with_quals,
            without_derivation_quals,
        };
        let depth = ptr_depth_of(ty);
        let base = strip_ptr_levels(ty);
        let array = is_struct_ty(base)
            .then(|| struct_id_of(base))
            .filter(|&id| self.structs[id].is_array);
        if let Some(id) = array {
            if self.structs[id].vla_size_slot.is_some() {
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    "`vector_size` on a variable-length array",
                ));
            }
            let field = &self.structs[id].fields[0];
            let dims = if field.array_dims.len() >= 2 {
                field.array_dims.clone()
            } else {
                alloc::vec![field.array_size]
            };
            let elem = self.vectorize_innermost(field.ty, n)?;
            let agg = self.array_agg_type(elem, &dims);
            return Ok(add_ptr_levels(agg, depth) | self.quals.ptr_quals_over_array(ty, 0));
        }
        let elem = without_derivation_quals(base);
        use super::diag::Operand;
        let arithmetic = matches!(self.operand(elem), Operand::Integer | Operand::Floating);
        if !arithmetic || crate::badc_codegen::types::is_bool_ty(elem) {
            let t = self.quals.format_type(elem, &self.structs);
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                alloc::format!("invalid vector element type `{t}`"),
            ));
        }
        let vector = add_ptr_levels(self.make_vector_type(elem, n), depth);
        Ok(with_quals(vector, derivation_quals(ty)))
    }

    /// `ty` with the pending `vector_size` and then `mode` attribute applied.
    pub(super) fn apply_pending_type_attributes(&mut self, ty: i64) -> Result<i64, C5Error> {
        let ty = self.apply_pending_vector_size(ty)?;
        match self.pending.attrs.mode.take() {
            Some(m) => self.apply_mode_to_type(ty, m),
            None => Ok(ty),
        }
    }

    /// The return type `ret` of a function declarator under the type
    /// attributes its trailing list carries:
    /// `vector_size` reaches the innermost element of the return type, and
    /// `mode` finds no type it can apply to in a function type.
    pub(super) fn apply_function_declarator_attributes(
        &mut self,
        ret: i64,
    ) -> Result<i64, C5Error> {
        if self.pending.attrs.mode.take().is_some() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`mode` applied to an inappropriate type",
            ));
        }
        self.apply_pending_vector_size(ret)
    }

    /// Synthesize the aggregate that models a GNU C `vector_size(n_bytes)` vector
    /// of `elem_ty`: a single array field of `n_bytes / sizeof(elem)` lanes,
    /// flagged `is_vector`. sizeof / initialization / by-value pass reuse the
    /// struct machinery; the cast and binary-operator paths read the flag.
    /// The object is the width rounded up to a power of two and aligned to
    /// that width up to the target's ceiling.
    pub(super) fn make_vector_type(&mut self, elem_ty: i64, n_bytes: i64) -> i64 {
        let elem_size = (self.size_of_type(elem_ty) as i64).max(1);
        let lanes = (n_bytes / elem_size).max(1);
        let name = alloc::format!("__vector_{}_{}", n_bytes, elem_ty);
        if let Some(id) = self.structs.iter().position(|s| s.name == name) {
            return struct_ty_for(id);
        }
        let size = (n_bytes as usize).next_power_of_two();
        let align = size.min(
            self.target
                .vector_align_cap()
                .unwrap_or(crate::badc_codegen::target::MAX_STATIC_ALIGN),
        );
        let field = StructField {
            name: alloc::string::String::new(),
            offset: 0,
            ty: elem_ty,
            array_size: lanes,
            inner_array_size: 0,
            array_dims: alloc::vec::Vec::new(),
            zero_len: false,
            bit_offset: 0,
            bit_width: 0,
            bit_unit_size: 0,
            fn_ptr_indirection: 0,
            fn_ptr_ret_indirection: 0,
            fn_type: crate::badc_codegen::symbol::FnType::default(),
            enum_tag: None,
            anon_union_group: 0,
            anon_struct_group: 0,
            alignas: 0,
            explicit_align: 0,
            type_align: 0,
            align: 0,
            packed: false,
            decl_spelling: Default::default(),
        };
        self.structs.push(StructDef {
            name,
            size,
            align,
            explicit_align: 0,
            natural_align: align,
            member_align: align,
            fields: alloc::vec![field],
            anon_bitfields: Vec::new(),
            anon_members: Vec::new(),
            is_complete: true,
            is_union: false,
            is_vector: true,
            is_array: false,
            is_anonymous: false,
            is_transparent_union: false,
            designated_init: false,
            cast_named: false,
            vla_size_slot: None,
            is_enum: false,
            enum_underlying: None,
            sve: None,
            string_view: false,
            spelled_name: false,
            tagged: false,
            debug_set: None,
        });
        struct_ty_for(self.structs.len() - 1)
    }

    /// Synthesize the aggregate modeling the pointee of a
    /// pointer-to-array type: a single array field of `elem_ty` with the
    /// given dimensions (outermost first), flagged `is_array`. Interned
    /// by (element, dims) via the synthesized name, mirroring
    /// `make_vector_type`. The entry's size is the row byte count, so
    /// `pointee_size` scales `p[i]` / `p + 1` by the whole row.
    pub(super) fn array_agg_type(&mut self, elem_ty: i64, dims: &[i64]) -> i64 {
        // A zero dimension (`T (*p)[0]`, GNU C zero-length array) makes a
        // complete zero-size pointee. A negative dimension is the
        // unspecified-bound sentinel (`T (*)[]`, C99 6.7.5.2p4 incomplete
        // array): the size is unknown (recorded 0) and the sentinel is
        // kept on the field so 6.7.5.2p6 compatibility and `typeof`
        // recovery see the unspecified bound.
        let unspecified = dims.iter().any(|&d| d < 0);
        if !unspecified && let Some((inner_elem, inner_dims)) = self.array_agg_parts(elem_ty) {
            // An array of arrays is one array of the innermost element, so
            // each shape has one tag however it was spelled (`Z a[4]` over
            // `typedef int Z[0]`, `int (*)[4][0]`).
            let all: Vec<i64> = dims.iter().copied().chain(inner_dims).collect();
            return self.array_agg_type(inner_elem, &all);
        }
        let count: i64 = if unspecified {
            -1
        } else {
            dims.iter().fold(1, |n, &d| self.bounded_size(n, d))
        };
        let elem_size = self.size_of_type(elem_ty) as i64;
        let mut name = alloc::format!("__array_{}", elem_ty);
        for d in dims {
            name.push_str(&alloc::format!("_{d}"));
        }
        if let Some(id) = self.structs.iter().position(|s| s.name == name) {
            return struct_ty_for(id);
        }
        let field = StructField {
            name: alloc::string::String::new(),
            offset: 0,
            ty: elem_ty,
            array_size: count,
            inner_array_size: if dims.len() >= 2 { dims[1] } else { 0 },
            array_dims: if dims.len() >= 2 {
                dims.to_vec()
            } else {
                Vec::new()
            },
            zero_len: false,
            bit_offset: 0,
            bit_width: 0,
            bit_unit_size: 0,
            fn_ptr_indirection: 0,
            fn_ptr_ret_indirection: 0,
            fn_type: crate::badc_codegen::symbol::FnType::default(),
            enum_tag: None,
            anon_union_group: 0,
            anon_struct_group: 0,
            alignas: 0,
            explicit_align: 0,
            type_align: 0,
            align: 0,
            packed: false,
            decl_spelling: Default::default(),
        };
        self.structs.push(StructDef {
            name,
            size: if unspecified {
                0
            } else {
                self.bounded_size(count, elem_size) as usize
            },
            align: self.align_of_type(elem_ty),
            explicit_align: 0,
            natural_align: self.unattributed_align_of(elem_ty),
            member_align: self.align_of_type(elem_ty),
            fields: alloc::vec![field],
            anon_bitfields: Vec::new(),
            anon_members: Vec::new(),
            is_complete: true,
            is_union: false,
            is_vector: false,
            is_array: true,
            is_anonymous: false,
            is_transparent_union: false,
            designated_init: false,
            cast_named: false,
            vla_size_slot: None,
            is_enum: false,
            enum_underlying: None,
            sve: None,
            string_view: false,
            spelled_name: false,
            tagged: false,
            debug_set: None,
        });
        struct_ty_for(self.structs.len() - 1)
    }

    /// The element and the bounds of `ty` when it is an unqualified array
    /// aggregate of known size.
    fn array_agg_parts(&self, ty: i64) -> Option<(i64, Vec<i64>)> {
        let id = struct_id_of(ty);
        let s = self.structs.get(id)?;
        if !is_struct_value_ty(ty)
            || ty != struct_ty_for(id)
            || !s.is_array
            || s.vla_size_slot.is_some()
        {
            return None;
        }
        let f = s.fields.first()?;
        let dims = if f.array_dims.is_empty() {
            alloc::vec![f.array_size]
        } else {
            f.array_dims.clone()
        };
        dims.iter().all(|&d| d >= 0).then_some((f.ty, dims))
    }

    /// The type an array of `elem_ty` with bounds `dims` (outermost first)
    /// converts to as a value (C99 6.3.2.1p3): a pointer to its first
    /// element, which for more than one bound is the row of the inner
    /// ones, with the tag a declared `T (*)[N]` has.
    pub(super) fn array_value_ty(&mut self, elem_ty: i64, dims: &[i64]) -> i64 {
        if dims.len() < 2 {
            return self.ptr_level(elem_ty);
        }
        let row = self.array_agg_type(elem_ty, &dims[1..]);
        self.ptr_level(crate::badc_codegen::types::with_volatile_bit_of(
            row, elem_ty,
        ))
    }

    /// The type of a variable-length array of `elem_ty` whose byte count the
    /// frame keeps in `size_slot` (C99 6.7.5.2), interned by the pair.
    pub(super) fn vla_array_type(&mut self, elem_ty: i64, size_slot: i64) -> i64 {
        let name = alloc::format!("__vla_{elem_ty}_{size_slot}");
        if let Some(id) = self.structs.iter().position(|s| s.name == name) {
            return struct_ty_for(id);
        }
        let ty = self.array_agg_type(elem_ty, &[-1]);
        let mut def = self.structs[struct_id_of(ty)].clone();
        def.name = name;
        def.fields[0].array_size = super::VLA_ARRAY_SIZE;
        def.vla_size_slot = Some(size_slot);
        self.structs.push(def);
        struct_ty_for(self.structs.len() - 1)
    }

    /// The byte-count slot of `ty` when it is a variable-length array type.
    pub(super) fn vla_value_slot(&self, ty: i64) -> Option<i64> {
        let id = struct_id_of(ty);
        is_struct_value_ty(ty)
            .then(|| self.structs.get(id)?.vla_size_slot)
            .flatten()
    }

    /// The byte-count slot of the variable-length array `ty` points to.
    pub(super) fn vla_pointee_slot(&self, ty: i64) -> Option<i64> {
        self.ptr_array_id_depth1(ty)
            .and_then(|id| self.structs[id].vla_size_slot)
    }

    /// Struct id of `ty` when it is a pointer (any depth >= 1) whose
    /// bottom type is a synthesized array aggregate; `None` otherwise.
    pub(super) fn ptr_array_id(&self, ty: i64) -> Option<usize> {
        if !is_struct_ty(ty) || struct_ptr_depth(ty) == 0 {
            return None;
        }
        let id = struct_id_of(ty);
        (id < self.structs.len() && self.structs[id].is_array).then_some(id)
    }

    /// As [`Self::ptr_array_id`] but only for the single-level pointer,
    /// where a dereference or subscript reaches the array itself and
    /// must decay to the element pointer.
    pub(super) fn ptr_array_id_depth1(&self, ty: i64) -> Option<usize> {
        (struct_ptr_depth(ty) == 1)
            .then(|| self.ptr_array_id(ty))
            .flatten()
    }

    /// True when `a` and `b` may form a C99 6.5.6p9 pointer difference:
    /// pointers to qualified or unqualified versions of compatible types
    /// (6.5.6p3), so the qualifiers of the operands and of what they
    /// point to take no part and every other level's do.
    pub(super) fn ptr_diff_compatible(&self, a: i64, b: i64) -> bool {
        self.tags_compatible_as(
            self.quals.unqualified_pointee_ty(a),
            self.quals.unqualified_pointee_ty(b),
            true,
        )
    }

    /// Whether the array-typedef base has unknown size (`typedef int T[];`),
    /// an incomplete type (C99 6.2.5p22); a zero-length alias is complete.
    pub(super) fn typedef_base_incomplete(&self) -> bool {
        self.pending.typedef_base_array_size < 0 && !self.pending.typedef_base_zero_len
    }

    /// Whether the base is an array typedef of known size, a zero-length
    /// one included.
    pub(super) fn typedef_base_sized(&self) -> bool {
        self.pending.typedef_base_array_size > 0 || self.pending.typedef_base_zero_len
    }

    /// The bounds of the array-typedef base, outermost first; `[0]` for a
    /// zero-length alias, which the carrier records as unsized.
    pub(super) fn typedef_base_dims(&self) -> Vec<i64> {
        if self.pending.typedef_base_array_dims.len() >= 2 {
            self.pending.typedef_base_array_dims.clone()
        } else if self.pending.typedef_base_zero_len {
            alloc::vec![0]
        } else {
            alloc::vec![self.pending.typedef_base_array_size]
        }
    }

    /// Build the pointer-to-array tag for a declarator with
    /// `ptr_levels` leading `*`s over an array-typedef base: the
    /// aggregate-backed pointee plus one pointer level per `*`. The
    /// dims come from the pending typedef carrier (the multi-dim list
    /// when present, else the flat element count). Qualifier bits on
    /// `ty` carry over; `elem_ty` keeps its own bits so element loads
    /// see the alias's signedness.
    pub(super) fn ptr_to_array_typedef_ty(
        &mut self,
        elem_ty: i64,
        ty: i64,
        ptr_levels: i64,
    ) -> i64 {
        let dims = self.typedef_base_dims();
        let agg = self.array_agg_type(elem_ty, &dims);
        (self.ptr_levels(agg, ptr_levels))
            | self
                .quals
                .ptr_quals_over_array(ty, crate::badc_codegen::types::ptr_depth_of(elem_ty))
    }

    /// True when the current lexer position starts a type. The free
    /// function `is_type_start_token` covers the keyword tokens
    /// (`int`, `char`, `const`, ...); this method extends it by
    /// recognizing any identifier whose symbol carries
    /// `class == Token::Typedef` -- shapes like
    /// `typedef struct X X; X *p;` would otherwise misparse as
    /// `Int p;`.
    pub(super) fn lex_is_type_start(&self) -> bool {
        is_type_start_token(self.lex.tk)
            || self.is_lex_typedef_name()
            || self.is_lex_int128_spelling()
            || self.lex_va_list().is_some()
            || self.lex_sve_type().is_some()
            // A leading C23 `[[ ... ]]` attribute introduces a
            // declaration (`[[noreturn]] void f(void);`).
            || (self.lex.tk == Token::Brak && self.lex.peek_after_whitespace(b'['))
    }

    /// True when the current token begins the declaration of a block item.
    /// A typedef name followed by `:` begins a labeled statement instead:
    /// label names are a name space of their own (C99 6.2.3), and no
    /// declaration there continues with `:`.
    pub(super) fn lex_is_block_decl_start(&self) -> bool {
        self.lex_is_type_start()
            && !(self.is_lex_typedef_name() && self.lex.peek_after_whitespace(b':'))
    }

    /// True when the current lexer token is an identifier bound to a
    /// typedef. A separate predicate so callers that want only the
    /// typedef case (e.g. `parse_decl_base_type`) can check without
    /// also matching keyword type-starts.
    pub(super) fn is_lex_typedef_name(&self) -> bool {
        self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].class == Token::Typedef as i64
    }

    /// The tag of an aggregate-value type whose definition has not been
    /// parsed (C99 6.7.2.3 incomplete type), `None` for anything else.
    /// Pointers to such a tag are complete types and are excluded.
    pub(super) fn incomplete_aggregate_tag(&self, ty: i64) -> Option<usize> {
        let sid = struct_id_of(ty);
        (is_struct_value_ty(ty) && !self.structs[sid].is_complete).then_some(sid)
    }

    /// Whether the tag entry `id` is an enum named before its definition
    /// on a target taking the Microsoft extensions, where MSVC types it
    /// `int` until the definition.
    pub(super) fn is_ms_forward_enum(&self, id: usize) -> bool {
        let s = &self.structs[id];
        self.target.ms_extensions() && s.is_enum && s.enum_underlying.is_none()
    }

    /// Whether the aggregate tag `ty` names, at any pointer depth, is
    /// incomplete: a struct or union without its body, or an array of
    /// unknown bound.
    fn is_incomplete_aggregate(&self, ty: i64) -> bool {
        let s = &self.structs[struct_id_of(ty)];
        match s.fields.first().filter(|_| s.is_array) {
            _ if s.vla_size_slot.is_some() => false,
            Some(f) if f.array_dims.len() >= 2 => f.array_dims[0] < 0,
            Some(f) => f.array_size < 0,
            None => !s.is_complete,
        }
    }

    /// Whether `ptr_ty` points to an incomplete type, which a subscript and
    /// the additive operators cannot step over (C99 6.5.2.1p1, 6.5.6p2).
    /// GNU C steps a pointer to `void` or to a function by one byte.
    pub(super) fn points_to_incomplete(&self, ptr_ty: i64) -> bool {
        is_struct_ty(ptr_ty)
            && struct_ptr_depth(ptr_ty) == 1
            && self.is_incomplete_aggregate(ptr_ty)
    }

    /// C99 6.7.5.2p1: the element type of an array is complete. `dims` are
    /// the array's bounds over `elem_ty`, outermost first; only the first
    /// may be unspecified (negative).
    pub(super) fn require_complete_elements(
        &self,
        elem_ty: i64,
        dims: &[i64],
    ) -> Result<(), C5Error> {
        if dims.iter().skip(1).any(|&d| d < 0) {
            return Err(self.unknown_size_element_err());
        }
        let incomplete_tag = is_struct_value_ty(elem_ty) && self.is_incomplete_aggregate(elem_ty);
        if dims.is_empty() || !(incomplete_tag || crate::badc_codegen::types::is_void_ty(elem_ty)) {
            return Ok(());
        }
        if incomplete_tag && self.structs[struct_id_of(elem_ty)].is_array {
            return Err(self.unknown_size_element_err());
        }
        let t = self.quals.format_type(elem_ty, &self.structs);
        let what = if self.sve_type_of(elem_ty).is_some() {
            "sizeless"
        } else {
            "incomplete"
        };
        Err(self.compile_err(
            Code::INCOMPLETE_ELEMENT_TYPE,
            alloc::format!("array has {what} element type `{t}`"),
        ))
    }

    /// The error for an array whose element is an array of unknown size.
    pub(super) fn unknown_size_element_err(&self) -> C5Error {
        self.compile_err(
            Code::INCOMPLETE_ELEMENT_TYPE,
            "array has incomplete element type: an array of unknown size",
        )
    }

    /// Reject an operand of `op` that [`Self::points_to_incomplete`].
    pub(super) fn require_complete_pointee(&self, ty: i64, op: &str) -> Result<(), C5Error> {
        if !self.points_to_incomplete(ty) {
            return Ok(());
        }
        if let Some(t) = self.sizeless_spelling(ty) {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                alloc::format!("`{op}` on a pointer to sizeless type `{t}`"),
            ));
        }
        let ty = self.quals.format_type(ty, &self.structs);
        Err(self.compile_err(
            Code::INVALID_OPERANDS,
            alloc::format!("`{op}` operand has type `{ty}`, a pointer to an incomplete type"),
        ))
    }

    /// Reject `ty` where C99 requires a complete object type; `msg` phrases
    /// the report around the type's spelling.
    pub(super) fn require_complete_value(
        &self,
        ty: i64,
        code: Code,
        msg: impl FnOnce(&str) -> alloc::string::String,
    ) -> Result<(), C5Error> {
        if self.incomplete_aggregate_tag(ty).is_none() {
            return Ok(());
        }
        let spelled = self.quals.format_type(ty, &self.structs);
        Err(self.compile_err(code, msg(&spelled)))
    }

    /// Size in bytes of a value of the given `ty`: an `_Atomic` object's
    /// layout size, otherwise [`crate::badc_codegen::types::value_size`].
    pub(super) fn size_of_type(&self, ty: i64) -> usize {
        if self.quals.is_atomic_object_ty(ty) {
            return self.atomic_layout_of(ty).size;
        }
        crate::badc_codegen::types::value_size(ty, &self.structs, self.target)
    }

    /// The layout of the `_Atomic` object `ty` describes.
    pub(super) fn atomic_layout_of(&self, ty: i64) -> crate::badc_codegen::types::AtomicLayout {
        let base = self.quals.non_atomic_ty(ty);
        let (size, align) = (self.size_of_type(base), self.align_of_type(base));
        crate::badc_codegen::types::atomic_layout(size, align, self.target, self.freestanding)
    }

    /// The alignment of a member of type `ty` that nothing else asks for. A
    /// type name lowers it in GNU's layout, and not in Microsoft's.
    pub(super) fn member_align_of(&self, ty: i64) -> usize {
        match self.target.ms_layout() {
            true => self.align_of_type(self.quals.naturally_aligned(ty)),
            false => self.align_of_type(ty),
        }
    }

    /// Natural alignment (in bytes) for a value of the given `ty`.
    /// Mirrors the C alignment rule: the value lives on a boundary
    /// equal to its size for scalars (`char` = 1, `int` = 4,
    /// `long` / pointer = 8). Struct values inherit the max
    /// alignment of their fields, capped at `MAX_STATIC_ALIGN`.
    pub(super) fn align_of_type(&self, ty: i64) -> usize {
        if let Some(align) = self.quals.lowered_align(ty) {
            return align as usize;
        }
        if self.quals.is_atomic_object_ty(ty) {
            return self.atomic_layout_of(ty).align;
        }
        if is_long_double_scalar(ty) {
            return self.target.long_double().align();
        }
        if is_pointer_ty(ty) {
            return if crate::badc_codegen::types::is_ptr32_ty(ty) {
                4
            } else {
                self.target.ptr_width_bytes()
            };
        }
        let ty = strip_unsigned(ty);
        if ty == Ty::Float as i64 {
            // `float` is 4 bytes; its natural alignment matches.
            // Same rule the rest of the integer / pointer family
            // follows: alignment = sizeof for the scalar variant.
            return 4;
        }
        if is_struct_ty(ty) {
            // Struct alignment = max field alignment, capped at
            // MAX_STATIC_ALIGN.
            // Computed eagerly during layout so we don't have to
            // walk every nested struct on each call.
            self.structs[struct_id_of(ty)].align.max(1)
        } else if ty == Ty::Bool as i64 || ty == Ty::Char as i64 {
            1
        } else if ty == Ty::Short as i64 {
            2
        } else if ty == Ty::Int as i64 {
            4
        } else if ty == Ty::Long as i64 {
            self.target.long_width_bytes()
        } else {
            8
        }
    }

    /// The type's alignment with any `aligned(N)` it carries removed. A
    /// variable-level GNU `aligned(N)` replaces what the type asks for, so
    /// this is the floor its placement keeps. An aggregate reports the
    /// alignment its members require, which `align` no longer carries once
    /// an attribute raised or lowered it.
    pub(super) fn unattributed_align_of(&self, ty: i64) -> usize {
        if is_struct_ty(ty) && struct_ptr_depth(ty) == 0 && !self.quals.is_atomic_object_ty(ty) {
            let natural = self.structs[struct_id_of(ty)].natural_align;
            if natural > 0 {
                return natural;
            }
        }
        self.align_of_type(self.quals.naturally_aligned(ty))
    }

    /// C99 6.2.5p20 lays array elements contiguously, so an element type
    /// whose requested alignment exceeds its size cannot tile an array;
    /// a declarator-added dimension over such an element is rejected. The
    /// alignment an array typedef itself carries
    /// (`typedef char A[4] aligned(16)`) binds to the array object, not
    /// its elements, so only a new dimension (`declared_array_size`, from
    /// the declarator) triggers the check; `typedef_dim` scales the
    /// element when the base is itself an array typedef.
    pub(super) fn check_array_elem_align(
        &self,
        declared_array_size: i64,
        elem_ty: i64,
        typedef_dim: i64,
        type_align: i64,
    ) -> Result<(), C5Error> {
        if declared_array_size == 0 || type_align <= 0 || is_pointer_ty(elem_ty) {
            return Ok(());
        }
        let elem_bytes = self.size_of_type(elem_ty).max(1) as i64 * typedef_dim.max(1);
        if type_align > elem_bytes {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "alignment of array elements is greater than element size",
            ));
        }
        Ok(())
    }

    /// Number of c5 stack slots required to hold a value of `ty`.
    /// Each c5 slot is 8 bytes; struct values and a wide-format
    /// `long double` may span several.
    pub(super) fn slots_of_type(&self, ty: i64) -> i64 {
        if is_struct_value_ty(ty) && !self.quals.is_atomic_object_ty(ty) {
            // Struct fields are 8-byte aligned (see parse_struct_body),
            // so the size is already a multiple of 8 -- the +7 round
            // is defensive in case a future change adds sub-8-byte
            // packing.
            ((self.structs[struct_id_of(ty)].size as i64) + 7) / 8
        } else {
            (self.size_of_type(ty) as i64 + 7) / 8
        }
    }
}

/// The tag bindings of the open scopes, by name: each name's bindings,
/// innermost last, and the names each scope bound, which its exit unbinds.
pub(crate) struct TagScopes {
    by_name: crate::hash::HashMap<alloc::string::String, Vec<(u32, usize)>>,
    scopes: Vec<Vec<alloc::string::String>>,
}

impl TagScopes {
    pub(super) fn file_scope() -> Self {
        TagScopes {
            by_name: crate::hash::HashMap::default(),
            scopes: alloc::vec![Vec::new()],
        }
    }

    pub(super) fn push(&mut self) {
        self.scopes.push(Vec::new());
    }

    /// Close the innermost scope; its bindings, in binding order.
    pub(super) fn pop(&mut self) -> Vec<(alloc::string::String, usize)> {
        let depth = self.scopes.len() as u32 - 1;
        let mut bound = Vec::new();
        for name in self.scopes.pop().unwrap_or_default().into_iter().rev() {
            let Some(ids) = self.by_name.get_mut(&name) else {
                continue;
            };
            if let Some(&(d, id)) = ids.last()
                && d == depth
            {
                ids.pop();
                if ids.is_empty() {
                    self.by_name.remove(&name);
                }
                bound.push((name, id));
            }
        }
        bound.reverse();
        bound
    }

    pub(super) fn bind(&mut self, name: &str, id: usize) {
        let depth = self.scopes.len() as u32 - 1;
        match self.by_name.get_mut(name) {
            Some(ids) => ids.push((depth, id)),
            None => {
                self.by_name
                    .insert(name.to_string(), alloc::vec![(depth, id)]);
            }
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(name.to_string());
        }
    }

    pub(super) fn find(&self, name: &str) -> Option<usize> {
        self.by_name.get(name)?.last().map(|&(_, id)| id)
    }

    pub(super) fn find_in_current(&self, name: &str) -> Option<usize> {
        let depth = self.scopes.len() as u32 - 1;
        let &(d, id) = self.by_name.get(name)?.last()?;
        (d == depth).then_some(id)
    }
}
