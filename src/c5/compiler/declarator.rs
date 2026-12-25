//! Declarator parser.
//!
//! `parse_declarator` consumes the declarator portion of a
//! declaration -- the part that comes *after* a base-type prefix
//! (`int` / `struct Foo` / a typedef-name). It handles:
//!
//!   * zero-or-more leading `*` markers (each adding one pointer
//!     level via `Ty::Ptr`) plus the qualifier-soup
//!     (`*const`, `*volatile`, `*restrict`) attached to each `*`
//!   * the function-pointer shape `RET (*Name)(args)` (and its
//!     nested / abstract variants) -- requires recursion into
//!     parse_declarator and a one-shot capture of the inner-fn's
//!     params on `pending_fn_params` for the function-returning-fp
//!     shape `void (*foo(args1))(args2)`
//!   * the abstract / unnamed declarator (`)` or `,` immediately
//!     after the type) -- returns `usize::MAX` for the symbol idx
//!   * the optional `[N]` array suffix (with the empty-bracket
//!     `[]` decay to pointer at parameter position) plus 2D
//!     `[N][M]` (flattened to `array_size = N*M` plus
//!     `inner_array_size = M` for first-index scaling)
//!
//! Used by every declaration site -- file-scope globals,
//! parameters, function-top locals, block-scoped locals -- so the
//! four near-identical loops it replaced share one definition of
//! "what counts as a valid name" and "we don't allow struct
//! values in this position."

use crate::badc_codegen::diag::Code;
use alloc::format;

use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::error::C5Error;
use crate::c5::token::is_decl_modifier;

/// One derivation an abstract declarator spells (C99 6.7.6).
pub(super) enum Derivation {
    /// A pointer, with the qualifier bits that follow its `*`.
    Pointer(i64),
    /// An array of the bound, `-1` when it is unspecified.
    Array(i64),
    /// A variable-length array whose bound this expression computes.
    RuntimeArray(super::super::ast::ExprId),
    /// A function with its parameters, when captured, and the calling
    /// convention the attributes of the group before it name.
    Function(
        Option<alloc::boxed::Box<super::function::ParsedParams>>,
        Option<crate::badc_codegen::target::CallConv>,
    ),
}

/// An abstract declarator in a type name (C99 6.7.6): its derivations from
/// the position of the omitted identifier outward, so each applies to the
/// type the ones after it derive from the base type.
#[derive(Default)]
pub(super) struct AbstractDecl {
    pub(super) derivations: alloc::vec::Vec<Derivation>,
}

/// One array bound below the outermost: a constant, or a variable bound's
/// expression.
pub(super) type VlaBound = Result<i64, super::super::ast::ExprId>;

impl Compiler {
    /// Record the array shape `idx` holds before this declarator
    /// overwrites it, for the scope save that runs after the declarator.
    fn record_prior_shape(&mut self, idx: usize) {
        let s = &self.symbols[idx];
        self.pending.declarator_prior_shape = Some((idx, s.inner_array_size, s.array_dims.clone()));
    }

    /// Speculatively parse a block-scope function prototype
    /// `[*]name(params);`. C99 6.7p1 / 6.2.2p5: with no storage-class
    /// specifier or `extern`, such a name has external linkage
    /// (internal under `static`), so bind a function symbol and let
    /// the call resolve at link time. Returns the declared name with the
    /// cursor past the prototype when one was consumed, `None` with
    /// the lexer restored when the tokens are an ordinary declarator.
    pub(super) fn try_parse_block_fn_prototype(
        &mut self,
        base: super::redeclaration::Spelled,
        is_static: bool,
    ) -> Result<Option<usize>, C5Error> {
        let lbt = base.ty;
        // Snapshot before the speculative `*` walk so a plain pointer
        // declaration with multiple declarators (`int *p, *q;`) keeps
        // its leading `*` for the caller's declarator loop.
        let proto_snap = self.lex.snapshot();
        let attrs_snap = self.pending.attrs.clone();
        let base_fn = self.carriers_fn_type();
        // Attributes may begin a declarator and describe its entity.
        self.skip_attribute_specifiers()?;
        let mut ret_ptr_levels: i64 = 0;
        while self.lex.tk == Token::MulOp {
            ret_ptr_levels += 1;
            self.next()?;
        }
        // C99 6.7.5p6: `(name)` declares `name`; a group's attributes name
        // the convention of the signature after it, as at file scope.
        let (mut groups, mut group_conv) = (0, None);
        while self.lex.tk == '(' && !self.paren_opens_param_type_list() {
            self.next()?;
            groups += 1;
            let named = self.skip_attributes_for_conv()?;
            group_conv = self.add_conv(group_conv, named)?;
        }
        let named_here = self.lex.tk == Token::Id
            && self
                .lex
                .peek_after_whitespace(if groups == 0 { b'(' } else { b')' });
        if named_here {
            let id_idx = self.lex.curr_id_idx;
            self.next()?; // consume name
            let mut closed = 0;
            while closed < groups && self.lex.tk == ')' {
                self.next()?;
                closed += 1;
            }
            if closed < groups || self.lex.tk != '(' {
                self.restore_lex(proto_snap);
                self.pending.attrs = attrs_snap;
                return Ok(None);
            }
            self.next()?; // consume `(`
            // C99 6.7.6.3: a prototype's parameter names have no linkage
            // and no scope past the declaration. Parse them in no-bind
            // mode so an enclosing local of the same name is untouched.
            let saved_proto = self.pending.parsing_fn_ptr_proto;
            self.pending.parsing_fn_ptr_proto = true;
            let params = self.parse_function_params();
            self.pending.parsing_fn_ptr_proto = saved_proto;
            let params = params?;
            // Attributes and a GNU asm-label rename may trail the prototype,
            // as at file scope.
            self.skip_attribute_specifiers()?;
            let label = if self.lex.tk == Token::Asm {
                let label = self.parse_asm_register_suffix()?;
                self.skip_attribute_specifiers()?;
                Some(label)
            } else {
                None
            };
            // A type attribute among them applies to the return type.
            let ret = self.ptr_levels(lbt, ret_ptr_levels);
            let ret = self.apply_function_declarator_attributes(ret)?;
            let f = super::locals::BlockFunction {
                ret: super::redeclaration::Spelled {
                    ty: ret,
                    enum_tag: base.enum_tag,
                },
                params,
                // A function-pointer base is the result's function type.
                ret_fn: base_fn.map(|(f, d)| (alloc::boxed::Box::new(f), d + ret_ptr_levels)),
                conv: self.add_conv(group_conv, self.pending.attrs.call_conv)?,
                lineage: (0, 0),
            };
            self.bind_block_function_decl(id_idx, f, is_static, label)?;
            return Ok(Some(id_idx));
        }
        self.restore_lex(proto_snap);
        self.pending.attrs = attrs_snap;
        Ok(None)
    }

    /// At `(` in a declarator, peek whether the parenthesized content
    /// opens a parameter-type list -- an abstract function type
    /// `T ( types )` (C99 6.7.5.3p8) -- rather than a parenthesized
    /// declarator (`T (name)` / `T (*name)`). A type-start (including a
    /// typedef-name) or an empty list marks the function-type form. The
    /// lexer snapshot keeps the peek from consuming the paren.
    pub(super) fn paren_opens_param_type_list(&mut self) -> bool {
        let snap = self.lex.snapshot();
        let mut ok = self.next().is_ok(); // past `(`
        // A parenthesized declarator may lead with calling-convention /
        // qualifier tokens (`(__stdcall *fp)`, `(__cdecl name)`), which also
        // start a type. Skip them; a `*` after them is a declarator, while a
        // type-start or `)` is a parameter-type list.
        // An attribute is skipped whole; a type specifier makes a list.
        let mut specifier = false;
        while ok && is_decl_modifier(self.lex.tk) {
            let tk = self.lex.tk;
            specifier |= tk == Token::IntMod
                || tk == Token::Signed
                || tk == Token::Unsigned
                || tk == Token::Long
                || tk == Token::Short;
            let attribute = self.lex.tk == Token::Attribute;
            ok = self.next().is_ok();
            if attribute && ok && self.lex.tk == '(' {
                ok = self.next().is_ok() && self.skip_balanced_parens_after_open().is_ok();
            }
        }
        let is_param_list = ok
            && (specifier
                || (self.lex.tk != Token::MulOp
                    && (self.lex.tk == ')' || self.lex_is_type_start())));
        self.restore_lex(snap);
        is_param_list
    }

