//! File-scope declarations.
//!
//! [`Compiler::run_compile`] is the outer loop of the parser: each
//! iteration takes one top-level item -- a `_Static_assert`, a file-scope
//! `asm`, or a declaration -- and the declaration path parses the
//! specifiers through the shared `decl_base`, then binds each declarator
//! as a typedef, a function or an object.

mod functions;
mod objects;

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
            || self.quals.is_const_object_ty(ty)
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
            ty = self.quals.add_object_const(ty);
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
        self.note_untagged_typedef(id_idx);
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
