//! CLI driver entry point for C3 (`.c3` / `.c3i`) translation units.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use badc::c3::ast::{FeatDefDecl, TopDecl};
use badc::c3::{
    C3Error, CompileOptions, LineMap, SourceUnit, check_units_with_warnings, collect_unit_embeds,
    collect_unit_imports, is_stdlib_module, parse,
};
use badc::{NativeOptions, OnDemandSources, OutputKind, Vm};

use super::args::Cli;
use super::c3_project::{
    C3ManifestBundle, C3TargetType, collect_files_in_dir, load_c3_library, load_c3_project,
    path_stays_within_root,
};
use super::diag::{eprint_diagnostic, eprint_diagnostics, rendered};
use super::inputs::{
    Inputs, LinkInput, StdinSource, native_defined_globals, unreadable_object_reason,
};
use super::options::{Mode, SourceKind};
use super::output::write_output;

struct LoadedUnit {
    path: String,
    source: String,
    map: LineMap,
    unit: SourceUnit,
}

/// Dispatch a CLI invocation containing one or more C3 sources or a `--c3-project`.
pub(crate) fn run_c3(
    mut cli: Cli,
    mut inputs: Inputs,
    stdin: &StdinSource,
    mut objects: super::programs::Objects,
) {
    let mut c3_sources = inputs.take_sources(|src| cli.front.source_kind(src).is_c3());

    let mut bundle = C3ManifestBundle::default();
    if let Some(proj) = cli.front.c3_project.clone()
        && let Err(e) = load_c3_project(
            &proj,
            cli.front.c3_target.as_deref(),
            cli.target,
            &mut bundle,
        )
    {
        eprint_diagnostic(format!("badc: error: {e}"));
        std::process::exit(1);
    }
    let mut visited_libs = BTreeSet::new();
    let dep_search: Vec<PathBuf> = bundle.search_dirs.clone();
    for lib_arg in cli.front.c3_libs.clone() {
        if let Err(e) = load_c3_library(
            Path::new(&lib_arg),
            cli.target,
            &dep_search,
            &mut visited_libs,
            &mut bundle,
        ) {
            eprint_diagnostic(format!("badc: error: {e}"));
            std::process::exit(1);
        }
    }
    apply_manifest_bundle(&mut cli, &mut c3_sources, &mut inputs, &bundle);
    if inputs
        .sources
        .iter()
        .any(|src| super::programs::frontend(cli.front.source_kind(src)).is_some())
    {
        super::programs::check_mixed(&cli);
    }
    cli.front.c3_defines_reach_c =
        (inputs.sources.iter()).any(|s| cli.front.source_kind(s).takes_macros());

    if c3_sources.is_empty() {
        eprint_diagnostic("badc: error: no C3 source files specified");
        std::process::exit(1);
    }

    if cli.syntax_only {
        let _ = compile_c3_sources(&cli, &c3_sources, &bundle.search_dirs, stdin, false);
        return objects.finish(cli, inputs, stdin);
    }

    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        let exec = run_c3_in_process(&cli, &c3_sources, &bundle.search_dirs, &inputs, stdin);
        return super::hand_off(exec);
    }

    if cli.compile_only {
        compile_c3_objects(&cli, &c3_sources, &bundle.search_dirs, &inputs, stdin);
        return objects.finish(cli, inputs, stdin);
    }

    if cli.mode == Mode::BuildArchive {
        build_c3_archive(&cli, &c3_sources, &bundle.search_dirs, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary {
        let program = compile_c3_sources(&cli, &c3_sources, &bundle.search_dirs, stdin, false);
        objects.emit(&cli, program, &c3_sources[0]);
        return objects.finish(cli, inputs, stdin);
    }

    eprint_diagnostic(format!(
        "badc: error: {} is not supported for C3 sources",
        cli.mode.flag_name()
    ));
    std::process::exit(1);
}

fn apply_manifest_bundle(
    cli: &mut Cli,
    c3_sources: &mut Vec<String>,
    inputs: &mut Inputs,
    bundle: &C3ManifestBundle,
) {
    let mut seen_c3: BTreeSet<String> = c3_sources.iter().cloned().collect();
    for src in &bundle.c3_sources {
        if seen_c3.insert(src.clone()) {
            c3_sources.push(src.clone());
        }
    }
    let mut seen_c: BTreeSet<String> = inputs.sources.iter().cloned().collect();
    for src in &bundle.c_sources {
        if super::programs::frontend(cli.front.source_kind(src)).is_some() {
            eprint_diagnostic(format!(
                "badc: error: `{src}` in c-sources requires its own frontend"
            ));
            std::process::exit(1);
        }
        if seen_c.insert(src.clone()) {
            let idx = inputs.sources.len();
            inputs.sources.push(src.clone());
            inputs.ordered.push(LinkInput::Source(idx));
        }
    }
    for inc in &bundle.c_include_dirs {
        if !cli.front.include_paths.iter().any(|p| p == inc) {
            cli.front.include_paths.push(inc.clone());
        }
    }
    for feat in &bundle.features {
        if !cli.front.defines.iter().any(|(n, _)| n == feat) {
            cli.front.defines.push((feat.clone(), String::from("1")));
        }
    }
    if !cli.syntax_only && !cli.compile_only && cli.mode == Mode::NativeExecutable {
        match bundle.target_type {
            Some(C3TargetType::Executable) => {
                if cli.output_path.is_none()
                    && let Some(name) = &bundle.default_output
                {
                    let exe_name = if cli.target.is_windows() && !name.ends_with(".exe") {
                        format!("{name}.exe")
                    } else if cli.target.is_wasm() && !name.ends_with(".wasm") {
                        format!("{name}.wasm")
                    } else {
                        name.clone()
                    };
                    cli.output_path = Some(PathBuf::from(exe_name));
                }
            }
            Some(C3TargetType::StaticLib) => {
                cli.mode = Mode::BuildArchive;
                if cli.output_path.is_none()
                    && let Some(name) = &bundle.default_output
                {
                    cli.output_path = Some(PathBuf::from(format!("lib{name}.a")));
                }
            }
            Some(C3TargetType::DynamicLib) => {
                cli.mode = Mode::SharedLibrary;
                if cli.output_path.is_none()
                    && let Some(name) = &bundle.default_output
                {
                    let ext = cli.target.binary_format().shared_lib_ext();
                    cli.output_path = Some(PathBuf::from(format!("lib{name}.{ext}")));
                }
            }
            _ => {}
        }
    }
    if !bundle.linked_libraries.is_empty() {
        for ll in &bundle.linked_libraries {
            inputs.push_linked_library(ll.clone());
        }
        inputs.resolve_libraries(cli);
    }
}

fn default_module_name(path: &str) -> String {
    if path == "-" {
        return String::from("main");
    }
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main");
    let mut out = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        format!("m_{out}")
    } else {
        out
    }
}

