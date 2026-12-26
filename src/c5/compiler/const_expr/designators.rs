//! Addresses of constant objects and reads from their staged representations.

use alloc::format;

use super::{
    C5Error, Category, Code, Compiler, ConstAddr, ConstDesig, ConstRoot, ConstTypeName, ConstVal,
    F128, Token, Ty, add_ptr_level, float_format, is_floating_scalar, is_long_double_ty,
    is_pointer_ty, is_struct_ty, is_struct_value_ty, is_unsigned_ty, narrow_const_int,
    strip_unsigned, struct_id_of, struct_ptr_depth,
};

impl Compiler {
    /// Parse `[n]` after `base` and fold the element read.
    pub(super) fn parse_const_subscript(&mut self, base: ConstVal) -> Result<ConstVal, C5Error> {
        self.next()?;
        let n = self.parse_const_expr_cond_val()?;
        if self.lex.tk != ']' {
            return Err(
                self.compile_err(Code::SYNTAX, "close bracket expected in constant subscript")
            );
        }
        self.next()?;
        self.read_const_pointee(base, n)
    }

    /// Fold `*(p + n)`, the value of `p[n]` or `n[p]` (C99 6.5.2.1p2): a
    /// constant where `p` points into a string literal or into an array
    /// compound literal, and the read has the literal's element type. Any
    /// other read is not a constant.
    pub(super) fn read_const_pointee(
        &mut self,
        p: ConstVal,
        n: ConstVal,
    ) -> Result<ConstVal, C5Error> {
        let (a, n) = match (p, n) {
            (ConstVal::Addr(a), n) | (n, ConstVal::Addr(a)) if n.addr().is_none() => {
                (a, n.as_int())
            }
            _ => return Err(self.nonconst_read()),
        };
        let lit = a
            .root
            .sym()
            .filter(|&s| self.symbols[s].is_compound_literal);
        let (Some(sym), Some(ty)) = (lit, a.pointee) else {
            return Err(self.nonconst_read());
        };
        let ty = self.quals.unqualified_version_ty(ty);
        let size = (self.size_of_type(ty) as i64).max(1);
        let at = a.value.wrapping_add(n.wrapping_mul(size));
        let s = &self.symbols[sym];
        if ty != self.quals.unqualified_version_ty(s.type_)
            || at < s.val
            || at + size > s.val + s.data_byte_size
        {
            return Err(self.nonconst_read());
        }
        self.read_staged_const_element(ty, at, 0)
    }

    fn nonconst_read(&mut self) -> C5Error {
        self.pending.const_expr_nonconst = true;
        self.compile_err(
            Code::CONSTANT_EXPRESSION,
            "a read through this pointer is not a constant expression",
        )
    }

    /// Evaluate the operand of a unary `&` in a constant expression to the
    /// byte address of the designated object (C99 6.6p9). The operand is a
    /// constant lvalue: a pointer value such as `(T*)0` dereferenced by a
    /// chain of `->`/`.`/`[]` designators, at any level of parenthesization.
    /// No expression shape is special-cased -- `((T*)0)->m`, `(((T*)0)->m)`,
    /// nested `.field` chains, and `((char*)0)[N]` all fold through the same
    /// recursive designation grammar.
    /// Fold the operand of a leading `&` (current token) to a constant
    /// address. The result carries the symbol to relocate against, if the
    /// designation is rooted at a named object; `sym == None` is the pure
    /// integer offsetof form. Parentheses and casts around the operand are
    /// transparent because the designation grammar recurses through them, so
    /// `&foo`, `&(foo)`, and `&((T*)0)->m` all fold here.
    pub(in crate::c5::compiler) fn parse_const_address_of(&mut self) -> Result<ConstAddr, C5Error> {
        let line = self.lex.line;
        self.next()?; // consume `&`
        let d = self.parse_const_designation()?;
        if !d.is_lvalue {
            return Err(self.compile_err_at(
                Code::CONSTANT_EXPRESSION,
                line,
                "`&` in a constant expression requires an object designator \
                 such as `((T*)0)->field`",
            ));
        }
        self.reject_automatic_compound_literal_root(d.root)?;
        // GNU C: arithmetic on a pointer to a function counts bytes.
        let elem_size = if d.function {
            1
        } else {
            (self.size_of_type(d.ty) as i64).max(1)
        };
        Ok(ConstAddr {
            value: d.value,
            root: d.root,
            elem_size,
            pointee: (!d.function).then_some(d.ty),
            ty: self.ptr_level(d.ty),
            function: d.function,
        })
    }

    /// Parse and fold a constant designation (see [`ConstDesig`]). Every
    /// parenthesis and designator recursion passes through here, so this
    /// bounds the cascade the way the value grammar is bounded.
    fn parse_const_designation(&mut self) -> Result<ConstDesig, C5Error> {
        self.with_nesting("expression", |c| c.parse_const_designation_inner())
    }

