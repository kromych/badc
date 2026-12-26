//! Function-parameter declarator parser.
//!
//! `parse_function_params` lives here because it's a self-contained
//! 130-line parser for the `(arg1, arg2, ...)` paren list of a
//! function declarator. Three parameter shapes are accepted:
//!   * named scalar / struct / pointer (`int foo`)
//!   * unnamed (prototype) (`int` / `int *`) -- the body, if any,
//!     can't refer to the parameter
//!   * function-pointer (`int (*cb)(int)`) -- routed through
//!     `parse_declarator`'s fp-decl path
//! Plus `(void)` for the C "no parameters" sigil and `...` for the
//! variadic suffix.
//!
//! Lives next to `compiler/mod.rs` because the cluster only grew
//! to its current size as the c5 dialect expanded to cover the
//! full set of C declarator shapes -- splitting it out keeps the
//! param-parser's handful of edge cases (the `void` lookahead,
//! the unnamed-prototype detection, the `[N]` decay rule, the
//! abstract-declarator usize::MAX path, the duplicate-parameter
//! check) in one self-contained place.

use crate::badc_codegen::diag::Code;
use alloc::vec::Vec;

use super::super::token::Token;
use super::Compiler;
use super::decl_base::ImplicitInt;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::Ty;

/// Bundle returned from `parse_function_params` -- keeps the per-param
/// symbol indices (needed by the function-body binding step) together
/// with the declared types and the variadic flag (needed by the type
/// checker at every call site).
#[derive(Debug)]
pub(super) struct ParsedParams {
    pub(super) indices: Vec<usize>,
    pub(super) types: Vec<i64>,
    pub(super) is_variadic: bool,
    pub(super) form: ParamForm,
    /// Positions declared through an enum tag that had no definition yet.
    pub(super) enum_tags: Vec<(usize, u32)>,
    /// `FnParams::fn_types`: the parameters that lead to a function.
    pub(super) fn_types: Vec<(usize, crate::badc_codegen::symbol::FnType, i64)>,
    /// The array size expressions of the parameters, in declaration order.
    pub(super) sizes: Vec<ParamSize>,
    /// The tags the list declared; a definition's block continues their scope.
    pub(super) tags: Vec<(alloc::string::String, usize)>,
    /// The enumeration constants the list declared, `(symbol, type,
    /// value, enumeration)`; a definition's block continues their scope too.
    pub(super) enumerators: Vec<(usize, i64, i64, Option<u32>)>,
    /// The `-Wstrict-prototypes` record of a list that declares no
    /// prototype.
    pub(super) unprototyped: Option<u32>,
    /// The last named parameter was declared `register`, which C99
    /// 7.15.1.4p4 makes `va_start` on it undefined.
    pub(super) last_register: bool,
    /// Each parameter's name and the typedef it was spelled through.
    pub(super) spelled: Vec<super::zig_record::ParamSpelling>,
}

/// A parameter's array size expression, which a definition evaluates on
/// entry (C99 6.9.1p10) although the adjusted parameter is a pointer
/// (6.7.5.3p7): where it is written, and the identifiers it names that
/// were not parameters there.
#[derive(Clone)]
pub(super) struct ParamSize {
    pub(super) at: crate::c5::lexer::LexerSnapshot,
    pub(super) outer_names: Vec<usize>,
    /// The bound of the array the parameter points to, which makes it
    /// variably modified (C99 6.7.5.2): its type takes the byte count the
    /// evaluation stores.
    pub(super) vm: Option<VmParam>,
}

/// A variably modified parameter: its symbol, the type below the bounds of
/// the array it points to, those bounds (outermost first, `None` for one
/// evaluated on entry), where each variable bound after the first is
/// written, and the pointer levels above that array.
#[derive(Clone)]
pub(super) struct VmParam {
    pub(super) sym: usize,
    pub(super) base: i64,
    pub(super) dims: Vec<Option<i64>>,
    pub(super) more: Vec<crate::c5::lexer::LexerSnapshot>,
    pub(super) levels: i64,
}

impl core::fmt::Debug for ParamSize {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ParamSize")
            .field("outer_names", &self.outer_names)
            .finish_non_exhaustive()
    }
}