fn load_unit(path: &str, stdin: &StdinSource) -> LoadedUnit {
    let source = if path == "-" {
        stdin.read()
    } else {
        match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprint_diagnostic(format!("badc: error: cannot read `{path}`: {e}"));
                std::process::exit(1);
            }
        }
    };
    let map = LineMap::new(&source);
    let file = match parse(&source) {
        Ok(f) => f,
        Err(errs) => {
            report_c3_errors(&errs, path, &source, &map, &BTreeMap::new());
            std::process::exit(1);
        }
    };
    let unit = SourceUnit {
        default_module: default_module_name(path),
        file_name: path.to_string(),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file,
    };
    LoadedUnit {
        path: path.to_string(),
        source,
        map,
        unit,
    }
}

fn unit_defined_modules(unit: &SourceUnit) -> Vec<String> {
    let mut mods = Vec::new();
    for sec in &unit.file.sections {
        if !sec.name.is_empty() {
            mods.push(sec.name.join("::"));
        } else {
            mods.push(unit.default_module.clone());
        }
    }
    if mods.is_empty() {
        mods.push(unit.default_module.clone());
    }
    mods
}

fn find_module_files(
    mod_path: &str,
    search_dirs: &[PathBuf],
    stdlib_dir: Option<&Path>,
    freestanding: bool,
) -> Vec<PathBuf> {
    let rel: PathBuf = mod_path.split("::").collect();
    let mut found_c3 = BTreeSet::new();
    let mut found_c3i = BTreeSet::new();
    let mut direct_c3_hit = false;

    let mut probe_in = |base: &Path, sub: &Path| {
        let c3 = base.join(sub).with_extension("c3");
        let c3i = base.join(sub).with_extension("c3i");
        if c3.is_file() {
            direct_c3_hit = true;
            found_c3.insert(c3);
        } else if c3i.is_file() {
            found_c3i.insert(c3i);
        }
        let dir = base.join(sub);
        if dir.is_dir() {
            for f in collect_files_in_dir(&dir, true, &["c3", "c3i"]) {
                if !freestanding && is_freestanding_only_stdlib_path(&f) {
                    continue;
                }
                if f.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("c3i"))
                {
                    found_c3i.insert(f);
                } else {
                    found_c3.insert(f);
                }
            }
        }
    };

    for dir in search_dirs {
        probe_in(dir, &rel);
    }
    if let Some(std_dir) = stdlib_dir {
        if mod_path == "std" {
            probe_in(std_dir, Path::new(""));
        } else if let Some(rest) = mod_path.strip_prefix("std::") {
            let sub: PathBuf = rest.split("::").collect();
            probe_in(std_dir, &sub);
        }
    }
    if direct_c3_hit {
        found_c3i.retain(|p| {
            let stem = p.file_stem();
            !found_c3.iter().any(|c| c.file_stem() == stem)
        });
    }
    let mut out: Vec<PathBuf> = found_c3.into_iter().collect();
    out.extend(found_c3i);
    out
}

