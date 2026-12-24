//! CLI driver entry point for Zig (`.zig`) translation units.

use std::path::{Path, PathBuf};

use badc::zig::{
    BuildMode, CompileOptions, GraphBuilder, GraphError, LineMap, Loaded, Loader, OutputMode,
    ZigError, added_module, compile_graph,
};
use badc::{NativeOptions, OnDemandSources, OutputKind, Vm};

use super::args::{Cli, ZigModuleArg};
use super::diag::{eprint_diagnostic, eprint_diagnostics, rendered};
use super::inputs::{
    Inputs, LinkInput, StdinSource, native_defined_globals, unreadable_object_reason,
};
use super::options::Mode;
use super::output::write_output;

/// Dispatch a CLI invocation containing one or more Zig sources.
pub(crate) fn run_zig(cli: Cli, mut inputs: Inputs, stdin: &StdinSource) {
    let mut zig_sources: Vec<String> = Vec::new();
    let mut remaining_sources: Vec<String> = Vec::new();
    let mut remap: Vec<Option<usize>> = Vec::with_capacity(inputs.sources.len());
    for src in core::mem::take(&mut inputs.sources) {
        if cli.front.source_kind(&src).is_zig() {
            remap.push(None);
            zig_sources.push(src);
        } else {
            let new_idx = remaining_sources.len();
            remap.push(Some(new_idx));
            remaining_sources.push(src);
        }
    }
    inputs.sources = remaining_sources;
    let mut new_ordered = Vec::with_capacity(inputs.ordered.len());
    for item in core::mem::take(&mut inputs.ordered) {
        match item {
            LinkInput::Source(old) => {
                if let Some(new_idx) = remap.get(old).copied().flatten() {
                    new_ordered.push(LinkInput::Source(new_idx));
                }
            }
            other => new_ordered.push(other),
        }
    }
    inputs.ordered = new_ordered;

    if zig_sources.is_empty() {
        eprint_diagnostic("badc: error: no Zig source files specified");
        std::process::exit(1);
    }
    // A Zig build has one root source and reaches the others through
    // `@import`; only `-c` without `-o` builds each source on its own.
    if let [root, next, ..] = zig_sources.as_slice()
        && !(cli.compile_only && cli.output_path.is_none())
    {
        eprint_diagnostic(format!(
            "badc: error: `{next}` follows the root source `{root}`; \
             a Zig build reaches other sources through `@import`"
        ));
        std::process::exit(1);
    }

    if cli.syntax_only {
        let _ = compile_zig_sources(&cli, &zig_sources, stdin);
        return;
    }

    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        let exec = run_zig_in_process(&cli, &zig_sources, &inputs, stdin);
        return super::hand_off(exec);
    }

    if cli.compile_only {
        compile_zig_objects(&cli, &zig_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::BuildArchive {
        build_zig_archive(&cli, &zig_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary {
        link_zig_image(&cli, &zig_sources, inputs, stdin);
        return;
    }

    eprint_diagnostic(format!(
        "badc: error: {} is not supported for Zig sources",
        cli.mode.flag_name()
    ));
    std::process::exit(1);
}

/// What the command makes, which `builtin.output_mode` gives Zig's `std`.
fn output_mode(cli: &Cli) -> OutputMode {
    match cli.mode {
        _ if cli.compile_only => OutputMode::Obj,
        Mode::BuildArchive => OutputMode::StaticLib,
        Mode::SharedLibrary => OutputMode::DynamicLib,
        _ => OutputMode::Exe,
    }
}

fn parse_build_mode(cli: &Cli) -> BuildMode {
    match cli.front.zig_mode.as_deref() {
        Some("debug" | "Debug") => BuildMode::Debug,
        Some("release-safe" | "ReleaseSafe") => BuildMode::ReleaseSafe,
        Some("release-fast" | "ReleaseFast") => BuildMode::ReleaseFast,
        Some("release-small" | "ReleaseSmall") => BuildMode::ReleaseSmall,
        None if cli.front.optimize => BuildMode::ReleaseFast,
        None => BuildMode::Debug,
        Some(other) => {
            eprint_diagnostic(format!("badc: error: unknown --zig-mode `{other}`"));
            std::process::exit(1);
        }
    }
}

/// The file system, and standard input for `-`, which imports nothing; a
/// C header a module names reads as its translation, by canonical path,
/// under the name [`translation_file`] gives it, kept in the third field.
struct FsLoader<'a>(
    &'a StdinSource,
    badc::hash::HashMap<String, String>,
    badc::hash::HashSet<String>,
);

impl Loader for FsLoader<'_> {
    fn load(&mut self, from: Option<&str>, path: &str) -> Result<Option<Loaded>, String> {
        let p = match from {
            None if path == "-" => {
                let text = self.0.read();
                let (key, path) = (String::from("-"), String::from("<stdin>"));
                return Ok(Some(Loaded { key, path, text }));
            }
            None => PathBuf::from(path),
            Some("-") => return Ok(None),
            Some(from) => match Path::new(from).parent() {
                Some(dir) if dir.join(path).is_file() => dir.join(path),
                _ => return Ok(None),
            },
        };
        let canon = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        let key = canon.to_string_lossy().into_owned();
        let shown = from.map_or_else(|| path.to_string(), |_| p.to_string_lossy().into_owned());
        let (text, shown) = match self.1.get(&key) {
            Some(t) => {
                let named = translation_file(&shown, t);
                self.2.insert(named.clone());
                (t.clone(), named)
            }
            None => match std::fs::read_to_string(&canon) {
                Ok(t) => (t, shown),
                Err(e) => return Err(format!("cannot read `{}`: {e}", p.display())),
            },
        };
        Ok(Some(Loaded {
            key,
            path: shown,
            text,
        }))
    }

    fn embed(&mut self, from: &str, path: &str) -> Option<Vec<u8>> {
        embed_beside(from, path)
    }
}

/// The file the translation `text` of header `header` is named by, in the
/// temporary directory; written once a diagnostic points into it.
fn translation_file(header: &str, text: &str) -> String {
    let rel = badc::Compiler::zig_translation_path(header, text);
    std::env::temp_dir()
        .join(rel)
        .to_string_lossy()
        .into_owned()
}

/// Write each translation a diagnostic of `errs` names, so that the file
/// it names exists. The name is the text's digest, so a file there
/// already holds the text.
fn write_named_translations(
    errs: &[ZigError],
    files: &[(String, String, LineMap)],
    named: &badc::hash::HashSet<String>,
) {
    let cited = errs.iter().flat_map(|e| {
        e.file
            .iter()
            .chain(e.notes.iter().flat_map(|n| n.file.iter()))
    });
    for f in cited.filter(|f| named.contains(*f)) {
        let path = Path::new(f);
        let text = files.iter().find(|(p, _, _)| p == f).map(|(_, t, _)| t);
        let (Some(text), Some(dir)) = (text, path.parent()) else {
            continue;
        };
        if path.is_file() || std::fs::create_dir_all(dir).is_err() {
            continue;
        }
        // Renamed into place, so that a concurrent compile reads it whole.
        let part = path.with_extension(format!("zig.{}", std::process::id()));
        if std::fs::write(&part, text).is_err() || std::fs::rename(&part, path).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }
}

fn unreadable(e: String) -> ! {
    eprint_diagnostic(format!("badc: error: {e}"));
    std::process::exit(1);
}

/// The bytes of `path` beside the file whose key is `from`.
fn embed_beside(from: &str, path: &str) -> Option<Vec<u8>> {
    let dir = Path::new(from).parent().filter(|_| from != "-")?;
    std::fs::read(dir.join(path)).ok()
}

/// The Zig translation of each C header (`.h`) a `--zig-module` or
/// `--zig-dep` binds, by canonical path: importing the modules
/// `c_builtins` and `helpers` when the header's module depends on both, as
/// a build's translation step writes it, else their `std` namespaces.
fn translate_headers(cli: &Cli) -> badc::hash::HashMap<String, String> {
    let canon = |p: &str| {
        std::fs::canonicalize(p).map_or_else(|_| p.to_string(), |c| c.to_string_lossy().into())
    };
    let mut deps: badc::hash::HashMap<String, Vec<&str>> = Default::default();
    let mut module = None;
    for arg in &cli.front.zig_modules {
        match arg {
            ZigModuleArg::Module(_, path) => module = Some(canon(path)),
            ZigModuleArg::Dep(name, _) => {
                if let Some(m) = &module {
                    deps.entry(m.clone()).or_default().push(name);
                }
            }
        }
    }
    let mut out = badc::hash::HashMap::default();
    for arg in &cli.front.zig_modules {
        let (ZigModuleArg::Module(_, path) | ZigModuleArg::Dep(_, path)) = arg;
        let key = canon(path);
        if !path.ends_with(".h") || out.contains_key(&key) {
            continue;
        }
        let text = super::objects::zig_translate_header(cli, path);
        let built =
            (deps.get(&key)).is_some_and(|d| d.contains(&"c_builtins") && d.contains(&"helpers"));
        let text = match built {
            true => badc::Compiler::zig_module_imports(&text),
            false => text,
        };
        out.insert(key, text);
    }
    out
}

fn compile_zig_sources(cli: &Cli, zig_sources: &[String], stdin: &StdinSource) -> badc::Program {
    let mut loader = FsLoader(stdin, translate_headers(cli), Default::default());
    let mut builder = GraphBuilder::new();
    let mut add = |builder: &mut GraphBuilder, name: &str, path: &str| {
        (builder.add_module(&mut loader, name, path)).unwrap_or_else(|e| unreadable(e))
    };
    let root_id = add(&mut builder, "root", &zig_sources[0]);
    let mut module = root_id;
    for arg in &cli.front.zig_modules {
        match arg {
            ZigModuleArg::Module(name, path) => module = add(&mut builder, name, path),
            ZigModuleArg::Dep(name, path) => {
                if let (Some(m), Some(dep)) = (module, add(&mut builder, name, path)) {
                    builder.add_dep(m, name, dep);
                }
            }
        }
    }
    if let Some(ref std_dir) = cli.front.zig_std {
        let std_root = Path::new(std_dir).join("std.zig");
        let std_path = if std_root.is_file() {
            std_root
        } else {
            PathBuf::from(std_dir)
        };
        add(&mut builder, "std", &std_path.to_string_lossy());
    }
    // As `zig test` does, a test runner is the `root` module and runs the
    // tests of the main module, the user's.
    let mut main_module = None;
    if let Some(runner) = test_runner_path(cli) {
        add(&mut builder, "root", &runner.to_string_lossy());
        main_module = root_id;
    }
    let loaded = match builder.finish(&mut loader, main_module) {
        Ok(loaded) => loaded,
        Err(GraphError::Read(e)) => unreadable(e),
        Err(GraphError::Parse(errs, sources)) => {
            write_named_translations(&errs, &sources, &loader.2);
            print_zig_errors(&errs, &sources);
            std::process::exit(1);
        }
    };
    let translations = loader.2;

    let opts = CompileOptions::default()
        .with_target(cli.target)
        .with_stdlib(!cli.front.zig_no_stdlib && cli.front.zig_std.is_none())
        .with_upstream_std(cli.front.zig_std.is_some())
        .with_test_mode(cli.front.zig_test)
        .with_test_filter(cli.front.zig_test_filter.clone())
        .with_build_mode(parse_build_mode(cli))
        .with_output_mode(output_mode(cli));
    let mut opts = opts;
    opts.embedded_files = loaded.embedded_files;
    opts.cpu = badc::zig::cpu::CpuChoice::of_options(
        cli.target,
        cli.front.cpu_name.clone(),
        cli.front.aarch64_features,
        cli.front.x86_isa_chosen.then_some(cli.codegen.x86_features),
    );
    opts.x86_features = cli.codegen.x86_features;
    let keys = loaded.keys;
    opts.embed_loader = Some(badc::zig::EmbedLoader(std::rc::Rc::new(
        move |fid, path| embed_beside(keys.get(fid.0 as usize)?, path),
    )));

    let graph = loaded.graph;
    let mut file_meta = loaded.sources;
    for name in ["builtin", "std"] {
        if !graph.named_modules.contains_key(name)
            && let Some((path, source)) = added_module(name, &opts)
        {
            let map = LineMap::new(&source);
            file_meta.push((String::from(path), source.into_owned(), map));
        }
    }

    match compile_graph(graph, &opts) {
        Ok(prog) => prog,
        Err(errs) => {
            write_named_translations(&errs, &file_meta, &translations);
            print_zig_errors(&errs, &file_meta);
            std::process::exit(1);
        }
    }
}

fn print_zig_errors(errs: &[ZigError], files: &[(String, String, LineMap)]) {
    let default_map = LineMap::default();
    let source_of = |file: Option<&str>| {
        let found = file.and_then(|f| files.iter().find(|(p, _, _)| p == f));
        match found.or(files.first()) {
            Some((p, s, m)) => (p.as_str(), s.as_str(), m),
            None => ("<zig>", "", &default_map),
        }
    };
    let diags: Vec<_> = errs.iter().map(|e| e.to_diagnostic(source_of)).collect();
    let _ = eprint_diagnostics(&diags);
}

fn run_zig_in_process(
    cli: &Cli,
    zig_sources: &[String],
    inputs: &Inputs,
    stdin: &StdinSource,
) -> super::Exec {
    if !inputs.sources.is_empty() || !inputs.objects.is_empty() || !inputs.archives.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {} runs Zig sources directly and does not mix C/object/archive inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    super::native_link::refuse_in_process_wasm_target(cli);
    let program = compile_zig_sources(cli, zig_sources, stdin);
    let mut prog_args: Vec<String> = vec![zig_sources[0].clone()];
    if inputs.prog_args_start < cli.positional.len() {
        prog_args.extend(cli.positional[inputs.prog_args_start..].iter().cloned());
    }
    let front = super::native_link::embedded_compile_options(cli, "on-demand.c");
    if cli.mode == Mode::Jit {
        let mut jit_opts = NativeOptions::new()
            .with_inline_cap(cli.codegen.inline_cap)
            .with_diag(cli.front.diag.clone());
        jit_opts.fixed_regs = cli.codegen.fixed_regs;
        jit_opts.frame_larger_than = cli.codegen.frame_larger_than;
        jit_opts.dump_ssa = cli.codegen.dump_ssa;
        jit_opts.verify_ssa = cli.codegen.verify_ssa;
        if cli.front.optimize {
            jit_opts = jit_opts.with_optimize();
        }
        let tty = super::diag::color_diagnostics();
        let mut report = |d: &badc::diag::Diagnostic| {
            eprintln!("{}", rendered(d, tty));
        };
        let sources = OnDemandSources::new(badc::Target::host(), front)
            .with_required(cli.link.required.clone());
        return super::jit_exec(&program, &prog_args, jit_opts, &sources, &mut report);
    }
    let sources =
        OnDemandSources::new(program.target, front).with_required(cli.link.required.clone());
    let mut vm = Vm::with_sources(program, badc::StdHost::default(), &sources).with_args(prog_args);
    if cli.track_pointers {
        vm = vm.with_pointer_tracking();
    }
    if cli.trace {
        vm = vm.with_trace();
    }
    if cli.codegen.dump_ssa {
        eprint!("{}", vm.ssa_dump());
    }
    match vm.run() {
        Ok(res) => {
            use std::io::Write;
            let _ = std::io::stdout().flush();
            let _ = std::io::stderr().flush();
            std::process::exit(res as i32);
        }
        Err(e) => {
            eprint_diagnostic(e);
            std::process::exit(1);
        }
    }
}

fn zig_reloc_options(cli: &Cli, pic_link: bool) -> NativeOptions {
    let mut opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    opts.output_kind = OutputKind::Relocatable;
    opts
}

fn emit_zig_reloc_bytes(
    cli: &Cli,
    program: badc::Program,
    mut opts: NativeOptions,
) -> (Vec<u8>, String) {
    let want_listing = opts.listing;
    opts.output_kind = OutputKind::Relocatable;
    match badc::emit_native_reporting(program, cli.target, opts, None) {
        Ok(emitted) => {
            let bytes = if want_listing {
                emitted.listing.into_bytes()
            } else {
                emitted.image
            };
            (bytes, emitted.ssa_dump)
        }
        Err(e) => {
            super::diag::eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    }
}

fn compile_zig_objects(cli: &Cli, zig_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let mut opts = zig_reloc_options(cli, pic_link);
    opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };

    if let Some(out) = cli.output_path.as_deref() {
        if !inputs.sources.is_empty() {
            eprint_diagnostic(
                "badc: error: -c -o cannot mix C and Zig inputs into a single output file",
            );
            std::process::exit(1);
        }
        let program = compile_zig_sources(cli, zig_sources, stdin);
        let (bytes, dump) = emit_zig_reloc_bytes(cli, program, opts);
        eprint!("{dump}");
        if cli.assembly && out == Path::new("-") {
            use std::io::Write;
            let _ = std::io::stdout().write_all(&bytes);
            return;
        }
        write_output(out, &bytes, cli.target, cli.quiet, false);
        return;
    }

    for src in zig_sources {
        let program = compile_zig_sources(cli, core::slice::from_ref(src), stdin);
        let (bytes, dump) = emit_zig_reloc_bytes(cli, program, opts.clone());
        eprint!("{dump}");
        let out = Path::new(src)
            .with_extension(extension)
            .file_name()
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(src).with_extension(extension));
        write_output(&out, &bytes, cli.target, cli.quiet, false);
    }
    if !inputs.sources.is_empty() {
        super::objects::compile_objects(cli, inputs, stdin);
    }
}

