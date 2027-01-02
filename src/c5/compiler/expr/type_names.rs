//! Type names, generic selection, and unevaluated operands.

use alloc::format;
use alloc::vec::Vec;

use super::{
    C5Error, Code, Compiler, Derivation, FnType, FnTypeName, Token, TypeName, TypeNameBound,
    VmBound, is_struct_ty, struct_id_of, struct_ptr_depth,
};

/// The type a type name derives, from its base type outward.
struct DerivedType {
    /// The tag; the element's when `dims` is not empty.
    ty: i64,
    /// Bounds of the array the type is, outermost first.
    dims: alloc::vec::Vec<i64>,
    /// Of `dims`, how many `fn_ty`'s depth counts.
    own_bounds: usize,
    fn_ty: Option<FnTypeName>,
    /// The type is `fn_ty` itself, whose tag is pre-decayed.
    is_function: bool,
    fn_ptr_indirection: Option<i64>,
    ptr_levels: i64,
    /// The variable-length array the type is or is derived from.
    vla: Option<VmBound>,
    /// The type is that array itself, not derived from it.
    vla_value: bool,
}

impl Compiler {
    /// C11 6.5.1.1 `_Generic(controlling-expr, T1: e1, ..., default: eN)`.
    /// The controlling expression is parsed for its type only and its
    /// emitted state rewound; the association list is scanned by bracket
    /// depth to select, each other expression is then parsed unevaluated,
    /// and the selected one is parsed live, through a lexer snapshot taken
    /// at its start.
    pub(in crate::c5::compiler) fn parse_generic_selection(&mut self) -> Result<(), C5Error> {
        let after = self.generic_select_to_winner()?;
        self.expr_or_void(Token::Assign as i64)?;
        self.resume_after_generic(after)
    }

    /// Resume past a `_Generic` once `,` or `)` ends the selected expression.
    pub(in crate::c5::compiler) fn resume_after_generic(
        &mut self,
        after: crate::c5::lexer::LexerSnapshot,
    ) -> Result<(), C5Error> {
        if self.lex.tk != ',' && self.lex.tk != ')' {
            return Err(self.generic_association_error());
        }
        self.restore_lex(after);
        Ok(())
    }

    fn generic_association_error(&self) -> C5Error {
        self.compile_err(
            Code::SYNTAX,
            format!(
                "expected `,` or `)` after generic association (got {})",
                crate::c5::token::describe(self.lex.tk)
            ),
        )
    }