fn is_freestanding_only_stdlib_path(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c.as_os_str().to_str(), Some("_nolibc" | "_compiler_rt")))
}

fn is_nolibc_stdlib_path(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c.as_os_str().to_str(), Some("_nolibc")))
}

/// Fast scan of `module <path>` declarations in a `.c3`/`.c3i` file so stdlib
/// module discovery resolves multi-file modules, renamed directories (`threads/`
/// -> `std::thread`), and non-`std::` root modules (`libc`, `libc::os`).
fn scan_file_module_headers(src: &str) -> Vec<String> {
    let mut mods = Vec::new();
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut line_start = true;
    while i < n {
        let b = bytes[i];
        if b == b'\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            continue;
        }
        // Line comment
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nestable block comment `/* ... */`
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1u32;
            while i + 1 < n && depth > 0 {
                if bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Doc comment `<* ... *>`
        if b == b'<' && i + 1 < n && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < n {
                if bytes[i] == b'*' && bytes[i + 1] == b'>' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if line_start
            && src[i..].starts_with("module")
            && bytes.get(i + 6).is_some_and(|c| c.is_ascii_whitespace())
        {
            let mut j = i + 6;
            while j < n && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let start = j;
            while j < n
                && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b':')
            {
                j += 1;
            }
            if j > start {
                let m = &src[start..j];
                if !mods.iter().any(|existing| existing == m) {
                    mods.push(m.to_string());
                }
            }
            i = j;
            line_start = false;
            continue;
        }
        line_start = false;
        i += 1;
    }
    mods
}

/// The library's modules and their files, and the files that use
/// `$featdef`: c3c parses every library file, so the features they
/// declare are declared for any program.
fn build_stdlib_index(std_dir: &Path, freestanding: bool) -> StdlibIndex {
    let mut index: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    let mut featdef_files = Vec::new();
    for f in collect_files_in_dir(std_dir, true, &["c3", "c3i"]) {
        let Ok(src) = std::fs::read_to_string(&f) else {
            continue;
        };
        if src.contains("$featdef") {
            featdef_files.push(f.clone());
        }
        if !freestanding && is_nolibc_stdlib_path(&f) {
            continue;
        }
        let mods = scan_file_module_headers(&src);
        if mods.is_empty() {
            let def = default_module_name(&f.to_string_lossy());
            index.entry(def).or_default().push(f);
        } else {
            for m in mods {
                index.entry(m).or_default().push(f.clone());
            }
        }
    }
    (index, featdef_files)
}

