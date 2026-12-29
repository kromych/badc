//! Preprocessing entry points and configuration of language and target options.

use alloc::string::String;
use alloc::vec::Vec;

use super::{C5Error, CompileOptions, Compiler, IncludeRecord, Preprocessed, Preprocessor, Target};

impl Compiler {
    /// Run the preprocessor on `source` with the same setup
    /// `with_options` performs and return the expanded text. Used
    /// by the `--dump-pp` / `-E` CLI mode to surface what the
    /// lexer is about to see, without paying for the parse / codegen
    /// passes. Errors propagate via `Result` rather than the
    /// deferred-error channel because the caller has no compiler
    /// state to attach them to.
    pub fn preprocess(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<String, C5Error> {
        Self::preprocess_tracked(source, target, opts).map(|(text, _)| text)
    }

    /// As [`Self::preprocess`], also returning the include records the run
    /// opened. The assembler driver needs both from one pass: the expanded
    /// text to assemble and the records to render `-M` dependencies from.
    pub fn preprocess_tracked(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<(String, Vec<IncludeRecord>), C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        let text = pp.process(&source)?;
        Ok((text, pp.include_records))
    }

    /// [`Self::preprocess`], with the names the `#pragma weak name = target`
    /// lines the pass consumed define.
    pub(crate) fn preprocess_weak_aliases(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<(String, Vec<String>), C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        let text = pp.process(&source)?;
        let aliases = pp
            .weak_pragmas
            .into_iter()
            .filter(|(_, target)| target.is_some());
        Ok((text, aliases.map(|(name, _)| name).collect()))
    }

    /// The `#define` lines of the macros `source` ends with (`-dM -E`).
    pub fn preprocess_macros(
        source: String,
        target: Target,
        opts: CompileOptions,
    ) -> Result<Vec<String>, C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        pp.process(&source)?;
        Ok(pp.macro_definitions())
    }

    /// One unit through the preprocessor to its end, for `-E`: the text, the
    /// include records, the closing macro definitions when `macros` asks for
    /// them (`-dM`), and every diagnostic the pass reported. An error among
    /// those fails the unit after its text is written; a hard error stops
    /// the pass and carries the ones before it.
    pub fn preprocess_unit(
        source: String,
        target: Target,
        opts: CompileOptions,
        macros: bool,
    ) -> Result<Preprocessed, C5Error> {
        let mut pp = Self::configure_preprocessor(target, &opts);
        let text = pp.process_to_end(&source)?;
        Ok(Preprocessed {
            macros: if macros {
                pp.macro_definitions()
            } else {
                Vec::new()
            },
            diagnostics: pp.sink.take(),
            include_records: pp.include_records,
            text,
        })
    }

