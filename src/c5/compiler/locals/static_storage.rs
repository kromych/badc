//! Storage, alignment, and initialization of block-scope static objects.

use alloc::format;

use super::{
    C5Error, Code, Compiler, DataStore, DeclAlign, DesignatorRule, OperandScan, Token, Ty,
    struct_id_of,
};

impl Compiler {
    pub(in crate::c5::compiler) fn apply_static_local_align(
        &mut self,
        loc_idx: usize,
        ty: i64,
        a: &DeclAlign,
    ) {
        let want_align = if a.gnu_set {
            core::cmp::max(a.req_align as usize, self.unattributed_align_of(ty))
        } else {
            core::cmp::max(
                core::cmp::max(a.req_align.max(0) as usize, self.align_of_type(ty)),
                a.type_align.max(0) as usize,
            )
        };
        self.symbols[loc_idx].data_align = want_align.max(1) as i64;
        if want_align > 8 {
            self.note_static_align(want_align, self.lex.line);
            self.data_align = self.data_align.max(want_align);
        }
    }

    /// Placement alignment of a block-scope static's `bytes` of storage:
    /// the requirement [`Self::apply_static_local_align`] recorded.
    fn static_local_placement_align(&self, loc_idx: usize, ty: i64, bytes: i64) -> usize {
        let s = &self.symbols[loc_idx];
        let decl_align = s.data_align.max(0) as usize;
        let array = s.array_size != 0 || !s.array_dims.is_empty();
        self.data_placement_align(ty, decl_align, bytes, array)
    }

    /// Push the persistent emission record of a block-scope static: a
    /// `name.<n>` internal symbol carrying the object's offset, extent,
    /// and `used` / `section` attributes past the scope-exit restore of
    /// the scoped binding (toolchains emit the same `name.N` locals).
    /// Function close stamps `owner_ent_pc`; static DCE then treats the
    /// object as a per-instance part of its function. A thread-local's
    /// record carries a TLS offset, which the `.data` passes pass over.
    pub(in crate::c5::compiler) fn push_block_static_record(
        &mut self,
        loc_idx: usize,
        ty: i64,
        initialized: bool,
    ) -> Result<(), C5Error> {
        // A block-scope `static` has no linkage, so it cannot be weak.
        if self.pending.attrs.weak {
            return Err(self.weak_not_public(&self.symbols[loc_idx].name.clone()));
        }
        let final_array = self.symbols[loc_idx].array_size;
        let fam_tail = self.symbols[loc_idx].fam_init_bytes;
        let zero_len = self.symbols[loc_idx].is_zero_len_array;
        // The extent is whatever the allocator reserved. Re-deriving it
        // from the type can overstate the reservation, and an overstated
        // extent claims bytes of the following object or padding.
        let reserved = self.symbols[loc_idx].reserved_data_bytes;
        // A GNU asm-label names the object outright, so it replaces the
        // disambiguating `name.N` rather than being suffixed: the label is
        // the assembler name the declaration asked for.
        let name = match &self.symbols[loc_idx].asm_name {
            Some(label) => label.clone(),
            None => alloc::format!(
                "{}.{}",
                self.symbols[loc_idx].name,
                self.next_block_static_id
            ),
        };
        self.next_block_static_id += 1;
        let hash = crate::c5::lexer::hash_name(name.as_bytes());
        let record_idx = self.symbols.len();
        let src = &self.symbols[loc_idx];
        self.symbols.push(crate::badc_codegen::symbol::Symbol {
            name,
            token: Token::Id as i64,
            class: Token::Glo as i64,
            type_: ty,
            val: src.val,
            array_size: final_array,
            is_zero_len_array: zero_len,
            reserved_data_bytes: reserved,
            fam_init_bytes: fam_tail,
            data_align: src.data_align,
            is_thread_local: src.is_thread_local,
            linkage: crate::badc_codegen::symbol::Linkage::Internal,
            defined_here: true,
            has_initializer: true,
            implicit_zero: !initialized,
            runtime_initialized: src.runtime_initialized,
            storage_is_const: src.storage_is_const,
            // Declaration shape and debug facts, so an `Expr::Ident`
            // routed to the record reads what the binding declared.
            fn_type: crate::badc_codegen::symbol::FnType {
                params: crate::badc_codegen::symbol::FnParams {
                    types: src.params().to_vec(),
                    variadic: src.is_variadic(),
                    ..Default::default()
                },
                ..Default::default()
            },
            fn_ptr_indirection: src.fn_ptr_indirection,
            fn_ptr_ret_indirection: src.fn_ptr_ret_indirection,
            inner_array_size: src.inner_array_size,
            array_dims: src.array_dims.clone(),
            type_align: src.type_align,
            is_const_qualified: src.is_const_qualified,
            const_object_value: src.const_object_value,
            is_constexpr: src.is_constexpr,
            binding: crate::badc_codegen::symbol::BindingInfo {
                decl_spelling: src.binding.decl_spelling,
                decl_line: src.binding.decl_line,
                decl_file: src.binding.decl_file,
                decl_in_user_source: src.binding.decl_in_user_source,
                ..Default::default()
            },
            ..Default::default()
        });
        self.symbols[loc_idx].entity_record = Some(record_idx as u32);
        self.symbol_index.record(hash);
        self.apply_symbol_attributes(record_idx)?;
        self.pending_block_static_syms.push(record_idx);
        Ok(())
    }