type StdlibIndex = (BTreeMap<String, Vec<PathBuf>>, Vec<PathBuf>);

/// The `$featdef` declarations of the library files a program does not load.
fn library_feature_defs(files: &[PathBuf], loaded: &BTreeSet<PathBuf>) -> Vec<FeatDefDecl> {
    let mut out = Vec::new();
    for f in files {
        let canon = std::fs::canonicalize(f).unwrap_or_else(|_| f.clone());
        if loaded.contains(&canon) {
            continue;
        }
        let Ok(Ok(file)) = std::fs::read_to_string(f).map(|src| parse(&src)) else {
            continue;
        };
        for sec in file.sections {
            out.extend(sec.decls.into_iter().filter_map(|d| match d {
                TopDecl::FeatDef(fd) => Some(fd),
                _ => None,
            }));
        }
    }
    out
}

fn lookup_stdlib_index(index: &BTreeMap<String, Vec<PathBuf>>, mod_path: &str) -> Vec<PathBuf> {
    let mut out = BTreeSet::new();
    let prefix = format!("{mod_path}::");
    for (k, files) in index {
        if k == mod_path || k.starts_with(&prefix) {
            for f in files {
                out.insert(f.clone());
            }
        }
    }
    out.into_iter().collect()
}

fn resolve_stdlib_dir(raw: &str) -> (PathBuf, bool) {
    let p = PathBuf::from(raw);
    let sub = p.join("std");
    if sub.is_dir() {
        (sub, true)
    } else {
        (p, false)
    }
}

fn load_embedded_file(
    rel: &str,
    base_dir: Option<&Path>,
    search_dirs: &[PathBuf],
) -> Option<Vec<u8>> {
    if let Some(dir) = base_dir
        && let Ok(safe) = path_stays_within_root(dir, rel)
        && let Ok(bytes) = std::fs::read(safe)
    {
        return Some(bytes);
    }
    for dir in search_dirs {
        if let Ok(safe) = path_stays_within_root(dir, rel)
            && let Ok(bytes) = std::fs::read(safe)
        {
            return Some(bytes);
        }
    }
    None
}

fn collect_search_dirs(cli: &Cli, sources: &[String], extra_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = BTreeSet::new();
    for src in sources {
        if src == "-" {
            continue;
        }
        if let Some(parent) = Path::new(src).parent() {
            let p = if parent.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                parent.to_path_buf()
            };
            if seen.insert(p.clone()) {
                dirs.push(p);
            }
        }
    }
    for d in extra_dirs {
        if seen.insert(d.clone()) {
            dirs.push(d.clone());
        }
    }
    for inc in cli
        .front
        .include_paths
        .iter()
        .chain(cli.front.quote_include_paths.iter())
    {
        let p = PathBuf::from(inc);
        if seen.insert(p.clone()) {
            dirs.push(p);
        }
    }
    if let Some(raw_std) = &cli.front.c3_stdlib {
        let (std_dir, descended) = resolve_stdlib_dir(raw_std);
        if descended
            && let Some(parent) = std_dir.parent()
            && !parent.as_os_str().is_empty()
            && seen.insert(parent.to_path_buf())
        {
            dirs.push(parent.to_path_buf());
        }
    }
    dirs
}

fn compile_c3_sources(
    cli: &Cli,
    c3_sources: &[String],
    extra_search_dirs: &[PathBuf],
    stdin: &StdinSource,
    discovered_external_only: bool,
) -> badc::Program {
    check_c3_sources(
        cli,
        c3_sources,
        if discovered_external_only && c3_sources.len() == 1 {
            c3_sources
        } else {
            &[]
        },
        extra_search_dirs,
        stdin,
        discovered_external_only,
    )
    .into_program()
}

