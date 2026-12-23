//! File-scope declarations.
//!
//! [`Compiler::run_compile`] is the outer loop of the parser: each
//! iteration takes one top-level item -- a `_Static_assert`, a file-scope
//! `asm`, or a declaration -- and the declaration path parses the
//! specifiers through the shared `decl_base`, then binds each declarator
//! as a typedef, a function or an object.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::token::Token;
use super::Compiler;
use super::decl_base;
use super::initializer::DataStore;
use super::redeclaration::{DeclaredType, Definition, LinkClaim, Params, Spelled};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::diag::Site;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    is_pointer_ty, is_struct_ty, is_struct_value_ty, is_void_ty, remove_ptr_level, strip_unsigned,
    struct_id_of, struct_ptr_depth,
};

/// The declaration specifiers a file-scope declarator list shares: the base
/// type and its spelling, the storage classes, and the carriers a typedef
/// base contributes to every declarator of the list.
struct FileScopeDecl {
    bt: i64,
    is_typedef: bool,
    static_seen: bool,
    extern_seen: bool,
    thread_local: bool,
    is_constexpr: bool,
    implicit_int: bool,
    base_spelling: crate::badc_codegen::symbol::DeclSpelling,
    /// The base type named an enum tag that had no definition yet.
    base_enum_tag: Option<u32>,
    base_type_align: i64,
    base_fn_ptr_indirection: Option<i64>,
    base_fn_ptr_ret_indirection: i64,
    base_is_function_type: bool,
    base_fn_type: Option<crate::badc_codegen::symbol::FnType>,
    /// The base type spelled `void`: a declarator that derives nothing from
    /// it is bare `void` (C99 6.7.5.3p10).
    base_was_void: bool,
    /// The attributes and function specifiers among the specifiers, which
    /// each declarator starts from.
    spec_attrs: super::DeclAttrs,
}

/// What one file-scope declarator supplied: the bound symbol, the type its
/// derivations produced, and the carriers the binding paths read.
struct DeclaratorBinding {
    id_idx: usize,
    ty: i64,
    array_size: i64,
    prior_array_size: i64,
    signature_at: Site,
    /// Where the declarator's name is.
    name_at: Site,
    declarator_is_bare_void: bool,
    fn_ptr_indirection: i64,
    fn_ptr_ret_indirection: i64,
    bare_function_type: bool,
    declarator_transparent: bool,
    /// The calling convention a bare function type's typedef names.
    base_conv: Option<crate::badc_codegen::target::CallConv>,
}

/// What the symbol table held for this name before the declarator bound it.
/// C99 6.2.7 composes the declarations of one entity, and 6.9.2 makes a
/// file-scope declaration with no initializer a tentative definition.
struct PriorDecl {
    was_sys: bool,
    was_tentative_glo: bool,
    prior_params: crate::badc_codegen::symbol::FnParams,
}

impl Compiler {
    /// Size of a deferred-size array (`T xs[] = { ... }`) that may use
    /// array designators (`[N] = ...`, GNU `[lo ... hi] = ...`). C99
    /// 6.7.8p22: the size is one greater than the largest index
    /// initialized, whether reached positionally or by a designator. The
    /// positional group count (`fallback`) misses a designator that jumps
    /// past it, so peek the element list -- evaluating each `[expr]`
    /// designator -- and track the running index the same way the fill
    /// loop does. `inner_span` > 1 makes a run of that many unbraced
    /// values count as one entry (a flat row of a multi-dimensional
    /// array); pass 1 to count every value. Snapshot-restored, with any
    /// data / PC the constant-fold touched rewound, so the real fill
    /// re-parses from a clean state. `string_rows` is a row a string fills.
    pub(super) fn designated_array_count(
        &mut self,
        fallback: i64,
        inner_span: i64,
        string_rows: Option<(i64, i64)>,
    ) -> Result<i64, C5Error> {
        let snap = self.mark_parse();
        let result = self.designated_array_count_inner(fallback, inner_span, string_rows);
        self.rewind_parse(snap);
        // A non-constant designator (invalid, or a shape this peek can't
        // fold) falls back to the positional count; the real fill re-parses
        // and reports any genuine error.
        Ok(result.unwrap_or(fallback))
    }

    fn designated_array_count_inner(
        &mut self,
        fallback: i64,
        inner_span: i64,
        string_rows: Option<(i64, i64)>,
    ) -> Result<i64, C5Error> {
        self.next()?; // consume `{`
        let mut i: i64 = 0;
        let mut max_count = fallback;
        while self.lex.tk != '}' && self.lex.tk != 0 {
            if self.lex.tk == Token::Brak {
                self.next()?;
                i = self.parse_constant_int_folding_const_objects()?;
                // GNU `[lo ... hi]`: the entry ends at the range high.
                if self.lex.tk == Token::Ellipsis {
                    self.next()?;
                    i = i.max(self.parse_constant_int_folding_const_objects()?);
                }
                if self.lex.tk == ']' {
                    self.next()?;
                }
                if self.lex.tk == Token::Assign {
                    self.next()?;
                }
            }
            if inner_span > 1 && self.lex.tk != '{' {
                // A flat run of up to `inner_span` leaves fills one row,
                // matching the runtime fill's brace-elision absorption.
                let mut used: i64 = 0;
                loop {
                    used += match string_rows {
                        Some((t, len))
                            if used % len == 0 && self.take_string_init(t)?.is_some() =>
                        {
                            len
                        }
                        _ => {
                            self.skip_init_element_value()?;
                            1
                        }
                    };
                    if used >= inner_span || self.lex.tk != ',' {
                        break;
                    }
                    self.next()?;
                    if self.lex.tk == '}' {
                        break;
                    }
                }
            } else {
                self.skip_init_element_value()?;
            }
            if i + 1 > max_count {
                max_count = i + 1;
            }
            i += 1;
            if self.lex.tk == ',' {
                self.next()?;
            }
        }
        Ok(max_count)
    }

    /// Record that a file-scope object moved off the storage its tentative
    /// definition reserved. C99 6.9.2 makes every declaration denote one
    /// object, so the old placement is kept for the finalize-time rebase of
    /// references that already baked it in.
    fn note_global_relocated(&mut self, id_idx: usize, was_tentative: bool, fresh: i64) {
        let s = &mut self.symbols[id_idx];
        if was_tentative && s.reserved_data_bytes > 0 && s.val != fresh {
            s.relocated_from.push((s.val, s.reserved_data_bytes));
        }
    }

    /// Advance past one initializer element's value to the next top-level `,`
    /// or the closing `}`, tracking bracket depth so a comma nested inside a
    /// brace / paren / bracket group does not end the element early.
    pub(super) fn skip_init_element_value(&mut self) -> Result<(), C5Error> {
        let mut depth: i32 = 0;
        while self.lex.tk != 0 {
            if depth == 0 && (self.lex.tk == ',' || self.lex.tk == '}') {
                break;
            }
            if self.lex.tk == '{' || self.lex.tk == '(' || self.lex.tk == Token::Brak {
                depth += 1;
            } else if self.lex.tk == '}' || self.lex.tk == ')' || self.lex.tk == ']' {
                depth -= 1;
            }
            self.next()?;
        }
        Ok(())
    }