    fn parse_const_designation_inner(&mut self) -> Result<ConstDesig, C5Error> {
        let line = self.lex.line;
        let mut d = self.parse_const_designation_primary()?;
        // Postfix designator chain. Each folds a constant offset onto the
        // running address: `->` dereferences a pointer, `.` selects a
        // sub-member, `[]` indexes a pointer or array element.
        loop {
            if self.lex.tk == Token::Arrow {
                self.next()?;
                if d.is_lvalue {
                    return Err(self.compile_err_at(
                        Code::CONSTANT_EXPRESSION,
                        line,
                        "`->` in a constant expression requires a pointer value",
                    ));
                }
                let struct_ty = self.quals.pointee_ty(d.ty);
                let (off, fty) = self.const_struct_field(struct_ty, line)?;
                d = ConstDesig {
                    value: d.value + off,
                    ty: fty,
                    is_lvalue: true,
                    root: d.root,
                    function: false,
                };
            } else if self.lex.tk == Token::Dot {
                self.next()?;
                if !d.is_lvalue {
                    return Err(self.compile_err_at(
                        Code::CONSTANT_EXPRESSION,
                        line,
                        "`.` in a constant expression requires an object of struct type",
                    ));
                }
                let (off, fty) = self.const_struct_field(d.ty, line)?;
                d = ConstDesig {
                    value: d.value + off,
                    ty: fty,
                    is_lvalue: true,
                    root: d.root,
                    function: false,
                };
            } else if self.lex.tk == Token::Brak {
                self.next()?;
                // C99 6.5.2.1p1: an integer first operand indexes the
                // designation in the brackets, as in `&0[arr]`.
                let n = if !d.is_lvalue && d.root == ConstRoot::None && !is_pointer_ty(d.ty) {
                    let at = "array subscript";
                    self.require_category(d.ty, Category::Integer, Code::INVALID_OPERANDS, at)?;
                    let n = d.value;
                    d = self.parse_const_designation()?;
                    n
                } else {
                    self.parse_const_expr_cond_val()?.as_int()
                };
                if self.lex.tk != ']' {
                    return Err(self.compile_err_at(
                        Code::SYNTAX,
                        line,
                        "close bracket expected in constant subscript",
                    ));
                }
                self.next()?;
                if d.is_lvalue {
                    // Array element `a[N]` at `&a + N*sizeof(elem)`. A field's
                    // `ty` is its element type, so scale by that; an
                    // array-aggregate tag peels one dimension per subscript.
                    let (next_ty, stride) = self.const_subscript_step(d.ty);
                    d = ConstDesig {
                        value: d.value + n * stride,
                        ty: next_ty,
                        is_lvalue: true,
                        root: d.root,
                        function: false,
                    };
                } else {
                    // Pointer index `p[N]` == `*(p+N)`: an lvalue at
                    // `p + N*sizeof(pointee)`.
                    let pointee = self.quals.pointee_ty(d.ty);
                    d = ConstDesig {
                        value: d.value + n * self.size_of_type(pointee) as i64,
                        ty: pointee,
                        is_lvalue: true,
                        root: d.root,
                        function: false,
                    };
                }
            } else {
                break;
            }
        }
        Ok(d)
    }