fn build_zig_archive(cli: &Cli, zig_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    let Some(out_path) = cli.output_path.clone() else {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    };
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let opts = zig_reloc_options(cli, pic_link);
    let program = compile_zig_sources(cli, zig_sources, stdin);
    let (bytes, dump) = emit_zig_reloc_bytes(cli, program, opts);
    eprint!("{dump}");
    let first = &zig_sources[0];
    let defined = native_defined_globals(&bytes, first, cli.target).unwrap_or_else(|e| {
        eprint_diagnostic(e);
        std::process::exit(1);
    });
    let base = Path::new(first)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("zig"));
    let mut members = vec![badc::ArchiveMember {
        name: format!("{base}.o"),
        bytes,
    }];
    let mut sym_index = vec![(0usize, defined)];
    for (member, c_defined) in
        super::objects::compile_c_archive_members(cli, &inputs.sources, stdin)
    {
        sym_index.push((members.len(), c_defined));
        members.push(member);
    }
    for (i, obj_path) in inputs.objects.iter().enumerate() {
        let obase = Path::new(obj_path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("obj{i}"));
        let obytes = std::fs::read(obj_path).unwrap_or_else(|e| {
            eprint_diagnostic(format!("badc: error: cannot read `{obj_path}`: {e}"));
            std::process::exit(1);
        });
        if !badc::is_native_object(&obytes) {
            eprint_diagnostic(format!(
                "badc: error: `{obj_path}`: {}",
                unreadable_object_reason(&obytes, cli.target)
            ));
            std::process::exit(1);
        }
        let odef = native_defined_globals(&obytes, obj_path, cli.target).unwrap_or_else(|e| {
            eprint_diagnostic(e);
            std::process::exit(1);
        });
        sym_index.push((members.len(), odef));
        members.push(badc::ArchiveMember {
            name: format!("{obase}.o"),
            bytes: obytes,
        });
    }
    let blob = badc::write_archive(&members, &sym_index);
    write_output(&out_path, &blob, cli.target, cli.quiet, false);
}