fn check_c3_sources(
    cli: &Cli,
    c3_sources: &[String],
    sibling_sources: &[String],
    extra_search_dirs: &[PathBuf],
    stdin: &StdinSource,
    discovered_external_only: bool,
) -> badc::c3::CheckedUnits {
    let mut loaded: Vec<LoadedUnit> = Vec::new();
    let mut loaded_paths: BTreeSet<PathBuf> = BTreeSet::new();
    let mut defined_mods: BTreeSet<String> = BTreeSet::new();

    for src in c3_sources {
        if src != "-" {
            let p = std::fs::canonicalize(src).unwrap_or_else(|_| PathBuf::from(src));
            loaded_paths.insert(p);
        }
        let lu = load_unit(src, stdin);
        for m in unit_defined_modules(&lu.unit) {
            defined_mods.insert(m);
        }
        loaded.push(lu);
    }

    for sib in sibling_sources {
        if sib == "-" && c3_sources.contains(sib) {
            continue;
        }
        let p = std::fs::canonicalize(sib).unwrap_or_else(|_| PathBuf::from(sib));
        if !loaded_paths.insert(p) {
            continue;
        }
        let mut lu = load_unit(sib, stdin);
        lu.unit.external_only = true;
        for m in unit_defined_modules(&lu.unit) {
            defined_mods.insert(m);
        }
        loaded.push(lu);
    }

    let object_group = sibling_sources
        .iter()
        .position(|source| Some(source) == c3_sources.first())
        .map(|index| badc::c3::ObjectGroup {
            index,
            count: loaded.len(),
        });
    let stdlib_dir = cli
        .front
        .c3_stdlib
        .as_deref()
        .map(|s| resolve_stdlib_dir(s).0);
    if let Some(ref sd) = stdlib_dir
        && !sd.is_dir()
    {
        eprint_diagnostic(format!(
            "badc: error: --c3-stdlib directory `{}` does not exist",
            sd.display()
        ));
        std::process::exit(1);
    }
    let use_bundled_stdlib = !cli.front.c3_no_stdlib && stdlib_dir.is_none();

    let freestanding = cli.freestanding || cli.front.freestanding;
    // Recursively discover imported `.c3` / `.c3i` files from search dirs and `--c3-stdlib`.
    let stdlib_index = stdlib_dir
        .as_deref()
        .map(|sd| build_stdlib_index(sd, freestanding));
    let search_dirs = collect_search_dirs(cli, c3_sources, extra_search_dirs);
    let mut queue: VecDeque<String> = VecDeque::new();
    if stdlib_dir.is_some() && !cli.front.c3_no_stdlib {
        queue.push_back(String::from("std::core"));
    }
    for lu in &loaded {
        for imp in collect_unit_imports(&lu.unit.file) {
            queue.push_back(imp);
        }
    }
    let mut queued: BTreeSet<String> = queue.iter().cloned().collect();
    let enqueue_parents = |m: &str, queued: &mut BTreeSet<String>, queue: &mut VecDeque<String>| {
        let mut cur = m;
        while let Some((parent, _)) = cur.rsplit_once("::") {
            if parent.is_empty() || parent == "std" {
                break;
            }
            let ps = parent.to_string();
            if queued.insert(ps.clone()) {
                queue.push_back(ps);
            }
            cur = parent;
        }
    };
    for m in &defined_mods {
        enqueue_parents(m, &mut queued, &mut queue);
    }
    while let Some(mod_path) = queue.pop_front() {
        let mut found_files = Vec::new();
        if let Some((ref idx, _)) = stdlib_index {
            found_files = lookup_stdlib_index(idx, &mod_path);
        }
        if found_files.is_empty() && !defined_mods.contains(&mod_path) {
            found_files =
                find_module_files(&mod_path, &search_dirs, stdlib_dir.as_deref(), freestanding);
        }
        if !found_files.is_empty() {
            for found in found_files {
                let canon = std::fs::canonicalize(&found).unwrap_or_else(|_| found.clone());
                if !loaded_paths.insert(canon) {
                    continue;
                }
                let path_str = found.to_string_lossy().into_owned();
                let mut lu = load_unit(&path_str, stdin);
                if discovered_external_only {
                    lu.unit.external_only = true;
                }
                for m in unit_defined_modules(&lu.unit) {
                    enqueue_parents(&m, &mut queued, &mut queue);
                    defined_mods.insert(m);
                }
                for imp in collect_unit_imports(&lu.unit.file) {
                    if queued.insert(imp.clone()) {
                        queue.push_back(imp);
                    }
                }
                loaded.push(lu);
            }
        } else if use_bundled_stdlib
            && !defined_mods.contains(&mod_path)
            && is_stdlib_module(&mod_path)
        {
            // Bundled stdlib module will be attached automatically by compile_units.
        }
    }

    if let Some(sd) = stdlib_dir
        .as_deref()
        .and_then(|d| std::fs::canonicalize(d).ok())
    {
        for l in &mut loaded {
            l.unit.is_stdlib = std::fs::canonicalize(&l.path).is_ok_and(|p| p.starts_with(&sd));
        }
    }
    for l in &mut loaded {
        l.unit.is_interface = matches!(
            cli.front.source_kind(&l.path),
            SourceKind::C3 { interface: true }
        );
    }
    let units: Vec<SourceUnit> = loaded.iter().map(|l| l.unit.clone()).collect();
    let debug_sources: Vec<(String, LineMap)> = loaded
        .iter()
        .map(|l| (l.path.clone(), l.map.clone()))
        .collect();
    let debug_texts: Vec<String> = loaded.iter().map(|l| l.source.clone()).collect();
    let mut opts = CompileOptions::default()
        .with_target(cli.target)
        .with_runtime_checks(!cli.front.c3_no_checks)
        .with_optimize(cli.front.optimize)
        .with_translation_time(cli.front.translation_time)
        .with_stdlib(use_bundled_stdlib)
        .with_test_mode(cli.front.c3_test)
        .with_debug_sources(debug_sources)
        .with_debug_texts(debug_texts)
        .with_diag(cli.front.diag.clone())
        .with_defines_reach_c(cli.front.c3_defines_reach_c);
    opts.object_group = object_group;
    if let Some((_, ref files)) = stdlib_index {
        opts = opts.with_library_feature_defs(library_feature_defs(files, &loaded_paths));
    }
    if let Some(ref rt_mod) = cli.front.c3_compiler_rt_module {
        opts = opts.with_compiler_rt_module(rt_mod.clone());
    }
    // In a build with sources the C preprocessor runs over, a `-D` or `-U`
    // naming a built-in feature is for C.
    let for_c = cli.front.c3_defines_reach_c;
    for (name, _) in &cli.front.defines {
        if badc::c3::is_builtin_feature(name) {
            if for_c {
                continue;
            }
            eprint_diagnostic(format!(
                "badc: error: '{name}' is a built-in feature and cannot be set with '-D' \
                 or added as a project 'feature'."
            ));
            std::process::exit(1);
        }
        if !cli.front.undefines.iter().any(|u| u == name) {
            opts = opts.with_feature(name.clone());
        }
    }
    for name in &cli.front.undefines {
        if badc::c3::is_builtin_feature(name) {
            if for_c {
                continue;
            }
            eprint_diagnostic(format!(
                "badc: error: '{name}' is a built-in feature and cannot be removed with '-U'."
            ));
            std::process::exit(1);
        }
        opts = opts.with_removed_feature(name.clone());
    }
    if freestanding && !opts.features.contains("LIBC") {
        opts = opts.with_feature("NO_LIBC");
    }
    for lu in &loaded {
        let base_dir = Path::new(&lu.path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .or_else(|| (lu.path != "-").then(|| PathBuf::from(".")));
        for ep in collect_unit_embeds(&lu.unit.file) {
            if opts.embedded_files.contains_key(&ep) {
                continue;
            }
            if let Some(bytes) = load_embedded_file(&ep, base_dir.as_deref(), &search_dirs) {
                opts = opts.with_embedded_file(ep, bytes);
            }
        }
    }

    let (program, warnings) = check_units_with_warnings(&units, &opts);
    let promoted = eprint_diagnostics(&warnings).is_err();
    match program {
        Ok(_) if promoted => std::process::exit(1),
        Ok(program) => program,
        Err(errs) => {
            let mut by_file: BTreeMap<String, (&str, &LineMap)> = BTreeMap::new();
            for lu in &loaded {
                by_file.insert(lu.path.clone(), (&lu.source, &lu.map));
            }
            let first = &loaded[0];
            report_c3_errors(&errs, &first.path, &first.source, &first.map, &by_file);
            std::process::exit(1);
        }
    }
}

fn report_c3_errors(
    errs: &[C3Error],
    default_file: &str,
    default_src: &str,
    default_map: &LineMap,
    by_file: &BTreeMap<String, (&str, &LineMap)>,
) {
    let mut diags = Vec::with_capacity(errs.len());
    for err in errs {
        let (file, src, map) = if let Some(f) = &err.file
            && let Some(&(s, m)) = by_file.get(f)
        {
            (f.as_str(), s, m)
        } else {
            (default_file, default_src, default_map)
        };
        diags.push(err.to_diagnostic(file, src, map));
    }
    let _ = eprint_diagnostics(&diags);
}

fn run_c3_in_process(
    cli: &Cli,
    c3_sources: &[String],
    extra_search_dirs: &[PathBuf],
    inputs: &Inputs,
    stdin: &StdinSource,
) -> super::Exec {
    if !inputs.sources.is_empty() || !inputs.objects.is_empty() || !inputs.archives.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {} runs C3 sources directly and does not mix C/object/archive inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    super::native_link::refuse_in_process_wasm_target(cli);
    let program = compile_c3_sources(cli, c3_sources, extra_search_dirs, stdin, false);
    let mut prog_args: Vec<String> = vec![c3_sources[0].clone()];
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

fn c3_reloc_options(cli: &Cli, pic_link: bool) -> NativeOptions {
    let mut opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    opts.output_kind = OutputKind::Relocatable;
    opts
}

fn try_emit_c3_reloc_bytes(
    target: badc::Target,
    program: badc::Program,
    mut opts: NativeOptions,
) -> Result<(Vec<u8>, String), badc::C5Error> {
    let want_listing = opts.listing;
    opts.output_kind = OutputKind::Relocatable;
    let emitted = badc::emit_native_reporting(program, target, opts, None)?;
    let bytes = if want_listing {
        emitted.listing.into_bytes()
    } else {
        emitted.image
    };
    Ok((bytes, emitted.ssa_dump))
}

fn emit_c3_reloc_bytes(
    cli: &Cli,
    program: badc::Program,
    opts: NativeOptions,
) -> (Vec<u8>, String) {
    try_emit_c3_reloc_bytes(cli.target, program, opts).unwrap_or_else(|e| {
        super::diag::eprint_error("badc: ", &e);
        std::process::exit(1);
    })
}

// Different source directories can resolve the same import or $embed
// differently. Preserve their per-input search paths in that case.
fn can_share_c3_analysis(cli: &Cli, sources: &[String], extra_dirs: &[PathBuf]) -> bool {
    if sources.len() < 2 {
        return false;
    }
    let dirs = collect_search_dirs(cli, &sources[..1], extra_dirs);
    let mut paths = BTreeSet::new();
    sources.iter().all(|src| {
        let path = std::fs::canonicalize(src).unwrap_or_else(|_| PathBuf::from(src));
        paths.insert(path)
            && collect_search_dirs(cli, core::slice::from_ref(src), extra_dirs) == dirs
    })
}

fn compile_c3_objects(
    cli: &Cli,
    c3_sources: &[String],
    extra_search_dirs: &[PathBuf],
    inputs: &Inputs,
    stdin: &StdinSource,
) {
    if !inputs.archives.is_empty() || cli.link.names_libraries() {
        eprintln!(
            "badc: -c is incompatible with archive inputs / -l and -framework flags \
             (object emit doesn't involve linking)"
        );
        std::process::exit(1);
    }
    if !inputs.sources.is_empty() && cli.output_path.is_some() {
        eprint_diagnostic(
            "badc: error: -c -o cannot mix C and C3 inputs into a single output file",
        );
        std::process::exit(1);
    }
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let mut opts = c3_reloc_options(cli, pic_link);
    opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };

    if let Some(out) = cli.output_path.as_deref() {
        let program = compile_c3_sources(cli, c3_sources, extra_search_dirs, stdin, true);
        let (bytes, dump) = emit_c3_reloc_bytes(cli, program, opts);
        eprint!("{dump}");
        if cli.assembly && out == Path::new("-") {
            use std::io::Write;
            if let Err(e) = std::io::stdout().write_all(&bytes) {
                eprint_diagnostic(format!("badc: error: failed to write the listing: {e}"));
                std::process::exit(1);
            }
            return;
        }
        write_output(out, &bytes, cli.target, cli.quiet, false);
        return;
    }

    let output_path = |src: &str| {
        let path = Path::new(src).with_extension(extension);
        path.file_name().map(PathBuf::from).unwrap_or(path)
    };
    if can_share_c3_analysis(cli, c3_sources, extra_search_dirs) {
        let checked = check_c3_sources(cli, c3_sources, c3_sources, extra_search_dirs, stdin, true);
        // A .c3 and a .c3i input can map to the same output. Preserve the
        // last write in argument order when that happens.
        let outputs: Vec<_> = c3_sources.iter().map(|src| output_path(src)).collect();
        let mut seen = BTreeSet::new();
        let workers = if outputs
            .iter()
            .all(|p| seen.insert(p.as_os_str().to_ascii_lowercase()))
        {
            super::compile::worker_count(cli.jobs, outputs.len())
        } else {
            1
        };
        let tty = super::diag::color_diagnostics();
        super::compile::compile_units(&outputs, workers, |index, out| {
            let mut log = super::diag::TuLog::default();
            let program = checked.lower_object(index).expect("explicit C3 input");
            let (bytes, dump) = match try_emit_c3_reloc_bytes(cli.target, program, opts.clone()) {
                Ok(emitted) => emitted,
                Err(e) => {
                    log.error(tty, "badc: ", &e);
                    return (log, Err(()));
                }
            };
            if !dump.is_empty() {
                log.raw(dump.strip_suffix('\n').unwrap_or(&dump).to_owned());
            }
            if let Err(e) = badc::write_output_file(out, &bytes, false) {
                log.diag(
                    tty,
                    format!("badc: error: failed to write {}: {e}", out.display()),
                );
                return (log, Err(()));
            }
            if !cli.quiet {
                log.diag(
                    tty,
                    format!(
                        "info: wrote file {} for target {}",
                        out.display(),
                        cli.target.id_str()
                    ),
                );
            }
            (log, Ok(()))
        });
        return;
    }

    for src in c3_sources {
        let program = check_c3_sources(
            cli,
            core::slice::from_ref(src),
            c3_sources,
            extra_search_dirs,
            stdin,
            true,
        )
        .into_program();
        let (bytes, dump) = emit_c3_reloc_bytes(cli, program, opts.clone());
        eprint!("{dump}");
        write_output(&output_path(src), &bytes, cli.target, cli.quiet, false);
    }
}

fn build_c3_archive(
    cli: &Cli,
    c3_sources: &[String],
    extra_search_dirs: &[PathBuf],
    inputs: &Inputs,
    stdin: &StdinSource,
) {
    if !inputs.archives.is_empty() || cli.link.names_libraries() {
        eprintln!(
            "badc: --ar can't be combined with archive inputs / -l and -framework flags \
             (the archive is an output, not a link target)"
        );
        std::process::exit(1);
    }
    let Some(out_path) = cli.output_path.clone() else {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    };
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let opts = c3_reloc_options(cli, pic_link);
    let program = compile_c3_sources(cli, c3_sources, extra_search_dirs, stdin, false);
    let (bytes, dump) = emit_c3_reloc_bytes(cli, program, opts);
    eprint!("{dump}");
    let first = &c3_sources[0];
    let defined = native_defined_globals(&bytes, first, cli.target).unwrap_or_else(|e| {
        eprint_diagnostic(e);
        std::process::exit(1);
    });
    let base = Path::new(first)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("c3"));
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
