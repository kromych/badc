//! CLI driver entry point for Zig (`.zig`) translation units.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use badc::zig::{
    BuildMode, CompileOptions, FileId, LineMap, ModuleGraph, OutputMode, SourceFile, ZigError,
    added_module, collect_ast_imports, compile_graph, parse, render_at,
};
use badc::{NativeOptions, OnDemandSources, OutputKind, Vm};

use super::args::Cli;
use super::diag::{eprint_diagnostic, rendered};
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

fn compile_zig_sources(cli: &Cli, zig_sources: &[String], stdin: &StdinSource) -> badc::Program {
    let root_path = &zig_sources[0];
    let mut files: Vec<SourceFile> = Vec::new();
    let mut file_texts: Vec<String> = Vec::new();
    let mut file_dirs: Vec<Option<PathBuf>> = Vec::new();
    let mut path_to_id: BTreeMap<PathBuf, FileId> = BTreeMap::new();
    let mut named_modules: BTreeMap<String, FileId> = BTreeMap::new();
    let mut relative_imports: BTreeMap<(FileId, String), FileId> = BTreeMap::new();
    let mut embedded_files: BTreeMap<(FileId, String), Vec<u8>> = BTreeMap::new();
    let mut queue: VecDeque<FileId> = VecDeque::new();

    let load_one = |path_str: &str,
                    mod_name: String,
                    sub_path: String,
                    files: &mut Vec<SourceFile>,
                    file_texts: &mut Vec<String>,
                    file_dirs: &mut Vec<Option<PathBuf>>,
                    path_to_id: &mut BTreeMap<PathBuf, FileId>,
                    queue: &mut VecDeque<FileId>|
     -> FileId {
        let (src, dir, display_path) = if path_str == "-" {
            (stdin.read(), None, String::from("<stdin>"))
        } else {
            let p = Path::new(path_str);
            let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            if let Some(&existing) = path_to_id.get(&canon) {
                return existing;
            }
            let text = std::fs::read_to_string(&canon).unwrap_or_else(|e| {
                eprint_diagnostic(format!("badc: error: cannot read `{path_str}`: {e}"));
                std::process::exit(1);
            });
            let d = canon.parent().map(PathBuf::from);
            (text, d, path_str.to_string())
        };
        let map = LineMap::new(&src);
        let ast = match parse(&src) {
            Ok(a) => a,
            Err(errs) => {
                print_zig_errors(&errs, &[(display_path, src, map)]);
                std::process::exit(1);
            }
        };
        let fid = FileId(files.len() as u32);
        if path_str != "-" {
            let p = Path::new(path_str);
            let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            path_to_id.insert(canon, fid);
        }
        files.push(SourceFile {
            name: mod_name,
            path: display_path,
            sub_path,
            ast,
            line_map: map,
        });
        file_texts.push(src);
        file_dirs.push(dir);
        queue.push_back(fid);
        fid
    };

    let root_id = load_one(
        root_path,
        String::from("root"),
        file_name(root_path),
        &mut files,
        &mut file_texts,
        &mut file_dirs,
        &mut path_to_id,
        &mut queue,
    );
    named_modules.insert(String::from("root"), root_id);

    // Load `--zig-dep=<name>=<path>` modules.
    for (dep_name, dep_path) in &cli.front.zig_deps {
        let did = load_one(
            dep_path,
            dep_name.clone(),
            file_name(dep_path),
            &mut files,
            &mut file_texts,
            &mut file_dirs,
            &mut path_to_id,
            &mut queue,
        );
        named_modules.insert(dep_name.clone(), did);
    }

    // Load `--zig-std=<dir>` if supplied.
    if let Some(ref std_dir) = cli.front.zig_std {
        let std_root = Path::new(std_dir).join("std.zig");
        let std_path = if std_root.is_file() {
            std_root
        } else {
            PathBuf::from(std_dir)
        };
        let sid = load_one(
            &std_path.to_string_lossy(),
            String::from("std"),
            file_name(&std_path.to_string_lossy()),
            &mut files,
            &mut file_texts,
            &mut file_dirs,
            &mut path_to_id,
            &mut queue,
        );
        named_modules.insert(String::from("std"), sid);
    }

    // As `zig test` does, a test runner is the `root` module and runs the
    // tests of the main module, the user's.
    let mut main_module = None;
    if let Some(runner) = test_runner_path(cli) {
        let runner = runner.to_string_lossy();
        let rid = load_one(
            &runner,
            String::from("root"),
            file_name(&runner),
            &mut files,
            &mut file_texts,
            &mut file_dirs,
            &mut path_to_id,
            &mut queue,
        );
        named_modules.insert(String::from("root"), rid);
        main_module = Some(root_id);
    }

    // Recursively discover relative `@import("...zig")` and `@embedFile("...")`.
    while let Some(fid) = queue.pop_front() {
        let (imps, embeds) = collect_ast_imports(&files[fid.0 as usize].ast);
        let base_dir = file_dirs[fid.0 as usize].clone();
        let base_sub = files[fid.0 as usize].sub_path.clone();
        for imp in imps {
            if imp == "std" || imp == "builtin" || imp == "root" || named_modules.contains_key(&imp)
            {
                continue;
            }
            if !imp.ends_with(".zig") {
                continue;
            }
            let Some(ref dir) = base_dir else {
                continue;
            };
            let cand = dir.join(&imp);
            if cand.is_file() {
                let stem = cand
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| imp.clone());
                let child_id = load_one(
                    &cand.to_string_lossy(),
                    stem,
                    module_sub_path(&base_sub, &imp),
                    &mut files,
                    &mut file_texts,
                    &mut file_dirs,
                    &mut path_to_id,
                    &mut queue,
                );
                relative_imports.insert((fid, imp.clone()), child_id);
                if let Some(stripped) = imp.strip_prefix("./") {
                    relative_imports.insert((fid, stripped.to_string()), child_id);
                }
            }
        }
        for emb in embeds {
            if let Some(ref dir) = base_dir
                && let Ok(bytes) = std::fs::read(dir.join(&emb))
            {
                embedded_files.insert((fid, emb), bytes);
            }
        }
    }

    let opts = CompileOptions::default()
        .with_target(cli.target)
        .with_stdlib(!cli.front.zig_no_stdlib && cli.front.zig_std.is_none())
        .with_upstream_std(cli.front.zig_std.is_some())
        .with_test_mode(cli.front.zig_test)
        .with_test_filter(cli.front.zig_test_filter.clone())
        .with_build_mode(parse_build_mode(cli))
        .with_output_mode(output_mode(cli));
    let mut opts = opts;
    opts.embedded_files = embedded_files;
    // The CPU and extensions the ISA options select, as a C unit takes them.
    let chosen = match cli.target.is_aarch64() {
        true => cli.front.aarch64_features.map(|f| f.names().collect()),
        false => cli
            .front
            .x86_isa_chosen
            .then(|| cli.codegen.x86_features.names().collect()),
    };
    opts.cpu = badc::zig::cpu::CpuChoice {
        model: cli.front.cpu_name.clone(),
        features: chosen.unwrap_or_default(),
    };
    opts.x86_features = cli.codegen.x86_features;
    let dirs = file_dirs.clone();
    opts.embed_loader = Some(badc::zig::EmbedLoader(std::rc::Rc::new(
        move |fid, path| {
            let dir = dirs.get(fid.0 as usize)?.as_ref()?;
            std::fs::read(dir.join(path)).ok()
        },
    )));

    let mut file_meta: Vec<(String, String, LineMap)> = files
        .iter()
        .zip(file_texts.iter())
        .map(|(f, t)| (f.path.clone(), t.clone(), f.line_map.clone()))
        .collect();
    for name in ["builtin", "std"] {
        if !named_modules.contains_key(name)
            && let Some((path, source)) = added_module(name, &opts)
        {
            let map = LineMap::new(&source);
            file_meta.push((String::from(path), source.into_owned(), map));
        }
    }

    let graph = ModuleGraph {
        main_module,
        files,
        named_modules,
        relative_imports,
    };

    match compile_graph(graph, &opts) {
        Ok(prog) => prog,
        Err(errs) => {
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
    for err in errs {
        let (fname, src, map) = source_of(err.file.as_deref());
        let mut text = err.render_rich(fname, src, map);
        for n in &err.notes {
            let (fname, src, map) = source_of(n.file.as_deref());
            text.push_str(&render_at("note", fname, src, map, n.span, &n.message));
        }
        eprint_diagnostic(text);
    }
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

/// The name of the file at `path`, the module-relative path of a module's root.
fn file_name(path: &str) -> String {
    let name = Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned());
    name.unwrap_or_else(|| String::from(path))
}

/// The module-relative path of `imp` imported from the file at `from`.
fn module_sub_path(from: &str, imp: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for c in imp.split('/') {
        match c {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(c),
        }
    }
    parts.join("/")
}
