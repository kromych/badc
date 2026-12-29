//! Base-type parsing for declarations.
//!
//! C's declaration grammar separates the *base type* (`int`,
//! `const unsigned long *`, `struct Foo`, a typedef name, ...)
//! from the *declarator* (`*p[10]`, `(*fp)(int)`, ...). This
//! module owns the first half: consume zero-or-more leading
//! qualifier / sign / size / storage-class modifiers, then
//! recognize the base type keyword (`int`, `char`, `void`,
//! `float`, `double`, `enum`, `struct`, `union`) or a typedef
//! name, returning the resulting `ty`-encoded type.
//!
//! One parser serves every context
//! ([`Compiler::parse_decl_specifiers`]). A declaration context --
//! file scope, block scope -- passes a [`DeclStorage`] accumulator for
//! the storage-class and linkage keywords it owns; a type-name context
//! (cast, `sizeof`, `_Generic`, member, parameter) passes none, and
//! there a storage-class keyword ends the specifier run.

use crate::c5::token::is_decl_modifier;
use alloc::format;
use alloc::string::{String, ToString};

use super::super::token::Token;
use super::Compiler;
use super::stmt::StmtAttrs;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::symbol::Disuse;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    CONST_BIT, SEG_FS_BIT, SEG_GS_BIT, VOLATILE_BIT, as_long_double, long_double_ty, ptr_depth_of,
    remove_ptr_level, struct_ty_for, unsigned_ty,
};

/// The declaration decorators a `__attribute__` / `__declspec` / `[[ ]]`
/// run names. `note_attribute_name` fills one of these per attribute; the
/// run's totals accumulate through `merge_names` plus the three flags whose
/// operand the caller parses before recording them.
#[derive(Default, Debug, Clone, Copy)]
struct AttrFlags {
    packed: bool,
    maybe_unused: bool,
    thread_local: bool,
    noreturn: bool,
    returns_twice: bool,
    dllexport: bool,
    dllimport: Option<crate::badc_codegen::diag::Site>,
    aligned: bool,
    constructor: bool,
    destructor: bool,
    always_inline: bool,
    noinline: bool,
    gnu_inline: bool,
    naked: bool,
    weak: bool,
    selectany: bool,
    used: bool,
    no_instrument_function: bool,
    no_stack_protector: bool,
    no_shadow_call_stack: bool,
    uninitialized: bool,
    transparent_union: bool,
    designated_init: bool,
    ms_abi: bool,
    sysv_abi: bool,
    aarch64_sve_pcs: bool,
}

impl AttrFlags {
    /// Fold one attribute's names into the run's totals. `aligned` /
    /// `constructor` / `destructor` are excluded: each takes an operand
    /// the caller parses and records itself.
    fn merge_names(&mut self, other: &AttrFlags) {
        self.packed |= other.packed;
        self.maybe_unused |= other.maybe_unused;
        self.thread_local |= other.thread_local;
        self.noreturn |= other.noreturn;
        self.returns_twice |= other.returns_twice;
        self.dllexport |= other.dllexport;
        self.dllimport = self.dllimport.or(other.dllimport);
        self.always_inline |= other.always_inline;
        self.noinline |= other.noinline;
        self.gnu_inline |= other.gnu_inline;
        self.naked |= other.naked;
        self.weak |= other.weak;
        self.selectany |= other.selectany;
        self.used |= other.used;
        self.no_instrument_function |= other.no_instrument_function;
        self.no_stack_protector |= other.no_stack_protector;
        self.no_shadow_call_stack |= other.no_shadow_call_stack;
        self.uninitialized |= other.uninitialized;
        self.transparent_union |= other.transparent_union;
        self.designated_init |= other.designated_init;
        self.ms_abi |= other.ms_abi;
        self.sysv_abi |= other.sysv_abi;
        self.aarch64_sve_pcs |= other.aarch64_sve_pcs;
    }
}

/// Accumulator for the int-modifier soup that prefixes a C base
/// type. `signed` / `unsigned` / `short` / `long` (any count) /
/// `_Bool` are tracked separately so a later dispatch can pick
/// between `Ty::Int`, `Ty::Long`, `Ty::LongLong`, `Ty::Short` etc.
/// `long_count` lets us recognize `long long`.
#[derive(Default, Debug, Clone, Copy)]
pub(super) struct IntModifiers {
    pub saw_signed: bool,
    pub saw_unsigned: bool,
    pub saw_short: bool,
    /// True when the base type spelled `_Bool`. Tracked separately
    /// because `_Bool` is a distinct C99 type, not an `int`
    /// modifier; the implicit-int path must yield `Ty::Bool`.
    pub saw_bool: bool,
    pub long_count: u8,
    /// True if any int-style modifier was observed -- drives the
    /// "implicit int" rule (`unsigned x;` becomes `unsigned int x;`).
    pub saw_int_mod: bool,
}

impl IntModifiers {
    pub fn saw_long(&self) -> bool {
        self.long_count >= 1
    }
    pub fn saw_long_long(&self) -> bool {
        self.long_count >= 2
    }

    /// Compute the base integer type tag for the `int` keyword
    /// path *and* the implicit-int (bare-modifier) path. `long
    /// long int` -> `Ty::LongLong` (always 64-bit); `long int` ->
    /// `Ty::Long` (LP64 -> 64-bit, LLP64 -> 32-bit); `short int`
    /// -> `Ty::Short`; bare `int` -> `Ty::Int`. Adds the
    /// `UNSIGNED_BIT` when `saw_unsigned` is set.
    pub fn int_base(&self) -> i64 {
        if self.saw_bool {
            // `_Bool` does not combine with any other integer
            // modifier in valid C, so it wins outright.
            return Ty::Bool as i64;
        }
        let base = if self.saw_long_long() {
            Ty::LongLong as i64
        } else if self.saw_long() {
            Ty::Long as i64
        } else if self.saw_short {
            Ty::Short as i64
        } else {
            Ty::Int as i64
        };
        if self.saw_unsigned {
            unsigned_ty(base)
        } else {
            base
        }
    }

    /// Pick the `char` tag: `signed char`, `unsigned char`, or plain
    /// `char`, the third character type of C99 6.2.5p15, whose loads
    /// extend by the target's implementation-defined signedness
    /// ([`Target::plain_char_signed`](crate::badc_codegen::target::Target::plain_char_signed)).
    pub fn char_tag(&self, plain_char_signed: bool) -> i64 {
        if self.saw_signed {
            Ty::Char as i64
        } else if self.saw_unsigned {
            unsigned_ty(Ty::Char as i64)
        } else {
            crate::badc_codegen::types::plain_char_ty(plain_char_signed)
        }
    }
}

/// The storage-class, linkage and enum facts a declaration collects
/// alongside its type specifiers (C99 6.7.1). A type-name context owns
/// none of them and passes no accumulator.
#[derive(Default)]
pub(super) struct DeclStorage {
    pub is_typedef: bool,
    pub is_static: bool,
    pub is_extern: bool,
    pub is_thread_local: bool,
    pub is_constexpr: bool,
}

/// What takes the implicit `int`, as the diagnostic words it.
#[derive(Clone, Copy)]
pub(super) enum ImplicitInt {
    /// Symbol `idx`'s declarator; `usize::MAX` reads as a type name.
    Declarator(usize),
    /// A function definition's return type.
    Return,
    /// A parameter of an identifier list that no declaration types.
    UndeclaredParameter(usize),
}

/// The pointer part of an abstract declarator (C99 6.7.6): the type it
/// decorates, how many levels it added, and whether the outermost one is
/// `const`-qualified.
pub(super) struct AbstractPointer {
    pub ty: i64,
    pub levels: i64,
    pub outer_const: bool,
}

impl Compiler {
    /// Consume the current token if it's one of the int modifiers
    /// (`signed`, `unsigned`, `short`, `long`, `_Bool`),
    /// recording it in `m`. Returns `true` when consumed, `false`
    /// when the token doesn't match (caller decides what to do
    /// next). Other decl modifiers (`const`, `volatile`, ...)
    /// fall through; the file-scope caller checks
    /// `is_decl_modifier` and consumes them as a no-op separately.
    pub(super) fn try_consume_int_modifier(
        &mut self,
        m: &mut IntModifiers,
    ) -> Result<bool, C5Error> {
        if self.lex.tk == Token::IntMod {
            // `_Bool` is the only keyword mapped to `IntMod`.
            m.saw_bool = true;
            m.saw_int_mod = true;
        } else if self.lex.tk == Token::Signed {
            m.saw_signed = true;
            m.saw_int_mod = true;
        } else if self.lex.tk == Token::Unsigned {
            m.saw_unsigned = true;
            m.saw_int_mod = true;
        } else if self.lex.tk == Token::Long {
            m.long_count = m.long_count.saturating_add(1);
            m.saw_int_mod = true;
        } else if self.lex.tk == Token::Short {
            m.saw_short = true;
            m.saw_int_mod = true;
        } else {
            return Ok(false);
        }
        self.next()?;
        Ok(true)
    }

    /// A typedef of a pointer, array or function does not name its base.
    pub(super) fn note_untagged_typedef(&mut self, idx: usize) {
        let s = &self.symbols[idx];
        let ty = s.type_;
        if s.array_size != 0
            || s.is_function_type
            || s.fn_ptr_indirection != 0
            || ptr_depth_of(ty) != 0
        {
            return;
        }
        let Some(id) = types::enum_id_of(ty)
            .or_else(|| types::is_struct_value_ty(ty).then(|| types::struct_id_of(ty)))
        else {
            return;
        };
        let def = &self.structs[id];
        if def.is_anonymous || def.name.is_empty() {
            self.quals.name_untagged_type(id, &s.name);
        }
    }

    /// Flag the aggregate a cast type-name named, which the debug-info
    /// type catalog seeds from. Pointer decoration is irrelevant: the
    /// tag is the use.
    pub(super) fn note_cast_type_name(&mut self, ty: i64) {
        if !types::is_struct_ty(ty) {
            return;
        }
        if let Some(sd) = self.structs.get_mut(types::struct_id_of(ty)) {
            sd.cast_named = true;
        }
    }

    pub(super) fn anonymous_type_site(&self, keyword: usize) -> String {
        let (line, column) = self.lex.position_at(keyword);
        format!("{}:{line}:{column}", self.lex.file)
    }

    /// Parse a struct / union / typedef-name base reference --
    /// the keyword token has already been peeked, but not yet
    /// consumed. Used by both `parse_decl_base_type` and the
    /// file-scope base-type matcher in `run_compile`; both want
    /// the same "named tag or anonymous body" handling and the
    /// same anonymous-struct synthetic tag scheme.
    pub(super) fn parse_aggregate_base_type(&mut self) -> Result<i64, C5Error> {
        let keyword = self.lex.tok_start();
        let is_union = self.lex.tk == Token::Union;
        let kind = if is_union { "union" } else { "struct" };
        self.next()?;
        // An alignment ahead of the keyword belongs to the declarators, not
        // to the aggregate, whose attributes follow the keyword or the body
        // (GNU C type attributes).
        let leading_align = core::mem::take(&mut self.pending.attrs.align);
        let leading_alignas = core::mem::take(&mut self.pending.attrs.alignas);
        // An attribute may sit between the keyword and the tag
        // (`struct __attribute__((packed)) name`).
        let leading_dllimport = self.pending.attrs.dllimport.is_some();
        let (packed, head_deprecated) = self.own_deprecated(Self::skip_attribute_specifiers)?;
        self.dllimport_on_type(leading_dllimport);
        let head_transparent = core::mem::take(&mut self.pending.attrs.transparent_union);
        let head_designated = core::mem::take(&mut self.pending.attrs.designated_init);
        let mut anonymous = false;
        let name_at = self.site();
        let name = if self.lex.tk == Token::Id {
            let n = self.symbols[self.lex.curr_id_idx].name.clone();
            self.next()?;
            n
        } else if self.lex.tk == '{' {
            // Anonymous: `typedef struct { ... } Foo;`. Synth a tag
            // so the inner body can register and so a typedef-side
            // declarator that follows still sees a struct type.
            anonymous = true;
            format!("__anon_{kind}_{}", self.structs.len())
        } else {
            return Err(self.compile_err(Code::SYNTAX, format!("{kind} name or `{{` expected")));
        };
        let id = if self.lex.tk == '{' {
            let site = anonymous.then(|| self.anonymous_type_site(keyword));
            let (id, prior) = self.parse_aggregate_body(&name, is_union, packed)?;
            self.structs[id].is_anonymous = anonymous;
            if let Some(site) = site {
                self.quals.locate_untagged_type(id, site);
            }
            // `struct name { ... } __attribute__((...))`: the attributes
            // follow the body and apply to the aggregate just laid out.
            let ((), post) = self.own_deprecated(|c| c.apply_post_body_attributes(id))?;
            if head_transparent {
                self.mark_transparent_union(id);
            }
            if head_designated {
                self.mark_designated_init(id)?;
            }
            let id = self.settle_tag_redefinition(id, prior)?;
            self.deprecate_tag(id, "", head_deprecated.or(post));
            self.zig_block_tag(id);
            id
        } else {
            // A trailing attribute on a tag use without a body
            // (`struct name __attribute__((...))`); consume it.
            self.skip_attribute_specifiers()?;
            let standalone = self.lex.tk == ';';
            let id = self.find_or_forward_declare_struct(&name, is_union, standalone)?;
            match head_deprecated {
                Some(_) => self.deprecate_tag(id, "", head_deprecated),
                None if !standalone => self.note_tag_use(id, name_at),
                None => {}
            }
            id
        };
        self.pending.attrs.align = self.pending.attrs.align.max(leading_align);
        self.pending.attrs.alignas = self.pending.attrs.alignas.max(leading_alignas);
        Ok(struct_ty_for(id))
    }