    /// Construct a `Preprocessor` from `opts`. Shared by the `-E`
    /// dump path and the compile path, which differ only in how they
    /// drive `process()` afterward.
    pub(super) fn configure_preprocessor(target: Target, opts: &CompileOptions) -> Preprocessor {
        let mut pp = Preprocessor::new(target.id_str(), target, env!("CARGO_PKG_VERSION"));
        // The `-W` family governs this pass's diagnostics too; the
        // pragmas it records then refine them per position.
        pp.sink.set_config(opts.diag_config());
        // `-m16` / `-m32` reach the front end as an ELFCLASS32 object, and
        // those units take the i386 predefine set.
        // `-mcmodel` moves the `__code_model_*__` name the same way, and
        // `-fshort-wchar` the `wchar_t` pair.
        pp.set_unit_model(opts.elf_class, opts.code_model, opts.short_wchar);
        if target == Target::MacOSAarch64 {
            pp.set_macos_min(opts.macos_min);
        }
        if opts.no_fp_regs {
            pp.drop_simd_macros();
        }
        if target.is_x86_64() {
            pp.set_x86_features(opts.x86_features);
        }
        if target.is_wasm() {
            pp.set_wasm_simd128(opts.wasm_simd128);
            pp.set_wasm_tail_call(opts.wasm_tail_call);
            pp.set_wasm_exceptions(opts.wasm_exceptions);
            pp.set_wasm_atomics(opts.wasm_atomics);
        }
        if target.is_aarch64() {
            let features = opts.aarch64_features.unwrap_or_else(|| {
                crate::badc_codegen::Aarch64Features::default_for(target == Target::MacOSAarch64)
            });
            let features = if opts.no_fp_regs {
                features.without_fp()
            } else {
                features
            };
            pp.set_aarch64_features(features, opts.short_wchar);
        }
        pp.set_plain_char_signed(opts.plain_char_signed(target));
        if opts.gnu {
            if let Some(version) = opts.gnuc_version {
                pp.set_gnuc_version(version);
            }
            pp.enable_gnu(opts.gnu89_inline, !opts.gnu_dialect);
        }
        if opts.msvc && target.is_windows() {
            pp.enable_msvc(target);
        }
        pp.set_source_label(&opts.source_label);
        pp.set_own_source(opts.own_source);
        pp.set_std(opts.std);
        pp.set_trigraphs(opts.trigraphs);
        pp.set_track_includes(opts.track_includes);
        pp.set_keep_pragmas(opts.keep_pragmas);
        pp.set_preprocessed(opts.preprocessed);
        pp.set_asm_source(opts.asm_source);
        if let Some(secs) = opts.translation_time {
            pp.set_translation_time(secs);
        }
        for path in &opts.include_paths {
            pp.add_search_path(path);
        }
        for path in &opts.framework_paths {
            pp.add_framework_path(path);
        }
        for path in &opts.quote_include_paths {
            pp.add_quote_path(path);
        }
        for path in &opts.embed_paths {
            pp.add_embed_path(path);
        }
        for path in &opts.isystem_paths {
            pp.add_isystem_path(path);
        }
        for path in &opts.system_include_paths {
            pp.add_system_fallback_path(path);
        }
        for path in &opts.own_header_roots {
            pp.add_own_header_root(path);
        }
        pp.set_files(&opts.files);
        pp.set_nostdinc(opts.nostdinc);
        pp.set_nostdlibinc(opts.nostdlibinc);
        if let Some(dir) = &opts.compiler_include_dir {
            pp.set_compiler_include_dir(dir);
        }
        pp.set_no_builtin(opts.no_builtin);
        for name in &opts.no_builtin_fns {
            pp.set_no_builtin_name(name);
        }
        if opts.gnu && opts.gnu_dialect {
            pp.bind_alloca();
        }
        pp.set_hosted(!opts.freestanding);
        if let Some(tokens) = opts.macro_expansion_limit {
            pp.set_expansion_limit(tokens);
        }
        for name in &opts.force_includes {
            pp.add_force_include(name);
        }
        #[cfg(feature = "zig")]
        if opts.zig_translate {
            Self::configure_aro(&mut pp, target, opts);
            return pp;
        }
        // `-O` predefines `__OPTIMIZE__` before the CLI lists so `-D` and
        // `-U` override it. `NDEBUG` is the user's.
        if opts.optimize {
            pp.define("__OPTIMIZE__", "1");
        }
        for (name, body) in &opts.defines {
            pp.define(name, body);
        }
        for name in &opts.undefines {
            pp.undef(name);
        }
        pp
    }

    /// The predefines and operators of the Aro configuration `zig
    /// translate-c` runs for the unit, then the `-D` and `-U` options and
    /// those `translate-c` adds after them, each on a line of Aro's
    /// `<command line>` source.
    #[cfg(feature = "zig")]
    fn configure_aro(pp: &mut Preprocessor, target: Target, opts: &CompileOptions) {
        use crate::c5::preprocessor::aro::{self, Mode};
        use crate::zig::cpu::{CpuChoice, feature_names};
        let args = opts.aro_args;
        let ilp32 = opts.elf_class == crate::badc_codegen::ElfClass::Elf32 || target.is_ilp32();
        let x86 = opts.x86_isa_chosen.then_some(opts.x86_features);
        let cpu = CpuChoice::of_options(target, opts.cpu_name.clone(), opts.aarch64_features, x86);
        pp.adopt_aro(aro::Unit {
            target,
            ilp32,
            std_version: opts.std.0,
            gnu: !args.iso,
            hosted: !opts.freestanding,
            optimize: args.mode != Mode::Debug,
            optimize_size: args.mode == Mode::ReleaseSmall,
            macos_min: opts.macos_min,
            short_wchar: opts.short_wchar,
            char_signed: opts.plain_char_signed(target),
            code_model: opts.code_model,
            cpu: feature_names(target, &cpu),
        });
        let mut line = 0;
        for (name, body) in &opts.defines {
            line += 1;
            pp.define_logged(name, body, ("<command line>", line, 9));
        }
        for name in &opts.undefines {
            line += 1;
            pp.undef(name);
        }
        let added = aro::command_line_defines(target, ilp32, args.mode, args.link_libc);
        for (name, body) in added {
            line += 1;
            pp.define_logged(name, body, ("<command line>", line, 9));
        }
    }
}
