//! Scalar initializer expressions, constant addresses, and conversions of leaves.

use alloc::format;

use super::{
    C5Error, Code, Compiler, ConstAddress, ConstVal, InitElemReloc, InitLeaf, InitTarget,
    ParseMark, Token, is_pointer_ty, is_struct_ty, is_struct_value_ty, is_void_ty,
    note_init_bookkeeping, struct_id_of, struct_ptr_depth,
};

impl Compiler {
    /// Parse a static initializer leaf that is a constant address of a
    /// global object's sub-object: `&g.field`, `g.array_field`,
    /// `&arr[i].field`, or the parenthesised `(&buf[i])->field` form a
    /// `#define`d stream macro expands to. Returns `(byte offset into
    /// the global's data, owning Glo symbol index)` for a `Data`
    /// relocation, or `None` (with the lexer restored) when the leaf is
    /// not this shape. Consumed grammar:
    ///
    ///   addr   := ('&' | '(')* Glo postfix*
    ///   postfix := '[' const ']' | '.' field | '->' field | ')'
    ///
    /// The leading `&` / `(` and a balancing `)` are skipped; the byte
    /// offset accumulates the array-index strides and field offsets.
    pub(in crate::c5::compiler) fn parse_const_address(
        &mut self,
    ) -> Result<Option<ConstAddress>, C5Error> {
        let snap = self.mark_parse();
        let snap_start = self.lex.tok_start();
        // Byte stride for a trailing `+ N` / `- N` (C99 6.6 address
        // constant `&object + integer`). A pointer cast before the `&`
        // (`(uint8_t*)&g + offsetof(...)`) sets the stride to its
        // pointee size; without a cast the symbol's element size is
        // used. `None` until a cast or the base symbol resolves it.
        let mut cast_stride: Option<i64> = None;
        // The type of the whole address: the outermost cast's, if any.
        let mut cast_type: Option<i64> = None;
        // Count of leading grouping `(` that must be balanced by trailing
        // `)`. Only that many `)` are consumed at the end, so a `)` that
        // belongs to an enclosing construct (a conditional arm's closing
        // paren) is left for the caller rather than greedily eaten.
        let mut group_depth: i64 = 0;
        // Skip the `&` and any leading grouping parentheses. A `(` that
        // opens a cast (`(T*)&g`) is skipped whole -- the cast only
        // retypes the address, which is the same constant value. A
        // grouping `(` is matched by the trailing `)` consumed below.
        let mut ampersands = 0usize;
        // The group depth of each `&` whose group is still open, and the
        // count of those a `)` closed: `(&a[i])->f` is `a[i].f`, so a `->`
        // after the group takes one back.
        let mut open_amps: alloc::vec::Vec<i64> = alloc::vec::Vec::new();
        let mut closed_amps = 0usize;
        loop {
            if self.lex.tk == Token::AndOp {
                ampersands += 1;
                open_amps.push(group_depth);
                self.next()?;
            } else if self.lex.tk == '(' {
                let paren_snap = self.lex.snapshot();
                self.next()?;
                if self.lex_is_type_start() {
                    // Only a cast of the whole address is scanned; inside a
                    // group or under `&` it retypes an operand the scan
                    // would go on to designate with the uncast type.
                    if ampersands > 0 || group_depth > 0 {
                        self.rewind_parse(snap.clone());
                        return Ok(None);
                    }
                    let cast_ty = self.parse_const_type_name()?.ty;
                    // A cast to a type that cannot hold the address
                    // converts it (to `_Bool`, 1); the evaluator folds that.
                    if self.lex.tk == ')' && !self.holds_address(cast_ty) {
                        self.rewind_parse(snap.clone());
                        return Ok(None);
                    }
                    if self.lex.tk == ')' && !is_struct_value_ty(cast_ty) {
                        cast_type.get_or_insert(cast_ty);
                        // The cast retypes the address and so sets the
                        // stride of a following `+ N`: a pointer target
                        // strides by its pointee (C99 6.5.6p8), an integer
                        // target by bytes (6.3.2.3p6). Same rule the
                        // const-expr evaluator applies to `ConstAddr`. The
                        // outermost of several casts is the one applied last.
                        cast_stride.get_or_insert(
                            if is_pointer_ty(cast_ty)
                                || (is_struct_ty(cast_ty) && struct_ptr_depth(cast_ty) > 0)
                            {
                                (self.size_of_type(self.quals.pointee_ty(cast_ty)) as i64).max(1)
                            } else {
                                1
                            },
                        );
                        self.next()?; // consume `)`
                    } else {
                        // A more elaborate abstract declarator (function
                        // pointer, array). Skip the whole group by token
                        // balance; such casts do not appear before a
                        // pointer-arithmetic address constant.
                        cast_type.get_or_insert(self.ptr_level(cast_ty));
                        self.restore_lex(paren_snap);
                        self.next()?; // re-consume `(`
                        let mut depth: i64 = 1;
                        while depth > 0 && self.lex.tk != 0 {
                            if self.lex.tk == '(' {
                                depth += 1;
                            } else if self.lex.tk == ')' {
                                depth -= 1;
                                if depth == 0 {
                                    self.next()?;
                                    break;
                                }
                            }
                            self.next()?;
                        }
                    }
                } else {
                    // A grouping `(` (not a cast). Record it so exactly
                    // the matching `)` is consumed below -- a `)` that
                    // closes an enclosing construct (e.g. a conditional
                    // arm) is left for the caller.
                    group_depth += 1;
                }
            } else {
                break;
            }
        }
        if self.lex.tk != Token::Id || self.symbols[self.lex.curr_id_idx].class != Token::Glo as i64
        {
            self.address_probe_miss = Some((snap_start, self.lex.tok_start()));
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        let sym_idx = self.lex.curr_id_idx;
        let mut off = self.symbols[sym_idx].val;
        let mut cur_ty = self.symbols[sym_idx].type_;
        let base_zero_len = self.symbols[sym_idx].is_zero_len_array;
        // A subscript at level `i` of a multi-dimensional array strides by
        // `product(array_dims[i+1..]) * sizeof(element)` -- the first index
        // spans whole sub-arrays, the innermost one element (C99
        // 6.5.2.1p2). An empty `array_dims` is the 1D case. A `.field`
        // selection resets the dimension ladder to the field's own type.
        let mut cur_dims = self.symbols[sym_idx].array_dims.clone();
        // Element count of the current sub-object's array (a 1D array records
        // it here with an empty `array_dims`), used to report whether the
        // final sub-object still has an unsubscripted dimension.
        let mut cur_array_size = self.symbols[sym_idx].array_size;
        let mut level = 0usize;
        let elem_stride_at = |cur_ty: i64, cur_dims: &[i64], level: usize, this: &Self| -> i64 {
            let elem = this.size_of_type(cur_ty) as i64;
            if level < cur_dims.len() {
                cur_dims[level + 1..].iter().product::<i64>() * elem
            } else {
                elem
            }
        };
        self.warn_deprecated_use(sym_idx);
        self.next()?; // consume the identifier
        loop {
            // A `.` or `[` after a group that took an address applies to a
            // pointer; neither designates.
            let on_address = closed_amps > 0 && self.lex.tk != Token::Arrow;
            if on_address && (self.lex.tk == Token::Brak || self.lex.tk == Token::Dot) {
                self.rewind_parse(snap.clone());
                return Ok(None);
            }
            if self.lex.tk == Token::Brak {
                self.next()?;
                let n = self.parse_constant_int_folding_const_objects()?;
                if self.lex.tk != ']' {
                    self.rewind_parse(snap.clone());
                    return Ok(None);
                }
                self.next()?;
                off += n * elem_stride_at(cur_ty, &cur_dims, level, self);
                level += 1;
            } else if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                // `->` takes back an `&` a closed group applied, or reaches
                // the first element of an array (`a->f` is `a[0].f`).
                if self.lex.tk == Token::Arrow {
                    let rank = if cur_dims.is_empty() {
                        (cur_array_size != 0) as usize
                    } else {
                        cur_dims.len()
                    };
                    if closed_amps > 0 {
                        closed_amps -= 1;
                        ampersands -= 1;
                    } else if level >= rank {
                        self.rewind_parse(snap.clone());
                        return Ok(None);
                    }
                }
                self.next()?;
                if self.lex.tk != Token::Id || !(is_struct_value_ty(cur_ty)) {
                    self.rewind_parse(snap.clone());
                    return Ok(None);
                }
                let fname = self.symbols[self.lex.curr_id_idx].name.clone();
                let sid = struct_id_of(cur_ty);
                let Some(fpos) = self.structs[sid]
                    .fields
                    .iter()
                    .position(|f| f.name == fname)
                else {
                    self.rewind_parse(snap.clone());
                    return Ok(None);
                };
                self.warn_deprecated_member(sid, &fname, self.site());
                let field = self.structs[sid].fields[fpos].clone();
                off += field.offset as i64;
                cur_ty = field.ty;
                cur_dims = field.array_dims.clone();
                cur_array_size = field.array_size;
                level = 0;
                self.next()?;
            } else if self.lex.tk == Token::AddOp || self.lex.tk == Token::SubOp {
                // C99 6.6: `&object + integer-constant`. The stride is
                // the cast's pointee size when present (the common
                // `(uint8_t*)&g + offset` byte form), else the size of the
                // current sub-object (one element at the current level).
                // A right operand that is not an integer constant (e.g.
                // another address, `&s.b - &s.a`) is left with its operator
                // for the caller's full evaluator, which folds the pointer
                // difference (6.5.6p9).
                let subtract = self.lex.tk == Token::SubOp;
                let op_snap = self.mark_parse();
                self.next()?;
                // A pointer operand, a null one included, makes the
                // expression a difference (`(char *)&g - (char *)0`).
                let n = match self.parse_constant_folding_const_objects() {
                    Ok(v) if !is_pointer_ty(v.expr_ty()) && v.addr().is_none() => v.as_int(),
                    _ => {
                        self.rewind_parse(op_snap.clone());
                        break;
                    }
                };
                // An address taken with `&` steps over whole objects of the
                // designated type, an array included (C99 6.5.6p8); an
                // array that decays steps over its elements. The sum is
                // over the address when its `&` stands in this group or a
                // closed one; an `&` outside the group applies to the sum.
                let over_address = closed_amps > 0 || open_amps.last() == Some(&group_depth);
                let whole = if level < cur_dims.len() {
                    cur_dims[level..].iter().product::<i64>()
                } else if cur_dims.is_empty() && level == 0 && cur_array_size > 0 {
                    cur_array_size
                } else {
                    1
                };
                // A cast of the whole address applies to a sum outside any
                // group; one inside a group is the cast's operand.
                let cast = cast_stride.filter(|_| group_depth == 0);
                let stride = cast.unwrap_or_else(|| {
                    if over_address {
                        whole * self.size_of_type(cur_ty) as i64
                    } else {
                        elem_stride_at(cur_ty, &cur_dims, level, self)
                    }
                });
                off += if subtract { -n } else { n } * stride;
            } else if self.lex.tk == ')' && group_depth > 0 {
                group_depth -= 1;
                let closing = open_amps.iter().filter(|&&d| d > group_depth).count();
                open_amps.truncate(open_amps.len() - closing);
                closed_amps += closing;
                self.next()?;
            } else {
                break;
            }
        }
        // C99 6.3.2.1p3: the designation is an array object (an unsubscripted
        // dimension remains) that decays to the address of its first element.
        // The caller uses this to accept a bare `g.arr` pointer initializer.
        // A 1D array records its extent in `cur_array_size` with empty
        // `cur_dims` (`-1` for a flexible or zero-length member, which
        // still decays); a multi-dim one lists every dimension in
        // `cur_dims`. A zero-length base object records array-ness in
        // its own flag.
        let rank = if cur_dims.is_empty() {
            (cur_array_size != 0 || (level == 0 && base_zero_len)) as usize
        } else {
            cur_dims.len()
        };
        let final_is_array = level < rank;
        // An address constant needs an `&` or an array's decay (C99
        // 6.6p9, 6.3.2.1p3). A bare non-array designation names a
        // value: the caller's evaluator folds it when something (a
        // const-qualified scalar) makes it constant.
        // The address of an address is not an lvalue (C99 6.5.3.2p1).
        if (ampersands == 0 && !final_is_array) || ampersands > 1 {
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        // An array designation decays to a pointer to its first element
        // (C99 6.3.2.1p3); `&` gives a pointer to the designated object.
        let designated = if final_is_array && ampersands == 1 {
            let dims = if cur_dims.is_empty() {
                alloc::vec![cur_array_size]
            } else {
                cur_dims[level..].to_vec()
            };
            self.array_agg_type(cur_ty, &dims)
        } else if final_is_array && level + 1 < cur_dims.len() {
            self.array_agg_type(cur_ty, &cur_dims[level + 1..])
        } else {
            cur_ty
        };
        Ok(Some(ConstAddress {
            off,
            sym_idx,
            is_array: final_is_array,
            ty: cast_type.unwrap_or(self.ptr_level(designated)),
        }))
    }

    /// Consume the not-taken arm of a constant conditional without
    /// requiring it to be a constant-init value: C99 6.6p3 admits
    /// otherwise-disallowed operators (e.g. a function call) in a
    /// subexpression that is not evaluated. The shared constant grammar
    /// consumes such an operand in unevaluated mode; on failure the
    /// lexer is restored and the caller falls back to parsing the arm
    /// as a full init value.
    fn skip_unevaluated_cond_arm(&mut self) -> Result<Option<Option<ConstVal>>, C5Error> {
        // A failed attempt may have staged a compound literal's bytes and
        // relocations; roll back the full initializer state, not just the
        // lexer, or the stale relocations patch whatever lands at those
        // offsets next.
        let cp = self.mark_parse();
        let nonconst = self.pending.const_expr_nonconst;
        self.const_unevaluated += 1;
        let arm = self.parse_const_expr_cond_val();
        self.const_unevaluated -= 1;
        if let Ok(v) = arm {
            return Ok(Some(Some(v)));
        }
        self.rewind_parse(cp);
        self.pending.const_expr_nonconst = nonconst;
        Ok(self
            .parse_constant_init_value()
            .ok()
            .map(|leaf| leaf.arith()))
    }

    /// Parse `cond`'s two arms with the selection already known: the taken
    /// arm is a full constant-init value, the not-taken arm is consumed
    /// unevaluated (with the init-value parse as a fallback for shapes the
    /// constant grammar does not cover). Returns `None` -- without a lexer
    /// guarantee -- when either parse fails; callers restore. The selected
    /// value takes the arms' common type (C99 6.5.15p5).
    fn parse_selected_cond_arms(&mut self, taken_first: bool) -> Result<Option<InitLeaf>, C5Error> {
        let (selected, other) = if taken_first {
            let Ok(v) = self.parse_constant_init_value() else {
                return Ok(None);
            };
            if self.lex.tk != ':' {
                return Ok(None);
            }
            self.next()?;
            let Some(other) = self.skip_unevaluated_cond_arm()? else {
                return Ok(None);
            };
            (v, other)
        } else {
            let Some(other) = self.skip_unevaluated_cond_arm()? else {
                return Ok(None);
            };
            if self.lex.tk != ':' {
                return Ok(None);
            }
            self.next()?;
            let Ok(v) = self.parse_constant_init_value() else {
                return Ok(None);
            };
            (v, other)
        };
        match (selected.arith(), other) {
            (Some(s), Some(o)) => self
                .init_scalar_of(self.const_cond_result(true, s, o))
                .map(Some),
            _ => Ok(Some(selected)),
        }
    }

    /// Try to parse `cond ? A : B )` as a constant-init value, with the
    /// opening `(` already consumed. The condition is a constant integer;
    /// the selected arm is a constant-init value (an address constant or
    /// an integer), the other arm is consumed unevaluated. Returns the
    /// selected arm and consumes the closing `)`, or restores the lexer
    /// and returns `None` when the parens do not hold a conditional (so
    /// the caller's other paren handling runs).
    fn try_const_cond_init_value(&mut self) -> Result<Option<InitLeaf>, C5Error> {
        // Without a `?` at this depth there is no conditional; skip the
        // speculative parse (it would stage and roll back every nested
        // compound literal in the operand).
        if !self.lex.scan_ahead_for_cond(i64::from(
            self.lex.tk == '(' || self.lex.tk == '{' || self.lex.tk == Token::Brak,
        )) {
            return Ok(None);
        }
        // A bail-out may leave behind a speculatively staged compound
        // literal; restore the full initializer state.
        let cp = self.mark_parse();
        note_init_bookkeeping(0, 0, 1);
        // The condition runs up to `?` (a logical-OR expression). A
        // non-integer leaf (e.g. a bare `(T*)&g` with no conditional)
        // makes the evaluator error; treat that as "not a conditional".
        let cond = match self.parse_const_expr_or() {
            Ok(c) => c,
            Err(_) => {
                self.rewind_parse(cp);
                return Ok(None);
            }
        };
        if self.lex.tk != Token::Cond {
            self.rewind_parse(cp);
            return Ok(None);
        }
        self.next()?; // consume `?`
        let selected = self.parse_selected_cond_arms(cond != 0)?;
        let Some(v) = selected else {
            self.rewind_parse(cp);
            return Ok(None);
        };
        if self.lex.tk != ')' {
            self.rewind_parse(cp);
            return Ok(None);
        }
        self.next()?; // consume the closing `)`
        Ok(Some(v))
    }

    /// A constant initializer leaf for an object of type `ty`, which it
    /// converts to as if by assignment (C99 6.7.8p11): the value and the
    /// relocation it needs.
    pub(in crate::c5::compiler) fn parse_init_leaf_for(
        &mut self,
        ty: i64,
    ) -> Result<InitLeaf, C5Error> {
        self.parse_init_leaf_for_bits(ty, 0, &None)
    }

    /// [`Self::parse_init_leaf_for`] a bit-field of `bits` bits, or an
    /// object of type `ty` when `bits` is zero.
    /// `target_fn` is the function type an object of pointer type leads to.
    pub(super) fn parse_init_leaf_for_bits(
        &mut self,
        ty: i64,
        bits: u32,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<InitLeaf, C5Error> {
        if self.measuring_init {
            self.skip_init_element_value()?;
            return Ok(InitLeaf::of(0, InitElemReloc::None, ty));
        }
        let at = self.site();
        let fn_checked = self.check_designator_initializer(ty, target_fn, at)?;
        let leaf = self.with_initializer_target(ty, Self::parse_constant_init_value)?;
        if !fn_checked {
            let flags = (leaf.is_zero_int(), false);
            self.check_constant_init_conversion(ty, target_fn, leaf.ty, flags, at)?;
        }
        if matches!(leaf.reloc, InitElemReloc::None) {
            self.check_constant_conversion(leaf.value, leaf.ty, ty, bits, at);
            if !self.initializes_as_is(leaf.ty, ty) {
                self.check_enum_conversion(leaf.enumeration.or(Some(leaf.ty)), ty, bits, at);
            }
        }
        Ok(leaf)
    }

    /// Parse one constant-expression initializer leaf into its bytes, the
    /// relocation kind they need and its type: an integer or float
    /// literal, a string literal or `&id` as a data offset, a function name
    /// as a code position, an enum or macro constant as its value, and the
    /// cast, parenthesized and conditional forms over those.
    pub(in crate::c5::compiler) fn parse_constant_init_value(
        &mut self,
    ) -> Result<InitLeaf, C5Error> {
        // A constant initializer's value position folds block-scope
        // `const` scalar objects (`static int x = h;` inside a function),
        // as C99 6.6p10 permits; type dimensions nested in the value (a compound
        // literal's `[N]`) re-mask the fold (see `const_object_fold`).
        self.const_object_fold += 1;
        let r = self.parse_constant_init_value_inner();
        self.const_object_fold -= 1;
        r
    }

    fn parse_constant_init_value_inner(&mut self) -> Result<InitLeaf, C5Error> {
        // C11 6.5.1.1 generic selection as an aggregate initializer
        // element: select the association, then evaluate the winning
        // expression as a constant (which may itself be an address).
        if self.lex.tk == Token::Generic {
            let after = self.generic_select_to_winner()?;
            let result = self.parse_constant_init_value()?;
            self.resume_after_generic(after)?;
            return Ok(result);
        }
        // `&(T){...}` -- the address of a compound literal, possibly with a
        // designator chain (`&((T){...}).member`) -- reaches the shared
        // constant-designation grammar through the `Token::AndOp` leaf
        // below, which handles the literal, grouping parens, and any
        // trailing `.member` / `[i]` steps in one pass (C99 6.5.2.5, 6.6p9).
        // A constant address of a global's sub-object: `&g.field`,
        // `g.array_field`, `(&buf[i])->field`. Takes priority over the
        // integer / `&global` leaves below, which only handle a whole
        // symbol with no member or index chain.
        let at = self.lex.tok_start();
        let known_miss = self
            .address_probe_miss
            .is_some_and(|(lo, hi)| lo <= at && at < hi);
        if (self.lex.tk == Token::AndOp || self.lex.tk == Token::Id || self.lex.tk == '(')
            && !known_miss
        {
            let snap = self.lex.snapshot();
            // A `:` or `)` terminator appears when this value is a
            // conditional arm (`cond ? &a : &b`) or a parenthesised leaf;
            // `,` / `}` terminate a brace-list element and `;` a scalar
            // declaration's initializer.
            if let Some(a) = self.parse_const_address()?
                && (self.lex.tk == ','
                    || self.lex.tk == '}'
                    || self.lex.tk == ':'
                    || self.lex.tk == ')'
                    || self.lex.tk == ';')
            {
                let reloc = InitElemReloc::Data(Some(a.sym_idx));
                return Ok(InitLeaf::of(a.off as i128, reloc, a.ty));
            }
            self.restore_lex(snap);
        }
        // An unparenthesized constant conditional `cond ? A : B` whose arms
        // may be address constants -- a dispatch table's
        // `.fn = COND ? impl : NULL`. The integer/float const-expr evaluator
        // below handles only arithmetic arms, so fold the constant condition
        // here and take the selected arm as a full init value (which may be a
        // function pointer, `&global`, or an integer). The parenthesized form
        // `( cond ? A : B )` is handled by the paren path below. The
        // speculative parse can emit a compound literal (bytes and
        // relocations), so the bail-out restores a full checkpoint. A `?`
        // scan gates the attempt: without one the parse cannot commit.
        if self.lex.scan_ahead_for_cond(i64::from(
            self.lex.tk == '(' || self.lex.tk == '{' || self.lex.tk == Token::Brak,
        )) {
            let cp = self.mark_parse();
            note_init_bookkeeping(0, 0, 1);
            let mut selected: Option<InitLeaf> = None;
            if let Ok(cond) = self.parse_const_expr_or()
                && self.lex.tk == Token::Cond
            {
                self.next()?; // `?`
                selected = self.parse_selected_cond_arms(cond != 0)?;
            }
            if let Some(v) = selected {
                return Ok(v);
            }
            self.rewind_parse(cp);
        }
        // A float literal is stored as its f64 bit pattern; the element
        // type drives the interpretation. C99 6.6 allows arithmetic over
        // floating operands, so a trailing `+ - * /` continues the
        // chain and folds in f64 precision.
        if self.lex.tk == Token::FloatNum {
            let v = self.const_float_literal()?;
            return self.float_init_chain(v);
        }
        // A signed numeric literal, intercepted only when a digit
        // follows the sign; the tail's `parse_constant_int` takes
        // `-(expr)` and `-IDENT`. C99 6.6 admits unary `-` on a numeric
        // literal, which for a float flips the IEEE-754 sign bit rather
        // than negating an integer, and 6.5.3.3p2 makes unary `+` the
        // identity.
        if self.lex.tk == Token::AddOp && self.lex.peek_after_whitespace_starts_digit() {
            let snap = self.lex.snapshot();
            self.next()?; // consume `+`
            if self.lex.tk == Token::FloatNum {
                let v = self.const_float_literal()?;
                return self.float_init_chain(v);
            }
            if self.lex.tk == Token::Num {
                self.restore_lex(snap);
                return self.parse_constant_init_scalar();
            }
            return Err(self.compile_err(
                Code::SYNTAX,
                format!(
                    "expected numeric literal after `+` in initializer (got {})",
                    crate::c5::token::describe(self.lex.tk)
                ),
            ));
        }
        if self.lex.tk == Token::SubOp && self.lex.peek_after_whitespace_starts_digit() {
            let snap = self.lex.snapshot();
            self.next()?; // consume `-`
            if self.lex.tk == Token::FloatNum {
                let v = self.const_float_literal()?;
                let neg = ConstVal::float(-v.as_f128(), v.expr_ty(), self.ld_format());
                return self.float_init_chain(neg);
            }
            if self.lex.tk == Token::Num {
                // A leading `-Num` may head a binary integer chain, so
                // rewind to the `-` and let the C99 6.6 precedence chain
                // consume it whole; a trailing operator left behind
                // would be counted as a brace-list entry.
                self.restore_lex(snap);
                return self.parse_constant_init_scalar();
            }
            return Err(self.compile_err(
                Code::SYNTAX,
                format!(
                    "expected numeric literal after `-` in initializer (got {})",
                    crate::c5::token::describe(self.lex.tk)
                ),
            ));
        }
        // A sign before a parenthesized float expression (`-(1.0e+308 *
        // 10.0)`, what `-INFINITY` expands to) takes the f64 folder,
        // which applies the sign; the integer fallback would coerce the
        // result to an `i64`.
        if self.lex.tk == Token::SubOp || self.lex.tk == Token::AddOp {
            let snap = self.lex.snapshot();
            self.next()?; // consume the sign
            let signed_float_paren =
                self.lex.tk == '(' && self.contents_until_close_paren_have_float()?;
            self.restore_lex(snap);
            if signed_float_paren {
                let v = self.parse_const_expr_add_val()?;
                return self.init_scalar_of(v);
            }
        }
        // A cast, a compound literal or a parenthesized constant
        // expression.
        if self.lex.tk == '(' {
            return self.parse_const_init_paren();
        }
        if self.lex.tk == '"' {
            let cp = self.mark_parse();
            let (addr, elem_ty, _) = self.stage_const_string()?;
            // A subscript or an operator makes the literal an operand
            // (`"..."[i]`, `"..." + n`); rewind past the staged bytes and
            // let the scalar evaluator fold the whole expression.
            let complete = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            if !complete {
                self.rewind_parse(cp);
                return self.parse_constant_init_scalar();
            }
            let ty = self.ptr_level(elem_ty);
            return Ok(InitLeaf::of(addr as i128, InitElemReloc::Data(None), ty));
        }
        if self.lex.tk == Token::AndOp {
            // A static initializer leaf that begins with `&` folds to a
            // constant address (C99 6.6p9): either a relocation-bearing
            // pointer (`&global` / `&func`, equivalent under C99 6.3.2.1p4)
            // or a byte offset (the C99 7.19 `offsetof` expansion
            // `&((T *)0)->field`). The designation grammar in `const_expr`
            // recurses through parentheses and casts, so `&foo`, `&(foo)`,
            // and `&arr[i]` all fold uniformly; a symbol root yields a Code /
            // Data relocation, and the offsetof form yields a bare offset.
            let cp = self.mark_parse();
            let a = self.parse_const_address_of()?;
            // A trailing operator means the address is an operand of a
            // larger constant expression (`&s.b - &s.a`, C99 6.5.6p9);
            // rewind -- including any staged compound literal -- and let
            // the full evaluator fold it to an integer.
            let complete = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            if !complete {
                self.rewind_parse(cp);
                return self.parse_constant_init_scalar();
            }
            return Ok(InitLeaf::of(
                a.value as i128,
                Self::init_elem_reloc_of(a),
                a.ty,
            ));
        }
        if self.lex.tk == Token::Id {
            return self.parse_const_init_identifier();
        }
        // Fall back to the shared constant evaluator.
        self.parse_constant_init_scalar()
    }

    /// A parenthesized constant initializer leaf (C99 6.6): a `(T)expr`
    /// cast, a compound literal `(T){...}` of array, scalar or struct type,
    /// or a parenthesized constant expression. The cursor is on the `(`.
    fn parse_const_init_paren(&mut self) -> Result<InitLeaf, C5Error> {
        // The cast and float-content probes both look past the `(`,
        // and the integer fall-through has to start outside it so a
        // trailing operator (`{ (127-13) << 23 }`) joins the chain.
        let snap = self.mark_parse();
        self.next()?;
        if self.lex_is_type_start() {
            return self.parse_const_init_cast(snap);
        }
        // `(cond ? A : B)` -- a constant conditional whose arms may be
        // address constants (C99 6.6: a conditional expression with a
        // constant condition is itself a constant expression). The
        // integer evaluator below can fold the value but not carry an
        // address-valued arm's relocation, so select the arm here and
        // keep its reloc. Falls through when the parens hold a plain
        // arithmetic expression.
        if let Some(leaf) = self.try_const_cond_init_value()? {
            // A pure-integer parenthesized conditional may be followed by
            // any binary operator (`(cond ? a : b) * N`, `(cond ? a : b)
            // | N << 8`) or another `?:`; continue the full const-expr
            // chain so the trailing operators are absorbed rather than
            // left for the brace list to misread as extra elements.
            // An arm no operator follows, or an address-valued one, is
            // returned as-is, with its own type.
            let ends = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            if let Some(seed) = leaf.arith()
                && !ends
            {
                let folded = self.parse_const_expr_cond_from(seed)?;
                return self.init_scalar_of(folded);
            }
            return Ok(leaf);
        }
        // The inner value, recursively: a relocation-bearing leaf --
        // `(func)`, `(&global)`, possibly multiply parenthesised, as
        // produced by the `(method_fn)(((void(*)(void))((fn))))`
        // method-table idiom -- or an arithmetic constant, which seeds
        // the operator chain past the `)`.
        {
            let inner = self.mark_parse();
            let leaf = self.parse_constant_init_value()?;
            // A comma operand: the evaluator folds the comma expression.
            if self.lex.tk == ',' {
                self.rewind_parse(snap);
                return self.parse_constant_init_scalar();
            }
            if self.lex.tk == ')'
                && let Some(seed) = leaf.arith()
            {
                self.next()?; // consume the matching `)`
                let v = self.parse_const_expr_cond_from(seed)?;
                return self.init_scalar_of(v);
            }
            if !matches!(leaf.reloc, InitElemReloc::None | InitElemReloc::FloatBits)
                && self.lex.tk == ')'
            {
                self.next()?; // consume the matching `)`
                if self.at_initializer_end() {
                    return Ok(leaf);
                }
                // An operand of a trailing operator (`((char *)f) + 6`).
                self.rewind_parse(snap.clone());
                return self.parse_constant_init_scalar();
            }
            self.rewind_parse(inner);
        }
        // A float token anywhere up to the matching `)` puts the whole
        // sub-expression through the f64 folder, so `(1.0f + 2.0f) *
        // 4.0f` round-trips; integer parens fall through, where a
        // trailing operator is absorbed too.
        if self.contents_until_close_paren_have_float()? {
            let seed = self.parse_const_expr_unary_val()?;
            let v = self.parse_const_expr_add_from(seed)?;
            if self.lex.tk != ')' {
                return Err(self.compile_err(Code::SYNTAX, "close paren expected in initializer"));
            }
            self.next()?;
            return self.float_init_chain(v);
        }
        // A cast around a string literal inside grouping parens,
        // `((const T *)"...")`: the outer `(` is not a cast start but
        // the value still carries a Data relocation, which the integer
        // evaluator would drop for the parse-time offset. The shape
        // `(<type-tokens>*) "..."` is peeked for before the recursion.
        if self.lex.tk == '(' {
            let peek_snap = self.mark_parse();
            self.next()?; // consume inner `(`
            let inner_is_cast = self.lex_is_type_start();
            let mut is_cast_of_string = false;
            if inner_is_cast {
                let _ = self.parse_const_type_name()?;
                if self.lex.tk == ')' {
                    self.next()?;
                    is_cast_of_string = self.lex.tk == '"';
                }
            }
            self.rewind_parse(peek_snap.clone());
            if is_cast_of_string {
                let leaf = self.parse_constant_init_value()?;
                if self.lex.tk != ')' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "close paren expected in initializer")
                    );
                }
                self.next()?;
                return Ok(leaf);
            }
        }
        // Rewind, so the integer evaluator below takes the whole
        // `(expr) op rhs` chain as one expression; its primaries cover
        // the string-literal and offsetof forms.
        self.rewind_parse(snap.clone());
        self.parse_constant_init_scalar()
    }

    /// The `(T)` head of a parenthesized constant leaf: a compound literal
    /// `(T){...}` of array, scalar or struct type, or a cast applied to a
    /// constant operand (C99 6.5.2.5, 6.6). `snap` is the cursor at the `(`,
    /// restored where the leaf turns out to be an arithmetic expression the
    /// const-expr evaluator has to read whole.
    fn parse_const_init_cast(&mut self, snap: ParseMark) -> Result<InitLeaf, C5Error> {
        let name = self.parse_const_type_name()?;
        let cast_ty = name.ty;
        // C99 6.5.2.5 array-typed compound literal:
        // `(T[]){...}` / `(T[N]){...}`. The array name decays to a
        // pointer to its first element, so the literal contributes
        // an anonymous static array and the element stores its
        // address. Distinguished from a plain cast by the `[`, or
        // for an array typedef (`(row){...}`) by the `{` past `)`.
        if self.lex.tk == Token::Brak || self.at_array_type_literal(&name)? {
            let elem = (cast_ty, name.fn_ty.clone());
            let (v, reloc, dims) = self.parse_array_compound_literal(elem, &name.dims)?;
            if let InitElemReloc::Data(Some(sym)) = reloc {
                self.symbols[sym].storage_is_const = name.object_is_const;
                self.reject_automatic_compound_literal(sym)?;
                if !self.at_initializer_end() {
                    // An operand (`(char[]){1, 2} + 1`).
                    let seed = self.literal_row_addr(sym, v as i64, cast_ty, &dims, 0);
                    let v = self.parse_const_expr_cond_from(seed)?;
                    return self.init_scalar_of(v);
                }
            }
            // An array of arrays decays to a pointer to its first row.
            let ty = self.array_value_ty(cast_ty, &dims);
            return Ok(InitLeaf::of(v, reloc, ty));
        }
        self.reject_cast_type(!name.dims.is_empty(), name.is_function)?;
        // A `void` operand of a comma; see `parse_const_expr_comma_val`.
        if is_void_ty(cast_ty) {
            self.rewind_parse(snap);
            self.parse_const_expr_discarded()?;
            if self.lex.tk != ',' {
                self.reject_void_value(cast_ty)?;
            }
            return Ok(InitLeaf::of(0, InitElemReloc::None, cast_ty));
        }
        // C99 6.5.2.5 scalar-typed compound literal `(T){ v }`: the
        // brace holds a single value; the result is that value
        // converted to `T`, keeping any relocation it carries.
        if self.lex.tk == ')' && !is_struct_value_ty(cast_ty) {
            let paren_snap = self.mark_parse();
            self.next()?;
            if self.lex.tk == '{' {
                self.next()?;
                let leaf = self.parse_init_leaf_for(cast_ty)?;
                let (v, reloc) = (leaf.value, leaf.reloc);
                self.accept(',')?;
                if self.lex.tk != '}' {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "scalar compound literal holds a single value",
                    ));
                }
                self.next()?;
                let leaf = match leaf.arith() {
                    Some(v) => self.init_scalar_of(self.const_convert(v, cast_ty))?,
                    None => InitLeaf::of(v, reloc, cast_ty),
                };
                return Ok(InitLeaf {
                    ty: cast_ty,
                    enumeration: None,
                    ..leaf
                });
            }
            self.rewind_parse(paren_snap.clone());
        }
        // The whole element folds with the cast applied first: a cast
        // in arithmetic strides by its pointee (`(char *)&s.b - (char
        // *)&s.a`, C99 6.5.6) and must not be dropped by the reloc-leaf
        // shortcut below. The result stands when it consumed the whole
        // element: an arithmetic one only when it staged nothing, an
        // address with the relocation against what it staged.
        {
            let cp = self.mark_parse();
            let data_before = self.data.len();
            self.restore_lex(snap.tokens());
            let whole = self.parse_const_expr_cond_val();
            let ends = self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ':';
            let done = ends && self.data.len() == data_before;
            match whole {
                Ok(v @ ConstVal::Float { .. }) if done => {
                    return self.init_scalar_of(v);
                }
                Ok(v @ ConstVal::Int { .. }) if done => {
                    return self.init_scalar_of(v);
                }
                Ok(v @ ConstVal::Addr(a)) if ends && a.root.is_symbolic() => {
                    return self.init_scalar_of(v);
                }
                _ => self.rewind_parse(cp),
            }
        }
        // A cast of an arithmetic operand converts to the target type
        // (C99 6.5.4, 6.3.1.3), so the element goes to the
        // constant-expression evaluator, which applies every cast in the
        // chain at its own width: `(long)(int)0x92492493` sign-extends
        // through `int`. A cast of a relocation-bearing leaf only
        // retypes the address and takes the skip-and-recurse path below.
        if !self.post_cast_is_reloc_leaf()? {
            self.rewind_parse(snap);
            return self.parse_constant_init_scalar();
        }
        if self.lex.tk != ')' {
            return Err(self.compile_err(
                Code::SYNTAX,
                "close paren expected after cast in initializer",
            ));
        }
        self.next()?;
        let leaf = self.parse_constant_init_value()?;
        Ok(InitLeaf {
            ty: cast_ty,
            enumeration: None,
            ..leaf
        })
    }

    /// An identifier as a constant initializer leaf: `__func__`, an enum
    /// constant, a function designator, a `static const` object whose value
    /// folds, or an array / function name that decays to its address.
    fn parse_const_init_identifier(&mut self) -> Result<InitLeaf, C5Error> {
        let idx = self.lex.curr_id_idx;
        let class = self.symbols[idx].class;
        // C99 6.4.2.2: __func__ / __FUNCTION__ / __PRETTY_FUNCTION__
        // decay to a pointer to the enclosing function's name, an address
        // constant the evaluator folds with what follows (`__func__ + 1`),
        // so the undeclared name is not taken as a forward fn.
        if self.is_func_name_ident() {
            return self.parse_constant_init_scalar();
        }
        // A name with no declaration is either a builtin the constant
        // evaluator folds (C99 6.6p10) or undeclared; the evaluator
        // tells the two apart and diagnoses whichever holds. A fold may
        // select an address constant (`__builtin_choose_expr` over an
        // array), which carries its relocation.
        if class == 0 {
            return self.parse_constant_init_scalar();
        }
        // A declared name followed by `(` is a call, not the symbol's
        // address: taking the branches below would consume the name
        // alone and leave the argument list to be misread as further
        // elements. A static initializer admits a call only when it
        // folds (a library function over a literal), so defer to the
        // evaluator and fall through when it cannot, leaving the
        // diagnostics below to report the shape.
        if self.lex.peek_after_whitespace(b'(') {
            let snap = self.mark_parse();
            let nonconst = self.pending.const_expr_nonconst;
            if let Ok(leaf) = self.parse_constant_init_scalar() {
                return Ok(leaf);
            }
            self.rewind_parse(snap.clone());
            self.pending.const_expr_nonconst = nonconst;
        }
        // `f + 3`: GNU arithmetic on a function address, an evaluator operand.
        if (class == Token::Fun as i64 || class == Token::Sys as i64)
            && !self.id_ends_initializer()?
        {
            return self.parse_constant_init_scalar();
        }
        if class == Token::Fun as i64 {
            self.warn_deprecated_use(idx);
            self.symbols[idx].binding.was_referenced = true;
            let ent_pc = self.symbols[idx].val;
            self.next()?;
            let ty = self.ptr_level(self.symbols[idx].type_);
            return Ok(InitLeaf::of(ent_pc as i128, InitElemReloc::Code(idx), ty));
        }
        if class == Token::Num as i64 {
            // A bare enum / macro value, or the head of a constant
            // arithmetic expression: the integer-constant evaluator
            // folds the trailing operator chain per C99 6.6.
            return self.parse_constant_init_scalar();
        }
        if class == Token::Sys as i64 {
            // A libc binding's address lives in the loader's GOT / IAT
            // and cannot be folded at compile time, so the slot takes a
            // per-binding trampoline that re-dispatches through an
            // external call. The CodeReloc names the trampoline's
            // symbol, whose `val` [`Compiler::emit_sys_trampolines`]
            // fills in during the post-parse fixup; a call through the
            // slot sees an ordinary function pointer.
            let tr_idx = self.ensure_sys_trampoline_sym(idx);
            self.warn_deprecated_use(idx);
            self.next()?;
            let ty = self.ptr_level(self.symbols[idx].type_);
            return Ok(InitLeaf::of(0, InitElemReloc::Code(tr_idx), ty));
        }
        if class == Token::Glo as i64 {
            // A scalar global names its value, not its address, so the
            // shared evaluator decides it: a const-qualified object
            // folds, the rest is rejected. Only an array
            // decays here.
            if self.symbols[idx].array_size == 0 && !self.symbols[idx].is_zero_len_array {
                return self.parse_constant_init_scalar();
            }
            // C99 6.3.2.1p3 array decay: the value is the array's
            // data-segment offset plus a DataReloc.
            let cp = self.mark_parse();
            self.warn_deprecated_use(idx);
            let mut off = self.symbols[idx].val;
            let array_size = self.symbols[idx].array_size;
            let inner_dim = self.symbols[idx].inner_array_size;
            let elem_ty = self.symbols[idx].type_;
            let rank = self.symbols[idx].array_dims.len().max(1);
            self.next()?;
            // A trailing `[N]` run that stops at a row of a
            // multi-dimensional array decays to that row's address.
            //
            // TODO: a symbol records only the second dimension of `T
            // name[A][B]`, so there is no stride for a third index. A
            // `[0]` past the second is accepted, since it leaves the
            // address unchanged; a non-zero one is rejected.
            let mut depth: usize = 0;
            while self.lex.tk == Token::Brak {
                // One that reaches an element designates its value (C99
                // 6.3.2.1p2), which only the evaluator folds or rejects.
                if depth + 1 >= rank {
                    self.rewind_parse(cp);
                    return self.parse_constant_init_scalar();
                }
                self.next()?;
                let n = self.parse_constant_int_folding_const_objects()?;
                if self.lex.tk != ']' {
                    return Err(self.compile_err(
                        Code::SYNTAX,
                        format!(
                            "close bracket expected in `{}[...]` initializer",
                            self.symbols[idx].name
                        ),
                    ));
                }
                self.next()?;
                let stride: i64 = if depth == 0 {
                    if inner_dim > 0 {
                        // 2D / 3D: first index strides over rows.
                        inner_dim * self.size_of_type(elem_ty) as i64
                    } else if array_size > 0 {
                        self.size_of_type(elem_ty) as i64
                    } else {
                        1
                    }
                } else if depth == 1 {
                    // Second index: scalar element stride.
                    self.size_of_type(elem_ty) as i64
                } else {
                    // No recorded stride past the second dimension.
                    if n != 0 {
                        return Err(self.compile_err(
                            Code::UNSUPPORTED,
                            format!(
                                "static initializer index past 2D for `{}` -- \
                             c5 only tracks two dimensions, only `[0]` is \
                             accepted beyond that",
                                self.symbols[idx].name
                            ),
                        ));
                    }
                    0
                };
                off += n * stride;
                depth += 1;
            }
            if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                self.rewind_parse(cp);
                return self.parse_constant_init_scalar();
            }
            let ty = self.ptr_level(elem_ty);
            return Ok(InitLeaf::of(
                off as i128,
                InitElemReloc::Data(Some(idx)),
                ty,
            ));
        }
        Err(self.compile_err(
            Code::CONSTANT_EXPRESSION,
            format!(
                "identifier `{}` is not a constant-expression value",
                self.symbols[idx].name
            ),
        ))
    }

    /// A scalar initializer element folded by the shared constant
    /// evaluator. C99 6.6p9 admits an integer constant expression added
    /// to an address constant in either order, so `N + &obj` reaches
    /// here with the integer leading and only the evaluator can tell the
    /// two apart.
    fn parse_constant_init_scalar(&mut self) -> Result<InitLeaf, C5Error> {
        let v = self.parse_const_expr_cond_val()?;
        self.init_scalar_of(v)
    }

    /// A floating leaf `v` and the `+ - * /` chain that may follow it.
    fn float_init_chain(&mut self, v: ConstVal) -> Result<InitLeaf, C5Error> {
        let v = if self.tk_is_float_arith_op() {
            self.parse_const_expr_add_from(v)?
        } else {
            v
        };
        self.init_scalar_of(v)
    }

    /// The relocation an address constant's root calls for.
    fn init_elem_reloc_of(a: crate::c5::compiler::const_expr::ConstAddr) -> InitElemReloc {
        use crate::c5::compiler::const_expr::ConstRoot;
        match a.root {
            ConstRoot::None => InitElemReloc::None,
            ConstRoot::Data(idx) => InitElemReloc::Data(Some(idx)),
            ConstRoot::Code(idx) => InitElemReloc::Code(idx),
            ConstRoot::Label(l) => InitElemReloc::Label(l),
        }
    }

    /// A folded constant as an initializer element: a symbol-relative
    /// address carries its relocation, a floating value its `f64` bit
    /// pattern, and an integer is a plain value.
    pub(super) fn init_scalar_of(&self, v: ConstVal) -> Result<InitLeaf, C5Error> {
        match v {
            ConstVal::Addr(a) if a.root.is_symbolic() => Ok(InitLeaf::of(
                a.value as i128,
                Self::init_elem_reloc_of(a),
                a.ty,
            )),
            ConstVal::Float { val, ty } => Ok(InitLeaf::of(
                val.to_bits() as i128,
                InitElemReloc::FloatBits,
                ty,
            )),
            v => {
                let v = self.require_integer_const(v)?;
                Ok(InitLeaf {
                    enumeration: v.enumeration(),
                    ..InitLeaf::of(v.as_i128(), InitElemReloc::None, v.expr_ty())
                })
            }
        }
    }

    /// Initialize one scalar / pointer leaf of type `ty` at target
    /// offset `at` (an absolute `self.data` index for `Data`, a byte
    /// offset relative to `local_val` for `Runtime`) from the current
    /// initializer position. The `Data` arm folds a constant leaf and
    /// stages its bytes; the `Runtime` arm evaluates the leaf as an
    /// assignment-expression and records a runtime store element.
    pub(in crate::c5::compiler) fn init_leaf_scalar(
        &mut self,
        target: InitTarget,
        at: i64,
        leaf: (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
    ) -> Result<(), C5Error> {
        let ty = leaf.0;
        // C99 6.7.9p11: a scalar member's initializer may be enclosed
        // in braces; strip a single wrapper on either target path.
        let braced_scalar = !self.is_traversable_aggregate_ty(ty) && self.lex.tk == '{';
        if braced_scalar {
            self.next()?;
        }
        let r = self.init_leaf_scalar_value(target, at, leaf);
        if braced_scalar && r.is_ok() {
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
        }
        r
    }

    fn init_leaf_scalar_value(
        &mut self,
        target: InitTarget,
        at: i64,
        (ty, target_fn): (i64, &Option<(crate::badc_codegen::symbol::FnType, i64)>),
    ) -> Result<(), C5Error> {
        match target {
            InitTarget::Data { .. } => {
                let InitLeaf { value, reloc, .. } =
                    self.parse_init_leaf_for_bits(ty, 0, target_fn)?;
                let size = self.size_of_type(ty);
                self.write_init_value(at as usize, size, value, reloc, ty)?;
                Ok(())
            }
            InitTarget::Runtime { local_val, .. } => {
                self.emit_lea(local_val);
                if at > 0 {
                    self.ast_psh();
                    self.emit_imm(at);
                    self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
                }
                self.ast_psh();
                // Assignment precedence: a `,` between entries is the
                // list delimiter, not a comma operator.
                let site = self.site();
                self.expr(Token::Assign as i64)?;
                // C99 6.7.9p11: convert as in assignment (integer leaf
                // of a floating member rounds through IEEE-754).
                if target_fn.is_some() {
                    self.check_initializer_expr_to((ty, target_fn), 0, site)?;
                } else {
                    self.check_initializer_expr(ty, 0, site)?;
                }
                self.convert_assign_rhs(ty);
                let v = self.ast_acc;
                self.ast_assign();
                if let Some(value) = v {
                    self.stage_runtime_store(crate::c5::ast::RuntimeInitElement {
                        offset: at,
                        value: crate::c5::ast::RuntimeInitValue::Expr(value),
                        ty,
                        bitfield: None,
                    });
                }
                Ok(())
            }
        }
    }

    /// Emit one runtime scalar store `local[off] = expr` for an array
    /// element -- the shared runtime leaf, used by the array filler.
    pub(in crate::c5::compiler) fn emit_array_leaf_runtime(
        &mut self,
        local_val: i64,
        off: i64,
        ty: i64,
    ) -> Result<(), C5Error> {
        let elem_fn = self.array_elem_fn.clone();
        let target = InitTarget::Runtime { local_val, base: 0 };
        self.init_leaf_scalar(target, off, (ty, &elem_fn))
    }

    /// Peek tokens from the current position (just past an
    /// already-consumed `(`) up to the matching `)`; returns true
    /// if any FloatNum literal appears inside. Used by the
    /// initializer paren branch to decide between the integer
    /// constant evaluator and the f64 folder. Snapshots /
    /// restores the lexer so the caller's position is unchanged.
    fn contents_until_close_paren_have_float(&mut self) -> Result<bool, C5Error> {
        let snap = self.lex.snapshot();
        let mut depth: i64 = 1;
        let mut has_float = false;
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else if self.lex.tk == Token::FloatNum {
                has_float = true;
                break;
            }
            self.next()?;
        }
        self.restore_lex(snap);
        Ok(has_float)
    }

    /// True when `self.lex.tk` is `+ / - / * / /` -- the binary
    /// float operators the constant-initializer evaluator
    /// recognizes. Whitespace-only check; doesn't consume.
    fn tk_is_float_arith_op(&self) -> bool {
        self.lex.tk == Token::AddOp
            || self.lex.tk == Token::SubOp
            || self.lex.tk == Token::MulOp
            || self.lex.tk == Token::DivOp
    }
}