    /// The calling convention the attributes at the cursor name, which the
    /// declaration's own attributes do not take.
    fn skip_attributes_for_conv(
        &mut self,
    ) -> Result<Option<crate::badc_codegen::target::CallConv>, C5Error> {
        let outer = self.pending.attrs.call_conv.take();
        self.skip_attribute_specifiers()?;
        Ok(core::mem::replace(&mut self.pending.attrs.call_conv, outer))
    }

    /// Attributes in a declarator: at the declared entity's own level they
    /// are the declarator's; inside a parenthesized group a calling
    /// convention among them names the function type the signature after
    /// the group spells (GNU attribute syntax), recorded on `group_conv`.
    fn skip_declarator_attributes(&mut self, entity_level: bool) -> Result<(), C5Error> {
        if entity_level {
            self.skip_attribute_specifiers()?;
        } else if let Some(conv) = self.skip_attributes_for_conv()? {
            self.pending.group_conv = self.add_conv(self.pending.group_conv, Some(conv))?;
        }
        Ok(())
    }

    /// A declarator, abstract or not, begins with `*`, `(`, `[` or an
    /// identifier (C99 6.7.5, 6.7.6): of the qualifier tokens only a
    /// calling-convention keyword may lead one.
    fn reject_leading_qualifier(&self) -> Result<(), C5Error> {
        if self.lex_is_calling_convention() {
            return Ok(());
        }
        let name = &self.symbols[self.lex.curr_id_idx].name;
        let text = alloc::format!("expected identifier or `(` before `{name}`");
        Err(self.compile_err(Code::SYNTAX, text))
    }

    /// Parse an abstract parenthesized declarator tail that follows a
    /// base type in a type-name (C99 6.7.6): the `(*)(args)` of
    /// `int (*)(int)`, the `(*)[N]` of `int (*)[N]`, and their nested
    /// forms, the leading `(` current. With `capture_proto` each function
    /// level's parameter list is parsed, else skipped.
    pub(super) fn parse_abstract_ptr_declarator(
        &mut self,
        capture_proto: bool,
    ) -> Result<AbstractDecl, C5Error> {
        debug_assert!(self.lex.tk == '(');
        self.next()?;
        self.parse_abstract_group(capture_proto)
    }