impl ParsedParams {
    /// The types as declared, each with the incomplete enum tag it named.
    pub(super) fn spelled(&self) -> Vec<super::redeclaration::Spelled> {
        let tag = |pos: usize| {
            self.enum_tags
                .iter()
                .find(|(p, _)| *p == pos)
                .map(|&(_, t)| t)
        };
        let spell = |(pos, &ty): (usize, &i64)| super::redeclaration::Spelled {
            ty,
            enum_tag: tag(pos),
        };
        self.types.iter().enumerate().map(spell).collect()
    }

    /// The parameter information the list gives its function type.
    pub(super) fn fn_params(&self) -> crate::badc_codegen::symbol::FnParams {
        crate::badc_codegen::symbol::FnParams {
            types: self.types.clone(),
            variadic: self.is_variadic,
            prototyped: self.form == ParamForm::Prototype,
            enum_tags: self.enum_tags.clone(),
            fn_types: self.fn_types.clone(),
        }
    }

    /// The list of a declarator whose function type a typedef or `typeof`
    /// names: that type's.
    pub(super) fn of_type(p: crate::badc_codegen::symbol::FnParams) -> Self {
        ParsedParams {
            indices: Vec::new(),
            form: if p.prototyped {
                ParamForm::Prototype
            } else {
                ParamForm::Empty
            },
            types: p.types,
            is_variadic: p.variadic,
            enum_tags: p.enum_tags,
            fn_types: p.fn_types,
            sizes: Vec::new(),
            tags: Vec::new(),
            enumerators: Vec::new(),
            unprototyped: None,
            last_register: false,
            spelled: Vec::new(),
        }
    }

    /// Record the tag position `pos` was declared through, if any.
    pub(super) fn note_enum_tag(&mut self, pos: usize, tag: Option<u32>) {
        self.enum_tags.retain(|(p, _)| *p != pos);
        self.enum_tags.extend(tag.map(|t| (pos, t)));
    }

    /// Record the function type parameter `pos` leads to, if any.
    pub(super) fn note_fn_type(
        &mut self,
        pos: usize,
        f: Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) {
        self.fn_types.retain(|(p, ..)| *p != pos);
        self.fn_types.extend(f.map(|(f, d)| (pos, f, d)));
    }
}

/// A parameter's function-pointer carriers: indirection, return lineage and
/// the function type it leads to.
type ParamFnCarriers = (i64, i64, Option<crate::badc_codegen::symbol::FnType>);

/// The function type a parameter with `carriers` leads to and the pointer
/// levels above it; an adjusted array adds one (C99 6.7.5.3p7).
pub(super) fn param_fn_type(
    (depth, _, f): ParamFnCarriers,
    adjusted: bool,
) -> Option<(crate::badc_codegen::symbol::FnType, i64)> {
    (depth > 0).then(|| (f.unwrap_or_default(), depth + i64::from(adjusted)))
}

/// How a function declarator specified its parameters (C99 6.7.5.3p14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ParamForm {
    /// `T ()`: no parameter information, or no parameters in a definition.
    Empty,
    /// A parameter type list, `(void)` included.
    Prototype,
    /// An identifier list, typed by the declarations that follow it (6.9.1p6).
    IdentifierList,
}

impl Compiler {
    /// Drain the function-pointer base carriers a parameter's type parse
    /// seeded. Every parameter shape must consume them: a carrier that
    /// survives the parameter list (an unnamed `fn_t` parameter has no
    /// declarator to bind it) leaks into the next declaration -- e.g. the
    /// first field of a following struct definition would record a phantom
    /// function-pointer prototype.
    pub(super) fn take_param_fn_ptr_carriers(&mut self) -> Result<ParamFnCarriers, C5Error> {
        let f = self.take_decl_fn_type()?;
        let indirection = self.pending.fn_ptr_indirection.take().unwrap_or(0);
        let ret_indirection = core::mem::take(&mut self.pending.fn_ptr_ret_indirection);
        self.pending.base_is_function_type = false;
        Ok((indirection, ret_indirection, f))
    }

    /// Park the parameter of `params` named like the function `fn_idx`, so
    /// the declarator's reads and writes of the function reach the function
    /// ([`crate::badc_codegen::symbol::Symbol::parked_param`]).
    pub(super) fn park_self_named_param(&mut self, fn_idx: usize, params: &ParsedParams) {
        let s = &mut self.symbols[fn_idx];
        if params.indices.contains(&fn_idx) && !s.parked_param {
            Self::swap_parked_param(s);
        }
    }

    /// Bring a parameter [`Self::park_self_named_param`] parked back into
    /// scope.
    pub(super) fn unpark_param(&mut self, idx: usize) {
        let s = &mut self.symbols[idx];
        if s.parked_param {
            Self::swap_parked_param(s);
        }
    }

