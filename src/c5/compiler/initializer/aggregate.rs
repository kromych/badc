//! Structure and union initialization, nested designators, and flexible array members.

use alloc::format;
use alloc::vec::Vec;

use super::{
    AnonMember, C5Error, Code, Compiler, DesignatedSubobject, DesignatorRule, DesignatorStep,
    DesignatorSubscript, InitElemReloc, InitLeaf, InitTarget, Token, Ty, is_bool_ty, is_pointer_ty,
    is_struct_ty, is_struct_value_ty, is_unsigned_ty, is_vector_ty, struct_id_of, struct_ptr_depth,
    struct_ty_for,
};

impl Compiler {
    fn member_excess_err(
        &self,
        struct_id: usize,
        field: &crate::badc_codegen::types::StructField,
    ) -> C5Error {
        let s = &self.structs[struct_id].name;
        let text = format!("too many initializers for `{s}.{}`", field.name);
        self.compile_err(Code::INVALID_INITIALIZER, text)
    }

    /// C99 6.7.8p17: after a designated initializer, initialization goes
    /// on in order from the subobject after the designated one, through
    /// each object the designator list descended into, innermost first
    /// and with its braces elided (p20).
    fn resume_after_designation(
        &mut self,
        struct_id: usize,
        steps: &[DesignatorStep],
        target: InitTarget,
    ) -> Result<(), C5Error> {
        for step in steps.iter().rev() {
            match step {
                &DesignatorStep::Member { sid, idx, base } => {
                    let start = self.positional_next(sid, idx);
                    if start < self.structs[sid].fields.len() && self.take_positional_entry()? {
                        self.fill_struct_fields_from(sid, target.rebased(base), false, start)?;
                    }
                }
                DesignatorStep::Element { array, index, base } => {
                    let (elem, count, step_bytes) = self.array_member_element(array);
                    for j in index + 1..count {
                        if !self.take_positional_entry()? {
                            break;
                        }
                        let at = (base + j * step_bytes) as usize;
                        self.fill_member_value_t(struct_id, &elem, target, at, false)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Walk a C99 6.7.8p7 designator-chain tail (the part after the
    /// first `.field` has already been consumed) and resolve it down
    /// to the final member: its absolute byte offset and its
    /// `StructField` record (so the caller sees array / bitfield
    /// shape, not just the element type). Accepts `.member` steps and
    /// `[index]` sub-array designators, one rank per index, in any
    /// mix (`.a[i][j]`, `.a[i].b`). The current type must be a
    /// value-typed struct or union for any `.` step.
    pub(in crate::c5::compiler) fn resolve_nested_designator_chain(
        &mut self,
        mut cur_offset: i64,
        mut cur_ty: i64,
        entry_field: Option<crate::badc_codegen::types::StructField>,
    ) -> Result<DesignatedSubobject, C5Error> {
        // `entry_field` seeds the current object so a leading `[N]` step can
        // index an array member the caller already consumed (`.member[i]`,
        // where `.member` was read before this call). A `.member` step
        // overwrites it.
        let mut last: Option<crate::badc_codegen::types::StructField> = entry_field;
        let mut steps: Vec<DesignatorStep> = Vec::new();
        let mut range_step = usize::MAX;
        let mut extra: i64 = 0;
        let mut stride: i64 = 0;
        while self.lex.tk == Token::Dot || self.lex.tk == Token::Brak {
            if self.lex.tk == Token::Dot {
                if !is_struct_ty(cur_ty) || struct_ptr_depth(cur_ty) != 0 {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "`.` designator on a non-struct / non-union field",
                    ));
                }
                let sid = struct_id_of(cur_ty);
                self.next()?;
                if self.lex.tk != Token::Id {
                    return Err(self.compile_err(Code::SYNTAX, "field name expected after `.`"));
                }
                let sub_name = self.symbols[self.lex.curr_id_idx].name.clone();
                self.next()?;
                let sub_idx = self.structs[sid]
                    .fields
                    .iter()
                    .position(|f| f.name == sub_name)
                    .ok_or_else(|| {
                        self.compile_err(
                            Code::UNDECLARED_IDENTIFIER,
                            format!(
                                "struct {} has no field {}",
                                self.structs[sid].name, sub_name
                            ),
                        )
                    })?;
                let sub = self.structs[sid].fields[sub_idx].clone();
                steps.push(DesignatorStep::Member {
                    sid,
                    idx: sub_idx,
                    base: cur_offset,
                });
                cur_offset += sub.offset as i64;
                cur_ty = sub.ty;
                last = Some(sub);
            } else {
                // C99 6.7.8p7 `.member[i]`: index the current array member,
                // one rank per designator. The element type is `cur_ty`; the
                // field record carries the dimensions (`array_size` is the
                // total element count, `array_dims` the per-rank list for a
                // multi-dimensional member), so each step scales by the
                // product of the remaining inner dimensions.
                let arr = match &last {
                    Some(f) if f.array_size > 0 => f.clone(),
                    _ => {
                        return Err(self.compile_err(
                            Code::INVALID_INITIALIZER,
                            "`[N]` designator on a non-array field",
                        ));
                    }
                };
                // Drop the indexed rank: the remaining dims describe the
                // selected row, and a scalar leaf clears the array shape so
                // the value fill writes a single element.
                let (elem, count, step) = self.array_member_element(&arr);
                // A GNU range designator `[lo ... hi]` has one entry value
                // fill every index in the range. A later step adds a
                // constant offset to each, so the run is carried as
                // (count, stride) and applied by the caller's re-parse loop.
                let DesignatorSubscript { lo: m, hi, ranged } =
                    self.take_designator_subscript(DesignatorRule::Deferred)?;
                if ranged && extra != 0 {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        "two `[lo ... hi]` designators in one designator list",
                    ));
                }
                self.check_designator_extent(m, hi, count)?;
                if self.lex.tk != ']' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`]` expected after sub-designator index")
                    );
                }
                self.next()?;
                if hi > m {
                    extra = hi - m;
                    stride = step;
                    range_step = steps.len();
                }
                steps.push(DesignatorStep::Element {
                    array: alloc::boxed::Box::new(arr),
                    index: m,
                    base: cur_offset,
                });
                cur_offset += m * step;
                last = Some(elem);
            }
        }
        if steps.is_empty() {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "empty designator chain after `.field`",
            ));
        }
        let field = last.ok_or_else(|| {
            self.compile_err(
                Code::INVALID_INITIALIZER,
                "empty designator chain after `.field`",
            )
        })?;
        Ok(DesignatedSubobject {
            offset: cur_offset,
            field,
            extra,
            stride,
            steps,
            range_step,
        })
    }

    /// Continue a designator chain (`[i]`, `.inner`) from an already-selected
    /// member `entry` based at `entry_base`, consume the trailing `=`, and
    /// write the value through the shared member dispatch. The cursor is on
    /// the first `[`/`.` of the continuation. Shared by the top-level struct
    /// path and the flattened anonymous struct/union brace handlers so
    /// `.member[i]` / `.member.inner` designators (C99 6.7.8p7) resolve the
    /// same way in every initializer context.
    fn fill_member_designator_chain_t(
        &mut self,
        struct_id: usize,
        entry: &crate::badc_codegen::types::StructField,
        entry_base: usize,
        target: InitTarget,
    ) -> Result<(), C5Error> {
        let d =
            self.resolve_nested_designator_chain(entry_base as i64, entry.ty, Some(entry.clone()))?;
        self.zig_union_steps(&d, target);
        if self.lex.tk != Token::Assign {
            return Err(
                self.compile_err(Code::SYNTAX, "`=` expected after nested-designator chain")
            );
        }
        self.next()?;
        let value = self.lex.snapshot();
        for k in 0..=d.extra {
            if k > 0 {
                self.restore_lex(value.clone());
            }
            // A pointer final member stores the address of a compound literal,
            // so keep the cast for the scalar leaf; a value member drops it.
            if is_pointer_ty(d.field.ty) || struct_ptr_depth(d.field.ty) > 0 {
                self.pending.compound_lit_close_parens = 0;
            } else {
                self.skip_opt_compound_literal_cast()?;
            }
            let chain_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.fill_member_value_t(
                struct_id,
                &d.field,
                target,
                (d.offset + k * d.stride) as usize,
                false,
            )?;
            for _ in 0..chain_parens {
                self.accept(')')?;
            }
        }
        self.resume_after_designation(struct_id, &d.last_steps(), target)
    }

    /// A compound array-element designator `[N].field... = v` in a struct
    /// array, entered with the cursor just past `[N]` on the leading
    /// `.`/`[`. Resolves the field chain from the element's base and writes
    /// one value there, overriding only that field -- the shape that fills
    /// every element with `[lo ... hi] = { ... }`, then overrides one field
    /// per element (`[k].field = ...`).
    pub(in crate::c5::compiler) fn fill_element_field_designator(
        &mut self,
        struct_id: usize,
        elem_ty: i64,
        elem_base: i64,
        resume: bool,
    ) -> Result<(), C5Error> {
        self.fill_element_field_designator_t(
            struct_id,
            elem_ty,
            elem_base,
            InitTarget::Data {
                base: elem_base as usize,
            },
            resume,
        )
    }

    /// [`Self::fill_element_field_designator`] against either target: an
    /// array whose element values are not all constant stages nothing, so
    /// the chain writes through the runtime store path instead. `resume`
    /// goes on past the designated member (C99 6.7.8p17); a range resumes
    /// after its last element only.
    pub(in crate::c5::compiler) fn fill_element_field_designator_t(
        &mut self,
        struct_id: usize,
        elem_ty: i64,
        elem_base: i64,
        target: InitTarget,
        resume: bool,
    ) -> Result<(), C5Error> {
        let d = self.resolve_nested_designator_chain(elem_base, elem_ty, None)?;
        self.zig_union_steps(&d, target);
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after `[N].field` designator"));
        }
        self.next()?;
        let elem = self.size_of_type(d.field.ty);
        let span = if d.field.array_size > 0 {
            d.field.array_size as usize * elem
        } else {
            elem
        };
        let value = self.lex.snapshot();
        for k in 0..=d.extra {
            if k > 0 {
                self.restore_lex(value.clone());
            }
            let off = (d.offset + k * d.stride) as usize;
            // A pointer final member stores the address of a compound literal,
            // so keep the cast for the scalar leaf; a value member drops it.
            if is_pointer_ty(d.field.ty) || struct_ptr_depth(d.field.ty) > 0 {
                self.pending.compound_lit_close_parens = 0;
            } else {
                self.skip_opt_compound_literal_cast()?;
            }
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            if !target.is_runtime() {
                self.clear_init_relocs_in(off, off + span);
            }
            self.fill_member_value_t(struct_id, &d.field, target, off, false)?;
            for _ in 0..close_parens {
                self.accept(')')?;
            }
        }
        if !resume {
            return Ok(());
        }
        self.resume_after_designation(struct_id, &d.last_steps(), target)
    }

    /// The aggregate's flexible array member: a trailing `T v[]`
    /// (C99 6.7.2.1p16) or its GNU `T v[0]` spelling, both carried as
    /// `array_size < 0`. Only a trailing member is one. The same
    /// spelling earlier in the aggregate is a zero-storage position
    /// marker whose offset is not the fixed part's size, and the
    /// members after it hold the object's bytes.
    pub(in crate::c5::compiler) fn flexible_array_member(
        &self,
        struct_id: usize,
    ) -> Option<&crate::badc_codegen::types::StructField> {
        self.structs[struct_id]
            .fields
            .last()
            .filter(|f| f.array_size < 0)
    }

    /// Whether member `idx` of `struct_id` is its flexible array member.
    pub(in crate::c5::compiler) fn is_flexible_array_member(
        &self,
        struct_id: usize,
        idx: usize,
    ) -> bool {
        let fields = &self.structs[struct_id].fields;
        idx + 1 == fields.len() && fields[idx].array_size < 0
    }

    /// Bytes a definition of type `ty` adds past `sizeof` for its
    /// flexible array member's initializer. The lexer must be at the
    /// `=` of the definition and is left there. 0 when `ty` is not a
    /// FAM-bearing struct, the declaration has no initializer, or the
    /// initializer does not reach the member. The object's storage
    /// reservation and its recorded byte size both take this term:
    /// C99 6.7.2.1p16 keeps the member out of `sizeof`, but the object
    /// still occupies the initialized elements, and the following
    /// object starts past them.
    pub(in crate::c5::compiler) fn flexible_array_init_tail_bytes(
        &mut self,
        ty: i64,
    ) -> Result<i64, C5Error> {
        if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 || self.lex.tk != Token::Assign {
            return Ok(0);
        }
        let sid = struct_id_of(ty);
        let Some(elem_ty) = self.flexible_array_member(sid).map(|f| f.ty) else {
            return Ok(0);
        };
        let elem = self.size_of_type(elem_ty) as i64;
        let snap = self.lex.snapshot();
        self.next()?; // `=`
        let count = self.flexible_array_init_count(sid)? as i64;
        self.restore_lex(snap);
        Ok(count * elem)
    }

    /// Count the elements a struct's flexible array member (`T v[]`,
    /// C99 6.7.2.1) is initialized with. An object of a FAM-bearing
    /// struct is laid out as if the member were a fixed
    /// array sized to its initializer; the storage reservation must
    /// include those element bytes *before* the field fill runs, or an
    /// earlier field's string literal is appended into that trailing
    /// region and then overwritten by the member's data.
    ///
    /// The count is obtained by running the ordinary struct-initializer
    /// descent speculatively against a scratch tail of the data segment,
    /// so a positional member, a `.<fam> =` designator, brace elision,
    /// and string / struct element forms are all counted exactly as the
    /// real fill lays them out. Every speculative write is rolled back
    /// through [`ParseMark`](super::ParseMark). The lexer must be at the struct
    /// initializer's opening `{`; it is restored before returning.
    /// Returns 0 when the struct has no FAM or the initializer does not
    /// reach it.
    pub(in crate::c5::compiler) fn flexible_array_init_count(
        &mut self,
        sid: usize,
    ) -> Result<usize, C5Error> {
        let Some(fam_offset) = self.flexible_array_member(sid).map(|f| f.offset) else {
            return Ok(0);
        };
        if self.lex.tk != '{' {
            return Ok(0);
        }
        let cp = self.mark_parse();
        // Reserve the fixed part so the non-FAM members' writes land in
        // bounds, then let the FAM fill grow the tail. The FAM's offset
        // is not that size on its own: sharing a union with a wider arm
        // puts members past it, so take the aggregate's size too.
        let scratch = self.data.len();
        let fixed = fam_offset.max(self.structs[sid].size);
        self.data.resize(scratch + fixed, 0);
        self.flex_array_measured_count = None;
        let filled = self.collect_struct_initializer(sid, scratch as i64);
        // A genuine initializer error is left for the real fill to report
        // with an accurate source position; the under-count it yields is
        // moot because that fill then aborts the compile.
        let count = if filled.is_ok() {
            self.flex_array_measured_count
        } else {
            None
        };
        self.rewind_parse(cp);
        Ok(count.unwrap_or(0))
    }

    /// Fill a `{ ... }` struct or union initializer at `base`. An entry
    /// is designated (`.field = value`, C99 6.7.8p7) or positional, and a
    /// designator moves the running position to the field after the one
    /// it named (6.7.8p17).
    pub(in crate::c5::compiler) fn collect_struct_initializer(
        &mut self,
        struct_id: usize,
        var_offset: i64,
    ) -> Result<(), C5Error> {
        self.collect_struct_initializer_t(
            struct_id,
            InitTarget::Data {
                base: var_offset as usize,
            },
        )
    }

    pub(in crate::c5::compiler) fn collect_struct_initializer_t(
        &mut self,
        struct_id: usize,
        target: InitTarget,
    ) -> Result<(), C5Error> {
        self.with_nesting("initializer", |c| {
            c.collect_struct_initializer_inner_t(struct_id, target)
        })
    }

    /// Runtime struct initialization at `local_val + base`. With
    /// `braced` true an explicit `{ ... }` is consumed; with `braced`
    /// false the struct's fields are filled from a brace-elided flat
    /// list (C99 6.7.8p20). The single entry point for a local struct
    /// / struct-array element whose initializer isn't all constant.
    pub(in crate::c5::compiler) fn emit_struct_runtime_at(
        &mut self,
        local_val: i64,
        base: i64,
        sid: usize,
        braced: bool,
    ) -> Result<(), C5Error> {
        let target = InitTarget::Runtime { local_val, base };
        if braced {
            self.collect_struct_initializer_t(sid, target)
        } else {
            self.fill_struct_fields_t(sid, target, false)
        }
    }

    fn collect_struct_initializer_inner_t(
        &mut self,
        struct_id: usize,
        target: InitTarget,
    ) -> Result<(), C5Error> {
        if let InitTarget::Data { base } = target
            && self.take_union_cast_init(struct_id, base)?
        {
            return Ok(());
        }
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "struct initializer must start with `{`",
            ));
        }
        self.next()?;
        self.restart_subobject(target, self.structs[struct_id].size);
        self.fill_struct_fields_t(struct_id, target, true)?;
        self.next()?; // consume `}`
        Ok(())
    }

    /// A brace-enclosed initializer initializes all of its subobject, the
    /// members it leaves out to zero (C17 6.7.9p21), and overrides what an
    /// earlier initializer gave a part of it (p19): the `bytes` bytes at
    /// `target` start over as zero ahead of the list.
    fn restart_subobject(&mut self, target: InitTarget, bytes: usize) {
        match target {
            InitTarget::Data { base } => {
                let end = (base + bytes).min(self.data.len());
                if base < end {
                    if self.init_reloc_in(base, end) {
                        self.clear_init_relocs_in(base, end);
                    }
                    self.data[base..end].fill(0);
                }
            }
            InitTarget::Runtime { base, .. } => self.restart_runtime_subobject(base, bytes as i64),
        }
    }

    /// [`Self::restart_subobject`] for a local: a zero fill where a staged
    /// store wrote into the subobject, which the object's own zero fill
    /// came before.
    pub(in crate::c5::compiler) fn restart_runtime_subobject(&mut self, base: i64, bytes: i64) {
        use crate::c5::ast::{RuntimeInitElement, RuntimeInitValue};
        if bytes > 0
            && self
                .pending_local_runtime_elements
                .writes_into(base, base + bytes)
        {
            self.stage_runtime_store(RuntimeInitElement {
                offset: base,
                value: RuntimeInitValue::Zero { bytes },
                ty: Ty::Char as i64,
                bitfield: None,
            });
        }
    }

    /// Stage a store of the local being initialized.
    /// Member `idx` of `struct_id` at `target` is the one its initializer
    /// initializes, which a translation spells where `struct_id` is a union.
    fn zig_union_member(&mut self, target: InitTarget, struct_id: usize, idx: usize) {
        if let InitTarget::Runtime { base, .. } = target
            && self.zig.is_some()
            && self.structs[struct_id].is_union
        {
            let key = (base, struct_id as u32);
            self.pending_local_runtime_elements
                .unions
                .insert(key, idx as u32);
        }
    }

    /// [`Self::zig_union_member`] for each member step of designator list
    /// `d`, which names a member of the object at `target`.
    fn zig_union_steps(&mut self, d: &DesignatedSubobject, target: InitTarget) {
        for step in &d.steps {
            if let &DesignatorStep::Member { sid, idx, base } = step {
                self.zig_union_member(target.rebased(base), sid, idx);
            }
        }
    }

    pub(in crate::c5::compiler) fn stage_runtime_store(
        &mut self,
        e: crate::c5::ast::RuntimeInitElement,
    ) {
        use crate::c5::ast::RuntimeInitValue;
        let bytes = match e.value {
            RuntimeInitValue::Copy { bytes, .. } | RuntimeInitValue::Zero { bytes } => bytes,
            RuntimeInitValue::Expr(_) => self.size_of_type(e.ty) as i64,
        };
        self.pending_local_runtime_elements.push(e, bytes);
    }

    /// A GNU cast to union `struct_id` as a constant initializer at `base`,
    /// `(union U)v`: the member of `v`'s type takes `v`, the rest stays
    /// zero. `false`, the cursor in place, for any other initializer.
    fn take_union_cast_init(&mut self, struct_id: usize, base: usize) -> Result<bool, C5Error> {
        if self.lex.tk != '(' || !self.structs[struct_id].is_union {
            return Ok(false);
        }
        let snap = self.mark_parse();
        let union_ty = struct_ty_for(struct_id);
        self.next()?;
        let cast = self.lex_is_type_start() && {
            let name = self.parse_const_type_name()?;
            let to = crate::badc_codegen::types::unqualified_object_ty(name.ty);
            self.accept(')')? && self.lex.tk != '{' && to == union_ty
        };
        if !cast {
            self.rewind_parse(snap.clone());
            return Ok(false);
        }
        let v = self.parse_const_expr_unary_val()?;
        let leaf = self.init_scalar_of(v)?;
        self.check_cast(union_ty, leaf.ty)?;
        let Some(m) = self.union_cast_member(union_ty, leaf.ty) else {
            return Err(self.compile_err(Code::INVALID_OPERANDS, "cast to a union of its own type"));
        };
        let size = self.size_of_type(m.ty);
        self.write_init_value(base + m.offset, size, leaf.value, leaf.reloc, m.ty)?;
        Ok(true)
    }

    /// Fill a (possibly multi-dimensional) array of structs from a brace
    /// list. `elem_ty` is the element struct type; `dims` lists the
    /// remaining dimensions, outermost first; `base` is the sub-array's
    /// data offset. Consumes the opening `{` through the matching `}`.
    /// Each entry may be positional, `[N] =`, `[lo ... hi] =` (the value
    /// re-parsed per index), a chained `[i][j]... =` naming a deeper
    /// sub-object, or a subscript run ending in a `.field` chain
    /// (C99 6.7.8p6/p7/p17-p21 with the GNU C range extension).
    pub(in crate::c5::compiler) fn collect_struct_array_data(
        &mut self,
        elem_ty: i64,
        base: i64,
        dims: &[i64],
    ) -> Result<(), C5Error> {
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "array initializer must start with `{`",
            ));
        }
        self.next()?;
        self.with_nesting("initializer", |c| {
            c.collect_struct_array_entries(elem_ty, base, dims)
        })?;
        Ok(())
    }

    /// The entry loop of [`Self::collect_struct_array_data`], entered past
    /// the opening `{`; consumes through the matching `}`. Returns the
    /// one-past-the-highest flat element index the list initialized, for
    /// the deferred-size outer dimension (C99 6.7.8p22).
    pub(in crate::c5::compiler) fn collect_struct_array_entries(
        &mut self,
        elem_ty: i64,
        base: i64,
        dims: &[i64],
    ) -> Result<i64, C5Error> {
        self.collect_struct_array_entries_braced(elem_ty, base, dims, true)
    }

    /// [`Self::collect_struct_array_entries`], plus the C99 6.7.9p20
    /// brace-elided form: a sub-array with no braces of its own takes as
    /// many entries as it holds from the enclosing list and leaves the
    /// rest, so the loop ends at its element count rather than at a `}`
    /// and consumes no closing brace.
    pub(in crate::c5::compiler) fn collect_struct_array_entries_braced(
        &mut self,
        elem_ty: i64,
        base: i64,
        dims: &[i64],
        braced: bool,
    ) -> Result<i64, C5Error> {
        let sid = struct_id_of(elem_ty);
        let elem_size = self.size_of_type(elem_ty) as i64;
        let child = &dims[1..];
        let child_span: i64 = child.iter().product::<i64>().max(1);
        let stride = elem_size * child_span;
        let total = dims[0] * child_span;
        // Flat element cursor: a chained designator leaves it just past
        // the designated subobject, so a positional entry resumes there
        // (C99 6.7.8p17), at the outermost level whose row boundary the
        // cursor sits on. `high` tracks the extent for a deferred outer
        // dimension.
        let mut cursor: i64 = 0;
        let mut high: i64 = 0;
        while self.lex.tk != '}' && (braced || cursor < total) {
            if let Some((lo, hi, chain)) = self.take_struct_array_designator(dims[0])? {
                if chain && hi > lo {
                    // `[lo ... hi].field = v` replicates the member fill
                    // across the range, re-parsing the value per index.
                    if dims.len() != 1 {
                        return Err(self.compile_err(
                            Code::INVALID_INITIALIZER,
                            "`[lo ... hi].field` requires a single-dimension level",
                        ));
                    }
                    for e in lo..=hi {
                        let snap = self.lex.snapshot();
                        self.fill_element_field_designator(
                            sid,
                            elem_ty,
                            base + e * stride,
                            e == hi,
                        )?;
                        if e < hi {
                            self.restore_lex(snap);
                        }
                    }
                    cursor = (hi + 1) * child_span;
                } else if chain {
                    let end =
                        self.fill_struct_array_designated(elem_ty, base + lo * stride, child)?;
                    cursor = (end - base) / elem_size;
                } else if hi > lo {
                    for e in lo..=hi {
                        let snap = self.lex.snapshot();
                        let here = base + e * stride;
                        if child.is_empty() {
                            self.init_struct_array_element(sid, here)?;
                        } else {
                            self.collect_struct_array_data(elem_ty, here, child)?;
                        }
                        if e < hi {
                            self.restore_lex(snap);
                        }
                    }
                    cursor = (hi + 1) * child_span;
                } else {
                    let here = base + lo * stride;
                    if child.is_empty() {
                        self.init_struct_array_element(sid, here)?;
                    } else {
                        self.collect_struct_array_data(elem_ty, here, child)?;
                    }
                    cursor = (lo + 1) * child_span;
                }
                high = high.max(cursor);
                if !self.initializer_separator(!braced, cursor >= total)? {
                    break;
                }
                continue;
            }
            if cursor >= total {
                if braced {
                    self.drop_excess_initializers("array")?;
                }
                break;
            }
            // The rank a positional entry fills: the outermost level whose
            // row boundary the cursor sits on; mid-row it names a deeper
            // subobject, down to a single element.
            let level = (0..=child.len())
                .find(|&k| {
                    let s: i64 = child[k..].iter().product();
                    s > 0 && cursor % s == 0
                })
                .unwrap_or(child.len());
            let sub = &child[level..];
            let here = base + cursor * elem_size;
            if sub.is_empty() {
                self.init_struct_array_element(sid, here)?;
            } else if self.lex.tk == '{' {
                self.collect_struct_array_data(elem_ty, here, sub)?;
            } else {
                self.collect_struct_array_entries_braced(elem_ty, here, sub, false)?;
            }
            cursor += sub.iter().product::<i64>().max(1);
            high = high.max(cursor);
            if !self.initializer_separator(!braced, cursor >= total)? {
                break;
            }
        }
        if braced {
            self.next()?; // consume `}`
        }
        Ok(high)
    }

    /// Take an `[N]` / `[lo ... hi]` designator at the current level, the
    /// cursor left after the `]`. Returns `(lo, hi, chain)`: `chain` is true
    /// when the designator continues (`[..][..]` / `[..].field`) and the
    /// continuation plus its `=` and value are left for
    /// [`Self::fill_struct_array_designated`]; otherwise the `=` is consumed.
    fn take_struct_array_designator(
        &mut self,
        count: i64,
    ) -> Result<Option<(i64, i64, bool)>, C5Error> {
        if self.lex.tk != Token::Brak {
            return Ok(None);
        }
        let DesignatorSubscript { lo, hi, .. } =
            self.take_designator_subscript(DesignatorRule::Extent(count))?;
        self.expect_designator_close()?;
        if self.lex.tk == Token::Brak || self.lex.tk == Token::Dot {
            if hi > lo && self.lex.tk == Token::Brak {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "`[lo ... hi]` range cannot combine with a further subscript",
                ));
            }
            return Ok(Some((lo, hi, true)));
        }
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after `[N]` designator"));
        }
        self.next()?; // `=`
        Ok(Some((lo, hi, false)))
    }

    /// Continue a designator chain below a consumed subscript: the
    /// sub-object at `at` has dimensions `dims_below` (empty for a single
    /// element). Further `[k]` steps descend; a `.field` chain resolves a
    /// member; the terminating `=` takes a value for the designated
    /// sub-object (C99 6.7.8p7). Returns the byte offset one past the
    /// designated sub-object, where a positional entry resumes (p17).
    fn fill_struct_array_designated(
        &mut self,
        elem_ty: i64,
        at: i64,
        dims_below: &[i64],
    ) -> Result<i64, C5Error> {
        let sid = struct_id_of(elem_ty);
        let elem_size = self.size_of_type(elem_ty) as i64;
        if self.lex.tk == Token::Brak {
            if dims_below.is_empty() {
                // Element-level `[k]` continues into an array member
                // (`[i][j].arr[k] = v` has a leading `.`; a direct `[k]`
                // on a struct element is invalid).
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "`[` designator on a non-array element",
                ));
            }
            let n = self
                .take_designator_subscript(DesignatorRule::SingleIndex)?
                .lo;
            self.check_designator_extent(n, n, dims_below[0])?;
            self.expect_designator_close()?;
            let stride = elem_size * dims_below[1..].iter().product::<i64>().max(1);
            return self.fill_struct_array_designated(elem_ty, at + n * stride, &dims_below[1..]);
        }
        if self.lex.tk == Token::Dot {
            if !dims_below.is_empty() {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    "`.field` designator requires indexing down to one element",
                ));
            }
            self.fill_element_field_designator(sid, elem_ty, at, true)?;
            return Ok(at + elem_size);
        }
        if self.lex.tk != Token::Assign {
            return Err(self.compile_err(Code::SYNTAX, "`=` expected after designator chain"));
        }
        self.next()?; // `=`
        if dims_below.is_empty() {
            self.init_struct_array_element(sid, at)?;
            Ok(at + elem_size)
        } else {
            self.collect_struct_array_data(elem_ty, at, dims_below)?;
            Ok(at + elem_size * dims_below.iter().product::<i64>().max(1))
        }
    }

    /// Non-destructive: the struct id named by a compound-literal cast
    /// `(T){ ... }` at the current position (possibly behind grouping
    /// parens), when `T` is a struct/union value type. `None` otherwise.
    /// The lexer is restored before returning.
    pub(in crate::c5::compiler) fn peek_element_compound_literal_sid(
        &mut self,
    ) -> Result<Option<usize>, C5Error> {
        if self.lex.tk != '(' {
            return Ok(None);
        }
        let snap = self.lex.snapshot();
        loop {
            self.next()?; // consume `(`
            if self.lex.tk != '(' {
                break;
            }
        }
        // C99 6.7.7p1: a type-name is a specifier-qualifier-list, so
        // qualifiers may lead it without changing the type it names.
        while self.lex.tk == Token::TypeQual {
            self.next()?;
        }
        let sid = if self.lex.tk == Token::Struct as i64 || self.lex.tk == Token::Union as i64 {
            self.next()?;
            if self.lex.tk == Token::Id {
                let name = self.symbols[self.lex.curr_id_idx].name.clone();
                self.find_struct_id(&name)
            } else {
                None
            }
        } else if self.is_lex_typedef_name() {
            let ty = self.symbols[self.lex.curr_id_idx].type_;
            if is_struct_value_ty(ty) {
                Some(struct_id_of(ty))
            } else {
                None
            }
        } else {
            None
        };
        // A parenthesized type name opens a compound literal only when `{`
        // follows its `)`; before anything else it is a cast (C99 6.5.4),
        // which a vector type admits.
        let mut depth = 1u32;
        while sid.is_some() && depth > 0 && self.lex.tk != 0 {
            self.next()?;
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
            }
        }
        if sid.is_some() {
            self.next()?;
        }
        let sid = sid.filter(|_| self.lex.tk == '{');
        self.restore_lex(snap);
        Ok(sid)
    }

    /// Initialize one struct array element at `here` from the current
    /// brace-list position. The element may be a braced initializer
    /// (`{ ... }`), a brace-elided flat run of field values (C99
    /// 6.7.8p20), or a whole-element compound literal `(T){ ... }` (C99
    /// 6.5.2.5) whose type names the element's own struct. A `(U){ ... }`
    /// naming a different type is the initializer of the element's first
    /// field under brace elision, so it is left for `fill_struct_fields`.
    /// (A by-value field cannot have the element's own struct type, so
    /// the type match is unambiguous.)
    pub(in crate::c5::compiler) fn init_struct_array_element(
        &mut self,
        struct_id: usize,
        here: i64,
    ) -> Result<(), C5Error> {
        if self.measured_struct_value(struct_id)? {
            return Ok(());
        }
        if self.peek_element_compound_literal_sid()? == Some(struct_id) {
            self.skip_opt_compound_literal_cast()?;
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.collect_struct_initializer(struct_id, here)?;
            for _ in 0..close_parens {
                self.accept(')')?;
            }
            return Ok(());
        }
        if self.lex.tk == '{' {
            self.collect_struct_initializer(struct_id, here)?;
        } else {
            self.fill_struct_fields(struct_id, here, false)?;
        }
        Ok(())
    }

    /// Whether a measuring fill took the next value whole as an expression
    /// of structure `sid`, which the fill parses itself.
    fn measured_struct_value(&mut self, sid: usize) -> Result<bool, C5Error> {
        if !self.measuring_init || !self.next_is_struct_value(sid)? {
            return Ok(false);
        }
        self.skip_init_element_value()?;
        Ok(true)
    }

    /// Whether the next initializer is an expression of structure `sid`
    /// (C99 6.7.8p13): one begun by a name, `*` or a `(` that does not
    /// open a compound literal.
    fn next_is_struct_value(&mut self, sid: usize) -> Result<bool, C5Error> {
        let starts = self.lex.tk == Token::Id || self.lex.tk == '(' || self.lex.tk == Token::MulOp;
        if !starts {
            return Ok(false);
        }
        if self.lex.tk == '(' && self.peek_element_compound_literal_sid()?.is_some() {
            return Ok(false);
        }
        let ty = self.peek_expr_type().unwrap_or(0);
        Ok(is_struct_value_ty(ty) && struct_id_of(ty) == sid)
    }

    /// The runtime twin of `init_struct_array_element`: fill one struct array
    /// element with non-constant values at `off` from the current brace-list
    /// position. Accepts a whole-element compound literal `(T){ ... }` (C99
    /// 6.5.2.5) naming the element's own type, a braced initializer, or a
    /// brace-elided flat run (6.7.8p20).
    pub(in crate::c5::compiler) fn emit_struct_array_element_runtime(
        &mut self,
        local_val: i64,
        off: i64,
        sid: usize,
    ) -> Result<(), C5Error> {
        if self.peek_element_compound_literal_sid()? == Some(sid) {
            self.skip_opt_compound_literal_cast()?;
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.emit_struct_runtime_at(local_val, off, sid, true)?;
            for _ in 0..close_parens {
                self.accept(')')?;
            }
        } else if self.lex.tk != '{' && is_vector_ty(&self.structs, struct_ty_for(sid)) {
            // C99 6.7.8p13 over the GNU C vector extension: an element of vector
            // type takes either a brace list of lanes or one compatible
            // whole-vector expression, which must not elide into the lanes.
            self.emit_array_leaf_runtime(local_val, off, struct_ty_for(sid))?;
        } else {
            let braced = self.lex.tk == '{';
            self.emit_struct_runtime_at(local_val, off, sid, braced)?;
        }
        Ok(())
    }

    /// C99 6.5.2.5: an initializer element may be written as a compound
    /// literal `(Type){ ... }`. When it appears as an aggregate member's
    /// value the cast type names the member's own type, so the `(Type)`
    /// prefix is redundant; consume it and leave the `{ ... }` for the
    /// brace path to handle as a nested initializer. Returns true when a
    /// cast was skipped. The lexer is restored when the `(` opens an
    /// ordinary parenthesised expression or a scalar cast instead.
    pub(in crate::c5::compiler) fn skip_opt_compound_literal_cast(
        &mut self,
    ) -> Result<bool, C5Error> {
        self.pending.compound_lit_close_parens = 0;
        if self.lex.tk != '(' {
            return Ok(false);
        }
        let snap = self.mark_parse();
        // C99 6.5.1/6.5.2.5: a compound literal is a primary expression and
        // may be wrapped in grouping parentheses (`((T){...})`), a common
        // macro-body shape. Consume any leading grouping parens (a `(` not
        // immediately starting a type) before the cast; the matching close
        // parens are consumed by the aggregate-initializer dispatch after
        // the literal's brace list, via `compound_lit_close_parens`.
        let mut grouping: i64 = 0;
        loop {
            self.next()?; // consume `(`
            if self.lex_is_type_start() {
                break;
            }
            if self.lex.tk == '(' {
                grouping += 1;
                continue;
            }
            self.rewind_parse(snap);
            return Ok(false);
        }
        // Skip the balanced token run to the matching `)`. The type name
        // plus any abstract declarator (pointers, array brackets) is a
        // no-op here; only the following `{` decides a compound literal.
        let mut depth: i64 = 1;
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
                if depth == 0 {
                    self.next()?; // consume the matching `)`
                    break;
                }
            }
            self.next()?;
        }
        if self.lex.tk == '{' {
            // C99 6.5.2.5p1: `( type-name ){ ... }` is a primary expression.
            // Elide the redundant `( type-name )` cast and let the brace list
            // fill the member in place only when the literal is the complete
            // value -- a terminator (`,`/`}`/`;`/`)`/`]` or end of input)
            // follows it and its grouping parens. When a postfix
            // (`.`/`->`/`[`/`(`/`++`/`--`) or an operator continues the
            // literal it is a sub-expression, so the whole run goes to the
            // expression parser instead. The `;` terminator matters because
            // this detector also fronts the outer literal of a declaration
            // initializer (`T v = (T){ ... };`).
            let at_brace = self.mark_parse();
            let mut brace_depth: i64 = 0;
            while self.lex.tk != 0 {
                if self.lex.tk == '{' {
                    brace_depth += 1;
                } else if self.lex.tk == '}' {
                    brace_depth -= 1;
                    if brace_depth == 0 {
                        self.next()?; // past the literal's closing `}`
                        break;
                    }
                }
                self.next()?;
            }
            for _ in 0..grouping {
                if self.lex.tk == ')' {
                    self.next()?;
                }
            }
            let complete = self.lex.tk == 0
                || self.lex.tk == ','
                || self.lex.tk == '}'
                || self.lex.tk == ';'
                || self.lex.tk == ')'
                || self.lex.tk == ']';
            if complete {
                self.rewind_parse(at_brace);
                self.pending.compound_lit_close_parens = grouping;
                return Ok(true);
            }
            self.rewind_parse(snap);
            return Ok(false);
        }
        self.rewind_parse(snap);
        Ok(false)
    }

    /// Write a flexible array member's static initializer (a GNU C
    /// extension over C99 6.7.2.1p18) at `field_base`, growing
    /// `self.data` to hold the trailing elements. The member's element
    /// type is `elem_ty`. The cursor is positioned at the member's
    /// initializer (a brace list, or a string literal for a char member)
    /// and is left at the following `,` / `}`.
    fn fill_flexible_array_member(
        &mut self,
        field_base: usize,
        (elem_ty, elem_fn): (i64, Option<(crate::badc_codegen::symbol::FnType, i64)>),
        inner_dims: &[i64],
    ) -> Result<(), C5Error> {
        let elem_size = self.size_of_type(elem_ty);
        let grow_to = |data: &mut alloc::vec::Vec<u8>, end: usize| {
            if data.len() < end {
                data.resize(end, 0);
            }
        };
        // Multi-dimensional struct flexible array member
        // (`struct S v[][M]`): each top-level entry is a row of `M`
        // structs. Grow the storage per row and fill each through the
        // shared struct-array walker; the measured count is the flat
        // element total, matching the one-dimensional struct case.
        if !inner_dims.is_empty() && self.lex.tk == '{' && is_struct_value_ty(elem_ty) {
            self.next()?; // outer `{`
            let row_span: usize = inner_dims.iter().map(|&d| d as usize).product();
            let row_bytes = row_span * elem_size;
            let mut row: i64 = 0;
            let mut rows: i64 = 0;
            while self.lex.tk != '}' {
                if let Some((lo, hi, chain)) = self.take_struct_array_designator(i64::MAX)? {
                    if chain {
                        return Err(self.compile_err(
                            Code::UNSUPPORTED,
                            "designator chain on a flexible-array row is not supported",
                        ));
                    }
                    for e in lo..=hi {
                        let snap = self.lex.snapshot();
                        let here = field_base + e as usize * row_bytes;
                        grow_to(&mut self.data, here + row_bytes);
                        self.collect_struct_array_data(elem_ty, here as i64, inner_dims)?;
                        if e < hi {
                            self.restore_lex(snap);
                        }
                    }
                    row = hi + 1;
                } else {
                    let here = field_base + row as usize * row_bytes;
                    grow_to(&mut self.data, here + row_bytes);
                    self.collect_struct_array_data(elem_ty, here as i64, inner_dims)?;
                    row += 1;
                }
                rows = rows.max(row);
                self.list_separator('}', "initializer")?;
            }
            self.next()?; // consume `}`
            self.flex_array_measured_count = Some(rows as usize * row_span);
            return Ok(());
        }
        // Multi-dimensional flexible array member (`T v[][M]`): each
        // element of the flexible outer dimension is itself a sub-array.
        // The general array collector fills a brace list of arbitrary rank,
        // zero-padding short rows (C99 6.7.8p21); write its flat leaves into
        // the member and record the scalar-leaf count the enclosing object
        // uses to size its tail (bytes = count * sizeof(base element)).
        if !inner_dims.is_empty() && self.lex.tk == '{' && !(is_struct_value_ty(elem_ty)) {
            self.pending.init_inner_dims = inner_dims.to_vec();
            let elems = self.collect_array_initializer(elem_ty, elem_fn)?;
            grow_to(&mut self.data, field_base + elems.len() * elem_size);
            self.write_array_init_into_data(field_base as i64, elem_ty, &elems)?;
            self.flex_array_measured_count = Some(elems.len());
            return Ok(());
        }
        if inner_dims.is_empty()
            && let Some(lit) = self.take_string_init(elem_ty)?
        {
            // A flexible array member has no declared bound, so the copy is
            // the literal plus its terminator; the count sizes the object's
            // tail. An embedded NUL is one of the copied elements.
            let count = lit.elem_count(None);
            grow_to(&mut self.data, field_base + count * lit.elem_bytes);
            self.write_string_init(field_base, &lit, count, elem_ty)?;
            self.flex_array_measured_count = Some(count);
            return Ok(());
        }
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "flexible array member initializer must be a brace list or string",
            ));
        }
        self.next()?;
        let elem_is_struct = is_struct_value_ty(elem_ty);
        let mut idx = 0usize;
        let mut count = 0usize;
        while self.lex.tk != '}' {
            // C99 6.7.8p7 array designator `[index] = value` (or the GNU C
            // range form `[lo ... hi]`): set the element the
            // value fills; a positional element continues after it.
            let mut range_hi = idx;
            if self.lex.tk == Token::Brak {
                let sub = self.take_designator_subscript(DesignatorRule::Ordered)?;
                self.expect_designator_close()?;
                self.expect_designator_assign()?;
                idx = sub.lo as usize;
                range_hi = sub.hi as usize;
            }
            if elem_is_struct {
                let here = field_base + idx * elem_size;
                grow_to(&mut self.data, here + elem_size);
                self.init_struct_array_element(struct_id_of(elem_ty), here as i64)?;
            } else {
                let InitLeaf { value, reloc, .. } =
                    self.parse_init_leaf_for_bits(elem_ty, 0, &elem_fn)?;
                for i in idx..=range_hi {
                    let here = field_base + i * elem_size;
                    grow_to(&mut self.data, here + elem_size);
                    self.write_init_value(here, elem_size, value, reloc, elem_ty)?;
                }
            }
            idx = range_hi + 1;
            count = count.max(idx);
            self.list_separator('}', "initializer")?;
        }
        self.next()?; // consume `}`
        self.flex_array_measured_count = Some(count);
        Ok(())
    }

    /// Fill the fields of a struct from the current brace-list position.
    /// With `braced` true the caller has already consumed the opening
    /// `{` and consumes the matching `}` after this returns; the loop
    /// runs until that `}`. With `braced` false (C99 6.7.8p20 brace
    /// elision) there is no enclosing `{ }`: the loop returns as soon as
    /// every field is filled, leaving the remaining initializers for the
    /// surrounding aggregate's next sub-object.
    pub(in crate::c5::compiler) fn fill_struct_fields(
        &mut self,
        struct_id: usize,
        var_offset: i64,
        braced: bool,
    ) -> Result<(), C5Error> {
        self.fill_struct_fields_t(
            struct_id,
            InitTarget::Data {
                base: var_offset as usize,
            },
            braced,
        )
    }

    pub(in crate::c5::compiler) fn fill_struct_fields_t(
        &mut self,
        struct_id: usize,
        target: InitTarget,
        braced: bool,
    ) -> Result<(), C5Error> {
        if let InitTarget::Data { base } = target
            && !braced
            && self.take_union_cast_init(struct_id, base)?
        {
            return Ok(());
        }
        self.fill_struct_fields_from(struct_id, target, braced, 0)
    }

    /// [`Self::fill_struct_fields_t`] from member `start` on.
    fn fill_struct_fields_from(
        &mut self,
        struct_id: usize,
        target: InitTarget,
        braced: bool,
        start: usize,
    ) -> Result<(), C5Error> {
        let var_offset = target.base();
        let n_fields = self.structs[struct_id].fields.len();
        let mut pos: usize = start;
        let mut items = 0usize;
        while self.lex.tk != '}' && (braced || pos < n_fields) {
            // Designator?
            let designated = self.lex.tk == Token::Dot;
            if !designated && self.structs[struct_id].designated_init {
                let text = format!(
                    "positional initialization of a member of struct {}, declared with \
                     `designated_init`",
                    self.structs[struct_id].name
                );
                self.warn_at(Code::DESIGNATED_INIT, self.site(), text);
            }
            // C99 6.7.8p2, p17: a union holds one object to initialize,
            // so a positional initializer after the list's first item
            // names nothing; a designated one overrides (p19).
            if !designated && items > 0 && self.structs[struct_id].is_union {
                if braced {
                    self.drop_excess_initializers("union")?;
                }
                break;
            }
            items += 1;
            let field_idx = if self.lex.tk == Token::Dot {
                self.next()?;
                if self.lex.tk != Token::Id {
                    return Err(self.compile_err(Code::SYNTAX, "field name expected after `.`"));
                }
                let field_name = self.symbols[self.lex.curr_id_idx].name.clone();
                self.next()?;
                let outer_idx = self.structs[struct_id]
                    .fields
                    .iter()
                    .position(|f| f.name == field_name)
                    .ok_or_else(|| {
                        self.compile_err(
                            Code::UNDECLARED_IDENTIFIER,
                            format!(
                                "struct {} has no field {}",
                                self.structs[struct_id].name, field_name
                            ),
                        )
                    })?;
                // C99 6.7.8p7: a designator list may be a chain of
                // `.member` and `[index]` steps. `.outer.inner = v`
                // is equivalent to `.outer = { .inner = v }`. Walk
                // the chain to the final member, then initialize it
                // through the shared member dispatch so a char-array
                // member takes a string literal (6.7.8p14) and a
                // bitfield merges into its unit, exactly as when the
                // member is named directly. Falls through to the
                // single-level path when no extra steps follow.
                if self.lex.tk == Token::Dot || self.lex.tk == Token::Brak {
                    self.zig_union_member(target, struct_id, outer_idx);
                    let outer = self.structs[struct_id].fields[outer_idx].clone();
                    let chain_base = (var_offset as usize) + outer.offset;
                    self.fill_member_designator_chain_t(struct_id, &outer, chain_base, target)?;
                    pos = self.positional_next(struct_id, outer_idx);
                    if !self.initializer_separator(!braced, pos >= n_fields)? {
                        break;
                    }
                    continue;
                }
                if self.lex.tk != Token::Assign {
                    return Err(self.compile_err(
                        Code::SYNTAX,
                        format!("`=` expected after `.{field_name}` designator"),
                    ));
                }
                self.next()?;
                outer_idx
            } else {
                pos
            };
            if field_idx >= self.structs[struct_id].fields.len() {
                let kind = if self.structs[struct_id].is_union {
                    "union"
                } else {
                    "struct"
                };
                if braced {
                    self.drop_excess_initializers(kind)?;
                }
                break;
            }
            self.zig_union_member(target, struct_id, field_idx);
            let field = self.structs[struct_id].fields[field_idx].clone();
            let field_base = (var_offset as usize) + field.offset;
            // A member value written as a compound literal `(Type){ ... }`
            // (C99 6.5.2.5) that names the member's own type is dropped so
            // the brace paths below initialize the member in place. A
            // pointer member instead stores the ADDRESS of the literal
            // (`.fields = (const T[]){ ... }`, a common table-descriptor
            // shape); there the cast carries
            // the literal's type, so leave it for the scalar leaf to consume
            // via `parse_constant_init_value`.
            if is_pointer_ty(field.ty) || struct_ptr_depth(field.ty) > 0 {
                self.pending.compound_lit_close_parens = 0;
            } else {
                self.skip_opt_compound_literal_cast()?;
            }
            let close_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            // C11 6.7.2.1p13 makes the members of an anonymous aggregate
            // members of the enclosing one, and C99 6.7.9p17 gives the
            // anonymous aggregate its own brace level. The promoted run
            // mirrors the inner aggregate's field list one-to-one, so the
            // brace initializes an object of that type at the member's
            // offset -- which handles union alternatives, designators and
            // any nesting depth through the ordinary struct path. Without
            // the brace the object takes its members from this list (p20),
            // and in a union it is the one member initialized (p17).
            // Skipped for a field reached by an explicit `.name`
            // designator: the brace then belongs to that member's own type.
            if !designated && let Some(m) = self.anon_member_starting_at(struct_id, field_idx) {
                let inner = target.rebased((var_offset as usize + m.offset) as i64);
                let elided = self.lex.tk != '{';
                if elided {
                    self.fill_struct_fields_t(m.inner, inner, false)?;
                } else {
                    self.collect_struct_initializer_t(m.inner, inner)?;
                }
                pos = m.first as usize + m.count as usize;
                for _ in 0..close_parens {
                    self.accept(')')?;
                }
                let complete = (elided && self.structs[struct_id].is_union) || pos >= n_fields;
                if !self.initializer_separator(!braced, complete)? {
                    break;
                }
                continue;
            }
            // A `T v[0]` member ahead of the last one is a zero-storage
            // position marker, not the aggregate's flexible array member.
            // It has no subobject to initialize and shares its offset with
            // the member after it, so its element is consumed and dropped
            // rather than written.
            if field.array_size < 0 && !self.is_flexible_array_member(struct_id, field_idx) {
                let data_snap = self.data.len();
                self.skip_init_element_value()?;
                self.truncate_data(data_snap);
                for _ in 0..close_parens {
                    self.accept(')')?;
                }
                pos = field_idx + 1;
                if !self.initializer_separator(!braced, pos >= n_fields)? {
                    break;
                }
                continue;
            }
            // Flexible array member (`T v[]`, array_size == -1) with a
            // static initializer. C99 6.7.2.1p18 forbids initializing a
            // FAM, but GNU C accepts it for a top-level object,
            // laying the object out as if the member were a fixed array
            // sized to the initializer. Such an object cannot be nested
            // (6.7.2.1: a FAM-bearing struct is not a member or array
            // element), so its storage is the last region in `self.data`;
            // the trailing element bytes extend the tail beyond the fixed
            // struct size reserved by the caller, so grow `self.data` as
            // each element is written.
            if field.array_size < 0 {
                if target.is_runtime() {
                    return Err(self.compile_err(
                        Code::UNSUPPORTED,
                        "non-constant flexible array member initializer not yet supported",
                    ));
                }
                let inner_dims: Vec<i64> = field
                    .array_dims
                    .get(1..)
                    .map(|s| s.to_vec())
                    .unwrap_or_default();
                let elem = (field.ty, self.field_elem_fn_type(&field));
                self.fill_flexible_array_member(field_base, elem, &inner_dims)?;
                pos = field_idx + 1;
                if !self.initializer_separator(!braced, pos >= n_fields)? {
                    break;
                }
                continue;
            }
            // A brace-elided first field may take a whole struct value
            // by copy (Runtime only); when it does, the object is filled.
            let first_elided = !braced && field_idx == 0 && field.offset == 0;
            let whole_object_done =
                self.fill_member_value_t(struct_id, &field, target, field_base, first_elided)?;
            // Consume the grouping `)` that wrapped a parenthesized
            // compound literal element (`((T){...})`), counted while the
            // cast was stripped above.
            for _ in 0..close_parens {
                self.accept(')')?;
            }
            if whole_object_done {
                return Ok(());
            }
            pos = self.positional_next(struct_id, field_idx);
            // C99 6.7.8p17: without designators a union takes a single
            // initializer, for its first named member; in a brace-elided
            // context stop there rather than consuming values meant for
            // the surrounding aggregate's next members.
            let complete = self.structs[struct_id].is_union || pos >= n_fields;
            if !self.initializer_separator(!braced, complete)? {
                break;
            }
        }
        Ok(())
    }

    /// The anonymous member whose promoted run starts at `field_idx`, if
    /// any, searched through the nested records (each promotion level
    /// keeps its own), with `first` and `offset` rebased to `struct_id`.
    /// The outermost run starting there wins: its brace opens first, and
    /// deeper levels open through its own initializer. A run with no
    /// fields of its own has nothing to initialize and shares its start
    /// with the entry after it, so it is not one.
    fn anon_member_starting_at(&self, struct_id: usize, field_idx: usize) -> Option<AnonMember> {
        let mut agg = struct_id;
        let mut first_base = 0usize;
        let mut offset_base = 0usize;
        loop {
            let runs = &self.structs[agg].anon_members;
            if let Some(m) = runs
                .iter()
                .copied()
                .find(|m| m.count > 0 && first_base + m.first as usize == field_idx)
            {
                return Some(AnonMember {
                    first: (first_base + m.first as usize) as u32,
                    offset: offset_base + m.offset,
                    ..m
                });
            }
            let m = runs.iter().copied().find(|m| {
                let start = first_base + m.first as usize;
                m.count > 0 && field_idx > start && field_idx < start + m.count as usize
            })?;
            first_base += m.first as usize;
            offset_base += m.offset;
            agg = m.inner;
        }
    }

    /// The positional cursor after filling field `i` of `struct_id`.
    /// C99 6.7.9p17: a union takes one initializer, so once the alternative
    /// holding `i` is complete the rest of the union is skipped -- its
    /// members share the same storage. Anonymous members nest, so the test
    /// runs from the innermost aggregate holding `i` out to `struct_id`.
    fn positional_next(&self, struct_id: usize, i: usize) -> usize {
        // (aggregate, index of its first field, index one past its last)
        let mut levels = alloc::vec![(struct_id, 0usize, self.structs[struct_id].fields.len())];
        while let Some(&(agg, base, _)) = levels.last() {
            let Some(m) = self.structs[agg].anon_members.iter().copied().find(|m| {
                let start = base + m.first as usize;
                m.count > 0 && i >= start && i < start + m.count as usize
            }) else {
                break;
            };
            let start = base + m.first as usize;
            levels.push((m.inner, start, start + m.count as usize));
        }
        let mut pos = i + 1;
        for k in (0..levels.len()).rev() {
            let (agg, _, end) = levels[k];
            // The direct member of `agg` holding `i` ends where the next
            // level down ends, or at `i` itself for a plain field.
            let member_end = levels.get(k + 1).map_or(i + 1, |&(_, _, e)| e);
            if pos < member_end {
                break;
            }
            if self.structs[agg].is_union {
                pos = end;
            }
        }
        pos
    }

    /// Initialize one member at `field_base`, dispatching on its shape:
    /// a char array from a string literal (C99 6.7.8p14), an array or a
    /// nested struct / union from a brace list or a brace-elided flat
    /// run (6.7.8p20), a bitfield through its storage unit, or a scalar
    /// from one constant expression. Shared by the positional walk and
    /// the nested-designator path, so `.outer.inner = value` takes the
    /// same shapes as a directly named member.
    ///
    /// Returns `true` when a whole-object copy -- a brace-elided struct
    /// value filling the first field -- consumed the enclosing object,
    /// so the field walk must stop. `first_elided` marks the position
    /// where such a copy is legal (`!braced && field_idx == 0`).
    fn fill_member_value_t(
        &mut self,
        struct_id: usize,
        field: &crate::badc_codegen::types::StructField,
        target: InitTarget,
        field_base: usize,
        first_elided: bool,
    ) -> Result<bool, C5Error> {
        if let InitTarget::Runtime { local_val, .. } = target {
            return self.fill_member_value_runtime(
                struct_id,
                field,
                local_val,
                field_base as i64,
                first_elided,
            );
        }
        // C99 6.7.8p14: a string fills a one-dimensional member; braces take the list.
        let row = field.array_dims.last().map_or(field.array_size, |&d| d) as usize;
        if field.array_size > 0
            && field.inner_array_size == 0
            && self.lex.tk != '{'
            && let Some(lit) = self.take_string_init(field.ty)?
        {
            self.warn_string_overrun(&lit, row);
            self.write_string_init(field_base, &lit, row, field.ty)?;
        } else if field.array_size > 0 && self.lex.tk == '{' {
            // C99 6.7.8p21: a brace-enclosed initializer for the array
            // member initializes every element; positions not named by a
            // designator -- and any value left by an overridden duplicate
            // initializer (6.7.8p19) -- are set to zero. Clear the member's
            // region, then fill through the shared array walkers, which
            // handle arbitrary rank, designator chains, ranges, and (for
            // char rows) string literals.
            let elem_size = self.size_of_type(field.ty);
            let region = elem_size * field.array_size as usize;
            if self.init_reloc_in(field_base, field_base + region) {
                self.clear_init_relocs_in(field_base, field_base + region);
            }
            for b in &mut self.data[field_base..field_base + region] {
                *b = 0;
            }
            if self.is_traversable_aggregate_ty(field.ty) {
                let dims: Vec<i64> = if field.array_dims.len() >= 2 {
                    field.array_dims.clone()
                } else {
                    alloc::vec![field.array_size]
                };
                self.collect_struct_array_data(field.ty, field_base as i64, &dims)?;
            } else {
                self.pending.init_inner_dims = field.array_dims.get(1..).unwrap_or(&[]).to_vec();
                self.pending.init_target_array_size = field.array_size;
                let elem_fn = self.field_elem_fn_type(field);
                let elements = self.collect_array_initializer(field.ty, elem_fn)?;
                if elements.len() as i64 > field.array_size {
                    return Err(self.member_excess_err(struct_id, field));
                }
                self.write_array_init_into_data(field_base as i64, field.ty, &elements)?;
            }
        } else if field.array_size > 0 {
            // C99 6.7.8p20 "implicit braces removed": a flat
            // value list inside a struct initializer can fill
            // an array field directly, without nested braces.
            // Absorb up to `array_size` values from the
            // surrounding brace list; the outer struct loop
            // then advances to the next field on the
            // following `,`. A canonical instance is
            //   struct { unsigned char c[4]; } v = { 1,2,3,4 };
            // where the inner array's brace pair is elided.
            let elem_size = self.size_of_type(field.ty);
            let mut idx: usize = 0;
            while (idx as i64) < field.array_size && self.lex.tk != '}' {
                let here = field_base + idx * elem_size;
                // An aggregate element takes its own members from the same
                // list, its braces elided too; a string fills a row.
                if self.is_traversable_aggregate_ty(field.ty) {
                    self.init_struct_array_element(struct_id_of(field.ty), here as i64)?;
                    idx += 1;
                } else if field.inner_array_size != 0
                    && idx.is_multiple_of(row)
                    && let Some(lit) = self.take_string_init(field.ty)?
                {
                    self.warn_string_overrun(&lit, row);
                    self.write_string_init(here, &lit, row, field.ty)?;
                    idx += row;
                } else {
                    let InitLeaf { value, reloc, .. } = self.parse_init_leaf_for(field.ty)?;
                    self.write_init_value(here, elem_size, value, reloc, field.ty)?;
                    idx += 1;
                }
                if !self.initializer_separator(true, idx as i64 >= field.array_size)? {
                    break;
                }
            }
        } else if self.is_traversable_aggregate_ty(field.ty) {
            let nested_sid = struct_id_of(field.ty);
            if self.lex.tk == '{' {
                self.collect_struct_initializer(nested_sid, field_base as i64)?;
            } else if !self.measured_struct_value(nested_sid)? {
                // C99 6.7.8p20: a nested aggregate field's braces may be
                // elided, filling its members from the surrounding flat
                // list. Mirrors the array-of-struct element path. For a
                // union the recursion converts and stores one value into
                // the first named member (6.7.8p17) and returns.
                self.fill_struct_fields(nested_sid, field_base as i64, false)?;
            }
        } else if field.bit_width > 0 {
            // Bitfield brace-initializer entry. C99 6.7.8 says
            // the initializer's value is converted to the
            // bitfield's type as if assigned. A naive
            // `write_init_value(field_base, sizeof(base), value)`
            // would clobber every other bitfield sharing the
            // same storage unit -- adjacent fields in the same
            // brace list each rewrite the entire unit. Merge
            // the bitfield's bits into the existing storage
            // unit instead.
            let InitLeaf { value, reloc, .. } =
                self.parse_init_leaf_for_bits(field.ty, field.bit_width, &None)?;
            if !matches!(
                self.init_reloc_for(reloc, field.ty)?,
                InitElemReloc::None | InitElemReloc::FloatBits
            ) {
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "an address constant does not fit a bit-field",
                ));
            }
            // C99 6.7.9p11 initializes as if by assignment, so the value
            // converts to the member's declared type first. The mask
            // below expresses that for an integer field but not for a
            // floating source (C99 6.3.1.4) or a `_Bool` field (6.3.1.2).
            let value = self.to_storage_bits(value, reloc, field.ty);
            // C99 6.7.2.1p11: only the field's bits change, which lie in
            // its storage unit, up to 17 bytes from `field_base`.
            let bits = value as u128 & crate::c5::ast::bitfield_slice_mask(field.bit_width, 0);
            for i in 0..field.bit_width as usize {
                let at = field.bit_offset as usize + i;
                let byte = &mut self.data[field_base + at / 8];
                let set = 1u8 << (at % 8);
                *byte = if bits >> i & 1 != 0 {
                    *byte | set
                } else {
                    *byte & !set
                };
            }
        } else {
            // C99 6.7.9p11: a scalar member's initializer may be
            // enclosed in braces (`{ .field = { expr } }`); strip a
            // single wrapper, matching the runtime scalar path.
            let braced_scalar = self.lex.tk == '{';
            if braced_scalar {
                self.next()?;
            }
            let field_fn = self.field_fn_type(field);
            let InitLeaf { value, reloc, .. } =
                self.parse_init_leaf_for_bits(field.ty, 0, &field_fn)?;
            let field_size = self.size_of_type(field.ty);
            self.write_init_value(field_base, field_size, value, reloc, field.ty)?;
            if braced_scalar {
                self.accept(',')?;
                if self.lex.tk != '}' {
                    self.drop_excess_initializers("scalar")?;
                }
                self.next()?; // consume `}`
            }
        }
        Ok(false)
    }

    /// Runtime leaf for one struct member: evaluates the initializer
    /// as an assignment-expression and records the store element(s).
    /// Handles a narrow-string char-array member, a braced nested
    /// aggregate (via the shared traversal), a whole-object struct
    /// copy at a brace-elided first field (returns `true`), and the
    /// scalar / pointer leaf. Wide strings, non-char arrays, flexible
    /// array members, and bitfields aren't modeled yet.
    fn fill_member_value_runtime(
        &mut self,
        struct_id: usize,
        field: &crate::badc_codegen::types::StructField,
        local_val: i64,
        field_base: i64,
        first_elided: bool,
    ) -> Result<bool, C5Error> {
        // A bitfield member falls through to the scalar leaf below (its
        // value parses like any scalar); the element it records is tagged
        // with the bitfield descriptor so the walker emits a
        // read-modify-write of the storage unit instead of a full store.
        // At a brace-elided first array field, a value of the enclosing
        // structure's type is the whole object's, which the leaf copies.
        let whole = first_elided
            && field.array_size > 0
            && self.lex.tk != '{'
            && self.next_is_struct_value(struct_id)?;
        if field.array_size > 0 && !whole {
            // C99 6.7.8p14: a string fills a one-dimensional member, a store each.
            if field.inner_array_size == 0
                && let Some(lit) = self.take_string_init(field.ty)?
            {
                let n = field.array_size as usize;
                self.warn_string_overrun(&lit, n);
                self.push_string_init_stores(field_base, &lit, n, field.ty);
                return Ok(false);
            }
            // C99 6.7.8p13: an array member initialized by a brace list of
            // non-constant elements, or that same list with the member's
            // braces elided into the enclosing struct's list (6.7.8p20).
            // The struct slot is already zero-seeded, so positions left
            // unwritten stay zero (6.7.8p21). Route through the runtime
            // local-array filler at the member's byte offset.
            let elem_size = self.size_of_type(field.ty) as i64;
            let inner_dim = field.inner_array_size;
            if self.lex.tk == '{' {
                let inner: &[i64] = if inner_dim > 0 {
                    core::slice::from_ref(&inner_dim)
                } else {
                    &[]
                };
                self.emit_local_array_init_runtime(
                    local_val,
                    field_base,
                    (field.ty, self.field_elem_fn_type(field)),
                    field.array_size,
                    inner,
                    "<array member>",
                )?;
            } else {
                let rows = (inner_dim > 0)
                    .then(|| field.array_dims.last().copied())
                    .flatten();
                self.fill_array_leaves_runtime(
                    local_val,
                    field_base,
                    (field.array_size, rows),
                    field.ty,
                    elem_size,
                )?;
            }
            return Ok(false);
        }
        // A nested aggregate member initialized by a brace list (or a
        // compound literal naming its type) recurses through the shared
        // traversal at the member's offset (C99 6.7.8p13).
        if self.is_traversable_aggregate_ty(field.ty) && self.lex.tk == '{' {
            self.collect_struct_initializer_t(
                struct_id_of(field.ty),
                InitTarget::Runtime {
                    local_val,
                    base: field_base,
                },
            )?;
            return Ok(false);
        }
        // C99 6.7.8p20: a value that is not of the member's own type (p13),
        // nor of the enclosing one at an elided first member, fills the
        // member's fields from the surrounding list.
        if self.is_traversable_aggregate_ty(field.ty)
            && !self.next_is_struct_value(struct_id_of(field.ty))?
            && !(first_elided && self.next_is_struct_value(struct_id)?)
        {
            self.emit_struct_runtime_at(local_val, field_base, struct_id_of(field.ty), false)?;
            return Ok(false);
        }
        // Scalar / pointer leaf, or a whole-object struct copy.
        self.emit_lea(local_val);
        if field_base > 0 {
            self.ast_psh();
            self.emit_imm(field_base);
            self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
        }
        self.ast_psh();
        // C99 6.7.9p11: a scalar member's initializer may be enclosed
        // in braces; strip a single wrapper as the constant path does.
        let braced_scalar = self.lex.tk == '{';
        if braced_scalar {
            self.next()?;
        }
        let at = self.site();
        self.expr(Token::Assign as i64)?;
        if braced_scalar {
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
        }
        // C99 6.7.9p13: a brace-elided first field taking an expression
        // of the enclosing struct's own type is a whole-object copy, not
        // elision into the first scalar field. Copy the bytes and stop.
        if first_elided && is_struct_value_ty(self.ty) && struct_id_of(self.ty) == struct_id {
            let value = self.ast_acc;
            let elem_ty = self.ty;
            self.ast_assign();
            if let Some(value) = value {
                self.stage_runtime_store(crate::c5::ast::RuntimeInitElement {
                    offset: field_base,
                    value: crate::c5::ast::RuntimeInitValue::Expr(value),
                    ty: elem_ty,
                    bitfield: None,
                });
            }
            return Ok(true);
        }
        // C99 6.7.8p13: a struct member may be initialized by a single
        // compatible struct expression (copied); a scalar value would be
        // brace elision into its sub-fields, which this path can't model.
        if self.is_traversable_aggregate_ty(field.ty) && !(is_struct_value_ty(self.ty)) {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "brace elision into a non-constant struct member is not supported",
            ));
        }
        let field_fn = self.field_fn_type(field);
        self.check_initializer_expr_to((field.ty, &field_fn), field.bit_width, at)?;
        self.convert_assign_rhs(field.ty);
        let field_ast = self.ast_acc;
        self.ast_assign();
        if let Some(value) = field_ast {
            // A bitfield member records its storage-unit descriptor so the
            // walker read-modify-writes the unit; a regular scalar stores
            // full-width.
            let bitfield = if field.bit_width > 0 {
                Some(crate::c5::ast::BitfieldDesc {
                    bit_offset: field.bit_offset as u8,
                    bit_width: field.bit_width as u8,
                    unit_size: field.bit_unit_size,
                    // C99 6.2.5p2: `_Bool` holds only 0 or 1, so a
                    // `_Bool` field is unsigned even at width 1.
                    signed: !is_unsigned_ty(field.ty) && !is_bool_ty(field.ty),
                    ty: field.ty,
                })
            } else {
                None
            };
            self.stage_runtime_store(crate::c5::ast::RuntimeInitElement {
                offset: field_base,
                value: crate::c5::ast::RuntimeInitValue::Expr(value),
                ty: field.ty,
                bitfield,
            });
        }
        Ok(false)
    }
}
