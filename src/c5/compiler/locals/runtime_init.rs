//! Detection and emission of initializers evaluated at run time.

use alloc::format;

use super::{C5Error, Code, Compiler, InitTarget, OperandScan, Token, struct_id_of};

impl Compiler {
    /// True when reading symbol `idx` by value yields a runtime
    /// result rather than a constant. A file-scope (Glo) scalar or
    /// pointer object's stored value is not a constant expression
    /// (C99 6.6), so an aggregate initializer element that reads it
    /// needs the per-element runtime store path. Global arrays and
    /// functions decay to a constant address and stay constant; a
    /// preceding `&` (address-of) is also constant and is excluded by
    /// the caller. A whole-struct value read is left on the constant
    /// path because the runtime initializer doesn't lower nested
    /// struct copies yet.
    fn glo_value_read_is_runtime(&self, idx: usize) -> bool {
        let s = &self.symbols[idx];
        if s.class != Token::Glo as i64 || s.array_size != 0 || s.is_zero_len_array {
            return false;
        }
        // A non-array global read by value -- scalar load or whole-struct
        // member copy -- happens at runtime for automatic storage; the
        // constant grammar only admits addresses and folded const
        // scalars.
        true
    }

    /// Whether an identifier value in an automatic-storage initializer
    /// forces the per-member runtime-store path. Locals and file-scope
    /// scalar reads are runtime values; an address (`&id`, a function
    /// name, an array name's decay) is materialized by a runtime store
    /// so the staged template carries no absolute relocation.
    fn init_id_needs_runtime(&self, prev_was_amp: bool) -> bool {
        let s = &self.symbols[self.lex.curr_id_idx];
        if s.class == Token::Loc as i64 {
            return true;
        }
        if prev_was_amp && (s.class == Token::Glo as i64 || s.class == Token::Fun as i64) {
            return true;
        }
        if s.class == Token::Fun as i64
            || (s.class == Token::Glo as i64 && (s.array_size != 0 || s.is_zero_len_array))
        {
            return true;
        }
        self.glo_value_read_is_runtime(self.lex.curr_id_idx)
    }

    /// On `(` in an initializer pre-scan: whether it opens a compound
    /// literal whose object the element keeps a pointer to -- `&(T){...}`,
    /// or an array literal, which decays to its address (C99 6.3.2.1p3).
    /// Inside a function body the literal has automatic storage duration
    /// (6.5.2.5p5), so the aggregate holding its address fills at runtime
    /// rather than from a staged template; a literal read by value stays
    /// on the constant path. The lexer position is unchanged on return.
    fn paren_opens_escaping_literal(&mut self, prev_was_amp: bool) -> Result<bool, C5Error> {
        let snap = self.mark_parse();
        self.next()?;
        let mut escapes = false;
        if self.lex_is_type_start() {
            let mut array = false;
            let mut depth: i64 = 1;
            while depth > 0 && self.lex.tk != 0 {
                if self.lex.tk == '(' {
                    depth += 1;
                } else if self.lex.tk == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else if self.lex.tk == Token::Brak
                    || (self.is_lex_typedef_name()
                        && self.symbols[self.lex.curr_id_idx].array_size != 0)
                {
                    array = true;
                }
                self.next()?;
            }
            self.next()?;
            escapes = self.lex.tk == '{' && (prev_was_amp || array);
        }
        self.rewind_parse(snap.clone());
        Ok(escapes)
    }