    /// A parameter's attributes describe that parameter, not the declarator
    /// the list belongs to, so the enclosing ones are detached across the
    /// list the way the other declarator carriers are.
    /// Open the scope of the ordinary identifiers a parameter list or an
    /// old-style declaration list declares, its enumeration constants.
    pub(super) fn open_param_list_scope(&mut self) {
        self.block_scopes.push(Vec::new());
        self.param_list_scopes += 1;
    }

    /// Close [`Self::open_param_list_scope`]'s scope, returning the
    /// enumeration constants it declared as `(symbol, type, value,
    /// enumeration)`.
    pub(super) fn close_param_list_scope(&mut self) -> Vec<(usize, i64, i64, Option<u32>)> {
        self.param_list_scopes -= 1;
        let mut enumerators = Vec::new();
        for b in self
            .block_scopes
            .pop()
            .unwrap_or_default()
            .into_iter()
            .rev()
        {
            let s = &self.symbols[b.idx];
            if s.class == Token::Num as i64 {
                enumerators.push((b.idx, s.type_, s.val, s.enumeration));
            }
            self.restore_block_shadow(b);
        }
        enumerators.reverse();
        enumerators
    }

    pub(super) fn parse_function_params(&mut self) -> Result<ParsedParams, C5Error> {
        let outer_attrs = core::mem::take(&mut self.pending.attrs);
        // The enclosing declarator's function-pointer carriers and function
        // types, which each parameter's own declarator starts afresh.
        let p = &mut self.pending;
        let outer = (
            p.fn_ptr_indirection.take(),
            core::mem::take(&mut p.fn_ptr_ret_indirection),
            p.fn_ptr_type.take(),
            p.group_conv.take(),
            core::mem::take(&mut p.base_is_function_type),
        );
        let outer_chain = core::mem::take(&mut p.fn_ret_chain);
        let outer_levels = core::mem::take(&mut p.fn_chain_levels);
        let outer_arrays = core::mem::take(&mut p.fn_chain_array_levels);
        let outer_base_levels = core::mem::take(&mut p.fn_base_levels);
        let outer_taken = p.base_array_taken;
        let outer_own = core::mem::take(&mut p.fn_own_sig);
        let outer_base = p.fn_decl_base.take();
        let outer_restrict = core::mem::take(&mut p.declarator_outer_restrict);
        let array_quals = core::mem::take(&mut p.param_array_quals);
        // The shape the enclosing declarator's name had before it, which
        // that name's binding restores; the parameters record their own.
        let outer_prior = p.declarator_prior_shape.take();
        let outer_sizes = core::mem::take(&mut self.param_sizes);
        let outer_nonnull = core::mem::take(&mut self.param_nonnull);
        let at = self.site();
        self.tag_scopes.push();
        self.open_param_list_scope();
        let mut r = self.parse_function_params_inner();
        if let Ok(params) = &r
            && self.zig.is_some()
        {
            self.zig_note_proto(params.fn_params(), &params.spelled);
        }
        if let Ok(params) = &mut r
            && params.form != ParamForm::Prototype
            && self.in_user_source()
        {
            params.unprototyped = Some(self.note_unprototyped_list(at));
        }
        let enumerators = self.close_param_list_scope();
        let tags = self.tag_scopes.pop();
        for (name, id) in &tags {
            // cl gives a tag a parameter list declares the enclosing scope
            // (its warning C4115) instead of the list's own (C17 6.2.1p4).
            if self.msvc {
                if self.tag_scopes.find_in_current(name).is_none() {
                    self.tag_scopes.bind(name, *id);
                }
                continue;
            }
            if !self.structs[*id].is_anonymous {
                let keyword = self.structs[*id].keyword();
                let text = alloc::format!(
                    "`{keyword} {name}` declared inside parameter list will not be visible \
                     outside of this definition or declaration"
                );
                self.warn_at(Code::VISIBILITY, self.site(), text);
            }
        }
        let sizes = core::mem::replace(&mut self.param_sizes, outer_sizes);
        if let Ok(params) = &mut r {
            params.sizes = sizes;
            params.tags = tags;
            params.enumerators = enumerators;
        }
        let p = &mut self.pending;
        p.declarator_prior_shape = outer_prior;
        p.attrs = outer_attrs;
        // The parameters declared `nonnull` themselves, as the function's
        // `nonnull` names them.
        let nonnull = core::mem::replace(&mut self.param_nonnull, outer_nonnull);
        self.pending.attrs.nonnull.extend(nonnull);
        let p = &mut self.pending;
        (
            p.fn_ptr_indirection,
            p.fn_ptr_ret_indirection,
            p.fn_ptr_type,
            p.group_conv,
            p.base_is_function_type,
        ) = outer;
        p.fn_ret_chain = outer_chain;
        p.fn_chain_levels = outer_levels;
        p.fn_chain_array_levels = outer_arrays;
        p.fn_base_levels = outer_base_levels;
        p.base_array_taken = outer_taken;
        p.fn_own_sig = outer_own;
        p.fn_decl_base = outer_base;
        p.declarator_outer_restrict = outer_restrict;
        p.param_array_quals = array_quals;
        r
    }