    /// Record a deferred-size block-scope static's parsed element count,
    /// as the file-scope allocator does for `T x[] = { ... };`. An empty
    /// initializer yields a zero-length array, which reserves no storage;
    /// the placement model identifies objects by start offset, so it still
    /// takes a slot of its own rather than sharing the next object's.
    fn set_deferred_static_local_count(&mut self, loc_idx: usize, count: i64) {
        self.symbols[loc_idx].array_size = count;
        self.symbols[loc_idx].is_zero_len_array = count == 0;
        self.reserve_zero_length_array_slot(loc_idx);
    }

    /// Promote a `static T name [ = init];` local to a Glo-class symbol
    /// with persistent storage. C99 6.2.4p3: the storage lasts for the
    /// program run, so a later call re-enters the same slot, while the
    /// binding lives only inside the current function's scope, which the
    /// function-body cleanup pass restores. The initializer takes the
    /// file-scope rules.
    pub(in crate::c5::compiler) fn allocate_static_local(
        &mut self,
        loc_idx: usize,
        ty: i64,
        array_size: i64,
    ) -> Result<(), C5Error> {
        // Storage. Mirrors run_compile's file-scope allocator. A
        // zero-sized object (empty struct, GNU) still reserves one slot:
        // the data-DCE interval model and the named-section carve
        // identify objects by start offset, so no two may share one.
        // `static T a[]` reaches here only with an initializer, which sizes
        // it below; with none it is GNU `static T a[0]`, holding no element
        // and taking a byte of storage of its own.
        let zero_len = array_size == -1 && self.lex.tk != Token::Assign;
        let mut bytes = if zero_len {
            1
        } else if array_size == -1 {
            0
        } else {
            self.object_storage_bytes(ty, array_size)
        };
        // A flexible array member's initialized elements occupy storage
        // past `sizeof`, as at file scope; without the reservation the
        // field fill writes over whatever follows in `.data`.
        let fam_tail = self.flexible_array_init_tail_bytes(ty)?;
        if fam_tail > 0 {
            self.symbols[loc_idx].fam_init_bytes = fam_tail;
            bytes += fam_tail;
        }
        self.symbols[loc_idx].array_size = array_size.max(0);
        // A `static _Thread_local` local lives in the TLS block (`.tdata` /
        // `.tbss`), like a file-scope thread-local, not in `.data`. One with
        // an initializer is laid out in `.data` as a static local is, the
        // initializer's staging area, and moved to the TLS block after.
        let is_tls = self.symbols[loc_idx].is_thread_local;
        let staged = is_tls && self.lex.tk == Token::Assign;
        if array_size != -1 || zero_len {
            let store = if is_tls && !staged {
                DataStore::ThreadLocal
            } else {
                DataStore::Static
            };
            let align = self.static_local_placement_align(loc_idx, ty, bytes);
            self.check_static_storage(bytes)?;
            let off = match (is_tls, staged || self.lex.tk == Token::Assign) {
                (true, false) => self.reserve_thread_local_zero_bytes(align, bytes as usize),
                (false, _) if self.takes_zero_region(loc_idx, ty) => {
                    self.reserve_zero_bytes(align, bytes as usize)
                }
                _ => self.reserve_data_bytes(store, align, bytes as usize),
            };
            self.symbols[loc_idx].val = off;
            if !is_tls || staged {
                self.symbols[loc_idx].reserved_data_bytes = bytes;
            }
        }
        if self.lex.tk == Token::Assign {
            self.next()?;
            self.parse_static_local_initializer(loc_idx, ty, array_size)?;
            if staged {
                let bytes = self.symbols[loc_idx].reserved_data_bytes;
                let align = self.static_local_placement_align(loc_idx, ty, bytes);
                self.move_to_thread_local_storage(loc_idx, align)?;
            }
        }
        self.symbols[loc_idx].is_zero_len_array |= zero_len;
        Ok(())
    }

