//! Compiler construction, translation-unit compilation, and program assembly.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_codegen::library_fns::LibraryFn;

use super::{
    C5Error, Code, CompileOptions, Compiler, DeclAttrs, Diagnostic, FpContract, LaxVectors, Level,
    Lexer, LocalLabelScopes, Pending, PpReuse, Preprocessor, Program, StructDef, Target, Token,
    jumps, lexer, replace_word, staged, type_layout, types, zig_record,
};

/// Objects moved off their tentative reservation, as `(old offset, reserved
/// bytes, new offset)`. Reuses the compaction pass's offset surface so both
/// rebases reach the same fields.
struct RelocatedGlobals(Vec<(i64, i64, i64)>);

impl RelocatedGlobals {
    fn shift(&self, off: i64) -> i64 {
        match self
            .0
            .iter()
            .find(|&&(old, bytes, _)| off >= old && off < old + bytes)
        {
            Some(&(old, _, new)) => new + (off - old),
            None => off,
        }
    }
}

impl crate::badc_codegen::layout::DataRemap for RelocatedGlobals {
    /// Every offset is a candidate: an object outside the move table
    /// shifts by zero.
    fn in_data(&self, _off: i64) -> bool {
        true
    }

    fn remap(&self, off: i64, _anchor: i64) -> Option<i64> {
        Some(self.shift(off))
    }

    fn remap_span(&self, lo: i64, hi: i64) -> Option<(i64, i64)> {
        Some((self.shift(lo), self.shift(lo) + (hi - lo)))
    }
}

impl Compiler {
    /// Assemble one assembly source unit for `target`, yielding the program the
    /// object writers consume. The unit routes through the same
    /// section-directive engine as a file-scope `asm("...")`, so the two
    /// accept the same constructs and diagnose the rest identically, each
    /// error at its source line.
    pub fn assemble(text: &str, target: Target, opts: CompileOptions) -> Result<Program, C5Error> {
        let label = opts.source_label.clone();
        let (text, lines) = crate::badc_codegen::asm::AsmSourceMap::read(text, &label);
        // No C source and no retry state: the auto-include retry rebuilds
        // from the source string, which would drop the ingested unit.
        let mut this = Self::build("", target, opts);
        // A row at the level its code resolves to; an ignored warning is none.
        let diagnostic = |sink: &crate::badc_codegen::diag::Sink,
                          e: crate::badc_codegen::asm::AsmError| {
            let loc = lines.loc(e.line);
            let level = match e.is_error() {
                true => Level::Error,
                false => sink.level(e.code, loc.as_ref()),
            };
            let text = crate::badc_codegen::asm::source_message(&e.text);
            let d = match loc {
                Some(loc) => Diagnostic::new(e.code, level, Some(loc), text),
                None => Diagnostic::new(e.code, level, None, alloc::format!("{label}: {text}")),
            };
            let d = e.invoked_at.iter().fold(d, |d, &line| {
                d.with_note(lines.loc(line), "macro invoked from here")
            });
            (level != Level::Ignore).then_some(d)
        };
        match this.ingest_file_scope_asm(&text, false) {
            Ok(warnings) => {
                for e in warnings {
                    if let Some(d) = diagnostic(&this.sink, e) {
                        this.sink.record(d);
                    }
                }
            }
            Err(rows) => {
                let rows = rows.0.into_iter();
                let rows = rows.filter_map(|e| diagnostic(&this.sink, e));
                return Err(C5Error::Compile(rows.collect()));
            }
        }
        let mut program = this.compile_one_pass()?;
        // The reserved `.data` prefix keeps a c5 global's address away from
        // the null pointer. An assembled unit has no C source and so no c5
        // global; every byte it defines lives in an asm section, leaving the
        // prefix as eight bytes of `.data` the source does not define.
        program.data.clear();
        Ok(program)
    }

    /// Construct a compiler with the full set of preprocessor /
    /// driver knobs bundled into a [`CompileOptions`] struct.
    /// This is the single shared implementation behind every
    /// `Compiler::new` and `Compiler::with_target` callable;
    /// callers that need `-D` / `-I` / `-include` / source-label
    /// / `-H` flags reach for this directly.
    ///
    /// Preprocessor failures (unterminated `#if`, duplicate
    /// `#else`, ...) are stored on the struct and surfaced when
    /// [`Self::compile`] runs -- this keeps the construction API
    /// infallible so the `Compiler::new(src).compile()` shape
    /// every existing caller uses keeps working.
    pub fn with_options(source: String, target: Target, opts: CompileOptions) -> Self {
        // The retry re-runs the compile from this source, so it is kept
        // rather than copied; only the options, which the retry extends
        // with a force-include, need a copy. Recording for pass reuse is
        // skipped when the retry is off for every name.
        let retry_opts = opts.clone();
        let record = !(opts.library_headers_withdrawn()
            || opts.freestanding
            || opts.no_builtin
            || opts.preprocessed
            || opts.zig_translate);
        let source = alloc::sync::Arc::new(source);
        let mut this = Self::build_recording(&source, target, opts, record);
        this.unit_text = Some(source.clone());
        this.retry_state = Some((source, retry_opts));
        this
    }

    fn build(source: &str, target: Target, opts: CompileOptions) -> Self {
        Self::build_recording(source, target, opts, false)
    }