    /// Record a parameter list that declares no prototype (C99 6.7.5.3p14)
    /// for gcc's `-Wstrict-prototypes`, reported with the declaration unless
    /// a cast's type name or a definition takes it back.
    fn note_unprototyped_list(&mut self, at: crate::badc_codegen::diag::Site) -> u32 {
        let id = self.unprototyped_lists.last().map_or(0, |&(id, ..)| id + 1);
        self.unprototyped_lists
            .push((id, self.lex.file.clone(), at));
        id
    }

    /// A definition's own list: reported at the definition, and only when
    /// no earlier declaration gave the function a prototype.
    pub(super) fn claim_unprototyped_list(&mut self, params: &ParsedParams) {
        if let Some(id) = params.unprototyped {
            self.unprototyped_lists.retain(|&(i, ..)| i != id);
        }
    }

    pub(super) fn report_unprototyped_lists(&mut self) {
        for (_, file, at) in core::mem::take(&mut self.unprototyped_lists) {
            let text = alloc::string::String::from("function declaration is not a prototype");
            self.warn_at_file(Code::STRICT_PROTOTYPES, &file, at, text);
        }
    }

    fn parse_function_params_inner(&mut self) -> Result<ParsedParams, C5Error> {
        let mut args = Vec::new();
        let mut types = Vec::new();
        let mut enum_tags = Vec::new();
        let mut fn_types = Vec::new();
        let mut spelled = Vec::new();
        let mut is_variadic = false;
        // Each parameter's `register` is its own; the declaration around
        // the list keeps the one it saw.
        let outer_register = core::mem::take(&mut self.pending.saw_register_storage);
        let mut last_register = false;
        // An empty list declares no prototype before C23, and from C23 on
        // the prototype `(void)` declares; a list is an identifier list until
        // a parameter spells a type.
        let mut form = match self.lex.tk == ')' {
            true if self.std.prototypes_only() => ParamForm::Prototype,
            true => ParamForm::Empty,
            false => ParamForm::IdentifierList,
        };
        // `(void)` -- C's "no parameters" sigil. With `void` now
        // its own lexeme (`Token::Void`), the early-match below
        // unambiguously fires only for the void-sigil shape; an
        // unnamed `char` parameter (`int f(char)`) flows through
        // the regular declarator path instead of being silently
        // dropped as a "no params" decl, which the prior
        // `Token::Char` + peek-`)` check did mistakenly.
        if self.lex.tk == Token::Void && self.lex.peek_after_whitespace(b')') {
            self.next()?; // consume `void`
            form = ParamForm::Prototype;
            // tk is now `)`; the outer loop sees it and exits.
        }
        while self.lex.tk != ')' {
            if self.lex.tk == ',' {
                return Err(self.parameter_expected());
            }
            // `...` ends the typed-parameter list and marks the function
            // variadic. Anything after is a syntax error.
            if self.lex.tk == Token::Ellipsis {
                self.next()?;
                if self.lex.tk != ')' {
                    return Err(self.compile_err(Code::SYNTAX, "`...` must be the last parameter"));
                }
                is_variadic = true;
                form = ParamForm::Prototype;
                break;
            }
            // Consume any extern/static prefixes on parameter
            // decls. C lets you write `void f(static int n)`
            // (it's diagnosed in some compilers but legal in
            // others) and `register` belongs here too. No
            // semantic effect.
            while self.lex.tk == Token::Extern || self.lex.tk == Token::Static {
                self.next()?;
            }
            // Each parameter declares with its own attributes, leading
            // (`__attribute__((unused)) int a`) or trailing its declarator.
            self.pending.attrs = super::DeclAttrs::default();
            let _ = self.take_base_spelling();
            let param_at = self.site();
            let (base, implicit_int) = if self.lex_is_type_start() {
                form = ParamForm::Prototype;
                let base = self.parse_decl_base_type()?;
                (base, core::mem::take(&mut self.pending.base_implicit_int))
            } else {
                (Ty::Int as i64, false)
            };
            let register = core::mem::take(&mut self.pending.saw_register_storage);
            let base_spelling = self.take_base_spelling();
            let base_enum_tag = self.pending.base_enum_tag.take();
            // `(void)` via a typedef alias. The early check above
            // matches only the bare `void` keyword; aliases reach
            // here with `base_was_void` set by `parse_decl_base_type`.
            let _ = base;
            if self.pending.base_was_void && types.is_empty() && self.lex.tk == ')' {
                self.pending.base_was_void = false;
                break;
            }
            // Consume the parameter declarator. C allows three
            // shapes here:
            //   * Named:  `int foo`        -- regular declarator.
            //   * Unnamed (prototype): `int` or `int *` -- no
            //     identifier between the type and the next `,` /
            //     `)`. Common in headers; the body, if any,
            //     can't refer to the parameter.
            //   * Function-pointer:  `int (*cb)(int)` -- routed
            //     through `parse_declarator`'s fp-decl path.
            // Detect unnamed by counting `*` markers and then
            // peeking for `,` or `)`.
            let mut ty = base;
            let mut leading_ptr_count = 0;
            let mut leading_outer_restrict = false;
            while self.lex.tk == Token::MulOp {
                self.next()?;
                ty = self.ptr_level(ty);
                leading_ptr_count += 1;
                leading_outer_restrict = false;
                let mut uptr = false;
                while self.lex.tk == Token::TypeQual {
                    leading_outer_restrict |= self.lex_is_restrict_qual();
                    ty = self.apply_pointer_qualifier(ty, &mut uptr)?;
                }
            }
            // `A *p` for an array typedef `A` is a pointer to the array
            // (C99 6.7.7p3 + 6.7.6.1); rebuild the flat tag into the
            // aggregate-backed form, mirroring `parse_declarator`'s
            // leading-`*` epilogue (this loop consumed the `*`s, so the
            // declarator below never sees them). The array is then the
            // pointee, so the declarator's own derivations do not apply to
            // it. An unspecified bound points to the incomplete array.
            if leading_ptr_count > 0 && self.pending.typedef_base_array_size != 0 {
                ty = self.ptr_to_array_typedef_ty(base, ty, leading_ptr_count);
                self.pending.clear_base_array();
            }
            // A function-TYPE typedef base pre-decays to a function
            // pointer; the first `*` forms that pointer-to-function (C99
            // 6.2.7) rather than adding a level, mirroring
            // `parse_declarator`'s epilogue. Later `*`s add normally.
            let absorb_fn_type_ptr = self.pending.base_is_function_type && leading_ptr_count > 0;
            if absorb_fn_type_ptr {
                self.pending.base_is_function_type = false;
                ty = self
                    .quals
                    .absorb_function_level(ty, crate::badc_codegen::types::ptr_depth_of(base));
            }
            // A parameter that is a pointer to a function-pointer typedef
            // base (`write_fn *p`) gains one fn-pointer
            // indirection level per leading `*`, matching the general
            // declarator path. Without it the fn-pointer decay no-op
            // (`*fp == fp`) misfires on `*p`, landing the load/store one
            // level too shallow (at the pointer's own slot).
            if leading_ptr_count > 0
                && let Some(fpi) = self.pending.fn_ptr_indirection
            {
                let added = if absorb_fn_type_ptr {
                    leading_ptr_count - 1
                } else {
                    leading_ptr_count
                };
                self.pending.fn_ptr_indirection = Some(fpi + added);
            }
            // An unnamed parameter, possibly of array type (`int [][3]`,
            // `char [16]`). Per C99 6.7.5.3p7 a parameter declared with an
            // array type is adjusted to a pointer to its element type, which
            // a typedef whose alias is an array spells as well (`typedef i64
            // gf[16]; void f(gf);` -- the parameter is `i64 *`). The alias's
            // bounds are the inner ones (C99 6.7.7p3); a pointer-to-array
            // (`gf *`) absorbed them above.
            if self.lex.tk == ',' || self.lex.tk == ')' || self.lex.tk == Token::Brak {
                let mut dims = self.parse_unnamed_param_bounds()?;
                if dims.contains(&super::VLA_ARRAY_SIZE) {
                    // The adjusted parameter points to a row of unspecified size.
                    let variable: Vec<bool> = dims[1..]
                        .iter()
                        .map(|&d| d == super::VLA_ARRAY_SIZE)
                        .collect();
                    let row = self.unspecified_vla_type(ty, &dims[1..], &variable)?;
                    ty = self.ptr_level(row);
                    let carriers = self.take_param_fn_ptr_carriers()?;
                    if let Some((f, depth)) = param_fn_type(carriers, true) {
                        fn_types.push((types.len(), f, depth));
                    }
                    if implicit_int {
                        self.report_implicit_int(ImplicitInt::Declarator(usize::MAX), param_at)?;
                    }
                    self.ty = ty;
                    enum_tags.extend(base_enum_tag.map(|t| (types.len(), t)));
                    types.push(ty);
                    spelled.push(unnamed_param(base_spelling, leading_outer_restrict));
                    if !self.parameter_separator()? {
                        break;
                    }
                    continue;
                }
                self.require_complete_elements(ty, &dims)?;
                if self.pending.typedef_base_array_size != 0 {
                    if !dims.is_empty() && self.typedef_base_incomplete() {
                        return Err(self.unknown_size_element_err());
                    }
                    dims.extend(self.typedef_base_dims());
                }
                if !dims.is_empty() {
                    ty = self.array_value_ty(ty, &dims);
                }
                // An unnamed parameter binds no symbol to receive the
                // fn-pointer carriers its base (a fn-pointer typedef) seeded.
                let carriers = self.take_param_fn_ptr_carriers()?;
                let adjusted = !dims.is_empty();
                if let Some((f, depth)) = param_fn_type(carriers, adjusted) {
                    fn_types.push((types.len(), f, depth));
                }
                if implicit_int {
                    self.report_implicit_int(ImplicitInt::Declarator(usize::MAX), param_at)?;
                }
                self.ty = ty;
                enum_tags.extend(base_enum_tag.map(|t| (types.len(), t)));
                types.push(ty);
                spelled.push(unnamed_param(base_spelling, leading_outer_restrict));
                if !self.parameter_separator()? {
                    break;
                }
                continue;
            }

            // Function-pointer parameter or named scalar/struct
            // parameter -- delegate to parse_declarator, which
            // handles `(*name)(args)` plus any [N] suffix. The
            // outer `ty` already absorbed the leading `*`s, so
            // pass it as the base. parse_declarator returns
            // `usize::MAX` for abstract declarators (the unnamed
            // function-pointer shape `int(*)(args)` shows up in
            // callback-registering prototypes); we record the
            // type but don't bind any symbol.
            self.pending.param_decl_context = true;
            // A nested parameter list must not take the enclosing
            // declarator's name as the site of one of its parameters.
            let outer = self.pending.declarator_name_at.take();
            let parsed = self.parse_declarator(ty);
            let param_name = self.pending.declarator_name_at.take().unwrap_or(param_at);
            self.pending.declarator_name_at = outer;
            let (param_idx, mut full_ty, array_size, _) = parsed?;
            let array_quals = core::mem::take(&mut self.pending.param_array_quals);
            if full_ty == ty && array_size == 0 && leading_ptr_count > 0 {
                self.pending.declarator_outer_restrict = leading_outer_restrict;
            }
            if implicit_int {
                self.report_implicit_int(ImplicitInt::Declarator(param_idx), param_at)?;
            }
            // A parameter may carry a trailing attribute
            // (`T *op __attribute__((unused))`).
            self.skip_attribute_specifiers()?;
            let param_maybe_unused = self.pending.attrs.maybe_unused;
            let param_deprecated = self.pending.attrs.deprecated.clone();
            self.settle_deprecated(None);
            spelled.push(super::zig_record::ParamSpelling {
                sym: (param_idx != usize::MAX).then_some(param_idx as u32),
                spelling: self.decl_spelling(base_spelling),
            });
            if let Some(&(0, at)) = self.pending.attrs.nonnull.iter().find(|n| n.0 == 0) {
                self.param_nonnull.push((types.len() as u32 + 1, at));
            }
            // Per C99 6.7.5.3p7, a named array parameter is adjusted to a
            // pointer to its element type, the row of the inner bounds for
            // more than one. The same rule applies when the base type is a
            // typedef whose alias is an array and no derivation of the
            // declarator took: bounds absorb it into `array_size`, and a
            // pointer, leading (`A *p`, consumed above) or grouped
            // (`A (*p)[2]`), makes the parameter a pointer to it.
            let typedef_array = array_size == 0
                && self.pending.typedef_base_array_size != 0
                && !self.pending.base_array_taken;
            let adjusted = array_size != 0 || typedef_array;
            if adjusted {
                let dims = if typedef_array {
                    self.typedef_base_dims()
                } else if param_idx != usize::MAX {
                    self.symbols[param_idx].array_dims.clone()
                } else {
                    Vec::new()
                };
                full_ty = self.array_value_ty(full_ty, &dims);
                if array_quals != 0 {
                    full_ty = self.quals.apply_qual_bits(full_ty, array_quals);
                    self.record_atomic_type(full_ty);
                }
                // The parameter is the pointer: no bounds stay on its symbol.
                if param_idx != usize::MAX {
                    self.symbols[param_idx].inner_array_size = 0;
                    self.symbols[param_idx].array_dims = Vec::new();
                }
            }
            // Fn-pointer lineage: pick up the side-channels that
            // parse_declarator (or the typedef-of-fn-ptr base)
            // populated. Drained even if the declarator didn't
            // set anything so they don't leak into the next
            // parameter or expression.
            let carriers = self.take_param_fn_ptr_carriers()?;
            if let Some((f, depth)) = param_fn_type(carriers.clone(), adjusted) {
                fn_types.push((types.len(), f, depth));
            }
            let (fn_ptr_indirection, fn_ptr_ret_indirection, param_fn) = carriers;
            // The adjusted pointer is one more level above a function-pointer
            // element, as `fn_t *p` counts it.
            let fn_ptr_indirection =
                fn_ptr_indirection + i64::from(adjusted && fn_ptr_indirection > 0);
            self.ty = full_ty;
            // An unnamed parameter, or any parameter of a function-pointer
            // declarator's prototype, records its type without binding a
            // name: the prototype's parameter names have no linkage and a
            // name that shadows an enclosing prototype's parameter must not
            // trip the duplicate-parameter check.
            if param_idx == usize::MAX || self.pending.parsing_fn_ptr_proto {
                // The name's slot keeps the array shape of what it denotes
                // outside the prototype (C99 6.2.1p4).
                if let Some((inner, dims)) = self.take_prior_shape(param_idx) {
                    self.symbols[param_idx].inner_array_size = inner;
                    self.symbols[param_idx].array_dims = dims;
                }
                enum_tags.extend(base_enum_tag.map(|t| (types.len(), t)));
                types.push(full_ty);
                if !self.parameter_separator()? {
                    break;
                }
                continue;
            }
            // A name repeated within this parameter list is an error;
            // each earlier parameter is already bound `Loc` and its
            // index recorded in `args`. A name that merely shadows an
            // outer local -- a prototype declared inside a function
            // body, where the enclosing parameter or local carries the
            // same name (C99 6.7.6.3 puts the prototype's parameters in
            // their own scope) -- is not a duplicate; `shadow_symbol`
            // saves the outer binding and the caller restores it.
            if self.symbols[param_idx].class == Token::Loc as i64 && args.contains(&param_idx) {
                return Err(
                    self.compile_err(Code::INVALID_DECLARATION, "duplicate parameter definition")
                );
            }

            // A parameter has automatic storage, which no named address
            // space covers (pointers into one are fine: the qualifier
            // then sits on the pointee).
            if crate::badc_codegen::types::segment_of_object_ty(full_ty).is_some() {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "a named address space requires static storage",
                ));
            }
            self.shadow_symbol(param_idx);
            self.symbols[param_idx].class = Token::Loc as i64;
            self.symbols[param_idx].type_ = full_ty;
            self.symbols[param_idx].incomplete_enum_tag = base_enum_tag;
            self.symbols[param_idx].binding.decl_spelling = self.decl_spelling(base_spelling);
            self.symbols[param_idx].binding.maybe_unused = param_maybe_unused;
            self.symbols[param_idx].binding.deprecated = param_deprecated;
            self.symbols[param_idx].binding.register_storage = register;
            self.symbols[param_idx].array_size = 0;
            self.symbols[param_idx].is_zero_len_array = false;
            self.set_decl_site(param_idx, param_name);
            // Unconditional write: a regular scalar/pointer
            // parameter must not inherit a stale fn-ptr lineage
            // from a prior binding of the same name (the
            // `shadow_symbol` above saved the outer value), or
            // `*p = ...` against the rebind looks like a fn-ptr
            // decay no-op to the unary `*` handler.
            self.symbols[param_idx].fn_ptr_indirection = fn_ptr_indirection;
            self.symbols[param_idx].fn_ptr_ret_indirection = fn_ptr_ret_indirection;
            // A function-pointer parameter records the function type it
            // leads to, so a call through it converts each argument to its
            // declared type (the common callback shape) by its convention.
            self.symbols[param_idx].fn_type = param_fn
                .filter(|_| fn_ptr_indirection > 0)
                .unwrap_or_default();