    /// `abstract-declarator )` and the suffixes after it, the `(` consumed.
    /// The derivations of a nested group come first, then the suffixes of
    /// the omitted identifier (`[3]` in `(*[3])`), the group's pointers and
    /// the group's own suffixes (C99 6.7.5p4).
    fn parse_abstract_group(&mut self, capture_proto: bool) -> Result<AbstractDecl, C5Error> {
        // Each `*` and the qualifiers of that pointer (C99 6.7.5.1p1).
        let mut ptrs: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
        // The convention the group's attributes name for the signature after it.
        let mut conv = None;
        let mut uptr = false;
        loop {
            if self.at_attribute_specifier() {
                let named = self.skip_attributes_for_conv()?;
                conv = self.add_conv(conv, named)?;
                continue;
            }
            if self.lex.tk == Token::MulOp {
                ptrs.push(0);
                uptr = false;
            } else if self.lex.tk != Token::TypeQual {
                break;
            } else if let Some(quals) = ptrs.last_mut() {
                uptr |= self.symbols[self.lex.curr_id_idx].name == "__uptr";
                *quals |= self.lex_qualifier_bits();
                if uptr
                    && *quals & crate::badc_codegen::types::SEG_MASK
                        == crate::badc_codegen::types::PTR32_SPACE
                {
                    return Err(self.compile_err(
                        Code::UNSUPPORTED,
                        "a zero-extended (`__uptr`) `__ptr32` pointer is not supported",
                    ));
                }
            } else {
                self.reject_leading_qualifier()?;
            }
            self.next()?;
        }
        let mut d = if self.lex.tk == '(' && !self.paren_opens_param_type_list() {
            self.next()?;
            self.parse_abstract_group(capture_proto)?
        } else {
            AbstractDecl::default()
        };
        self.parse_abstract_suffixes(capture_proto, &mut d, None)?;
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, "close paren expected in type name"));
        }
        self.next()?;
        // The rightmost `*` is the derivation nearest the omitted identifier.
        d.derivations
            .extend(ptrs.into_iter().rev().map(Derivation::Pointer));
        self.parse_abstract_suffixes(capture_proto, &mut d, conv)?;
        Ok(d)
    }

    /// The function and array suffixes of an abstract declarator, the first
    /// signature taking `conv`. With `capture_proto` a parameter list is
    /// parsed, else skipped. An unspecified bound records `-1` (C99
    /// 6.7.5.2p4).
    fn parse_abstract_suffixes(
        &mut self,
        capture_proto: bool,
        d: &mut AbstractDecl,
        mut conv: Option<crate::badc_codegen::target::CallConv>,
    ) -> Result<(), C5Error> {
        loop {
            let step = if self.lex.tk == '(' {
                self.next()?;
                if !capture_proto {
                    self.skip_balanced_parens_after_open()?;
                    Derivation::Function(None, conv.take())
                } else {
                    // C99 6.2.1p4: the parameter names of a function
                    // declarator that is not part of a function definition
                    // have no scope, so their types are recorded without
                    // binding the names.
                    let saved = self.pending.parsing_fn_ptr_proto;
                    self.pending.parsing_fn_ptr_proto = true;
                    let pp = self.parse_function_params();
                    self.pending.parsing_fn_ptr_proto = saved;
                    Derivation::Function(Some(alloc::boxed::Box::new(pp?)), conv.take())
                }
            } else if self.lex.tk == Token::Brak {
                self.next()?;
                let step = match self.parse_type_name_bound()? {
                    super::expr::TypeNameBound::Fixed(n) => Derivation::Array(n),
                    super::expr::TypeNameBound::Runtime(dim) => Derivation::RuntimeArray(dim),
                };
                self.accept(']')?;
                step
            } else {
                return Ok(());
            };
            d.derivations.push(step);
        }
    }

    /// The element type of a variable-length array declared over `ty`: the
    /// array its constant inner dimensions and an array typedef base form,
    /// if any (C99 6.7.5.2p3).
    fn vla_element_type(&mut self, ty: i64) -> Result<i64, C5Error> {
        let mut inner = self.parse_vla_inner_bounds()?;
        if !self.pending.base_array_taken && self.typedef_base_incomplete() {
            return Err(self.unknown_size_element_err());
        }
        if self.typedef_base_sized() && !self.pending.base_array_taken {
            self.pending.base_array_taken = true;
            inner.extend(self.typedef_base_dims().into_iter().map(Ok));
        }
        let (elem, stores) = self.vla_inner_type(ty, &inner);
        self.push_vla_stores(stores);
        Ok(elem)
    }

    /// The array type of `elem` with `dims` (outermost first) a prototype
    /// gives a parameter whose `variable` bounds it does not evaluate: from
    /// the innermost of them outward a variable-length array of unspecified
    /// size (C99 6.7.5.2p4), which a definition replaces on entry.
    pub(super) fn unspecified_vla_type(
        &mut self,
        elem: i64,
        dims: &[i64],
        variable: &[bool],
    ) -> Result<i64, C5Error> {
        let Some(deepest) = variable.iter().rposition(|&v| v) else {
            return Ok(self.array_agg_type(elem, dims));
        };
        let (outer, inner) = dims.split_at(deepest + 1);
        self.require_complete_elements(elem, inner)?;
        let mut t = match inner.is_empty() {
            true => elem,
            false => self.array_agg_type(elem, inner),
        };
        for _ in outer {
            t = self.vla_array_type(t, super::VLA_UNSPECIFIED_SLOT);
        }
        Ok(t)
    }

    /// Place the byte-count stores of a block-scope declaration's
    /// variable-length array types where the declaration is reached.
    fn push_vla_stores(&mut self, stores: alloc::vec::Vec<super::super::ast::ExprId>) {
        let pos = self.ast_src_pos();
        for store in stores {
            self.ast
                .push_stmt(super::super::ast::Stmt::Expr(store), pos);
        }
    }

    /// A variable-length array bound: an integer expression, whose value is
    /// the size (C99 6.7.5.2p5); an `__int128` one converts to the `size_t`
    /// it is taken in. Checked under `-fsanitize=vla-bound`.
    fn parse_vla_bound(&mut self) -> Result<super::super::ast::ExprId, C5Error> {
        let at = self.lex.position();
        self.expr(Token::Assign as i64)?;
        self.require_integer_size(self.ty)?;
        if self.is_int128_ty(self.ty) {
            self.ast_apply_assign_conv(self.size_t_ty());
        }
        let dim = self.ast_acc.take().expect("an expression's tree");
        self.sanitize_vla_bound(dim, self.ty, at);
        Ok(dim)
    }

    /// The bounds below a block-scope array's outermost one: constants, or
    /// the expressions of variable ones (C99 6.7.5.2p4).
    fn parse_vla_inner_bounds(&mut self) -> Result<alloc::vec::Vec<VlaBound>, C5Error> {
        let mut bounds = alloc::vec::Vec::new();
        while self.lex.tk == Token::Brak {
            self.next()?;
            while self.lex.tk == Token::Static || self.lex.tk == Token::TypeQual {
                self.next()?;
            }
            if self.lex.tk == ']' {
                return Err(self.unknown_size_element_err());
            }
            match self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())? {
                Some(m) if m <= 0 => {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        format!("array dimension must be positive (got {m})"),
                    ));
                }
                Some(m) => bounds.push(Ok(m)),
                None => {
                    let dim = self.parse_vla_bound()?;
                    bounds.push(Err(dim));
                }
            }
            self.consume(b']', "close bracket expected in array declarator")?;
        }
        Ok(bounds)
    }

    /// The element type `bounds` (outermost first) make of `ty`: an array
    /// aggregate while every bound and `ty` are constant, a variable-length
    /// array type from the innermost variable bound out. Returns the stores
    /// of their byte counts, innermost first, for the caller to place where
    /// the declaration is reached.
    pub(super) fn vla_inner_type(
        &mut self,
        ty: i64,
        bounds: &[VlaBound],
    ) -> (i64, alloc::vec::Vec<super::super::ast::ExprId>) {
        let mut stores = alloc::vec::Vec::new();
        let mut elem = ty;
        let mut constant: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
        for bound in bounds.iter().rev() {
            let dim = match *bound {
                Ok(m) if self.vla_value_slot(elem).is_none() => {
                    constant.insert(0, m);
                    continue;
                }
                Ok(m) => {
                    let pos = self.ast_src_pos();
                    let ty = self.size_t_ty();
                    let lit = super::super::ast::Expr::IntLit { val: m, ty };
                    self.ast.push_expr(lit, pos)
                }
                Err(e) => e,
            };
            if !constant.is_empty() {
                elem = self.array_agg_type(elem, &core::mem::take(&mut constant));
            }
            let (vla, bound) = self.vla_bound_type(elem, dim);
            stores.push(bound.store);
            elem = vla;
        }
        let elem = match constant.is_empty() {
            true => elem,
            false => self.array_agg_type(elem, &constant),
        };
        (elem, stores)
    }

    /// [`Self::parse_declarator`] for a declaration, a member or a typedef,
    /// whose declarator names what it declares (C17 6.7.6p1; the abstract
    /// form is a type name's and a parameter's, 6.7.7).
    pub(super) fn parse_named_declarator(
        &mut self,
        base: i64,
    ) -> Result<(usize, i64, i64, bool), C5Error> {
        self.pending.declarator_name_at = None;
        let declared = self.parse_declarator(base)?;
        match declared.0 {
            usize::MAX => Err(self.compile_err(
                Code::SYNTAX,
                "identifier expected in declaration (the declarator names nothing)",
            )),
            _ => Ok(declared),
        }
    }

    /// Parse a declarator over `base`. Returns the symbol it declares
    /// (`usize::MAX` for an abstract one), its type (the element type for
    /// an array), its outermost array count (0 for no array, -1 for `[]`
    /// and for a GNU zero-length `[0]`) and whether that count is a
    /// zero-length array's. A nested declarator (a parameter's) leaves the
    /// enclosing one's zero-length state as it found it.
    pub(super) fn parse_declarator(
        &mut self,
        base: i64,
    ) -> Result<(usize, i64, i64, bool), C5Error> {
        let outer = core::mem::take(&mut self.pending.declarator_zero_len_array);
        let r = self.parse_declarator_levels(base);
        let zero_len = core::mem::replace(&mut self.pending.declarator_zero_len_array, outer);
        let (idx, ty, array_size, _) = r?;
        // An attribute list may trail a grouped declarator too, which
        // returns before the inner parser's trailing loop.
        while self.at_attribute_specifier() {
            self.skip_attribute_specifiers()?;
        }
        // A `vector_size` or `mode` attribute the declarator carries types
        // its own entity; left pending, it retyped the next declaration.
        let ty = self.apply_pending_type_attributes(ty)?;
        self.check_ptr32_placement(ty)?;
        Ok((idx, ty, array_size, zero_len))
    }

    /// `parse_declarator`, and the pointer derivations the declarator
    /// applied to `base`, a function adjusted to a pointer included.
    fn parse_declarator_levels(&mut self, base: i64) -> Result<(usize, i64, i64, i64), C5Error> {
        self.with_nesting("declarator", |c| c.parse_declarator_inner(base))
    }

    /// Block pointers (`RET (^name)(args)`, clang's blocks) parse where
    /// Aro's do: a Zig translation for a Darwin target, which predefines
    /// `__BLOCKS__`.
    pub(super) fn blocks(&self) -> bool {
        self.zig.is_some() && self.target == crate::badc_codegen::target::Target::MacOSAarch64
    }

    /// The token at the cursor is the `^` of a block pointer, which opens
    /// a group's declarator, not an entity's.
    fn at_block_pointer(&self, entity_start: bool) -> bool {
        self.lex.tk == Token::XorOp && !entity_start && self.blocks()
    }

    /// A declarator that opens a group, `( declarator )`: a function
    /// pointer `RET (*Name)(args)`, nested or abstract. `ty` is the type
    /// this frame's pointers gave the base; `own_levels` and `path_levels`
    /// count those pointers and the enclosing frames' with them.
    fn parse_declarator_group(
        &mut self,
        ty: i64,
        param_ctx: bool,
        (entity_start, own_levels, path_levels): (bool, i64, i64),
    ) -> Result<(usize, i64, i64, i64), C5Error> {
        self.next()?; // consume the outer `(`
        let outer_ty_before_inner = ty;
        // The group's suffixes derive from this frame's type before its
        // content does (C99 6.7.5p4): an array typedef no derivation
        // took yet is the operand of the first.
        let base_array_open = !self.pending.base_array_taken;
        // Discard any stale marker, then read what this recursion's
        // subtree produced: true when an inner group already fixed
        // the identifier's fn-pointer lineage, so this frame's
        // pointer levels describe the return type instead.
        core::mem::take(&mut self.pending.fn_ptr_group_resolved);
        self.pending.declarator_in_group = true;
        self.pending.declarator_path_levels = path_levels;
        let frame_conv = self.pending.group_conv.take();
        let frame_block = core::mem::take(&mut self.pending.group_block);
        let (idx, mut inner_ty, inner_array_size, inner_ptr_levels) =
            self.parse_declarator_levels(ty)?;
        let mut inner_conv = core::mem::replace(&mut self.pending.group_conv, frame_conv);
        let inner_block = core::mem::replace(&mut self.pending.group_block, frame_block);
        let inner_resolved = core::mem::take(&mut self.pending.fn_ptr_group_resolved);
        // Pending count right after the inner declarator: a fn-pointer
        // typedef base seeded it and the inner leading `*`s added to
        // it. Captured here because the signature parses below drain
        // the pending carriers per parameter.
        let prior_pending_fpi = self.pending.fn_ptr_indirection.unwrap_or(0);
        // The pointer levels the group spells, nested groups' included,
        // are the derefs from the variable's value to the function
        // pointer, plus 1 (`T (*name)(args)`: 1, `T (**name)(args)`: 2).
        // The nested declarator counts them: a pointer to an array
        // re-encodes the tag, so its difference from the base does not.
        // Whether the group is a function pointer is known only after
        // its suffixes: `(args)` makes one, `[N]` a pointer to an array.
        let mut group_levels = inner_ptr_levels;
        // The inner declarator stops on `(` when the group holds the
        // entity's own parameter list: `foo` in `void (*foo(args1))(args2)`
        // or `int (*foo(args1))[3]` is a function, and the group's
        // suffixes derive the type its result points to. The params go
        // to `self.pending.fn_params` so `run_compile` binds `foo` as
        // `Token::Fun` and parses the body that follows.
        let mut own_sig = false;
        if self.lex.tk == '(' {
            self.next()?;
            // parse_function_params consumes the matching `)`,
            // so on return we're already past the inner args1.
            let params = self.parse_function_params()?;
            self.pending.fn_params = Some(params);
            self.pending.fn_own_sig = true;
            self.pending.fn_chain_levels = 0;
            self.pending.fn_chain_array_levels = 0;
            self.pending.fn_base_levels = path_levels + inner_ptr_levels;
            own_sig = true;
        }
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, "close paren expected in nested declarator"));
        }
        self.next()?;
        // C99 6.7.5p6: a parenthesised declarator `(D)` is
        // equivalent to `D`. When the inner is a plain
        // identifier with no `*` and no fn-pointer signature
        // got consumed already, the parens are redundant and
        // must NOT promote a following `(args)` to a function-
        // pointer or a following `[N]` to a pointer-to-array.
        // Return immediately so the dispatch in `run_compile`
        // parses `(args)` as a regular function signature on
        // the identifier, and take a following `[N]` as the
        // identifier's own bounds.
        // In parameter position a `(name)(args)` shape is a
        // function-typed parameter that decays to a pointer to
        // function (C99 6.7.5.3p8), so it must fall through to the
        // function-signature handling below rather than return the
        // bare identifier for `run_compile` to treat as a function
        // definition.
        let redundant = !own_sig && inner_ptr_levels == 0 && idx != usize::MAX;
        if redundant && !param_ctx && self.lex.tk == '(' {
            // The group's convention names the signature the caller parses.
            let outer = if entity_start {
                self.pending.attrs.call_conv
            } else {
                self.pending.group_conv
            };
            let conv = self.add_conv(outer, inner_conv)?;
            if entity_start {
                self.pending.attrs.call_conv = conv;
            } else {
                self.pending.group_conv = conv;
            }
            return Ok((idx, inner_ty, inner_array_size, own_levels + group_levels));
        }
        if redundant && self.lex.tk == Token::Brak {
            if inner_array_size == 0 {
                return self.parse_declarator_bounds(idx, inner_ty, param_ctx, own_levels, true);
            }
            // TODO: bounds after a parenthesized variable-length array.
            if inner_array_size == super::VLA_ARRAY_SIZE {
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    "bounds after a parenthesized variable-length array are not supported",
                ));
            }
            // `(x[2])[3]`: the bounds follow the group's own, a deferred
            // outer one recorded by its placeholder, and precede an
            // array typedef base's, which the group took (C99 6.7.7p3).
            let mut dims = core::mem::take(&mut self.symbols[idx].array_dims);
            if dims.is_empty() {
                dims.push(inner_array_size.max(0));
            }
            let typedef_dims = if base_array_open && self.pending.typedef_base_array_size > 0 {
                self.typedef_base_dims().len()
            } else {
                0
            };
            let at = dims.len().saturating_sub(typedef_dims).max(1);
            let inner = self.parse_inner_bounds(param_ctx)?;
            let mut array_size = inner_array_size;
            if array_size > 0 {
                array_size *= inner.iter().product::<i64>();
            }
            dims.splice(at..at, inner);
            if dims.len() >= 2 {
                self.symbols[idx].inner_array_size = dims[1];
                self.symbols[idx].array_dims = dims;
            }
            return Ok((idx, inner_ty, array_size, own_levels));
        }
        // Trailing decorations on the parenthesised group: a
        // signature makes a pointer to a function (`(*pf)(args)`),
        // bounds a pointer to an array (`(*p)[N]`), whose
        // dimensions fold into the aggregate-backed pointee below.
        let mut pointee_dims: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
        // C99 6.7.5.2p2: at block scope the outermost pointee bound may
        // be variable (`T (*p)[n]`), the pointer's type variably modified;
        // a parameter's bound is evaluated on entry (6.9.1p10).
        // A block-scope pointee's variable bounds, by position.
        let mut vm_dims: alloc::vec::Vec<(usize, super::super::ast::ExprId)> =
            alloc::vec::Vec::new();
        // Each variable bound of a parameter's pointee, by position, with
        // the size expression a definition evaluates on entry.
        let mut vm_params: alloc::vec::Vec<(usize, Option<super::function::ParamSize>)> =
            alloc::vec::Vec::new();
        let mut after_sig = false;
        loop {
            if self.lex.tk == '(' {
                if !pointee_dims.is_empty() {
                    return Err(self.compile_err(Code::INVALID_DECLARATION, "array of functions"));
                }
                self.next()?;
                // Capture the pointee signature's prototype on the
                // first function-signature paren so a fn-pointer
                // declarator records its callee's variadic-ness and
                // named-parameter count. A later signature -- past
                // the entity's own, in this frame or an inner one --
                // is the function type a result points to.
                if !self.pending.fn_own_sig {
                    // Capture the pointee signature's parameter types (not
                    // just the count) so an indirect call through the
                    // pointer narrows each argument to its declared
                    // parameter type instead of applying the default
                    // argument promotions. parse_function_params binds
                    // each named parameter as a Loc symbol; restore the
                    // shadowed bindings since a fn-pointer declarator has
                    // no body to scope them.
                    let saved_proto = self.pending.parsing_fn_ptr_proto;
                    self.pending.parsing_fn_ptr_proto = true;
                    let pp = self.parse_function_params()?;
                    self.pending.parsing_fn_ptr_proto = saved_proto;
                    for &pidx in &pp.indices {
                        Self::restore_shadowed_symbol(&mut self.symbols[pidx]);
                    }
                    let conv = inner_conv.take();
                    self.pending.fn_ptr_type = Some(crate::badc_codegen::symbol::FnType {
                        params: pp.fn_params(),
                        conv: conv.unwrap_or_default(),
                        conv_named: conv.is_some(),
                        ret: None,
                        block: inner_block,
                    });
                    self.pending.fn_own_sig = true;
                    self.pending.fn_chain_levels = inner_ptr_levels;
                    self.pending.fn_chain_array_levels = 0;
                } else {
                    // A later signature is the function type the
                    // previous one's result points to.
                    let saved_proto = self.pending.parsing_fn_ptr_proto;
                    self.pending.parsing_fn_ptr_proto = true;
                    let pp = self.parse_function_params()?;
                    self.pending.parsing_fn_ptr_proto = saved_proto;
                    for &pidx in &pp.indices {
                        Self::restore_shadowed_symbol(&mut self.symbols[pidx]);
                    }
                    let depth = inner_ptr_levels - self.pending.fn_chain_levels
                        + core::mem::take(&mut self.pending.fn_chain_array_levels);
                    self.pending.fn_chain_levels = inner_ptr_levels;
                    let conv = inner_conv.take();
                    let f = crate::badc_codegen::symbol::FnType {
                        params: pp.fn_params(),
                        conv: conv.unwrap_or_default(),
                        conv_named: conv.is_some(),
                        ret: None,
                        block: inner_block,
                    };
                    self.pending.fn_ret_chain.push((f, depth));
                }
                self.pending.fn_base_levels = path_levels;
                after_sig = true;
            } else if self.lex.tk == Token::Brak {
                // C99 6.7.5.3p1: a result is no array; the entity's
                // own list with `*`s before it returns a pointer.
                if after_sig || (own_sig && inner_ptr_levels == 0) {
                    return Err(
                        self.compile_err(Code::INVALID_DECLARATION, "function returning an array")
                    );
                }
                self.next()?;
                if self.lex.tk == ']' {
                    self.next()?;
                    // `T (*p)[]` -- pointer to an incomplete array,
                    // whose unspecified bound (C99 6.7.5.2p4) is the
                    // negative sentinel `array_agg_type` keeps.
                    pointee_dims.push(-1);
                } else {
                    let vm = self.pending.vla_allowed || param_ctx;
                    let m = if vm {
                        self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())?
                    } else {
                        Some(self.parse_constant_int()?)
                    };
                    let Some(m) = m else {
                        if param_ctx {
                            let size = self.parse_param_array_size()?;
                            self.accept(']')?;
                            vm_params.push((pointee_dims.len(), size));
                            pointee_dims.push(-1);
                            continue;
                        }
                        let dim = self.parse_vla_bound()?;
                        vm_dims.push((pointee_dims.len(), dim));
                        pointee_dims.push(-1);
                        self.accept(']')?;
                        continue;
                    };
                    if m < 0 {
                        return Err(self.compile_err(
                            Code::INVALID_DECLARATION,
                            format!("array dimension must be positive (got {m})"),
                        ));
                    }
                    // `T (*p)[0]` -- a GNU C zero-length array pointee:
                    // a complete type of zero size. The 0 dimension
                    // rides into the aggregate tag so `sizeof(*p)`
                    // folds to 0.
                    pointee_dims.push(m);
                    self.accept(']')?;
                }
            } else {
                break;
            }
        }
        // Now the shape is fully known. Only expose the
        // fn-pointer lineage if a function signature actually
        // appeared in the declarator; pointer-to-array shapes
        // share the parenthesised form but must NOT be
        // tagged as fn-ptr lineage (otherwise the unary `*`
        // handler treats `*p` on `T (*p)[N]` as the fn-ptr
        // decay no-op and the row deref never fires).
        if after_sig && inner_ptr_levels > 0 {
            if inner_resolved {
                // An inner group already fixed the identifier's
                // lineage; the levels above it belong to the return
                // type. The outermost signature frame writes last,
                // recording the whole return-side chain.
                self.pending.fn_ptr_ret_indirection = inner_ptr_levels - prior_pending_fpi;
            } else {
                // The innermost signature frame fixes the lineage:
                // the levels between the identifier and this
                // signature are the derefs from the variable's
                // value down to the fn-pointer rvalue, plus 1. A
                // pending count above that came from a fn-pointer
                // typedef base (`fn_t (*tp)(int)`), whose lineage
                // is the return type's.
                if prior_pending_fpi > inner_ptr_levels {
                    self.pending.fn_ptr_ret_indirection = prior_pending_fpi - inner_ptr_levels;
                }
                self.pending.fn_ptr_indirection = Some(inner_ptr_levels);
            }
            self.pending.fn_ptr_group_resolved = true;
        } else if (own_sig || after_sig) && inner_ptr_levels == 0 && param_ctx {
            // `RET (name)(args)` parameter: the function type decays
            // to a pointer to function, the same encoding as
            // `RET (*name)(args)` (one indirection level).
            inner_ty = self.ptr_level(inner_ty);
            group_levels += 1;
            self.pending.fn_ptr_indirection = Some(1);
            self.pending.fn_ptr_group_resolved = true;
        }
        if !pointee_dims.is_empty() && !after_sig && inner_ptr_levels > 0 {
            // Pointer-to-array shape `T (*p)[M1]...[Mn]`: fold
            // the pointee dimensions into the aggregate-backed
            // tag, one pointer level per inner `*`. Also covers
            // the abstract form `T (*)[N]` (no symbol) and a
            // function's result (`T (*f(void))[N]`). An array
            // typedef base adds its bounds inside these.
            if base_array_open && self.typedef_base_sized() {
                pointee_dims.extend(self.typedef_base_dims());
            } else if base_array_open && self.typedef_base_incomplete() {
                return Err(self.unknown_size_element_err());
            }
            let var_at: alloc::vec::Vec<usize> = (vm_params.iter().map(|&(at, _)| at))
                .chain(vm_dims.iter().map(|&(at, _)| at))
                .collect();
            let variable = |i: usize| var_at.contains(&i);
            let checked: alloc::vec::Vec<i64> = (pointee_dims.iter().enumerate())
                .map(|(i, &d)| if variable(i) { 1 } else { d })
                .collect();
            self.require_complete_elements(outer_ty_before_inner, &checked)?;
            self.pending.fn_chain_array_levels += pointee_dims.len() as i64;
            // A variable bound below the outermost leaves every array
            // from it outward of a size the declaration does not fix: a
            // variable-length array of unspecified size (C99 6.7.5.2p4),
            // which the definition replaces on entry.
            let deep = (vm_params.iter().map(|&(at, _)| at).max()).filter(|&at| at > 0);
            if !var_at.is_empty() && checked.iter().skip(1).any(|&d| d < 0)
                || deep.is_some() && checked.contains(&-1)
            {
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    "an array of unknown size of variable-length arrays is not supported",
                ));
            }
            let pointee = match deep {
                Some(_) => {
                    let variable: alloc::vec::Vec<bool> =
                        (0..pointee_dims.len()).map(variable).collect();
                    self.unspecified_vla_type(outer_ty_before_inner, &pointee_dims, &variable)?
                }
                // A block-scope pointee's types take their sizes where the
                // declaration is reached.
                None if !vm_dims.is_empty() => {
                    let bounds: alloc::vec::Vec<VlaBound> = (pointee_dims.iter().enumerate())
                        .map(|(i, &d)| match vm_dims.iter().find(|&&(at, _)| at == i) {
                            Some(&(_, e)) => Err(e),
                            None => Ok(d),
                        })
                        .collect();
                    let (t, stores) = self.vla_inner_type(outer_ty_before_inner, &bounds);
                    self.pending.vm_bound_stores.extend(stores);
                    t
                }
                None => self.array_agg_type(outer_ty_before_inner, &pointee_dims),
            };
            // A definition evaluates each variable bound on entry, in
            // order, the first one's size carrying the shape.
            let sizes: Option<alloc::vec::Vec<_>> = core::mem::take(&mut vm_params)
                .into_iter()
                .map(|(_, s)| s)
                .collect();
            if let Some(mut sizes) = sizes.filter(|s| !s.is_empty() && idx != usize::MAX) {
                let mut size = sizes.remove(0);
                let dims = (pointee_dims.iter().enumerate())
                    .map(|(i, &d)| (!variable(i)).then_some(d))
                    .collect();
                for more in &sizes {
                    size.outer_names.extend(&more.outer_names);
                }
                size.vm = Some(super::function::VmParam {
                    sym: idx,
                    base: outer_ty_before_inner,
                    dims,
                    more: sizes.iter().map(|s| s.at.clone()).collect(),
                    levels: inner_ptr_levels,
                });
                self.param_sizes.push(size);
            }
            inner_ty = (self.ptr_levels(pointee, inner_ptr_levels))
                | self.quals.ptr_quals_over_array(
                    inner_ty,
                    crate::badc_codegen::types::ptr_depth_of(outer_ty_before_inner),
                );
        }
        Ok((idx, inner_ty, inner_array_size, own_levels + group_levels))
    }

    fn parse_declarator_inner(&mut self, base: i64) -> Result<(usize, i64, i64, i64), C5Error> {
        // Taken once so it scopes to this parameter's own declarator, not
        // any nested one (a function-pointer parameter's prototype).
        let param_ctx = core::mem::take(&mut self.pending.param_decl_context);
        // An entity's declarator starts its function types from the base.
        let entity_start = !core::mem::take(&mut self.pending.declarator_in_group);
        let outer_levels = if entity_start {
            0
        } else {
            self.pending.declarator_path_levels
        };
        if entity_start {
            self.pending.fn_ret_chain.clear();
            self.pending.fn_chain_levels = 0;
            self.pending.fn_chain_array_levels = 0;
            self.pending.fn_own_sig = false;
            self.pending.fn_decl_base = self.carriers_fn_type();
            self.pending.base_array_taken = false;
            self.pending.group_conv = None;
            self.pending.group_block = false;
        }
        let mut ty = base;
        // A calling-convention decoration may precede the declarator
        // (`RET __stdcall name(args)`) or sit just inside the parentheses
        // of a function-pointer declarator (`RET (__stdcall *fp)(args)`);
        // it lexes as a no-op type qualifier. A GNU/C23 attribute-specifier
        // may also lead the declarator, before the `*` / `(` / identifier
        // (`void [[cold]] f(void)`, `void [[format(printf,2,3)]] (*fp)()`).
        // Consume either here so neither stands in for the declarator name.
        loop {
            if self.lex.tk == Token::TypeQual {
                self.reject_leading_qualifier()?;
                self.next()?;
            } else if self.at_attribute_specifier() {
                self.skip_declarator_attributes(entity_start)?;
            } else {
                break;
            }
        }
        let mut leading_ptr_count: i64 = 0;
        // A `const` after the outermost `*` qualifies the declared object,
        // so only the last derivation's qualifiers count.
        let mut outer_const = false;
        let mut outer_restrict = false;
        let mut decl_addr_space = (0u32, 0u8);
        while self.lex.tk == Token::MulOp || self.at_block_pointer(entity_start) {
            // A block pointer derives the type the way a pointer does.
            self.pending.group_block |= self.lex.tk == Token::XorOp;
            self.next()?;
            ty = self.ptr_level(ty);
            leading_ptr_count += 1;
            outer_const = false;
            outer_restrict = false;
            // Pointer-level qualifiers: `int *const p`, `int *volatile p`,
            // `char *restrict s`. A `volatile` here qualifies the pointer
            // object, which is what `apply_qual_bits` records by clearing
            // the inner-only marker `add_ptr_level` just set (C99
            // 6.7.5.1p1). An attribute may sit here too
            // (`void * __attribute__((malloc)) p`).
            let mut uptr = false;
            loop {
                if self.lex.tk == Token::TypeQual {
                    outer_const |= self.lex_is_const_qual();
                    outer_restrict |= self.lex_is_restrict_qual();
                    ty = self.apply_pointer_qualifier(ty, &mut uptr)?;
                } else if self.at_attribute_specifier() {
                    self.skip_declarator_attributes(entity_start)?;
                    if let Some(n) = self.pending.attrs.addr_space.take() {
                        decl_addr_space = (n, crate::badc_codegen::types::ptr_depth_of(ty) as u8);
                    }
                } else {
                    break;
                }
            }
        }
        self.pending.declarator_outer_const = outer_const;
        self.pending.declarator_outer_restrict = outer_restrict;
        self.pending.declarator_addr_space = decl_addr_space;
        // C99 6.7.7p3 + 6.7.6.1: `A *p` for an array typedef `A` declares
        // a pointer to the array. Rebuild the flat tag into the
        // aggregate-backed pointer-to-array form so the array layer rides
        // the type through typedefs and extra pointer levels. An
        // unspecified bound (`typedef T X[]`, carried as `-1`) is an
        // incomplete array type (6.7.5.2p4), and `T (*)[]` is a pointer to
        // it: `*p` still decays to `T *` under 6.3.2.1p3, which does not
        // require a complete type. Only the first derivation applies to the
        // array: in `A *(*f)(void)` the group's `*` points to that pointer.
        if leading_ptr_count > 0 {
            if self.pending.typedef_base_array_size != 0 && !self.pending.base_array_taken {
                ty = self.ptr_to_array_typedef_ty(base, ty, leading_ptr_count);
            }
            self.pending.base_array_taken = true;
        }
        // Fn-pointer lineage propagation: if the caller pre-seeded
        // `pending_fn_ptr_indirection` from a typedef-of-fn-ptr
        // base type, the leading `*`s here add directly to the
        // indirection count: `fn_t fp` -> 1, `fn_t *pp` -> 2,
        // `fn_t **ppp` -> 3. The fn-ptr-declarator branch below
        // overrides this with its own value when it fires (the
        // declarator carries explicit fn-pointer shape rather
        // than inheriting from the base type), so we update
        // pending only when leading `*`s actually accumulated.
        // A function-TYPE typedef (`typedef RET F(args)`) pre-decays to a
        // function pointer (`RET` + one pointer level). The first `*` in
        // `F *p` forms that pointer-to-function rather than adding a
        // level, so the object is a function pointer, not a pointer to
        // one. Absorb the first `*`: drop one pointer level from the type
        // and count it as zero for the indirection. A later `*` (`F **p`)
        // adds normally. Consumed here so it does not leak to the next
        // declarator.
        let absorb_fn_type_ptr = self.pending.base_is_function_type && leading_ptr_count > 0;
        // With no `*` of its own, a following `( declarator )` is pure
        // grouping (`F (*p)` is `F *p`): the function-type marker flows
        // into the recursion, whose epilogue absorbs the pointer level.
        let fn_type_flows_into_group = self.pending.base_is_function_type
            && !absorb_fn_type_ptr
            && self.lex.tk == '('
            && !self.paren_opens_param_type_list()
            && (self.lex.peek_after_whitespace(b'*')
                || self.lex.peek_after_whitespace(b'(')
                || self.lex.peek_after_whitespace_starts_ident());
        // A function-TYPE typedef used with no pointer level declares the
        // identifier with function type, i.e. a function declaration (C99
        // 6.9.1), not a function-pointer object. Flag it for the file-scope
        // declaration path; `F *p` (a pointer) takes the absorb path above.
        self.pending.bare_function_type_declarator = self.pending.base_is_function_type
            && leading_ptr_count == 0
            && !fn_type_flows_into_group;
        if !fn_type_flows_into_group {
            self.pending.base_is_function_type = false;
        }
        if absorb_fn_type_ptr {
            ty = self
                .quals
                .absorb_function_level(ty, crate::badc_codegen::types::ptr_depth_of(base));
        }
        let own_levels = leading_ptr_count - i64::from(absorb_fn_type_ptr);
        // The pointers of this frame and the enclosing ones apply to the base
        // before a signature this frame's group or suffixes hold.
        let path_levels = outer_levels + own_levels;
        self.pending.fn_base_levels = path_levels;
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

        // Abstract function-type parameter `RET ( param-types )` (C99
        // 6.7.5.3p8): a parameter of function type is adjusted to
        // pointer-to-function. Distinguished from a parenthesized
        // declarator (`RET (name)` / `RET (*name)`) by a type-start --
        // including a typedef-name -- or an empty / `void` list after the
        // paren, which names a type rather than a declarator. Test-harness
        // prototypes use this shape (`void test_a(float32_t(uint32_t), ...)`).
        if self.lex.tk == '(' && self.paren_opens_param_type_list() {
            self.next()?; // consume `(`
            self.parse_function_params()?; // consumes the matching `)`
            ty = self.ptr_level(ty);
            self.pending.fn_ptr_indirection = Some(1);
            // An abstract parameter binds no name.
            return Ok((usize::MAX, ty, 0, own_levels + 1));
        }

        // Function-pointer declarator: `RET (*Name)(args)`, possibly
        // nested as `RET (*(*Name)(args1))(args2)`, or abstract as
        // `RET (*)(args)` (an unnamed parameter type, e.g.
        // `int register_cb(void *ctx, int(*)(void*,int))`).
        // Detected by peeking past the open paren: `*` opens the
        // pointer-cum-declarator, `(` starts a nested parens group.
        if self.lex.tk == '('
            && (self.lex.peek_after_whitespace(b'*')
                || (self.blocks() && self.lex.peek_after_whitespace(b'^'))
                || self.lex.peek_after_whitespace(b'(')
                || self.lex.peek_after_whitespace_starts_ident())
        {
            return self.parse_declarator_group(
                ty,
                param_ctx,
                (entity_start, own_levels, path_levels),
            );
        }

        // Abstract declarator: type-only, no identifier. Most
        // commonly seen as the unnamed-fp shape `(*)(args)` whose
        // inner-recursion lands here, and as an unnamed parameter
        // closing-out (`,` / `)`). Return `usize::MAX` so callers
        // recognize "no symbol to bind"; only `parse_function_params`
        // is in a context that should accept this.
        if self.lex.tk == ')' || self.lex.tk == ',' {
            return Ok((usize::MAX, ty, 0, own_levels));
        }

        if self.lex.tk != Token::Id {
            return Err(self.compile_err(
                Code::SYNTAX,
                format!(
                    "identifier expected in declaration (got {})",
                    super::super::token::describe(self.lex.tk)
                ),
            ));
        }
        let idx = self.lex.curr_id_idx;
        // First identifier of a member declarator: keep its symbol entry so
        // the aggregate path can undo the writes below (C99 6.2.3).
        if self.pending.in_member_declarator && self.pending.member_decl_save.is_none() {
            self.pending.member_decl_save =
                Some((idx, alloc::boxed::Box::new(self.symbols[idx].clone())));
            self.zig_member_name();
        }
        if self.pending.declarator_name_at.is_none() {
            self.pending.declarator_name_at = Some(self.site());
        }
        self.next()?;

        // A function-typed parameter `RET name(args)` (no parentheses
        // around the name) decays to a pointer to function in parameter
        // position (C99 6.7.5.3p8), the same encoding as `RET (*name)(args)`.
        // Outside parameter position the trailing `(args)` is a function
        // declaration the caller parses, so only act in parameter context.
        if param_ctx && self.lex.tk == '(' {
            self.next()?;
            let saved_proto = self.pending.parsing_fn_ptr_proto;
            self.pending.parsing_fn_ptr_proto = true;
            let pp = self.parse_function_params()?;
            self.pending.parsing_fn_ptr_proto = saved_proto;
            for &pidx in &pp.indices {
                Self::restore_shadowed_symbol(&mut self.symbols[pidx]);
            }
            self.pending.fn_ptr_type = Some(crate::badc_codegen::symbol::FnType {
                params: pp.fn_params(),
                ..Default::default()
            });
            self.pending.fn_ptr_indirection = Some(1);
            self.pending.fn_own_sig = true;
            return Ok((idx, self.ptr_level(ty), 0, own_levels + 1));
        }

        self.parse_declarator_bounds(idx, ty, param_ctx, own_levels, false)
    }

    /// The bounds following the declarator of `idx`, whose type so far is
    /// `ty` (C99 6.7.5.2), and the attributes after them: the array size is
    /// returned with the element type and the dimensions are recorded on
    /// the symbol. After a parenthesized group (`in_group`) the identifier
    /// already recorded the shape its prior binding had.
    fn parse_declarator_bounds(
        &mut self,
        idx: usize,
        mut ty: i64,
        param_ctx: bool,
        own_levels: i64,
        in_group: bool,
    ) -> Result<(usize, i64, i64, i64), C5Error> {
        let mut array_size: i64 = 0;
        if self.lex.tk == Token::Brak {
            // C99 6.7.5.2p1: the element type is complete and no function
            // type.
            if self.pending.bare_function_type_declarator {
                return Err(self.compile_err(Code::INVALID_DECLARATION, "array of functions"));
            }
            self.require_complete_elements(ty, &[-1])?;
            self.next()?;
            // C99 6.7.5.3p7 + 6.7.5.2p1: `[`'s contents may be
            // prefixed by `static` and / or any type qualifier
            // (`const` / `volatile` / `restrict`) in a parameter
            // declarator, where the outermost array derivation decays to
            // a qualified pointer (`T p[restrict]`).
            let mut array_quals = 0;
            while self.lex.tk == Token::Static || self.lex.tk == Token::TypeQual {
                if param_ctx && self.lex.tk == Token::TypeQual {
                    array_quals |= self.lex_qualifier_bits();
                }
                self.next()?;
            }
            if self.lex.tk == ']' {
                // `int xs[]` -- empty brackets. The dimension is
                // deferred: in parameter position the caller decays
                // to a pointer; at file or block scope with an
                // initializer the size comes from the initializer
                // (`int xs[] = {1, 2, 3};` -> 3). We signal this
                // shape with `array_size = -1` and let the caller
                // decide how to interpret it.
                self.next()?;
                array_size = -1;
            } else if let Some(n) =
                self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())?
            {
                // `int xs[N]` -- N folded to an integer constant. The
                // constant-expression evaluator accepts integer literals
                // (with optional unary minus) and identifiers bound to
                // compile-time integer constants (Token::Num via enum or
                // via `#define`s the preprocessor folded into the source
                // token stream).
                if n < 0 {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        format!("array dimension must be positive (got {n})"),
                    ));
                }
                if self.lex.tk != ']' {
                    return Err(self
                        .compile_err(Code::SYNTAX, "close bracket expected in array declarator"));
                }
                self.next()?;
                // `T x[0]` -- a GNU C zero-length array. As a struct or union
                // member it behaves like a C99 6.7.2.1 flexible array member
                // (`T x[]`), so it rides the same `array_size = -1` sentinel.
                // As a declared object the two differ -- `[0]` is a complete
                // type of size zero -- which `parse_declarator` reports
                // alongside the count.
                array_size = if n == 0 { -1 } else { n };
                self.pending.declarator_zero_len_array = n == 0;
            } else {
                // Non-constant dimension (C99 6.7.6.2). In a parameter it
                // is adjusted to a pointer, so the size is parsed and
                // discarded (6.7.6.3p7). At block scope it declares a
                // variable-length array. Everywhere else it is a
                // constraint violation.
                if param_ctx {
                    self.skip_param_array_size()?;
                    // `skip_param_array_size` stops at the `]`; consume
                    // it so the declarator resumes past the dimension.
                    self.next()?;
                    array_size = -1;
                } else if self.pending.vla_allowed {
                    self.pending.vla_dim_expr = Some(self.parse_vla_bound()?);
                    if self.lex.tk != ']' {
                        return Err(self.compile_err(
                            Code::SYNTAX,
                            "close bracket expected in array declarator",
                        ));
                    }
                    self.next()?;
                    let ty = self.vla_element_type(ty)?;
                    array_size = super::VLA_ARRAY_SIZE;
                    if idx != usize::MAX {
                        return Ok((idx, ty, array_size, own_levels));
                    }
                } else {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "variable-length array is only allowed at block scope",
                    ));
                }
            }
            // Trailing dimensions for N-dim arrays. c5 stores
            // `array_size = product(dims)` (total element count),
            // `inner_array_size = dims[1]` for the 2D-init padding
            // path, and `array_dims = [dims..]`, whose inner bounds
            // form the row the array's value points to.
            let mut dims: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
            if array_size > 0 {
                dims.push(array_size);
            }
            let inner = match self.pending.vla_allowed && !param_ctx && idx != usize::MAX {
                true => self.parse_vla_inner_bounds()?,
                false => (self.parse_inner_bounds(param_ctx)?.into_iter().map(Ok)).collect(),
            };
            // A variable bound below a constant one makes the object a
            // variable-length array of that many variable-length rows.
            if inner.iter().any(Result::is_err) {
                if array_size <= 0 {
                    return Err(self.unknown_size_element_err());
                }
                let mut inner = inner;
                if self.typedef_base_sized() && !self.pending.base_array_taken {
                    self.pending.base_array_taken = true;
                    inner.extend(self.typedef_base_dims().into_iter().map(Ok));
                }
                let (elem, stores) = self.vla_inner_type(ty, &inner);
                self.push_vla_stores(stores);
                let (pos, size_t) = (self.ast_src_pos(), self.size_t_ty());
                let count = super::super::ast::Expr::IntLit {
                    val: array_size,
                    ty: size_t,
                };
                self.pending.vla_dim_expr = Some(self.ast.push_expr(count, pos));
                return Ok((idx, elem, super::VLA_ARRAY_SIZE, own_levels));
            }
            for m in inner.into_iter().flatten() {
                dims.push(m);
                if array_size > 0 {
                    array_size = self.element_count(array_size, m)?;
                }
            }
            // C99 6.7.7p3: when the base type is a typedef whose
            // alias is an array, the typedef's dimensions extend
            // the declarator's. `typedef i64 gf[16]; gf q[4];`
            // declares `q` as `i64[4][16]`. The same composition
            // applies under a deferred or unsized outer bracket
            // (`gf q[]` as an object completed later, or as a
            // parameter adjusting to a row pointer): the alias's
            // dims are the row shape, only the outer count is
            // open. The carrier is left intact so the rest of a
            // comma-separated declarator list (`gf p[4], q[4];`)
            // still folds the dimension; it is reset when the next
            // declaration's base type is parsed. The caller
            // observes `array_size != 0` and skips its own
            // typedef-dim fold to avoid double application.
            if array_size != 0 && !self.pending.base_array_taken {
                if self.typedef_base_incomplete() {
                    return Err(self.unknown_size_element_err());
                }
                self.pending.base_array_taken = true;
                let typedef_dim = self.pending.typedef_base_array_size;
                if typedef_dim > 0 {
                    if self.pending.typedef_base_array_dims.len() >= 2 {
                        dims.extend(self.pending.typedef_base_array_dims.iter().copied());
                    } else {
                        dims.push(typedef_dim);
                    }
                    if array_size > 0 {
                        array_size = self.element_count(array_size, typedef_dim)?;
                    }
                } else if typedef_dim < 0 && self.pending.typedef_base_zero_len {
                    // The elements are zero-length arrays, of size zero
                    // (GNU C). The flat bounds cannot hold an inner zero,
                    // so each element takes the aggregate form a pointer
                    // to the alias points to.
                    ty = self.array_agg_type(ty, &[0]);
                }
            }
            if array_size > 0 {
                self.element_count(array_size, self.size_of_type(ty) as i64)?;
            }
            // Deferred-outer multi-dim arrays (`T arr[][N]`,
            // `T arr[][N][M]`, ...): the outermost dimension's count
            // arrives later, from the initializer. The trailing inner
            // dims are recorded now: they form the row the array's
            // value points to, which only the outer count leaves open.
            //
            // Unified dimension list, outermost first. For a deferred
            // outer dim (`array_size < 0`), `dims` holds only the
            // trailing inner dims, so prepend the `0` placeholder; an
            // explicit shape already carries every dimension. The
            // post-init fixup in `run_compile` overwrites `dims[0] == 0`
            // with the real outer count once the initializer is parsed.
            let full_dims: alloc::vec::Vec<i64> = if array_size < 0 && !dims.is_empty() {
                let mut v = alloc::vec::Vec::with_capacity(dims.len() + 1);
                v.push(0);
                v.extend(dims);
                v
            } else {
                dims
            };
            // `inner_array_size` is the second overall dimension (the
            // immediate inner row width), used by the 2D-init padding
            // path.
            let inner_dim: i64 = if full_dims.len() >= 2 {
                full_dims[1]
            } else {
                0
            };
            // The adjusted parameter points to the array of the inner bounds;
            // a definition evaluates their variable ones on entry, in order,
            // the first one's size carrying the shape.
            let bounds = core::mem::take(&mut self.pending.vm_param_bounds);
            let var_at: alloc::vec::Vec<usize> = bounds.iter().map(|&(at, _)| at + 1).collect();
            let sizes: Option<alloc::vec::Vec<_>> = bounds.into_iter().map(|(_, s)| s).collect();
            if let Some(mut sizes) = sizes.filter(|s| !s.is_empty())
                && idx != usize::MAX
                && full_dims.len() >= 2
            {
                let mut size = sizes.remove(0);
                for more in &sizes {
                    size.outer_names.extend(&more.outer_names);
                }
                let dims = (full_dims.iter().enumerate().skip(1))
                    .map(|(i, &d)| (!var_at.contains(&i)).then_some(d))
                    .collect();
                size.vm = Some(super::function::VmParam {
                    sym: idx,
                    base: ty,
                    dims,
                    more: sizes.iter().map(|s| s.at.clone()).collect(),
                    levels: 1,
                });
                self.param_sizes.push(size);
            }
            if idx != usize::MAX {
                // Always overwrite, even with 0, so a rebinding of a
                // name that previously carried a multi-dim shape (a
                // struct field, an outer-scope local, etc.) doesn't
                // inherit the stale shape. C99 6.2.1 identifier
                // scopes: each new binding starts fresh, so any
                // per-symbol shape metadata must be cleared when the
                // binding's scope begins.
                if !in_group {
                    self.record_prior_shape(idx);
                }
                self.symbols[idx].inner_array_size = inner_dim;
                self.symbols[idx].array_dims = if full_dims.len() >= 2 {
                    full_dims
                } else {
                    alloc::vec::Vec::new()
                };
            }
            if param_ctx {
                use crate::badc_codegen::types::{CONST_BIT, RESTRICT_BIT};
                self.pending.param_array_quals = array_quals;
                self.pending.declarator_outer_restrict = array_quals & RESTRICT_BIT != 0;
                self.pending.declarator_outer_const = array_quals & CONST_BIT != 0;
            }
        } else if idx != usize::MAX {
            // No `[` suffix at all -- the declarator is a scalar or
            // pointer. Same rationale as above: scrub any stale
            // multi-dim metadata carried over from an earlier
            // binding of the same name. A pointer over an array
            // typedef needs no symbol-side shape: the leading-`*`
            // epilogue already folded the array layer into the type.
            self.record_prior_shape(idx);
            self.symbols[idx].inner_array_size = 0;
            self.symbols[idx].array_dims = alloc::vec::Vec::new();
        }

        // GNU C / C23: an attribute-specifier-list may trail the declarator
        // (`T x[N] __attribute__((aligned(8)))` or `T x[N] [[...]]`); it does
        // not change c5's type tag. Consume it so the caller resumes at
        // `=` / `,` / `;`.
        while self.at_attribute_specifier() {
            self.skip_attribute_specifiers()?;
        }

        Ok((idx, ty, array_size, own_levels))
    }

    /// The bounds below an array's outermost one, each a positive constant.
    fn parse_inner_bounds(&mut self, param_ctx: bool) -> Result<alloc::vec::Vec<i64>, C5Error> {
        let mut dims = alloc::vec::Vec::new();
        while self.lex.tk == Token::Brak {
            self.next()?;
            // Same C99 6.7.5.3p7 qualifier-skip as the leading
            // dimension; applies to every trailing dimension too.
            while self.lex.tk == Token::Static || self.lex.tk == Token::TypeQual {
                self.next()?;
            }
            if self.lex.tk == ']' {
                return Err(self.unknown_size_element_err());
            }
            let Some(m) = self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())?
            else {
                // A parameter's inner bound may be variable: the adjusted
                // parameter points to a variable-length array whose bounds
                // the definition evaluates on entry (C99 6.9.1p10).
                if param_ctx {
                    let size = self.parse_param_array_size()?;
                    self.consume(b']', "close bracket expected in array declarator")?;
                    self.pending.vm_param_bounds.push((dims.len(), size));
                    dims.push(-1);
                    continue;
                }
                // A non-constant inner dimension makes the whole
                // object a variably-modified type (C99 6.7.6.2); c5's
                // stride model is compile-time only, so reject it
                // cleanly rather than miscompile the row stride.
                if self.pending.vla_allowed || param_ctx {
                    let ty = self.peek_expr_type()?;
                    self.require_integer_size(ty)?;
                    return Err(self.compile_err(
                        Code::UNSUPPORTED,
                        "a non-constant inner array dimension is not supported",
                    ));
                }
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "constant integer expected in array declarator",
                ));
            };
            if m <= 0 {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("array dimension must be positive (got {m})"),
                ));
            }
            if self.lex.tk != ']' {
                return Err(
                    self.compile_err(Code::SYNTAX, "close bracket expected in array declarator")
                );
            }
            self.next()?;
            dims.push(m);
        }
        Ok(dims)
    }
}