    /// The initializer of a static local, entered past its `=`: the
    /// file-scope forms, into the storage reserved in `.data` (reserved
    /// here for a deferred-size array).
    fn parse_static_local_initializer(
        &mut self,
        loc_idx: usize,
        ty: i64,
        array_size: i64,
    ) -> Result<(), C5Error> {
        // A `&&label` element (GNU C labels as values) is a link-time
        // constant: the data image gets a label relocation, as it
        // does for `&func`. Only a genuinely non-constant element
        // alongside one still needs stores at the declaration point.
        if self.lex.tk == '{'
            && self.array_init_has_label_addr()?
            && self.array_init_needs_runtime()?
        {
            if self.symbols[loc_idx].is_thread_local {
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    "a label address in a `_Thread_local` initializer is not supported",
                ));
            }
            return self.emit_static_array_init_runtime(loc_idx, ty, array_size);
        }
        if array_size == -1 {
            if self.is_traversable_aggregate_ty(ty) {
                // Static-local of struct array, deferred size:
                // `static struct T xs[] = { {...}, {...}, ... };`
                // Pre-scan the source for the element count so
                // each element's storage stays contiguous even if
                // an element's parse appends a string literal to
                // `self.data`.
                let elem_size = self.size_of_type(ty);
                if self.lex.tk != '{' {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "array initializer must start with `{`",
                    ));
                }
                // Rows below the outer (deferred) dimension: `T xs[][M]`.
                let inner_dims = self.inner_dims_of(loc_idx);
                let inner_dim = inner_dims.iter().product::<i64>().max(1);
                let rows = self.struct_array_init_rows(ty, &inner_dims)?;
                // Reserve before consuming `{`: lexing the first element
                // token may append a string literal's bytes, whose
                // parser-added NUL must land right after them.
                let reserved = rows * inner_dim * elem_size as i64;
                let align = self.static_local_placement_align(loc_idx, ty, reserved);
                let off = self.reserve_data_bytes(DataStore::Static, align, reserved as usize);
                self.symbols[loc_idx].val = off;
                self.symbols[loc_idx].reserved_data_bytes = reserved;
                let mut dims = alloc::vec![rows];
                dims.extend_from_slice(&inner_dims);
                self.collect_struct_array_data(ty, off, &dims)?;
                self.set_deferred_static_local_count(loc_idx, rows * inner_dim);
                if let Some(first) = self.symbols[loc_idx].array_dims.first_mut()
                    && *first == 0
                {
                    *first = rows;
                }
                return Ok(());
            }
            let inner_dims = self.inner_dims_of(loc_idx);
            self.pending.init_inner_dims = inner_dims.clone();
            let mut elements = self.collect_array_initializer(ty, self.elem_fn_type(loc_idx))?;
            let final_size = Self::deferred_array_count(&mut elements, &inner_dims);
            let aligned = (self.size_of_type(ty) as i64) * final_size;
            let align = self.static_local_placement_align(loc_idx, ty, aligned);
            let off = self.reserve_data_bytes(DataStore::Static, align, aligned as usize);
            self.symbols[loc_idx].val = off;
            self.symbols[loc_idx].reserved_data_bytes = aligned;
            self.write_array_init_into_data(off, ty, &elements)?;
            self.set_deferred_static_local_count(loc_idx, final_size);
        } else if array_size > 0 && self.is_traversable_aggregate_ty(ty) {
            // Known-size static-local array of structs: the shared
            // struct-array walker fills the brace list (designators at
            // every level, positional resume at the designated rank,
            // C99 6.7.8p17); the generic array collector below would
            // treat the struct element as a scalar and write past the
            // pre-allocated region.
            let var_offset = self.symbols[loc_idx].val;
            let inner_dims = self.inner_dims_of(loc_idx);
            let inner_product: i64 = inner_dims.iter().product::<i64>().max(1);
            let group_count = array_size / inner_product;
            if self.lex.tk != '{' {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "array initializer must start with `{`",
                ));
            }
            self.next()?;
            let mut full_dims = alloc::vec::Vec::with_capacity(inner_dims.len() + 1);
            full_dims.push(group_count);
            full_dims.extend_from_slice(&inner_dims);
            self.collect_struct_array_entries(ty, var_offset, &full_dims)?;
        } else if array_size > 0 {
            self.pending.init_inner_dims = self.inner_dims_of(loc_idx);
            self.pending.init_target_array_size = array_size;
            let elements = self.collect_array_initializer(ty, self.elem_fn_type(loc_idx))?;
            // C99 6.7.8p2: the initializer may not provide a value for an
            // object outside the entity being initialized. The storage
            // reserved above holds `array_size` elements, so a longer list
            // would be written past it (the file-scope, automatic and
            // compound-literal paths reject it here too).
            if elements.len() as i64 > array_size {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    format!(
                        "too many initializers for array `{}` ({} > {})",
                        self.symbols[loc_idx].name,
                        elements.len(),
                        array_size
                    ),
                ));
            }
            let var_offset = self.symbols[loc_idx].val;
            self.write_array_init_into_data(var_offset, ty, &elements)?;
        } else if self.is_traversable_aggregate_ty(ty) {
            let sid = struct_id_of(ty);
            let var_offset = self.symbols[loc_idx].val;
            // C99 6.5.2.5: `static T s = (T){ ... };` names its own
            // type; drop the redundant cast so the brace list fills
            // the struct, matching the file-scope allocator.
            self.skip_opt_compound_literal_cast()?;
            let cl_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.collect_struct_initializer(sid, var_offset)?;
            for _ in 0..cl_parens {
                self.accept(')')?;
            }
        } else {
            let var_offset = self.symbols[loc_idx].val;
            let target_fn = self.object_fn_type(loc_idx);
            self.parse_global_initializer(ty, var_offset, false, &target_fn)?;
        }

        Ok(())
    }

    /// Feed the token about to be consumed to an [`OperandScan`], supplying
    /// the typedef-name fact the scan cannot get from the token alone.
    pub(super) fn operand_scan_advance(&self, scan: &mut OperandScan) {
        scan.advance(self.lex.tk, self.is_lex_typedef_name());
    }

    /// True if the brace-list array initializer at the current `{`
    /// contains a `&&label` element at the top level. Restores the
    /// lexer so the caller re-parses the list from the `{`.
    pub(in crate::c5::compiler) fn array_init_has_label_addr(&mut self) -> Result<bool, C5Error> {
        debug_assert!(self.lex.tk == '{');
        let snap = self.mark_parse();
        self.next()?; // consume `{`
        let mut depth: i64 = 1;
        let mut found = false;
        let mut scan = OperandScan::new();
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '{' {
                depth += 1;
            } else if self.lex.tk == '}' {
                depth -= 1;
            } else if self.lex.tk == Token::Lan && !scan.ends_operand() {
                found = true;
                break;
            }
            self.operand_scan_advance(&mut scan);
            self.next()?;
        }
        self.rewind_parse(snap.clone());
        Ok(found)
    }

    /// Fill a static-local array whose initializer mixes a `&&label`
    /// element with one only the running program can value, using
    /// runtime stores at the declaration point. The data image holds
    /// zeros and each element is parsed through the expression grammar,
    /// so `&&label` yields a block address. An initializer whose
    /// elements are all link-time constants takes the data image instead.
    ///
    /// C99 6.2.4p3 gives static storage duration one initialization per
    /// program run, so the stores sit behind a guard byte placed directly
    /// after the array's storage -- the same data object, so data DCE and
    /// the linker rebase move it with the array. The declaration lowers
    /// to one statement, `guard ? 0 : (e0, ..., en, guard = 1)`.
    pub(in crate::c5::compiler) fn emit_static_array_init_runtime(
        &mut self,
        loc_idx: usize,
        ty: i64,
        array_size: i64,
    ) -> Result<(), C5Error> {
        self.symbols[loc_idx].runtime_initialized = true;
        let elem_size = self.size_of_type(ty) as i64;
        let count = if array_size > 0 {
            array_size
        } else {
            // Deferred size: count the elements and reserve zeroed storage.
            let (c, _) = self.scan_array_init()?;
            let align = self.static_local_placement_align(loc_idx, ty, c * elem_size);
            let off = self.reserve_data_bytes(DataStore::Static, align, (c * elem_size) as usize);
            self.symbols[loc_idx].val = off;
            self.symbols[loc_idx].array_size = c;
            // The once-guard below sits past the object's extent.
            self.symbols[loc_idx].reserved_data_bytes = self.data.len() as i64 - off;
            c
        };
        // The guard is an 8-byte word on its own boundary.
        self.align_data_to(8);
        let guard_off = self.data.len() as i64 - self.symbols[loc_idx].val;
        for _ in 0..8 {
            self.data.push(0);
        }
        debug_assert!(self.lex.tk == '{');
        self.next()?; // consume `{`
        // The array Ident decays to its base address; the index is the
        // element's byte offset, matching the walker's pre-scaled
        // `Expr::Index` convention.
        let arr_ty = self.ptr_level(ty);
        let mut assigns: alloc::vec::Vec<crate::c5::ast::ExprId> = alloc::vec::Vec::new();
        let mut i: i64 = 0;
        while self.lex.tk != '}' {
            // Optional designator: `[N] = ...` (C99 6.7.8p6) or the GNU C
            // range form `[a ... b] = ...`. Sets the write cursor; a
            // range fills every slot in `[a, b]` with the same value.
            let mut range_end = i;
            if self.lex.tk == Token::Brak {
                let sub = self.take_designator_subscript(DesignatorRule::Ordered)?;
                self.check_designator_extent(sub.lo, sub.hi, count)?;
                self.expect_designator_close()?;
                self.expect_designator_assign()?;
                i = sub.lo;
                range_end = sub.hi;
            }
            if range_end >= count {
                self.drop_excess_initializers("array")?;
                break;
            }
            if self.lex.tk == '{' {
                // TODO: descend into a brace-enclosed element and store it
                // field by field. Only a non-constant element reaches here,
                // so the list is one whose elements need runtime stores.
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    format!(
                        "brace-enclosed element in the runtime-initialized static \
                     array `{}` is not yet supported",
                        self.symbols[loc_idx].name
                    ),
                ));
            }
            let at = self.site();
            self.expr(Token::Assign as i64)?;
            self.check_initializer_expr(ty, 0, at)?;
            if let Some(rhs) = self.ast_acc.take() {
                // Fill `[i, range_end]`. A range reuses the value node;
                // the walker re-walks it per store, which is safe for the
                // side-effect-free constant / label-address values a
                // static initializer holds.
                for slot in i..=range_end {
                    let array_id = self.ast_emit_ident(loc_idx as u32, arr_ty);
                    let idx_id = self.ast_emit_int_lit(slot * elem_size, Ty::Int as i64);
                    let pos = self.ast_src_pos();
                    let index_id = self.ast.push_expr(
                        crate::c5::ast::Expr::Index {
                            array: array_id,
                            idx: idx_id,
                            ty,
                        },
                        pos,
                    );
                    let assign_id = self.ast.push_expr(
                        crate::c5::ast::Expr::Assign {
                            lhs: index_id,
                            rhs,
                            ty,
                        },
                        pos,
                    );
                    assigns.push(assign_id);
                }
            }
            i = range_end + 1;
            self.list_separator('}', "initializer")?;
        }
        self.next()?; // consume `}`
        if let Some(&first) = assigns.first() {
            use crate::c5::ast::Expr;
            let g_ty = Ty::Char as i64;
            let guard_at = |c: &mut Self| {
                let base = c.ast_emit_ident(loc_idx as u32, arr_ty);
                let idx = c.ast_emit_int_lit(guard_off, Ty::Int as i64);
                let pos = c.ast_src_pos();
                c.ast.push_expr(
                    Expr::Index {
                        array: base,
                        idx,
                        ty: g_ty,
                    },
                    pos,
                )
            };
            let guard_read = guard_at(self);
            let guard_lhs = guard_at(self);
            let one = self.ast_emit_int_lit(1, Ty::Int as i64);
            let pos = self.ast_src_pos();
            let guard_set = self.ast.push_expr(
                Expr::Assign {
                    lhs: guard_lhs,
                    rhs: one,
                    ty: g_ty,
                },
                pos,
            );
            let mut chain = first;
            for &e in assigns.iter().skip(1).chain(core::iter::once(&guard_set)) {
                chain = self.ast.push_expr(
                    Expr::Comma {
                        lhs: chain,
                        rhs: e,
                        ty: g_ty,
                    },
                    pos,
                );
            }
            let zero = self.ast_emit_int_lit(0, Ty::Int as i64);
            let guarded = self.ast.push_expr(
                Expr::Ternary {
                    cond: guard_read,
                    then_e: zero,
                    else_e: chain,
                    ty: Ty::Int as i64,
                    elvis: false,
                },
                pos,
            );
            self.ast.push_stmt(crate::c5::ast::Stmt::Expr(guarded), pos);
        }
        self.ast_acc = None;
        Ok(())
    }
}