            args.push(param_idx);
            last_register = register;
            enum_tags.extend(base_enum_tag.map(|t| (types.len(), t)));
            types.push(full_ty);
            if !self.parameter_separator()? {
                break;
            }
        }
        self.pending.saw_register_storage = outer_register;
        if form == ParamForm::IdentifierList && self.std.prototypes_only() {
            return Err(self.compile_err(
                Code::SYNTAX,
                "an identifier list is no parameter list from C23 on, which removed \
                 K&R function definitions; declare each parameter's type",
            ));
        }
        self.next()?;
        // A parameter whose type is an array typedef (`va_list` is
        // `__va_list_tag[1]` on System V AMD64) leaves the typedef-array
        // carrier set; it describes the parameter, not the enclosing object
        // (a function / function pointer, which cannot be an array), so clear
        // it before the enclosing declarator binds.
        self.pending.clear_base_array();
        Ok(ParsedParams {
            indices: args,
            types,
            is_variadic,
            form,
            enum_tags,
            fn_types,
            spelled,
            sizes: Vec::new(),
            tags: Vec::new(),
            enumerators: Vec::new(),
            unprototyped: None,
            last_register,
        })
    }

    /// The bounds of an unnamed parameter's array declarator (`int [][3]`),
    /// outermost first. The outermost is adjusted away (C99 6.7.5.3p7), so
    /// its contents -- `static`, qualifiers, `*` or a size of integer type
    /// -- are discarded and it reads as unspecified; an inner one is a
    /// constant.
    fn parse_unnamed_param_bounds(&mut self) -> Result<Vec<i64>, C5Error> {
        let mut dims = Vec::new();
        while self.lex.tk == Token::Brak {
            self.next()?;
            if dims.is_empty() {
                self.skip_param_array_size()?;
                dims.push(-1);
            } else if self.lex.tk == ']' {
                return Err(self.unknown_size_element_err());
            } else {
                let Some(n) = self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())?
                else {
                    // A variable bound, unspecified in a prototype (C99
                    // 6.7.5.2p4): only a definition evaluates one.
                    self.skip_param_array_size()?;
                    dims.push(super::VLA_ARRAY_SIZE);
                    self.consume(b']', "close bracket expected in array declarator")?;
                    continue;
                };
                if n < 0 {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        alloc::format!("array dimension must be positive (got {n})"),
                    ));
                }
                dims.push(n);
            }
            self.consume(b']', "close bracket expected in array declarator")?;
        }
        Ok(dims)
    }

    /// The `,` after a parameter declaration: `true` past it, `false` at
    /// the closing `)`. A declaration follows every `,` (C99 6.7.5p1).
    fn parameter_separator(&mut self) -> Result<bool, C5Error> {
        let more = self.list_separator(')', "parameter declaration")?;
        if more && (self.lex.tk == ')' || self.lex.tk == ',') {
            return Err(self.parameter_expected());
        }
        Ok(more)
    }

    fn parameter_expected(&self) -> C5Error {
        self.compile_err(
            Code::SYNTAX,
            alloc::format!(
                "parameter declaration expected (got {})",
                super::super::token::describe(self.lex.tk)
            ),
        )
    }
}

/// An unnamed parameter's spelling: its base type's, and the `restrict` of
/// its outermost pointer.
fn unnamed_param(
    base: crate::badc_codegen::symbol::DeclSpelling,
    outer_restrict: bool,
) -> super::zig_record::ParamSpelling {
    super::zig_record::ParamSpelling {
        sym: None,
        spelling: crate::badc_codegen::symbol::DeclSpelling {
            outer_restrict,
            ..base
        },
    }
}