    /// Shared front half of `_Generic` for the runtime and constant
    /// paths. Consumes `_Generic ( controlling , assoc-list )`, selects
    /// the association, and leaves the lexer positioned at the selected
    /// expression's first token so the caller can parse it with either
    /// the runtime or the constant grammar. Returns the lexer snapshot
    /// just past the closing `)`, to restore after parsing the winner.
    pub(in crate::c5::compiler) fn generic_select_to_winner(
        &mut self,
    ) -> Result<crate::c5::lexer::LexerSnapshot, C5Error> {
        self.next()?; // _Generic
        self.consume(b'(', "`(` expected after `_Generic`")?;

        // The lexer appends string-literal bytes to the data section as it
        // scans the associations; they are rewound before the selected
        // expression is parsed.
        let data_start = self.data.len();
        let statics = self.pending_block_static_syms.len();

        // Controlling expression: recover its type as lvalue conversion
        // leaves it (6.5.1.1p2), discard everything the parse pushed
        // (unevaluated per the same paragraph).
        // A function designator converts to a pointer to the function.
        let (ctrl_ty, ctrl_fn) = self.discard_operand(
            |c| c.expr_or_void(Token::Assign as i64),
            |c| {
                let f = c.ast_acc.and_then(|id| c.expr_fn(id));
                (
                    c.quals.unqualified_version_ty(c.ty),
                    f.map(|(f, d)| (f, d.max(1))),
                )
            },
        )?;
        self.consume(b',', "`,` expected after `_Generic` controlling expression")?;

        // A type match wins over `default` in any order (6.5.1.1p3). The
        // snapshot is taken at the `:`, before the expression's first token
        // is lexed, so re-lexing appends its string data after the rewind.
        let mut winner = None;
        let mut default_assoc = None;
        // The names each association mentions, and whether it is the type
        // match (`Some(true)`) or the `default` (`Some(false)`).
        let mut mentions: Vec<(Option<bool>, Vec<usize>)> = Vec::new();
        // Each association's expression, from its `:`.
        let mut exprs = Vec::new();
        loop {
            let mut role = None;
            if self.lex.tk == Token::Default {
                self.next()?; // default
                if default_assoc.is_none() {
                    default_assoc = Some(self.lex.snapshot());
                    role = Some(false);
                }
                exprs.push(self.lex.snapshot());
                self.consume(b':', "`:` expected after `default`")?;
            } else {
                // An array type never matches: the controlling expression's
                // array decayed. A function type matches by C99 6.7.5.3p15.
                let assoc = self.parse_type_name()?;
                // C11 6.5.1.1p2: no variably modified association type.
                if assoc.vla.is_some() {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "a generic association type may not be variably modified",
                    ));
                }
                let ctrl = ctrl_fn.as_ref().map(|(f, d)| (f, *d));
                let is_match = winner.is_none()
                    && assoc.dims.is_empty()
                    && self.tags_compatible(ctrl_ty, assoc.ty)
                    && self.value_fn_types_compatible(
                        ctrl,
                        assoc.fn_ty.as_ref().map(|f| f.at_depth()),
                    );
                if is_match {
                    winner = Some(self.lex.snapshot());
                    role = Some(true);
                }
                exprs.push(self.lex.snapshot());
                self.consume(b':', "`:` expected after generic association type")?;
            }
            let names = self.skip_generic_assoc_expr()?;
            mentions.push((role, names));
            if self.lex.tk == ',' {
                self.next()?;
                continue;
            }
            break;
        }
        self.consume(b')', "`)` expected to close `_Generic`")?;
        let after = self.lex.snapshot();
        let chosen = Some(winner.is_some());
        let mut unselected = Vec::new();
        for ((role, names), at) in mentions.into_iter().zip(exprs) {
            if role != chosen {
                names
                    .into_iter()
                    .for_each(|idx| self.mark_unevaluated_use(idx));
                unselected.push(at);
            }
        }

        let Some(chosen) = winner.or(default_assoc) else {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                "no `_Generic` association matches the controlling type",
            ));
        };
        // The other expressions are expressions of the unit all the same,
        // unevaluated (6.5.1.1p3): they are parsed for their diagnostics.
        for at in unselected {
            self.truncate_data(data_start);
            self.retire_block_statics(statics);
            self.restore_lex(at);
            self.next()?;
            self.discard_unevaluated_expr()?;
            if self.lex.tk != ',' && self.lex.tk != ')' {
                return Err(self.generic_association_error());
            }
        }
        // Drop the data the scan appended, then position at the selected
        // association's `:`; the following `next` re-lexes its first
        // token, appending any string data at `data_start`.
        self.truncate_data(data_start);
        self.retire_block_statics(statics);
        self.restore_lex(chosen);
        self.next()?; // the `:` -> the expression's first token
        Ok(after)
    }

    /// Parse one assignment-expression unevaluated and drop the code,
    /// relocations and AST it emitted; the lexer stays past it. The value
    /// is the integer constant the expression is, if it is one.
    pub(in crate::c5::compiler) fn discard_unevaluated_expr(
        &mut self,
    ) -> Result<Option<i64>, C5Error> {
        let node = self.discard_unevaluated_node()?;
        Ok(node.and_then(|e| self.expr_const_int(e)))
    }

    /// [`Self::discard_unevaluated_expr`], answering the node it parsed.
    pub(in crate::c5::compiler) fn discard_unevaluated_node(
        &mut self,
    ) -> Result<Option<crate::c5::ast::ExprId>, C5Error> {
        Ok(self.discard_unevaluated_typed()?.0)
    }

    /// [`Self::discard_unevaluated_node`] with the expression's type.
    pub(in crate::c5::compiler) fn discard_unevaluated_typed(
        &mut self,
    ) -> Result<(Option<crate::c5::ast::ExprId>, i64), C5Error> {
        self.discard_operand(
            |c| c.expr_or_void(Token::Assign as i64),
            |c| (c.ast_acc, c.ty),
        )
    }

    /// Parse one assignment-expression for its type only. The lexer
    /// position and every emitted artifact (code, data, relocs, AST)
    /// are rewound, as for a `_Generic` controlling expression (C99
    /// 6.5.1.1p2 unevaluated semantics).
    pub(in crate::c5::compiler) fn peek_expr_type(&mut self) -> Result<i64, C5Error> {
        let snap = self.mark_parse();
        let ty = self.discard_operand(|c| c.expr_or_void(Token::Assign as i64), |c| c.ty);
        self.rewind_parse(snap);
        ty
    }

    /// Parse `__builtin_types_compatible_p ( type-name , type-name )`
    /// (GCC) and return 1 when the two type names are compatible (flat
    /// tags equal once the qualifiers on the types themselves are
    /// dropped; a pointee's qualification is compared), else 0. The
    /// leading keyword has been consumed.
    pub(in crate::c5::compiler) fn parse_types_compatible_p(&mut self) -> Result<i64, C5Error> {
        self.consume(b'(', "`(` expected after `__builtin_types_compatible_p`")?;
        let a = self.parse_type_name()?;
        self.consume(b',', "`,` expected between type names")?;
        let b = self.parse_type_name()?;
        self.consume(b')', "`)` expected after `__builtin_types_compatible_p`")?;
        // C99 6.7.6.2: an array type and a pointer type are never
        // compatible, even when the element / pointee coincide -- the flat
        // type collapses both to the element pointer, so the recorded
        // dimensions carry the array-vs-pointer distinction a compile-time
        // element-count macro depends on. The flat tag likewise holds only
        // a function type's return type, so the signature settles the rest.
        let (fa, fb) = (a.fn_ty.as_ref(), b.fn_ty.as_ref());
        Ok((self.tags_compatible(
            self.quals.unqualified_version_ty(a.ty),
            self.quals.unqualified_version_ty(b.ty),
        ) && array_dims_match(&a.dims, &b.dims)
            && self.value_fn_types_compatible(fa.map(|f| f.at_depth()), fb.map(|f| f.at_depth())))
            as i64)
    }

    /// Flat-tag compatibility for `_Generic` association selection and
    /// `__builtin_types_compatible_p`: equal tags (a qualifier on the
    /// type itself is the caller's to drop, a pointee's is compared), or
    /// pointers at equal depth to array
    /// pointees whose element types match and whose bounds are
    /// compatible (C99 6.7.5.1p2, 6.7.5.2p6: an unspecified bound is
    /// compatible with any). Distinct bounds or element qualifiers
    /// intern distinct aggregate tags, so the second test is what lets
    /// `T (*)[]` match `T (*)[N]`.
    pub(in crate::c5::compiler) fn tags_compatible(&self, a: i64, b: i64) -> bool {
        self.tags_compatible_as(a, b, false)
    }

    /// [`Self::tags_compatible`] where, with `pointee_unqualified`, the
    /// elements of an array a single-level pointer points to compare
    /// without their own qualifiers: an array's qualifiers are its
    /// elements' (C99 6.7.3p8), and a pointer difference lets the
    /// pointees' differ (6.5.6p3).
    pub(in crate::c5::compiler) fn tags_compatible_as(
        &self,
        a: i64,
        b: i64,
        pointee_unqualified: bool,
    ) -> bool {
        let (a, b) = (self.quals.without_aligns(a), self.quals.without_aligns(b));
        if generic_type_match(a, b) {
            return true;
        }
        let (Some(ia), Some(ib)) = (self.ptr_array_id(a), self.ptr_array_id(b)) else {
            return false;
        };
        // The pointer levels' qualifiers, as `generic_type_match` compares them.
        let quals = |t: i64| {
            crate::badc_codegen::types::without_volatile_bit(
                crate::badc_codegen::types::markers_of(t),
            )
        };
        if struct_ptr_depth(a) != struct_ptr_depth(b) || quals(a) != quals(b) {
            return false;
        }
        let shape = |id| crate::badc_codegen::types::array_shape(&self.structs, id);
        let ((ea, da), (eb, db)) = (shape(ia), shape(ib));
        let unqualified = |ty: i64| match pointee_unqualified && struct_ptr_depth(a) == 1 {
            true => self.quals.unqualified_version_ty(ty),
            false => self.quals.without_aligns(ty),
        };
        generic_type_match(unqualified(ea), unqualified(eb)) && array_dims_match(&da, &db)
    }

    /// `__builtin_offsetof ( type-name , member-designator )` (GCC / C11
    /// 7.19), the keyword consumed; the designator is a member name and
    /// a chain of `.field` and `[index]` steps. Returns `Some(off)` for a
    /// constant offset. Under `allow_runtime` a non-constant subscript
    /// (GNU C extension) makes the offset a `size_t` value emitted onto the
    /// accumulator, and `None` is returned.
    pub(in crate::c5::compiler) fn parse_builtin_offsetof(
        &mut self,
        allow_runtime: bool,
    ) -> Result<Option<i64>, C5Error> {
        use crate::badc_codegen::ir::BinOp;
        self.consume(b'(', "`(` expected after `__builtin_offsetof`")?;
        let ty = self.parse_type_name()?.ty;
        if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                "`__builtin_offsetof` requires a struct or union type",
            ));
        }
        self.consume(b',', "`,` expected after the `__builtin_offsetof` type")?;
        // Resolve the leading member and then each `.field` / `[index]` step,
        // accumulating the byte offset. `cur_ty` / `cur_dims` track the
        // element type and remaining array dimensions of the current member.
        let field_dims = |f: &crate::badc_codegen::types::StructField| -> alloc::vec::Vec<i64> {
            if !f.array_dims.is_empty() {
                f.array_dims.clone()
            } else if f.array_size > 0 {
                alloc::vec![f.array_size]
            } else {
                alloc::vec![]
            }
        };
        let mut offset: i64 = 0;
        // Set once a non-constant subscript term has been emitted onto the
        // accumulator; later runtime terms add to it, and the constant
        // `offset` is added at the end.
        let mut have_runtime = false;
        let mut sid = struct_id_of(ty);
        let f = self.offsetof_member(sid)?;
        offset += f.offset as i64;
        let mut cur_ty = f.ty;
        let mut cur_dims = field_dims(&f);
        loop {
            if self.lex.tk == Token::Dot {
                self.next()?;
                if !cur_dims.is_empty() || !is_struct_ty(cur_ty) || struct_ptr_depth(cur_ty) != 0 {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        "`.` in `__builtin_offsetof` on a non-struct member",
                    ));
                }
                sid = struct_id_of(cur_ty);
                let f = self.offsetof_member(sid)?;
                offset += f.offset as i64;
                cur_ty = f.ty;
                cur_dims = field_dims(&f);
            } else if self.lex.tk == Token::Brak {
                self.next()?;
                // The row stride: the product of the dimensions below this one
                // times the element size. A flexible or zero-length trailing array
                // records no dimension; its stride is the element's size.
                let inner: i64 = if cur_dims.is_empty() {
                    1
                } else {
                    cur_dims[1..].iter().product::<i64>().max(1)
                };
                let stride = inner * self.size_of_type(cur_ty) as i64;
                match self.try_parse_constant_dim()? {
                    Some(idx) => offset += idx * stride,
                    None => {
                        // A runtime array subscript contributes
                        // `(size_t)i * stride`; multiple runtime subscripts sum.
                        if !allow_runtime {
                            return Err(self.compile_err(
                                Code::CONSTANT_EXPRESSION,
                                "constant integer expected in `__builtin_offsetof` subscript",
                            ));
                        }
                        if have_runtime {
                            self.ast_psh();
                        }
                        self.expr(Token::Assign as i64)?;
                        self.ast_apply_assign_conv(self.size_t_ty());
                        self.ty = self.size_t_ty();
                        self.emit_binop_with_imm(BinOp::Mul, stride);
                        if have_runtime {
                            self.ast_binop(BinOp::Add);
                        }
                        have_runtime = true;
                    }
                }
                self.consume(b']', "`]` expected after `__builtin_offsetof` subscript")?;
                if !cur_dims.is_empty() {
                    cur_dims.remove(0);
                }
            } else {
                break;
            }
        }
        self.consume(b')', "`)` expected after `__builtin_offsetof`")?;
        if have_runtime {
            if offset != 0 {
                self.emit_binop_with_imm(BinOp::Add, offset);
            }
            let size_ty = self.size_t_ty();
            self.ty = size_ty;
            self.renormalize_to_width(size_ty);
            return Ok(None);
        }
        Ok(Some(offset))
    }

    /// Consume one member name and return its `StructField` in struct `sid`.
    fn offsetof_member(
        &mut self,
        sid: usize,
    ) -> Result<crate::badc_codegen::types::StructField, C5Error> {
        if self.lex.tk != Token::Id {
            return Err(
                self.compile_err(Code::SYNTAX, "member name expected in `__builtin_offsetof`")
            );
        }
        let name = self.symbols[self.lex.curr_id_idx].name.clone();
        self.warn_deprecated_member(sid, &name, self.site());
        self.next()?;
        self.structs[sid]
            .fields
            .iter()
            .find(|f| f.name == name)
            .cloned()
            .ok_or_else(|| {
                self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!("struct {} has no member {name}", self.structs[sid].name),
                )
            })
    }

    /// C99 6.7.6 type-name: a specifier-qualifier-list and an optional
    /// abstract declarator, entered on the first specifier and left on the
    /// token after the declarator. The type carriers the base parse seeds
    /// are consumed here, so none reaches a following declarator.
    pub(in crate::c5::compiler) fn parse_type_name(&mut self) -> Result<TypeName, C5Error> {
        // A type name's attributes are its own (C99 6.7.6): none of the
        // enclosing declaration's applies to it, and none of its leaves it.
        let outer = core::mem::take(&mut self.pending.attrs);
        let r = self.parse_type_name_inner();
        self.settle_deprecated(None);
        self.pending.attrs = outer;
        let t = r?;
        self.check_ptr32_placement(t.ty)?;
        Ok(t)
    }

    fn parse_type_name_inner(&mut self) -> Result<TypeName, C5Error> {
        self.pending.typeof_operand_was_array = false;
        self.pending.clear_base_array();
        // The typedef the specifiers name, kept apart from an enclosing
        // declaration's.
        let outer = self.pending.spell_base_typedef.take();
        let base = self.parse_type_name_base();
        let typedef = core::mem::replace(&mut self.pending.spell_base_typedef, outer);
        let base = base?;
        let is_function = core::mem::take(&mut self.pending.base_is_function_type);
        let base_fn = self.pending.fn_ptr_type.take();
        self.pending.fn_ptr_ret_indirection = 0;
        let fn_ptr_indirection = self.pending.fn_ptr_indirection.take();
        let type_align = core::mem::take(&mut self.pending.type_align);
        let base_extent = core::mem::take(&mut self.pending.typedef_base_array_size);
        let base_dims = core::mem::take(&mut self.pending.typedef_base_array_dims);
        let base_zero_len = core::mem::take(&mut self.pending.typedef_base_zero_len);
        let dims = if base_extent == 0 && !base_zero_len {
            alloc::vec::Vec::new()
        } else if !base_dims.is_empty() {
            // A typedef of unknown size records its outer bound as 0.
            let mut dims = base_dims;
            if base_extent < 0 && !base_zero_len && dims[0] == 0 {
                dims[0] = -1;
            }
            dims
        } else if base_zero_len {
            alloc::vec![0]
        } else {
            alloc::vec![if base_extent > 0 { base_extent } else { -1 }]
        };
        // An array typedef's bounds are levels above its element's function
        // type, as a declared bound is.
        let fn_ty = fn_ptr_indirection.map(|depth| FnTypeName {
            ptr_depth: if is_function {
                0
            } else {
                depth.max(0) as usize
            } + dims.len(),
            f: base_fn.unwrap_or_default(),
        });
        let vla_value = dims.is_empty() && self.vla_value_slot(base).is_some();
        let tk = self.lex.tk;
        let declarator = tk == Token::MulOp || tk == Token::Brak || tk == '(';
        let mut t = DerivedType {
            ty: base,
            own_bounds: dims.len(),
            dims,
            fn_ty,
            is_function,
            fn_ptr_indirection,
            ptr_levels: 0,
            vla: None,
            vla_value,
        };
        // The leading pointers are the declarator's last derivations, so
        // they apply to the base type first (C99 6.7.5.1).
        while self.lex.tk == Token::MulOp {
            self.next()?;
            self.derive_pointer(&mut t);
            let mut uptr = false;
            while self.lex.tk == Token::TypeQual {
                t.ty = self.apply_pointer_qualifier(t.ty, &mut uptr)?;
            }
        }
        if self.lex.tk == '(' {
            let abs = self.paren_declarator()?;
            self.apply_derivations(&mut t, abs)?;
        }
        // Abstract array declarator `T []` / `T [N]`, outermost bound first;
        // an array typedef base supplies the inner bounds.
        let mut outer = alloc::vec::Vec::new();
        while self.lex.tk == Token::Brak {
            self.next()?;
            let n = self.parse_type_name_bound()?;
            if self.lex.tk != ']' {
                return Err(
                    self.compile_err(Code::SYNTAX, "close bracket expected in an array type name")
                );
            }
            self.next()?;
            outer.push(n);
        }
        for n in outer.into_iter().rev() {
            match n {
                TypeNameBound::Fixed(n) => self.derive_array(&mut t, n)?,
                TypeNameBound::Runtime(dim) => self.derive_runtime_array(&mut t, dim)?,
            }
        }
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth -= t.own_bounds;
            // A specifier's convention names the function type the type
            // leads to, as a declaration's does.
            if let Some(conv) = self.add_conv(f.f.named_conv(), self.pending.attrs.call_conv)? {
                (f.f.conv, f.f.conv_named) = (conv, true);
            }
        }
        Ok(TypeName {
            base,
            typedef,
            declarator,
            ty: t.ty,
            dims: t.dims,
            ptr_levels: t.ptr_levels,
            fn_ty: t.fn_ty,
            fn_ptr_indirection: t.fn_ptr_indirection,
            type_align,
            vla: t.vla,
            is_vla: t.vla_value,
        })
    }

    /// The parenthesized part of an abstract declarator at its `(`: a
    /// nested declarator or a function's parameter list (C99 6.7.6).
    fn paren_declarator(
        &mut self,
    ) -> Result<crate::c5::compiler::declarator::AbstractDecl, C5Error> {
        if !self.paren_opens_param_type_list() {
            return self.parse_abstract_ptr_declarator(true);
        }
        self.next()?;
        let pp = self.parse_type_name_params()?;
        let derivations = alloc::vec![Derivation::Function(Some(alloc::boxed::Box::new(pp)), None)];
        Ok(crate::c5::compiler::declarator::AbstractDecl { derivations })
    }

    /// Apply `abs`'s derivations to `t`, nearest the identifier last.
    fn apply_derivations(
        &mut self,
        t: &mut DerivedType,
        abs: crate::c5::compiler::declarator::AbstractDecl,
    ) -> Result<(), C5Error> {
        for step in abs.derivations.into_iter().rev() {
            match step {
                Derivation::Pointer(quals) => {
                    self.derive_pointer(t);
                    t.ty = self.quals.apply_qual_bits(t.ty, quals);
                }
                Derivation::Array(n) => self.derive_array(t, n)?,
                Derivation::RuntimeArray(dim) => self.derive_runtime_array(t, dim)?,
                Derivation::Function(pp, conv) => self.derive_function(t, pp.map(|p| *p), conv)?,
            }
        }
        Ok(())
    }

    /// A constant expression's type name derived through the parenthesized
    /// abstract declarator at the cursor; no bound may vary (C99 6.6p6).
    pub(in crate::c5::compiler) fn derive_const_declarator(
        &mut self,
        ty: i64,
        dims: alloc::vec::Vec<i64>,
        (fn_ty, is_function): (Option<(FnType, i64)>, bool),
    ) -> Result<crate::c5::compiler::const_expr::ConstTypeName, C5Error> {
        let abs = self.paren_declarator()?;
        if abs
            .derivations
            .iter()
            .any(|d| matches!(d, Derivation::RuntimeArray(_)))
        {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "a variably modified type in a constant expression",
            ));
        }
        let mut t = DerivedType {
            ty,
            own_bounds: dims.len(),
            dims,
            fn_ptr_indirection: fn_ty.as_ref().map(|&(_, d)| d),
            fn_ty: fn_ty.map(|(f, d)| FnTypeName {
                ptr_depth: if is_function { 0 } else { d as usize },
                f,
            }),
            is_function,
            ptr_levels: 0,
            vla: None,
            vla_value: false,
        };
        self.apply_derivations(&mut t, abs)?;
        let fn_ty = t
            .fn_ty
            .map(|f| (f.f, f.ptr_depth as i64 - t.own_bounds as i64));
        Ok(crate::c5::compiler::const_expr::ConstTypeName {
            ty: t.ty,
            dims: t.dims,
            object_is_const: self.quals.is_const_object_ty(t.ty),
            fn_ty,
            is_function: t.is_function,
        })
    }

    /// The bound of an array type name at the cursor, `]` not consumed: a
    /// constant, `-1` when omitted, or the expression of a variable-length
    /// array's bound, which C99 6.7.5.2p2 admits only at block scope.
    pub(in crate::c5::compiler) fn parse_type_name_bound(
        &mut self,
    ) -> Result<TypeNameBound, C5Error> {
        if self.lex.tk == ']' {
            return Ok(TypeNameBound::Fixed(-1));
        }
        if let Some(n) = self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())? {
            if n < 0 {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "array dimension in a type name must not be negative",
                ));
            }
            return Ok(TypeNameBound::Fixed(n));
        }
        if !self.in_function_body() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "a variably modified type is only allowed at block scope",
            ));
        }
        let saved_ty = self.ty;
        self.expr(Token::Assign as i64)?;
        self.require_integer_size(self.ty)?;
        self.ty = saved_ty;
        match self.ast_acc.take() {
            Some(dim) => Ok(TypeNameBound::Runtime(dim)),
            None => Err(self.compile_err(Code::SYNTAX, "array bound expected in a type name")),
        }
    }

    /// A pointer to the type `t` holds. The first one above a function type
    /// is the level its pre-decayed tag already has; one above an array
    /// folds the bounds into the aggregate-backed pointee (C99 6.7.7p3).
    fn derive_pointer(&mut self, t: &mut DerivedType) {
        t.vla_value = false;
        if t.is_function {
            t.is_function = false;
        } else {
            if !t.dims.is_empty() {
                t.ty = self.array_agg_type(t.ty, &t.dims);
                t.dims.clear();
                t.own_bounds = 0;
            }
            t.ty = self.ptr_level(t.ty);
            if let Some(fpi) = t.fn_ptr_indirection.as_mut() {
                *fpi += 1;
            }
        }
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
        t.ptr_levels += 1;
    }

    /// An array of `n` of the type `t` holds; only its outermost bound may
    /// be unspecified, and its element is complete and no function (C99
    /// 6.7.5.2p1).
    fn derive_array(&mut self, t: &mut DerivedType, n: i64) -> Result<(), C5Error> {
        if t.is_function {
            return Err(self.compile_err(Code::INVALID_DECLARATION, "array of functions"));
        }
        if t.vla_value {
            if n < 0 {
                return Err(self.unknown_size_element_err());
            }
            let (pos, ty) = (self.ast_src_pos(), self.size_t_ty());
            let dim = self
                .ast
                .push_expr(crate::c5::ast::Expr::IntLit { val: n, ty }, pos);
            self.derive_array_of_vla(t, dim);
            return Ok(());
        }
        t.dims.insert(0, n);
        self.require_complete_elements(t.ty, &t.dims)?;
        t.own_bounds += 1;
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
        Ok(())
    }

    /// A variable-length array of the type `t` holds, `dim` elements long
    /// (C99 6.7.5.2p4): its size is stored in a frame slot when the type
    /// name is evaluated, and the constant inner bounds fold into the
    /// element. Only the outermost bound may be variable.
    fn derive_runtime_array(
        &mut self,
        t: &mut DerivedType,
        dim: crate::c5::ast::ExprId,
    ) -> Result<(), C5Error> {
        if t.is_function {
            return Err(self.compile_err(Code::INVALID_DECLARATION, "array of functions"));
        }
        if t.vla_value {
            self.derive_array_of_vla(t, dim);
            return Ok(());
        }
        let mut dims = alloc::vec![-1];
        dims.extend_from_slice(&t.dims);
        self.require_complete_elements(t.ty, &dims)?;
        let elem = if t.dims.is_empty() {
            t.ty
        } else {
            self.array_agg_type(t.ty, &t.dims)
        };
        let (ty, bound) = self.vla_bound_type(elem, dim);
        t.ty = ty;
        t.dims.clear();
        t.own_bounds = 0;
        t.vla_value = true;
        t.vla = Some(bound);
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
        Ok(())
    }

    /// An array of `dim` of the variable-length array type `t` holds: another
    /// one, whose size store runs after the element's, which it reads.
    fn derive_array_of_vla(&mut self, t: &mut DerivedType, dim: crate::c5::ast::ExprId) {
        let (ty, bound) = self.vla_bound_type(t.ty, dim);
        let inner = t.vla.take().expect("a variable-length array type's bound");
        let (pos, size_t) = (self.ast_src_pos(), self.size_t_ty());
        let both = crate::c5::ast::Expr::Comma {
            lhs: inner.store,
            rhs: bound.store,
            ty: size_t,
        };
        let store = self.ast.push_expr(both, pos);
        t.ty = ty;
        t.vla = Some(VmBound {
            slot: bound.slot,
            store,
        });
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
    }

    /// The variable-length array type of `dim` elements of `elem`, and the
    /// store of its byte count into the frame slot the type reads, which
    /// runs where the declaration or type name is evaluated (C99 6.7.5.2p4).
    /// An element of variable-length array type contributes the byte count
    /// its own slot holds.
    pub(in crate::c5::compiler) fn vla_bound_type(
        &mut self,
        elem: i64,
        dim: crate::c5::ast::ExprId,
    ) -> (i64, VmBound) {
        let scale = self.element_bytes(elem);
        let slot = self.reserve_slots(1);
        let size_t = self.size_t_ty();
        let pos = self.ast_src_pos();
        use crate::c5::ast::Expr;
        let count = self.ast.push_expr(
            Expr::Cast {
                child: dim,
                to_ty: size_t,
            },
            pos,
        );
        let size = self.ast.push_expr(
            Expr::Binary {
                op: crate::badc_codegen::ir::BinOp::Mul,
                lhs: count,
                rhs: scale,
                ty: size_t,
            },
            pos,
        );
        let store = self.ast.push_expr(
            Expr::CompoundLiteral {
                slot_off: slot,
                ty: size_t,
                array_size: 0,
                init: crate::c5::ast::LocalInit::Scalar(size),
            },
            pos,
        );
        self.vla_type_sizes.insert(slot, size);
        (self.vla_array_type(elem, slot), VmBound { slot, store })
    }

    /// The byte count of one `elem`, as a `size_t` expression: the frame slot
    /// of a variable-length array type, else the constant size.
    pub(in crate::c5::compiler) fn element_bytes(&mut self, elem: i64) -> crate::c5::ast::ExprId {
        use crate::c5::ast::Expr;
        let pos = self.ast_src_pos();
        match self.vla_value_slot(elem) {
            Some(size_slot) => self.ast.push_expr(Expr::VlaSizeof { size_slot }, pos),
            None => {
                let val = self.size_of_type(elem) as i64;
                let ty = self.size_t_ty();
                self.ast.push_expr(Expr::IntLit { val, ty }, pos)
            }
        }
    }

    /// A function returning the type `t` holds, on convention `conv`, which
    /// is spelled as that type one pointer level up; the function type `t`
    /// leads to becomes the returned pointer's (C99 6.7.5.3p1: no array or
    /// function result).
    fn derive_function(
        &mut self,
        t: &mut DerivedType,
        params: Option<crate::c5::compiler::function::ParsedParams>,
        conv: Option<crate::badc_codegen::target::CallConv>,
    ) -> Result<(), C5Error> {
        if t.is_function || !t.dims.is_empty() || t.vla_value {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "function returning an array or a function",
            ));
        }
        let ret = t
            .fn_ty
            .take()
            .map(|f| (alloc::boxed::Box::new(f.f), f.ptr_depth as i64));
        let f = FnType {
            params: params.map(|p| p.fn_params()).unwrap_or_default(),
            conv: conv.unwrap_or_default(),
            conv_named: conv.is_some(),
            ret,
            block: false,
        };
        t.fn_ty = Some(FnTypeName { ptr_depth: 0, f });
        t.ty = self.ptr_level(t.ty);
        t.is_function = true;
        t.fn_ptr_indirection = Some(1);
        Ok(())
    }

    /// The parameter list of an abstract function declarator, entered
    /// after its `(`. C99 6.2.1p4: parameter names in a type name have no
    /// scope, so their types are recorded without binding the names.
    fn parse_type_name_params(
        &mut self,
    ) -> Result<crate::c5::compiler::function::ParsedParams, C5Error> {
        let saved = self.pending.parsing_fn_ptr_proto;
        self.pending.parsing_fn_ptr_proto = true;
        let pp = self.parse_function_params();
        self.pending.parsing_fn_ptr_proto = saved;
        pp
    }

    /// Advance the lexer past one generic association's expression to
    /// the terminating top-level `,` or `)`, tracking bracket depth so
    /// commas and parens inside the expression do not end the scan, and
    /// return the declared names it mentions, member names aside.
    fn skip_generic_assoc_expr(&mut self) -> Result<Vec<usize>, C5Error> {
        let mut depth = 0i32;
        let mut conditionals = 0i32;
        let (mut names, mut member) = (Vec::new(), false);
        loop {
            let tk = self.lex.tk;
            if depth == 0 && (tk == ',' || tk == ')') {
                return Ok(names);
            }
            if tk == 0 {
                return Err(self.generic_association_error());
            }
            if tk == Token::Id && !member && self.symbols[self.lex.curr_id_idx].class != 0 {
                names.push(self.lex.curr_id_idx);
            }
            member = tk == Token::Dot || tk == Token::Arrow;
            // No expression holds a type name, `default` or an unpaired `:`
            // outside brackets; one here starts the next association.
            if depth == 0 {
                if tk == Token::Cond {
                    conditionals += 1;
                } else if tk == ':' && conditionals > 0 {
                    conditionals -= 1;
                } else if tk == ':' || tk == Token::Default || self.lex_is_type_start() {
                    return Err(self.generic_association_error());
                }
            }
            // The lexer emits `Token::Brak` for a subscript `[` (not the
            // raw `[` byte), so an arm containing `&x[i]` must count it or
            // the bracket depth unbalances and the scan stops at the wrong
            // `)` / `,`.
            if tk == '(' || tk == '[' || tk == Token::Brak || tk == '{' {
                depth += 1;
            } else if tk == ')' || tk == ']' || tk == '}' {
                depth -= 1;
            }
            self.next()?;
        }
    }
}

/// C11 6.5.1.1p2 type match for a generic association: compare the flat
/// type tags without the conservative [`VOLATILE_BIT`](crate::badc_codegen::types::VOLATILE_BIT). `unsigned`-ness,
/// each level's qualifiers and the pointer level / aggregate
/// identity stay significant, so `unsigned int`, `const T *`,
/// `T *volatile *` and `T **` select distinct associations; an
/// enumerated type matches itself and its integer type.
fn generic_type_match(ctrl: i64, assoc: i64) -> bool {
    use crate::badc_codegen::types::{enum_compatible, without_volatile_bit};
    enum_compatible(without_volatile_bit(ctrl), without_volatile_bit(assoc))
}

/// C99 6.7.5.2p6 array compatibility: two array types are compatible when
/// they have the same rank and, for each dimension where both bounds are
/// specified, the bounds agree. An unspecified bound (`-1`) matches any.
/// A rank mismatch also covers array-vs-non-array, since a non-array type
/// name has rank 0. The flat type tag does not carry the element type of
/// an inner dimension, so the rank comparison stands in for it: `int[2][3]`
/// and `int[]` differ in rank and are correctly incompatible.
fn array_dims_match(a: &[i64], b: &[i64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| *x < 0 || *y < 0 || x == y)
}
