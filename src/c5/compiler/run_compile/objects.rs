//! File-scope object declarations, storage, and initialization.

use alloc::format;

use super::{
    C5Error, Code, Compiler, DataStore, DeclaratorBinding, DeclaredType, FileScopeDecl, LinkClaim,
    Site, Spelled, Token, is_pointer_ty, is_struct_value_ty, struct_id_of,
};

impl Compiler {
    /// Bind the declarator as an object: linkage and attributes, then the
    /// storage its definition reserves and the initializer that fills it
    /// (C99 6.9.2).
    pub(super) fn define_file_scope_object(
        &mut self,
        decl: &FileScopeDecl,
        b: &DeclaratorBinding,
        was_tentative_glo: bool,
    ) -> Result<(), C5Error> {
        let &FileScopeDecl {
            static_seen,
            extern_seen,
            thread_local,
            is_constexpr,
            base_type_align,
            ..
        } = decl;
        if is_constexpr {
            let restrict_qual =
                decl.base_spelling.base_restrict || decl.base_spelling.outer_restrict;
            self.validate_constexpr_object_type(b.ty, b.array_size, restrict_qual)?;
            if self.lex.tk != Token::Assign {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "`constexpr` object declaration requires an initializer",
                ));
            }
        }
        // A dllimport object is declared, never defined, here.
        let extern_seen = extern_seen
            || self.pending.attrs.dllimport
                && self.target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe;
        let definition = !extern_seen || self.lex.tk == Token::Assign;
        self.zig_note_object(b.id_idx, definition, b.name_at);
        let &DeclaratorBinding {
            id_idx,
            ty,
            array_size,
            prior_array_size,
            signature_at,
            ..
        } = b;
        let signature_line = signature_at.line;

        let zero_len = array_size < 0 && self.symbols[id_idx].is_zero_len_array;
        let bounds = self.declared_bounds(id_idx, array_size, zero_len);
        let spelled = Spelled {
            ty,
            enum_tag: decl.base_enum_tag,
        };
        let leads_to = (b.fn_ptr_indirection > 0)
            .then(|| (self.symbols[id_idx].fn_type.clone(), b.fn_ptr_indirection));
        let claim = match (static_seen, extern_seen) {
            (true, _) => LinkClaim::Internal,
            (false, true) => LinkClaim::Prior,
            (false, false) => LinkClaim::External,
        };
        self.declare_linked(
            id_idx,
            DeclaredType::Object(spelled, bounds, leads_to),
            signature_line,
            thread_local,
            claim,
        )?;
        let site = b.name_at;
        self.record_object_declaration(id_idx, site, static_seen, thread_local, was_tentative_glo)?;
        let dll = crate::c5::compiler::dllimport::DllImportDecl {
            definition: self.lex.tk == Token::Assign,
            inline: false,
            internal: self.symbols[id_idx].linkage
                == crate::badc_codegen::symbol::Linkage::Internal,
        };
        self.apply_dllimport(id_idx, dll)?;
        if self.bind_object_alias(id_idx, ty)? {
            return Ok(());
        }
        let defines = !extern_seen || self.lex.tk == Token::Assign;
        if defines && !thread_local {
            use crate::c5::segment_pragma::SegKind;
            let kind = match self.lex.tk == Token::Assign {
                true if crate::badc_codegen::types::is_const_object_ty(ty) => SegKind::Const,
                true => SegKind::Data,
                false => SegKind::Bss,
            };
            self.place_by_segment_pragma(id_idx, kind);
        }
        let decl_align =
            self.object_alignment(id_idx, ty, base_type_align, thread_local, defines)?;
        let was_extern_only_decl = !defines && array_size != -1;
        // `extern struct S s;` whose tag has no fixed size -- incomplete, or with a
        // flexible array member whose count the defining initializer fixes (C99
        // 6.7.2.1) -- reserves nothing: C99 6.9.2 makes it a pure declaration, and
        // a wrong-sized slot here would either overlap the next global or strand
        // the references emitted against it. After a prior definition the extern
        // is a redeclaration of it (6.2.2p4), which keeps its storage.
        if was_extern_only_decl
            && !self.symbols[id_idx].defined_here
            && is_struct_value_ty(ty)
            && (self.structs[struct_id_of(ty)].fields.is_empty()
                || self.flexible_array_member(struct_id_of(ty)).is_some())
        {
            // C99 6.2.2p4 + 6.9.2p2: after a prior definition in
            // this unit the extern redeclaration is a pure
            // redeclaration; the definition and its storage stand.
            if !self.symbols[id_idx].defined_here {
                self.symbols[id_idx].is_extern_decl = true;
                self.symbols[id_idx].type_ = ty;
            }
            return Ok(());
        }
        if was_extern_only_decl {
            // C99 6.2.2p4 + 6.9.2p2: `extern T x;` after a
            // prior file-scope definition (tentative or
            // initialized) redeclares the same object; the
            // definition stands.
            if !self.symbols[id_idx].defined_here {
                self.symbols[id_idx].is_extern_decl = true;
            }
        } else {
            self.symbols[id_idx].is_extern_decl = false;
            // C99 6.9.2: a tentative definition's type may be completed
            // further on in the unit -- a tag defined later, or an enum
            // used before its definition, which the Microsoft targets type
            // `int` until then -- so its storage is sized, and an aggregate
            // left incomplete rejected, once the unit is parsed.
            let forward_enum = crate::badc_codegen::types::enum_id_of(ty).filter(|&id| {
                !crate::badc_codegen::types::is_pointer_ty(ty) && self.is_ms_forward_enum(id)
            });
            if let Some(tag) = self.incomplete_aggregate_tag(ty).or(forward_enum) {
                self.pending_incomplete_objects
                    .push((id_idx, tag, signature_line));
            }
        }
        // Deferred-size array global: the dimension
        // comes from the initializer and storage is
        // reserved after parsing it. Disallow on TLS
        // globals -- the per-target rebase ordering
        // needs design work.
        if is_constexpr {
            self.constexpr_init += 1;
        }
        let init_result = if array_size == -1 {
            let initialized = self.lex.tk == Token::Assign;
            let r = self.define_deferred_size_array(
                id_idx,
                ty,
                decl_align,
                thread_local,
                extern_seen,
                was_tentative_glo,
                prior_array_size,
            );
            if r.is_ok() && initialized {
                self.complete_linked_bound(id_idx);
            }
            r
        } else {
            self.define_sized_object(
                id_idx,
                ty,
                array_size,
                decl_align,
                thread_local,
                was_tentative_glo,
                was_extern_only_decl,
            )
        };
        if is_constexpr {
            self.constexpr_init -= 1;
        }
        init_result
    }

    /// The section MSVC's segment pragmas give a definition that names none of
    /// its own: `alloc_text`'s or `code_seg`'s for a function, `const_seg`,
    /// `data_seg` or `bss_seg`'s for an object.
    pub(in crate::c5::compiler) fn place_by_segment_pragma(
        &mut self,
        id_idx: usize,
        kind: crate::c5::segment_pragma::SegKind,
    ) {
        use crate::c5::segment_pragma::SegKind;
        if self.symbols[id_idx].section_name.is_some() {
            return;
        }
        let segments = &self.lex.segments;
        let section = match kind {
            SegKind::Code => {
                (segments.alloc_text(&self.symbols[id_idx].name)).or_else(|| segments.section(kind))
            }
            _ => segments.section(kind),
        };
        self.symbols[id_idx].section_name = section.map(alloc::string::String::from);
    }

    /// C99 6.2.2: record the object, its source position and its linkage.
    /// `static` is sticky once any declaration of the name carries it.
    fn record_object_declaration(
        &mut self,
        id_idx: usize,
        name_at: Site,
        static_seen: bool,
        thread_local: bool,
        was_tentative_glo: bool,
    ) -> Result<(), C5Error> {
        self.symbols[id_idx].class = Token::Glo as i64;
        self.note_declaration_site(id_idx, name_at);
        if !was_tentative_glo {
            self.symbols[id_idx].is_thread_local = thread_local;
        }
        // C99 6.2.2 linkage on file-scope variables.
        // `static` is sticky once seen on any earlier
        // declaration of the same name; absent that,
        // the default is external linkage. `extern T x;`
        // is captured separately so an extern-only
        // declaration can be distinguished from a
        // tentative definition at link-unit assembly.
        if static_seen {
            self.symbols[id_idx].linkage = crate::badc_codegen::symbol::Linkage::Internal;
        } else if self.symbols[id_idx].linkage != crate::badc_codegen::symbol::Linkage::Internal {
            self.symbols[id_idx].linkage = crate::badc_codegen::symbol::Linkage::External;
        }
        self.apply_symbol_attributes(id_idx)?;
        Ok(())
    }

    /// `alias("target")` on an object declarator: the name is a second
    /// symbol at the target object's offset and reserves no storage of its
    /// own. Returns true when the declarator is fully bound here -- as an
    /// alias, or as a redeclaration of one (C99 6.9.2p2).
    fn bind_object_alias(&mut self, id_idx: usize, ty: i64) -> Result<bool, C5Error> {
        // `alias("target")` on an object declarator: the name
        // is an additional symbol at the target object's
        // offset. It reserves no storage of its own; the
        // regular data-symbol emission picks it up with the
        // shared offset.
        if let Some(target) = self.pending.attrs.alias.take() {
            let tgt = self
                .symbols
                .iter()
                .position(|s| s.name == target && s.class == Token::Glo as i64 && s.defined_here);
            // `has_initializer` marks the alias as carrying a
            // value: a later `= init` trips the duplicate-
            // definition check like any second initializer.
            let Some(tgt) = tgt else {
                // The target may be defined later in the unit.
                self.pending_aliases.push((id_idx, target, true));
                self.symbols[id_idx].class = Token::Glo as i64;
                self.symbols[id_idx].type_ = ty;
                self.symbols[id_idx].is_alias = true;
                self.symbols[id_idx].has_initializer = true;
                return Ok(true);
            };
            self.symbols[id_idx].class = Token::Glo as i64;
            self.symbols[id_idx].type_ = ty;
            self.symbols[id_idx].val = self.symbols[tgt].val;
            self.object_aliases.push((id_idx, tgt));
            self.symbols[id_idx].defined_here = true;
            self.symbols[id_idx].is_extern_decl = false;
            self.symbols[id_idx].is_alias = true;
            self.symbols[id_idx].has_initializer = true;
            return Ok(true);
        }
        // C99 6.9.2p2: a later no-initializer declaration redeclares the
        // alias-defined object. The alias owns no storage, so reserving any
        // for it would break the binding.
        Ok(self.symbols[id_idx].is_alias && self.lex.tk != Token::Assign)
    }

    /// C11 6.7.5: the object is placed at the strictest alignment its
    /// declarations request and its type requires. Returns the alignment
    /// its storage takes; a declaration that `defines` nothing places nothing.
    fn object_alignment(
        &mut self,
        id_idx: usize,
        ty: i64,
        base_type_align: i64,
        thread_local: bool,
        defines: bool,
    ) -> Result<usize, C5Error> {
        // C11 6.7.5: a requested alignment is honored on
        // file-scope objects -- the object writer aligns the
        // section to `Program::data_align` and the object's
        // offset within it via `align_data_to`. The attribute
        // requires a power of two (C11 6.7.5p3); anything past
        // the supported maximum is a diagnostic, never a silent
        // drop.
        let req_align = core::mem::take(&mut self.pending.attrs.align);
        let alignas_align = core::mem::take(&mut self.pending.attrs.alignas);
        if req_align > 8 && !(req_align as usize).is_power_of_two() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("requested alignment {req_align} is not a power of two"),
            ));
        }
        if req_align > crate::badc_codegen::target::MAX_STATIC_ALIGN as i64 {
            return Err(self.compile_err(
                Code::LIMIT,
                format!(
                    "requested alignment {req_align} exceeds the supported maximum of {}",
                    crate::badc_codegen::target::MAX_STATIC_ALIGN
                ),
            ));
        }
        // The object takes the wider of what the declarator asks for and what its
        // type requires: an `aligned(64)` member raises its whole aggregate, so
        // `struct S g;` needs a 64-aligned slot with no attribute in sight. A
        // typedef-carried `aligned(N)` raises it the same way; a pointer object
        // keeps pointer alignment.
        let type_align = if is_pointer_ty(ty) {
            0
        } else {
            base_type_align.max(0) as usize
        };
        self.check_alignas_not_weaker(ty, alignas_align)?;
        // A variable-level GNU `aligned(N)` sets the placement,
        // replacing what the type asks for; the type's
        // attribute-free alignment stays a floor. `_Alignas`
        // only raises.
        let gnu_set = req_align > alignas_align;
        let want_align = if gnu_set {
            core::cmp::max(req_align as usize, self.unattributed_align_of(ty))
        } else {
            core::cmp::max(
                core::cmp::max(req_align.max(0) as usize, self.align_of_type(ty)),
                type_align,
            )
        };
        // Declarations of one object combine to the strictest
        // alignment (C11 6.7.5, GNU attribute practice): an
        // attribute-free redeclaration must not lower the
        // recorded placement.
        self.symbols[id_idx].data_align = self.symbols[id_idx]
            .data_align
            .max(want_align.max(1) as i64);
        // Declared object alignment for `__alignof__` on the
        // name: a declarator attribute replaces a typedef-carried
        // value, else raises the natural alignment; the typedef
        // value alone stands as given (it may lower). Distinct
        // from the placement above, which never lowers.
        let obj_align = if req_align == 0 {
            type_align as i64
        } else if gnu_set || type_align > 0 {
            req_align
        } else {
            req_align.max(self.align_of_type(ty) as i64)
        };
        self.symbols[id_idx].type_align = self.symbols[id_idx].type_align.max(obj_align);
        let decl_align = want_align.max(1);
        if decl_align > 8 && defines {
            if thread_local {
                self.check_thread_local_align(want_align, self.lex.line)?;
            } else {
                self.note_static_align(want_align, self.lex.line);
                self.data_align = self.data_align.max(want_align);
            }
        }
        // Align the data cursor before any of the branches
        // below reserve storage, so a tentative or zero-init
        // definition starts on the object's boundary.
        if decl_align > 8 && !thread_local && defines {
            self.align_data_to(decl_align);
        }
        Ok(decl_align)
    }

    /// An ELF loader places each thread's block on the `PT_TLS` alignment,
    /// which the image carries from the objects; dyld and the Windows
    /// loader allocate the block from the heap, which places it on a
    /// 16-byte boundary and nothing wider. Reported at the declarator's
    /// `line`.
    pub(super) fn check_thread_local_align(
        &self,
        want_align: usize,
        line: usize,
    ) -> Result<(), C5Error> {
        use crate::badc_codegen::target::Target;
        let heap_block = matches!(self.target, Target::MacOSAarch64) || self.target.is_windows();
        if heap_block && want_align > 16 {
            return Err(self.compile_err_at(
                Code::LIMIT,
                line,
                format!(
                    "alignment {want_align} exceeds the 16-byte boundary the target's loader \
                     places a thread's `_Thread_local` block on"
                ),
            ));
        }
        Ok(())
    }

    /// C11 6.7.5p3: an alignment the loaded image cannot keep violates a constraint.
    /// The first is kept for the paths that write an image.
    pub(in crate::c5::compiler) fn note_static_align(&mut self, align: usize, line: usize) {
        let format = self.target.binary_format();
        let limit = self.static_align_limit();
        if align > limit && self.image_align_error.is_none() {
            let message = format!(
                "alignment {align} exceeds the {limit}-byte boundary a {} image keeps at load",
                format.name()
            );
            let error = self.with_echoes(self.compile_err_at(Code::LIMIT, line, message));
            self.image_align_error = error.into_diagnostics().pop();
        }
    }

    fn static_align_limit(&self) -> usize {
        self.target.binary_format().max_object_align()
    }

    /// A deferred-size array (`T xs[]`): the initializer supplies the
    /// element count, so the storage is reserved once it is parsed.
    #[allow(clippy::too_many_arguments)]
    fn define_deferred_size_array(
        &mut self,
        id_idx: usize,
        ty: i64,
        decl_align: usize,
        thread_local: bool,
        extern_seen: bool,
        was_tentative_glo: bool,
        prior_array_size: i64,
    ) -> Result<(), C5Error> {
        if self.lex.tk != Token::Assign {
            return self.declare_deferred_size_array(
                id_idx,
                ty,
                decl_align,
                thread_local,
                extern_seen,
                prior_array_size,
            );
        }
        let zig_from = self.zig_init_from();
        self.next()?;
        // A thread-local array is laid out in `.data` as a static one is,
        // its initializer's staging area, and moved to thread-local storage
        // once the initializer fixed its size.
        let reuse_tentative = was_tentative_glo && !thread_local;
        if self.is_traversable_aggregate_ty(ty) {
            self.define_deferred_struct_array(id_idx, ty, decl_align, reuse_tentative)?;
        } else {
            self.define_deferred_scalar_array(id_idx, ty, decl_align, reuse_tentative)?;
        }
        if let Some(from) = zig_from {
            let base = self.symbols[id_idx].val;
            self.zig_static_init(id_idx, ty, from, (base, false));
        }
        if thread_local {
            let obj_align = self.symbols[id_idx].data_align.max(1) as usize;
            let bytes = self.symbols[id_idx].reserved_data_bytes;
            let align = self.data_placement_align(ty, decl_align.max(obj_align), bytes, true);
            self.move_to_thread_local_storage(id_idx, align)?;
        }
        Ok(())
    }

    /// A deferred-size array of scalars: the initializer's element count
    /// sizes the storage, reserved once the list is parsed.
    fn define_deferred_scalar_array(
        &mut self,
        id_idx: usize,
        ty: i64,
        decl_align: usize,
        was_tentative_glo: bool,
    ) -> Result<(), C5Error> {
        let inner_dims = self.inner_dims_of(id_idx);
        self.pending.init_inner_dims = inner_dims.clone();
        let mut elements = self.collect_array_initializer(ty, self.elem_fn_type(id_idx))?;
        let final_size = Self::deferred_array_count(&mut elements, &inner_dims);
        self.symbols[id_idx].array_size = final_size;
        // `T xs[] = {}` resolves to zero elements; keep the
        // array-ness that the scalar `array_size == 0`
        // encoding would otherwise drop.
        self.symbols[id_idx].is_zero_len_array = final_size == 0;
        // Patch the deferred-outer placeholder in
        // `array_dims[0]` to the resolved row count.
        // Layout: total elements = outer * inner-dims-product,
        // so the outermost count is final_size /
        // product(dims[1..]).
        if let Some(first) = self.symbols[id_idx].array_dims.first().copied()
            && first == 0
        {
            let inner_product: i64 = self.symbols[id_idx].array_dims.iter().skip(1).product();
            if inner_product > 0 {
                self.symbols[id_idx].array_dims[0] = final_size / inner_product;
            }
        }
        let aligned = (self.size_of_type(ty) as i64) * final_size;
        // C99 6.9.2: a prior tentative definition already
        // reserved storage; reuse it so references emitted
        // before this definition observe the initialized object,
        // not the tentative's separate zero copy. A
        // deferred-size tentative (`T x[];`) reserves one
        // element, so a larger initializer takes fresh storage
        // and records the move for rebasing.
        let obj_align = self.symbols[id_idx].data_align.max(1);
        let off = if was_tentative_glo
            && aligned <= self.symbols[id_idx].reserved_data_bytes
            && self.symbols[id_idx].val % obj_align == 0
            && !crate::badc_codegen::layout::in_zero_region(self.symbols[id_idx].val)
        {
            self.symbols[id_idx].val
        } else {
            let want = decl_align.max(obj_align as usize);
            let align = self.data_placement_align(ty, want, aligned, true);
            let fresh = self.reserve_data_bytes(DataStore::Static, align, aligned as usize);
            self.note_global_relocated(id_idx, was_tentative_glo, fresh);
            self.symbols[id_idx].reserved_data_bytes = aligned;
            fresh
        };
        self.symbols[id_idx].val = off;
        self.reserve_zero_length_array_slot(id_idx);
        self.write_array_init_into_data(off, ty, &elements)?;
        self.symbols[id_idx].has_initializer = true;
        self.symbols[id_idx].defined_here = true;
        Ok(())
    }

    /// The same array without an initializer: `extern T x[];` declares it
    /// elsewhere, and a bare `T x[];` is a tentative definition an
    /// end-of-unit completion sizes at one element (C99 6.9.2p2), reserved
    /// in the image its storage duration names.
    fn declare_deferred_size_array(
        &mut self,
        id_idx: usize,
        ty: i64,
        decl_align: usize,
        thread_local: bool,
        extern_seen: bool,
        prior_array_size: i64,
    ) -> Result<(), C5Error> {
        // `extern T x[];` declares an array
        // whose definition (with its actual
        // size) lives in another TU. Mark
        // the symbol as undefined-here and
        // let the link step resolve the
        // address against the defining TU's
        // storage.
        if extern_seen {
            // C99 6.2.2p4: after a prior definition,
            // `extern T x[];` is a redeclaration of
            // the same object -- the definition and
            // its dimension stand.
            if self.symbols[id_idx].defined_here {
                self.symbols[id_idx].array_size = prior_array_size;
            } else {
                self.symbols[id_idx].is_extern_decl = true;
                self.symbols[id_idx].defined_here = false;
            }
            return Ok(());
        }
        // C99 6.9.2p2: a file-scope `T x[];` with no
        // `extern` and no initializer is a tentative
        // definition, and an array type left incomplete
        // at the end of the unit is completed to one
        // element. A GNU `T x[0]` is complete already and
        // holds no elements, so it keeps the zero count.
        let zero_len = self.symbols[id_idx].is_zero_len_array;
        let count = if zero_len { 0 } else { 1 };
        self.symbols[id_idx].array_size = count;
        self.symbols[id_idx].is_zero_len_array = zero_len;
        if !zero_len {
            self.provisional_bounds.insert(id_idx);
        }
        if let Some(first) = self.symbols[id_idx].array_dims.first_mut() {
            *first = count;
        }
        let aligned = (self.size_of_type(ty) as i64).max(1);
        let align = self.data_placement_align(ty, decl_align, aligned, true);
        let store = if thread_local {
            DataStore::ThreadLocal
        } else {
            DataStore::Static
        };
        let off = self.reserve_data_bytes(store, align, aligned as usize);
        self.symbols[id_idx].val = off;
        self.symbols[id_idx].reserved_data_bytes = aligned;
        self.symbols[id_idx].defined_here = true;
        Ok(())
    }

    /// `struct T xs[] = { ... }`: pre-scan the brace list for the element
    /// count so every element is reserved contiguously before a string
    /// literal inside one appends to the data segment.
    fn define_deferred_struct_array(
        &mut self,
        id_idx: usize,
        ty: i64,
        decl_align: usize,
        was_tentative_glo: bool,
    ) -> Result<(), C5Error> {
        // `struct T xs[] = { {...}, {...}, ... };`
        // Pre-scan the source to count elements so
        // every element's storage is pre-reserved
        // contiguously *before* any string literal
        // inside an element gets appended to
        // `self.data` and pushes subsequent
        // elements to a non-contiguous offset.
        let elem_size = self.size_of_type(ty);
        if self.lex.tk != '{' {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "array initializer must start with `{`",
            ));
        }
        // Rows below the outer (deferred) dimension: `T xs[][M]`.
        let inner_dims = self.inner_dims_of(id_idx);
        let inner_dim = inner_dims.iter().product::<i64>().max(1);
        let rows = self.struct_array_init_rows(ty, &inner_dims)?;
        // C99 6.9.2: a prior tentative definition already
        // reserved storage; reuse it so references emitted
        // before this definition -- which baked in the
        // tentative's offset -- observe the initialized
        // object, not the tentative's separate zero copy.
        // A deferred-size tentative (`T x[];`) reserves one
        // element, so a larger initializer takes fresh
        // storage and records the move for rebasing.
        let needed = rows * inner_dim * elem_size as i64;
        let obj_align = self.symbols[id_idx].data_align.max(1);
        let off = if was_tentative_glo
            && needed <= self.symbols[id_idx].reserved_data_bytes
            && self.symbols[id_idx].val % obj_align == 0
            && !crate::badc_codegen::layout::in_zero_region(self.symbols[id_idx].val)
        {
            self.symbols[id_idx].val
        } else {
            let want = decl_align.max(obj_align as usize);
            self.align_data_to(self.data_placement_align(ty, want, needed, true));
            let fresh = self.data.len() as i64;
            self.note_global_relocated(id_idx, was_tentative_glo, fresh);
            self.symbols[id_idx].reserved_data_bytes = needed;
            for _ in 0..needed {
                self.data.push(0);
            }
            fresh
        };
        self.symbols[id_idx].val = off;
        // Reserved before the walk consumes `{`: lexing the first element
        // token may append a string literal's bytes, whose parser-added NUL
        // must land right after them.
        let mut dims = alloc::vec![rows];
        dims.extend_from_slice(&inner_dims);
        self.collect_struct_array_data(ty, off, &dims)?;
        let total = rows * inner_dim;
        self.symbols[id_idx].array_size = total;
        if let Some(first) = self.symbols[id_idx].array_dims.first_mut()
            && *first == 0
        {
            *first = rows;
        }
        // `struct T xs[] = {}` resolves to zero elements.
        // Keep the array-ness (the `array_size == 0`
        // scalar encoding would otherwise lose it).
        self.symbols[id_idx].is_zero_len_array = total == 0;
        self.reserve_zero_length_array_slot(id_idx);
        self.symbols[id_idx].has_initializer = true;
        self.symbols[id_idx].defined_here = true;
        Ok(())
    }

    /// Bytes a static-storage object of `ty` (`array_size` elements when
    /// positive) reserves: its size, and one byte for a zero-sized object
    /// (an empty struct, GNU) so no two objects share a start offset.
    pub(in crate::c5::compiler) fn object_storage_bytes(&self, ty: i64, array_size: i64) -> i64 {
        let elem = self.size_of_type(ty) as i64;
        (elem * array_size.max(1)).max(1)
    }

    /// An object of known size: reserve or reuse its storage, then take the
    /// initializer that fills it.
    #[allow(clippy::too_many_arguments)]
    fn define_sized_object(
        &mut self,
        id_idx: usize,
        ty: i64,
        array_size: i64,
        decl_align: usize,
        thread_local: bool,
        was_tentative_glo: bool,
        was_extern_only_decl: bool,
    ) -> Result<(), C5Error> {
        let mut bytes = self.object_storage_bytes(ty, array_size);
        // A flexible array member initialized via `.<fam> =
        // {...}` needs its element bytes reserved now, before
        // the field fill appends string literals into that
        // trailing region (they would collide with the
        // member's data). Only the defining `= {` form
        // reserves extra; a bare / tentative declaration keeps
        // the fixed size.
        let fam_tail = self.flexible_array_init_tail_bytes(ty)?;
        if fam_tail > 0 {
            self.symbols[id_idx].fam_init_bytes = fam_tail;
            bytes += fam_tail;
        }
        // C99 6.9.2: `extern T x;` is no tentative definition. Storage is still
        // reserved so the single-unit compile can write through the name; a
        // multi-unit build references the defining unit's bytes instead, leaving
        // this slot as the fallback.
        // C99 6.9.2: the definition writes into the storage the tentative
        // definition reserved, and a redundant `T x;` after a definition is a
        // redeclaration of the same object, so neither takes fresh zeroed bytes.
        // A second initializer already failed the duplicate-definition check.
        let obj_align = self.symbols[id_idx].data_align.max(1);
        let reuse_eligible = was_tentative_glo
            || (self.symbols[id_idx].defined_here && self.lex.tk != Token::Assign);
        // Prior storage is reusable only when it sits on the
        // object's (merged) alignment and spans every byte the
        // object now needs -- a tentative definition reserves
        // `sizeof`, which a flexible array member's initializer
        // outgrows. Otherwise the object moves to a fresh slot
        // below, as the deferred-size array paths do, and the
        // references already emitted are rebased onto it.
        // A zero-region slot serves only an object that still takes the
        // region: an initializer, `const` or a section puts it in `.data`.
        let prior_zero = crate::badc_codegen::layout::in_zero_region(self.symbols[id_idx].val);
        let reuse_prior_storage = reuse_eligible
            && self.symbols[id_idx].val % obj_align == 0
            && bytes <= self.symbols[id_idx].reserved_data_bytes
            && !(prior_zero && !self.takes_zero_region(id_idx, ty));
        // `extern _Thread_local T x;` (no initializer) is a
        // pure reference, not a definition: it must not
        // reserve TLS storage. The defining unit owns the
        // slot; the access resolves by symbol against the
        // merged TLS block at link time. A local slot here
        // would add a phantom per-unit copy (one TLS block
        // per object), breaking the shared-state semantics
        // and the multi-object link.
        let want = decl_align.max(obj_align as usize);
        let align = self.data_placement_align(ty, want, bytes, array_size > 0);
        // Nor does an `extern` object aligned past the image's limit; it binds to a definition.
        let extern_tls_ref = was_extern_only_decl
            && (thread_local
                || (!self.symbols[id_idx].defined_here && align > self.static_align_limit()));
        if !extern_tls_ref && !reuse_prior_storage {
            self.check_static_storage(bytes)?;
        }
        let var_offset = if extern_tls_ref {
            self.symbols[id_idx].is_extern_decl = true;
            self.symbols[id_idx].defined_here = false;
            0
        } else if reuse_prior_storage {
            self.symbols[id_idx].val
        } else if thread_local {
            let off = match self.lex.tk == Token::Assign {
                true => self.reserve_data_bytes(DataStore::ThreadLocal, align, bytes as usize),
                false => self.reserve_thread_local_zero_bytes(align, bytes as usize),
            };
            self.symbols[id_idx].val = off;
            self.symbols[id_idx].reserved_data_bytes = bytes;
            off
        } else {
            let off = match self.takes_zero_region(id_idx, ty) {
                true => self.reserve_zero_bytes(align, bytes as usize),
                false => self.reserve_data_bytes(DataStore::Static, align, bytes as usize),
            };
            // The fallback slot of an `extern` declaration is an object of its
            // own, which the image drops when the declaration binds elsewhere.
            if was_extern_only_decl
                && !self.symbols[id_idx].defined_here
                && !crate::badc_codegen::layout::in_zero_region(off)
            {
                self.data_object_starts.push(off);
            }
            self.note_global_relocated(id_idx, reuse_eligible, off);
            let prior = (
                self.symbols[id_idx].val,
                self.symbols[id_idx].reserved_data_bytes,
            );
            self.symbols[id_idx].val = off;
            self.symbols[id_idx].reserved_data_bytes = bytes;
            // A move off a misaligned slot keeps the bytes a
            // prior defining declaration wrote there. A zero-region slot
            // takes none: the object has no initializer.
            if reuse_eligible
                && prior.1 > 0
                && !prior_zero
                && !crate::badc_codegen::layout::in_zero_region(off)
            {
                let n = prior.1.min(bytes) as usize;
                for k in 0..n {
                    self.data[off as usize + k] = self.data[prior.0 as usize + k];
                }
            }
            off
        };
        if !extern_tls_ref {
            self.symbols[id_idx].defined_here = true;
        }

        // The storage is already zeroed, so each form below fills only what the
        // initializer names.
        if self.lex.tk == Token::Assign {
            self.parse_object_initializer(id_idx, ty, array_size, var_offset, thread_local)?;
        }
        Ok(())
    }

    /// The initializer of a file-scope object: a brace list for an array or
    /// an aggregate, else the restricted constant-expression form (C99
    /// 6.7.8p4). The storage at `slot`, in `.data` or in the thread-local
    /// template, is already reserved and zeroed.
    fn parse_object_initializer(
        &mut self,
        id_idx: usize,
        ty: i64,
        array_size: i64,
        slot: i64,
        thread_local: bool,
    ) -> Result<(), C5Error> {
        // A thread-local aggregate's image is staged in `.data`, which the
        // aggregate walk writes, and moved into its thread-local slot. The
        // staging area is reserved before the lexer moves on: a string
        // literal it lexes is staged in `.data` too.
        let staged = thread_local && (array_size > 0 || self.is_traversable_aggregate_ty(ty));
        let bytes = self.symbols[id_idx].reserved_data_bytes as usize;
        let var_offset = if staged {
            self.reserve_data_bytes(DataStore::Static, 8, bytes)
        } else {
            slot
        };
        let zig_from = self.zig_init_from();
        self.next()?;
        // C99 6.5.2.5: `static T g = (T){ ... }` initializes the aggregate from a
        // compound literal of its own type; dropping the redundant cast leaves the
        // brace list below. A scalar object keeps it -- `T *p = (T[]){ ... }` and
        // `int x = (int){ v }` are the constant evaluator's, which needs the type.
        if array_size > 0 || self.is_traversable_aggregate_ty(ty) {
            self.skip_opt_compound_literal_cast()?;
        }
        // The two array branches below finish at the
        // literal's `}`; the grouping parens the strip
        // left behind close after it.
        let array_cl_parens = if array_size > 0 {
            core::mem::take(&mut self.pending.compound_lit_close_parens)
        } else {
            0
        };
        if array_size > 0 && self.is_traversable_aggregate_ty(ty) {
            // Known-size struct array: the shared
            // struct-array walker fills the brace list
            // into the pre-allocated slot (designators
            // at every level, positional resume at the
            // designated rank, C99 6.7.8p17); missing
            // trailing entries stay zero-init.
            let inner_dims = self.inner_dims_of(id_idx);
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
            for _ in 0..array_cl_parens {
                self.accept(')')?;
            }
        } else if array_size > 0 {
            self.pending.init_inner_dims = self.inner_dims_of(id_idx);
            self.pending.init_target_array_size = array_size;
            let elements = self.collect_array_initializer(ty, self.elem_fn_type(id_idx))?;
            if elements.len() > array_size as usize {
                return Err(self.compile_err(
                    Code::INVALID_INITIALIZER,
                    format!(
                        "too many initializers for array `{}` ({} > {})",
                        self.symbols[id_idx].name,
                        elements.len(),
                        array_size
                    ),
                ));
            }
            self.write_array_init_into_data(var_offset, ty, &elements)?;
            for _ in 0..array_cl_parens {
                self.accept(')')?;
            }
        } else if self.is_traversable_aggregate_ty(ty) {
            let sid = struct_id_of(ty);
            // A parenthesized compound literal `((T){...})`
            // left grouping parens for the brace list to
            // close (C99 6.5.2.5).
            let cl_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            self.collect_struct_initializer(sid, var_offset)?;
            for _ in 0..cl_parens {
                self.accept(')')?;
            }
        } else {
            let cl_parens = core::mem::take(&mut self.pending.compound_lit_close_parens);
            let target_fn = self.object_fn_type(id_idx);
            self.parse_global_initializer(ty, var_offset, thread_local, &target_fn)?;
            for _ in 0..cl_parens {
                self.accept(')')?;
            }
        }
        if let Some(from) = zig_from {
            self.zig_static_init(id_idx, ty, from, (var_offset, thread_local && !staged));
        }
        if staged {
            self.move_staged_image(var_offset as usize, bytes, slot as usize)?;
        }
        self.symbols[id_idx].has_initializer = true;
        Ok(())
    }
}