    /// Run the preprocessor and construct the compiler. With `record`,
    /// the run additionally captures the reuse state the auto-include
    /// retry consults ([`Self::build_retry`]).
    fn build_recording(source: &str, target: Target, opts: CompileOptions, record: bool) -> Self {
        // Run the preprocessor first so we know the
        // `#pragma binding(...)` set before seeding the symbol
        // table. The bindings come from whichever standard headers
        // the source `#include`s (or doesn't); a fixture that needs
        // `printf` but skips `<stdio.h>` will fail with a clear
        // "no `#pragma binding(... ::printf, ...)` is in scope"
        // error out of the codegen's import resolver, not a
        // mysterious link-time mismatch.
        let mut pp = Self::configure_preprocessor(target, &opts);
        #[cfg(feature = "codegen_test")]
        let pp_start = std::time::Instant::now();
        let (preprocessed, pp_reuse, deferred_error) = if record {
            match pp.process_recording(source) {
                Ok((s, cache)) => (s, Some(cache), None),
                Err(e) => (String::new(), None, Some(e)),
            }
        } else {
            match pp.process(source) {
                Ok(s) => (s, None, None),
                Err(e) => (String::new(), None, Some(e)),
            }
        };
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_TIME_PASSES").is_ok() {
            eprintln!("pass: preprocess -- {}us", pp_start.elapsed().as_micros());
        }
        let mut this = Self::finish_build(pp, preprocessed, deferred_error, target, opts);
        this.pp_reuse = pp_reuse;
        this
    }

    /// One auto-include retry pass: reuse the recorded first pass when
    /// the appended force-include provably cannot change it, else run a
    /// full build from source.
    fn build_retry(
        source: &str,
        target: Target,
        opts: CompileOptions,
        prior: Option<&PpReuse>,
    ) -> Self {
        if let Some(prior) = prior {
            let mut pp = Self::configure_preprocessor(target, &opts);
            #[cfg(feature = "codegen_test")]
            let pp_start = std::time::Instant::now();
            if let Some(text) = pp.process_reusing(prior) {
                #[cfg(feature = "codegen_test")]
                if std::env::var("BADC_TIME_PASSES").is_ok() {
                    eprintln!(
                        "pass: preprocess (source pass reused) -- {}us",
                        pp_start.elapsed().as_micros()
                    );
                }
                return Self::finish_build(pp, text, None, target, opts);
            }
        }
        Self::build(source, target, opts)
    }

    /// Construct the compiler from a finished preprocessor run.
    fn finish_build(
        mut pp: Preprocessor,
        preprocessed: String,
        deferred_error: Option<C5Error>,
        target: Target,
        opts: CompileOptions,
    ) -> Self {
        // Debug knob: when BADC_DUMP_PP is set, write the post-
        // preprocessor source to /tmp/badc-pp.c so the exact token
        // stream the lexer is about to see can be inspected. Read
        // only under the `codegen_test` feature so a production build
        // never consults the environment.
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_DUMP_PP").is_ok() {
            let _ = std::fs::write("/tmp/badc-pp.c", &preprocessed);
        }
        let zig = opts
            .zig_translate
            .then(|| zig_record::ZigRecord::new(pp.logged_macros()));
        let mut dylibs = pp.dylibs;
        for spec in &mut dylibs {
            (spec.bindings).retain(|b| !opts.link_defined_fns.contains(&b.local_name));
        }
        let pending_exports = pp.exports;
        let pragma_weak = pp.weak_pragmas;
        // The preprocessor's diagnostics head the unit's, and the pragmas
        // it recorded are keyed on byte offsets into `preprocessed`, which
        // is what the lexer reads, so they govern the parser's as well.
        let pp_diagnostics = pp.sink.take();
        let pp_control = pp.sink.into_control();
        let pp_include_records = pp.include_records;
        let pp_system_headers = pp.system_headers;
        let pp_entrypoint = pp.entrypoint;
        let pp_subsystem = pp.subsystem;
        let pp_default_libs = pp.default_libs;
        let pp_linker_directives = pp.linker_directives;
        let pp_intrinsics = pp.intrinsics;
        let pp_functions = pp.functions;
        let pp_unresolved_intrinsics = pp.unresolved_intrinsics;

        let mut symbols = Vec::new();
        let mut symbol_index = lexer::SymbolIndex::new();
        let shadowed = lexer::init_symbols(&mut symbols, &mut symbol_index, &dylibs);
        if opts.std.c23_keywords() {
            lexer::init_c23_keywords(&mut symbols, &mut symbol_index);
        }
        if target.ms_extensions() {
            lexer::init_ms_keywords(&mut symbols, &mut symbol_index);
        }
        // The dead-store bookkeeping is a cost the parser pays only when
        // the row reports somewhere, which a pragma decides as much as
        // the command line does.
        let warn_dead_store = opts.diag.level(crate::badc_codegen::diag::Code::DEAD_STORE)
            != crate::badc_codegen::diag::Level::Ignore
            || pp_control.may_report(crate::badc_codegen::diag::Code::DEAD_STORE);
        let mut sink = crate::badc_codegen::diag::Sink::new(opts.diag_config(), pp_control);
        for d in pp_diagnostics {
            sink.record(d);
        }
        for b in shadowed {
            sink.emit(
                crate::badc_codegen::diag::Code::SHADOWED_BINDING,
                None,
                format!(
                    "`#pragma binding({}::{}, \"{}\")` is shadowed by an earlier \
                     binding from `{}`; the later binding is ignored. Remove or \
                     reorder one of the two.",
                    b.dylib, b.local_name, b.real_symbol, b.kept_dylib
                ),
            );
        }

        // Pointers are data offsets in the interpreter and in constant
        // folding, so no object may sit at offset 0, the null pointer.
        let data: Vec<u8> = alloc::vec![0u8; crate::badc_codegen::layout::DATA_GUARD];

        let lex = {
            let mut l = Lexer::new(preprocessed);
            l.column_places = core::mem::take(&mut pp.column_places);
            l.literal_macros = core::mem::take(&mut pp.literal_macros);
            // Wide literals take their element width, and `L'...'` its
            // type, from the target's `wchar_t`.
            let wchar = target.wchar_type(opts.short_wchar);
            l.wchar_bytes = wchar.bytes;
            l.wchar_signed = wchar.signed;
            l.char_signed = opts.plain_char_signed(target);
            l.ms_int_suffixes = target.ms_extensions();
            l.long_double = target.long_double();
            l.fp_contract_default = opts.fp_contract == FpContract::On;
            l.fp_contract = l.fp_contract_default;
            l
        };
        Self {
            lex,
            symbols,
            symbol_index,
            scope_bound: Vec::new(),
            block_scopes: Vec::new(),
            param_list_scopes: 0,
            deferred_error,
            dylibs,
            warned_string_overruns: alloc::collections::BTreeSet::new(),
            operand_start: 0,
            value_start: crate::badc_codegen::diag::Site::default(),
            stmt_start: None,
            array_elem_fn: None,
            measuring_init: false,
            linked_entities: crate::hash::HashMap::default(),
            target,
            biggest_align: if target.is_x86_64() {
                i64::from(opts.x86_features.biggest_alignment())
            } else {
                16
            },
            macos_min: opts.macos_min.unwrap_or(11 << 16),
            next_ent_pc: 0,
            data,
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            pending_empty_literal: None,
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            flex_array_measured_count: None,
            ty: 0,
            loc_offs: 0,
            committed_loc_offs: 0,
            max_loc_offs: 0,
            multi_cell_temps: alloc::vec::Vec::new(),
            array_temps: alloc::vec::Vec::new(),
            vector_temps: alloc::vec::Vec::new(),
            func_over_aligned: alloc::vec::Vec::new(),
            func_local_addr_taken: false,
            uses_alloca_in_current_fn: false,
            func_vla_decls: 0,
            vla_type_sizes: crate::hash::HashMap::default(),
            stmt_expr_arena_ranges: Vec::new(),
            const_unevaluated: 0,
            unevaluated: 0,
            folded_builtin_lits: Vec::new(),
            fallthrough_marks: crate::hash::HashSet::default(),
            unprototyped_lists: Vec::new(),
            file_scope_fn_decls: crate::hash::HashMap::default(),
            const_object_fold: 0,
            address_probe_miss: None,
            static_duration_init: 0,
            constexpr_init: 0,
            ast: crate::c5::ast::Ast::new(),
            ast_acc: None,
            expr_fns: alloc::collections::BTreeMap::new(),
            expr_enums: alloc::collections::BTreeMap::new(),
            ast_vstack: Vec::new(),
            finished_functions: Vec::new(),
            ctfe_ssa_cache: alloc::collections::BTreeMap::new(),
            synthetic_ssa_funcs: Vec::new(),
            pending_local_init_ast: None,
            pending_local_aggregate_ast: None,
            pending_local_runtime_elements: Default::default(),
            loop_break_depth: 0,
            loop_continue_depth: 0,
            seh_contexts: Vec::new(),
            seh_funclets: 0,
            seh_trys: 0,
            nest_depth: 0,
            ptr_levels_past: core::cell::Cell::new(false),
            size_past: core::cell::Cell::new(false),
            labels: staged::LoggedMap::default(),
            unresolved_gotos: Vec::new(),
            local_label_scopes: LocalLabelScopes::default(),
            switch_cases: Vec::new(),
            param_sizes: Vec::new(),
            param_nonnull: Vec::new(),
            switch_defaults: Vec::new(),
            structs: Vec::new(),
            quals: Default::default(),
            va_list_record: None,
            tag_bodies: crate::hash::HashMap::default(),
            tag_scopes: type_layout::TagScopes::file_scope(),
            enums: Vec::new(),
            enum_placeholder_tags: Vec::new(),
            deprecated_tags: Vec::new(),
            sink,
            notes: Vec::new(),
            file_asm: Vec::new(),
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
            asm_bound_names: Default::default(),
            asm_visibility: Vec::new(),
            asm_variant_pcs: Vec::new(),
            asm_sym_sets: Vec::new(),
            pragma_weak,
            asm_file_names: Vec::new(),
            asm_idents: Vec::new(),
            asm_validate_sink: Default::default(),
            include_records: pp_include_records,
            system_headers: pp_system_headers,
            pp_entrypoint,
            pp_subsystem,
            pp_default_libs,
            pp_linker_directives,
            pp_intrinsics,
            pp_functions,
            pp_unresolved_intrinsics,
            tls_data: Vec::new(),
            tls_init_size: 0,
            data_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            tls_code_reloc_sym_idx: Vec::new(),
            pending_label_relocs: Vec::new(),
            in_function_body: false,
            pending_exports,
            declspec_exports: alloc::collections::BTreeSet::new(),
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
            pending_aliases: Vec::new(),
            object_aliases: Vec::new(),
            pending_incomplete_objects: Vec::new(),
            provisional_bounds: alloc::collections::BTreeSet::new(),
            pending_asm_globl: Vec::new(),
            current_func_return_ty: 0,
            object_size_scope: None,
            current_func_returns_void: false,
            current_func_variadic: false,
            pending_arg_pack: None,
            current_func_last_param: None,
            register_decays: Vec::new(),
            current_func_conv: crate::badc_codegen::target::CallConv::Target,
            current_func_attrs: DeclAttrs::default(),
            current_func_ret_fn: None,
            current_func_is_noreturn: false,
            current_func_returns_nonnull: None,
            pending: Pending::default(),
            pending_store_symbols: Vec::new(),
            warn_dead_store,
            no_entry_point: opts.no_entry_point,
            prototypes: opts.prototypes,
            zig,
            msvc: opts.msvc && target.is_windows(),
            data_align: 8,
            zero_region: Default::default(),
            tls_zero_region: Default::default(),
            image_align_error: None,
            tls_align: crate::badc_codegen::layout::TLS_ALIGN_MIN,
            export_all_functions: opts.export_all_functions,
            default_visibility: opts.default_visibility,
            no_builtin: opts.no_builtin,
            inline_stringops: opts.inline_stringops,
            lax_vectors: opts
                .lax_vectors
                .unwrap_or(if opts.msvc && target.is_windows() {
                    LaxVectors::All
                } else {
                    LaxVectors::None
                }),
            nostdinc: opts.library_headers_withdrawn(),
            freestanding: opts.freestanding,
            static_storage_limit: opts.static_storage_limit,
            x86_features: opts.x86_features,
            no_fp_regs: opts.no_fp_regs,
            wasm_simd128: opts.wasm_simd128,
            atomic_types_formed: Vec::new(),
            atomic_generic_libcalls: false,
            preprocessed: opts.preprocessed,
            auto_var_init: opts.auto_var_init,
            wrapv: opts.wrapv,
            sanitize: opts.sanitize,
            ubsan_types: alloc::collections::BTreeMap::new(),
            ubsan_files: alloc::collections::BTreeMap::new(),
            ubsan_interned_end: 0,
            bounds_subscript: None,
            ubsan_handlers: alloc::collections::BTreeMap::new(),
            operator_at: (0, 0),
            lvalue_at: (0, 0),
            fp_contract: opts.fp_contract,
            no_builtin_fns: opts.no_builtin_fns.clone(),
            optimize: opts.optimize,
            std: opts.std,
            vla_larger_than: opts.vla_larger_than,
            elf_class: opts.elf_class,
            inline_model: if opts.gnu89_inline {
                crate::badc_codegen::symbol::InlineModel::Gnu89
            } else {
                crate::badc_codegen::symbol::InlineModel::C99
            },
            strict_flex_arrays: opts.strict_flex_arrays,
            source_files: Vec::new(),
            source_file_index: crate::hash::HashMap::default(),
            last_source_file: 0,
            source_label: opts.source_label.clone(),
            asm_unit: opts.asm_source,
            variables: Vec::new(),
            pending_block_locals: Vec::new(),
            cleanup_scopes: Vec::new(),
            return_exits: alloc::collections::BTreeMap::new(),
            jumps: jumps::Jumps::default(),
            break_cleanup_depths: Vec::new(),
            continue_cleanup_depths: Vec::new(),
            current_function_name: String::new(),
            code_reloc_sym_idx: Vec::new(),
            sys_trampoline_sym: alloc::collections::BTreeMap::new(),
            sys_trampolines: Vec::new(),
            decl_count: 0,
            init_reloc_slots: alloc::collections::BTreeSet::new(),
            next_compound_literal_id: 0,
            staged_literal_syms: Vec::new(),
            func_name_objects: Vec::new(),
            next_func_name_id: 0,
            pending_block_static_syms: Vec::new(),
            next_block_static_id: 0,
            retry_state: None,
            unit_text: None,
            written: core::cell::RefCell::default(),
            pp_reuse: None,
        }
    }

    /// Resolve the ent_pcs for the program entry point
    /// (`main` or the `#pragma entrypoint(<name>)` override) and
    /// for an optional user-defined `DllMain`.
    ///
    /// `main` is optional today: shared-library output
    /// (`OutputKind::SharedLibrary`) doesn't need an entry point,
    /// and the executable-output writer surfaces a clear error if
    /// `entry_pc` doesn't land on real code. When neither `main`,
    /// any `#pragma export(...)`, nor a user-defined `DllMain` is
    /// present we still refuse, since the result would be an
    /// image with no callable entries at all.
    ///
    /// `#pragma entrypoint(<name>)` overrides the canonical
    /// `main`. The override goes through the same symbol-table
    /// lookup so the diagnostic is uniform: a missing entrypoint
    /// always reads `<name>() not defined`.
    ///
    /// A user-defined `DllMain` (any source-level function with
    /// that exact name) overrides the boilerplate `mov eax, 1;
    /// ret` DllMain stub the PE shared-library writer otherwise
    /// emits. We record the ent_pc here unconditionally --
    /// the VM / JIT / non-PE writers ignore it, and the PE writer
    /// only consults it for `--shared` builds. No signature
    /// validation: c5 trusts user `main` the same way and DllMain
    /// is just a different ABI.
    fn resolve_entry_and_dllmain_pcs(
        &self,
    ) -> Result<(usize, Option<usize>, Option<String>), C5Error> {
        let pragma_name = self.pp_entrypoint.as_deref();
        let default_name: &str = pragma_name.unwrap_or("main");
        let lookup_fun = |name: &str| {
            lexer::find_symbol(&self.symbols, &self.symbol_index, name)
                .filter(|&idx| self.symbols[idx].class == Token::Fun as i64)
        };
        // Without `#pragma entrypoint(<name>)`, accept any of
        // `main` / `wmain` / `WinMain` / `wWinMain` in that
        // priority order; the last three are the Windows C runtime's.
        let resolved_idx = lookup_fun(default_name).or_else(|| {
            if pragma_name.is_some() || !self.target.is_windows() {
                None
            } else {
                ["wmain", "WinMain", "wWinMain"]
                    .iter()
                    .find_map(|&n| lookup_fun(n).map(|idx| (n, idx)))
                    .map(|(_, idx)| idx)
            }
        });

        let dllmain_idx = lexer::find_symbol(&self.symbols, &self.symbol_index, "DllMain");
        let has_user_dllmain =
            dllmain_idx.is_some_and(|idx| self.symbols[idx].class == Token::Fun as i64);

        let (entry_pc, entry_name) = match resolved_idx {
            Some(idx) => (
                self.symbols[idx].val as usize,
                Some(self.symbols[idx].link_name().into()),
            ),
            None if !self.pending_exports.is_empty() || has_user_dllmain || self.no_entry_point => {
                (0, None)
            }
            None => {
                return Err(self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!("{default_name}() not defined"),
                ));
            }
        };
        let dllmain_pc =
            dllmain_idx.and_then(|idx| has_user_dllmain.then(|| self.symbols[idx].val as usize));
        Ok((entry_pc, dllmain_pc, entry_name))
    }

    /// Resolve `#pragma export(<name>)` directives against the
    /// now-finalized symbol table: the functions, and the names of the
    /// objects with external linkage, this unit defines. Anything else
    /// gets a clear diagnostic so a misspelled export doesn't silently
    /// produce a shared object missing the symbol the user expected.
    ///
    /// Drains `self.pending_exports` -- callers should only invoke
    /// once on the way out of `compile()`.
    /// The file-scope typedef names (C17 6.7.8) with the size and alignment
    /// of the type each names, an array's included, and the record a
    /// typedef of a complete structure or union names.
    fn typedef_layouts(&self) -> Vec<crate::badc_codegen::program::TypedefLayout> {
        let mut out = Vec::new();
        // A function type has no size (C17 6.5.3.4p1).
        let named = |s: &&crate::badc_codegen::symbol::Symbol| {
            s.class == Token::Typedef as i64 && !s.is_function_type
        };
        for s in self.symbols.iter().filter(named) {
            let ty = s.type_;
            let record = (types::is_struct_ty(ty) && types::struct_ptr_depth(ty) == 0)
                .then(|| types::struct_id_of(ty));
            if record.is_some_and(|id| {
                let d = &self.structs[id];
                !d.is_complete || d.is_vector || d.is_array
            }) || s.array_size < 0
            {
                continue;
            }
            let count = match s.array_dims.len() {
                0 | 1 => s.array_size.max(1),
                _ => s.array_dims.iter().product(),
            } as usize;
            let align = match s.type_align {
                0 => self.align_of_type(ty),
                a => a as usize,
            };
            let integer = s.array_size == 0 && types::is_integer_scalar_ty(ty);
            out.push(crate::badc_codegen::program::TypedefLayout {
                name: s.name.clone(),
                size: self.size_of_type(ty) * count,
                align,
                record: record.filter(|_| s.array_size == 0),
                signed: integer.then(|| !types::is_unsigned_ty(ty) && !types::is_bool_ty(ty)),
            });
        }
        out
    }

    /// Each file-scope function declaration with a prototype, each object
    /// declared and not defined, and each named record's member, with the
    /// type of its address, and each typedef name, spelled in C. A record or enum a typedef names is
    /// spelled by the first such name, as the tag may be the implementation's
    /// own or absent where the C library's typedef is the interface, and a
    /// `va_list` parameter by that name.
    fn function_prototypes(&self) -> Vec<(String, String)> {
        // A copy of the registry whose entries to rename carry a placeholder
        // tag, replaced in the spelling by the typedef name.
        let mut structs = self.structs.clone();
        let va_list = self.va_list_record.map(|id| {
            let suffix = if self.va_list_is_array() { "*" } else { "" };
            alloc::format!("struct {}{suffix}", structs[id].name)
        });
        let name_va_list = |text: String| match &va_list {
            Some(record) => replace_word(&text, record, "va_list"),
            None => text,
        };
        let mut names: Vec<(String, &str)> = Vec::new();
        let rename = |structs: &mut Vec<StructDef>, id: usize| -> Option<String> {
            let d = &mut structs[id];
            if d.name.starts_with("__badc_typedef_") {
                return None;
            }
            let kind = match (d.enum_underlying.is_some(), d.is_union) {
                (true, _) => "enum",
                (false, true) => "union",
                (false, false) => "struct",
            };
            d.name = alloc::format!("__badc_typedef_{id}");
            Some(alloc::format!("{kind} {}", d.name))
        };
        for s in self
            .symbols
            .iter()
            .filter(|s| s.class == Token::Typedef as i64)
        {
            let ty = s.type_;
            let id = match types::enum_id_of(ty) {
                Some(id) => id,
                None if types::is_struct_ty(ty) => types::struct_id_of(ty),
                None => continue,
            };
            // Spell the builtin record as va_list even if the first
            // typedef to name it is __gnuc_va_list.
            if self.va_list_record == Some(id) {
                continue;
            }
            let bare = s.array_size == 0
                && if types::enum_id_of(ty).is_some() {
                    types::ptr_depth_of(ty) == 0
                } else {
                    types::struct_ptr_depth(ty) == 0
                };
            if bare && let Some(spelled) = rename(&mut structs, id) {
                names.push((spelled, s.name.as_str()));
            }
        }
        let functions = (self.symbols.iter()).filter(|s| {
            (s.class == Token::Fun as i64 || s.class == Token::Sys as i64)
                && s.fn_type.params.prototyped
                && !s.name.is_empty()
        });
        let prototype = |tag, f: &crate::badc_codegen::symbol::FnType, depth| {
            self.quals
                .fn_type_text_as(tag, f, depth, &structs, types::TypeText::Prototype)
        };
        let mut out = Vec::new();
        for s in functions {
            let mut text = prototype(self.ptr_level(s.type_), &s.fn_type, 1);
            for (spelled, name) in &names {
                text = replace_word(&text, spelled, name);
            }
            text = name_va_list(text);
            out.push((s.name.clone(), text));
        }
        // An object declared and not defined, as the type of its address:
        // `char**` for `char *optarg`, `char* (*)[2]` for `char *tzname[2]`.
        let objects = (self.symbols.iter()).filter(|s| {
            s.class == Token::Glo as i64
                && s.linkage == crate::badc_codegen::symbol::Linkage::External
                && !s.defined_here
                && !s.is_thread_local
                && !s.name.is_empty()
                && !s.fn_type.params.prototyped
                && s.fn_type.ret.is_none()
        });
        for s in objects {
            let elem = self.quals.format_type(s.type_, &structs);
            let mut text = match (s.array_size, s.array_dims.len()) {
                (0, _) => alloc::format!("{elem}*"),
                (n, _) if n < 0 => alloc::format!("{elem} (*)[]"),
                (n, 0 | 1) => alloc::format!("{elem} (*)[{n}]"),
                (_, _) => continue,
            };
            for (spelled, name) in &names {
                text = replace_word(&text, spelled, name);
            }
            out.push((s.name.clone(), text));
        }
        // A typedef name, as `typedef <name>`, with the type of a pointer to
        // the type it names: `long*` for `typedef long ssize_t`. One naming
        // a record or an enumeration is its spelling of that type.
        for (idx, s) in self.symbols.iter().enumerate() {
            if s.class != Token::Typedef as i64 || s.name.is_empty() || s.array_dims.len() > 1 {
                continue;
            }
            let ty = s.type_;
            let tagged = (types::is_struct_ty(ty) && types::struct_ptr_depth(ty) == 0)
                || (types::enum_id_of(ty).is_some() && types::ptr_depth_of(ty) == 0);
            let mut text = match (self.symbol_fn(idx), s.array_size) {
                (Some((f, _)), 0) if s.is_function_type => prototype(ty, &f, 1),
                (Some((f, depth)), 0) => prototype(self.ptr_level(ty), &f, depth + 1),
                (Some(_), _) => continue,
                (None, 0) if tagged => continue,
                (None, 0) => alloc::format!("{}*", self.quals.format_type(ty, &structs)),
                (None, n) if n < 0 => continue,
                (None, n) => alloc::format!("{} (*)[{n}]", self.quals.format_type(ty, &structs)),
            };
            for (spelled, name) in &names {
                text = replace_word(&text, spelled, name);
            }
            text = name_va_list(text);
            out.push((alloc::format!("typedef {}", s.name), text));
        }
        // Each member of a named record, as `member <record>.<member>`, with
        // the type of its address; a bit-field has none.
        for d in &structs {
            if !d.is_complete || d.is_vector || d.is_array || d.enum_underlying.is_some() {
                continue;
            }
            let kind = if d.is_union { "union" } else { "struct" };
            let spelled = alloc::format!("{kind} {}", d.name);
            let record = match names.iter().find(|(s, _)| *s == spelled) {
                Some((_, name)) => (*name).to_string(),
                None if d.name.starts_with("__anon_") => continue,
                None => spelled,
            };
            for f in &d.fields {
                if f.bit_width > 0 || f.name.is_empty() || f.array_dims.len() > 1 {
                    continue;
                }
                let elem = self.quals.format_type(f.ty, &structs);
                let mut text = match (f.fn_ptr_indirection, f.array_size) {
                    (0, 0) => alloc::format!("{elem}*"),
                    (0, n) if n < 0 => alloc::format!("{elem} (*)[]"),
                    (0, n) => alloc::format!("{elem} (*)[{n}]"),
                    (k, 0) => prototype(self.ptr_level(f.ty), &f.fn_type, k + 1),
                    _ => continue,
                };
                for (spelled, name) in &names {
                    text = replace_word(&text, spelled, name);
                }
                text = name_va_list(text);
                // A member of an unnamed record type has no spelling.
                if text.contains("__anon_") {
                    continue;
                }
                out.push((alloc::format!("member {record}.{}", f.name), text));
            }
        }
        out
    }

    fn resolve_exports(
        &mut self,
    ) -> Result<
        (
            Vec<crate::badc_codegen::program::ExportedFunction>,
            Vec<String>,
        ),
        C5Error,
    > {
        use crate::badc_codegen::symbol::Linkage;
        let mut exports = Vec::with_capacity(self.pending_exports.len());
        let mut objects = Vec::new();
        for name in core::mem::take(&mut self.pending_exports) {
            let Some(idx) = lexer::find_symbol(&self.symbols, &self.symbol_index, &name) else {
                return Err(self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!(
                        "`#pragma export({name})` -- no such symbol; the name must \
                     refer to a function or an object defined in this source"
                    ),
                ));
            };
            let sym = &self.symbols[idx];
            if sym.class == Token::Glo as i64
                && sym.defined_here
                && sym.linkage == Linkage::External
                && !sym.is_thread_local
            {
                objects.push(sym.link_name().into());
                continue;
            }
            let defined_fn = sym.class == Token::Fun as i64 && sym.defined_here;
            if self.declspec_exports.contains(&name) && !defined_fn {
                continue;
            }
            if sym.class != Token::Fun as i64 {
                return Err(self.compile_err(
                    Code::INVALID_PRAGMA,
                    format!(
                        "`#pragma export({name})` -- `{name}` is not a function or an \
                         object with external linkage this source defines"
                    ),
                ));
            }
            exports.push(crate::badc_codegen::program::ExportedFunction {
                name,
                ent_pc: self.symbols[idx].val as usize,
            });
        }
        // For a `--shared` build, export every non-static function
        // defined in this unit, matching the default visibility a
        // system toolchain gives a shared library: a runtime `dlopen`
        // consumer resolves an entry point (e.g. a module init
        // function) by name without a source-level pragma.
        // Functions named by `#pragma export` above are skipped here to
        // avoid duplicate export entries.
        if self.export_all_functions {
            use crate::badc_codegen::symbol::Linkage;
            for sym in &self.symbols {
                if sym.class != Token::Fun as i64
                    || sym.linkage != Linkage::External
                    || !sym.defined_here
                {
                    continue;
                }
                if exports.iter().any(|e| e.name == sym.link_name()) {
                    continue;
                }
                exports.push(crate::badc_codegen::program::ExportedFunction {
                    name: sym.link_name().into(),
                    ent_pc: sym.val as usize,
                });
            }
        }
        Ok((exports, objects))
    }

    fn failed(&mut self, e: C5Error) -> C5Error {
        self.with_echoes(e).after(self.sink.take())
    }

    /// Recover the function name from a compile error whose
    /// message has the shape ``unknown function `<name>`...``,
    /// returning `None` for any other error. Used to drive the
    /// auto-include retry in [`Self::compile`]: `header_declaring`
    /// keys off the extracted name to pick the right `#include`.
    fn parse_unknown_function_name_from(err: &C5Error) -> Option<String> {
        err.diagnostics().iter().find_map(|d| {
            let start = d.text.find("unknown function `")? + "unknown function `".len();
            let rest = &d.text[start..];
            let end = rest.find('`')?;
            Some(rest[..end].to_string())
        })
    }

    /// Compile the source. On success, the returned `Program`
    /// carries the per-function SSA + static data segment + the
    /// ent_pc of `main`.
    ///
    /// Auto-include retry: when the first pass fails with
    /// `unknown function `name`` and `name` is declared by one of
    /// the embedded standard headers (per `headers::header_declaring`
    /// + the build-time index in `BINDING_TO_HEADER`), this method
    /// transparently re-runs the compile with the matching header
    /// force-included, supplying the declaration a call needs (C17
    /// 6.5.1p2). The retry runs only once -- a second-pass failure
    /// propagates the original error.
    pub fn compile(mut self) -> Result<Program, C5Error> {
        let retry_state = self.retry_state.take();
        let pp_reuse = self.pp_reuse.take();
        let target = self.target;
        let mut result = self.compile_one_pass();
        let Some((source, mut opts)) = retry_state else {
            return result;
        };
        // Auto-include retry. Each pass that fails on an undeclared
        // function names the header declaring it; force-include that
        // header and run again. Looping (rather than retrying once)
        // resolves several independent missing headers. The
        // force-include set only grows, and a header already in it ends
        // the loop, so progress is monotone.
        let mut infos: Vec<String> = Vec::new();
        let mut autos: Vec<crate::badc_codegen::program::AutoInclude> = Vec::new();
        loop {
            let e = match result {
                Ok(mut prog) => {
                    // Surface each recovery through the same diagnostic
                    // pipeline the CLI colourizes (`info:` -> bold
                    // green), oldest first above the retry pass's own
                    // warnings.
                    for info in infos.into_iter().rev() {
                        prog.notes.insert(0, info);
                    }
                    for a in &mut autos {
                        a.bound = (prog.symbols.iter())
                            .any(|s| s.name == a.name && s.class == Token::Sys as i64);
                    }
                    prog.auto_includes = autos;
                    return Ok(prog);
                }
                Err(e) => e,
            };
            let Some(name) = Self::parse_unknown_function_name_from(&e) else {
                return Err(e);
            };
            if opts.declines_auto_include(&name) {
                return Err(e);
            }
            let header = match crate::c5::headers::header_declaring(&name, target) {
                Some(h) => h,
                None => return Err(e),
            };
            if opts.force_includes.iter().any(|h| h == header) {
                return Err(e);
            }
            opts.force_includes.push(header.to_string());
            infos.push(format!(
                "info: auto-including <{header}> for undeclared `{name}`"
            ));
            autos.push(crate::badc_codegen::program::AutoInclude {
                name,
                header: header.to_string(),
                bound: false,
            });
            let mut pass = Self::build_retry(&source, target, opts.clone(), pp_reuse.as_ref());
            pass.unit_text = Some(source.clone());
            result = pass.compile_one_pass();
        }
    }

    /// C99 6.9.2: a tentative definition and the later declarations of the
    /// object denote one object. A definition that did not fit the
    /// tentative's reservation, or a type completed after it, took fresh
    /// storage, leaving the references emitted before it addressing the
    /// abandoned slot. Move them onto the object's final storage: identifier
    /// snapshots in the parsed functions, and the pointer initializers
    /// already written into the data segment. Only object base addresses
    /// reach either channel, and the abandoned slot holds no other object,
    /// so the byte range identifies the relocated object alone.
    fn rebase_relocated_globals(&mut self) {
        let moves: Vec<(i64, i64, i64)> = self
            .symbols
            .iter()
            .flat_map(|s| {
                s.relocated_from
                    .iter()
                    .filter(|&&(old_off, _)| old_off != s.val)
                    .map(|&(old_off, old_bytes)| (old_off, old_bytes, s.val))
            })
            .collect();
        if moves.is_empty() {
            return;
        }
        let remap = RelocatedGlobals(moves.clone());
        for f in &mut self.finished_functions {
            use crate::badc_codegen::layout::DataOffsets;
            f.ast.remap_data_offsets(&remap);
        }
        let pw = self.target.ptr_width_bytes();
        for r in &mut self.data_relocs {
            let Some(&(old, _, new)) = moves.iter().find(|m| m.0 == r.target_anchor as i64) else {
                continue;
            };
            let target = r.target_offset as i64 - old + new;
            r.target_offset = target as u64;
            r.target_anchor = new as u64;
            let at = r.data_offset as usize;
            self.data[at..at + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
        }
        for r in &mut self.tls_data_relocs {
            let Some(&(old, _, new)) = moves.iter().find(|m| m.0 == r.target_anchor as i64) else {
                continue;
            };
            let target = r.target_offset as i64 - old + new;
            r.target_offset = target as u64;
            r.target_anchor = new as u64;
            let at = r.data_offset as usize;
            self.tls_data[at..at + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
        }
        for s in &mut self.symbols {
            s.relocated_from.clear();
        }
    }

    /// Run the full compile pipeline once with no auto-include
    /// retry. Shared by [`Self::compile`] (first pass) and by the
    /// retry branch inside the same method.
    fn compile_one_pass(mut self) -> Result<Program, C5Error> {
        if let Some(e) = self.deferred_error.take() {
            return Err(self.with_echoes(e));
        }
        // A hard error leaves with the diagnostics reported before it,
        // which the sink would otherwise keep for a caller that never
        // comes. The preprocessor's error already carries its own.
        #[cfg(feature = "codegen_test")]
        let parse_start = std::time::Instant::now();
        let parsed = self.run_compile();
        if let Some(msg) = self.quals.limit_error() {
            return Err(self.compile_err(Code::LIMIT, msg));
        }
        parsed.map_err(|e| self.failed(e))?;
        self.declare_atomic_libcalls();
        self.declare_long_double_libcalls();
        self.declare_ubsan_handlers();
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_TIME_PASSES").is_ok() {
            eprintln!(
                "pass: run_compile (parse + AST build) -- {}us",
                parse_start.elapsed().as_micros()
            );
        }
        #[cfg(feature = "codegen_test")]
        let post_start = std::time::Instant::now();
        // Trampolines must land before the code-reloc resolve
        // pass: every static-init function-pointer site that
        // names a libc symbol references its trampoline by
        // sym idx, and `resolve_code_relocs` reads the
        // trampoline's `Symbol::val` (set during
        // `emit_sys_trampolines`) to backfill each CodeReloc's
        // `target_ent_pc`.
        self.emit_sys_trampolines();
        let registrations = self.reserve_destructor_registrations();
        self.resolve_code_relocs().map_err(|e| self.failed(e))?;
        // Cross-TU / undefined extern linkage. One model for every
        // consumer: the linker resolves the references, the VM and
        // the JIT refuse the unresolved ones, and no mode falls
        // back to phantom storage or a colliding pc.
        //
        // Every extern-declared `Token::Fun` symbol with no body in
        // this TU gets a unique placeholder ent_pc (past
        // `text.len()`), then has `Symbol::val` rewritten to that
        // PC. The walker reads `Symbol::val` through `live_fun_val`
        // when lowering an `Inst::Call`, so the matching call site
        // carries the placeholder as its `target_pc`. The native
        // codegen detects the placeholder (outside `[0,
        // text.len())`) and emits a `RelocCallSite` against the
        // symbol's name instead of resolving in place.
        let extern_imports = {
            use crate::badc_codegen::symbol::Linkage;
            let aliases: alloc::collections::BTreeSet<String> =
                (self.function_aliases.iter().map(|a| a.name.clone())).collect();
            let undefined_by_name = |sym: &crate::badc_codegen::symbol::Symbol| match sym.linkage {
                Linkage::External => true,
                Linkage::Internal => !sym.is_alias || aliases.contains(sym.link_name()),
                _ => false,
            };
            let mut imports: alloc::vec::Vec<(usize, String)> = alloc::vec::Vec::new();
            let mut next_pc = self.next_ent_pc + 1;
            for sym in self.symbols.iter_mut() {
                // `is_fun_entity`: a scoped function declaration keeps
                // its entity on the slot after the name unbinds; it
                // still needs an import placeholder for its calls.
                // So does a `static` one no body defines (C99 6.9p3).
                if !sym.is_fun_entity() || sym.defined_here || !undefined_by_name(sym) {
                    continue;
                }
                imports.push((next_pc, sym.link_name().into()));
                sym.val = next_pc as i64;
                next_pc += 1;
            }
            // C99 6.2.2p2: an inline definition's identifier keeps
            // external linkage, so `&f` must denote the program's one
            // definition. The body carries `inline_body_name`, so the
            // identifier is free to take an import placeholder; `val`
            // keeps the real ent_pc and direct calls stay local. An
            // entry nothing references emits no symbol.
            for sym in self.symbols.iter_mut() {
                if !sym.is_fun_entity() || sym.inline_body_name.is_none() {
                    continue;
                }
                imports.push((next_pc, sym.link_name().into()));
                sym.inline_addr_pc = Some(next_pc as i64);
                next_pc += 1;
            }
            // C99 6.7.1 + 6.9.2: an `extern T x;` / `extern T
            // x[N];` declaration with no defining initializer in
            // this TU contributes no storage. The parser-time
            // tentative slot at `sym.val` is meaningless once the
            // unit is linked against the defining TU; clear it so
            // the walker's `live_glo_addr` returns
            // `GloAddr::Extern` and routes the address producer
            // through `imm_data_extern`. Without this clear, the
            // walker emits `Inst::ImmData(stale_offset)` and the
            // ET_REL writer lowers it as a `.data section symbol +
            // 0` reloc, losing the symbol identity needed for
            // cross-TU resolution. The same clear keeps a `#pragma
            // binding(data ...)` local (e.g. environ) undefined so
            // its references route through the GOT / loader import
            // instead of an uninitialized local slot.
            for sym in self.symbols.iter_mut() {
                if sym.declares_no_storage() {
                    sym.defined_here = false;
                    sym.val = 0;
                }
            }
            // A pointer-to-data initializer parsed while its target was an
            // undefined extern was recorded by name. When this unit later
            // defines the object, rewrite the entry as a direct data
            // relocation: the reference must bind to the definition, not
            // surface as an import of a symbol the unit itself defines.
            let mut still_extern = alloc::vec::Vec::new();
            for r in core::mem::take(&mut self.extern_data_relocs) {
                let defined = self.symbols.iter().position(|s| {
                    s.class == Token::Glo as i64
                        && s.defined_here
                        && !s.is_thread_local
                        && s.link_name() == r.symbol_name
                });
                let Some(sym_idx) = defined else {
                    still_extern.push(r);
                    continue;
                };
                let target = self.symbols[sym_idx].val + r.addend;
                let off = r.data_offset as usize;
                let pw = self.target.ptr_width_bytes();
                self.data[off..off + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
                self.data_relocs
                    .push(crate::badc_codegen::program::DataReloc {
                        data_offset: r.data_offset,
                        target_offset: target as u64,
                        target_anchor: self.symbols[sym_idx].val as u64,
                        target_sym: Some(sym_idx as u32),
                    });
            }
            self.extern_data_relocs = still_extern;
            // Same rewrite for a `_Thread_local` slot: only the segment the
            // slot lives in differs.
            let mut still_extern = alloc::vec::Vec::new();
            for r in core::mem::take(&mut self.tls_extern_data_relocs) {
                let defined = self.symbols.iter().position(|s| {
                    s.class == Token::Glo as i64
                        && s.defined_here
                        && !s.is_thread_local
                        && s.link_name() == r.symbol_name
                });
                let Some(sym_idx) = defined else {
                    still_extern.push(r);
                    continue;
                };
                let target = self.symbols[sym_idx].val + r.addend;
                let off = r.data_offset as usize;
                let pw = self.target.ptr_width_bytes();
                self.tls_data[off..off + pw].copy_from_slice(&(target as u64).to_le_bytes()[..pw]);
                self.tls_data_relocs
                    .push(crate::badc_codegen::program::DataReloc {
                        data_offset: r.data_offset,
                        target_offset: target as u64,
                        target_anchor: self.symbols[sym_idx].val as u64,
                        target_sym: Some(sym_idx as u32),
                    });
            }
            self.tls_extern_data_relocs = still_extern;
            self.rebase_relocated_globals();
            // Record each defined object's byte size for the object
            // writers' symbol tables; the writers have no type layout.
            for i in 0..self.symbols.len() {
                let s = &self.symbols[i];
                if s.class != Token::Glo as i64 || !s.defined_here {
                    continue;
                }
                // A staged literal recorded its own reserved extent; its
                // `type_` describes one element.
                if s.is_compound_literal {
                    continue;
                }
                let elem = self.size_of_type(s.type_) as i64;
                let s = &mut self.symbols[i];
                s.data_byte_size = if s.is_zero_len_array {
                    0
                } else if s.array_size > 0 {
                    elem * s.array_size
                } else {
                    elem + s.fam_init_bytes
                };
            }
            // An object alias keeps its declared type; its symbol takes
            // the aliased object's size.
            for &(alias, target) in &self.object_aliases {
                self.symbols[alias].data_byte_size = self.symbols[target].data_byte_size;
            }
            // Function-pointer initializers (`int (*const fp)
            // (...) = some_fn;`) recorded a `code_relocs` row
            // whose `target_ent_pc` was the symbol's val at
            // parse time -- before the loop above assigned
            // placeholder PCs to extern callees. Refresh each
            // row whose source symbol is an extern function so
            // the ET_REL writer can identify it as a cross-TU
            // reference. Local code_relocs already carry the
            // function's ent_pc and keep it. An inline definition's
            // address takes the same route through `inline_addr_pc`:
            // the slot must hold the program's definition, not this
            // unit's body (C99 6.2.2p2).
            let addr_pc = |sym: &crate::badc_codegen::symbol::Symbol| -> Option<u64> {
                if let Some(pc) = sym.inline_addr_pc {
                    return Some(pc as u64);
                }
                (sym.is_fun_entity() && !sym.defined_here && undefined_by_name(sym))
                    .then_some(sym.val as u64)
            };
            for (reloc, &sym_idx) in self
                .code_relocs
                .iter_mut()
                .zip(self.code_reloc_sym_idx.iter())
            {
                if sym_idx == usize::MAX || sym_idx >= self.symbols.len() {
                    continue;
                }
                if let Some(pc) = addr_pc(&self.symbols[sym_idx]) {
                    reloc.target_ent_pc = pc;
                }
            }
            for (reloc, &sym_idx) in self
                .tls_code_relocs
                .iter_mut()
                .zip(self.tls_code_reloc_sym_idx.iter())
            {
                if sym_idx == usize::MAX || sym_idx >= self.symbols.len() {
                    continue;
                }
                if let Some(pc) = addr_pc(&self.symbols[sym_idx]) {
                    reloc.target_ent_pc = pc;
                }
            }
            imports
        };
        self.emit_destructor_registrations(registrations);
        let (entry_pc, dllmain_pc, resolved_entry_name) = self
            .resolve_entry_and_dllmain_pcs()
            .map_err(|e| self.failed(e))?;
        let (exports, exported_objects) = self.resolve_exports().map_err(|e| self.failed(e))?;
        self.lay_out_thread_locals();
        let tls_zero_fill_len = self.place_thread_local_zero_region();
        let typedefs = self.typedef_layouts();
        let prototypes = if self.prototypes {
            self.function_prototypes()
        } else {
            Vec::new()
        };
        #[cfg(feature = "zig")]
        let zig_translation = self.zig_translation();
        #[cfg(not(feature = "zig"))]
        let zig_translation = String::new();
        if let Some(msg) = self.quals.limit_error() {
            return Err(self.compile_err(Code::LIMIT, msg));
        }
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_TIME_PASSES").is_ok() {
            eprintln!(
                "pass: compiler post-parse (trampolines, relocs, imports, exports) -- {}us",
                post_start.elapsed().as_micros()
            );
        }
        // `.set name, target` aliases from file-scope asm. The binding follows
        // the unit's `.globl` / `.weak` directives, in either order and from
        // either statement, so the object writer settles it.
        let library_fns = LibraryFn::ALL.into_iter();
        let library_fns = library_fns.filter(|f| !self.library_name_is_opaque(f.name()));
        let library_fns = library_fns.collect();
        let variant_pcs = self.variant_pcs_names();
        let asm_definitions = self.file_scope_asm_definitions();
        let mut function_aliases = self.function_aliases;
        for (name, target, addend) in self.asm_sym_sets {
            function_aliases.push(crate::badc_codegen::program::FunctionAlias {
                name,
                target,
                bind: crate::badc_codegen::program::AliasBind::Assigned,
                addend,
            });
        }
        let zero_region = self.zero_region;
        let mut program = Program {
            target: self.target,
            data: self.data,
            file_asm: self.file_asm,
            asm_weak_names: self.asm_weak_names,
            asm_global_names: self.asm_global_names,
            asm_definitions,
            asm_visibility: self.asm_visibility,
            variant_pcs,
            asm_unit: self.asm_unit,
            asm_file_names: self.asm_file_names,
            asm_idents: self.asm_idents,
            data_align: self.data_align,
            image_align_error: self.image_align_error,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: self.data_align_marks,
            entry_pc,
            unwind: None,
            warnings: self.sink.take(),
            diag_control: self.sink.control().clone(),
            notes: self.notes,
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len,
            tls_align: self.tls_align,
            exports,
            exported_objects,
            data_relocs: self.data_relocs,
            extern_data_relocs: self.extern_data_relocs,
            code_relocs: self.code_relocs,
            sys_trampolines: self.sys_trampolines,
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: self.fp_contract == FpContract::Fast,
            tls_data_relocs: self.tls_data_relocs,
            tls_extern_data_relocs: self.tls_extern_data_relocs,
            tls_code_relocs: self.tls_code_relocs,
            dylibs: self.dylibs,
            dllmain_pc,
            source_files: self.source_files,
            dwarf_language: crate::badc_codegen::program::DW_LANG_C99,
            debug_names: alloc::collections::BTreeMap::new(),
            // `source_label` carries the path the CLI passed at
            // `with_source_label`; mirror it onto the returned
            // `Program` so DWARF emitters that consume the path
            // (DW_AT_name on the CU DIE, line-program file 0)
            // don't surface empty fields when the caller forgets
            // to set it explicitly. Downstream emitters overwrite
            // the field when they have a more specific value.
            source_path: self.source_label.clone(),
            variables: self.variables,
            // Struct registry, exposed so the DWARF emitter can
            // walk member offsets / bitfield layouts and produce
            // `DW_TAG_structure_type` DIEs. The VM /
            // JIT / interpreter ignore this field.
            typedefs,
            prototypes,
            zig_translation,
            structs: self.structs,
            quals: self.quals,
            enums: self.enums,
            // Resolved entry name. Includes the value from a
            // source-level `#pragma entrypoint(<name>)` plus the
            // CRT-recognized fallbacks (`wmain`, `WinMain`,
            // `wWinMain`) chosen when `main` is absent.
            entry_name: resolved_entry_name,
            entry_pragma: self.pp_entrypoint.clone(),
            default_libs: core::mem::take(&mut self.pp_default_libs),
            linker_directives: core::mem::take(&mut self.pp_linker_directives),
            auto_includes: Vec::new(),
            freestanding: self.freestanding,
            library_fns,
            x86_features: self.x86_features,
            no_fp_regs: self.no_fp_regs,
            wasm_simd128: self.wasm_simd128,
            subsystem: self.pp_subsystem,
            bodies: crate::badc_codegen::ssa::bodies::Bodies::new(
                crate::c5::irgen::bodies::CBodies {
                    functions: self.finished_functions,
                    synthetic: self.synthetic_ssa_funcs,
                },
            ),
            // Snapshot the symbol table for the SSA walker. Only
            // the `array_size` and `type_` fields are read today,
            // but cloning the full Symbol keeps the walker's view
            // in sync with any later field additions.
            symbols: self.symbols,
            extern_function_imports: extern_imports,
            init_funcs: self.init_funcs,
            function_aliases,
        };
        program.place_zero_region(zero_region);
        Ok(program)
    }
}