    /// Consume the pointer part of an abstract declarator: the `*` run and
    /// the qualifiers that follow each one (C99 6.7.6). Returns the decorated
    /// type, the number of pointer levels added, and whether a `const`
    /// qualified the outermost of them (`T *const`), which qualifies the
    /// object rather than the pointee.
    pub(super) fn consume_abstract_pointer(&mut self, ty: i64) -> Result<AbstractPointer, C5Error> {
        let mut p = AbstractPointer {
            ty,
            levels: 0,
            outer_const: false,
        };
        while self.lex.tk == Token::MulOp {
            self.next()?;
            p.ty = self.ptr_level(p.ty);
            p.levels += 1;
            p.outer_const = false;
            let mut uptr = false;
            while self.lex.tk == Token::TypeQual {
                p.outer_const |= self.lex_is_const_qual();
                p.ty = self.apply_pointer_qualifier(p.ty, &mut uptr)?;
            }
        }
        Ok(p)
    }

    /// Whether the cursor is at C11 6.7.2.4's `_Atomic ( type-name )`: the
    /// keyword followed by `(`, which is the specifier and not the
    /// qualifier.
    pub(super) fn lex_is_atomic_specifier(&self) -> bool {
        self.lex.tk == Token::Atomic
    }

    /// C11 6.7.2.4 atomic type specifier `_Atomic ( type-name )`. When the
    /// cursor is at it, consume the whole specifier and return the atomic
    /// version of the type-name's type, seeding the carriers a declarator
    /// through it reads as `typeof(type-name)` does. Returns `None` without
    /// consuming otherwise (e.g. at the `_Atomic` qualifier). Shared by
    /// every base-type parser (decl base, file-scope declaration, struct
    /// field).
    pub(super) fn try_parse_atomic_type_specifier(&mut self) -> Result<Option<i64>, C5Error> {
        if !self.lex_is_atomic_specifier() {
            return Ok(None);
        }
        self.next()?; // _Atomic
        self.next()?; // (
        let name = self.parse_type_name()?;
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, "`)` expected after `_Atomic(type-name)`"));
        }
        self.next()?; // )
        // C11 6.7.2.4p3.
        let refused = if !name.dims.is_empty() {
            Some("an array type")
        } else if name.names_function() {
            Some("a function type")
        } else if self.quals.is_atomic_object_ty(name.ty) {
            Some("an atomic type")
        } else if self.quals.unqualified_version_ty(name.ty) != name.ty {
            Some("a qualified type")
        } else {
            None
        };
        if let Some(what) = refused {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("`_Atomic(type-name)` names {what}"),
            ));
        }
        self.seed_type_name_carriers(&name)?;
        let atomic = self
            .quals
            .apply_qual_bits(name.ty, crate::badc_codegen::types::ATOMIC_BIT);
        self.record_atomic_type(atomic);
        Ok(Some(atomic))
    }

    /// Record an `_Atomic` type the unit forms.
    pub(super) fn record_atomic_type(&mut self, ty: i64) {
        if self.quals.is_atomic_object_ty(ty) && !self.atomic_types_formed.contains(&ty) {
            self.atomic_types_formed.push(ty);
        }
    }

    /// C11 6.7.3p3: `_Atomic` does not qualify an array type or a function
    /// type, which a base type through such a typedef is.
    pub(super) fn check_atomic_base(&self, qual_bits: i64, base: i64) -> Result<(), C5Error> {
        if qual_bits & types::ATOMIC_BIT == 0 {
            return Ok(());
        }
        let what = if self.sve_type_of(base).is_some() {
            "a sizeless type"
        } else if self.pending.typedef_base_array_size != 0 {
            "an array type"
        } else if self.pending.base_is_function_type {
            "a function type"
        } else {
            return Ok(());
        };
        Err(self.compile_err(
            Code::INVALID_DECLARATION,
            format!("`_Atomic` qualifies {what}"),
        ))
    }

    /// Seed the base-type carriers a declarator through `typeof(type-name)`
    /// reads, as a typedef of the named type would: an array's bounds, the
    /// function type the name denotes or leads to, the alignment.
    fn seed_type_name_carriers(&mut self, name: &super::expr::TypeName) -> Result<(), C5Error> {
        if name.typedef.is_some() {
            self.pending.spell_base_typedef = name.typedef;
        }
        // TODO: a declaration through a variably modified type, whose size
        // the declaration would store when it is reached.
        if name.vla.is_some() {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "`typeof` of a variably modified type is not supported",
            ));
        }
        let dims = &name.dims;
        let size = match dims.as_slice() {
            [] => 0,
            d if d.iter().all(|&n| n > 0) => d.iter().product(),
            _ => -1,
        };
        self.pending
            .set_base_array(size, dims.clone(), dims.first() == Some(&0));
        self.pending.typeof_operand_was_array = !dims.is_empty();
        self.pending.type_align = name.type_align;
        if let Some(fn_ty) = &name.fn_ty {
            let (f, _) = fn_ty.at_depth();
            self.pending.fn_ptr_indirection = name.fn_ptr_indirection;
            self.pending.fn_ptr_ret_indirection = f.ret.as_ref().map_or(0, |r| r.1);
            self.pending.base_is_function_type = name.names_function();
            self.pending.fn_ptr_type = Some(f.clone());
        }
        Ok(())
    }

    /// `typeof ( type-name )` / `typeof ( expression )` (C23 6.7.2.5,
    /// the GNU C `__typeof__` extension). The result is the operand's
    /// type. A type-name operand takes the type-name grammar (C99 6.7.6),
    /// its derivations included; an expression operand is parsed
    /// unevaluated and its type recovered, mirroring `sizeof`'s
    /// expression branch. The flat scalar / pointer / aggregate tag is
    /// returned; an array operand (a `T [N]` type name or an array-typed
    /// expression) leaves its element count on the array carrier so a
    /// declarator through the specifier is an array, while a decayed
    /// value-context expression keeps only the element type.
    pub(super) fn parse_typeof_specifier(&mut self) -> Result<i64, C5Error> {
        // C23 6.7.2.5 `typeof_unqual`: the operand's type without the
        // qualifiers on the type itself. The spelling lives on the
        // keyword symbol, as a qualifier's does.
        let unqual = matches!(
            self.symbols[self.lex.curr_id_idx].name.as_str(),
            "typeof_unqual" | "__typeof_unqual__" | "__typeof_unqual"
        );
        let finish = |c: &Self, ty: i64| {
            if unqual {
                c.quals.unqualified_version_ty(ty)
            } else {
                ty
            }
        };
        self.next()?; // typeof
        if self.lex.tk != '(' {
            return Err(self.compile_err(Code::SYNTAX, "`(` expected after `typeof`"));
        }
        self.next()?; // (
        // `typeof(f)` where `f` names a function: the specifier is `f`'s
        // function type. Route the same pending carriers a function-type
        // typedef base uses so a declarator through the specifier is a
        // function declaration and a redeclaration of a defined function
        // merges (C99 6.2.7) instead of colliding as a duplicate.
        if self.lex.tk == Token::Id && self.lex.peek_after_whitespace(b')') {
            let idx = self.lex.curr_id_idx;
            let class = self.symbols[idx].class;
            if class == Token::Fun as i64 || class == Token::Sys as i64 {
                let fty = self.ptr_level(self.symbols[idx].type_);
                self.pending.fn_ptr_indirection = Some(1);
                self.pending.fn_ptr_ret_indirection = 0;
                self.pending.base_is_function_type = true;
                self.pending.fn_ptr_type = Some(self.symbols[idx].fn_type.clone());
                self.next()?; // identifier
                self.next()?; // )
                return Ok(finish(self, fty));
            }
            // `typeof(arr)` where `arr` names a multi-dimensional array: the
            // specifier is the array's full type (C99 6.7.6.2, no decay). The
            // expression path recovers only the outer dimension from the
            // decay markers, so read every dimension from the symbol -- a
            // redeclaration through the specifier (`extern typeof(a) a;`)
            // then keeps the complete type and its inner-dimension stride
            // instead of losing the inner dimensions.
            if class == Token::Glo as i64 && self.symbols[idx].inner_array_size != 0 {
                let ty = self.symbols[idx].type_;
                let s = &self.symbols[idx];
                let (size, dims, zero_len) =
                    (s.array_size, s.array_dims.clone(), s.is_zero_len_array);
                self.pending.set_base_array(size, dims, zero_len);
                self.pending.typeof_operand_was_array = true;
                self.symbols[idx].binding.was_referenced = true;
                self.next()?; // identifier
                self.next()?; // )
                return Ok(finish(self, ty));
            }
        }
        let ty = if self.lex_is_type_start() {
            let name = self.parse_type_name()?;
            self.seed_type_name_carriers(&name)?;
            name.ty
        } else {
            // The conservative volatile marker a dereference leaves on the
            // operand describes its accesses, not its type.
            let (operand_ty, designator) = self.parse_unevaluated_expr_ty(true)?;
            let mut inner = self.quals.exact_volatile_ty(operand_ty);
            // C99 6.5.3.2p4: `*` on a pointer to a function designates the
            // function, so `typeof(*p)` names a function type. Route it
            // through the function-TYPE carrier a `typedef RET F(args)`
            // base uses, so a `*` in a declarator through the specifier
            // forms the pointer to that function instead of adding a level.
            if designator {
                self.pending.base_is_function_type = true;
                if self.pending.fn_ptr_indirection.is_none() {
                    self.pending.fn_ptr_indirection = Some(1);
                    self.pending.fn_ptr_ret_indirection = 0;
                }
            }
            // An array expression operand decayed to a pointer to its first
            // element; recover the element type and put the bounds on the
            // carrier like an array typedef base, so a declarator through
            // the specifier is an array, whose element's function type lies
            // that many levels closer.
            let n = core::mem::take(&mut self.pending.typeof_operand_array_size);
            let bytes = core::mem::take(&mut self.pending.typeof_operand_array_bytes);
            let dims = core::mem::take(&mut self.pending.typeof_operand_array_dims);
            // TODO: the type of a variable-length array operand, which a
            // declaration through the specifier would allocate at run time.
            if n == super::VLA_ARRAY_SIZE {
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    "`typeof` of a variable-length array is not supported",
                ));
            }
            let levels = if !dims.is_empty() && ptr_depth_of(inner) > 0 {
                dims.len() as i64
            } else {
                i64::from((n != 0 || bytes > 0) && ptr_depth_of(inner) > 0)
            };
            if let Some(fpi) = self.pending.fn_ptr_indirection.as_mut() {
                *fpi -= levels;
            }
            if !dims.is_empty() && ptr_depth_of(inner) > 0 {
                // The decay recorded the array's exact dimensions: the
                // operand is that array type. -1 marks an unspecified bound
                // and 0 a zero-length one; either makes the size carrier the
                // incomplete/-zero sentinel, and the dims list carries the
                // exact bounds to a type-name reader.
                inner = self.decayed_elem_ty(inner, &dims);
                let size = if dims.iter().all(|&d| d > 0) {
                    dims.iter().product::<i64>()
                } else {
                    -1
                };
                let zero_len = dims.first() == Some(&0);
                self.pending.set_base_array(size, dims, zero_len);
            } else if n != 0 && ptr_depth_of(inner) > 0 {
                inner = remove_ptr_level(inner);
                self.pending
                    .set_base_array(n, alloc::vec::Vec::new(), false);
            } else if bytes > 0 && ptr_depth_of(inner) > 0 {
                // Row size known by byte width: a pointer-to-array deref
                // (`typeof(*p)`), a string literal, or a 1D row. Recover
                // the element type and count so the specifier is the array,
                // not the decayed element pointer.
                let elem = remove_ptr_level(inner);
                let esize = (self.size_of_type(elem) as i64).max(1);
                inner = elem;
                self.pending
                    .set_base_array(bytes / esize, alloc::vec::Vec::new(), false);
            }
            inner
        };
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, "`)` expected after `typeof` operand"));
        }
        self.next()?; // )
        Ok(finish(self, ty))
    }

    /// Parse an unevaluated expression to learn its type, then discard
    /// everything the parse pushed so no live code, AST node, or PC
    /// reservation survives. `comma_operands` extends the parse across
    /// a trailing comma operator whose last term gives the type
    /// (`typeof`'s operand grammar); a declarator initializer stops at
    /// the comma. Sets `pending.typeof_operand_was_array` when the
    /// operand's value decayed from an array; the flag returned marks a designator.
    /// The symbol index of the function whose address the accumulated
    /// expression takes (`&f`), if that is its whole shape.
    fn addressed_function_symbol(&self) -> Option<usize> {
        use super::super::ast::{Expr, UnOp};
        // A function designator already denotes its address, so `&f` may
        // reach here either wrapped in the operator or collapsed to the
        // identifier.
        let e = self.ast.expr(self.ast_acc?);
        let e = match e {
            Expr::Unary {
                op: UnOp::AddrOf,
                child,
                ..
            } => self.ast.expr(*child),
            _ => e,
        };
        let Expr::Ident { sym, class, .. } = e else {
            return None;
        };
        (*class == Token::Fun as i64 || *class == Token::Sys as i64).then_some(*sym as usize)
    }

    fn parse_unevaluated_expr_ty(&mut self, comma_operands: bool) -> Result<(i64, bool), C5Error> {
        // Array-decay hints record that the operand's value came
        // from an array: `last_array_decay_size` (element count) for
        // a bare array, `last_array_decay_bytes` (byte width) for a
        // row a subscript or `*` selects, or a string literal, and
        // `last_array_decay_dims` for the exact bounds. Capture them so
        // an array operand types distinctly from a pointer, then
        // restore them so they do not leak into a surrounding `sizeof`.
        let saved_decay = self.pending.last_array_decay_size;
        let saved_decay_bytes = self.pending.last_array_decay_bytes;
        let saved_decay_dims = core::mem::take(&mut self.pending.last_array_decay_dims);
        let saved_decay_vla = self.pending.last_array_decay_vla.take();
        self.pending.last_array_decay_size = 0;
        self.pending.last_array_decay_bytes = 0;
        // The callee lineage must reflect this operand's own producers:
        // clear it for the parse and restore the surrounding context's
        // value on exit.
        let saved_callee_ret = core::mem::take(&mut self.pending.indirect_callee_ret_fn_ptr);
        // Parse at assignment precedence so binary, conditional, and
        // assignment operators are consumed.
        let parse = |c: &mut Self| {
            c.expr_or_void(Token::Assign as i64)?;
            if comma_operands {
                c.parse_comma_operators()?;
            }
            Ok(())
        };
        let (expr_ty, designator) = self.discard_operand(parse, Self::typeof_operand_type)?;
        // Any marker firing means the operand decayed from an array, so
        // `typeof(x)` is an array type and
        // `__builtin_types_compatible_p(typeof(x), typeof(&(x)[0]))`
        // must report it as distinct from a pointer.
        let vla = core::mem::replace(&mut self.pending.last_array_decay_vla, saved_decay_vla);
        self.pending.typeof_operand_was_array = self.pending.last_array_decay_size != 0
            || self.pending.last_array_decay_bytes > 0
            || !self.pending.last_array_decay_dims.is_empty()
            || vla.is_some();
        self.pending.typeof_operand_array_size = if vla.is_some() {
            super::VLA_ARRAY_SIZE
        } else {
            self.pending.last_array_decay_size
        };
        self.pending.typeof_operand_array_bytes = self.pending.last_array_decay_bytes;
        self.pending.typeof_operand_array_dims =
            core::mem::replace(&mut self.pending.last_array_decay_dims, saved_decay_dims);
        self.pending.last_array_decay_size = saved_decay;
        self.pending.last_array_decay_bytes = saved_decay_bytes;
        self.pending.indirect_callee_ret_fn_ptr = saved_callee_ret;
        Ok((expr_ty, designator))
    }

    /// The type a `typeof` operand just parsed names, and whether it
    /// designates a function.
    fn typeof_operand_type(&mut self) -> (i64, bool) {
        // A `register` array operand is read for its type, not converted.
        self.take_register_decay(self.ast_acc);
        let designator = self.value_is_fn_designator();
        // `&f` where `f` names a function: the operand is a pointer to
        // `f`'s function type. Route the same pending carriers the
        // function-typedef and `typeof(f)` bases use, so the prototype
        // reaches a type-name reader; without them the specifier keeps
        // only the return type and an opaque pointer level.
        let ty = match self.addressed_function_symbol() {
            Some(idx) => {
                self.pending.fn_ptr_indirection = Some(1);
                self.pending.fn_ptr_ret_indirection = 0;
                self.pending.base_is_function_type = false;
                self.pending.fn_ptr_type = Some(self.symbols[idx].fn_type.clone());
                self.ptr_level(self.symbols[idx].type_)
            }
            None => {
                // The function type the value leads to, whatever the
                // expression form: the flat tag (return type only) cannot
                // spell it. A designator (`*fp`) is the function type, whose
                // tag is pre-decayed as a function-type typedef's is.
                if let Some((f, depth)) = self.ast_acc.and_then(|a| self.expr_fn(a)) {
                    self.pending.fn_ptr_indirection = Some(depth.max(1));
                    self.pending.fn_ptr_ret_indirection = f.ret.as_ref().map_or(0, |r| r.1);
                    self.pending.base_is_function_type = false;
                    self.pending.fn_ptr_type = Some(f);
                }
                self.ty
            }
        };
        (ty, designator)
    }

    /// `asm ( "reg" )` after a block-scope declarator: a GNU
    /// explicit-register binding. The current token is `asm`; on
    /// return the cursor is past the closing `)`. Returns the quoted
    /// register name.
    pub(super) fn parse_asm_register_suffix(&mut self) -> Result<alloc::string::String, C5Error> {
        self.next()?; // asm
        self.consume(b'(', "`(` expected after `asm`")?;
        if self.lex.tk != '"' {
            return Err(self.compile_err(
                Code::ASM_SYNTAX,
                "register name string expected in `asm(...)`",
            ));
        }
        // The lexer appended the literal's bytes to the data section;
        // read them back and drop them.
        let start = self.lex.ival as usize;
        self.next()?; // consume the string
        // C99 5.1.1.2 phase 6: adjacent string literals concatenate, as on
        // the constraint path. A register name may be spelled `"%" "rdx"`,
        // so it is complete only once the following `"` tokens are consumed.
        while self.lex.tk == '"' {
            self.next()?;
        }
        let mut bytes = self.data[start..].to_vec();
        self.truncate_data(start);
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        let name = alloc::string::String::from_utf8_lossy(&bytes).into_owned();
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, "`)` expected after register name"));
        }
        self.next()?;
        Ok(name)
    }

    /// A GNU asm-label (`decl asm("name")`) sets the assembler symbol name
    /// emitted for the declared object or function. The identifier keeps its
    /// own identity: it stays the lookup key and the spelling every
    /// diagnostic uses. The label applies to the entity, so a later
    /// declaration -- including one that follows the definition -- renames
    /// the symbol the whole unit emits.
    pub(super) fn parse_declarator_asm_label(&mut self, id_idx: usize) -> Result<(), C5Error> {
        let label = self.parse_asm_register_suffix()?;
        self.set_asm_label(id_idx, label)
    }

    /// Record an asm label on `id_idx`. Repeating the same label is
    /// accepted; a second, differing label for one identifier is
    /// rejected -- the entity has one assembler name and the two
    /// declarations disagree about it. The label names a symbol as asm text does.
    pub(super) fn set_asm_label(
        &mut self,
        id_idx: usize,
        label: alloc::string::String,
    ) -> Result<(), C5Error> {
        let format = self.target.binary_format();
        let name = crate::badc_codegen::asm::asm_symbol_name(format, &label).into_owned();
        if let Some(prev) = &self.symbols[id_idx].asm_name
            && *prev != name
        {
            let msg = format!(
                "conflicting assembler name `{label}` for `{}`, already declared as `{}`",
                self.symbols[id_idx].name,
                crate::badc_codegen::asm::asm_symbol_spelling(format, prev)
            );
            return Err(self.compile_err(Code::INVALID_DECLARATION, msg));
        }
        self.symbols[id_idx].asm_name = Some(name);
        Ok(())
    }

    /// Consume an optional `asm(...)` suffix on a declarator. With the
    /// `register` storage class it is an explicit-register binding, which no
    /// `static` or `extern` declaration may take. Without it the suffix is an
    /// asm-label rename: it applies to an object with static storage duration
    /// and is ignored on an automatic one, which has no assembler symbol to
    /// rename. Returns the register and the label, which the caller sets
    /// once the binding the declarator hides is saved.
    pub(super) fn parse_declarator_asm_suffix(
        &mut self,
        id_idx: usize,
        named_static_or_extern: bool,
        static_duration: bool,
    ) -> Result<
        (
            Option<crate::badc_codegen::symbol::AsmRegister>,
            Option<alloc::string::String>,
        ),
        C5Error,
    > {
        if self.lex.tk != Token::Asm {
            return Ok((None, None));
        }
        let name = self.parse_asm_register_suffix()?;
        if !self.pending.saw_register_storage {
            if static_duration {
                return Ok((None, Some(name)));
            } else {
                let ident = self.symbols[id_idx].name.clone();
                self.warn_at(
                    Code::IGNORED_ASM_LABEL,
                    self.site(),
                    format!("assembler name ignored for the automatic variable `{ident}`"),
                );
            }
            return Ok((None, None));
        }
        if named_static_or_extern {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "an explicit-register variable cannot be `static` or `extern`",
            ));
        }
        // Past the check above, static storage duration means file scope.
        Ok((
            Some(self.resolve_asm_register(&name, static_duration)?),
            None,
        ))
    }

    /// The block-scope form of the suffix: C99 6.2.4 gives an object there
    /// static storage duration only when the declaration says `static` or
    /// `extern`.
    pub(super) fn parse_register_asm_binding(
        &mut self,
        id_idx: usize,
        is_static: bool,
        is_extern: bool,
    ) -> Result<
        (
            Option<crate::badc_codegen::symbol::AsmRegister>,
            Option<alloc::string::String>,
        ),
        C5Error,
    > {
        let static_duration = is_static || is_extern;
        self.parse_declarator_asm_suffix(id_idx, static_duration, static_duration)
    }

    /// A stack- or frame-pointer register variable compiles reads into
    /// direct register moves and holds no writable storage; reject an
    /// initializer before the declaration parse consumes it.
    pub(super) fn check_register_asm_init(
        &self,
        reg: Option<crate::badc_codegen::symbol::AsmRegister>,
    ) -> Result<(), C5Error> {
        use crate::badc_codegen::symbol::AsmRegister as R;
        if matches!(reg, Some(R::StackPointer | R::FramePointer)) && self.lex.tk == Token::Assign {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "a stack- or frame-pointer register variable cannot be initialized",
            ));
        }
        Ok(())
    }

    /// `register T name asm("reg")` at file scope: a GNU global register
    /// variable on a register no function allocates, which
    /// [`Self::resolve_asm_register`] admitted. Reads anywhere in the unit
    /// compile into direct register moves, the name holds no storage and
    /// emits no symbol. The declaration may repeat across the unit (headers
    /// re-include it) as long as the register matches. TODO: global
    /// register variables on an allocatable register, which the GNU C
    /// extension takes out of every function's allocation.
    pub(super) fn bind_file_scope_register(
        &mut self,
        id_idx: usize,
        ty: i64,
        reg: crate::badc_codegen::symbol::AsmRegister,
    ) -> Result<(), C5Error> {
        // A function block-scope declarations left on the slot is a prior
        // declaration too.
        let prior_class = self.symbols[id_idx].class;
        if prior_class != 0 || self.symbols[id_idx].is_fun_entity() {
            let same =
                prior_class == Token::Loc as i64 && self.symbols[id_idx].asm_register == Some(reg);
            if !same {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!(
                        "`{}` conflicts with a prior declaration",
                        self.symbols[id_idx].name
                    ),
                ));
            }
        }
        self.check_register_asm_init(Some(reg))?;
        if self.lex.tk == Token::Assign {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "a global register variable cannot be initialized",
            ));
        }
        // The platform register is read at the variable's width, which its
        // 64-bit `x18` and 32-bit `w18` views give an integer or pointer.
        let fits = !crate::badc_codegen::types::is_struct_value_ty(ty)
            && !crate::badc_codegen::types::is_float_ty(ty)
            && matches!(self.size_of_type(ty), 4 | 8);
        if matches!(reg, crate::badc_codegen::symbol::AsmRegister::Gp(_)) && !fits {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "size of register `x18` does not match variable size",
            ));
        }
        // Binds `Loc` without a `shadow_symbol`, so list it explicitly;
        // it stays bound past every scope exit.
        self.scope_bound.push(id_idx as u32);
        let at = self.site();
        let sym = &mut self.symbols[id_idx];
        sym.class = Token::Loc as i64;
        sym.type_ = ty;
        sym.incomplete_enum_tag = None;
        sym.val = 0;
        sym.array_size = 0;
        sym.asm_register = Some(reg);
        sym.is_global_register = true;
        sym.binding.set_decl_site(at);
        // The binding is the outermost scope: make the saved binding the
        // binding itself so the per-function `Loc` cleanup restore (and any
        // block-scope shadowing) round-trips back to it.
        sym.outer = crate::badc_codegen::symbol::ScopedBinding::of(sym);
        Ok(())
    }

    /// Resolve a `register T name asm("reg")` register name against the
    /// compile target. The `%`-prefixed spelling is accepted, as is the
    /// AArch64 `rN` spelling of `xN` (register-ABI operands spell the
    /// binding `asm("r0")`). Every x86-64 GPR is bindable (the
    /// asm emitter picks its staging scratch around bound operands); on
    /// aarch64 the encoders stage large immediates and veneers through
    /// x16 / x17 unconditionally and x18 is the platform register on the
    /// supported OS ABIs, so a block-scope binding of those three is
    /// rejected. A block-scope binding may also name a SIMD register,
    /// `xmm0`-`xmm15` or AArch64 `vN` / `qN` / `dN` / `sN`.
    ///
    /// A file-scope binding holds its register for the whole unit, so it
    /// takes only a register no function allocates: the stack and frame
    /// pointers, and x18 where the OS ABI reserves it. Every other register
    /// is refused with the message below.
    pub(super) fn resolve_asm_register(
        &self,
        name: &str,
        file_scope: bool,
    ) -> Result<crate::badc_codegen::symbol::AsmRegister, C5Error> {
        use crate::badc_codegen::symbol::AsmRegister as R;
        if self.target.is_wasm() {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "explicit register variables are not supported for WebAssembly",
            ));
        }
        let n = name.trim_start_matches('%');
        let aarch64 = matches!(
            self.target,
            crate::Target::MacOSAarch64
                | crate::Target::ElfAarch64(_)
                | crate::Target::PeAarch64(_)
        );
        let resolved =
            if aarch64 {
                // `rN` is an alias for `xN` on AArch64; normalize to
                // the `x` spelling so one path resolves both (`r29`->frame
                // pointer, `r16`..`r18` reserved, like their `x` forms).
                let mut norm = alloc::string::String::new();
                let m = match n.strip_prefix('r') {
                    Some(rest) if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) => {
                        norm.push('x');
                        norm.push_str(rest);
                        norm.as_str()
                    }
                    _ => n,
                };
                match m {
                    "sp" | "wsp" => Some(R::StackPointer),
                    "fp" | "x29" | "w29" => Some(R::FramePointer),
                    "lr" => Some(R::Gp(30)),
                    _ => {
                        let (prefix, rest) = m.split_at(1.min(m.len()));
                        if (prefix == "x" || prefix == "w")
                            && let Ok(i) = rest.parse::<u8>()
                            && i <= 30
                        {
                            // x16 / x17 are the emitters' scratch pair; x18
                            // is the platform register on the supported
                            // OS ABIs.
                            if !file_scope && (16..=18).contains(&i) {
                                return Err(self.compile_err(Code::INVALID_DECLARATION, format!(
                                "register `{n}` is reserved and cannot hold a register variable"
                            )));
                            }
                            Some(R::Gp(i))
                        } else {
                            simd_number(m, &["v", "q", "d", "s"], 31).map(R::Simd)
                        }
                    }
                }
            } else {
                match n {
                    "rsp" | "esp" => Some(R::StackPointer),
                    "rbp" | "ebp" => Some(R::FramePointer),
                    "rax" | "eax" => Some(R::Gp(0)),
                    "rcx" | "ecx" => Some(R::Gp(1)),
                    "rdx" | "edx" => Some(R::Gp(2)),
                    "rbx" | "ebx" => Some(R::Gp(3)),
                    "rsi" | "esi" => Some(R::Gp(6)),
                    "rdi" | "edi" => Some(R::Gp(7)),
                    "r8" | "r8d" => Some(R::Gp(8)),
                    "r9" | "r9d" => Some(R::Gp(9)),
                    "r10" | "r10d" => Some(R::Gp(10)),
                    "r11" | "r11d" => Some(R::Gp(11)),
                    "r12" | "r12d" => Some(R::Gp(12)),
                    "r13" | "r13d" => Some(R::Gp(13)),
                    "r14" | "r14d" => Some(R::Gp(14)),
                    "r15" | "r15d" => Some(R::Gp(15)),
                    _ => simd_number(n, &["xmm"], 15).map(R::Simd),
                }
            };
        let reg = resolved.ok_or_else(|| {
            self.compile_err(
                Code::INVALID_DECLARATION,
                format!(
                    "`{n}` is not a bindable register for target {}",
                    self.target.id_str()
                ),
            )
        })?;
        let reserved = match reg {
            R::StackPointer | R::FramePointer => true,
            R::Gp(i) => aarch64 && i == 18 && self.target.reserves_platform_register(),
            R::Simd(_) => false,
        };
        if file_scope && !reserved {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("register `{n}` unsuitable for global register variables on this target"),
            ));
        }
        Ok(reg)
    }

    /// `__auto_type` (GNU C): the declared variable takes its
    /// initializer's type. The declaration must be a single plain
    /// identifier declarator with an initializer. The initializer is
    /// pre-scanned unevaluated to recover its type, the lexer rewinds
    /// to the identifier, and the declaration then parses normally
    /// under the recovered base type. Array initializers decay to a
    /// pointer, matching the value-context decay `typeof` applies.
    pub(super) fn parse_auto_type_specifier(&mut self) -> Result<i64, C5Error> {
        self.next()?; // __auto_type
        if self.lex.tk != Token::Id {
            return Err(self.compile_err(
                Code::SYNTAX,
                "`__auto_type` requires a plain identifier declarator",
            ));
        }
        let snap = self.mark_parse();
        self.next()?; // identifier
        // A declarator may carry attributes before its initializer
        // (`__auto_type p __attribute__((cleanup(f))) = q;`). Step over
        // them without recording: the lexer rewinds below and the real
        // declarator parse reads them.
        while self.lex.tk == Token::Attribute {
            self.next()?;
            if self.lex.tk != '(' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`(` expected after attribute specifier")
                );
            }
            self.next()?;
            self.skip_balanced_parens_after_open()?;
        }
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`__auto_type` declaration requires an initializer",
            ));
        }
        self.next()?; // =
        if self.lex.tk == '{' {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`__auto_type` initializer must be a single expression",
            ));
        }
        let (ty, _) = self.parse_unevaluated_expr_ty(false)?;
        // The initializer decayed any array to a pointer; the declared
        // variable is that pointer, never an array.
        self.pending.typeof_operand_was_array = false;
        self.pending.auto_type_single_declarator = true;
        self.rewind_parse(snap);
        Ok(ty)
    }

    /// Record a recognized attribute before parsing its operands.
    fn note_attribute_name(&self, f: &mut AttrFlags, a: crate::c5::attr::Attr) {
        use crate::c5::attr::Attr;
        match a {
            Attr::Packed => f.packed = true,
            Attr::Unused => f.maybe_unused = true,
            Attr::Noreturn => f.noreturn = true,
            Attr::ReturnsTwice => f.returns_twice = true,
            Attr::ThreadLocal => f.thread_local = true,
            Attr::Dllexport => f.dllexport = true,
            Attr::Dllimport => f.dllimport = Some(self.site()),
            Attr::Aligned => f.aligned = true,
            // `constructor(N)` / `destructor(N)` run before `main` / after it
            // returns.
            Attr::Constructor => f.constructor = true,
            Attr::Destructor => f.destructor = true,
            // Recorded so the inliner can warn when it cannot honor it.
            Attr::AlwaysInline => f.always_inline = true,
            Attr::Noinline => f.noinline = true,
            // GNU89 inline linkage for this function whatever the unit's model.
            Attr::GnuInline => f.gnu_inline = true,
            // No prologue or epilogue: the body is the function's machine code.
            Attr::Naked => f.naked = true,
            Attr::Weak => f.weak = true,
            // A weak reference on Darwin; ignored on other object formats.
            Attr::WeakImport => {
                f.weak |=
                    self.target.binary_format() == crate::badc_codegen::target::BinaryFormat::MachO
            }
            Attr::Selectany => f.selectany = true,
            Attr::Used => f.used = true,
            Attr::NoInstrumentFunction => f.no_instrument_function = true,
            Attr::NoStackProtector => f.no_stack_protector = true,
            // The automatic object opts out of `-ftrivial-auto-var-init`.
            Attr::Uninitialized => f.uninitialized = true,
            Attr::DesignatedInit => f.designated_init = true,
            Attr::TransparentUnion => f.transparent_union = true,
            // The x86-64 calling conventions, ignored on other targets, which
            // the Linux `__efiapi` spelling relies on.
            Attr::MsAbi => f.ms_abi = true,
            Attr::SysvAbi => f.sysv_abi = true,
            Attr::Aarch64SvePcs => f.aarch64_sve_pcs = true,
            // Read with their operands by the caller.
            Attr::VectorSize
            | Attr::Mode
            | Attr::Cleanup
            | Attr::Section
            | Attr::Alias
            | Attr::Visibility
            | Attr::PatchableFunctionEntry
            | Attr::NoSanitize
            | Attr::CallDiagnostic
            | Attr::Nonnull
            | Attr::ReturnsNonnull
            | Attr::AddressSpace
            | Attr::Deprecated
            | Attr::Availability
            | Attr::Unavailable
            | Attr::ImportModule
            | Attr::ImportName
            | Attr::ExportName
            | Attr::Fallthrough
            | Attr::Accepted => {}
        }
    }

    /// True when the cursor is at an attribute-specifier: a GNU/MSVC
    /// keyword (`__attribute__`, `__declspec`, `_Alignas`) or a C23
    /// `[[` sequence (6.7.13). `[[` is unambiguous -- no C99 declarator
    /// or expression begins with two adjacent `[` -- so peeking one byte
    /// past the current `[` suffices.
    pub(super) fn at_attribute_specifier(&self) -> bool {
        self.lex.tk == Token::Attribute
            || (self.lex.tk == Token::Brak && self.lex.peek_after_whitespace(b'['))
    }

    /// Consume the declaration's attribute specifiers and report `packed`.
    pub(super) fn skip_attribute_specifiers(&mut self) -> Result<bool, C5Error> {
        self.parse_attribute_specifiers(None)
    }

    /// At a block item or statement, record the statement attributes too.
    pub(super) fn parse_attribute_specifiers(
        &mut self,
        stmt: Option<&mut StmtAttrs>,
    ) -> Result<bool, C5Error> {
        if !self.at_attribute_specifier() {
            return Ok(false);
        }
        // Attribute arguments parse with the expression and type-name
        // machinery, which resets the declared-type carriers on entry;
        // detach them so the attribute leaves the declarator's type
        // untouched (`typeof("") d __attribute__((aligned(sizeof(T))))`
        // keeps its array type).
        let carriers = self.pending.take_decl_type_carriers();
        let r = self.skip_attribute_specifiers_inner(stmt);
        self.pending.restore_decl_type_carriers(carriers);
        r
    }

    fn bracket_attribute(
        &mut self,
    ) -> Result<Option<(&'static str, crate::c5::attr::Attr)>, C5Error> {
        let identifier = |c: &Self| {
            let i = c.lex.curr_id_idx;
            if c.symbols.get(i).is_some_and(|s| s.token == c.lex.tk.raw()) {
                Ok(i)
            } else {
                Err(c.compile_err(Code::SYNTAX, "attribute name expected"))
            }
        };
        let at = self.site();
        let first = identifier(self)?;
        let (prefix, id) = if self.lex.peek_after_whitespace(b':') {
            self.next()?;
            self.consume(b':', "`::` expected after attribute prefix")?;
            self.consume(b':', "`::` expected after attribute prefix")?;
            (Some(first), identifier(self)?)
        } else {
            (None, first)
        };
        let name = &self.symbols[id].name;
        let prefix = prefix.map(|i| self.symbols[i].name.as_str());
        let item = crate::c5::attr::bracket_attribute(prefix, name, self.target);
        if item.is_none() {
            let text = match prefix {
                Some(p) => format!("unknown attribute `{p}::{name}` ignored"),
                None => format!("unknown attribute `{name}` ignored"),
            };
            self.warn_at(Code::ATTRIBUTES, at, text);
        }
        Ok(item)
    }

    /// One attribute of a `__attribute__((...))` or `[[...]]` list, at its
    /// name: its effect on the declaration and the operands this parser
    /// models. Another attribute's operands are left to the caller, which
    /// skips them as a balanced run.
    fn parse_attribute_item(
        &mut self,
        bracketed: bool,
        attrs: &mut AttrFlags,
        stmt: Option<&mut StmtAttrs>,
        align: &mut i64,
        vector_size: &mut i64,
        init_priority: &mut Option<u32>,
    ) -> Result<(), C5Error> {
        use crate::c5::attr::{Attr, attribute};
        let item = if bracketed {
            self.bracket_attribute()?
        } else if self.lex.tk == Token::Id {
            attribute(&self.symbols[self.lex.curr_id_idx].name)
        } else if self.lex.tk == Token::Noreturn {
            // <stdnoreturn.h> expands `noreturn` to the keyword.
            Some(("noreturn", Attr::Noreturn))
        } else {
            None
        };
        let mut seen = AttrFlags::default();
        if let Some((name, attr)) = item {
            self.note_attribute_name(&mut seen, attr);
            attrs.merge_names(&seen);
            if let Some(stmt) = stmt {
                stmt.push((name, attr, self.site()));
            }
        }
        let named = item.map(|(_, attr)| attr);
        let is_vector_size = named == Some(Attr::VectorSize);
        let is_mode = named == Some(Attr::Mode);
        let is_cleanup = named == Some(Attr::Cleanup);
        let is_section = named == Some(Attr::Section);
        let is_alias = named == Some(Attr::Alias);
        let is_visibility = named == Some(Attr::Visibility);
        let is_patchable_entry = named == Some(Attr::PatchableFunctionEntry);
        let is_address_space = named == Some(Attr::AddressSpace);
        let is_deprecated = named == Some(Attr::Deprecated);
        let is_availability = named == Some(Attr::Availability);
        let is_unavailable = named == Some(Attr::Unavailable);
        let wasm_str_attr = match named {
            Some(Attr::ImportModule) => Some("import_module"),
            Some(Attr::ImportName) => Some("import_name"),
            Some(Attr::ExportName) => Some("export_name"),
            _ => None,
        };
        // Where `nonnull` / `returns_nonnull` is written, which
        // a sanitizer report's note names.
        let nonnull_at = matches!(named, Some(Attr::Nonnull | Attr::ReturnsNonnull)).then(|| {
            let (line, column) = self.lex.position();
            (self.intern_source_file() as u32, line, column)
        });
        let call_diagnostic = (named == Some(Attr::CallDiagnostic))
            .then(|| self.symbols[self.lex.curr_id_idx].name.trim_matches('_') == "error");
        self.next()?;
        if seen.aligned {
            if self.lex.tk == '(' {
                self.next()?;
                let n = self.parse_constant_int()?;
                *align = (*align).max(n);
                if self.lex.tk != ')' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`)` expected after `aligned` operand")
                    );
                }
                self.next()?;
            } else {
                // Bare `aligned`: the target's largest
                // alignment, `__BIGGEST_ALIGNMENT__`.
                *align = (*align).max(self.biggest_align);
            }
        } else if seen.constructor || seen.destructor {
            attrs.constructor |= seen.constructor;
            attrs.destructor |= seen.destructor;
            *init_priority = self.parse_init_priority(*init_priority)?;
        } else if named == Some(Attr::NoSanitize) && self.lex.tk == '(' {
            self.next()?;
            loop {
                let list = self.parse_attribute_string_operand("no_sanitize")?;
                attrs.no_shadow_call_stack |= list.split(',').any(|s| s == "shadow-call-stack");
                if self.lex.tk != ',' {
                    break;
                }
                self.next()?;
            }
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "`)` expected after `no_sanitize`"));
            }
            self.next()?;
        } else if is_vector_size && self.lex.tk == '(' {
            // `vector_size(N)`: the declared type becomes a
            // vector N bytes wide. Captured here; the base-type
            // parse rebuilds the element type into the vector.
            self.next()?;
            *vector_size = self.parse_constant_int()?;
            if self.lex.tk != ')' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`)` expected after `vector_size` operand")
                );
            }
            self.next()?;
        } else if is_mode && self.lex.tk == '(' {
            // `mode(M)`: the declared type becomes the
            // integer or floating type of machine mode `M`.
            self.next()?; // `(`
            self.pending.attrs.mode = Some(self.parse_machine_mode()?);
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "`)` expected after `mode` operand"));
            }
            self.next()?;
        } else if is_availability && self.lex.tk == '(' {
            self.parse_availability()?;
        } else if is_unavailable {
            let mut why = alloc::string::String::new();
            if self.lex.tk == '(' {
                self.next()?;
                why = self.parse_attribute_string_operand("unavailable")?;
                if self.lex.tk != ')' {
                    let text = "`)` expected after `unavailable` operand";
                    return Err(self.compile_err(Code::SYNTAX, text));
                }
                self.next()?;
            }
            self.note_disuse(Disuse {
                unavailable: true,
                message: why.into(),
            });
        } else if is_deprecated {
            let mut message = alloc::string::String::new();
            if self.lex.tk == '(' {
                self.next()?;
                message = self.parse_attribute_string_operand("deprecated")?;
                if self.lex.tk != ')' {
                    let text = "`)` expected after `deprecated` operand";
                    return Err(self.compile_err(Code::SYNTAX, text));
                }
                self.next()?;
            }
            self.note_disuse(Disuse {
                unavailable: false,
                message: message.into(),
            });
        } else if is_section && self.lex.tk == '(' {
            // `section("name")`: place the declared symbol's
            // bytes in the named object section.
            self.next()?; // `(`
            let name = self.parse_attribute_string_operand("section")?;
            let name = self.section_operand(name)?;
            self.pending.attrs.section = Some(name);
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "`)` expected after `section` operand"));
            }
            self.next()?;
        } else if let Some(attr_name) = wasm_str_attr
            && self.lex.tk == '('
        {
            self.next()?; // `(`
            let val = self.parse_attribute_string_operand(attr_name)?;
            match named {
                Some(Attr::ImportModule) => self.pending.attrs.import_module = Some(val),
                Some(Attr::ImportName) => self.pending.attrs.import_name = Some(val),
                Some(Attr::ExportName) => self.pending.attrs.export_name = Some(val),
                _ => {}
            }
            if self.lex.tk != ')' {
                return Err(self.compile_err(
                    Code::SYNTAX,
                    format!("`)` expected after `{attr_name}` operand"),
                ));
            }
            self.next()?;
        } else if let Some(error) = call_diagnostic
            && self.lex.tk == '('
        {
            // `error("message")` / `warning("message")`.
            self.next()?; // `(`
            let what = if error { "error" } else { "warning" };
            let message = self.parse_attribute_string_operand(what)?;
            self.pending.attrs.call_diagnostic = Some((error, message));
            if self.lex.tk != ')' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`)` expected after the attribute's message")
                );
            }
            self.next()?;
        } else if let Some(at) = nonnull_at {
            if named == Some(Attr::ReturnsNonnull) {
                self.pending.attrs.returns_nonnull.get_or_insert(at);
            } else if self.lex.tk == '(' {
                // `nonnull(N, ...)`: the 1-based parameters;
                // an empty list is the bare form.
                self.next()?;
                if self.lex.tk == ')' {
                    self.pending.attrs.nonnull.push((0, at));
                }
                while self.lex.tk != ')' {
                    let n = self.parse_constant_int()?;
                    if n < 1 || n > u32::MAX as i64 {
                        return Err(self.compile_err(
                            Code::INVALID_DECLARATION,
                            "`nonnull` operand is not a parameter number",
                        ));
                    }
                    self.pending.attrs.nonnull.push((n as u32, at));
                    if self.lex.tk != ',' {
                        break;
                    }
                    self.next()?;
                }
                if self.lex.tk != ')' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`)` expected after `nonnull` operands")
                    );
                }
                self.next()?;
            } else {
                // Bare: every pointer parameter.
                self.pending.attrs.nonnull.push((0, at));
            }
        } else if is_patchable_entry && self.lex.tk == '(' {
            // `patchable_function_entry(N[, M])`: this
            // function's NOP area, overriding the option's.
            self.next()?; // `(`
            let n = self.parse_constant_int()?;
            let m = if self.lex.tk == ',' {
                self.next()?;
                self.parse_constant_int()?
            } else {
                0
            };
            if n < 0 || m < 0 || m > n || n > u32::MAX as i64 {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "`patchable_function_entry` takes N >= M >= 0",
                ));
            }
            self.pending.attrs.patchable_entry = Some((n as u32, m as u32));
            if self.lex.tk != ')' {
                return Err(self.compile_err(
                    Code::SYNTAX,
                    "`)` expected after `patchable_function_entry` operands",
                ));
            }
            self.next()?;
        } else if is_alias && self.lex.tk == '(' {
            // `alias("target")`: the declared name is an
            // additional symbol for `target`, which must be
            // defined in this unit.
            self.next()?; // `(`
            let name = self.parse_attribute_string_operand("alias")?;
            self.pending.attrs.alias = Some(name);
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "`)` expected after `alias` operand"));
            }
            self.next()?;
        } else if is_visibility && self.lex.tk == '(' {
            // `visibility("hidden"|"internal"|"protected"
            // |"default")`, overriding an enclosing
            // `#pragma GCC visibility` extent.
            self.next()?; // `(`
            let vis = self.parse_attribute_string_operand("visibility")?;
            let Some(vis) = crate::badc_codegen::program::SymVisibility::from_gcc_name(&vis) else {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!(
                        "`visibility` operand `{vis}` is not one of \
                         default, hidden, protected or internal"
                    ),
                ));
            };
            self.pending.attrs.visibility = Some(vis);
            if self.lex.tk != ')' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`)` expected after `visibility` operand")
                );
            }
            self.next()?;
        } else if is_cleanup && self.lex.tk == '(' {
            // `cleanup(fn)`: name the function to call with
            // the variable's address at scope exit. The operand
            // is an identifier already in scope.
            self.next()?; // `(`
            if self.lex.tk != Token::Id {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "`cleanup` operand must be a function name",
                ));
            }
            self.pending.attrs.cleanup = Some(self.lex.curr_id_idx);
            self.next()?; // function name
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "`)` expected after `cleanup` operand"));
            }
            self.next()?;
        } else if is_address_space && self.lex.tk == '(' {
            self.next()?; // `(`
            let n = self.parse_constant_int()?;
            if n < 0 || n > u32::MAX as i64 {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "`address_space` operand must be a non-negative 32-bit integer",
                ));
            }
            self.pending.attrs.addr_space = Some(n as u32);
            if self.lex.tk != ')' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`)` expected after `address_space` operand")
                );
            }
            self.next()?;
        }
        Ok(())
    }

    fn skip_attribute_specifiers_inner(
        &mut self,
        mut stmt: Option<&mut StmtAttrs>,
    ) -> Result<bool, C5Error> {
        let mut attrs = AttrFlags::default();
        let mut align: i64 = 0;
        let mut alignas_align: i64 = 0;
        let mut vector_size: i64 = 0;
        let mut init_priority: Option<u32> = None;
        loop {
            if self.lex.tk == Token::Attribute {
                // `__attribute__((...))`, `__declspec(...)`,
                // `_Alignas(...)`. Consume the balanced parenthesised
                // payload, recording the `packed` attribute.
                let is_alignas = self.symbols[self.lex.curr_id_idx].name == "_Alignas";
                // The GNU attribute list sits inside the second `(` and is
                // comma-separated; `__declspec` modifiers are not.
                let list_depth = if self.symbols[self.lex.curr_id_idx].name == "__declspec" {
                    -1
                } else {
                    2
                };
                self.next()?;
                if self.lex.tk != '(' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`(` expected after attribute specifier")
                    );
                }
                // C11 6.7.5 `_Alignas(constant-expression)` and
                // `_Alignas(type-name)`, the latter equivalent to
                // `_Alignas(_Alignof(type-name))`.
                if is_alignas {
                    self.next()?; // (
                    if self.lex_is_type_start() {
                        let ty = self.parse_type_name_base()?;
                        let ty = self.consume_abstract_pointer(ty)?.ty;
                        alignas_align = alignas_align.max(self.align_of_type(ty) as i64);
                        align = align.max(alignas_align);
                        if self.lex.tk != ')' {
                            return Err(self
                                .compile_err(Code::SYNTAX, "`)` expected after `_Alignas` type"));
                        }
                        self.next()?;
                    } else {
                        // C11 6.7.5: any constant expression, not only a
                        // literal (`_Alignas(sizeof(long))`).
                        let n = self.parse_constant_int()?;
                        alignas_align = alignas_align.max(n);
                        align = align.max(n);
                        if self.lex.tk != ')' {
                            return Err(self.compile_err(
                                Code::SYNTAX,
                                "`)` expected after `_Alignas` operand",
                            ));
                        }
                        self.next()?;
                    }
                    continue;
                }
                // TODO: parse the arguments of an attribute this loop does not
                // model; they are skipped as a balanced run, unchecked.
                let mut depth = 0i32;
                let mut listed = false;
                loop {
                    if self.lex.tk == '(' {
                        depth += 1;
                        self.next()?;
                    } else if self.lex.tk == ')' {
                        depth -= 1;
                        self.next()?;
                        if depth == 0 {
                            break;
                        }
                    } else if self.lex.tk == 0 {
                        return Err(
                            self.compile_err(Code::SYNTAX, "unterminated attribute specifier")
                        );
                    } else if depth == list_depth && self.lex.tk == ',' {
                        listed = false;
                        self.next()?;
                    } else if depth > list_depth.max(1) {
                        // An operand of an attribute the item did not read.
                        self.next()?;
                    } else {
                        if depth == list_depth {
                            if listed {
                                return Err(self.attribute_separator_error(")"));
                            }
                            listed = true;
                        }
                        self.parse_attribute_item(
                            false,
                            &mut attrs,
                            stmt.as_deref_mut(),
                            &mut align,
                            &mut vector_size,
                            &mut init_priority,
                        )?;
                    }
                }
            } else if self.lex.tk == Token::Brak && self.lex.peek_after_whitespace(b'[') {
                // C23 6.7.13 `[[ ... ]]` attribute. The opening `[[` and
                // closing `]]` are each two bracket tokens; argument
                // lists use balanced parentheses, so a `]` closes only at
                // paren depth zero.
                self.next()?; // first `[`
                self.next()?; // second `[`
                let mut depth = 0i32;
                let mut listed = false;
                loop {
                    if self.lex.tk == '(' {
                        depth += 1;
                        self.next()?;
                    } else if self.lex.tk == ')' {
                        depth -= 1;
                        self.next()?;
                    } else if depth == 0 && self.lex.tk == ',' {
                        listed = false;
                        self.next()?;
                    } else if self.lex.tk == ']' && depth == 0 {
                        self.next()?; // first `]`
                        if self.lex.tk != ']' {
                            return Err(
                                self.compile_err(Code::SYNTAX, "`]]` expected to close attribute")
                            );
                        }
                        self.next()?; // second `]`
                        break;
                    } else if self.lex.tk == 0 {
                        return Err(self.compile_err(Code::SYNTAX, "unterminated `[[` attribute"));
                    } else if depth > 0 {
                        // An operand of an attribute the item did not read.
                        self.next()?;
                    } else {
                        if listed {
                            return Err(self.attribute_separator_error("]]"));
                        }
                        listed = true;
                        self.parse_attribute_item(
                            true,
                            &mut attrs,
                            stmt.as_deref_mut(),
                            &mut align,
                            &mut vector_size,
                            &mut init_priority,
                        )?;
                    }
                }
            } else {
                break;
            }
        }
        if attrs.maybe_unused {
            self.pending.attrs.maybe_unused = true;
        }
        if attrs.thread_local {
            self.pending.attrs.thread_local = true;
        }
        if attrs.noreturn {
            self.pending.attrs.noreturn = true;
        }
        if attrs.returns_twice {
            self.pending.attrs.returns_twice = true;
        }
        if attrs.dllexport {
            self.pending.attrs.dllexport = true;
        }
        self.pending.attrs.dllimport = self.pending.attrs.dllimport.or(attrs.dllimport);
        if align > 0 {
            self.pending.attrs.align = self.pending.attrs.align.max(align);
        }
        if alignas_align > 0 {
            self.pending.attrs.alignas = self.pending.attrs.alignas.max(alignas_align);
        }
        if attrs.packed {
            self.pending.attrs.packed = true;
        }
        if attrs.transparent_union {
            self.pending.attrs.transparent_union = true;
        }
        if attrs.designated_init {
            self.pending.attrs.designated_init = true;
        }
        if vector_size > 0 {
            self.pending.attrs.vector_size = vector_size;
        }
        if attrs.constructor {
            self.pending.attrs.constructor = true;
        }
        if attrs.destructor {
            self.pending.attrs.destructor = true;
        }
        if attrs.always_inline {
            // A mandatory inline request implies `inline` for the
            // inliner; it is not the `inline` specifier, so the linkage
            // model does not see it.
            self.pending.attrs.is_inline = true;
            self.pending.attrs.is_always_inline = true;
        }
        if attrs.noinline {
            self.pending.attrs.is_noinline = true;
        }
        if attrs.gnu_inline {
            self.pending.attrs.is_gnu_inline = true;
        }
        if attrs.naked {
            self.pending.attrs.is_naked = true;
        }
        if attrs.no_instrument_function {
            self.pending.attrs.no_instrument = true;
        }
        if attrs.no_stack_protector {
            self.pending.attrs.no_stack_protector = true;
        }
        self.pending.attrs.no_shadow_call_stack |= attrs.no_shadow_call_stack;
        if let Some(p) = init_priority {
            self.pending.attrs.init_priority = Some(p);
        }
        if attrs.weak {
            self.pending.attrs.weak = true;
        }
        if attrs.selectany {
            self.pending.attrs.selectany = true;
        }
        if attrs.used {
            self.pending.attrs.used = true;
        }
        if attrs.uninitialized {
            self.pending.attrs.uninitialized = true;
        }
        // `ms_abi` / `sysv_abi` name the declared function's (or
        // function pointer's) calling convention. Both are inert off
        // x86_64.
        for (on, conv) in [
            (attrs.ms_abi, CallConv::Ms),
            (attrs.sysv_abi, CallConv::SysV),
        ] {
            if on {
                let own = self.target.abi_row(conv) == self.target;
                let conv = Some(if own { CallConv::Target } else { conv });
                self.pending.attrs.call_conv = self.add_conv(self.pending.attrs.call_conv, conv)?;
            }
        }
        // `aarch64_sve_pcs` is inert off AArch64.
        if attrs.aarch64_sve_pcs && self.target.is_aarch64() {
            let conv = Some(CallConv::Sve);
            self.pending.attrs.call_conv = self.add_conv(self.pending.attrs.call_conv, conv)?;
        }
        Ok(attrs.packed)
    }

    /// A token after a complete attribute that is neither `,` nor `close`.
    fn attribute_separator_error(&self, close: &str) -> C5Error {
        self.compile_err(
            Code::SYNTAX,
            format!(
                "expected `,` or `{close}` after attribute (got {})",
                super::super::token::describe(self.lex.tk)
            ),
        )
    }

    /// Parse the string-literal operand of an attribute whose payload
    /// is `("...")`. The current token is the opening `"`; on return
    /// the cursor is at the token after the literal. Adjacent literals
    /// concatenate (C99 5.1.1.2 phase 6).
    pub(super) fn parse_attribute_string_operand(
        &mut self,
        attr: &str,
    ) -> Result<alloc::string::String, C5Error> {
        if self.lex.tk != '"' {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("`{attr}` operand must be a string literal"),
            ));
        }
        let start = self.lex.ival as usize;
        self.next()?;
        while self.lex.tk == '"' {
            self.next()?;
        }
        let mut bytes = self.data[start..].to_vec();
        self.truncate_data(start);
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        Ok(alloc::string::String::from_utf8_lossy(&bytes).into_owned())
    }

    /// A `section` operand as the target reads it: on Mach-O, one with a
    /// comma is a section specifier, kept in one spelling.
    fn section_operand(
        &self,
        name: alloc::string::String,
    ) -> Result<alloc::string::String, C5Error> {
        use crate::badc_codegen::target::BinaryFormat;
        if self.target.binary_format() != BinaryFormat::MachO || !name.contains(',') {
            return Ok(name);
        }
        let spec = crate::badc_codegen::mach_o_name::MachOSection::parse(&name).map_err(|why| {
            let text = format!(
                "argument to `section` is not valid for this target: \
                 mach-o section specifier {why}"
            );
            self.compile_err(Code::INVALID_DECLARATION, text)
        })?;
        spec.elf_form(false)
            .map_err(|text| self.compile_err(Code::UNSUPPORTED, text))?;
        Ok(spec.to_string())
    }

    /// Parse the operand of `__attribute__((mode(M)))` and return the
    /// mode's `(byte width, is floating)`. The operand is an identifier, the
    /// mode name with or without the `__M__` spelling. An unrecognized name
    /// is an error -- a silently dropped mode would change the layout of
    /// every aggregate holding the type.
    fn parse_machine_mode(&mut self) -> Result<(u8, bool), C5Error> {
        if self.lex.tk != Token::Id {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "`mode` operand must be a machine mode name",
            ));
        }
        let raw = self.symbols[self.lex.curr_id_idx].name.clone();
        let name = raw.trim_matches('_');
        // Integer modes are named by byte width; the aliases follow the
        // target's data model (LP64 / LLP64 both make `word` and
        // `pointer` 8 bytes on the supported targets).
        let spec = match name {
            "QI" | "byte" => Some((1u8, false)),
            "HI" => Some((2, false)),
            "SI" => Some((4, false)),
            "DI" | "word" | "pointer" | "unwind_word" => Some((8, false)),
            "TI" => Some((16, false)),
            "SF" => Some((4, true)),
            "DF" => Some((8, true)),
            _ => None,
        };
        let Some(spec) = spec else {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("unknown machine mode `{raw}`"),
            ));
        };
        self.next()?;
        Ok(spec)
    }

    /// Parse the optional `(N)` priority argument of a
    /// `constructor` / `destructor` attribute. The current token is
    /// the attribute name's successor; `(` opens the priority, absent
    /// leaves `prev` unchanged (the bare form). GNU reserves 0-100 for
    /// the implementation but does not reject them; the value rides
    /// into the `.init_array.NNNNN` section ordering.
    fn parse_init_priority(&mut self, prev: Option<u32>) -> Result<Option<u32>, C5Error> {
        if self.lex.tk != '(' {
            return Ok(prev);
        }
        self.next()?; // (
        let n = self.parse_constant_int()?;
        if self.lex.tk != ')' {
            return Err(self.compile_err(
                Code::SYNTAX,
                "`)` expected after constructor/destructor priority",
            ));
        }
        self.next()?;
        if !(0..=65535).contains(&n) {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "constructor/destructor priority out of range 0..65535",
            ));
        }
        Ok(Some(n as u32))
    }

    /// Parse a scalar base-type keyword (`int` / `char` / `void` /
    /// `float` / `double`) given the modifiers already collected in
    /// `m`, consuming the keyword. Returns `None` without consuming
    /// when the current token is not one of these. Sets the
    /// `base_was_void` side channel the function-declaration path reads.
    /// C99 6.7.2.
    pub(super) fn parse_scalar_base_specifier(
        &mut self,
        m: &IntModifiers,
    ) -> Result<Option<i64>, C5Error> {
        let bt = if self.lex.tk == Token::Int {
            self.next()?;
            m.int_base()
        } else if self.lex.tk == Token::Char {
            self.next()?;
            m.char_tag(self.lex.char_signed)
        } else if self.lex.tk == Token::Void {
            self.next()?;
            // `void` rides the `unsigned char` representation plus
            // `VOID_BIT` (see `types::void_ty`); `base_was_void` feeds
            // the function-decl path's `returns_void`.
            self.pending.base_was_void = true;
            crate::badc_codegen::types::void_ty()
        } else if self.lex.tk == Token::Float {
            self.next()?;
            Ty::Float as i64
        } else if self.lex.tk == Token::Double {
            self.next()?;
            // `long double` is the `double` band with `LONG_DOUBLE_BIT`.
            if m.saw_long() {
                long_double_ty()
            } else {
                Ty::Double as i64
            }
        } else {
            return Ok(None);
        };
        Ok(Some(bt))
    }

    /// The type-tag qualifier bits contributed by the current
    /// `Token::TypeQual`: C17 6.7.3 qualifiers and named address spaces.
    /// Calling-convention decorations contribute no qualifier bits.
    /// Qualifier identity lives on the interned keyword symbol; the
    /// caller consumes the token.
    pub(super) fn lex_qualifier_bits(&self) -> i64 {
        if self.lex.tk != Token::TypeQual {
            return 0;
        }
        match self.symbols[self.lex.curr_id_idx].name.as_str() {
            "volatile" | "__volatile" | "__volatile__" => VOLATILE_BIT,
            "const" | "__const" | "__const__" => CONST_BIT,
            "restrict" | "__restrict" | "__restrict__" => types::RESTRICT_BIT,
            "_Atomic" => crate::badc_codegen::types::ATOMIC_BIT,
            "__seg_gs" => SEG_GS_BIT,
            "__seg_fs" => SEG_FS_BIT,
            "__ptr32" => crate::badc_codegen::types::PTR32_SPACE,
            _ => 0,
        }
    }

    /// The pointer qualifier at the cursor applied to `ty`, the token
    /// consumed. `uptr` carries a `__uptr` the same pointer took: a 32-bit
    /// pointer widens by sign extension here, so a zero-extended one is
    /// refused. TODO: `__uptr` 32-bit pointers.
    pub(super) fn apply_pointer_qualifier(
        &mut self,
        ty: i64,
        uptr: &mut bool,
    ) -> Result<i64, C5Error> {
        *uptr |= self.symbols[self.lex.curr_id_idx].name == "__uptr";
        let ty = self.quals.apply_qual_bits(ty, self.lex_qualifier_bits());
        self.record_atomic_type(ty);
        if *uptr && crate::badc_codegen::types::is_ptr32_ty(ty) {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "a zero-extended (`__uptr`) `__ptr32` pointer is not supported",
            ));
        }
        self.next()?;
        Ok(ty)
    }

    /// C: `__ptr32` follows the `*` of the pointer it narrows.
    pub(super) fn check_ptr32_placement(&self, ty: i64) -> Result<(), C5Error> {
        match crate::badc_codegen::types::ptr32_misplaced(ty) {
            Some(text) => Err(self.compile_err(Code::INVALID_DECLARATION, text)),
            None => Ok(()),
        }
    }

    /// True when the current token is the `register` storage class.
    pub(super) fn lex_is_register_storage(&self) -> bool {
        self.lex.tk == Token::FuncSpec && self.symbols[self.lex.curr_id_idx].name == "register"
    }

    /// True when the current token is the `const` type qualifier.
    pub(super) fn lex_is_const_qual(&self) -> bool {
        self.lex.tk == Token::TypeQual
            && matches!(
                self.symbols[self.lex.curr_id_idx].name.as_str(),
                "const" | "__const" | "__const__"
            )
    }

    /// Record a pending `__attribute__((address_space(N)))` from the base
    /// specifiers at `base_ty`'s pointer depth for `take_base_spelling`;
    /// address space 0 is the generic one and records nothing.
    pub(super) fn adopt_base_addr_space(&mut self, base_ty: i64) {
        if let Some(n) = self.pending.attrs.addr_space.take() {
            self.pending.spell_base_addr_space = if n != 0 {
                (n, types::ptr_depth_of(base_ty) as u8)
            } else {
                (0, 0)
            };
        }
    }

    /// Snapshot the base type's spelling and clear the carriers. A
    /// declaration context calls this twice: once before its leading
    /// specifiers, discarding whatever a nested parse left behind, and
    /// once the moment the base type is complete. The second call has
    /// to precede the declarator, which can nest a parse of its own
    /// (an inner parameter list, a `sizeof` in an array bound).
    pub(super) fn take_base_spelling(&mut self) -> crate::badc_codegen::symbol::DeclSpelling {
        let (addr_space, addr_space_level) =
            core::mem::take(&mut self.pending.spell_base_addr_space);
        crate::badc_codegen::symbol::DeclSpelling {
            typedef: self.pending.spell_base_typedef.take(),
            base_const: core::mem::take(&mut self.pending.spell_base_const),
            base_restrict: core::mem::take(&mut self.pending.spell_base_restrict),
            outer_const: false,
            outer_restrict: false,
            addr_space,
            addr_space_level,
        }
    }

    /// Complete a [`Self::take_base_spelling`] snapshot with the
    /// qualifiers the declarator just parsed onto its outermost
    /// derivation.
    pub(super) fn decl_spelling(
        &self,
        base: crate::badc_codegen::symbol::DeclSpelling,
    ) -> crate::badc_codegen::symbol::DeclSpelling {
        let (addr_space, addr_space_level) = if self.pending.declarator_addr_space.0 != 0 {
            self.pending.declarator_addr_space
        } else {
            (base.addr_space, base.addr_space_level)
        };
        crate::badc_codegen::symbol::DeclSpelling {
            outer_const: self.pending.declarator_outer_const,
            outer_restrict: self.pending.declarator_outer_restrict,
            addr_space,
            addr_space_level,
            ..base
        }
    }

    /// True when the current token is an MSVC calling-convention keyword,
    /// which lexes as a qualifier with no effect on the type.
    pub(super) fn lex_is_calling_convention(&self) -> bool {
        self.lex.tk == Token::TypeQual
            && matches!(
                self.symbols[self.lex.curr_id_idx].name.as_str(),
                "__cdecl"
                    | "__stdcall"
                    | "__fastcall"
                    | "__thiscall"
                    | "__vectorcall"
                    | "_cdecl"
                    | "_stdcall"
                    | "_fastcall"
            )
    }

    /// True when the current token is the `restrict` type qualifier
    /// (C99 6.7.3). It constrains aliasing, which badc does not act
    /// on; the spelling is recorded for debug info.
    pub(super) fn lex_is_restrict_qual(&self) -> bool {
        self.lex.tk == Token::TypeQual
            && matches!(
                self.symbols[self.lex.curr_id_idx].name.as_str(),
                "restrict" | "__restrict" | "__restrict__"
            )
    }

    /// Fold a multi-dim typedef alias's dimension list onto the bound
    /// symbol, mirroring what a literal `T x[A][B]` declarator records.
    /// Callers gate on the same condition as the element-count fold
    /// (`typedef_base_array_size` consumed, declarator added no `*`s
    /// and no brackets of its own).
    pub(super) fn apply_typedef_array_dims(&mut self, idx: usize) {
        if self.pending.typedef_base_array_dims.len() >= 2 {
            let dims = self.pending.typedef_base_array_dims.clone();
            self.symbols[idx].inner_array_size = dims[1];
            self.symbols[idx].array_dims = dims;
        }
    }

    /// Parse a C base type (modifiers + keyword) and return its `ty`
    /// encoding. Most callers also expect the bare-`void` side channel
    /// (`pending.base_was_void`) and the typedef fn-pointer-lineage side
    /// channel (`pending.fn_ptr_indirection`) to be (re)set; this helper
    /// sets both as appropriate.
    ///
    /// Examples of input shapes accepted:
    ///   * `int`, `unsigned int`, `signed long long`, `short`
    ///   * `char`, `signed char`, `unsigned char`
    ///   * `void`
    ///   * `float`, `double`, `long double`
    ///   * `enum [Tag] [{ ... }]` (treated as plain `int`)
    ///   * `struct Tag`, `union Tag`, `struct Tag { ... }`,
    ///     `struct { ... }` (anonymous)
    ///   * a typedef name bound earlier in the translation unit
    pub(super) fn parse_decl_base_type(&mut self) -> Result<i64, C5Error> {
        self.parse_decl_specifiers(None)
    }

    /// C99 6.7 declaration specifiers: type specifiers, type qualifiers,
    /// function specifiers and -- for a declaration context -- storage-class
    /// specifiers, in any order (6.7.1p1, 6.7.2p2). Returns the base type.
    ///
    /// `storage` collects the storage-class and linkage keywords for the
    /// contexts that own them. A type-name context passes none: there a
    /// storage-class keyword ends the specifier run. Specifiers that name
    /// no type give the implicit `int` (C99 6.7.2p2), recorded in
    /// `pending.base_implicit_int` for the declaration to report; with no
    /// specifier at all outside a declaration, a type is expected.
    pub(super) fn parse_decl_specifiers(
        &mut self,
        mut storage: Option<&mut DeclStorage>,
    ) -> Result<i64, C5Error> {
        self.reset_base_type_carriers();
        let mut m = IntModifiers::default();
        let mut qual_bits: i64 = 0;
        let mut atomic_base: Option<i64> = None;
        let mut saw_specifier = false;
        loop {
            // C23 6.7.13 `[[...]]` and the GNU / MSVC attribute keywords may
            // lead the declaration specifiers.
            if self.at_attribute_specifier() {
                self.skip_attribute_specifiers()?;
                self.adopt_declspec_thread_local(storage.as_deref_mut());
                continue;
            }
            if self.consume_storage_class(storage.as_deref_mut())? {
                continue;
            }
            if !is_decl_modifier(self.lex.tk) {
                break;
            }
            saw_specifier = true;
            // C11 6.7.2.4 `_Atomic ( type-name )` names the type; the
            // `_Atomic` qualifier below qualifies the base type.
            if let Some(inner) = self.try_parse_atomic_type_specifier()? {
                atomic_base = Some(inner);
                continue;
            }
            self.note_decl_specifier_flags();
            if !self.try_consume_int_modifier(&mut m)? {
                self.note_base_qualifier(&mut qual_bits);
                self.next()?;
            }
        }

        let base_tok = self.lex.tk;
        let mut enum_tag = None;
        let mut implicit_int = false;
        let mut bt = if let Some(inner) = atomic_base {
            inner
        } else if self.lex.tk == Token::Typeof {
            // `typeof` / `__typeof__` (C23 6.7.2.5) takes its type from a
            // parenthesized type-name or unevaluated expression operand, so
            // the int modifiers collected above do not apply.
            self.parse_typeof_specifier()?
        } else if self.lex.tk == Token::AutoType {
            // `__auto_type`: the initializer supplies the type.
            self.parse_auto_type_specifier()?
        } else if let Some(scalar) = self.parse_scalar_base_specifier(&m)? {
            scalar
        } else if self.lex.tk == Token::Enum {
            // `enum [Tag] [{ ... }]` is `int`, or the packed underlying type
            // for `enum __attribute__((packed))`; the shared parse_enum_decl
            // captures the tag + body for DWARF.
            let at = self.zig_site();
            let (ty, tag) = self.parse_enum_decl()?;
            self.zig_note_tag(ty, at);
            enum_tag = tag;
            ty
        } else if self.lex.tk == Token::Struct || self.lex.tk == Token::Union {
            let at = self.zig_site();
            let ty = self.parse_aggregate_base_type()?;
            self.zig_note_tag(ty, at);
            ty
        } else if self.is_lex_int128_spelling() {
            // GNU C `__int128` / `__int128_t` / `__uint128_t` (and, through the
            // modifier soup, `unsigned __int128`): a 16-byte integer type,
            // modeled as a 16-byte aggregate for layout / sizeof / copy.
            let tag = self.lex_int128_tag(m.saw_unsigned);
            self.zig_spell_implicit_typedef(tag);
            self.next()?;
            tag
        } else if let Some(row) = self.lex_va_list() {
            // GNU C `__builtin_va_list`: the target's `va_list`
            // representation, usable with no header.
            let tag = self.builtin_va_list_tag(row);
            self.zig_spell_implicit_typedef(tag);
            self.next()?;
            tag
        } else if let Some(sve) = self.lex_sve_type() {
            let tag = self.sve_type_tag(sve);
            self.next()?;
            tag
        } else if !m.saw_int_mod && self.is_lex_typedef_name() {
            // C99 6.7.2p2 forbids combining a typedef-name with
            // `unsigned` / `short` / `long` / `signed`, so once an int
            // modifier is seen the identifier here is the declarator name (a
            // redeclaration), not a second type specifier.
            let (ty, tag) = self.typedef_name_base_type()?;
            enum_tag = tag;
            ty
        } else if m.saw_int_mod {
            // Bare `unsigned x;` / `long x;` / `long long x;` / `short x;`
            // -- the implicit-int rule for int-modifier-only declarations.
            m.int_base()
        } else if storage.is_some() || saw_specifier {
            implicit_int = true;
            self.implicit_int_base_type()?
        } else {
            return Err(self.compile_err(Code::SYNTAX, "type expected"));
        };

        // Trailing specifiers: C99 6.7.2p2 admits the specifier multiset in
        // any order, so `int long`, `int unsigned`, `char unsigned`,
        // `double long` re-derive the base tag from the folded modifiers.
        // A non-scalar base (typedef, struct, enum) has no valid
        // int-modifier combination; the tokens are consumed as before.
        let (saw_int_mod, trailing_quals) =
            self.consume_trailing_decl_modifiers(&mut m, storage)?;
        qual_bits |= trailing_quals;
        if saw_int_mod {
            if base_tok == Token::Int {
                bt = m.int_base();
            } else if base_tok == Token::Char {
                bt = m.char_tag(self.lex.char_signed);
            } else if base_tok == Token::Double && m.saw_long() {
                bt = as_long_double(bt);
            } else if m.saw_unsigned && self.is_int128_ty(bt) {
                // Trailing modifier form `__int128 unsigned`.
                bt = unsigned_ty(bt);
            }
        }

        // `__attribute__((vector_size(N)))` rebuilds the base type into a
        // vector of N bytes before qualifiers apply.
        bt = self.apply_pending_type_attributes(bt)?;
        self.adopt_base_addr_space(bt);
        // Written after the base type is complete, so a nested parse inside
        // it (a parameter list in an aggregate body) leaves nothing behind.
        self.pending.base_enum_tag = enum_tag;
        self.pending.base_implicit_int = implicit_int;

        self.check_atomic_base(qual_bits, bt)?;
        let ty = self.quals.apply_qual_bits(bt, qual_bits);
        self.record_atomic_type(ty);
        Ok(ty)
    }

    /// Clear the side channels one base-type parse writes, so a previous
    /// declaration's carrier cannot reach this one's declarators. A cast,
    /// `sizeof` operand or parameter list parses a base type of its own and
    /// leaves the carriers set for a following declarator otherwise.
    fn reset_base_type_carriers(&mut self) {
        self.pending.base_was_void = false;
        self.pending.base_is_function_type = false;
        self.pending.base_enum_tag = None;
        self.pending.clear_base_array();
        self.pending.type_align = 0;
        self.pending.fn_ptr_type = None;
    }

    /// Consume a storage-class or linkage keyword into `storage`. Returns
    /// false, consuming nothing, for any other token and for the type-name
    /// contexts that pass no accumulator.
    fn consume_storage_class(
        &mut self,
        storage: Option<&mut DeclStorage>,
    ) -> Result<bool, C5Error> {
        let Some(s) = storage else {
            return Ok(false);
        };
        if self.lex.tk == Token::Static {
            s.is_static = true;
        } else if self.lex.tk == Token::Extern {
            s.is_extern = true;
        } else if self.lex.tk == Token::ThreadLocal {
            s.is_thread_local = true;
        } else if self.lex.tk == Token::Typedef {
            s.is_typedef = true;
        } else if self.lex.tk == Token::Constexpr {
            s.is_constexpr = true;
        } else {
            return Ok(false);
        }
        self.next()?;
        Ok(true)
    }

    /// `__declspec(thread)` among the declaration specifiers is the MSVC
    /// spelling of `_Thread_local`.
    fn adopt_declspec_thread_local(&mut self, storage: Option<&mut DeclStorage>) {
        if !core::mem::take(&mut self.pending.attrs.thread_local) {
            return;
        }
        if let Some(s) = storage {
            s.is_thread_local = true;
        }
    }

    /// Record the function specifiers and the `register` storage class the
    /// current token names (C99 6.7.1, 6.7.4). The token itself is consumed
    /// by the caller's modifier run.
    fn note_decl_specifier_flags(&mut self) {
        if self.lex.tk == Token::Inline || self.lex.tk == Token::ForceInline {
            self.pending.attrs.is_inline = true;
            self.pending.attrs.saw_inline_specifier = true;
            if self.lex.tk == Token::ForceInline {
                self.pending.attrs.is_always_inline = true;
            }
        }
        if self.lex.tk == Token::Noreturn {
            self.pending.attrs.noreturn = true;
        }
        if self.lex_is_register_storage() {
            self.pending.saw_register_storage = true;
        }
    }

    /// Fold the current type qualifier into the base type's qualifier bits
    /// and the spelling carriers: `volatile` qualifies the tag (C99 6.7.3),
    /// `const` is recorded out of band for value folding, `restrict` for
    /// debug info.
    fn note_base_qualifier(&mut self, qual_bits: &mut i64) {
        *qual_bits |= self.lex_qualifier_bits();
        self.pending.base_is_const |= self.lex_is_const_qual();
        self.pending.spell_base_restrict |= self.lex_is_restrict_qual();
        self.pending.spell_base_const |= self.lex_is_const_qual();
    }

    /// C89 6.5.2 implicit int: a declaration with no type specifier declares
    /// `int`. An identifier in type-specifier position is the declarator
    /// only when a declarator punctuator follows it; any other shape is a
    /// type name that does not resolve, and is reported as one rather than
    /// silently accepted as `int`. TODO: a name followed by an `asm` label
    /// or an attribute reads as an unknown type name.
    pub(super) fn implicit_int_base_type(&mut self) -> Result<i64, C5Error> {
        if self.lex.tk == Token::Id
            && !b"(;,=)[:"
                .iter()
                .any(|&c| self.lex.peek_after_whitespace(c))
        {
            let name = self.symbols[self.lex.curr_id_idx].name.clone();
            return Err(self.compile_err(
                Code::UNDECLARED_IDENTIFIER,
                format!("unknown type name `{name}`"),
            ));
        }
        Ok(Ty::Int as i64)
    }

    /// C99 6.7.2p2: a declaration or type name without a type specifier
    /// takes `int`, an error by default.
    pub(super) fn report_implicit_int(
        &mut self,
        what: ImplicitInt,
        at: crate::badc_codegen::diag::Site,
    ) -> Result<(), C5Error> {
        let name = |c: &Self, idx: usize| c.symbols[idx].name.clone();
        let text = match what {
            ImplicitInt::Declarator(usize::MAX) => "type defaults to `int` in type name".into(),
            ImplicitInt::Declarator(idx) => {
                format!(
                    "type defaults to `int` in declaration of `{}`",
                    name(self, idx)
                )
            }
            ImplicitInt::Return => "return type defaults to `int`".into(),
            ImplicitInt::UndeclaredParameter(idx) => {
                format!("type of `{}` defaults to `int`", name(self, idx))
            }
        };
        self.report_at(Code::IMPLICIT_INT, at, text)
    }

    /// The base type of a type name (C99 6.7.6), reporting an implicit `int`.
    pub(super) fn parse_type_name_base(&mut self) -> Result<i64, C5Error> {
        let at = self.site();
        let ty = self.parse_decl_base_type()?;
        if core::mem::take(&mut self.pending.base_implicit_int) {
            self.report_implicit_int(ImplicitInt::Declarator(usize::MAX), at)?;
        }
        Ok(ty)
    }

    /// The type that the typedef-name `idx` stands for. One that lowers the
    /// alignment has it in its tag, for the accesses through pointers to it.
    fn typedef_type(&self, idx: usize) -> i64 {
        let (ty, align) = (self.symbols[idx].type_, self.symbols[idx].type_align);
        if align <= 0 || self.symbols[idx].is_function_type {
            return ty;
        }
        let ty = self.quals.naturally_aligned(ty);
        match (align as usize) < self.align_of_type(ty) {
            true => self.quals.with_lowered_align(ty, align as u32),
            false => ty,
        }
    }

    /// Resolve the typedef-name at the cursor to its aliased type and seed
    /// the carriers a declarator through the alias reads: the spelling for
    /// debug info, the calling convention, the fn-pointer lineage and
    /// prototype, the array dimensions (C99 6.7.7p3) and the type alignment.
    /// Consumes the identifier.
    pub(super) fn typedef_name_base_type(&mut self) -> Result<(i64, Option<u32>), C5Error> {
        let idx = self.lex.curr_id_idx;
        if let Some(m) = self.symbols[idx].binding.deprecated.clone() {
            let name = self.symbols[idx].name.clone();
            self.note_deprecated_type(&name, &m, self.site());
        }
        let enum_tag = self.symbols[idx].incomplete_enum_tag;
        let aliased = self.typedef_type(idx);
        // The alias resolves to its underlying type here, so the spelling
        // would otherwise be lost; DWARF 4 5.3 names it with a
        // DW_TAG_typedef DIE.
        self.pending.spell_base_typedef = Some(idx as u32);
        let typedef_sp = self.symbols[idx].binding.decl_spelling;
        if typedef_sp.addr_space != 0 && self.pending.spell_base_addr_space.0 == 0 {
            self.pending.spell_base_addr_space =
                (typedef_sp.addr_space, typedef_sp.addr_space_level);
        }
        let typedef_fpi = self.symbols[idx].fn_ptr_indirection;
        if typedef_fpi > 0 {
            self.pending.fn_ptr_indirection = Some(typedef_fpi);
            self.pending.fn_ptr_ret_indirection = self.symbols[idx].fn_ptr_ret_indirection;
            self.pending.base_is_function_type = self.symbols[idx].is_function_type;
            // The function type the alias leads to, its convention included,
            // is that of what a declarator through the alias leads to.
            self.pending.fn_ptr_type = Some(self.symbols[idx].fn_type.clone());
        }
        // `(VOID)` in parameter position is the no-parameter idiom.
        if self.symbols[idx].is_void_typedef {
            self.pending.base_was_void = true;
        }
        // C99 6.7.7p3: `typedef long jmp_buf[64]; jmp_buf b;` binds `b` as
        // `long b[64]`. Non-zero covers a fixed dimension and the `-1`
        // deferred-array marker (`typedef T X[]`); a parameter of the latter
        // still decays to a pointer to the element (6.7.5.3p7).
        let typedef_array = self.symbols[idx].array_size;
        if typedef_array != 0 {
            let dims = self.symbols[idx].array_dims.clone();
            let zero_len = self.symbols[idx].is_zero_len_array;
            self.pending.set_base_array(typedef_array, dims, zero_len);
        }
        // A GNU `aligned(N)` on the alias sets the boundary a struct field /
        // object / `__alignof__` through it honors.
        let typedef_align = self.symbols[idx].type_align;
        if typedef_align > 0 {
            self.pending.type_align = typedef_align;
        }
        self.next()?;
        Ok((aliased, enum_tag))
    }

    /// Consume the specifiers that may trail the base-type keyword: int
    /// modifiers fold into `m` (the caller re-derives the base tag),
    /// qualifier bits are returned for the caller to fold into the type, and
    /// the storage-class, function-specifier and `const` spellings set the
    /// same state as in leading position.
    pub(super) fn consume_trailing_decl_modifiers(
        &mut self,
        m: &mut IntModifiers,
        mut storage: Option<&mut DeclStorage>,
    ) -> Result<(bool, i64), C5Error> {
        let mut saw_int_mod = false;
        let mut qual_bits = 0i64;
        loop {
            if self.at_attribute_specifier() {
                self.skip_attribute_specifiers()?;
                self.adopt_declspec_thread_local(storage.as_deref_mut());
                continue;
            }
            if self.consume_storage_class(storage.as_deref_mut())? {
                continue;
            }
            if !is_decl_modifier(self.lex.tk) {
                break;
            }
            self.note_decl_specifier_flags();
            if self.try_consume_int_modifier(m)? {
                saw_int_mod = true;
                continue;
            }
            self.note_base_qualifier(&mut qual_bits);
            self.next()?;
        }
        Ok((saw_int_mod, qual_bits))
    }
}

/// The number of SIMD register `name` with one of the `prefixes`, up to
/// `last`.
fn simd_number(name: &str, prefixes: &[&str], last: u8) -> Option<u8> {
    let digits = prefixes.iter().find_map(|p| name.strip_prefix(p))?;
    let plain = !digits.is_empty() && (digits == "0" || !digits.starts_with('0'));
    digits.parse().ok().filter(|&i| plain && i <= last)
}