fn link_zig_image(cli: &Cli, zig_sources: &[String], inputs: Inputs, stdin: &StdinSource) {
    let program = compile_zig_sources(cli, zig_sources, stdin);
    if cli.target.is_wasm() {
        let reloc_opts = zig_reloc_options(cli, false);
        let (bytes, dump) = emit_zig_reloc_bytes(cli, program, reloc_opts);
        eprint!("{dump}");
        let first = &zig_sources[0];
        super::native_link::link_wasm_bytes_with_prebuilt(
            cli,
            inputs,
            stdin,
            &bytes,
            first,
            Some(first),
        );
        return;
    }
    let placed = cli.mode == Mode::NativeExecutable
        && cli.exec_form().placed()
        && cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut reloc_opts = zig_reloc_options(cli, !placed);
    if cli.mode == Mode::SharedLibrary {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    let (bytes, dump) = emit_zig_reloc_bytes(cli, program, reloc_opts);
    eprint!("{dump}");
    let first = &zig_sources[0];
    let mut obj = match badc::parse_native_elf(&bytes) {
        Ok(o) => o,
        Err(e) => {
            eprint_diagnostic(format!("badc: {first}: {e}"));
            std::process::exit(1);
        }
    };
    obj.source = first.clone();
    super::native_link::link_image_with_prebuilt(cli, inputs, stdin, vec![obj], Some(first));
}

/// The test runner of a `--zig-test` build: `--zig-test-runner`, or with
/// `--zig-std` the runner of that Zig library, `compiler/test_runner.zig`.
fn test_runner_path(cli: &Cli) -> Option<PathBuf> {
    if !cli.front.zig_test {
        return None;
    }
    if let Some(ref p) = cli.front.zig_test_runner {
        return Some(PathBuf::from(p));
    }
    let std_dir = PathBuf::from(cli.front.zig_std.as_ref()?);
    let std_dir = if std_dir.is_file() {
        std_dir.parent()?.to_path_buf()
    } else {
        std_dir
    };
    let runner = std_dir.parent()?.join("compiler").join("test_runner.zig");
    if !runner.is_file() {
        eprint_diagnostic(format!(
            "badc: error: no Zig test runner at `{}`; name one with --zig-test-runner=<path>",
            runner.display()
        ));
        std::process::exit(1);
    }
    Some(runner)
}