    /// Pre-scan an array initializer's brace list (current token
    /// must be `{`) and return `(element_count, needs_runtime)`.
    /// The count is the number of top-level (comma-separated)
    /// elements, used by the deferred-size `T xs[] = {...}` path.
    /// The runtime flag is true when any element involves a
    /// non-constant value -- a Loc-class identifier, a file-scope
    /// scalar read by value, an indexed read, a member access, or a
    /// function call.
    pub(in crate::c5::compiler) fn scan_array_init(&mut self) -> Result<(i64, bool), C5Error> {
        debug_assert!(self.lex.tk == '{');
        let snap = self.mark_parse();
        self.next()?; // consume `{`
        let mut depth: i64 = 1;
        let mut needs_runtime = false;
        let mut count: i64 = 0;
        // Detect an empty list (`{}`) -- 0 elements rather than 1.
        let mut saw_any = false;
        // Whether the previously scanned token was a unary/binary `&`
        // (see `init_id_needs_runtime` for the address rule).
        let mut prev_was_amp = false;
        // Whether the previously scanned token was the `&&` of a label
        // address, whose operand names a label rather than an object.
        let mut prev_was_label_addr = false;
        // Tells binary `&&` from the `&&label` prefix.
        let mut scan = OperandScan::new();
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '(' && self.lex.peek_after_whitespace(b'{') {
                // A GNU statement expression `({ ... })` element is not a
                // constant expression (C99 6.6); its `{`/`}` still balance
                // the depth counter on the following iterations.
                needs_runtime = true;
                saw_any = true;
            } else if self.lex.tk == '(' && self.paren_opens_escaping_literal(prev_was_amp)? {
                needs_runtime = true;
                saw_any = true;
            } else if self.lex.tk == '{' {
                // A brace-enclosed element (`{ ... }`, possibly empty like
                // `{ }`) counts even when it holds no scalar token, so mark
                // the current element non-empty at the top level.
                if depth == 1 {
                    saw_any = true;
                }
                depth += 1;
            } else if self.lex.tk == '}' {
                depth -= 1;
                if depth == 0 {
                    if saw_any {
                        count += 1;
                    }
                    break;
                }
            } else if self.lex.tk == ',' && depth == 1 {
                if saw_any {
                    count += 1;
                }
                saw_any = false;
                prev_was_amp = false;
                prev_was_label_addr = false;
                scan = OperandScan::new();
                self.next()?;
                continue;
            } else if self.lex.tk == Token::Id {
                saw_any = true;
                if !prev_was_label_addr {
                    if self.init_id_needs_runtime(prev_was_amp) {
                        needs_runtime = true;
                    }
                    if self.lex.peek_after_whitespace(b'[') || self.lex.peek_after_whitespace(b'(')
                    {
                        needs_runtime = true;
                    }
                }
            } else if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                needs_runtime = true;
                saw_any = true;
            } else if self.lex.tk == Token::Lan && !scan.ends_operand() {
                // `&&label` (GNU C labels as values). The block address is a
                // link-time constant, so the element does not force the
                // runtime path. The binary logical AND shares the
                // spelling; only an operand can precede that one.
                saw_any = true;
            } else {
                saw_any = true;
            }
            prev_was_amp = self.lex.tk == Token::AndOp;
            prev_was_label_addr = self.lex.tk == Token::Lan && !scan.ends_operand();
            self.operand_scan_advance(&mut scan);
            self.next()?;
        }
        self.rewind_parse(snap);
        Ok((count, needs_runtime))
    }

    /// True when an element of the array initializer under the cursor
    /// is not a compile-time constant, so the initializer needs the
    /// per-element runtime store path rather than packed bytes plus one
    /// copy. The lexer position is unchanged on return. Constant here
    /// means a literal, an enum or macro constant, a bare file-scope
    /// scalar constant, and casts and parentheses over the same;
    /// everything else -- a `Loc`-class reference, an indexed read,
    /// member access, a call, an address -- is a runtime value.
    pub(in crate::c5::compiler) fn array_init_needs_runtime(&mut self) -> Result<bool, C5Error> {
        Ok(self.scan_array_init()?.1)
    }

    /// Emit per-element store sequences for a local-array
    /// initializer whose elements aren't all compile-time
    /// constants. C99 6.7.8 paragraph 13 specifies that each
    /// element is initialized as if by assignment in declaration
    /// order. Positions the brace list leaves out keep the zero
    /// seed every caller Mcpy's into the slot first (6.7.8p21).
    ///
    /// `local_val` is the base slot offset (negative, from FP);
    /// `ty` the element type; `max` the declared dimension. On
    /// entry the current token is `{`; on return it's the token
    /// after the matching `}`.
    /// `elem` is the element type and the function type an element leads
    /// to, if any. Returns the elements the list reached.
    pub(in crate::c5::compiler) fn emit_local_array_init_runtime(
        &mut self,
        local_val: i64,
        base: i64,
        elem: (i64, Option<(crate::badc_codegen::symbol::FnType, i64)>),
        total_count: i64,
        inner_dims: &[i64],
        var_name: &str,
    ) -> Result<i64, C5Error> {
        let (ty, elem_fn) = elem;
        let elem_size = self.size_of_type(ty) as i64;
        // Build the full dimension list, outermost first. `inner_dims`
        // are the fixed inner dimensions (`array_dims[1..]`); the outer
        // count is the total element count divided by their product (1
        // for a one-dimensional array).
        let inner_span: i64 = inner_dims.iter().product();
        let outer = if inner_span > 0 {
            total_count / inner_span
        } else {
            total_count
        };
        let mut dims = alloc::vec::Vec::with_capacity(inner_dims.len() + 1);
        dims.push(outer.max(0));
        dims.extend_from_slice(inner_dims);
        let outer = core::mem::replace(&mut self.array_elem_fn, elem_fn);
        let r = self.fill_array_init_runtime(local_val, base, &dims, ty, elem_size, var_name);
        self.array_elem_fn = outer;
        r
    }

    /// Parse one brace level of a runtime array initializer at byte
    /// offset `base` within the local, recursing for each inner
    /// dimension. C99 6.7.8: a nested `{ ... }` opens a sub-array;
    /// brace elision (a value where a sub-array is expected) fills the
    /// sub-array's leaves in row-major order. Omitted trailing
    /// positions keep the zero seed the caller wrote (6.7.8p21). On
    /// entry the current token is `{`; on return it is the token after
    /// the matching `}`.
    fn fill_array_init_runtime(
        &mut self,
        local_val: i64,
        base: i64,
        dims: &[i64],
        ty: i64,
        elem_size: i64,
        var_name: &str,
    ) -> Result<i64, C5Error> {
        debug_assert!(self.lex.tk == '{');
        self.next()?; // consume `{`
        let child = &dims[1..];
        let total: i64 = dims.iter().product();
        self.restart_runtime_subobject(base, total * elem_size);
        // Flat element cursor; designators and entries move it the same
        // way as in `collect_array_initializer`.
        let mut cursor: i64 = 0;
        let mut reached: i64 = 0;
        while self.lex.tk != '}' {
            let desig = self.take_chained_array_designator(child, dims[0])?;
            if desig.is_none() && cursor >= total {
                self.drop_excess_initializers("array")?;
                break;
            }
            let mut range_end: i64 = 0;
            // The level the entry fills: the chain's depth for a
            // designated entry; for a positional one the outermost level
            // whose row boundary the cursor sits on (C99 6.7.8p17 resumes
            // at the subobject after the designated one).
            let level = match &desig {
                Some(d) => {
                    cursor = d.base;
                    range_end = d.range_end;
                    d.depth
                }
                None => (0..=child.len())
                    .find(|&k| {
                        let s: i64 = child[k..].iter().product();
                        s > 0 && cursor % s == 0
                    })
                    .unwrap_or(child.len()),
            };
            let sub = &child[level..];
            let span: i64 = sub.iter().product::<i64>().max(1);
            let end = if range_end > 0 {
                range_end
            } else {
                cursor + span
            };
            if end > total {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    format!("too many initializers for array `{var_name}` (> {total})"),
                ));
            }
            // C99 6.7.8p7: the designator list may continue into the
            // element (`[i][j].field... = v`), naming a sub-object of a
            // fully indexed element; a range re-parses the chain and value
            // per element.
            if desig.as_ref().is_some_and(|d| d.element_chain) {
                if level != child.len() || !self.is_traversable_aggregate_ty(ty) {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`=` expected after `[N]` designator")
                    );
                }
                let value = self.lex.snapshot();
                for e in cursor..end {
                    if e > cursor {
                        self.restore_lex(value.clone());
                    }
                    let here = base + e * elem_size;
                    self.fill_element_field_designator_t(
                        struct_id_of(ty),
                        ty,
                        here,
                        InitTarget::Runtime {
                            local_val,
                            base: here,
                        },
                        e + 1 == end,
                    )?;
                }
                cursor = end;
                reached = reached.max(cursor);
                self.list_separator('}', "initializer")?;
                continue;
            }
            let off = base + cursor * elem_size;
            if level < child.len() {
                let string = match sub {
                    [row] => self.take_string_init(ty)?.map(|lit| (lit, *row as usize)),
                    _ => None,
                };
                if let Some((lit, row)) = string {
                    // C99 6.7.8p14: a string literal fills the row.
                    self.warn_string_overrun(&lit, row);
                    self.push_string_init_stores(off, &lit, row, ty);
                } else if self.lex.tk == '{' {
                    self.fill_array_init_runtime(local_val, off, sub, ty, elem_size, var_name)?;
                } else {
                    let rows = sub.last().copied();
                    self.fill_array_leaves_runtime(local_val, off, (span, rows), ty, elem_size)?;
                }
            } else if self.is_traversable_aggregate_ty(ty) {
                // Array-of-struct element (C99 6.7.8p17): recurse into the
                // struct initializer instead of the scalar-leaf path, which
                // would hand the element's `{` to the expression parser.
                // Reached when a struct-array MEMBER is forced onto the
                // runtime path by a non-constant element value (e.g.
                // `&mms->field[0]`); braces may be elided (6.7.8p20).
                self.emit_struct_array_element_runtime(local_val, off, struct_id_of(ty))?;
            } else if self.lex.tk == '{' {
                // C99 6.7.8p11: a scalar leaf may be brace-wrapped.
                self.next()?;
                self.emit_array_leaf_runtime(local_val, off, ty)?;
                self.accept(',')?;
                if self.lex.tk != '}' {
                    return Err(self.compile_err(
                        Code::SYNTAX,
                        "`}` expected after braced scalar initializer",
                    ));
                }
                self.next()?;
            } else {
                self.emit_array_leaf_runtime(local_val, off, ty)?;
            }
            // GNU range: the entry was evaluated once into the span at
            // `cursor`; the rest of the range copies its bytes.
            if end > cursor + span {
                self.push_runtime_range_copies(
                    off,
                    span * elem_size,
                    (end - cursor) / span - 1,
                    ty,
                );
            }
            cursor = end;
            reached = reached.max(cursor);
            self.list_separator('}', "initializer")?;
        }
        self.next()?; // consume `}`
        Ok(reached)
    }

    /// Append `extra` copy elements replicating the `span`-byte span at
    /// `src_off` to the spans that follow it -- the GNU range designator
    /// fill after its first span was stored. `ty` is the element type
    /// (the row's leaf type for a multi-dimensional row span).
    pub(in crate::c5::compiler) fn push_runtime_range_copies(
        &mut self,
        src_off: i64,
        span: i64,
        extra: i64,
        ty: i64,
    ) {
        for k in 1..=extra {
            self.stage_runtime_store(crate::c5::ast::RuntimeInitElement {
                offset: src_off + k * span,
                value: crate::c5::ast::RuntimeInitValue::Copy {
                    src_off,
                    bytes: span,
                },
                ty,
                bitfield: None,
            });
        }
    }

    /// Fill up to `n` scalar leaves at consecutive offsets from `base`
    /// (a brace-elided sub-array). Stops early at `}` -- the omitted
    /// trailing positions keep the caller's zero seed (C99 6.7.8p21).
    /// A string at a boundary of its `rows` fills that row (6.7.8p14).
    pub(in crate::c5::compiler) fn fill_array_leaves_runtime(
        &mut self,
        local_val: i64,
        base: i64,
        (n, rows): (i64, Option<i64>),
        ty: i64,
        elem_size: i64,
    ) -> Result<(), C5Error> {
        let mut k: i64 = 0;
        while k < n {
            if self.lex.tk == '}' {
                break;
            }
            // An aggregate element takes its own members from the same list
            // (C99 6.7.8p20), its braces elided too.
            let row = rows.filter(|&r| r > 0 && k % r == 0);
            if self.is_traversable_aggregate_ty(ty) {
                let sid = crate::badc_codegen::types::struct_id_of(ty);
                self.emit_struct_array_element_runtime(local_val, base + k * elem_size, sid)?;
                k += 1;
            } else if let Some(row) = row
                && let Some(lit) = self.take_string_init(ty)?
            {
                self.warn_string_overrun(&lit, row as usize);
                self.push_string_init_stores(base + k * elem_size, &lit, row as usize, ty);
                k += row;
            } else {
                self.emit_array_leaf_runtime(local_val, base + k * elem_size, ty)?;
                k += 1;
            }
            if !self.initializer_separator(true, k >= n)? {
                break;
            }
        }
        Ok(())
    }

    /// True when a field of the struct initializer under the cursor
    /// holds a value that is not a compile-time constant, so the
    /// initializer needs the per-field runtime store path rather than
    /// staged bytes plus one copy. The lexer position is unchanged on
    /// return. A leading designator is skipped before the value is
    /// checked; non-constants are the ones the array scanner takes --
    /// a `Loc`-class reference, a call, an indexed read, and member
    /// access through a dot or arrow that is not a designator.
    pub(in crate::c5::compiler) fn struct_init_needs_runtime(&mut self) -> Result<bool, C5Error> {
        debug_assert!(self.lex.tk == '{');
        let snap = self.mark_parse();
        self.next()?; // consume `{`
        let mut depth: i64 = 1;
        let mut needs_runtime = false;
        // At the start of each entry (just after `{` or `,`),
        // skip an optional designator chain so the value-side
        // tokens are the ones inspected for non-constants.
        // Multiple chained designators (`.outer.inner = ...`,
        // `[5][2] = ...`) are skipped in order.
        let mut at_entry_start = true;
        // Whether the previously scanned token was `&` (address-of).
        // An address-valued member (`&g`, a function name, an array
        // name's decay) takes the runtime path: automatic storage is
        // built by stores, so the staged template carries no absolute
        // relocation (as toolchains emit; an abs-reloc-free link --
        // a vDSO or firmware stub -- rejects a template relocation).
        let mut prev_was_amp = false;
        while depth > 0 && self.lex.tk != 0 {
            // Designator skip works at any depth: nested
            // `.inner = { .x = ... }` carries its own
            // entry-start-aligned designators that must be
            // peeled off before checking the value tokens.
            if at_entry_start && (self.lex.tk == Token::Dot || self.lex.tk == Token::Brak) {
                while self.lex.tk == Token::Dot || self.lex.tk == Token::Brak {
                    if self.lex.tk == Token::Dot {
                        self.next()?; // .
                        if self.lex.tk == Token::Id {
                            self.next()?; // field name
                        }
                    } else {
                        // `[N]` -- skip the constant integer
                        // through the matching `]`.
                        self.next()?; // [
                        let mut br_depth = 1;
                        while br_depth > 0 && self.lex.tk != 0 {
                            if self.lex.tk == Token::Brak {
                                br_depth += 1;
                            } else if self.lex.tk == ']' {
                                br_depth -= 1;
                                if br_depth == 0 {
                                    self.next()?; // consume `]`
                                    break;
                                }
                            }
                            self.next()?;
                        }
                    }
                }
                if self.lex.tk == Token::Assign {
                    self.next()?; // `=`
                }
                at_entry_start = false;
                prev_was_amp = false;
                continue;
            }
            if self.lex.tk == '(' && self.lex.peek_after_whitespace(b'{') {
                // A GNU statement expression `({ ... })` element is not a
                // constant expression (C99 6.6), so the aggregate fills at
                // runtime. Its `{`/`}` still balance the depth counter on the
                // following iterations.
                needs_runtime = true;
                at_entry_start = false;
            } else if self.lex.tk == '(' && self.paren_opens_escaping_literal(prev_was_amp)? {
                needs_runtime = true;
                at_entry_start = false;
            } else if self.lex.tk == '{' {
                depth += 1;
                at_entry_start = true;
            } else if self.lex.tk == '}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else if self.lex.tk == ',' {
                // `,` separator -- the next token begins a new
                // entry (positional or designator). At any
                // depth.
                at_entry_start = true;
                prev_was_amp = false;
                self.next()?;
                continue;
            } else if self.lex.tk == Token::Id {
                if self.init_id_needs_runtime(prev_was_amp) {
                    needs_runtime = true;
                }
                if self.lex.peek_after_whitespace(b'[') || self.lex.peek_after_whitespace(b'(') {
                    needs_runtime = true;
                }
                at_entry_start = false;
            } else if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                // Member access on a value -- non-constant.
                // Designator dots were consumed at entry start.
                needs_runtime = true;
                at_entry_start = false;
            } else {
                at_entry_start = false;
            }
            prev_was_amp = self.lex.tk == Token::AndOp;
            self.next()?;
        }
        self.rewind_parse(snap);
        Ok(needs_runtime)
    }
}