    /// C99 6.5.2.5p5: a compound literal written inside a function body has
    /// automatic storage duration, so its address is not an address constant
    /// (6.6p9) and cannot initialize an object of static storage duration
    /// (6.7.8p4). One at file scope has static storage duration and stands,
    /// as does one initializing an automatic object, whose initializer need
    /// not be constant. Reading a staged element back is a value, not an
    /// address, and does not reach here.
    pub(in crate::c5::compiler) fn reject_automatic_compound_literal(
        &self,
        sym: usize,
    ) -> Result<(), C5Error> {
        if self.static_duration_init > 0
            && self.in_function_body()
            && self.symbols[sym].is_compound_literal
            && !self.symbols[sym].is_string_literal
        {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "address of a compound literal with automatic storage duration \
                 is not a constant expression",
            ));
        }
        Ok(())
    }

    /// The designation type of an object of element type `elem`: the
    /// array-aggregate tag of its dimensions (`dims` for more than one,
    /// else `count` elements) when it is an array, so `&` of it spans the
    /// whole array and a subscript peels a dimension; `elem` otherwise.
    fn array_desig_ty(&mut self, elem: i64, dims: &[i64], count: i64) -> i64 {
        if dims.len() >= 2 {
            self.array_agg_type(elem, dims)
        } else if count > 0 {
            self.array_agg_type(elem, &[count])
        } else {
            elem
        }
    }

    /// Whether a designation type is an array-aggregate tag.
    fn is_array_desig(&self, ty: i64) -> bool {
        is_struct_ty(ty) && struct_ptr_depth(ty) == 0 && {
            let id = struct_id_of(ty);
            id < self.structs.len() && self.structs[id].is_array
        }
    }

    /// One subscript applied to a designated object: an array-aggregate
    /// tag peels a dimension -- the designated object becomes the row of
    /// the remaining ones (or the element) and the stride is its size.
    /// Any other type designates by element convention and strides by
    /// itself.
    fn const_subscript_step(&mut self, ty: i64) -> (i64, i64) {
        if is_struct_ty(ty) && struct_ptr_depth(ty) == 0 {
            let id = struct_id_of(ty);
            if id < self.structs.len() && self.structs[id].is_array {
                let f = &self.structs[id].fields[0];
                let (elem, fdims) = (f.ty, f.array_dims.clone());
                let next = if fdims.len() >= 2 {
                    self.array_agg_type(elem, &fdims[1..])
                } else {
                    elem
                };
                return (next, (self.size_of_type(next) as i64).max(1));
            }
        }
        (ty, (self.size_of_type(ty) as i64).max(1))
    }

    /// The address of the row at `level` of array literal `sym` at `base`.
    pub(in crate::c5::compiler) fn literal_row_addr(
        &mut self,
        sym: usize,
        base: i64,
        elem_ty: i64,
        dims: &[i64],
        level: usize,
    ) -> ConstVal {
        let elem_size = (self.size_of_type(elem_ty) as i64).max(1);
        let span: i64 = dims[level + 1..].iter().product::<i64>().max(1);
        let innermost = level + 1 == dims.len();
        let row = if innermost {
            elem_ty
        } else {
            self.array_agg_type(elem_ty, &dims[level + 1..])
        };
        ConstVal::Addr(ConstAddr {
            value: base,
            root: ConstRoot::Data(sym),
            elem_size: span * elem_size,
            pointee: innermost.then_some(elem_ty),
            ty: self.ptr_level(row),
            function: false,
        })
    }

    fn reject_automatic_compound_literal_root(&self, root: ConstRoot) -> Result<(), C5Error> {
        match root {
            ConstRoot::Data(sym) => self.reject_automatic_compound_literal(sym),
            _ => Ok(()),
        }
    }

    /// Parse the type name of a cast or compound literal, entered on its
    /// first token. The enclosing declaration's type carriers are
    /// detached for the duration: the name's qualifiers and typedef
    /// dimensions describe it alone, not the declarator being
    /// initialized.
    pub(in crate::c5::compiler) fn parse_const_type_name(
        &mut self,
    ) -> Result<ConstTypeName, C5Error> {
        let outer = self.pending.take_decl_type_carriers();
        let outer_conv = core::mem::take(&mut self.pending.attrs.call_conv);
        let mut r = self.parse_const_type_name_inner();
        let conv = core::mem::replace(&mut self.pending.attrs.call_conv, outer_conv);
        self.pending.restore_decl_type_carriers(outer);
        if let Ok(ConstTypeName {
            fn_ty: Some((f, _)),
            ..
        }) = &mut r
            && let Some(conv) = self.add_conv(f.named_conv(), conv)?
        {
            (f.conv, f.conv_named) = (conv, true);
        }
        r
    }

    fn parse_const_type_name_inner(&mut self) -> Result<ConstTypeName, C5Error> {
        let ty = self.parse_type_name_base()?;
        let base_fn = self.carriers_fn_type();
        self.note_cast_type_name(ty);
        // Consumed as a type name, not bound through a declarator.
        self.pending.bare_function_type_declarator = false;
        let base_is_const = self.pending.base_is_const;
        // C99 6.7.7p3: a pointer to an array typedef points to the array.
        let (ty, folded) = if self.lex.tk == Token::MulOp {
            let dims = self.take_typedef_literal_dims(0);
            let folded = dims.len() as i64;
            let ty = if dims.is_empty() {
                ty
            } else {
                self.array_agg_type(ty, &dims)
            };
            (ty, folded)
        } else {
            (ty, 0)
        };
        let ptr = self.consume_abstract_pointer(ty)?;
        let ptr_levels = ptr.levels;
        // The first `*` on a function-type typedef forms the pointer to the
        // function, as in a declarator.
        let base_is_fn = core::mem::take(&mut self.pending.base_is_function_type);
        let absorbed = base_is_fn && ptr_levels > 0;
        let ty = if absorbed {
            self.quals
                .absorb_function_level(ptr.ty, crate::badc_codegen::types::ptr_depth_of(ty))
        } else {
            ptr.ty
        };
        let fn_ty = base_fn.map(|(f, d)| (f, d + folded + ptr_levels - i64::from(absorbed)));
        // A `const` after the outermost `*` qualifies the object itself.
        let outer_const = ptr.outer_const;
        while self.lex.tk == Token::TypeQual {
            self.next()?;
        }
        let dims = self.take_typedef_literal_dims(ptr_levels);
        let is_function = base_is_fn && !absorbed;
        if self.lex.tk == '(' {
            return self.derive_const_declarator(ty, dims, (fn_ty, is_function));
        }
        Ok(ConstTypeName {
            ty,
            dims,
            object_is_const: outer_const
                || (base_is_const && ptr_levels == 0)
                || self.quals.is_const_object_ty(ty),
            fn_ty,
            is_function,
        })
    }

    /// On the `)` closing an array type name: whether a `{` follows (a
    /// compound literal, not a cast); the lexer does not move.
    pub(in crate::c5::compiler) fn at_array_type_literal(
        &mut self,
        name: &ConstTypeName,
    ) -> Result<bool, C5Error> {
        if name.dims.is_empty() || self.lex.tk != ')' {
            return Ok(false);
        }
        let snap = self.mark_parse();
        self.next()?;
        let hit = self.lex.tk == '{';
        self.rewind_parse(snap.clone());
        Ok(hit)
    }

    fn parse_const_designation_primary(&mut self) -> Result<ConstDesig, C5Error> {
        let line = self.lex.line;
        if self.lex.tk == Token::AndOp {
            // `&lvalue` -- a pointer rvalue whose value is the lvalue address.
            self.next()?;
            let inner = self.parse_const_designation()?;
            if !inner.is_lvalue {
                return Err(self.compile_err_at(
                    Code::CONSTANT_EXPRESSION,
                    line,
                    "`&` requires an lvalue in a constant expression",
                ));
            }
            self.reject_automatic_compound_literal_root(inner.root)?;
            return Ok(ConstDesig {
                value: inner.value,
                ty: self.ptr_level(inner.ty),
                is_lvalue: false,
                root: inner.root,
                function: inner.function,
            });
        }
        if self.lex.tk == Token::MulOp {
            // `*p` -- dereference a constant pointer value to the lvalue at
            // the pointer's address, so `&*p` folds back to `p`
            // (C99 6.5.3.2p3). The operand is a pointer value, matching the
            // `->` requirement below.
            self.next()?;
            let inner = self.parse_const_designation()?;
            // `*` on a function designator designates it again (6.3.2.1p4).
            if inner.is_lvalue && inner.function {
                return Ok(inner);
            }
            // An array operand decays to its first element (6.3.2.1p3).
            if inner.is_lvalue && self.is_array_desig(inner.ty) {
                let (ty, _) = self.const_subscript_step(inner.ty);
                return Ok(ConstDesig { ty, ..inner });
            }
            if inner.is_lvalue {
                return Err(self.compile_err_at(
                    Code::CONSTANT_EXPRESSION,
                    line,
                    "`*` in a constant expression requires a pointer value",
                ));
            }
            return Ok(ConstDesig {
                value: inner.value,
                ty: self.quals.pointee_ty(inner.ty),
                is_lvalue: true,
                root: inner.root,
                function: inner.function,
            });
        }
        if self.lex.tk == '(' {
            self.next()?;
            if self.lex_is_type_start() {
                // Cast `(T ...*) operand` -- a (usually pointer) rvalue.
                let name = self.parse_const_type_name()?;
                let ty = name.ty;
                // C99 6.5.2.5 array-typed compound literal `(T[]){ ... }`: an
                // anonymous static array. Its name decays to the address of
                // the first element, so the object is an lvalue that a
                // following `[i].member` chain designates -- typed by the
                // element for one dimension, by the array-aggregate tag for
                // more so each subscript strides by its row.
                if self.lex.tk == Token::Brak || self.at_array_type_literal(&name)? {
                    let elem = (ty, name.fn_ty.clone());
                    let (off, sym, dims) =
                        self.emit_array_compound_literal_body(elem, &name.dims)?;
                    self.symbols[sym].storage_is_const = name.object_is_const;
                    let count = dims.first().copied().unwrap_or(0);
                    let desig_ty = self.array_desig_ty(ty, &dims, count);
                    return Ok(ConstDesig {
                        value: off,
                        ty: desig_ty,
                        is_lvalue: true,
                        root: ConstRoot::Data(sym),
                        function: false,
                    });
                }
                if self.lex.tk != ')' {
                    return Err(self.compile_err_at(
                        Code::SYNTAX,
                        line,
                        "close paren expected after cast type in constant expression",
                    ));
                }
                self.reject_cast_type(!name.dims.is_empty(), name.is_function)?;
                self.next()?;
                // C99 6.5.2.5 compound literal `(T){ ... }`: an anonymous
                // static object, an lvalue whose address is the constant. A
                // struct fills through the aggregate collector, a scalar
                // through the static-initializer path. A non-brace operand
                // is an ordinary cast.
                if self.lex.tk == '{' {
                    let (off, sym) = if is_struct_value_ty(ty) {
                        self.emit_compound_literal_body(ty)?
                    } else {
                        self.emit_scalar_compound_literal_body(ty)?
                    };
                    self.symbols[sym].storage_is_const = name.object_is_const;
                    return Ok(ConstDesig {
                        value: off,
                        ty,
                        is_lvalue: true,
                        root: ConstRoot::Data(sym),
                        function: false,
                    });
                }
                // The cast retypes the operand; an address keeps its
                // relocation.
                let operand = self.parse_const_expr_unary_val()?;
                return Ok(ConstDesig {
                    value: operand.as_int(),
                    ty,
                    is_lvalue: false,
                    root: operand.addr().map_or(ConstRoot::None, |a| a.root),
                    function: name.points_to_function(),
                });
            }
            // Parenthesized designation: parentheses are transparent. An
            // operand that is no designation, such as pointer arithmetic,
            // folds as a value: the pointer it yields designates.
            let cp = self.mark_parse();
            if let Ok(inner) = self.parse_const_designation()
                && self.lex.tk == ')'
            {
                self.next()?;
                return Ok(inner);
            }
            self.rewind_parse(cp);
            let v = self.parse_const_expr_comma_val()?;
            if self.lex.tk != ')' {
                return Err(self.compile_err_at(
                    Code::SYNTAX,
                    line,
                    "close paren expected in constant expression",
                ));
            }
            self.next()?;
            return match v {
                ConstVal::Addr(a) => match a.pointee {
                    Some(p) => Ok(ConstDesig {
                        value: a.value,
                        ty: self.ptr_level(p),
                        is_lvalue: false,
                        root: a.root,
                        function: false,
                    }),
                    None if a.function => Ok(ConstDesig {
                        value: a.value,
                        ty: a.ty,
                        is_lvalue: false,
                        root: a.root,
                        function: true,
                    }),
                    None => Err(self.compile_err_at(
                        Code::CONSTANT_EXPRESSION,
                        line,
                        "the parenthesized address has no pointed-to type to designate",
                    )),
                },
                v => Ok(ConstDesig {
                    value: v.as_int(),
                    ty: v.int_ty(),
                    is_lvalue: false,
                    root: ConstRoot::None,
                    function: false,
                }),
            };
        }
        // `__func__` is an array lvalue of static storage duration too.
        if self.is_func_name_ident() {
            let (off, sym, bytes) = self.intern_func_name_object();
            self.next()?;
            let elem_ty = self.quals.pointee_ty(self.func_name_ptr_ty());
            return Ok(ConstDesig {
                value: off,
                ty: self.array_desig_ty(elem_ty, &[], bytes),
                is_lvalue: true,
                root: ConstRoot::Data(sym),
                function: false,
            });
        }
        // A string literal is an unnamed array lvalue of static storage
        // duration, so `&"..."` and `"..."[i]` are address constants.
        if self.lex.tk == '"' {
            let (off, elem_ty, bytes) = self.stage_const_string()?;
            let a = self.const_string_addr(off, elem_ty, bytes);
            let count = bytes / a.elem_size;
            return Ok(ConstDesig {
                value: off,
                ty: self.array_desig_ty(elem_ty, &[], count),
                is_lvalue: true,
                root: a.root,
                function: false,
            });
        }
        // A named object -- a global, a function, or a libc-bound stub -- is an
        // lvalue whose address is a relocation against that symbol, not an
        // integer (C99 6.3.2.1p4: a function designator decays to its address).
        // Record the symbol; `value` seeds the displacement and any following
        // `.field`/`[N]` designators fold onto it.
        if self.lex.tk == Token::Id {
            let mut idx = self.lex.curr_id_idx;
            let class = self.symbols[idx].class;
            if class == Token::Glo as i64
                || class == Token::Fun as i64
                || class == Token::Sys as i64
            {
                let is_code = class != Token::Glo as i64;
                let s = &self.symbols[idx];
                let (elem, dims, count) = (s.type_, s.array_dims.clone(), s.array_size);
                let ty = if is_code {
                    elem
                } else {
                    self.array_desig_ty(elem, &dims, count)
                };
                // A libc-bound name has no code address of its own; its
                // relocation target is the synthesized trampoline.
                if class == Token::Sys as i64 {
                    idx = self.ensure_sys_trampoline_sym(idx);
                }
                let value = self.symbols[idx].val;
                self.symbols[idx].binding.was_referenced = true;
                self.next()?;
                return Ok(ConstDesig {
                    value,
                    ty,
                    is_lvalue: true,
                    root: ConstRoot::code_or_data(idx, is_code),
                    function: is_code,
                });
            }
        }
        // Any other primary is a plain constant value -- the integer such as
        // the `0` in `(T*)0` -- an rvalue that is neither pointer nor lvalue.
        // A literal is taken alone, so the chain above takes a following
        // subscript as the `n[a]` designation.
        let v = if self.lex.tk == Token::Num {
            let (v, ty) = (self.lex.ival, self.num_token_type(self.lex.ival));
            self.next()?;
            self.const_int_of(v as i128, ty)
        } else {
            self.parse_const_expr_unary_val()?
        };
        Ok(ConstDesig {
            value: v.as_int(),
            ty: v.int_ty(),
            is_lvalue: false,
            root: ConstRoot::None,
            function: false,
        })
    }

    /// Read one staged element of an array compound literal back as a
    /// constant. Rejects an element whose bytes carry a relocation (its
    /// value is an address known only at link time).
    pub(super) fn read_staged_const_element(
        &mut self,
        elem_ty: i64,
        off: i64,
        index: i64,
    ) -> Result<ConstVal, C5Error> {
        let size = self.size_of_type(elem_ty);
        let at = off + index * size as i64;
        if at < 0 || at as usize + size > self.data.len() {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "compound-literal subscript out of range",
            ));
        }
        if self.data_range_relocated(at as usize, size) {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "relocated compound-literal element is not an integer constant expression",
            ));
        }
        Ok(self.const_int_of(self.read_data_int(at as usize, size, elem_ty), elem_ty))
    }

    /// Whether a relocation patches any byte of `data[at..at + size]`: its
    /// value is then an address known only at link time.
    fn data_range_relocated(&self, at: usize, size: usize) -> bool {
        let pw = self.target.ptr_width_bytes() as u64;
        let hit = |o: u64| o < (at + size) as u64 && o + pw > at as u64;
        self.data_relocs.iter().any(|r| hit(r.data_offset))
            || self.code_relocs.iter().any(|r| hit(r.data_offset))
            || self.extern_data_relocs.iter().any(|r| hit(r.data_offset))
            || self.pending_label_relocs.iter().any(|r| hit(r.data_offset))
    }

    /// Stage the string literal at the cursor as the unnamed static array it
    /// designates (C99 6.4.5p5), its parts joined (6.4.5p4) and terminated,
    /// and return its data offset, element type and size in bytes. The
    /// element type follows the encoding prefix, plain `char` without one.
    pub(in crate::c5::compiler) fn stage_const_string(
        &mut self,
    ) -> Result<(i64, i64, i64), C5Error> {
        let off = self.lex.ival;
        let wide = self.lex.str_is_wide;
        let elem_ty = self.string_literal_elem_ty();
        self.next()?;
        while self.lex.tk == '"' {
            self.next()?;
        }
        // The lexer terminates a wide literal and leaves a narrow one open.
        if !wide {
            self.push_literal_nul();
        }
        Ok((off, elem_ty, self.data.len() as i64 - off))
    }

    /// The address of a staged string literal: a relocation against a
    /// synthetic symbol over its bytes, striding by one element.
    pub(super) fn const_string_addr(&mut self, off: i64, elem_ty: i64, bytes: i64) -> ConstAddr {
        let sym = self.intern_compound_literal_symbol(off, elem_ty, bytes);
        self.symbols[sym].is_string_literal = true;
        ConstAddr {
            value: off,
            root: ConstRoot::Data(sym),
            elem_size: (self.size_of_type(elem_ty) as i64).max(1),
            pointee: Some(elem_ty),
            ty: self.ptr_level(elem_ty),
            function: false,
        }
    }

    /// The little-endian integer of type `ty` stored at `data[at..at + size]`:
    /// sign-extended from `size` bytes when `ty` is signed, zero-extended
    /// when it is unsigned.
    fn read_data_int(&self, at: usize, size: usize, ty: i64) -> i128 {
        read_image_int(&self.data, at, size, ty)
    }

    /// The static-storage image an object's offset indexes: the thread-local
    /// template for a `_Thread_local` object, `.data` otherwise.
    pub(super) fn object_image(&self, thread_local: bool) -> &[u8] {
        if thread_local {
            &self.tls_data
        } else {
            &self.data
        }
    }

    /// Whether a relocation patches any byte of the thread-local template's
    /// `tls_data[at..at + size]`.
    fn tls_range_relocated(&self, at: usize, size: usize) -> bool {
        let pw = self.target.ptr_width_bytes() as u64;
        let hit = |o: u64| o < (at + size) as u64 && o + pw > at as u64;
        self.tls_data_relocs.iter().any(|r| hit(r.data_offset))
            || self.tls_code_relocs.iter().any(|r| hit(r.data_offset))
            || self
                .tls_extern_data_relocs
                .iter()
                .any(|r| hit(r.data_offset))
    }

    /// C99 6.6p9: an integer constant converted to pointer type `ty` is an
    /// address constant with no symbol, whose arithmetic strides by the
    /// pointee (6.5.6p8), or by bytes for a `function` pointer (GNU C).
    pub(in crate::c5::compiler) fn const_pointer_of(
        &self,
        v: i128,
        ty: i64,
        function: bool,
    ) -> ConstVal {
        let pointee = (!function).then(|| self.quals.pointee_ty(ty));
        let value =
            if self.target.ptr_width_bytes() == 4 && !crate::badc_codegen::types::is_ptr32_ty(ty) {
                u64::from(v as u32) as i64
            } else {
                v as i64
            };
        ConstVal::Addr(ConstAddr {
            value,
            root: ConstRoot::None,
            elem_size: pointee.map_or(1, |p| (self.size_of_type(p) as i64).max(1)),
            pointee,
            ty,
            function,
        })
    }

    /// An integer constant of type `ty`: the low bits of `v` at its width,
    /// zero-extended for an unsigned type.
    pub(in crate::c5::compiler) fn const_int_of(&self, v: i128, ty: i64) -> ConstVal {
        let bytes = self.size_of_type(ty);
        let is_bool = strip_unsigned(ty) == Ty::Bool as i64;
        ConstVal::Int {
            val: narrow_const_int(bytes, is_unsigned_ty(ty), is_bool, v),
            ty,
            enumeration: None,
        }
    }

    /// Fold a read of a scalar sub-object of a `const` object with static
    /// storage duration, reached by a `[i]` / `.field` chain from its name
    /// (`tab[i].addr` over `static const struct { ... } tab[]`), or of a
    /// `const` pointer or floating object, under C99 6.6p10: the
    /// initializer has already written the value into the object's `.data`
    /// bytes. The cursor is on the name. `None`, with the cursor restored,
    /// for any other shape: a chain ending at an array or aggregate,
    /// an index outside the object, or
    /// bytes a relocation patches other than a whole address.
    /// Walk a `[i]` / `.field` member chain rooted at `(off, ty, dims)` in
    /// `self.object_image(tls)` and read the resulting scalar value. Returns
    /// `Ok(None)` when the chain fails to resolve to a foldable scalar.
    fn walk_const_member_chain(
        &mut self,
        mut off: i64,
        mut ty: i64,
        mut dims: alloc::vec::Vec<i64>,
        mut function: bool,
        tls: bool,
        require_step: bool,
    ) -> Result<Option<ConstVal>, C5Error> {
        let dims_of = |dims: &[i64], size: i64| match (dims.is_empty(), size) {
            (false, _) => dims.to_vec(),
            (true, 0) => alloc::vec::Vec::new(),
            (true, n) => alloc::vec![n],
        };
        let mut steps = 0usize;
        let mut bits: Option<(u32, u32, usize)> = None;
        loop {
            // A member inherits volatile from its containing object, even
            // when the field's own declared type is unqualified.
            if self.quals.is_volatile_object_ty(ty) {
                return Ok(None);
            }
            if self.lex.tk == Token::Brak && !dims.is_empty() {
                self.next()?;
                let n = self.parse_const_expr_cond_val()?.as_int();
                if self.lex.tk != ']' || n < 0 || n >= dims[0] {
                    return Ok(None);
                }
                self.next()?;
                let row: i64 = dims[1..].iter().product();
                off += n * row * self.size_of_type(ty) as i64;
                dims.remove(0);
            } else if self.lex.tk == Token::Dot && dims.is_empty() && is_struct_value_ty(ty) {
                self.next()?;
                let field = if self.lex.tk == Token::Id {
                    let name = &self.symbols[self.lex.curr_id_idx].name;
                    self.structs[struct_id_of(ty)]
                        .fields
                        .iter()
                        .find(|f| &f.name == name)
                } else {
                    None
                };
                let Some((f_off, f_ty, f_dims, f_bits, f_fn)) = field.map(|f| {
                    let b = (f.bit_width > 0).then_some((
                        f.bit_offset,
                        f.bit_width,
                        f.bit_unit_size as usize,
                    ));
                    (
                        f.offset as i64,
                        f.ty,
                        dims_of(&f.array_dims, f.array_size),
                        b,
                        f.fn_ptr_indirection == 1,
                    )
                }) else {
                    return Ok(None);
                };
                (off, ty, dims, bits, function) = (off + f_off, f_ty, f_dims, f_bits, f_fn);
                self.next()?;
            } else {
                break;
            }
            steps += 1;
        }
        let size = self.size_of_type(ty);
        let scalar = is_pointer_ty(ty) || !is_struct_ty(ty);
        let max_size = if is_long_double_ty(ty) { 16 } else { 8 };
        let read = if (require_step && steps == 0)
            || !dims.is_empty()
            || !scalar
            || !(1..=max_size).contains(&size)
            || off < 0
            || off as usize + size > self.object_image(tls).len()
        {
            None
        } else if let Some((bit, width, unit)) = bits {
            self.read_const_bits(tls, off as usize, unit, bit, width, ty)
        } else {
            self.read_const_slot(tls, off as usize, size, (ty, function))
        };
        Ok(read)
    }

    /// Fold a `.field` / `[i]` member chain starting from a staged constant
    /// struct in `self.data` (e.g. a struct-returning `constexpr` call).
    pub(super) fn fold_staged_struct_member(
        &mut self,
        off: i64,
        ty: i64,
    ) -> Result<ConstVal, C5Error> {
        self.walk_const_member_chain(off, ty, alloc::vec::Vec::new(), false, false, false)?
            .ok_or_else(|| {
                self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "struct member cannot be folded as a constant scalar",
                )
            })
    }

    pub(super) fn try_fold_const_object_read(&mut self) -> Result<Option<ConstVal>, C5Error> {
        let idx = self.lex.curr_id_idx;
        let s = &self.symbols[idx];
        let (off, ty, tls) = if s.class == Token::Loc as i64
            && s.is_constexpr
            && let Some(img_off) = s.constexpr_image_offset
        {
            (img_off as i64, s.type_, false)
        } else {
            let initialized = s.has_initializer || s.entity_record.is_some();
            if s.class != Token::Glo as i64
                || !s.storage_is_const
                || !initialized
                || s.runtime_initialized
                || s.is_extern_decl
            {
                return Ok(None);
            }
            (s.val, s.type_, s.is_thread_local)
        };
        let function = s.fn_ptr_indirection == 1;
        let dims = match (s.array_dims.is_empty(), s.array_size) {
            (false, _) => s.array_dims.clone(),
            (true, 0) => alloc::vec::Vec::new(),
            (true, n) => alloc::vec![n],
        };
        let cp = self.mark_parse();
        self.next()?;
        let require_step = !is_pointer_ty(ty) && !is_floating_scalar(ty);
        let Some(v) = self.walk_const_member_chain(off, ty, dims, function, tls, require_step)?
        else {
            self.rewind_parse(cp);
            return Ok(None);
        };
        self.symbols[idx].binding.was_referenced = true;
        Ok(Some(v))
    }

    /// The value in the `const` object slot `[at..at + size]` of type `ty`,
    /// a pointer to a function when `function`, in the thread-local
    /// template when `tls`, else in `.data`. A `.data`
    /// slot a relocation patches holds the address the relocation resolves
    /// to, which only a pointer-wide read of the whole slot yields; `None`
    /// for any other read of patched bytes.
    pub(super) fn read_const_slot(
        &self,
        tls: bool,
        at: usize,
        size: usize,
        (ty, function): (i64, bool),
    ) -> Option<ConstVal> {
        if tls && self.tls_range_relocated(at, size) {
            return None;
        }
        if !tls && self.data_range_relocated(at, size) {
            let mut a = self.relocated_address_at(at, size, ty)?;
            if is_pointer_ty(ty) && !function {
                let p = self.quals.pointee_ty(ty);
                a.elem_size = (self.size_of_type(p) as i64).max(1);
                a.pointee = Some(p);
            }
            a.function = function;
            return Some(ConstVal::Addr(a));
        }
        let image = self.object_image(tls);
        if is_floating_scalar(ty) {
            let ld = self.ld_format();
            let raw = (0..size).fold(0u128, |v, k| v | u128::from(image[at + k]) << (8 * k));
            return Some(ConstVal::float(
                F128::from_image(raw, float_format(ty, ld)),
                ty,
                ld,
            ));
        }
        let bits = read_image_int(image, at, size, ty);
        Some(if is_pointer_ty(ty) {
            self.const_pointer_of(bits, ty, function)
        } else {
            self.const_int_of(bits, ty)
        })
    }

    /// The bit-field of `width` bits at bit `bit` of the `const` storage
    /// unit `[at..at + size]`, in the image [`Self::read_const_slot`] reads,
    /// converted to its type `ty` (C99 6.7.2.1p10): sign-extended for a
    /// signed type, 0 or 1 for `_Bool`.
    fn read_const_bits(
        &self,
        tls: bool,
        at: usize,
        size: usize,
        bit: u32,
        width: u32,
        ty: i64,
    ) -> Option<ConstVal> {
        let image = self.object_image(tls);
        if width > 64
            || at + size > image.len()
            || bit + width > (size * 8) as u32
            || (tls && self.tls_range_relocated(at, size))
            || (!tls && self.data_range_relocated(at, size))
        {
            return None;
        }
        // The at most 9 bytes the field's bits reach; a packed unit may be
        // wider than 8 bytes.
        let first = at + bit as usize / 8;
        let span = (bit as usize % 8 + width as usize).div_ceil(8);
        let bytes = (0..span).fold(0u128, |v, k| v | u128::from(image[first + k]) << (8 * k));
        let field = (bytes >> (bit % 8)) as u64 & (u64::MAX >> (64 - width));
        let v = if is_unsigned_ty(ty) || strip_unsigned(ty) == Ty::Bool as i64 {
            field as i128
        } else {
            ((field << (64 - width)) as i64 >> (64 - width)) as i128
        };
        Some(self.const_int_of(v, ty))
    }

    /// The address a relocation starting at `data[at]` over a whole
    /// pointer-wide slot of `size` bytes of type `ty` stores: a data
    /// object's or a function's, relative to the symbol it was taken from.
    fn relocated_address_at(&self, at: usize, size: usize, ty: i64) -> Option<ConstAddr> {
        if size != self.size_of_type(add_ptr_level(Ty::Char as i64)) {
            return None;
        }
        let at = at as u64;
        if let Some(r) = self.data_relocs.iter().find(|r| r.data_offset == at) {
            return Some(ConstAddr {
                value: r.target_offset as i64,
                root: ConstRoot::Data(r.target_sym? as usize),
                elem_size: 1,
                pointee: None,
                ty,
                function: false,
            });
        }
        let i = self.code_relocs.iter().position(|r| r.data_offset == at)?;
        let sym = *self.code_reloc_sym_idx.get(i)?;
        // `code_reloc_at` measured the addend from the symbol's pc.
        Some(ConstAddr {
            value: self
                .symbols
                .get(sym)?
                .val
                .wrapping_add(self.code_relocs[i].addend),
            root: ConstRoot::Code(sym),
            elem_size: 1,
            pointee: None,
            ty,
            function: false,
        })
    }

    /// Resolve the current identifier as a field of `struct_ty` and return
    /// `(byte offset, designation type)`, advancing past the field name.
    /// A member array's designation type is its array (see
    /// [`Self::array_desig_ty`]).
    fn const_struct_field(&mut self, struct_ty: i64, line: usize) -> Result<(i64, i64), C5Error> {
        if !is_struct_ty(struct_ty) || struct_ptr_depth(struct_ty) != 0 {
            return Err(self.compile_err_at(
                Code::CONSTANT_EXPRESSION,
                line,
                "member access in a constant expression requires a struct value",
            ));
        }
        if self.lex.tk != Token::Id {
            return Err(self.compile_err_at(
                Code::SYNTAX,
                line,
                "field name expected in constant member access",
            ));
        }
        let sid = struct_id_of(struct_ty);
        let name = self.symbols[self.lex.curr_id_idx].name.clone();
        let pos = self.structs[sid]
            .fields
            .iter()
            .position(|f| f.name == name)
            .ok_or_else(|| {
                self.compile_err_at(
                    Code::UNDECLARED_IDENTIFIER,
                    line,
                    format!("struct {} has no field {}", self.structs[sid].name, name),
                )
            })?;
        self.warn_deprecated_member(sid, &name, self.site());
        let f = &self.structs[sid].fields[pos];
        let (off, elem, dims, count) = (f.offset as i64, f.ty, f.array_dims.clone(), f.array_size);
        let fty = self.array_desig_ty(elem, &dims, count);
        self.next()?;
        Ok((off, fty))
    }
}

/// The integer of type `ty` in the `size` little-endian bytes of `image` at
/// `at`, eight at most.
fn read_image_int(image: &[u8], at: usize, size: usize, ty: i64) -> i128 {
    let size = size.min(8);
    let mut v: u64 = 0;
    for k in 0..size {
        v |= (image[at + k] as u64) << (k * 8);
    }
    let unsigned =
        is_unsigned_ty(ty) || (is_pointer_ty(ty) && !crate::badc_codegen::types::is_ptr32_ty(ty));
    narrow_const_int(size, unsigned, false, v as i128)
}