    /// `asm("...");` at file scope. The template goes through the same
    /// head parse as a function-body `asm` statement, then through the
    /// section-directive engine: section blocks of data directives are
    /// recorded for the object writers (references to C symbols become
    /// relocations by name). Operands, clobbers, `goto`, and
    /// instructions outside a named section are rejected.
    /// TODO: top-level instruction emission.
    fn parse_file_scope_asm(&mut self) -> Result<(), C5Error> {
        let line = self.lex.line;
        let (template, tstart, is_goto, _) = self.parse_asm_head()?;
        self.truncate_data(tstart);
        if is_goto {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "`asm goto` is not supported at file scope",
            ));
        }
        if self.lex.tk == ':' {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                "inline asm operands are not supported at file scope",
            ));
        }
        self.consume(b')', "`)` expected after inline asm")?;
        self.consume(b';', "`;` expected after file-scope `asm`")?;
        let text = core::str::from_utf8(&template).map_err(|_| {
            self.compile_err(
                Code::ASM_SYNTAX,
                "file-scope asm template is not valid UTF-8",
            )
        })?;
        let (warnings, error) = match self.ingest_file_scope_asm(text, true) {
            Ok(warnings) => (warnings, None),
            Err(rows) => {
                let error = self.compile_err_at(Code::ASSEMBLER, line, String::from(rows.clone()));
                (rows.0, Some(error))
            }
        };
        // The template's lines are not the source's: each warning is at the
        // statement's.
        for w in warnings.into_iter().filter(|w| !w.is_error()) {
            self.warn_at(w.code, Site::line(line), w.text);
        }
        error.map_or(Ok(()), Err)
    }

    /// Record a `.set` alias of the unit, a later assignment to the same name
    /// winning.
    fn set_alias(sets: &mut Vec<(String, String, i64)>, name: &str, target: &str, addend: i64) {
        let e = (String::from(name), String::from(target), addend);
        match sets.iter_mut().find(|(n, _, _)| n == name) {
            Some(slot) => *slot = e,
            None => sets.push(e),
        }
    }

    /// Run one assembly source unit through the section-directive engine and
    /// record it for the object writers. `globl_shortcut` routes a stream of
    /// nothing but `.globl` at C symbols, which only a translation unit has.
    ///
    /// Shared by the file-scope `asm("...")` parse and the assembler driver so
    /// both accept the same constructs and reject the rest identically,
    /// every bad statement at its line of `text`.
    pub(super) fn ingest_file_scope_asm(
        &mut self,
        text: &str,
        globl_shortcut: bool,
    ) -> Result<Vec<crate::badc_codegen::asm::AsmError>, crate::badc_codegen::asm::AsmErrors> {
        if !cfg!(feature = "assembler") {
            return Err(crate::badc_codegen::asm::NO_ASSEMBLER.into());
        }
        if self.target.is_wasm() {
            if text.trim().is_empty() {
                return Ok(Vec::new());
            }
            return Err(crate::badc_codegen::asm::AsmErrors::at(
                0,
                alloc::string::String::from(
                    "file-scope inline assembly is not supported for WebAssembly",
                ),
            ));
        }
        use crate::badc_codegen::asm::{AsmError, AsmErrors, AsmSectionItem};
        // Comment stripping, assembler macro expansion, and the per-definition
        // rename of redefined numeric labels, once; the stored text is the
        // prepared form so the codegen materialization sees the same
        // statements the validation below does.
        let aarch64 = self.target.is_aarch64();
        let comments = if aarch64 {
            crate::badc_codegen::asm::AsmComments::A64
        } else {
            crate::badc_codegen::asm::AsmComments::X86
        };
        let crate::badc_codegen::asm::AsmPrepared {
            text: prepared,
            origin,
            mut errors,
        } = crate::badc_codegen::asm::prepare_file_asm_text(text, comments);
        let text = prepared.as_str();
        // The unit-level names below leave the assembler for the C symbols.
        let format = self.target.binary_format();
        let sym = |n: &str| crate::badc_codegen::asm::asm_symbol_name(format, n).into_owned();
        // Errors at lines of the prepared text.
        let mut later = Vec::new();
        // The stream outside pushed sections is either linkage directives only
        // (`.globl name`, applied to a C symbol) or a trampoline body (labels +
        // instructions in the default `.text` section). The first routes through
        // `.globl` collection; the second is assembled as a `.text` section.
        // The probe runs the function-scope extractor, which rejects forms
        // only the file-scope one accepts (`.text` switches, `.subsection`),
        // so its error falls through to the file-scope parse.
        let dialect = crate::badc_codegen::asm::AsmDialect::of(aarch64, format);
        let mut blocks = match crate::badc_codegen::asm::extract_asm_sections(text, dialect) {
            Ok(Some(ex)) if globl_shortcut && ex.is_linkage_only() => {
                for name in ex.globl_names() {
                    self.pending_asm_globl.push(sym(name));
                }
                ex.blocks
            }
            _ => crate::badc_codegen::asm::extract_file_scope_asm_sections_noting(
                text, dialect, &mut later,
            ),
        };
        for b in &blocks {
            for li in &b.items {
                match &li.item {
                    AsmSectionItem::Data { values, .. }
                        if values.iter().any(|v| {
                            matches!(
                                v,
                                crate::badc_codegen::asm::AsmSectionValue::OperandConst(_)
                            )
                        }) =>
                    {
                        later.push(AsmError::at(
                            li.line,
                            String::from(
                                "operand reference in file-scope asm (no operands at file scope)",
                            ),
                        ));
                    }
                    // Unit-level symbol directives: `.weak name` binds the
                    // symbol weak wherever it is defined; `.set name, target`
                    // is an object-level alias emitted at the target's
                    // definition.
                    AsmSectionItem::Weak(name) => {
                        let name = sym(name);
                        if self.asm_bound_names[0].insert(name.clone()) {
                            self.asm_weak_names.push(name);
                        }
                    }
                    AsmSectionItem::Global(name) => {
                        let name = sym(name);
                        if self.asm_bound_names[1].insert(name.clone()) {
                            self.asm_global_names.push(name);
                        }
                    }
                    AsmSectionItem::Visibility { name, vis } => {
                        let name = sym(name);
                        match self.asm_visibility.iter_mut().find(|(n, _)| *n == name) {
                            Some(e) => e.1 = *vis,
                            None => self.asm_visibility.push((name, *vis)),
                        }
                    }
                    AsmSectionItem::VariantPcs(name) => {
                        if format != crate::badc_codegen::target::BinaryFormat::Elf {
                            later.push(AsmError::at(
                                li.line,
                                String::from("`.variant_pcs` marks an ELF symbol"),
                            ));
                        }
                        let name = sym(name);
                        if !self.asm_variant_pcs.contains(&name) {
                            self.asm_variant_pcs.push(name);
                        }
                    }
                    AsmSectionItem::File(name) => {
                        self.asm_file_names.push(name.clone());
                    }
                    AsmSectionItem::Ident(s) => {
                        self.asm_idents.push(s.clone());
                    }
                    AsmSectionItem::SymSet { name, target } => {
                        Self::set_alias(&mut self.asm_sym_sets, &sym(name), &sym(target), 0);
                    }
                    // `.set name, sym + k` names the same alias at an offset.
                    // A target this unit's layout places defines the name as
                    // a label of the owning section instead; the object
                    // writer drops the alias record there.
                    AsmSectionItem::SetExpr { name, expr } => {
                        if let Some((target, addend)) =
                            crate::badc_codegen::asm::asm_sym_offset_expr(expr)
                        {
                            let (name, target) = (sym(name), sym(target));
                            Self::set_alias(&mut self.asm_sym_sets, &name, &target, addend);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Assemble the section's instructions and materialize into the unit's
        // validation sink now so directive and encoding errors are diagnosed at
        // the source line; the codegen re-materializes into the object's
        // sections under the emit target's conventions. The sink spans the unit
        // so a template resolves the labels its predecessors defined, matching
        // the codegen materialization, which shares one sink per unit.
        match crate::badc_codegen::encode_file_asm_section_code(
            &mut blocks,
            self.target,
            self.elf_class,
        ) {
            Ok(warnings) => later.extend(warnings),
            Err(e) => later.extend(e.0),
        }
        // The layout reads every statement's size: it needs all of them.
        if !errors.iter().any(|(_, e)| e.is_error())
            && !later.iter().any(AsmError::is_error)
            && let Err(e) = crate::badc_codegen::asm::materialize_asm_sections(
                &blocks,
                &crate::badc_codegen::asm::AsmOperandResolver::NONE,
                &|_| None,
                &|_| None,
                aarch64,
                &mut self.asm_validate_sink,
            )
        {
            later.extend(e.0);
        }
        later.append(&mut self.asm_validate_sink.warnings);
        // In source statement order; an expansion error first on a tie.
        for mut e in later {
            let read = e.line.checked_sub(1).unwrap_or(u32::MAX);
            origin.place(&mut e);
            errors.push((read, e));
        }
        errors.sort_by_key(|&(read, _)| read);
        let warnings = AsmErrors::split(errors.into_iter().map(|(_, e)| e).collect())?;
        self.file_asm.push(prepared);
        Ok(warnings)
    }

    /// [`Program::asm_definitions`](crate::badc_codegen::program::Program::asm_definitions)
    /// from what the file-scope asm laid out. A symbol-valued `.set` is an
    /// alias of [`Program::function_aliases`](crate::badc_codegen::program::Program::function_aliases).
    pub(super) fn file_scope_asm_definitions(&self) -> BTreeMap<String, bool> {
        use crate::badc_codegen::asm::AsmSymValue;
        let format = self.target.binary_format();
        let sym = |n: &str| crate::badc_codegen::asm::asm_symbol_name(format, n).into_owned();
        let sink = &self.asm_validate_sink;
        let labels = (sink.sections.all().iter()).flat_map(|s| &s.labels);
        let mut defined: BTreeMap<String, bool> = labels.map(|l| (sym(&l.name), false)).collect();
        for d in &sink.sym_decls {
            if d.common.is_some() {
                defined.entry(sym(&d.name)).or_insert(true);
            } else if let Some(AsmSymValue::Abs(_)) = d.value {
                defined.entry(sym(&d.name)).or_insert(false);
            }
        }
        defined
    }

    /// Whether the declared object is itself `const` (C99 6.7.3): as spelled,
    /// or through its type's own qualifier, which a pointer typedef carries.
    pub(super) fn declared_object_is_const(&self, ty: i64) -> bool {
        self.pending.declarator_outer_const
            || (self.pending.base_is_const && !crate::badc_codegen::types::is_pointer_ty(ty))
            || crate::badc_codegen::types::is_const_object_ty(ty)
    }

    /// Clear the state one file-scope declaration owns: the `const` and
    /// spelling carriers, the attributes and the function specifiers.
    fn reset_file_scope_decl_state(&mut self) {
        self.pending.base_is_const = false;
        let _ = self.take_base_spelling();
        self.pending.attrs = super::DeclAttrs::default();
        self.pending.type_align = 0;
        self.pending.saw_register_storage = false;
        self.pending.auto_type_single_declarator = false;
    }

    pub(super) fn run_compile(&mut self) -> Result<(), C5Error> {
        self.next()?;
        while self.lex.tk != 0 {
            // C11 6.7.10 `_Static_assert(<expr>, "<msg>");` at
            // file scope -- consume the construct as a parse-time
            // assertion. Zero expression aborts compilation with
            // the message verbatim through the standard error path.
            if self.lex.tk == Token::StaticAssert {
                self.parse_static_assert()?;
                continue;
            }
            // `asm("...");` between declarations (C99 J.5.10 common
            // extension): the template's section data directives emit
            // into named sections of the object.
            if self.lex.tk == Token::Asm {
                self.parse_file_scope_asm()?;
                continue;
            }
            self.parse_file_scope_declaration()?;
            self.report_unprototyped_lists();
        }
        self.report_unprototyped_lists();
        self.complete_tentative_definitions()?;
        self.apply_pragma_weak()?;
        self.resolve_pending_aliases()?;
        self.place_object_aliases();
        // Before the asm `.globl` sweep: that directive is an explicit
        // request to export the name and outranks the inline model.
        self.resolve_inline_linkage();
        self.apply_default_visibility();
        self.resolve_file_scope_asm_globl();
        self.resolve_file_scope_asm_weak();
        self.unbind_aliases_of_weak_functions();
        self.reject_section_type_conflicts()?;
        self.warn_unused_static_functions();
        self.report_unresolved_intrinsic_pragmas();
        Ok(())
    }

    /// MSVC's C4163 for a `#pragma intrinsic` name that is neither a builtin
    /// nor a function one of badc's intrinsic headers declared in the unit.
    fn report_unresolved_intrinsic_pragmas(&mut self) {
        for (name, loc) in core::mem::take(&mut self.pp_unresolved_intrinsics) {
            let found = crate::c5::lexer::find_symbol(&self.symbols, &self.symbol_index, &name);
            let from_header = found.is_some_and(|i| {
                let s = &self.symbols[i];
                let file = self.source_files.get(s.binding.decl_file as usize);
                s.class == Token::Fun as i64
                    && file.is_some_and(|f| {
                        crate::c5::headers::intrinsic_header(f) && self.system_headers.contains(f)
                    })
            });
            if !from_header {
                let text = format!(
                    "`#pragma intrinsic({name})` names no builtin badc provides -- ignored"
                );
                self.sink.emit(
                    crate::c5::preprocessor::IGNORED_PRAGMA_INTRINSIC,
                    Some(loc),
                    text,
                );
            }
        }
    }

    /// GNU `section`: a named section holds code, writable data or read-only
    /// data, by the first definition placed in it; a later definition of
    /// another kind is a section type conflict, so no section of C
    /// definitions is both writable and executable. A `const` object a
    /// relocation writes is read-only only without `-fPIC`, which this unit
    /// does not know, so it conflicts with code alone.
    fn reject_section_type_conflicts(&self) -> Result<(), C5Error> {
        const CODE: u8 = 0;
        const READ_ONLY: u8 = 1;
        const WRITABLE: u8 = 2;
        const RELRO: u8 = 3;
        let relocated = |s: &crate::badc_codegen::symbol::Symbol| {
            let elems = s.array_size.max(1) as u64;
            let bytes = (s.reserved_data_bytes.max(0) as u64)
                .max(self.size_of_type(s.type_) as u64 * elems);
            let span = (s.val as u64)..(s.val as u64 + bytes);
            (self.data_relocs.iter().map(|r| r.data_offset))
                .chain(self.code_relocs.iter().map(|r| r.data_offset))
                .chain(self.extern_data_relocs.iter().map(|r| r.data_offset))
                .any(|off| span.contains(&off))
        };
        let mut placed: Vec<(usize, &str, u8)> = (0..self.symbols.len())
            .filter_map(|i| {
                let s = &self.symbols[i];
                let section = s.section_name.as_deref()?;
                let kind = if s.class == Token::Fun as i64 && s.defined_here {
                    CODE
                } else if s.class == Token::Glo as i64
                    && s.defined_here
                    && !s.is_alias
                    && !s.declares_no_storage()
                {
                    match (s.storage_is_const, s.is_thread_local || relocated(s)) {
                        (true, false) => READ_ONLY,
                        (true, true) => RELRO,
                        (false, _) => WRITABLE,
                    }
                } else {
                    return None;
                };
                Some((i, section, kind))
            })
            .collect();
        placed.sort_by_key(|&(i, ..)| {
            let b = &self.symbols[i].binding;
            (b.decl_file, b.decl_line, i)
        });
        let mut first: alloc::collections::BTreeMap<&str, (usize, u8)> = Default::default();
        for (i, section, kind) in placed {
            let &mut (j, k) = first.entry(section).or_insert((i, kind));
            let data = |k| k != CODE;
            if k != kind && !(data(k) && data(kind) && (k == RELRO || kind == RELRO)) {
                let (name, other) = (&self.symbols[i].name, &self.symbols[j].name);
                return Err(self.compile_err_at(
                    Code::INVALID_DECLARATION,
                    self.symbols[i].binding.decl_line,
                    format!(
                        "`{name}` causes a section type conflict with `{other}` in `{section}`"
                    ),
                ));
            }
        }
        Ok(())
    }

    /// One file-scope declaration: the declaration specifiers, then the
    /// comma-separated declarator list and the `;` that ends it.
    fn parse_file_scope_declaration(&mut self) -> Result<(), C5Error> {
        let mut storage = decl_base::DeclStorage::default();
        self.reset_file_scope_decl_state();
        let bt = self.parse_decl_specifiers(Some(&mut storage))?;
        if storage.is_constexpr {
            self.validate_constexpr_storage_classes(
                storage.is_extern,
                storage.is_thread_local,
                storage.is_typedef,
            )?;
        }
        let decl = FileScopeDecl {
            bt,
            is_typedef: storage.is_typedef,
            static_seen: storage.is_static,
            extern_seen: storage.is_extern,
            thread_local: storage.is_thread_local,
            is_constexpr: storage.is_constexpr,
            implicit_int: core::mem::take(&mut self.pending.base_implicit_int),
            base_spelling: self.take_base_spelling(),
            base_enum_tag: self.pending.base_enum_tag.take(),
            // A typedef-carried type alignment applies to every declarator;
            // an initializer's own type parses (casts, `sizeof`) reset the
            // pending carrier, so capture it once for the whole list.
            base_type_align: self.pending.type_align,
            // A function-pointer typedef base type contributes its lineage to
            // every declarator in the list (`fn_t a, b;`). Per-declarator
            // symbol creation consumes these pending fields, so they are
            // re-seeded from here each iteration; otherwise only the first
            // declarator keeps the lineage and a call through a later one
            // defaults its result type to int.
            base_fn_ptr_indirection: self.pending.fn_ptr_indirection,
            base_fn_ptr_ret_indirection: self.pending.fn_ptr_ret_indirection,
            base_is_function_type: self.pending.base_is_function_type,
            base_fn_type: self.pending.fn_ptr_type.clone(),
            base_was_void: self.pending.base_was_void,
            spec_attrs: self.pending.attrs.clone(),
        };
        let single_declarator = core::mem::take(&mut self.pending.auto_type_single_declarator);
        let mut declarator_count = 0usize;
        // C17 6.7p1 and 6.9.1p1: a declaration ends at `;`, a function
        // definition at its body's `}`.
        while self.lex.tk != ';' {
            if single_declarator && declarator_count > 0 {
                return Err(self.compile_err(
                    Code::SYNTAX,
                    "`__auto_type` declaration takes a single declarator",
                ));
            }
            declarator_count += 1;
            if self.parse_file_scope_declarator(&decl)? {
                break;
            }
            self.accept_declarator_separator()?;
        }
        self.next()?;
        Ok(())
    }

    /// One declarator of a file-scope declaration: the declarator itself,
    /// then the typedef, function or object binding it names. True for a
    /// function definition, which leaves its body's `}` current.
    fn parse_file_scope_declarator(&mut self, decl: &FileScopeDecl) -> Result<bool, C5Error> {
        let &FileScopeDecl {
            bt,
            is_typedef,
            static_seen,
            extern_seen,
            base_type_align,
            ..
        } = decl;

        self.pending.attrs = decl.spec_attrs.clone();
        self.pending.fn_ptr_indirection = decl.base_fn_ptr_indirection;
        self.pending.fn_ptr_ret_indirection = decl.base_fn_ptr_ret_indirection;
        self.pending.base_is_function_type = decl.base_is_function_type;
        self.pending.fn_ptr_type = decl.base_fn_type.clone();
        // The declarator's own line -- the name and its parameter
        // list -- for diagnostics that would otherwise point at the
        // function body's opening brace parsed further below.
        let signature_at = self.site();
        let (id_idx, mut ty, mut array_size, mut zero_len_array) =
            self.parse_named_declarator(bt)?;
        let name_at = self.pending.declarator_name_at.unwrap_or(signature_at);
        // A list the declarator consumed (`T (*f(args))(...)`) may name a
        // parameter like `f`; the rest of the declarator describes `f`.
        if let Some(params) = self.pending.fn_params.take() {
            self.park_self_named_param(id_idx, &params);
            self.pending.fn_params = Some(params);
        }
        let id_idx = if is_typedef {
            self.claim_file_scope_name(id_idx)
        } else {
            id_idx
        };
        // A function declarator reports in `define_file_scope_function`.
        if decl.implicit_int
            && (is_typedef || (self.lex.tk != '(' && self.pending.fn_params.is_none()))
        {
            let what = decl_base::ImplicitInt::Declarator(id_idx);
            self.report_implicit_int(what, signature_at)?;
        }
        // `register T name asm("reg")` at file scope is a GNU global
        // register variable; any other `asm(...)` suffix is the
        // assembler name and the object declaration continues
        // (initializer, attributes, `;` / `,`). A file-scope object
        // always has static storage duration (C99 6.2.4).
        let (reg, label) =
            self.parse_declarator_asm_suffix(id_idx, static_seen || extern_seen, true)?;
        if let Some(label) = label {
            self.set_asm_label(id_idx, label)?;
        }
        if let Some(reg) = reg {
            self.bind_file_scope_register(id_idx, ty, reg)?;
            return Ok(false);
        }
        // `__declspec(dllexport)` on the declarator exports the name,
        // the equivalent of `#pragma export(name)`. resolve_exports
        // validates the name resolves to a defined function.
        if self.pending.attrs.dllexport {
            self.pending.attrs.dllexport = false;
            let name = self.symbols[id_idx].name.clone();
            if !self.pending_exports.contains(&name) {
                self.pending_exports.push(name.clone());
                self.declspec_exports.insert(name);
            }
        }
        // A declarator may carry a trailing attribute before the
        // terminator (`name(args) __attribute__((...));`, an
        // initializer, a comma, or a function body's `{`), and after an
        // asm label, where it types the declarator as well.
        self.skip_attribute_specifiers()?;
        ty = self.apply_pending_type_attributes(ty)?;
        let declarator_transparent = core::mem::take(&mut self.pending.attrs.transparent_union);
        // Captured per declarator, before a nested parse (a later parameter
        // of function type) can overwrite it.
        let bare_function_type = self.pending.bare_function_type_declarator;
        self.pending.bare_function_type_declarator = false;
        // The function type the entity leads to: a function declarator's list
        // is the function path's to parse, its result's function types are
        // taken here; any other declarator takes the carriers' whole.
        let own_signature = self.lex.tk == '(' || self.pending.fn_params.is_some();
        // ACLE: no object of a sizeless type has static storage duration.
        if !own_signature && !decl.is_typedef && self.sve_type_of(ty).is_some() {
            let name = self.symbols[id_idx].name.clone();
            return Err(self.sizeless_object_err("object", &name, ty, true));
        }
        let decl_fn = if own_signature {
            if let Some(ret) = self.take_decl_ret_fn(true) {
                self.symbols[id_idx].fn_type.ret = Some(ret);
            }
            self.pending.fn_ptr_type = None;
            None
        } else {
            self.take_decl_fn_type()?
        };
        // Pick up the fn-pointer indirection count
        // the declarator (or its typedef base type)
        // recorded, and store it on the symbol so a later
        // identifier load can seed the chain-depth tracker.
        let fn_ptr_indirection = self.pending.fn_ptr_indirection.take().unwrap_or(0);
        let fn_ptr_ret_indirection = core::mem::take(&mut self.pending.fn_ptr_ret_indirection);
        // C99 6.7.7p3: an array typedef contributes its dimension to a declarator
        // that supplied none. It belongs to the base type, so every declarator of
        // the list reads it; one whose derivations applied to it (`A *p` points to
        // the array) does not (6.7.5p4). TODO: compose the multi-dimensional
        // case (`arr_t four[4]` -> `long four[4][64]`) through `array_dims`.
        let typedef_dim = self.pending.typedef_base_array_size;
        // Declarator-added dimensions over an over-aligned element
        // are rejected here for objects and typedef aliases alike.
        self.check_array_elem_align(array_size, ty, typedef_dim, base_type_align)?;
        // A fixed dimension (`> 0`) sizes the object; a deferred array
        // typedef (`typedef T X[]`, carried as `-1`) makes the object
        // a deferred array whose size the initializer fixes.
        if typedef_dim != 0 && array_size == 0 && !self.pending.base_array_taken {
            array_size = typedef_dim;
            zero_len_array = self.pending.typedef_base_zero_len;
            self.apply_typedef_array_dims(id_idx);
        }
        if decl.is_constexpr && !own_signature && !is_typedef {
            ty = crate::badc_codegen::types::add_object_const(ty);
        }
        self.ty = ty;
        let prior_array_size = self.symbols[id_idx].array_size;
        self.symbols[id_idx].array_size = array_size;
        self.provisional_bounds.remove(&id_idx);
        // A zero-length array (`T x[0]`, or an alias of one) is a
        // complete type of size 0; the `-1` count it shares with
        // the deferred `T x[]` form cannot tell them apart.
        if array_size < 0 {
            self.symbols[id_idx].is_zero_len_array = zero_len_array;
        }
        // A `const`-qualified plain integer scalar folds its value
        // in later constant expressions (read back from `.data`).
        let object_const = decl.is_constexpr || self.declared_object_is_const(ty);
        self.symbols[id_idx].is_constexpr = decl.is_constexpr;
        self.symbols[id_idx].is_const_qualified = object_const
            && array_size == 0
            && (crate::badc_codegen::types::is_integer_scalar_ty(ty)
                || (decl.is_constexpr
                    && (crate::badc_codegen::types::is_floating_scalar(ty)
                        || crate::badc_codegen::types::is_pointer_ty(ty))));
        // The declared object's own storage is const-qualified (C99
        // 6.7.3p5 then makes modifying it undefined, so its
        // initializer is its value for the whole execution). A
        // declarator that adds pointer indirection points the
        // qualifier at the pointee instead: `p` and `t[0]` of
        // `const char *p` / `const char *t[2]` are writable. A
        // `const` after the outermost `*` qualifies the object
        // again: `char *const p`, `const char *const t[2]`.
        self.symbols[id_idx].storage_is_const = object_const;
        if fn_ptr_indirection > 0 {
            self.symbols[id_idx].fn_ptr_indirection = fn_ptr_indirection;
            self.symbols[id_idx].fn_ptr_ret_indirection = fn_ptr_ret_indirection;
        }
        // An object takes the function type it leads to; a bare function
        // type and a typedef bind theirs below.
        if !bare_function_type
            && !is_typedef
            && let Some(f) = &decl_fn
        {
            self.symbols[id_idx].fn_type = f.clone();
        }
        let declarator_is_bare_void = decl.base_was_void && is_void_ty(ty);
        // Function-returning-FP shape: parse_declarator
        // already consumed the outer function's params.
        // Synthesize the function-definition path: bind the
        // symbol as Fun, install the captured params, then
        // proceed straight into the body (the next token is
        // `{`, not `(`).
        let mut preconsumed_params = self.pending.fn_params.take();

        // typedef branch: register a type alias and skip the
        // function / global storage path entirely. Re-declaring
        // an existing typedef with the same underlying type is
        // tolerated -- amalgamated translation units routinely
        // re-emit identical typedefs through several `#include`
        // paths -- but a clashing redefinition or a clash with
        // a non-typedef symbol is rejected.
        let mut b = DeclaratorBinding {
            id_idx,
            ty,
            array_size,
            prior_array_size,
            signature_at,
            name_at,
            declarator_is_bare_void,
            fn_ptr_indirection,
            fn_ptr_ret_indirection,
            bare_function_type,
            declarator_transparent,
            base_conv: None,
        };
        if is_typedef {
            self.dllimport_on_type(false);
            return (self.bind_file_scope_typedef(decl, &b, preconsumed_params, decl_fn))
                .map(|()| false);
        }

        // C99 6.9.1: an identifier declared with a bare function type (a
        // function-TYPE typedef used with no pointer) declares a function,
        // not an object. The base type was pre-decayed to a function
        // pointer; undo that level and route through the function path with
        // the typedef's prototype and result, so a following definition of
        // the same name merges as a redeclaration rather than colliding.
        if bare_function_type && preconsumed_params.is_none() && self.lex.tk != '(' {
            b.ty = remove_ptr_level(b.ty);
            let f = decl_fn.unwrap_or_default();
            b.base_conv = f.conv_named.then_some(f.conv);
            self.symbols[id_idx].fn_type.ret = f.ret;
            preconsumed_params = Some(super::function::ParsedParams::of_type(f.params));
        }

        let prior = self.check_file_scope_redeclaration(decl, &b, preconsumed_params.is_some())?;
        if self.lex.tk == '(' || preconsumed_params.is_some() {
            self.define_file_scope_function(decl, &b, preconsumed_params, prior)
        } else {
            (self.define_file_scope_object(decl, &b, prior.was_tentative_glo)).map(|()| false)
        }
    }

    /// Bind the declarator as a type alias (C99 6.7.7). A function-type
    /// spelling parses its own parameter list here; every other form takes
    /// the declarator's type and the carriers its base type contributed.
    fn bind_file_scope_typedef(
        &mut self,
        decl: &FileScopeDecl,
        b: &DeclaratorBinding,
        preconsumed_params: Option<super::function::ParsedParams>,
        decl_fn: Option<crate::badc_codegen::symbol::FnType>,
    ) -> Result<(), C5Error> {
        let &FileScopeDecl {
            base_type_align,
            base_spelling,
            ..
        } = decl;
        let &DeclaratorBinding {
            id_idx,
            ty,
            fn_ptr_indirection,
            fn_ptr_ret_indirection,
            bare_function_type,
            declarator_transparent,
            declarator_is_bare_void,
            prior_array_size,
            ..
        } = b;

        // `typedef RET NAME(args);` names a function type. It binds as a
        // function-pointer alias, since every use decays to one (C99 6.3.2.1p4).
        // The shared parameter parse binds each named parameter as a local; a
        // typedef has no body to scope them to, so each is restored right after.
        let (typedef_ty, typedef_fpi, typedef_params, typedef_is_fn_type) =
            if self.lex.tk == '(' && preconsumed_params.is_none() {
                self.next()?; // consume `(`
                let pp = self.parse_function_params()?;
                for &p in &pp.indices {
                    Self::restore_shadowed_symbol(&mut self.symbols[p]);
                }
                // An attribute may trail the list (`typedef T f(void) a;`).
                self.skip_attribute_specifiers()?;
                // `typedef RET NAME(args);` -- a function TYPE.
                // The type is pre-decayed to a function pointer
                // (`RET` + one pointer level); the flag lets a
                // later `NAME *p` declarator absorb the first `*`.
                let fty = self.ptr_level(ty);
                (fty, 1i64, Some(pp), true)
            } else if let Some(pp) = preconsumed_params {
                // `typedef RET (*NAME)(args);`: the `(*NAME)`
                // nested declarator already consumed the
                // pointee's parameter list into
                // `pending.fn_params`. Record the prototype on
                // the typedef so a fn-pointer variable declared
                // through it inherits the callee's variadic-ness
                // and named-parameter count.
                for &p in &pp.indices {
                    Self::restore_shadowed_symbol(&mut self.symbols[p]);
                }
                (ty, fn_ptr_indirection, Some(pp), false)
            } else {
                // An alias of a function-type typedef stays a
                // function type.
                (ty, fn_ptr_indirection, None, bare_function_type)
            };
        let prior_class = self.symbols[id_idx].class;
        let prior_type = self.symbols[id_idx].type_;
        if prior_class != 0 && prior_class != Token::Typedef as i64 {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!(
                    "typedef name `{}` clashes with prior non-typedef declaration",
                    self.symbols[id_idx].name
                ),
            ));
        }
        // C17 6.7p3: a redefinition names the same type, an array's length
        // included.
        if prior_class == Token::Typedef as i64
            && (prior_type != typedef_ty || prior_array_size != self.symbols[id_idx].array_size)
        {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!(
                    "typedef `{}` redefined with a different type",
                    self.symbols[id_idx].name
                ),
            ));
        }
        self.symbols[id_idx].class = Token::Typedef as i64;
        self.symbols[id_idx].type_ = typedef_ty;
        self.symbols[id_idx].val = 0;
        self.settle_deprecated(Some(id_idx));
        // The alias's own qualifiers and the typedef it is spelled through
        // (`typedef const char *str_t`), for the debug-info type.
        self.symbols[id_idx].binding.decl_spelling = self.decl_spelling(base_spelling);
        // `typedef union {...} T __attribute__((transparent_union))`:
        // a declarator-position attribute binds to the aliased union.
        if declarator_transparent && crate::badc_codegen::types::is_struct_value_ty(typedef_ty) {
            self.mark_transparent_union(crate::badc_codegen::types::struct_id_of(typedef_ty));
        }
        self.symbols[id_idx].is_void_typedef = declarator_is_bare_void;
        self.symbols[id_idx].incomplete_enum_tag = decl.base_enum_tag;
        self.symbols[id_idx].is_function_type = typedef_is_fn_type;
        // The function type the alias leads to, its convention included
        // (`typedef efi_status_t __efiapi f_t(void);`).
        self.symbols[id_idx].fn_type = match typedef_params {
            Some(pp) => crate::badc_codegen::symbol::FnType {
                params: pp.fn_params(),
                conv: self.pending.attrs.call_conv.unwrap_or_default(),
                conv_named: self.pending.attrs.call_conv.is_some(),
                ret: self.symbols[id_idx].fn_type.ret.take(),
                block: false,
            },
            None => decl_fn.unwrap_or_default(),
        };
        // A GNU `aligned(N)` type attribute on the typedef
        // (its own declaration's attribute, else propagated
        // from an aligned typedef base) becomes the alias's
        // type alignment.
        let alias_align = if self.pending.attrs.align > 0 {
            self.pending.attrs.align
        } else {
            base_type_align
        };
        if alias_align > 0 && !(alias_align as u64).is_power_of_two() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("requested alignment {alias_align} is not a power of two"),
            ));
        }
        self.symbols[id_idx].type_align = alias_align;
        if typedef_fpi > 0 {
            self.symbols[id_idx].fn_ptr_indirection = typedef_fpi;
            self.symbols[id_idx].fn_ptr_ret_indirection = fn_ptr_ret_indirection;
        }
        self.zig_note_typedef(id_idx, b.name_at);
        Ok(())
    }

    /// The prior declarations of this name, and the C99 6.9 rules that
    /// admit another one: a `Sys` binding or a bodyless function may be
    /// re-declared, a tentative definition may be completed, and an
    /// `extern` declaration may be followed by the definition. Records the
    /// declared type and spelling on the symbol.
    fn check_file_scope_redeclaration(
        &mut self,
        decl: &FileScopeDecl,
        b: &DeclaratorBinding,
        has_preconsumed_params: bool,
    ) -> Result<PriorDecl, C5Error> {
        let &FileScopeDecl { base_spelling, .. } = decl;
        let &DeclaratorBinding { id_idx, ty, .. } = b;

        // The first function declaration of a name a `#pragma binding` names
        // makes it a `Sys` symbol calling through the binding; a later one
        // re-declares it. A bodyless function may be re-declared too -- an
        // amalgamated unit repeats prototypes. A second body for one function
        // is still a duplicate.
        let declares_function = self.lex.tk == '(' || has_preconsumed_params;
        if let Some(slot) = self.symbols[id_idx].binding_slot
            && self.symbols[id_idx].class == 0
            && declares_function
        {
            self.symbols[id_idx].class = Token::Sys as i64;
            self.symbols[id_idx].val = slot;
        }
        let was_sys = self.symbols[id_idx].class == Token::Sys as i64;
        // Forward / repeat function declarations: allowed
        // either when the next token is `(` (the regular
        // `int foo(args)` shape) OR when parse_declarator
        // already consumed the outer params for the
        // function-returning-FP shape (tk is `;` or `{`
        // depending on prototype-vs-definition).
        let was_fwd_fun = self.symbols[id_idx].class == Token::Fun as i64 && declares_function;
        // C11 6.9.2: a prior `T x;` becomes the defining declaration when
        // re-declared, and the definition reuses the storage it reserved so a
        // reference already emitted against that offset still resolves. A prior
        // `extern T x[];` reserved none, so its definition takes fresh bytes.
        let was_extern_redecl = self.symbols[id_idx].class == Token::Glo as i64
            && !self.symbols[id_idx].has_initializer
            && self.symbols[id_idx].is_extern_decl
            && !self.symbols[id_idx].defined_here
            && self.lex.tk != '(';
        let was_tentative_glo = self.symbols[id_idx].class == Token::Glo as i64
            && !self.symbols[id_idx].has_initializer
            && (!self.symbols[id_idx].is_extern_decl || self.symbols[id_idx].defined_here)
            && self.lex.tk != '(';
        // C99 6.9.2: a file-scope declaration with no initializer
        // is a tentative definition. It is a redundant
        // declaration of an existing object -- whether or not
        // that object already carries an initializer -- and is
        // not an error. A second initializer is still rejected
        // because the prior symbol keeps `has_initializer`.
        let new_is_tentative_glo = self.symbols[id_idx].class == Token::Glo as i64
            && self.lex.tk != Token::Assign
            && self.lex.tk != '(';
        if self.symbols[id_idx].class != 0
            && !was_sys
            && !was_fwd_fun
            && !was_tentative_glo
            && !was_extern_redecl
            && !new_is_tentative_glo
        {
            return Err(self.compile_err(Code::INVALID_DECLARATION, "duplicate global definition"));
        }
        // The prior parameter list, which a redeclaration supplying none keeps.
        let prior_params = self.symbols[id_idx].fn_params();
        self.symbols[id_idx].type_ = ty;
        self.symbols[id_idx].incomplete_enum_tag = decl.base_enum_tag;
        // For an object the spelling is the object's; for a function it is
        // the return type's.
        self.symbols[id_idx].binding.decl_spelling = self.decl_spelling(base_spelling);

        Ok(PriorDecl {
            was_sys,
            was_tentative_glo,
            prior_params,
        })
    }

    /// Bind the declarator as a function: the signature, then either the
    /// prototype (C99 6.7.5.3) or the definition and its body (6.9.1).
    fn define_file_scope_function(
        &mut self,
        decl: &FileScopeDecl,
        b: &DeclaratorBinding,
        preconsumed_params: Option<super::function::ParsedParams>,
        prior: PriorDecl,
    ) -> Result<bool, C5Error> {
        let &FileScopeDecl {
            static_seen,
            extern_seen,
            is_constexpr,
            implicit_int,
            ..
        } = decl;
        if is_constexpr {
            self.symbols[b.id_idx].is_constexpr = true;
        }
        let &DeclaratorBinding {
            id_idx,
            ty,
            declarator_is_bare_void,
            ..
        } = b;
        let PriorDecl {
            mut was_sys,
            prior_params,
            ..
        } = prior;

        self.note_declaration_site(id_idx, b.name_at);
        if !was_sys {
            self.record_function_declaration(id_idx, static_seen, extern_seen);
        }
        let declarator_at = self.site();
        let declarator_line = declarator_at.line;
        let mut params = if let Some(pp) = preconsumed_params {
            pp
        } else {
            self.next()?;
            self.parse_function_params()?
        };
        // C99 6.2.1p4: a parameter named like the function hides it from its
        // own declarator on, but the rest of the declarator, and the
        // definition's frame, describe the function.
        self.park_self_named_param(id_idx, &params);
        // A function declarator may carry a trailing attribute
        // before the prototype's `;` or the body's `{`
        // (`RET name(args) __attribute__((noreturn));`).
        self.skip_attribute_specifiers()?;
        // A GNU asm-label rename (`RET name(args) asm("name");`)
        // may sit between the declarator and the terminator, on
        // either side of the attributes.
        if self.lex.tk == Token::Asm {
            self.parse_declarator_asm_label(id_idx)?;
            self.skip_attribute_specifiers()?;
        }
        // A label naming another symbol than the binding's is the function's
        // symbol (GCC's "Asm Labels"), so the declaration is no longer bound.
        if was_sys && self.label_replaces_binding(id_idx) {
            self.record_function_declaration(id_idx, static_seen, extern_seen);
            was_sys = false;
        }
        // A type attribute among them applies to the return type
        // (`float *f(void) __attribute__((vector_size(16)))` returns a pointer
        // to a vector); the name's type was recorded before they were read.
        let declarator_ty = ty;
        let ty = self.apply_function_declarator_attributes(ty)?;
        if ty != declarator_ty {
            self.symbols[id_idx].type_ = ty;
        }

        // C99 6.7.5.3p14: an empty list outside a definition supplies no parameter
        // information, so the composite type keeps the prior list (6.2.7p4); in a
        // definition the same spelling does specify "no parameters".
        let is_defining_declarator = self.lex.tk != ';' && self.lex.tk != ',';
        if implicit_int {
            let what = if is_defining_declarator {
                decl_base::ImplicitInt::Return
            } else {
                decl_base::ImplicitInt::Declarator(id_idx)
            };
            self.report_implicit_int(what, b.signature_at)?;
        }
        let keeps_prior_list = params.form == super::function::ParamForm::Empty
            && !is_defining_declarator
            && !prior_params.types.is_empty();
        if keeps_prior_list {
            params.types = prior_params.types;
            params.is_variadic = prior_params.variadic;
            params.enum_tags = prior_params.enum_tags;
        }
        let prototyped = self.has_prototype(id_idx, &params);
        let fn_params = crate::badc_codegen::symbol::FnParams {
            prototyped,
            ..params.fn_params()
        };
        self.symbols[id_idx].set_fn_params(fn_params);
        let named = self.pending.attrs.call_conv.or(b.base_conv);
        let (conv, conv_named) = self.declared_conv(id_idx, named, declarator_line)?;
        (
            self.symbols[id_idx].fn_type.conv,
            self.symbols[id_idx].fn_type.conv_named,
        ) = (conv, conv_named);
        // C11 6.7.4: `_Noreturn` on any declaration marks the symbol, and the
        // reachability analysis then treats a call to it as not reaching its
        // continuation. The mark is sticky across later declarations.
        if self.pending.attrs.noreturn {
            self.symbols[id_idx].is_noreturn = true;
        }
        // `weak` / `used` / `section("name")` collected for
        // this declarator (leading or trailing) mark the
        // symbol; the object writers read them off it.
        self.apply_symbol_attributes(id_idx)?;
        let dll = super::dllimport::DllImportDecl {
            definition: is_defining_declarator,
            inline: self.pending.attrs.saw_inline_specifier,
            internal: self.symbols[id_idx].saw_static_decl,
        };
        self.apply_dllimport(id_idx, dll)?;
        let align = core::mem::take(&mut self.pending.attrs.align).max(0) as u32;
        self.symbols[id_idx].code_align = self.symbols[id_idx].code_align.max(align);
        // Read the sticky request back so a definition follows what any
        // declaration of this name asked for, not what the preceding
        // declaration in the file happened to carry.
        self.pending.attrs.is_noinline = self.symbols[id_idx].is_noinline;
        // The `return` statement and the fall-off diagnostic read this. A prototype
        // records it too; a body that then disagrees is a C99 6.7p4 violation the
        // redeclaration check reports.
        if declarator_is_bare_void {
            self.symbols[id_idx].returns_void = true;
        }
        // A `Sys` binding's stub signature is no declaration of the unit, so the
        // first one the unit spells starts the composite type.
        if !is_defining_declarator {
            let prototype = params.form == super::function::ParamForm::Prototype;
            let name = self.symbols[id_idx].name.clone();
            *self.file_scope_fn_decls.entry(name).or_default() |= prototype;
            let ret = Spelled {
                ty,
                enum_tag: decl.base_enum_tag,
            };
            let ret_fn = self.symbols[id_idx]
                .fn_type
                .ret
                .clone()
                .map(|(r, d)| (*r, d));
            let declared = DeclaredType::Function(ret, Params::of(&params, false), named, ret_fn);
            let claim = if static_seen {
                LinkClaim::Internal
            } else {
                LinkClaim::Prior
            };
            self.declare_linked(id_idx, declared, declarator_line, false, claim)?;
        }
        // For Sys symbols (header-bound libc functions),
        // also fold the variadic flag onto the matching
        // `#pragma binding`. The native lowering reads
        // it when it picks the variadic ABI path (macOS
        // arm64 stack-packing, SysV `xor eax, eax`)
        // instead of consulting the symbol table at
        // codegen time -- it is out of scope by then.
        if was_sys {
            self.update_libc_binding(id_idx, &params, ty);
        }

        let definition = self.lex.tk != ';' && self.lex.tk != ',';
        self.zig_note_function(id_idx, &params.spelled, definition, b.name_at);
        if !definition {
            return self.finish_function_prototype(id_idx).map(|()| false);
        }
        if was_sys {
            // A body for a name a bundled header binds to the C library:
            // the program's function replaces the import for this unit. The
            // walker lowers every call by the symbol's class once the unit is
            // parsed, so the calls before this definition reach it too.
            // TODO: a definition in another unit still links against the
            // import.
            self.record_function_declaration(id_idx, static_seen, extern_seen);
        }
        let gnu89 = self.symbols[id_idx].is_gnu_inline
            || self.inline_model == crate::badc_codegen::symbol::InlineModel::Gnu89;
        let def = Definition {
            ret: Spelled {
                ty,
                enum_tag: decl.base_enum_tag,
            },
            ret_fn: self.symbols[id_idx]
                .fn_type
                .ret
                .clone()
                .map(|(r, d)| (*r, d)),
            conv: named,
            at: declarator_at,
            implicit_int,
            extern_inline: gnu89 && extern_seen && self.pending.attrs.saw_inline_specifier,
            claim: if static_seen {
                LinkClaim::Internal
            } else {
                LinkClaim::Prior
            },
        };
        self.parse_function_definition(id_idx, params, def)
            .map(|()| true)
    }

    /// Record one file-scope declaration of a function name: its class and
    /// source position, the census the inline linkage models read (C99
    /// 6.7.4p6-p7 and GNU89), and the linkage that census implies so far.
    /// Record where the first file-scope declaration of `id_idx` is, an
    /// object's or a function's, library-bound ones included: its line and
    /// file feed DW_AT_decl_file / decl_line and the reports about it.
    fn note_declaration_site(&mut self, id_idx: usize, at: Site) {
        if self.symbols[id_idx].binding.decl_line == 0 {
            let file = self.intern_source_file() as u32;
            let in_user = self.in_user_source();
            let b = &mut self.symbols[id_idx].binding;
            b.set_decl_site(at);
            (b.decl_file, b.decl_in_user_source) = (file, in_user);
        }
    }

    fn record_function_declaration(&mut self, id_idx: usize, static_seen: bool, extern_seen: bool) {
        // C99 5.1.2.2.1: a hosted program's startup calls an external
        // `main`. `-Wmain` flags each `static` declaration of one.
        if static_seen
            && !self.freestanding
            && self.symbols[id_idx].name == "main"
            && self.in_user_source()
        {
            let text =
                String::from("`main` is declared `static`, so the program startup cannot call it");
            self.warn_at(Code::MAIN, self.site(), text);
        }
        self.symbols[id_idx].class = Token::Fun as i64;
        // Census one file-scope declaration of this name for
        // the inline linkage models (C99 6.7.4p6-p7 and
        // GNU89); `resolve_inline_linkage` reads the totals
        // once the unit's last declaration is in. The
        // provisional linkage keeps mid-parse state consistent for a
        // `static`-vs-external decision the inline model does not affect.
        let sym = &mut self.symbols[id_idx];
        sym.saw_static_decl |= static_seen;
        sym.saw_extern_decl |= extern_seen;
        match (self.pending.attrs.saw_inline_specifier, extern_seen) {
            (false, _) => sym.saw_noninline_decl = true,
            (true, false) => sym.saw_plain_inline_decl = true,
            (true, true) => sym.saw_extern_inline_decl = true,
        }
        let internal =
            sym.saw_static_decl || (!sym.saw_noninline_decl && !extern_seen && !sym.is_extern_decl);
        sym.linkage = if internal {
            crate::badc_codegen::symbol::Linkage::Internal
        } else {
            crate::badc_codegen::symbol::Linkage::External
        };
        if extern_seen {
            self.symbols[id_idx].is_extern_decl = true;
        }
        // `val` stays as it is: the walker reads it through `live_fun_val` when it
        // lowers a call, so a call placed before the body still sees the entry pc
        // the body records, and a redeclaration after the body must not overwrite
        // it.
    }

    /// Fold a libc binding's signature onto the matching `#pragma binding`:
    /// the native lowering reads the variadic ABI choice and the return
    /// convention off it, and the DWARF subprogram DIE over each PLT
    /// trampoline reads the parameter types.
    /// Whether `id_idx`, a `Sys` symbol, carries an asm label other than the
    /// symbol its binding imports.
    fn label_replaces_binding(&self, id_idx: usize) -> bool {
        let sym = &self.symbols[id_idx];
        let bindings = self.dylibs.iter().flat_map(|spec| &spec.bindings);
        let bound = usize::try_from(sym.val)
            .ok()
            .and_then(|slot| bindings.clone().nth(slot));
        sym.asm_name
            .as_ref()
            .is_some_and(|label| bound.is_none_or(|b| b.real_symbol != *label))
    }

    fn update_libc_binding(
        &mut self,
        id_idx: usize,
        params: &super::function::ParsedParams,
        ret_ty: i64,
    ) {
        let name = self.symbols[id_idx].name.clone();
        let fixed = params.types.len();
        let variadic = params.is_variadic;
        // The return type tells the codegen whether the call leaves a 32-bit
        // value with junk in the upper half of the host return register
        // (msvcrt `int` returns) and needs extending before it becomes the
        // accumulator.
        for spec in self.dylibs.iter_mut() {
            for binding in spec.bindings.iter_mut() {
                if binding.local_name == name {
                    binding.is_variadic = variadic;
                    binding.prototyped =
                        matches!(params.form, super::function::ParamForm::Prototype);
                    binding.fixed_args = fixed;
                    binding.return_type_tag = Some(ret_ty);
                    // Per-param types for the
                    // DWARF subprogram DIE the codegen
                    // emits over each PLT trampoline.
                    // Without these, gdb shows
                    // `in malloc ()` instead of
                    // `in malloc (size=...)`.
                    binding.param_types = params.types.clone();
                }
            }
        }
    }

    /// A bodyless declarator ends the declaration: bind an `alias("target")`
    /// to the target it names, then unbind the parameter symbols
    /// `parse_function_params` bound so a later declaration of the same
    /// names is not a duplicate.
    fn finish_function_prototype(&mut self, id_idx: usize) -> Result<(), C5Error> {
        // `alias("target")` on a bodyless declarator: the
        // declared name becomes an additional symbol for a
        // function already defined in this unit, and calls
        // through it resolve to the target's entry. A weak
        // alias is interposable -- a strong definition in
        // another object replaces it at link time -- so it
        // never binds here; the unit-end resolver keeps its
        // references symbolic.
        if let Some(target) = self.pending.attrs.alias.take() {
            let tgt = (!self.symbols[id_idx].is_weak)
                .then(|| {
                    self.symbols.iter().position(|s| {
                        s.link_name() == target && s.class == Token::Fun as i64 && s.defined_here
                    })
                })
                .flatten();
            let Some(tgt) = tgt else {
                // The target may be defined later in the unit;
                // retry once the unit is complete.
                self.pending_aliases.push((id_idx, target, false));
                self.symbols[id_idx].is_alias = true;
                let bound = self.take_scope_bound();
                self.unwind_scope_bound(bound);
                return Ok(());
            };
            self.symbols[tgt].binding.was_referenced = true;
            self.symbols[id_idx].val = self.symbols[tgt].val;
            // Defined-through-the-target: keeps the TU-end
            // extern-import pass from re-assigning a
            // placeholder pc over the resolved entry.
            self.symbols[id_idx].defined_here = true;
            self.symbols[id_idx].is_alias = true;
            let name = self.symbols[id_idx].link_name().into();
            let bind = alias_bind(&self.symbols[id_idx]);
            self.function_aliases
                .push(crate::badc_codegen::program::FunctionAlias {
                    name,
                    target,
                    bind,
                    addend: 0,
                });
        }
        // Function prototype, not a definition. C99 6.7
        // permits several declarators in one declaration,
        // so a prototype can be followed by `,` and more
        // declarators (further prototypes or objects),
        // e.g. `int f(int a), g(int a), a;`. Restore the
        // param symbols' outer class (parse_function_params
        // marked them as `Loc`) so subsequent declarations
        // of the same names don't trip the
        // duplicate-global check.
        let bound = self.take_scope_bound();
        self.unwind_scope_bound(bound);
        // On `,` consume it and let the outer loop parse
        // the next declarator; on `;` the outer loop exits
        // and `self.next()` after it consumes the `;`.
        Ok(())
    }

    /// gcc's `-Wmissing-prototypes` / `-Wmissing-declarations`: an external
    /// definition, neither `inline` nor `main`, that no file-scope
    /// declaration with a prototype / at all preceded. A block-scope
    /// declaration is not visible there and counts for neither.
    fn report_missing_declaration(&mut self, id_idx: usize, at: Site) {
        let s = &self.symbols[id_idx];
        if s.saw_static_decl
            || s.saw_plain_inline_decl
            || s.saw_extern_inline_decl
            || s.name == "main"
            || !self.in_user_source()
        {
            return;
        }
        let name = s.name.clone();
        let declared = self.file_scope_fn_decls.get(&name).copied();
        if declared != Some(true) {
            let text = format!("no previous prototype for `{name}`");
            self.warn_at(Code::MISSING_PROTOTYPES, at, text);
        }
        if declared.is_none() {
            let text = format!("no previous declaration for `{name}`");
            self.warn_at(Code::MISSING_DECLARATIONS, at, text);
        }
    }

    /// The definition: the K&R parameter declarations, the body, and the
    /// records the walker and the debug info read off the finished frame.
    fn parse_function_definition(
        &mut self,
        id_idx: usize,
        mut params: super::function::ParsedParams,
        def: Definition,
    ) -> Result<(), C5Error> {
        // The parameter declarations and the body declare with their own
        // attributes (C99 6.9.1p6).
        self.current_func_attrs = core::mem::take(&mut self.pending.attrs);
        // cl's C2169: the calls lower to the intrinsic, never to this body. A
        // system header's definition is the implementation's (C17 7.1.3).
        let name = &self.symbols[id_idx].name;
        if self.is_call_site_intrinsic(name) && self.in_user_source() {
            let text = format!(
                "`{name}` is an intrinsic, which cannot be defined; \
                 `#pragma function({name})` makes it a function"
            );
            return Err(self.compile_err_at(Code::INVALID_DECLARATION, def.at.line, text));
        }
        // The definition's position replaces the first declaration's, so a
        // report about the function points at its body.
        self.symbols[id_idx].binding.set_decl_site(def.at);
        self.symbols[id_idx].binding.decl_file = self.intern_source_file() as u32;
        self.symbols[id_idx].binding.decl_in_user_source = self.in_user_source();
        // C99 6.9.1p5: a definition names every parameter it declares.
        if params.indices.len() != params.types.len() {
            return Err(self.compile_err_at(
                Code::INVALID_DECLARATION,
                def.at.line,
                "parameter name omitted in a function definition",
            ));
        }
        // The function's block, from the parameter list's tags (C99 6.2.1p4).
        self.tag_scopes.push();
        for (name, id) in core::mem::take(&mut params.tags) {
            self.tag_scopes.bind(&name, id);
        }
        // The parameter declarations declare the parameters.
        if params.indices.contains(&id_idx) {
            self.unpark_param(id_idx);
        }
        self.open_param_list_scope();
        let kr = self.parse_kr_parameter_declarations(&mut params, def.at);
        let enumerators = self.close_param_list_scope();
        kr?;
        params.enumerators.extend(enumerators);
        self.check_complete_parameters(&params, def.at.line)?;
        self.park_self_named_param(id_idx, &params);
        // C99 6.9.1p3: a definition returns void or a complete object type,
        // or an SVE type (ACLE).
        let ret = self.symbols[id_idx].type_;
        if self.incomplete_aggregate_tag(ret).is_some() && self.sve_type_of(ret).is_none() {
            let ty = crate::badc_codegen::types::format_type(ret, &self.structs);
            let name = &self.symbols[id_idx].name;
            return Err(self.compile_err_at(
                Code::INVALID_DECLARATION,
                def.at.line,
                format!("incomplete result type `{ty}` in the definition of `{name}`"),
            ));
        }
        // C99 6.9.1p7: an identifier list is no prototype; calls pass what arrives.
        let arrival = if params.form == super::function::ParamForm::IdentifierList {
            self.old_style_arrival_tys(id_idx, &params.types)
        } else {
            params.types.clone()
        };
        let prototyped = self.has_prototype(id_idx, &params);
        self.claim_unprototyped_list(&params);
        if !prototyped && self.in_user_source() {
            let text = alloc::string::String::from("function declaration is not a prototype");
            self.warn_at(Code::STRICT_PROTOTYPES, def.at, text);
        }
        self.report_missing_declaration(id_idx, def.at);
        self.symbols[id_idx].unprototyped_def = !prototyped;
        self.symbols[id_idx].fn_type.params.prototyped = prototyped;
        self.define_linked_function(id_idx, def, Params::of(&params, true))?;
        self.symbols[id_idx].fn_type.params.types = arrival.clone();
        self.symbols[id_idx].fn_type.params.enum_tags = params.enum_tags.clone();
        self.symbols[id_idx].fn_type.params.fn_types = params.fn_types.clone();

        if self.lex.tk != '{' {
            return Err(self.compile_err(Code::SYNTAX, "bad function definition"));
        }
        // C99 7.12.2: the body is a compound statement, the scope of an
        // `FP_CONTRACT` or `FENV_ACCESS` pragma within it.
        let (fp_contract, fenv_access) = (self.lex.fp_contract, self.lex.fenv_access);
        self.lex.fenv_access_seen = fenv_access;
        self.next()?;

        let ent_pc = self.open_function_body(id_idx, &params);
        // The function's block continues the scope of the enumeration
        // constants its parameter list declared (C99 6.2.1p4).
        for &(idx, ty, val, enumeration) in &params.enumerators {
            self.rebind_scoped(idx)?;
            let s = &mut self.symbols[idx];
            (s.class, s.type_, s.val) = (Token::Num as i64, ty, val);
            s.incomplete_enum_tag = None;
            s.enumeration = enumeration;
        }
        // A naked function has no prologue to copy or size its parameters in.
        let naked = self.current_func_attrs.is_naked;
        if !naked {
            self.copy_by_value_parameters(&params)?;
        }
        self.current_func_last_param = params
            .indices
            .last()
            .map(|&idx| (idx, self.symbols[idx].val, params.last_register));
        self.object_size_scope = Some((id_idx, params.indices.clone()));
        let body = self.parse_function_body_items(&params);
        self.object_size_scope = None;
        body?;
        self.lex.fp_contract = fp_contract;
        self.lex.fenv_access = fenv_access;
        self.tag_scopes.pop();
        self.finish_function_body(ent_pc, &params, arrival)?;
        // The capture runs before the scope unwind restores the outer bindings.
        // DWARF 5 3.3.4 groups the DIEs by the subprogram's entry pc and locates
        // each at `fp_slot * 8`; slots 0 and 1 are the saved frame and return
        // address, so a parameter is `val >= 2` and a local `val < 0`.
        let param_set: alloc::collections::BTreeSet<usize> =
            params.indices.iter().copied().collect();
        let bound = self.take_scope_bound();
        let vars_start = self.record_function_variables(ent_pc, &params, &bound, &param_set);
        self.classify_function_frame(vars_start)?;
        let named = if naked {
            alloc::collections::BTreeSet::new()
        } else {
            param_set
        };
        self.warn_unused_function_bindings(&bound, &named);
        self.unwind_scope_bound(bound);
        Ok(())
    }

    /// C99 6.7.5.3p4: the parameters of a function definition have complete
    /// types, an enum used before its definition being incomplete
    /// (6.7.2.3p2).
    fn check_complete_parameters(
        &self,
        params: &super::function::ParsedParams,
        line: usize,
    ) -> Result<(), C5Error> {
        for (&idx, &ty) in params.indices.iter().zip(&params.types) {
            // AAPCS64 passes no unnamed SVE argument in a register, and the
            // register save area of a variadic definition holds none.
            if self.sve_type_of(ty).is_some() && params.is_variadic {
                let name = &self.symbols[idx].name;
                return Err(self.sizeless_object_err("parameter", name, ty, false));
            }
            if self.sve_type_of(ty).is_some() {
                continue;
            }
            if self.incomplete_aggregate_tag(ty).is_some() {
                let name = &self.symbols[idx].name;
                return Err(self.compile_err_at(
                    Code::INVALID_DECLARATION,
                    line,
                    format!("parameter `{name}` has incomplete type"),
                ));
            }
        }
        Ok(())
    }

    fn parse_kr_parameter_declarations(
        &mut self,
        params: &mut super::function::ParsedParams,
        at: Site,
    ) -> Result<(), C5Error> {
        let mut declared = alloc::vec![false; params.indices.len()];
        // C99 6.9.1: an old-style (K&R) definition lists the
        // parameter names in the declarator and gives their
        // types in declarations between the `)` and the
        // body; unlisted parameters keep the default int.
        // Each declaration names one or more of the
        // parameters already bound by parse_function_params,
        // so update those symbols' types in place.
        while self.lex.tk != '{' && self.lex.tk != 0 {
            // A parameter declaration may lead with storage-
            // class specifiers (`register short *p;`) and may
            // omit the type, in which case it is int (C99
            // 6.9.1 / 6.7.2p2). Stop when the next token is
            // neither a specifier nor a type nor a parameter
            // name -- that is the function body.
            let mut saw_specifier = false;
            let mut qual_bits: i64 = 0;
            self.pending.attrs = super::DeclAttrs::default();
            while self.lex.tk == Token::FuncSpec
                || self.lex.tk == Token::Static
                || self.lex.tk == Token::Extern
                || self.lex.tk == Token::TypeQual
            {
                qual_bits |= self.lex_qualifier_bits();
                self.next()?;
                saw_specifier = true;
            }
            let (base, implicit_int) = if self.lex_is_type_start() {
                let base = self.parse_decl_base_type()?;
                (base, core::mem::take(&mut self.pending.base_implicit_int))
            } else if saw_specifier || self.lex.tk == Token::Id {
                (Ty::Int as i64, true)
            } else {
                break;
            };
            let base = base | qual_bits;
            let base_enum_tag = self.pending.base_enum_tag.take();
            let spec_attrs = self.pending.attrs.clone();
            let base_fn = (
                self.pending.fn_ptr_indirection,
                self.pending.fn_ptr_ret_indirection,
                self.pending.fn_ptr_type.clone(),
                self.pending.base_is_function_type,
            );
            while self.lex.tk != ';' && self.lex.tk != 0 {
                // C99 6.9.1p6: the list declares the parameters, so a bound
                // and a function type adjust as a prototype's (6.7.5.3p7-8).
                self.pending.attrs = spec_attrs.clone();
                (
                    self.pending.fn_ptr_indirection,
                    self.pending.fn_ptr_ret_indirection,
                    self.pending.fn_ptr_type,
                    self.pending.base_is_function_type,
                ) = base_fn.clone();
                self.pending.param_decl_context = true;
                let decl_at = self.site();
                let (decl_idx, mut decl_ty, decl_arr, _) = self.parse_named_declarator(base)?;
                if implicit_int {
                    let what = decl_base::ImplicitInt::Declarator(decl_idx);
                    self.report_implicit_int(what, decl_at)?;
                }
                let carriers = self.take_param_fn_ptr_carriers()?;
                let (fn_ptr_indirection, fn_ptr_ret_indirection, _) = carriers;
                // An array parameter is adjusted to a pointer to its
                // element type (6.7.5.3p7), a row for more than one
                // bound; the bounds leave the symbol with it. An array
                // typedef no derivation took is the parameter's type.
                let typedef_array =
                    self.pending.typedef_base_array_size != 0 && !self.pending.base_array_taken;
                if decl_arr != 0 {
                    let dims = core::mem::take(&mut self.symbols[decl_idx].array_dims);
                    self.symbols[decl_idx].inner_array_size = 0;
                    decl_ty = self.array_value_ty(decl_ty, &dims);
                } else if typedef_array {
                    let dims = self.typedef_base_dims();
                    decl_ty = self.array_value_ty(decl_ty, &dims);
                }
                if let Some(pos) = params.indices.iter().position(|&pi| pi == decl_idx) {
                    declared[pos] = true;
                    self.symbols[decl_idx].type_ = decl_ty;
                    self.symbols[decl_idx].incomplete_enum_tag = base_enum_tag;
                    // The adjusted pointer is one more level above a
                    // function-pointer element.
                    let adjusted = decl_arr != 0 || typedef_array;
                    let fn_type = super::function::param_fn_type(carriers, adjusted);
                    self.symbols[decl_idx].fn_type =
                        fn_type.as_ref().map(|(f, _)| f.clone()).unwrap_or_default();
                    params.note_fn_type(pos, fn_type);
                    self.symbols[decl_idx].fn_ptr_indirection =
                        fn_ptr_indirection + i64::from(adjusted && fn_ptr_indirection > 0);
                    self.symbols[decl_idx].fn_ptr_ret_indirection = fn_ptr_ret_indirection;
                    params.types[pos] = decl_ty;
                    params.note_enum_tag(pos, base_enum_tag);
                } else {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "old-style parameter declaration names a non-parameter",
                    ));
                }
                self.accept_declarator_separator()?;
            }
            self.accept(';')?;
        }
        params.sizes.append(&mut self.param_sizes);
        // C99 6.9.1p6: an identifier the list leaves undeclared takes `int`.
        if params.form == super::function::ParamForm::IdentifierList {
            for (pos, &idx) in params.indices.iter().enumerate() {
                if !declared[pos] {
                    let what = decl_base::ImplicitInt::UndeclaredParameter(idx);
                    self.report_implicit_int(what, at)?;
                }
            }
        }
        Ok(())
    }

    /// C99 6.9.1p10: on entry the size expressions of the parameters are
    /// evaluated, in order. Each parameter is adjusted to a pointer
    /// (6.7.5.3p7), so only the side effects remain. Each expression is
    /// parsed again where the body begins, where a name a later parameter
    /// declares would bind to that parameter.
    fn evaluate_parameter_sizes(
        &mut self,
        params: &super::function::ParsedParams,
    ) -> Result<Vec<super::super::ast::StmtId>, C5Error> {
        let mut items = Vec::new();
        if params.sizes.is_empty() {
            return Ok(items);
        }
        let resume = self.lex.snapshot();
        for size in &params.sizes {
            // TODO: evaluate such a size in the scope it was written in.
            if let Some(&idx) = size.outer_names.iter().find(|i| params.indices.contains(i)) {
                let name = self.symbols[idx].name.clone();
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    format!(
                        "a parameter's array size naming `{name}`, which a later parameter \
                         declares, is not supported"
                    ),
                ));
            }
            self.restore_lex(size.at.clone());
            self.expr(Token::Assign as i64)?;
            let Some(vm) = size.vm.clone() else {
                items.extend(self.ast_emit_expr_stmt());
                continue;
            };
            // The parameter's type takes the variable-length arrays whose byte
            // counts these evaluations store.
            let mut dims = Vec::with_capacity(vm.more.len() + 1);
            for at in core::iter::once(None).chain(vm.more.iter().map(Some)) {
                if let Some(at) = at {
                    self.restore_lex(at.clone());
                    self.expr(Token::Assign as i64)?;
                }
                if self.is_int128_ty(self.ty) {
                    self.ast_apply_assign_conv(self.size_t_ty());
                }
                dims.extend(self.ast_acc.take());
            }
            let mut dims = dims.into_iter();
            let bounds: Vec<_> = (vm.dims.iter())
                .map(|d| d.ok_or_else(|| dims.next().expect("a bound per variable dimension")))
                .collect();
            let (vla_ty, stores) = self.vla_inner_type(vm.base, &bounds);
            let pos = self.ast_src_pos();
            for store in stores {
                items.push(
                    self.ast
                        .push_stmt(super::super::ast::Stmt::Expr(store), pos),
                );
            }
            let declared = self.symbols[vm.sym].type_;
            let quals = crate::badc_codegen::types::ptr_quals_over_array(declared, 0);
            self.symbols[vm.sym].type_ = self.ptr_levels(vla_ty, vm.levels) | quals;
        }
        self.restore_lex(resume);
        Ok(items)
    }

    /// Open the frame the body emits into: the return-type state the
    /// `return` lowering reads, the parameter slot numbering the call ABI
    /// places, the per-function counters, and the entry pc. Returns the
    /// entry pc the finished function is recorded under.
    fn open_function_body(
        &mut self,
        id_idx: usize,
        params: &super::function::ParsedParams,
    ) -> usize {
        // Track this function's declared return type
        // so the `return s` lowering knows whether to
        // emit a struct-copy through the hidden
        // out-pointer.
        let return_ty = self.symbols[id_idx].type_;
        self.current_func_return_ty = return_ty;
        self.current_func_returns_void = self.symbols[id_idx].returns_void;
        self.current_func_variadic = self.symbols[id_idx].is_variadic();
        self.current_function_name = self.symbols[id_idx].name.clone();
        self.current_func_conv = self.symbols[id_idx].fn_type.conv;
        self.current_func_is_noreturn = self.symbols[id_idx].is_noreturn;
        self.current_func_returns_nonnull = self.symbols[id_idx].returns_nonnull;
        self.current_func_ret_fn = self.symbols[id_idx].fn_type.ret.clone();

        // Callers push right to left, so the i'th declared parameter sits at slot
        // i + 2 and the variadic tail follows it. A struct return through the
        // out-pointer convention takes slot 2 for the hidden pointer and pushes the
        // declared parameters to 3; a host-ABI register return does not, and the
        // calling convention -- not the type alone -- decides which.
        let param_base = if matches!(
            super::struct_return_abi_conv(
                &self.structs,
                self.target,
                self.current_func_conv,
                return_ty,
            ),
            super::StructReturnAbi::OutPtr
        ) {
            3
        } else {
            2
        };

        self.loc_offs = 0;
        self.committed_loc_offs = 0;
        self.max_loc_offs = 0;
        self.multi_cell_temps.clear();
        self.array_temps.clear();
        self.vector_temps.clear();
        self.func_over_aligned.clear();
        self.pending_block_locals.clear();
        self.pending_block_static_syms.clear();
        self.labels.clear();
        self.jumps = super::jumps::Jumps::default();
        self.unresolved_gotos.clear();
        self.local_label_scopes.clear();
        self.func_local_addr_taken = false;
        self.uses_alloca_in_current_fn = false;
        self.func_vla_decls = 0;
        self.vla_type_sizes.clear();
        self.ast_reset();

        let ent_pc = self.next_ent_pc;
        self.symbols[id_idx].val = ent_pc as i64;
        self.symbols[id_idx].defined_here = true;
        if self.sanitize.runs(super::sanitize::Check::Function) {
            let s = &self.symbols[id_idx];
            let hash = self.function_type_hash(s.type_, &s.fn_type);
            self.symbols[id_idx].function_type_hash = hash;
        }
        self.place_by_segment_pragma(id_idx, crate::c5::segment_pragma::SegKind::Code);
        if !self.current_func_attrs.saw_inline_specifier {
            self.symbols[id_idx].saw_noninline_def = true;
        }
        // A body trumps any earlier `extern T f();`
        // forward declaration -- the function is now
        // defined in this translation unit.
        self.symbols[id_idx].is_extern_decl = false;

        // `__attribute__((constructor))` / `((destructor))` on
        // any declaration of this name: record it so the emit
        // path lowers it into `.init_array` / `.fini_array` and
        // the VM / JIT run it around `main`. The symbol carries
        // the merged attributes, so a prototype-only attribute
        // reaches this definition.
        if self.symbols[id_idx].is_constructor || self.symbols[id_idx].is_destructor {
            let is_destructor = self.symbols[id_idx].is_destructor;
            self.init_funcs
                .push(crate::badc_codegen::program::InitFunc {
                    name: self.symbols[id_idx].name.clone(),
                    ent_pc,
                    priority: self.symbols[id_idx].init_priority,
                    is_destructor,
                });
        }

        // A parameter named like the function hides it in the body (C99
        // 6.2.1p4); the function-exit cleanup restores the function.
        self.unpark_param(id_idx);
        for (i, &idx) in params.indices.iter().enumerate() {
            self.symbols[idx].val = (i as i64) + param_base;
        }
        ent_pc
    }

    fn copy_by_value_parameters(
        &mut self,
        params: &super::function::ParsedParams,
    ) -> Result<(), C5Error> {
        // C99 6.5.2.2: a struct parameter is passed by value, but the caller pushed
        // its address. Copy it into a fresh local through the struct-copy intrinsic
        // and repoint the symbol, so a body-side `p.field = v` writes the copy.
        for &idx in params.indices.iter() {
            let pty = self.symbols[idx].type_;
            if !is_struct_ty(pty) || struct_ptr_depth(pty) != 0 {
                continue;
            }
            // An SVE parameter is an object of the vector length the entry
            // allocates and fills from its register or the caller's copy.
            if self.sve_type_of(pty).is_some() {
                let ptr_slot = self.reserve_slots(1);
                let size_slot = self.reserve_slots(1);
                let s = &mut self.symbols[idx];
                s.is_vla = true;
                s.vla_ptr_slot = ptr_slot;
                s.vla_size_slot = size_slot;
                s.val = ptr_slot;
                self.uses_alloca_in_current_fn = true;
                continue;
            }
            let slots = self.slots_of_type(pty);
            let param_val = self.symbols[idx].val;
            let local_val = self.reserve_object_slots(pty, slots)?;
            if slots >= 1 {
                self.record_multi_cell_temp(local_val, slots, pty);
            }
            // dst = &local
            self.emit_lea(local_val);
            self.ast_psh();
            // src = *param_slot -- the address the caller pushed
            self.emit_lea(param_val);
            self.mark_emit_other();
            self.mark_emit_other();
            // The symbol now points at the local copy.
            self.symbols[idx].val = local_val;
        }

        // A `float` parameter arrives as the 8-byte `f64::to_bits` of its value,
        // which the body's 4-byte load would read the low half of. Narrow it into
        // a fresh local at entry -- an 8-byte load of the slot through a 4-byte
        // store -- and repoint the symbol at that local.
        for &idx in params.indices.iter() {
            let pty = strip_unsigned(self.symbols[idx].type_);
            if pty != Ty::Float as i64 {
                continue;
            }
            let param_val = self.symbols[idx].val;
            let local_val = self.reserve_slots(1);
            // dst = &local
            self.emit_lea(local_val);
            self.ast_psh();
            // Load the caller-pushed f64::to_bits from
            // the param slot. The full 8-byte load is
            // intentional -- the caller pushed 8 bytes
            // and the f32 information lives across all
            // 8 of them (as an f64).
            self.emit_lea(param_val);
            self.mark_emit_other();
            // Narrow to f32 + write 4 bytes to the local.
            // The rounding is round-to-nearest-ties-to-
            // even, matching `f64 as f32` in Rust and
            // `cvtsd2ss` / `fcvt s, d` on the JIT path.
            self.ast_assign();
            // Symbol now points at the f32-storage local.
            self.symbols[idx].val = local_val;
        }

        // A `long double` wider than `double` takes a local of the platform
        // format the body reads. The callee fills it from the image the
        // convention passes; under `ms_abi`, which has no image descriptor,
        // it converts the binary64 the caller passes in one 8-byte cell.
        if self.target.long_double() != crate::badc_codegen::target::LongDoubleKind::F64 {
            for &idx in params.indices.iter() {
                let pty = self.symbols[idx].type_;
                if !crate::badc_codegen::types::is_long_double_scalar(pty) {
                    continue;
                }
                let slots = self.slots_of_type(pty);
                let local_val = self.reserve_object_slots(pty, slots)?;
                self.record_multi_cell_temp(local_val, slots, pty);
                self.symbols[idx].val = local_val;
            }
        }
        Ok(())
    }

    fn parse_function_body_items(
        &mut self,
        params: &super::function::ParsedParams,
    ) -> Result<(), C5Error> {
        // C99 block-scope: declarations may appear
        // anywhere a statement may. Each iteration
        // either parses a local decl (with optional
        // initializer) into the function's symbol
        // frame, or parses a statement.
        let mut top_level_ids = if self.current_func_attrs.is_naked {
            Vec::new()
        } else {
            self.evaluate_parameter_sizes(params)?
        };
        self.stmt_expr_arena_ranges.clear();
        // The function body's top-level block scope for
        // `__attribute__((cleanup))` variables; cleaned on
        // fall-through (below) and on every `return`.
        self.open_cleanup_scope(false);
        // GNU C local labels declared by the body's top-level
        // block; see `Compiler::resolve_label_name`.
        self.local_label_scopes.open();
        let mut at_block_start = true;
        while self.lex.tk != '}' {
            if self.lex.tk == Token::LocalLabel {
                if !at_block_start {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "`__label__` must appear at the start of its block",
                    ));
                }
                self.parse_local_label_decl()?;
                continue;
            }
            at_block_start = false;
            let attrs = self.parse_block_item_attributes()?;
            if self.lex.tk == '}' {
                break;
            }
            if self.lex.tk == Token::StaticAssert {
                // C11 6.7.10 lets static_assert sit
                // anywhere a declaration may appear,
                // including the function-body top
                // level (and the inner blocks reached
                // through parse_block_stmt).
                self.parse_static_assert()?;
            } else if self.lex.tk == Token::Typedef || self.lex_is_block_decl_start() {
                let item_before = self.ast_stmts_snapshot();
                // C99 6.7.7: a typedef may appear at the function-body top
                // level; `lex_is_block_decl_start` does not cover the
                // `typedef` keyword. A variably modified one stores its
                // array's size.
                if self.lex.tk == Token::Typedef {
                    self.parse_block_typedef()?;
                } else {
                    self.parse_local_decl()?;
                }
                let item_after = self.ast.stmts.len();
                // Skip any statement-expression sub-statements
                // interleaved by an initializer; they are
                // reached through the Decl's `Expr::StmtExpr`.
                for id in item_before..item_after {
                    if self.in_stmt_expr_range(id) {
                        continue;
                    }
                    top_level_ids.push(id as super::super::ast::StmtId);
                }
                self.stmt_expr_arena_ranges
                    .retain(|&(s, _)| s < item_before);
            } else {
                let item_before = self.ast_stmts_snapshot();
                self.stmt_with_attrs(attrs)?;
                let item_after = self.ast.stmts.len();
                let item_id = if item_after > item_before + 1 {
                    self.ast_wrap_stmts_since(item_before)
                } else if item_after > item_before {
                    (item_after - 1) as super::super::ast::StmtId
                } else {
                    continue;
                };
                top_level_ids.push(item_id);
            }
        }
        // Fall-through / implicit return: run the body's
        // top-level `__attribute__((cleanup))` functions in
        // reverse declaration order before the synthetic return.
        for cv in self.innermost_cleanups() {
            let before = self.ast.stmts.len();
            self.push_cleanup_call(&cv);
            for id in before..self.ast.stmts.len() {
                top_level_ids.push(id as super::super::ast::StmtId);
            }
        }
        self.resolve_jumps()?;
        self.inline_unshared_return_exits();
        self.cleanup_scopes.pop();
        self.local_label_scopes.close();
        // The body's own objects end with it, as a nested block's do.
        let mut slots: alloc::vec::Vec<i64> = self
            .scope_bound
            .iter()
            .filter_map(|&i| self.lifetime_slot(i as usize))
            .collect();
        slots.sort_unstable();
        slots.dedup();
        if !slots.is_empty() {
            let pos = self.ast_src_pos();
            let end = self
                .ast
                .push_stmt(super::super::ast::Stmt::ScopeEnd(slots), pos);
            top_level_ids.push(end);
        }
        // Wrap the function's top-level stmts into a
        // Compound and pin it as `ast.body` so the
        // walker has a single tree root to descend
        // without double-walking inner-wrapped stmts.
        let body_root = self.ast_compound(&top_level_ids);
        self.ast.body = Some(body_root);
        Ok(())
    }

    /// Close the body: the dead-store flush and the `FinishedFunction`
    /// record the walker lowers.
    fn finish_function_body(
        &mut self,
        ent_pc: usize,
        params: &super::function::ParsedParams,
        arrival_tys: Vec<i64>,
    ) -> Result<(), C5Error> {
        self.emit_dead_stores_and_flush();
        let n_params = params.indices.len();
        let is_variadic = params.is_variadic;
        // Snapshot per-param types + the local-copy
        // slot the parser allocated for each
        // struct-by-value parameter. The walker
        // replays the C99 6.5.2.2 entry-Mcpy from
        // these so the callee operates on its own
        // copy. Scalar / pointer params end up
        // with `0` in `param_local_slots`; the
        // walker checks the slot and the type both.
        let param_tys: alloc::vec::Vec<i64> = params.types.to_vec();
        let param_local_slots: alloc::vec::Vec<i64> = params
            .indices
            .iter()
            .map(|&idx| {
                let v = self.symbols[idx].val;
                // `val < 0` -> local slot reassigned
                // by the entry-Mcpy emit; preserve
                // it. `val >= 0` -> scalar param
                // still sits in its original slot;
                // record 0 so the walker skips.
                if v < 0 { v } else { 0 }
            })
            .collect();
        let ret_ty_for_finish = self.current_func_return_ty;
        let returns_struct_finish =
            is_struct_value_ty(ret_ty_for_finish) && self.sve_type_of(ret_ty_for_finish).is_none();
        let return_struct_size_finish = if returns_struct_finish {
            self.size_of_type(ret_ty_for_finish) as i64
        } else {
            0
        };

        // With alloca the prologue also reserves the bookkeeping slot just below
        // the regular locals, and the arena above it.
        let regular_locals = self.max_loc_offs.max(self.loc_offs);
        let alloca_top_slot_finish: i64 = if self.uses_alloca_in_current_fn {
            regular_locals + 1
        } else {
            0
        };

        // C99 6.9.1p12: warn when a value-returning function
        // may reach its closing brace without a `return value;`.
        // Run before `ast_finish_function` moves the body AST.
        self.check_non_void_fall_off();
        self.ast_finish_function(
            ent_pc,
            n_params,
            is_variadic,
            param_tys,
            arrival_tys,
            param_local_slots,
            returns_struct_finish,
            return_struct_size_finish,
            ret_ty_for_finish,
            alloca_top_slot_finish,
        );
        let mut restrict_params = 0u64;
        for (p, &idx) in params.indices.iter().enumerate().take(64) {
            let sym = &self.symbols[idx];
            if crate::badc_codegen::types::is_pointer_ty(sym.type_)
                && sym.binding.decl_spelling.outer_restrict
            {
                restrict_params |= 1u64 << p;
            }
        }
        if let Some(ff) = self.finished_functions.last_mut() {
            ff.restrict_params = restrict_params;
        }
        self.current_function_name.clear();
        self.current_func_returns_void = false;
        self.current_func_variadic = false;
        self.current_func_last_param = None;
        if let Some((_, line)) = self.pending_arg_pack.take() {
            return Err(self.compile_err_at(
                Code::INVALID_ARGUMENTS,
                line,
                "`__builtin_va_arg_pack()` is valid only as the last argument of a call",
            ));
        }

        for name in &self.unresolved_gotos {
            if !self.label_is_defined(name) {
                return Err(self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!(
                        "unresolved label: {}",
                        super::emit::label_display_name(name)
                    ),
                ));
            }
        }

        Ok(())
    }

    /// Capture the function's parameters and locals for the debug info
    /// before the scope unwind restores their outer bindings. Returns the
    /// index the unit-wide variable list grew from.
    fn record_function_variables(
        &mut self,
        ent_pc: usize,
        params: &super::function::ParsedParams,
        bound: &[u32],
        param_set: &alloc::collections::BTreeSet<usize>,
    ) -> usize {
        // `variables` accumulates over the whole unit; this
        // function owns exactly the entries appended from here on.
        // Parameters go first, in declaration order (DWARF 5
        // 3.3.4): `bound` is symbol-table order, which follows
        // name interning across the unit, not the prototype.
        let vars_start = self.variables.len();
        let capture_order: alloc::vec::Vec<usize> = params
            .indices
            .iter()
            .copied()
            .chain(
                bound
                    .iter()
                    .map(|&bi| bi as usize)
                    .filter(|i| !param_set.contains(i)),
            )
            .collect();
        for i in capture_order {
            if let Some(info) =
                Self::local_var_info(&self.symbols[i], ent_pc as u64, param_set.contains(&i), 0)
            {
                self.variables.push(info);
            }
        }
        // Block-scoped locals unbound at their block's exit, which the walk
        // over the function's own bindings does not see. Every pending entry
        // belongs to this function: C has no nested function definitions.
        for mut bl in core::mem::take(&mut self.pending_block_locals) {
            bl.function_bc_pc = ent_pc as u64;
            self.variables.push(bl);
        }
        // Stamp the owner on each block-scope static's
        // emission record for the same reason.
        for i in core::mem::take(&mut self.pending_block_static_syms) {
            self.symbols[i].owner_ent_pc = Some(ent_pc as u64);
        }
        vars_start
    }

    fn classify_function_frame(&mut self, vars_start: usize) -> Result<(), C5Error> {
        // A local at frame slot `fp_slot` occupying `cells` cells covers
        // `fp_slot ..= fp_slot + cells - 1`: slot coalescing reserves the interior
        // cells, which carry no slot reference of their own, and scalar promotion
        // reads the list as its candidate set. A struct-by-value parameter keeps
        // its body-visible copy in a negative slot too (C99 6.5.2.2), so the test
        // is `fp_slot < 0`, not `!is_parameter`.
        let mut multi_cell: Vec<(i64, i64)> = Vec::new();
        // Stack-protector classification of the same declared
        // objects: what the `-fstack-protector*` modes select on.
        let mut ssp = crate::badc_codegen::ir::SspFacts {
            addr_taken: self.func_local_addr_taken,
            dynamic_alloca: self.uses_alloca_in_current_fn,
            ..Default::default()
        };
        // The objects a protected frame orders above the rest: the
        // per-object `has_array`, kept per slot rather than folded into
        // the function's facts.
        let mut array_slots: Vec<i64> = Vec::new();
        let mut vector_objects: Vec<i64> = core::mem::take(&mut self.vector_temps);
        for v in &self.variables[vars_start..] {
            if v.has_frame_slot() && v.fp_slot < 0 {
                // An array of unknown or zero length has no element cells.
                let array_size = v.array_size.max(0);
                if array_size == 0
                    && crate::badc_codegen::types::is_vector_ty(&self.structs, v.type_tag)
                    && !vector_objects.contains(&v.fp_slot)
                {
                    vector_objects.push(v.fp_slot);
                }
                let cells = self.local_storage_slots(v.type_tag, array_size);
                let aggregate = is_struct_value_ty(v.type_tag) || array_size > 0;
                if cells > 1 || (cells == 1 && aggregate) {
                    multi_cell.push((v.fp_slot, cells));
                }
                let facts = crate::badc_codegen::types::ssp_classify(
                    &self.structs,
                    v.type_tag,
                    array_size,
                    v.array_dims.len() > 1,
                    &|t| self.size_of_type(t),
                );
                if facts.has_array && !array_slots.contains(&v.fp_slot) {
                    array_slots.push(v.fp_slot);
                }
                ssp.merge(facts);
            }
        }
        // Multi-cell temporaries the parser allocated without a
        // symbol (struct call results, parameter copies, compound
        // literals); these never appear in the variable list.
        multi_cell.extend_from_slice(&self.multi_cell_temps);
        for &slot in &self.array_temps {
            if !array_slots.contains(&slot) {
                array_slots.push(slot);
            }
        }
        let over_aligned = core::mem::take(&mut self.func_over_aligned);
        if let Some(ff) = self.finished_functions.last_mut() {
            ff.multi_cell_slots = multi_cell;
            ff.array_slots = array_slots;
            ff.vector_objects = vector_objects;
            ff.over_aligned_slots = over_aligned;
            ff.ssp = ssp;
        }
        Ok(())
    }

    fn warn_unused_function_bindings(
        &mut self,
        bound: &[u32],
        param_set: &alloc::collections::BTreeSet<usize>,
    ) {
        // The function's own bindings only: an inner block reports its locals at
        // its own exit. Runs before the scope unwind, which overwrites the class
        // this test reads.
        enum UnusedKind {
            Variable,
            Parameter,
            ValueSet,
        }
        let mut unused: Vec<(u32, Site, String, UnusedKind)> = Vec::new();
        for &bi in bound {
            let i = bi as usize;
            let sym = &self.symbols[i];
            if sym.class != Token::Loc as i64
                || !sym.binding.decl_in_user_source
                || sym.binding.address_escaped
                || sym.binding.was_read
                || sym.binding.maybe_unused
                || sym.name.is_empty()
            {
                continue;
            }
            let is_param = param_set.contains(&i);
            // sym.val < 0 -> stack-frame local
            // sym.val >= 2 -> parameter slot
            // (slots 0/1 are reserved for caller's
            // saved rbp / saved-ret-addr; never
            // user-visible names)
            if !is_param && sym.val >= 0 {
                continue;
            }
            // `was_referenced` separates "never mentioned" from "mentioned, but every
            // mention was a write" -- the dead-store case. A parameter is written at
            // call entry, so it takes the unused-parameter diagnostic instead.
            let kind = if sym.binding.was_referenced && sym.binding.was_written && !is_param {
                UnusedKind::ValueSet
            } else if is_param {
                UnusedKind::Parameter
            } else {
                UnusedKind::Variable
            };
            let b = &sym.binding;
            unused.push((b.decl_seq, b.decl_site(), sym.name.clone(), kind));
        }
        unused.sort_by_key(|u| u.0);
        for (_, at, name, kind) in unused {
            let (code, msg) = match kind {
                UnusedKind::Variable => (
                    Code::UNUSED_VARIABLE,
                    alloc::format!("unused variable `{name}`"),
                ),
                UnusedKind::Parameter => (
                    Code::UNUSED_PARAMETER,
                    alloc::format!("unused parameter `{name}`"),
                ),
                UnusedKind::ValueSet => (
                    Code::UNUSED_BUT_SET_VARIABLE,
                    alloc::format!("variable `{name}` set but never used"),
                ),
            };
            self.warn_at(code, at, msg);
        }
        // Drain dead-store entries for this function's
        // locals via the shared helper -- a store that
        // reaches function exit without an intervening
        // read or branch is unambiguously dead.
        self.emit_dead_stores_and_flush();
        // Block-scope locals (`Loc`), `static` locals
        // (promoted to `Glo` but block-scoped) and an
        // `extern` that converted a bound file-scope name
        // all unbind at function exit so the outer binding
        // of the same name reappears.
    }

    /// Bind the declarator as an object: linkage and attributes, then the
    /// storage its definition reserves and the initializer that fills it
    /// (C99 6.9.2).
    fn define_file_scope_object(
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
        let dll = super::dllimport::DllImportDecl {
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
    pub(super) fn place_by_segment_pragma(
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
    fn check_thread_local_align(&self, want_align: usize, line: usize) -> Result<(), C5Error> {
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
    pub(super) fn note_static_align(&mut self, align: usize, line: usize) {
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
    pub(super) fn object_storage_bytes(&self, ty: i64, array_size: i64) -> i64 {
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

    /// C99 6.9.2p2: a tentative definition defines its object with the type
    /// the unit ends with. Each object declared while its type was
    /// incomplete is sized with that type; an aggregate tag the unit never
    /// completes leaves it without a size (6.9.2p3), reported at the
    /// declarator's own line.
    fn complete_tentative_definitions(&mut self) -> Result<(), C5Error> {
        for (id_idx, sid, line) in core::mem::take(&mut self.pending_incomplete_objects) {
            let tag = &self.structs[sid];
            if !tag.is_complete && tag.enum_underlying.is_none() && !self.is_ms_forward_enum(sid) {
                let name = self.symbols[id_idx].name.clone();
                return Err(self.compile_err_at(
                    Code::INVALID_DECLARATION,
                    line,
                    format!("object `{name}` has incomplete type"),
                ));
            }
            self.size_tentative_definition(id_idx, line)?;
        }
        Ok(())
    }

    /// Size a tentative definition by its completed type. Its declarator
    /// reserved storage for the incomplete type; when the completed type
    /// needs more bytes or a stricter boundary, the object takes fresh
    /// storage. The references already made to the old slot are rebased at
    /// finalize, and a `_Thread_local` access reads the symbol's offset when
    /// it is lowered.
    fn size_tentative_definition(&mut self, id_idx: usize, line: usize) -> Result<(), C5Error> {
        let s = &self.symbols[id_idx];
        if s.class != Token::Glo as i64 || !s.defined_here || s.has_initializer || s.is_alias {
            return Ok(());
        }
        let (ty, thread_local) = (s.type_, s.is_thread_local);
        let bytes = self.object_storage_bytes(ty, s.array_size);
        let want = (s.data_align.max(1) as usize).max(self.align_of_type(ty));
        let align = self.data_placement_align(ty, want, bytes, s.array_size > 0);
        let s = &mut self.symbols[id_idx];
        s.data_align = want as i64;
        if bytes <= s.reserved_data_bytes && s.val % align as i64 == 0 {
            return Ok(());
        }
        let fresh = if thread_local {
            self.check_thread_local_align(align, line)?;
            self.reserve_thread_local_zero_bytes(align, bytes as usize)
        } else {
            let s = &self.symbols[id_idx];
            let off = match s.storage_is_const || s.section_name.is_some() {
                true => self.reserve_data_bytes(DataStore::Static, align, bytes as usize),
                false => self.reserve_zero_bytes(align, bytes as usize),
            };
            self.note_global_relocated(id_idx, true, off);
            off
        };
        self.symbols[id_idx].val = fresh;
        self.symbols[id_idx].reserved_data_bytes = bytes;
        Ok(())
    }

    /// Place each object alias on its target's storage, which is final once
    /// the unit is complete.
    fn place_object_aliases(&mut self) {
        for &(alias, target) in &self.object_aliases {
            self.symbols[alias].val = self.symbols[target].val;
        }
    }

    /// Give external linkage to the names a file-scope `asm(".globl name");`
    /// declared. Applied once the unit is complete: the directive may precede
    /// the definition it names.
    fn resolve_file_scope_asm_globl(&mut self) {
        for name in core::mem::take(&mut self.pending_asm_globl) {
            for s in self.symbols.iter_mut() {
                if s.name == name && s.defined_here {
                    s.linkage = crate::badc_codegen::symbol::Linkage::External;
                }
            }
        }
    }

    /// `#pragma weak`: a name binds weak as `.weak` does; `name = target` is a weak alias.
    fn apply_pragma_weak(&mut self) -> Result<(), C5Error> {
        use crate::badc_codegen::symbol::Linkage;
        for (name, target) in core::mem::take(&mut self.pragma_weak) {
            if self.asm_bound_names[0].insert(name.clone()) {
                self.asm_weak_names.push(name.clone());
            }
            let Some(target) = target else {
                continue;
            };
            let decl = self.symbols.iter().position(|s| {
                s.link_name() == name
                    && s.linkage == Linkage::External
                    && (s.class == Token::Fun as i64 || s.class == Token::Glo as i64)
            });
            let Some(idx) = decl else {
                Self::set_alias(&mut self.asm_sym_sets, &name, &target, 0);
                continue;
            };
            if self.symbols[idx].defined_here && !self.symbols[idx].is_extern_decl {
                let text = format!("`#pragma weak {name} = {target}` names a definition");
                return Err(self.compile_err(Code::INVALID_DECLARATION, text));
            }
            let is_object = self.symbols[idx].class == Token::Glo as i64;
            self.symbols[idx].is_weak = true;
            self.symbols[idx].is_alias = true;
            self.pending_aliases.push((idx, target, is_object));
        }
        Ok(())
    }

    /// A file-scope `asm(".weak name");` binds the name weak, as the attribute does.
    fn resolve_file_scope_asm_weak(&mut self) {
        for name in &self.asm_weak_names {
            for s in self.symbols.iter_mut() {
                if s.linkage == crate::badc_codegen::symbol::Linkage::External
                    && s.link_name() == name
                {
                    s.is_weak = true;
                }
            }
        }
    }

    /// Bind aliases whose target had not been defined when the declarator was
    /// parsed. The target must be defined in this unit: an alias to an
    /// undefined symbol has no address to share. A weak function alias is
    /// interposable, so its references never bind to the target's body:
    /// the symbol stays an external reference (the extern-import pass
    /// routes it by name) while the alias record still emits the weak
    /// definition at the target's address.
    fn resolve_pending_aliases(&mut self) -> Result<(), C5Error> {
        for (id_idx, target, is_object) in core::mem::take(&mut self.pending_aliases) {
            let want = if is_object { Token::Glo } else { Token::Fun } as i64;
            let tgt = self.resolved_alias_target(&target, want);
            let Some(tgt) = tgt else {
                let kind = if is_object { "an object" } else { "a function" };
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("alias target `{target}` is not {kind} defined in this unit"),
                ));
            };
            self.symbols[tgt].binding.was_referenced = true;
            if !is_object && self.symbols[id_idx].is_weak {
                let name = self.symbols[id_idx].link_name().into();
                self.function_aliases
                    .push(crate::badc_codegen::program::FunctionAlias {
                        name,
                        target,
                        bind: crate::badc_codegen::program::AliasBind::Weak,
                        addend: 0,
                    });
                continue;
            }
            // References to an extern declaration's storage move onto the target's.
            self.note_global_relocated(id_idx, is_object, self.symbols[tgt].val);
            self.symbols[id_idx].val = self.symbols[tgt].val;
            self.symbols[id_idx].defined_here = true;
            self.symbols[id_idx].is_extern_decl = false;
            if is_object {
                self.object_aliases.push((id_idx, tgt));
            } else {
                let name = self.symbols[id_idx].link_name().into();
                let bind = alias_bind(&self.symbols[id_idx]);
                self.function_aliases
                    .push(crate::badc_codegen::program::FunctionAlias {
                        name,
                        target,
                        bind,
                        addend: 0,
                    });
            }
        }
        Ok(())
    }

    /// An alias denotes this unit's body of its target, though the link may
    /// give the target's name another. A reference that bound to a weak
    /// target's entry would carry that name, so it stays one to the alias.
    fn unbind_aliases_of_weak_functions(&mut self) {
        let weak: alloc::collections::BTreeSet<i64> = (self.symbols.iter())
            .filter(|s| s.is_fun_entity() && s.is_weak_definition() && !s.is_alias)
            .map(|s| s.val)
            .collect();
        for s in &mut self.symbols {
            if s.is_alias && s.is_fun_entity() && s.defined_here && weak.contains(&s.val) {
                s.defined_here = false;
            }
        }
    }

    /// Symbol index the alias target `name` resolves to: a defined symbol
    /// of class `want`, following function-alias records so an alias whose
    /// target is itself an (unbound weak) alias reaches the chain's
    /// defined end.
    fn resolved_alias_target(&self, name: &str, want: i64) -> Option<usize> {
        let mut name = name;
        for _ in 0..=self.function_aliases.len() {
            if let Some(i) = self
                .symbols
                .iter()
                .position(|s| s.link_name() == name && s.class == want && s.defined_here)
            {
                return Some(i);
            }
            name = &self
                .function_aliases
                .iter()
                .find(|a| a.name == name)?
                .target;
        }
        None
    }

    /// `-fvisibility=` for each external definition whose visibility no
    /// attribute or pragma states; declarations keep default.
    fn apply_default_visibility(&mut self) {
        use crate::badc_codegen::symbol::Linkage;
        let Some(vis) = self.default_visibility else {
            return;
        };
        for sym in self.symbols.iter_mut() {
            let named = sym.class == Token::Fun as i64 || sym.class == Token::Glo as i64;
            if named
                && sym.defined_here
                && sym.linkage == Linkage::External
                && !sym.visibility_stated
            {
                sym.visibility = Some(vis);
            }
        }
    }

    /// Settle every function's inline linkage once the unit's last
    /// file-scope declaration has been censused.
    ///
    /// C99 6.7.4p6: when all of a function's file-scope declarations
    /// include `inline` without `extern`, the definition here is an
    /// inline definition and provides no external definition; the
    /// program's external definition, if it needs one, comes from
    /// another unit. GNU89 inverts that: `extern inline` is the
    /// inline-only form and a plain `inline` provides the external
    /// definition. `static` is internal in both and is decided first.
    ///
    /// An inline definition takes internal linkage, so it is neither
    /// exported nor a dead-code root: an unreferenced one drops, and a
    /// reference the inliner did not absorb binds to the unit-local
    /// copy rather than to an undefined symbol. C99 6.7.4p6 states that
    /// choice outright ("provides an alternative to an external
    /// definition, which a translator may use to implement any call to
    /// the function in the same translation unit"). badc's inliner runs
    /// only under `-O` and declines a body its candidate filter rejects,
    /// so the copy is what keeps those calls resolvable.
    ///
    /// That license covers calls, not the address. The name keeps
    /// external linkage, so C99 6.2.2p2 requires `&f` to denote one
    /// function program-wide. The body is therefore emitted under
    /// `Symbol::inline_body_name`, a name no C identifier can spell, and
    /// the identifier stays an undefined external reference that every
    /// address site relocates against. A unit that only calls the
    /// function needs no such reference and links as before.
    ///
    /// With the Microsoft extensions neither model applies, as for MSVC in C:
    /// an inline function of external linkage, unless `gnu_inline`, is
    /// emitted by each unit that references it as an `IMAGE_COMDAT_SELECT_ANY`
    /// definition, kept unreferenced only when a declaration says `extern`.
    fn resolve_inline_linkage(&mut self) {
        use crate::badc_codegen::symbol::{Linkage, inline_definition};
        let model = self.inline_model;
        let microsoft = self.target.ms_extensions();
        for sym in self.symbols.iter_mut() {
            if sym.pick_any && !(sym.class == Token::Glo as i64 && sym.defined_here) {
                sym.pick_any = false;
            }
            sym.is_weak |= sym.pick_any;
            // Only names this unit declared at file scope; the census
            // bits are the record of that, and symbols the parser
            // synthesizes keep whatever linkage they were built with.
            let declared =
                sym.saw_noninline_decl || sym.saw_plain_inline_decl || sym.saw_extern_inline_decl;
            if sym.class != Token::Fun as i64 || sym.saw_static_decl || !declared {
                continue;
            }
            let inline = sym.saw_plain_inline_decl || sym.saw_extern_inline_decl;
            if microsoft && inline && !sym.is_gnu_inline {
                sym.is_inline_definition = false;
                sym.linkage = Linkage::External;
                sym.pick_any = sym.defined_here;
                sym.is_weak |= sym.pick_any;
                sym.discardable = sym.defined_here && !sym.saw_extern_decl;
                continue;
            }
            sym.is_inline_definition = inline_definition(sym, model);
            sym.linkage = if sym.is_inline_definition {
                Linkage::Internal
            } else {
                Linkage::External
            };
            // `.` cannot occur in a C identifier, so the body name
            // collides with nothing the source can declare.
            if sym.is_inline_definition && sym.defined_here {
                sym.inline_body_name = Some(alloc::format!("{}.inline", sym.link_name()));
            }
        }
    }

    /// Emit one `unused function` diagnostic per defined-here
    /// Token::Fun whose `was_referenced` flag is still false and
    /// whose `linkage` is `Internal`. C99 6.2.2: a `static`
    /// file-scope function is reachable only from the current
    /// translation unit, so an unreferenced one really is dead
    /// code. External-linkage functions cannot be flagged here --
    /// another TU may call them through the link-unit symbol
    /// table; the linker is responsible for the cross-TU
    /// reachability check. Names starting with `_` are suppressed. A
    /// `static` `main` is no program entry, so it is reported like any
    /// other.
    fn warn_unused_static_functions(&mut self) {
        use crate::badc_codegen::symbol::Linkage;
        // A `__attribute__((constructor))` / `((destructor))` function
        // has no in-source call site but runs at startup / exit, so it is
        // not unused.
        let init_names: alloc::collections::BTreeSet<&str> =
            self.init_funcs.iter().map(|f| f.name.as_str()).collect();
        let mut unused: Vec<(u32, Site, String)> = Vec::new();
        for sym in self.symbols.iter() {
            if sym.class != Token::Fun as i64
                || !sym.defined_here
                || sym.linkage != Linkage::Internal
                // An inline definition is internal but externally
                // declared; another unit may still call the name. No
                // `inline` function is reported: headers define them
                // for their includers to call or not.
                || sym.is_inline_definition
                || sym.saw_plain_inline_decl
                || sym.saw_extern_inline_decl
                || sym.binding.was_referenced
                || !sym.binding.decl_in_user_source
                || sym.name.is_empty()
                || sym.is_used
                || sym.binding.maybe_unused
                || init_names.contains(sym.name.as_str())
            {
                continue;
            }
            let b = &sym.binding;
            unused.push((b.decl_file, b.decl_site(), sym.name.clone()));
        }
        // The unit is parsed, so each report names its declaration's file.
        for (file, at, name) in unused {
            let file = self.source_files[file as usize].clone();
            let msg = alloc::format!("unused function `{name}`");
            self.warn_at_file(Code::UNUSED_FUNCTION, &file, at, msg);
        }
    }

    /// Move the `weak` / `used` / `constructor` / `destructor` /
    /// `visibility` / `section("name")` attribute carriers collected for
    /// the current declarator onto its symbol. Shared by the function and
    /// file-scope-object paths; the object writers and the body-open
    /// `InitFunc` registration read the fields off the symbol, so an
    /// attribute written on a prototype reaches the later definition.
    pub(super) fn weak_not_public(&self, name: &str) -> C5Error {
        let text = format!("weak declaration of `{name}` must be public");
        self.compile_err(Code::INVALID_DECLARATION, text)
    }

    pub(super) fn apply_symbol_attributes(&mut self, id_idx: usize) -> Result<(), C5Error> {
        self.settle_deprecated(Some(id_idx));
        if self.pending.attrs.weak {
            // A weak name is one the link may bind elsewhere, so it has
            // external linkage: not a function declared `static`, nor an
            // object with internal linkage.
            let s = &self.symbols[id_idx];
            let internal = match s.class == Token::Fun as i64 {
                true => s.saw_static_decl,
                false => s.linkage == crate::badc_codegen::symbol::Linkage::Internal,
            };
            if internal {
                return Err(self.weak_not_public(&s.name.clone()));
            }
            self.symbols[id_idx].is_weak = true;
        }
        // Settled once the unit ends: only an object this unit defines is.
        if self.pending.attrs.selectany {
            self.symbols[id_idx].pick_any = true;
        }
        if self.pending.attrs.used {
            self.symbols[id_idx].is_used = true;
        }
        if self.pending.attrs.maybe_unused {
            self.symbols[id_idx].binding.maybe_unused = true;
        }
        if self.pending.attrs.constructor {
            self.symbols[id_idx].is_constructor = true;
        }
        if self.pending.attrs.destructor {
            self.symbols[id_idx].is_destructor = true;
        }
        if let Some(p) = self.pending.attrs.init_priority {
            self.symbols[id_idx].init_priority = Some(p);
        }
        // Sticky like the rest: `gnu_inline` on any declaration selects
        // the GNU89 model for the name, whichever side of the declarator
        // the attribute was written on.
        if self.pending.attrs.is_gnu_inline {
            self.symbols[id_idx].is_gnu_inline = true;
        }
        // An explicit `visibility` attribute states the answer; without one
        // the enclosing `#pragma GCC visibility` extent supplies it.
        if let Some(visibility) = self
            .pending
            .attrs
            .visibility
            .or_else(|| self.lex.visibility())
        {
            let sym = &mut self.symbols[id_idx];
            sym.visibility_stated = true;
            if visibility.is_some() {
                sym.visibility = visibility;
            }
        }
        if let Some(sec) = self.pending.attrs.section.take() {
            self.symbols[id_idx].section_name = Some(sec);
        }
        if let Some(m) = self.pending.attrs.import_module.take() {
            self.symbols[id_idx].wasm_import_module = Some(m);
        }
        if let Some(n) = self.pending.attrs.import_name.take() {
            self.symbols[id_idx].wasm_import_name = Some(n);
        }
        if let Some(e) = self.pending.attrs.export_name.take() {
            self.symbols[id_idx].wasm_export_name = Some(e);
        }
        if let Some(d) = self.pending.attrs.call_diagnostic.take() {
            self.symbols[id_idx].call_diagnostic = Some(d);
        }
        if let Some(area) = self.pending.attrs.patchable_entry.take() {
            self.symbols[id_idx].patchable_function_entry = Some(area);
        }
        // Each declaration's adds to the name's.
        let nonnull = core::mem::take(&mut self.pending.attrs.nonnull);
        let sym = &mut self.symbols[id_idx];
        for n in nonnull {
            if !sym.nonnull.iter().any(|m| m.0 == n.0) {
                sym.nonnull.push(n);
            }
        }
        if let Some(at) = self.pending.attrs.returns_nonnull.take() {
            sym.returns_nonnull.get_or_insert(at);
        }
        if self.pending.attrs.no_instrument {
            self.symbols[id_idx].no_instrument_function = true;
        }
        if self.pending.attrs.no_stack_protector {
            self.symbols[id_idx].no_stack_protector = true;
        }
        if self.pending.attrs.is_noinline {
            self.symbols[id_idx].is_noinline = true;
        }
        if self.pending.attrs.returns_twice {
            self.symbols[id_idx].is_returns_twice = true;
        }
        Ok(())
    }
}

/// Binding a `__attribute__((alias))` declarator's symbol takes: its own
/// linkage, `__attribute__((weak))` overriding.
fn alias_bind(
    sym: &crate::badc_codegen::symbol::Symbol,
) -> crate::badc_codegen::program::AliasBind {
    use crate::badc_codegen::program::AliasBind;
    if sym.is_weak {
        AliasBind::Weak
    } else if sym.linkage == crate::badc_codegen::symbol::Linkage::Internal {
        AliasBind::Local
    } else {
        AliasBind::Global
    }
}
