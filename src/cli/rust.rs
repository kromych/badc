//! CLI driver entry point for Rust (`.rs`) translation units.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use badc::rust::{
    CfgContext, CompileOptions, FileId, HirProgram, LibrarySources, LineMap, LowerOptions,
    MacroDef, ModuleGraph, ParseEnv, RustError, SourceFile, analyze_graph, collect_mod_decls,
    parse_with_env, prescan_exported_macros, prescan_local_macro_aliases,
};
use badc::{NativeOptions, OnDemandSources, OutputKind, Vm};

use super::args::Cli;
use super::diag::{eprint_diagnostic, rendered};
use super::inputs::{
    Inputs, LinkInput, StdinSource, ingest_rust_native_links, native_defined_globals,
    unreadable_object_reason,
};
use super::options::Mode;
use super::output::write_output;

fn canonicalize_clean(p: &Path) -> PathBuf {
    let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    #[cfg(windows)]
    if let Some(s) = canon.to_str()
        && let Some(stripped) = s.strip_prefix(r"\\?\")
        && !stripped.starts_with("UNC\\")
    {
        return PathBuf::from(stripped);
    }
    canon
}

/// Dispatch a CLI invocation containing one or more Rust sources.
pub(crate) fn run_rust(cli: Cli, mut inputs: Inputs, stdin: &StdinSource) {
    let mut rust_sources: Vec<String> = Vec::new();
    let mut remaining_sources: Vec<String> = Vec::new();
    let mut remap: Vec<Option<usize>> = Vec::with_capacity(inputs.sources.len());
    for src in core::mem::take(&mut inputs.sources) {
        if cli.front.source_kind(&src).is_rust() {
            remap.push(None);
            rust_sources.push(src);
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

    if rust_sources.is_empty() {
        eprint_diagnostic("badc: error: no Rust source files specified");
        std::process::exit(1);
    }
    if let [root, next, ..] = rust_sources.as_slice()
        && !(cli.compile_only && cli.output_path.is_none())
    {
        eprint_diagnostic(format!(
            "badc: error: `{next}` follows the crate root `{root}`; \
             a Rust crate reaches other files through `mod <name>;`"
        ));
        std::process::exit(1);
    }

    if cli.syntax_only {
        let _ = analyze_rust_sources(&cli, &rust_sources, stdin);
        return;
    }

    if matches!(cli.mode, Mode::Jit | Mode::Interp) {
        let exec = run_rust_in_process(&cli, &rust_sources, &inputs, stdin);
        return super::hand_off(exec);
    }

    if cli.compile_only {
        compile_rust_objects(&cli, &rust_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::BuildArchive {
        build_rust_archive(&cli, &rust_sources, &inputs, stdin);
        return;
    }

    if cli.mode == Mode::NativeExecutable || cli.mode == Mode::SharedLibrary {
        link_rust_image(&cli, &rust_sources, inputs, stdin);
        return;
    }

    eprint_diagnostic(format!(
        "badc: error: {} is not supported for Rust sources",
        cli.mode.flag_name()
    ));
    std::process::exit(1);
}

pub(crate) fn rust_debug_assertions_enabled(cli: &Cli) -> bool {
    !cli.front.optimize && std::env::var_os("BADC_PM_NO_DEBUG_ASSERTIONS").is_none()
}

pub(crate) fn crate_recursion_limit(
    files: &[SourceFile],
    file_crates: &[Option<String>],
    owner: Option<&str>,
) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (sf, fc) in files.iter().zip(file_crates.iter()) {
        if fc.as_deref() != owner {
            continue;
        }
        for a in &sf.ast.attrs {
            if a.path.len() == 1 && a.path[0] == "recursion_limit" {
                let parsed = match &a.args {
                    badc::rust::ast::AttrArgs::EqStr(s) => s.trim().parse::<usize>().ok(),
                    badc::rust::ast::AttrArgs::EqInt(n) if *n > 0 => usize::try_from(*n).ok(),
                    _ => None,
                };
                if let Some(n) = parsed {
                    let capped = n.min(4096);
                    best = Some(best.map_or(capped, |prev| prev.max(capped)));
                }
            }
        }
    }
    best
}

/// The bundled library: each file is read from `<badc-home>/lib/rust` if it is there, as the
/// C runtime's sources are from `<badc-home>/lib`.
fn library_sources(cli: &Cli) -> LibrarySources {
    let dir = cli.badc_home.as_ref().map(|h| h.join("lib").join("rust"));
    let sources = LibrarySources::assemble(|name| {
        let Some(path) = dir.as_ref().map(|d| d.join(name)).filter(|p| p.is_file()) else {
            return Ok(None);
        };
        std::fs::read_to_string(&path)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    });
    sources.unwrap_or_else(|e| {
        eprint_diagnostic(format!(
            "badc: error: cannot read the installed library: {e}"
        ));
        std::process::exit(1);
    })
}

fn build_compile_options(cli: &Cli) -> CompileOptions {
    let mut opts = CompileOptions::default()
        .with_library(library_sources(cli))
        .with_target(cli.target)
        .with_runtime_checks(!cli.front.rust_no_checks)
        .with_test_mode(cli.front.rust_test)
        .with_debug_assertions(rust_debug_assertions_enabled(cli))
        .with_freestanding(cli.front.freestanding || cli.freestanding)
        .with_no_fp_regs(cli.codegen.no_fp_regs);
    for (k, v) in &cli.front.rust_cfgs {
        match v {
            Some(val) => {
                opts = opts.with_cfg_kv(k.clone(), val.clone());
            }
            None => {
                opts = opts.with_cfg_flag(k.clone());
            }
        }
    }
    opts
}

struct RustCompileResult {
    program: badc::Program,
    native_links: Vec<(String, Option<String>)>,
    raw_dylib_imports: BTreeMap<String, Vec<String>>,
}

fn compile_rust_sources(cli: &Cli, rust_sources: &[String], stdin: &StdinSource) -> badc::Program {
    compile_rust_sources_with_links(cli, rust_sources, stdin).program
}

fn rust_stats_enabled() -> bool {
    std::env::var_os("BADC_RUST_STATS").is_some()
}

#[cfg(target_os = "macos")]
fn cli_rss_mib() -> u64 {
    #[repr(C)]
    struct RUsageInfoV4 {
        uuid: [u8; 16],
        user_time: u64,
        system_time: u64,
        pkg_idle_wkups: u64,
        interrupt_wkups: u64,
        pageins: u64,
        wired_size: u64,
        resident_size: u64,
        phys_footprint: u64,
        _rest: [u64; 27],
    }
    unsafe extern "C" {
        fn getpid() -> i32;
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RUsageInfoV4) -> i32;
    }
    let mut info = core::mem::MaybeUninit::<RUsageInfoV4>::zeroed();
    let rc = unsafe { proc_pid_rusage(getpid(), 4, info.as_mut_ptr()) };
    if rc == 0 {
        let info = unsafe { info.assume_init() };
        info.phys_footprint / (1024 * 1024)
    } else {
        0
    }
}

#[cfg(target_os = "linux")]
fn cli_rss_mib() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/statm")
        && let Some(pages_str) = s.split_whitespace().nth(1)
        && let Ok(pages) = pages_str.parse::<u64>()
    {
        return (pages * 4096) / (1024 * 1024);
    }
    0
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn cli_rss_mib() -> u64 {
    0
}

#[cfg(target_os = "macos")]
fn maybe_trim_heap() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut core::ffi::c_void, goal: usize) -> usize;
    }
    unsafe {
        let _ = malloc_zone_pressure_relief(core::ptr::null_mut(), 0);
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn maybe_trim_heap() {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> core::ffi::c_int;
    }
    unsafe {
        let _ = malloc_trim(0);
    }
}

#[cfg(not(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"))))]
fn maybe_trim_heap() {}

fn compile_rust_sources_with_links(
    cli: &Cli,
    rust_sources: &[String],
    stdin: &StdinSource,
) -> RustCompileResult {
    let stats = rust_stats_enabled();
    let (mut hir, opts) = analyze_rust_sources(cli, rust_sources, stdin);
    let t_prune = stats.then(std::time::Instant::now);
    let (kept_fns, total_fns) =
        badc::rust::irgen::prune_unreachable_bodies(&mut hir, opts.test_mode, opts.freestanding);
    maybe_trim_heap();
    let prune_ms = t_prune.map(|t| t.elapsed().as_secs_f64() * 1000.0);
    let prune_rss = stats.then(cli_rss_mib);
    let native_links = hir.native_links.clone();
    let mut raw_dylib_imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if opts.target.binary_format() == badc::BinaryFormat::Pe {
        for ef in &hir.extern_fns {
            if let Some(lib) = ef.link_lib.as_deref()
                && !lib.is_empty()
                && (ef.link_kind.as_deref() == Some("raw-dylib")
                    || lib.to_ascii_lowercase().ends_with(".dll"))
            {
                let entry = raw_dylib_imports.entry(String::from(lib)).or_default();
                if !entry.iter().any(|s| s == &ef.link_name) {
                    entry.push(ef.link_name.clone());
                }
            }
        }
    }
    let lower = LowerOptions {
        runtime_checks: opts.runtime_checks,
        test_mode: opts.test_mode,
        freestanding: opts.freestanding,
        no_fp_regs: opts.no_fp_regs,
        debug_info: cli.codegen.emit_debug_info || cli.assembly,
    };
    let t_lower = stats.then(std::time::Instant::now);
    let program = badc::rust::irgen::lower_to_program_consuming(&mut hir, opts.target, lower);
    drop(hir);
    maybe_trim_heap();
    if let (Some(pm), Some(tl)) = (prune_ms, t_lower) {
        let lower_ms = tl.elapsed().as_secs_f64() * 1000.0;
        let post_lower_rss = cli_rss_mib();
        eprintln!(
            "rust-stats: prune={pm:.1}ms(rss={}MiB fns={kept_fns}/{total_fns}) lower={lower_ms:.1}ms(rss={post_lower_rss}MiB)",
            prune_rss.unwrap_or(0),
        );
    }
    RustCompileResult {
        program,
        native_links,
        raw_dylib_imports,
    }
}

/// Rewrite relative `super::` / `self::` entries in a macro's `def_imports`
/// into crate-rooted `crate::...` paths using the defining module's path.
fn canonicalize_macro_def_imports(def: &mut MacroDef, mod_path: &[String]) {
    let needs_fix = def
        .def_imports
        .values()
        .any(|p| p.first().is_some_and(|s| s == "super" || s == "self"));
    if !needs_fix {
        return;
    }
    let mut updated = BTreeMap::new();
    for (k, path) in def.def_imports.iter() {
        let new_path = if path.first().map(String::as_str) == Some("super") {
            let n_super = path.iter().take_while(|s| s.as_str() == "super").count();
            if n_super <= mod_path.len() {
                let mut p = Vec::with_capacity(1 + mod_path.len() - n_super + path.len() - n_super);
                p.push(String::from("crate"));
                p.extend_from_slice(&mod_path[..mod_path.len() - n_super]);
                p.extend_from_slice(&path[n_super..]);
                p
            } else {
                path.clone()
            }
        } else if path.first().map(String::as_str) == Some("self") {
            let mut p = Vec::with_capacity(1 + mod_path.len() + path.len().saturating_sub(1));
            p.push(String::from("crate"));
            p.extend_from_slice(mod_path);
            p.extend_from_slice(&path[1..]);
            p
        } else {
            path.clone()
        };
        updated.insert(k.clone(), new_path);
    }
    def.def_imports = std::rc::Rc::new(updated);
}

fn analyze_rust_sources(
    cli: &Cli,
    rust_sources: &[String],
    stdin: &StdinSource,
) -> (HirProgram, CompileOptions) {
    let stats = rust_stats_enabled();
    let t_parse = stats.then(std::time::Instant::now);
    let opts = build_compile_options(cli);
    let cfg = opts.cfg_context();
    let root_path = &rust_sources[0];

    let mut files: Vec<SourceFile> = Vec::new();
    let mut file_texts: Vec<String> = Vec::new();
    let mut file_search_dirs: Vec<Option<PathBuf>> = Vec::new();
    let mut file_own_dirs: Vec<Option<PathBuf>> = Vec::new();
    let mut file_crates: Vec<Option<String>> = Vec::new();
    let mut file_mod_paths: Vec<Vec<String>> = Vec::new();
    let mut file_scope_macros: Vec<BTreeMap<String, MacroDef>> = Vec::new();
    let mut path_to_id: BTreeMap<PathBuf, FileId> = BTreeMap::new();
    let mut path_to_crate: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut child_files: BTreeMap<(FileId, String), FileId> = BTreeMap::new();
    let mut extern_crates: BTreeMap<String, FileId> = BTreeMap::new();
    let mut extern_macros: BTreeMap<String, BTreeMap<String, MacroDef>> = BTreeMap::new();
    let mut queue: VecDeque<FileId> = VecDeque::new();
    let mut dep_map = super::rust_proc_macro::build_dep_map(cli);
    let mut func_pm = super::rust_proc_macro::FuncProcMacroRegistry::new(dep_map.clone());

    // Reserve slot 0 for the primary crate root so `FileId(0)` is always the root crate,
    // while `--extern` crates are parsed first so their `#[macro_export]` macros are
    // available to subsequent `--extern` crates and to the primary crate.
    files.push(SourceFile {
        name: String::from("crate"),
        path: String::new(),
        ast: badc::rust::ast::Crate {
            attrs: Vec::new(),
            items: Vec::new(),
        },
        line_map: LineMap::default(),
    });
    file_texts.push(String::new());
    file_search_dirs.push(None);
    file_own_dirs.push(None);
    file_crates.push(None);
    file_mod_paths.push(Vec::new());
    file_scope_macros.push(BTreeMap::new());

    struct LoadedRustFile {
        src: String,
        search_dir: Option<PathBuf>,
        own_dir: Option<PathBuf>,
        display_path: String,
        ast: badc::rust::ast::Crate,
        map: LineMap,
        exported: BTreeMap<String, MacroDef>,
        scope_macros: BTreeMap<String, MacroDef>,
    }

    let try_parse_source_file =
        |path_str: &str,
         use_parent_dir: bool,
         crate_name: Option<&str>,
         mod_prefix: &[String],
         is_extern: bool,
         ext_macros: &BTreeMap<String, BTreeMap<String, MacroDef>>,
         initial_macros: Option<&BTreeMap<String, MacroDef>>,
         cur_dep_map: &super::rust_proc_macro::DepMap,
         pm_reg: &super::rust_proc_macro::FuncProcMacroRegistry,
         cur_files: &[SourceFile],
         cur_file_crates: &[Option<String>]|
         -> Result<LoadedRustFile, (String, String, LineMap, Vec<badc::rust::RustError>)> {
            let (src, search_dir, file_dir, display_path) = if path_str == "-" {
                (stdin.read(), None, None, String::from("<stdin>"))
            } else {
                let p = Path::new(path_str);
                let canon = canonicalize_clean(p);
                let text = std::fs::read_to_string(&canon).unwrap_or_else(|e| {
                    eprint_diagnostic(format!("badc: error: cannot read `{path_str}`: {e}"));
                    std::process::exit(1);
                });
                let parent = canon.parent().map(PathBuf::from);
                // Crate root, `mod.rs`, and `#[path = "..."]` files search directly in their own directory;
                // named module files `foo.rs` search in `<dir>/foo/` first.
                let is_mod_rs = canon.file_name().is_some_and(|n| n == "mod.rs");
                let search = if use_parent_dir || is_mod_rs {
                    parent.clone()
                } else {
                    match (parent.as_ref(), canon.file_stem()) {
                        (Some(dir), Some(stem)) => Some(dir.join(stem)),
                        (p, _) => p.cloned(),
                    }
                };
                (text, search, parent, path_str.to_string())
            };
            let map = LineMap::new(&src);
            let mod_loader_base = search_dir.clone();
            let mod_loader = |prefix: &[String], mname: &str, explicit_path: Option<&str>| {
                let base = mod_loader_base.as_ref()?;
                let mut dir = base.clone();
                for seg in prefix {
                    dir = dir.join(seg);
                }
                let cand = if let Some(ep) = explicit_path {
                    let p1 = dir.join(ep);
                    if p1.is_file() {
                        Some(p1)
                    } else {
                        let p2 = base.join(ep);
                        if p2.is_file() { Some(p2) } else { None }
                    }
                } else {
                    let c1 = dir.join(format!("{mname}.rs"));
                    if c1.is_file() {
                        Some(c1)
                    } else {
                        let c2 = dir.join(mname).join("mod.rs");
                        if c2.is_file() { Some(c2) } else { None }
                    }
                }?;
                let text = std::fs::read_to_string(&cand).ok()?;
                Some((cand.to_string_lossy().into_owned(), text))
            };
            let file_loader_base = file_dir.clone();
            let file_loader = |raw_path: &str| {
                let p = Path::new(raw_path);
                let resolved = if p.is_absolute() {
                    p.to_path_buf()
                } else if let Some(base) = file_loader_base.as_ref() {
                    base.join(p)
                } else {
                    p.to_path_buf()
                };
                let text = std::fs::read_to_string(&resolved).ok()?;
                Some((resolved.to_string_lossy().into_owned(), text))
            };
            let bytes_loader_base = file_dir.clone();
            let bytes_loader = |raw_path: &str| {
                let p = Path::new(raw_path);
                let resolved = if p.is_absolute() {
                    p.to_path_buf()
                } else if let Some(base) = bytes_loader_base.as_ref() {
                    base.join(p)
                } else {
                    p.to_path_buf()
                };
                std::fs::read(&resolved).ok()
            };
            let crate_env_lookup = |key: &str| {
                if is_extern
                    && let Some(cname) = crate_name
                    && let Some((_, _, val)) = cli
                        .front
                        .rust_extern_envs
                        .iter()
                        .rev()
                        .find(|(c, k, _)| c == cname && k == key)
                {
                    return Some(val.clone());
                }
                std::env::var(key).ok()
            };
            let owner_for_deps = if is_extern { crate_name } else { None };
            let scoped_macros_owned = super::rust_proc_macro::scoped_extern_macros_for(
                owner_for_deps,
                ext_macros,
                cur_dep_map,
            );
            let eff_ext_macros = scoped_macros_owned.as_ref().unwrap_or(ext_macros);
            let pm_expander = |segs: &[String], arg_src: &str| {
                pm_reg.expand(
                    owner_for_deps,
                    segs,
                    arg_src,
                    cli,
                    cur_files,
                    cur_file_crates,
                )
            };
            let eff_crate_name = if !is_extern
                && crate_name.is_some_and(|c| cli.front.rust_externs.iter().any(|(n, _)| n == c))
            {
                None
            } else {
                crate_name
            };
            let env = ParseEnv {
                crate_name: eff_crate_name,
                mod_prefix,
                extern_macros: Some(eff_ext_macros),
                initial_macros,
                mod_loader: Some(&mod_loader),
                file_loader: Some(&file_loader),
                bytes_loader: Some(&bytes_loader),
                env_loader: Some(&crate_env_lookup),
                proc_macro_expander: if pm_reg.is_empty() {
                    None
                } else {
                    Some(&pm_expander)
                },
                disable_builtin_bitfield: cli
                    .front
                    .rust_externs
                    .iter()
                    .any(|(n, _)| n == "bitfield_struct" || n.starts_with("bitfield_struct__")),
                macro_recursion_limit: crate_recursion_limit(
                    cur_files,
                    cur_file_crates,
                    owner_for_deps,
                ),
            };
            let mut file_cfg = if is_extern {
                let mut ec = badc::rust::CfgContext::for_target(cli.target);
                ec.debug_assertions = rust_debug_assertions_enabled(cli);
                ec.test_mode = false;
                if let Some(cname) = crate_name {
                    for (target_crate, k, v) in &cli.front.rust_extern_cfgs {
                        if target_crate == cname {
                            match v {
                                Some(val) => {
                                    ec.key_values
                                        .entry(k.clone())
                                        .or_default()
                                        .push(val.clone());
                                }
                                None => {
                                    ec.flags.insert(k.clone());
                                }
                            }
                        }
                    }
                }
                ec
            } else {
                cfg.clone()
            };
            let _ = &mut file_cfg;
            let out = match parse_with_env(&src, &display_path, &file_cfg, &env) {
                Ok(o) => o,
                Err(errs) => return Err((display_path, src, map, errs)),
            };
            Ok(LoadedRustFile {
                src,
                search_dir,
                own_dir: file_dir,
                display_path,
                ast: out.ast,
                map,
                exported: out.exported_macros,
                scope_macros: out.scope_macros,
            })
        };
    let emit_parse_errs =
        |display_path: &str, src: &str, map: &LineMap, errs: &[badc::rust::RustError]| -> ! {
            for e in errs {
                if let Some(err_file) = e.file.as_deref()
                    && err_file != display_path
                    && let Ok(other_src) = std::fs::read_to_string(err_file)
                {
                    let other_map = LineMap::new(&other_src);
                    eprint_diagnostic(e.render_rich(err_file, &other_src, &other_map));
                } else {
                    eprint_diagnostic(e.render_rich(display_path, src, map));
                }
            }
            std::process::exit(1);
        };
    let parse_source_file = |path_str: &str,
                             use_parent_dir: bool,
                             crate_name: Option<&str>,
                             is_extern: bool,
                             ext_macros: &BTreeMap<String, BTreeMap<String, MacroDef>>,
                             initial_macros: Option<&BTreeMap<String, MacroDef>>,
                             cur_dep_map: &super::rust_proc_macro::DepMap,
                             pm_reg: &super::rust_proc_macro::FuncProcMacroRegistry,
                             cur_files: &[SourceFile],
                             cur_file_crates: &[Option<String>]|
     -> LoadedRustFile {
        match try_parse_source_file(
            path_str,
            use_parent_dir,
            crate_name,
            &[],
            is_extern,
            ext_macros,
            initial_macros,
            cur_dep_map,
            pm_reg,
            cur_files,
            cur_file_crates,
        ) {
            Ok(loaded) => loaded,
            Err((dp, src, map, errs)) => emit_parse_errs(&dp, &src, &map, &errs),
        }
    };

    #[allow(clippy::too_many_arguments)]
    let drain_queue = |queue: &mut VecDeque<FileId>,
                       files: &mut Vec<SourceFile>,
                       file_texts: &mut Vec<String>,
                       file_search_dirs: &mut Vec<Option<PathBuf>>,
                       file_own_dirs: &mut Vec<Option<PathBuf>>,
                       file_crates: &mut Vec<Option<String>>,
                       file_mod_paths: &mut Vec<Vec<String>>,
                       file_scope_macros: &mut Vec<BTreeMap<String, MacroDef>>,
                       path_to_id: &mut BTreeMap<PathBuf, FileId>,
                       child_files: &mut BTreeMap<(FileId, String), FileId>,
                       extern_macros: &mut BTreeMap<String, BTreeMap<String, MacroDef>>,
                       parsed_exported: &mut std::collections::HashSet<(String, String)>,
                       dep_map: &mut super::rust_proc_macro::DepMap,
                       pm_reg: &mut super::rust_proc_macro::FuncProcMacroRegistry,
                       crate_root_dir: Option<&Path>| {
        type DeferredMod = (
            FileId,
            Vec<String>,
            String,
            Option<String>,
            bool,
            PathBuf,
            Option<String>,
            BTreeMap<String, MacroDef>,
        );
        let mut deferred_mods: Vec<DeferredMod> = Vec::new();
        let mut harvested_macro_files: std::collections::HashSet<PathBuf> =
            std::collections::HashSet::new();
        for _retry_round in 0..8 {
            while let Some(fid) = queue.pop_front() {
                let owning_crate = file_crates[fid.0 as usize].clone();
                // Propagate `extern crate foo as bar;` aliases scoped to the owning crate
                // so e.g. `serde_json`'s `extern crate serde_core as serde;` only affects
                // `serde_json` submodules and does not overwrite global `extern_macros["serde"]`.
                for item in &files[fid.0 as usize].ast.items {
                    if let badc::rust::ast::ItemKind::ExternCrate(__ec) = &item.kind
                        && let badc::rust::ast::ExternCrateDecl {
                            name,
                            alias: Some(al),
                        } = __ec.as_ref()
                    {
                        let resolved = dep_map
                            .get(&owning_crate)
                            .and_then(|m| m.get(name))
                            .cloned()
                            .unwrap_or_else(|| name.clone());
                        if extern_macros.contains_key(&resolved) {
                            dep_map
                                .entry(owning_crate.clone())
                                .or_default()
                                .insert(al.clone(), resolved.clone());
                            pm_reg.record_crate_alias(owning_crate.as_deref(), al, &resolved);
                        }
                    }
                }
                let decls = collect_mod_decls(&files[fid.0 as usize].ast);
                let Some(base_dir) = file_search_dirs[fid.0 as usize].clone() else {
                    continue;
                };
                let own_dir = file_own_dirs[fid.0 as usize].clone();
                let mut parent_macros = file_scope_macros[fid.0 as usize].clone();
                // Resolve sibling module files upfront and parse macro-defining submodules first
                // so `#[macro_export]` and `pub(crate) use some_macro;` definitions are available
                // to sibling submodules regardless of declaration order in the parent module.
                let mut resolved_decls: Vec<_> = decls
                    .into_iter()
                    .map(|(inline_prefix, mod_name, path_attr, include_dir)| {
                        let search_bases: [Option<PathBuf>; 2] = [
                            include_dir.as_deref().map(PathBuf::from),
                            Some(base_dir.clone()),
                        ];
                        let has_explicit_path = path_attr.is_some();
                        let mut found = None;
                        for base_cand in search_bases.into_iter().flatten() {
                            let mut dir = base_cand.clone();
                            for seg in &inline_prefix {
                                dir = dir.join(seg);
                            }
                            let cand = if let Some(ep) = path_attr.as_deref() {
                                let p1 = dir.join(ep);
                                if p1.is_file() {
                                    Some(p1)
                                } else {
                                    let p2 = base_cand.join(ep);
                                    if p2.is_file() {
                                        Some(p2)
                                    } else if let Some(od) = own_dir.as_ref() {
                                        let mut odir = od.clone();
                                        for seg in &inline_prefix {
                                            odir = odir.join(seg);
                                        }
                                        let p3 = odir.join(ep);
                                        if p3.is_file() {
                                            Some(p3)
                                        } else {
                                            let p4 = od.join(ep);
                                            if p4.is_file() { Some(p4) } else { None }
                                        }
                                    } else {
                                        None
                                    }
                                }
                            } else {
                                let cand_rs = dir.join(format!("{mod_name}.rs"));
                                let cand_mod = dir.join(&mod_name).join("mod.rs");
                                if cand_rs.is_file() {
                                    Some(cand_rs)
                                } else if cand_mod.is_file() {
                                    Some(cand_mod)
                                } else {
                                    None
                                }
                            };
                            if cand.is_some() {
                                found = cand;
                                break;
                            }
                        }
                        let priority: u8 = if mod_name.contains("macro") {
                            0
                        } else if let Some(ref p) = found
                            && let Ok(src) = std::fs::read_to_string(p)
                        {
                            let defines_mac = src.contains("macro_rules!")
                                || src.contains("pub macro ")
                                || src.contains("pub(crate) macro ")
                                || src.contains("pub(super) macro ");
                            if defines_mac
                                && (src.contains("#[macro_export]")
                                    || src.contains("pub(crate) use ")
                                    || src.contains("pub use ")
                                    || src.contains("pub(super) use ")
                                    || src.contains("pub macro ")
                                    || src.contains("pub(crate) macro "))
                            {
                                1
                            } else if defines_mac {
                                2
                            } else {
                                3
                            }
                        } else {
                            3
                        };
                        (
                            priority,
                            inline_prefix,
                            mod_name,
                            path_attr,
                            has_explicit_path,
                            found,
                        )
                    })
                    .collect();
                resolved_decls.sort_by_key(|(prio, ..)| *prio);
                for (_, inline_prefix, mod_name, path_attr, has_explicit_path, found) in
                    resolved_decls
                {
                    if let Some(child_path) = found {
                        let canon = canonicalize_clean(&child_path);
                        let child_id = if let Some(&existing) = path_to_id.get(&canon) {
                            existing
                        } else {
                            let eff_crate = owning_crate
                                .as_deref()
                                .or(cli.front.rust_crate_name.as_deref());
                            let local_overrides = collect_local_use_macro_overrides(
                                &child_path,
                                &cfg,
                                eff_crate,
                                crate_root_dir,
                            );
                            let eff_macros_owned;
                            let need_root_merge = owning_crate.is_none()
                                && fid.0 != 0
                                && !file_scope_macros[0].is_empty();
                            let eff_macros = if !need_root_merge && local_overrides.is_empty() {
                                &parent_macros
                            } else {
                                eff_macros_owned = {
                                    let mut m = if need_root_merge {
                                        let mut rm = file_scope_macros[0].clone();
                                        rm.extend(parent_macros.clone());
                                        rm
                                    } else {
                                        parent_macros.clone()
                                    };
                                    m.extend(local_overrides);
                                    m
                                };
                                &eff_macros_owned
                            };
                            let mut child_mod_path_pre = file_mod_paths[fid.0 as usize].clone();
                            child_mod_path_pre.extend(inline_prefix.iter().cloned());
                            child_mod_path_pre.push(mod_name.clone());
                            let mut loaded = match try_parse_source_file(
                                &child_path.to_string_lossy(),
                                has_explicit_path,
                                eff_crate,
                                &child_mod_path_pre,
                                owning_crate.is_some(),
                                extern_macros,
                                Some(eff_macros),
                                dep_map,
                                pm_reg,
                                files,
                                file_crates,
                            ) {
                                Ok(l) => l,
                                Err((dp, src, map, errs)) => {
                                    if !errs.is_empty()
                                        && errs.iter().all(|e| {
                                            e.phase == badc::rust::Phase::Macro
                                                && e.message.starts_with("unknown macro")
                                        })
                                    {
                                        deferred_mods.push((
                                            fid,
                                            inline_prefix,
                                            mod_name,
                                            path_attr,
                                            has_explicit_path,
                                            child_path,
                                            owning_crate.clone(),
                                            parent_macros.clone(),
                                        ));
                                        continue;
                                    }
                                    emit_parse_errs(&dp, &src, &map, &errs);
                                }
                            };
                            let mut child_mod_path = file_mod_paths[fid.0 as usize].clone();
                            child_mod_path.extend(inline_prefix.iter().cloned());
                            child_mod_path.push(mod_name.clone());
                            for v in loaded.scope_macros.values_mut() {
                                canonicalize_macro_def_imports(v, &child_mod_path);
                            }
                            if !loaded.exported.is_empty() {
                                if owning_crate.is_none() {
                                    for (k, v) in &loaded.exported {
                                        if !k.contains("::") {
                                            let mut vc = v.clone();
                                            canonicalize_macro_def_imports(
                                                &mut vc,
                                                &child_mod_path,
                                            );
                                            parent_macros
                                                .entry(k.clone())
                                                .or_insert_with(|| vc.clone());
                                            file_scope_macros[fid.0 as usize]
                                                .entry(k.clone())
                                                .or_insert_with(|| vc.clone());
                                            if fid.0 != 0 {
                                                file_scope_macros[0].entry(k.clone()).or_insert(vc);
                                            }
                                        }
                                    }
                                }
                                if let Some(cname) = eff_crate {
                                    let entry =
                                        extern_macros.entry(String::from(cname)).or_default();
                                    for (k, mut v) in loaded.exported {
                                        canonicalize_macro_def_imports(&mut v, &child_mod_path);
                                        if !k.contains("::") {
                                            for start in 0..child_mod_path.len() {
                                                let q = format!(
                                                    "{}::{k}",
                                                    child_mod_path[start..].join("::")
                                                );
                                                if start == 0 {
                                                    entry.insert(q, v.clone());
                                                } else {
                                                    entry.entry(q).or_insert_with(|| v.clone());
                                                }
                                            }
                                            // Also register under parent module path so `pub use child::mac;`
                                            // re-exports resolve uniquely (e.g. `extensions::unicode::key!`).
                                            if child_mod_path.len() >= 2 {
                                                let parent_path =
                                                    &child_mod_path[..child_mod_path.len() - 1];
                                                for start in 0..parent_path.len() {
                                                    let q = format!(
                                                        "{}::{k}",
                                                        parent_path[start..].join("::")
                                                    );
                                                    entry.entry(q).or_insert_with(|| v.clone());
                                                }
                                            }
                                        }
                                        if parsed_exported.insert((String::from(cname), k.clone()))
                                        {
                                            entry.insert(k, v);
                                        } else {
                                            entry.entry(k).or_insert(v);
                                        }
                                    }
                                }
                            }
                            let cid = FileId(files.len() as u32);
                            path_to_id.insert(canon, cid);
                            files.push(SourceFile {
                                name: mod_name.clone(),
                                path: loaded.display_path,
                                ast: loaded.ast,
                                line_map: loaded.map,
                            });
                            file_texts.push(loaded.src);
                            file_search_dirs.push(loaded.search_dir);
                            file_own_dirs.push(loaded.own_dir);
                            file_crates.push(owning_crate.clone());
                            file_mod_paths.push(child_mod_path);
                            file_scope_macros.push(loaded.scope_macros);
                            queue.push_back(cid);
                            cid
                        };
                        let child_key = if inline_prefix.is_empty() {
                            mod_name
                        } else {
                            format!("{}::{mod_name}", inline_prefix.join("::"))
                        };
                        child_files.insert((fid, child_key.clone()), child_id);
                        if let Some(ep) = path_attr {
                            child_files.insert((fid, format!("{child_key}#path={ep}")), child_id);
                        }
                    }
                }
            }
            if deferred_mods.is_empty() {
                break;
            }
            let pending = std::mem::take(&mut deferred_mods);
            let mut made_progress = false;
            let mut last_err: Option<(String, String, LineMap, Vec<badc::rust::RustError>)> = None;
            for (
                fid,
                inline_prefix,
                mod_name,
                path_attr,
                has_explicit_path,
                child_path,
                owning_crate,
                parent_macros,
            ) in pending
            {
                let canon = canonicalize_clean(&child_path);
                let eff_crate = owning_crate
                    .as_deref()
                    .or(cli.front.rust_crate_name.as_deref());
                let local_overrides =
                    collect_local_use_macro_overrides(&child_path, &cfg, eff_crate, crate_root_dir);
                let eff_macros_owned;
                let need_root_merge = owning_crate.is_none() && !file_scope_macros[0].is_empty();
                let eff_macros = if !need_root_merge && local_overrides.is_empty() {
                    &parent_macros
                } else {
                    eff_macros_owned = {
                        let mut m = if need_root_merge {
                            let mut rm = file_scope_macros[0].clone();
                            rm.extend(parent_macros.clone());
                            rm
                        } else {
                            parent_macros.clone()
                        };
                        m.extend(local_overrides);
                        m
                    };
                    &eff_macros_owned
                };
                let mut child_mod_path_pre = file_mod_paths[fid.0 as usize].clone();
                child_mod_path_pre.extend(inline_prefix.iter().cloned());
                child_mod_path_pre.push(mod_name.clone());
                match try_parse_source_file(
                    &child_path.to_string_lossy(),
                    has_explicit_path,
                    eff_crate,
                    &child_mod_path_pre,
                    owning_crate.is_some(),
                    extern_macros,
                    Some(eff_macros),
                    dep_map,
                    pm_reg,
                    files,
                    file_crates,
                ) {
                    Ok(loaded) => {
                        made_progress = true;
                        let mut child_mod_path = file_mod_paths[fid.0 as usize].clone();
                        child_mod_path.extend(inline_prefix.iter().cloned());
                        child_mod_path.push(mod_name.clone());
                        let mut loaded = loaded;
                        for v in loaded.scope_macros.values_mut() {
                            canonicalize_macro_def_imports(v, &child_mod_path);
                        }
                        if !loaded.exported.is_empty() {
                            if owning_crate.is_none() {
                                for (k, v) in &loaded.exported {
                                    if !k.contains("::") {
                                        let mut vc = v.clone();
                                        canonicalize_macro_def_imports(&mut vc, &child_mod_path);
                                        file_scope_macros[fid.0 as usize]
                                            .entry(k.clone())
                                            .or_insert_with(|| vc.clone());
                                        if fid.0 != 0 {
                                            file_scope_macros[0].entry(k.clone()).or_insert(vc);
                                        }
                                    }
                                }
                            }
                            if let Some(cname) = eff_crate {
                                let entry = extern_macros.entry(String::from(cname)).or_default();
                                for (k, mut v) in loaded.exported {
                                    canonicalize_macro_def_imports(&mut v, &child_mod_path);
                                    if !k.contains("::") {
                                        for start in 0..child_mod_path.len() {
                                            let q = format!(
                                                "{}::{k}",
                                                child_mod_path[start..].join("::")
                                            );
                                            if start == 0 {
                                                entry.insert(q, v.clone());
                                            } else {
                                                entry.entry(q).or_insert_with(|| v.clone());
                                            }
                                        }
                                        if child_mod_path.len() >= 2 {
                                            let parent_path =
                                                &child_mod_path[..child_mod_path.len() - 1];
                                            for start in 0..parent_path.len() {
                                                let q = format!(
                                                    "{}::{k}",
                                                    parent_path[start..].join("::")
                                                );
                                                entry.entry(q).or_insert_with(|| v.clone());
                                            }
                                        }
                                    }
                                    if parsed_exported.insert((String::from(cname), k.clone())) {
                                        entry.insert(k, v);
                                    } else {
                                        entry.entry(k).or_insert(v);
                                    }
                                }
                            }
                        }
                        let cid = FileId(files.len() as u32);
                        path_to_id.insert(canon, cid);
                        files.push(SourceFile {
                            name: mod_name.clone(),
                            path: loaded.display_path,
                            ast: loaded.ast,
                            line_map: loaded.map,
                        });
                        file_texts.push(loaded.src);
                        file_search_dirs.push(loaded.search_dir);
                        file_own_dirs.push(loaded.own_dir);
                        file_crates.push(owning_crate);
                        file_mod_paths.push(child_mod_path);
                        file_scope_macros.push(loaded.scope_macros);
                        queue.push_back(cid);
                        let child_key = if inline_prefix.is_empty() {
                            mod_name
                        } else {
                            format!("{}::{mod_name}", inline_prefix.join("::"))
                        };
                        child_files.insert((fid, child_key.clone()), cid);
                        if let Some(ep) = path_attr {
                            child_files.insert((fid, format!("{child_key}#path={ep}")), cid);
                        }
                    }
                    Err(e) => {
                        last_err = Some(e);
                        deferred_mods.push((
                            fid,
                            inline_prefix,
                            mod_name,
                            path_attr,
                            has_explicit_path,
                            child_path,
                            owning_crate,
                            parent_macros,
                        ));
                    }
                }
            }
            if !made_progress {
                // Break parent->child Macro 2.0 cycles (e.g. `ty/mod.rs` invokes
                // `with_no_trimmed_paths!` defined in descendant `ty/print/pretty.rs`):
                // scan `.rs` files under each deferred module's subdirectory and harvest
                // exported macros from any descendant that parses cleanly.
                let mut walk_dirs: Vec<(PathBuf, Vec<String>, Option<String>)> = Vec::new();
                for (fid, inline_prefix, mod_name, _, _, child_path, owning_crate, _) in
                    &deferred_mods
                {
                    let sub_dir = match child_path.file_name().and_then(|s| s.to_str()) {
                        Some("mod.rs" | "lib.rs" | "main.rs") => {
                            child_path.parent().map(Path::to_path_buf)
                        }
                        _ => Some(child_path.with_extension("")),
                    };
                    if let Some(dir) = sub_dir
                        && dir.is_dir()
                    {
                        let mut base_mp = file_mod_paths[fid.0 as usize].clone();
                        base_mp.extend(inline_prefix.iter().cloned());
                        base_mp.push(mod_name.clone());
                        walk_dirs.push((dir, base_mp, owning_crate.clone()));
                    }
                }
                while let Some((dir, base_mp, owning_crate)) = walk_dirs.pop() {
                    let Ok(rd) = std::fs::read_dir(&dir) else {
                        continue;
                    };
                    let mut entries: Vec<PathBuf> =
                        rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
                    entries.sort();
                    for p in entries {
                        if p.is_dir() {
                            if let Some(dname) = p.file_name().and_then(|s| s.to_str()) {
                                let mut sub_mp = base_mp.clone();
                                sub_mp.push(String::from(dname));
                                walk_dirs.push((p, sub_mp, owning_crate.clone()));
                            }
                            continue;
                        }
                        if p.extension().and_then(|s| s.to_str()) != Some("rs") {
                            continue;
                        }
                        let canon = canonicalize_clean(&p);
                        if path_to_id.contains_key(&canon)
                            || deferred_mods
                                .iter()
                                .any(|(_, _, _, _, _, dp, _, _)| dp == &p)
                            || !harvested_macro_files.insert(canon)
                        {
                            continue;
                        }
                        let Ok(src) = std::fs::read_to_string(&p) else {
                            continue;
                        };
                        if !src.contains("macro_rules!")
                            && !src.contains("pub macro ")
                            && !src.contains("pub(crate) macro ")
                            && !src.contains("pub(super) macro ")
                        {
                            continue;
                        }
                        let eff_crate = owning_crate
                            .as_deref()
                            .or(cli.front.rust_crate_name.as_deref());
                        let env = ParseEnv {
                            crate_name: eff_crate,
                            extern_macros: Some(extern_macros),
                            ..ParseEnv::default()
                        };
                        let harvested = badc::rust::parser::harvest_exported_macros_with_env(
                            &src,
                            &p.to_string_lossy(),
                            &cfg,
                            &env,
                        );
                        if !harvested.is_empty() {
                            let mut sub_mp = base_mp.clone();
                            if let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                                && stem != "mod"
                                && stem != "lib"
                                && stem != "main"
                            {
                                sub_mp.push(String::from(stem));
                            }
                            if owning_crate.is_none() {
                                for (k, v) in &harvested {
                                    if !k.contains("::") {
                                        let mut vc = v.clone();
                                        canonicalize_macro_def_imports(&mut vc, &sub_mp);
                                        file_scope_macros[0].entry(k.clone()).or_insert(vc);
                                    }
                                }
                                made_progress = true;
                            }
                            if let Some(cname) = eff_crate {
                                let entry = extern_macros.entry(String::from(cname)).or_default();
                                for (k, mut v) in harvested {
                                    canonicalize_macro_def_imports(&mut v, &sub_mp);
                                    for start in 0..sub_mp.len() {
                                        let q = format!("{}::{k}", sub_mp[start..].join("::"));
                                        entry.insert(q, v.clone());
                                    }
                                    if sub_mp.len() >= 2 {
                                        let parent_path = &sub_mp[..sub_mp.len() - 1];
                                        for start in 0..parent_path.len() {
                                            let q =
                                                format!("{}::{k}", parent_path[start..].join("::"));
                                            entry.entry(q).or_insert_with(|| v.clone());
                                        }
                                    }
                                    if parsed_exported.insert((String::from(cname), k.clone())) {
                                        entry.insert(k, v);
                                    } else {
                                        entry.entry(k).or_insert(v);
                                    }
                                }
                                made_progress = true;
                            }
                        }
                    }
                }
            }
            if !made_progress && let Some((dp, src, map, errs)) = last_err {
                emit_parse_errs(&dp, &src, &map, &errs);
            }
        }
    };

    // Precompute canonical paths for all `--extern` crates once (avoids O(N^2) `realpath()` calls).
    let extern_canons: Vec<(PathBuf, Option<PathBuf>)> = cli
        .front
        .rust_externs
        .iter()
        .map(|(_, crate_path)| {
            let p = Path::new(crate_path);
            let c = canonicalize_clean(p);
            let dir = c.parent().map(Path::to_path_buf);
            (c, dir)
        })
        .collect();
    let mut all_extern_skip: std::collections::HashSet<PathBuf> =
        std::collections::HashSet::with_capacity(extern_canons.len() * 2);
    for (ec, edir) in &extern_canons {
        all_extern_skip.insert(ec.clone());
        if let Some(d) = edir {
            all_extern_skip.insert(d.clone());
        }
    }

    // 1. Load each `--extern name=path` dependency crate in order, discovering its
    //    submodules and collecting its `#[macro_export]` macros before later crates.
    let mut parsed_exported: std::collections::HashSet<(String, String)> =
        std::collections::HashSet::new();
    for ((crate_name, crate_path), (canon, canon_dir)) in
        cli.front.rust_externs.iter().zip(extern_canons.iter())
    {
        let ext_id = if let Some(&existing) = path_to_id.get(canon) {
            if let Some(orig_name) = path_to_crate.get(canon)
                && let Some(orig_macros) = extern_macros.get(orig_name).cloned()
            {
                extern_macros
                    .entry(crate_name.clone())
                    .or_default()
                    .extend(orig_macros);
            }
            existing
        } else {
            if let Some(src_dir) = canon_dir.as_deref() {
                let mut ec = badc::rust::CfgContext::for_target(cli.target);
                ec.debug_assertions = rust_debug_assertions_enabled(cli);
                ec.test_mode = false;
                for (target_crate, k, v) in &cli.front.rust_extern_cfgs {
                    if target_crate == crate_name {
                        match v {
                            Some(val) => {
                                ec.key_values
                                    .entry(k.clone())
                                    .or_default()
                                    .push(val.clone());
                            }
                            None => {
                                ec.flags.insert(k.clone());
                            }
                        }
                    }
                }
                prescan_dir_exported_macros(
                    src_dir,
                    &ec,
                    Some(crate_name.as_str()),
                    &dep_map,
                    &all_extern_skip,
                    &path_to_id,
                    Some(canon.as_path()),
                    Some(src_dir),
                    &mut extern_macros,
                );
            }
            let loaded = parse_source_file(
                crate_path,
                true,
                Some(crate_name.as_str()),
                true,
                &extern_macros,
                None,
                &dep_map,
                &func_pm,
                &files,
                &file_crates,
            );
            if !loaded.exported.is_empty() {
                let entry = extern_macros.entry(crate_name.clone()).or_default();
                for (k, v) in loaded.exported {
                    parsed_exported.insert((crate_name.clone(), k.clone()));
                    entry.insert(k, v);
                }
            }
            let fid = FileId(files.len() as u32);
            path_to_id.insert(canon.clone(), fid);
            path_to_crate.insert(canon.clone(), crate_name.clone());
            files.push(SourceFile {
                name: crate_name.clone(),
                path: loaded.display_path,
                ast: loaded.ast,
                line_map: loaded.map,
            });
            file_texts.push(loaded.src);
            file_search_dirs.push(loaded.search_dir);
            file_own_dirs.push(loaded.own_dir);
            file_crates.push(Some(crate_name.clone()));
            file_mod_paths.push(Vec::new());
            file_scope_macros.push(loaded.scope_macros);
            queue.push_back(fid);
            fid
        };
        extern_crates.insert(crate_name.clone(), ext_id);
        func_pm.register_crate(crate_name, ext_id, &files, &file_crates);
        drain_queue(
            &mut queue,
            &mut files,
            &mut file_texts,
            &mut file_search_dirs,
            &mut file_own_dirs,
            &mut file_crates,
            &mut file_mod_paths,
            &mut file_scope_macros,
            &mut path_to_id,
            &mut child_files,
            &mut extern_macros,
            &mut parsed_exported,
            &mut dep_map,
            &mut func_pm,
            canon.parent(),
        );
        func_pm.register_crate(crate_name, ext_id, &files, &file_crates);
        func_pm.propagate_reexports(&extern_crates, &files, &file_crates);
    }

    // 2. Load the primary crate root into slot 0 with all `--extern` macros visible.
    {
        let mut primary_init_macros: BTreeMap<String, MacroDef> = BTreeMap::new();
        if root_path != "-" {
            let p = Path::new(root_path);
            let canon = canonicalize_clean(p);
            if let Some(src_dir) = canon.parent() {
                if let Some(cname) = cli.front.rust_crate_name.as_deref() {
                    prescan_dir_exported_macros(
                        src_dir,
                        &cfg,
                        Some(cname),
                        &dep_map,
                        &all_extern_skip,
                        &path_to_id,
                        None,
                        Some(src_dir),
                        &mut extern_macros,
                    );
                } else {
                    let mut tmp = BTreeMap::new();
                    prescan_dir_exported_macros(
                        src_dir,
                        &cfg,
                        None,
                        &dep_map,
                        &all_extern_skip,
                        &path_to_id,
                        None,
                        Some(src_dir),
                        &mut tmp,
                    );
                    if let Some(m) = tmp.remove("") {
                        primary_init_macros = m;
                    }
                }
            }
        }
        let loaded = parse_source_file(
            root_path,
            true,
            cli.front.rust_crate_name.as_deref(),
            false,
            &extern_macros,
            if primary_init_macros.is_empty() {
                None
            } else {
                Some(&primary_init_macros)
            },
            &dep_map,
            &func_pm,
            &files,
            &file_crates,
        );
        if root_path != "-" {
            let p = Path::new(root_path);
            let canon = canonicalize_clean(p);
            path_to_id.insert(canon, FileId(0));
        }
        files[0] = SourceFile {
            name: String::from("crate"),
            path: loaded.display_path,
            ast: loaded.ast,
            line_map: loaded.map,
        };
        file_texts[0] = loaded.src;
        file_search_dirs[0] = loaded.search_dir;
        file_own_dirs[0] = loaded.own_dir;
        file_crates[0] = None;
        file_scope_macros[0] = loaded.scope_macros;
        queue.push_back(FileId(0));
        let primary_root_dir = if root_path != "-" {
            let p = Path::new(root_path);
            let canon = canonicalize_clean(p);
            canon.parent().map(Path::to_path_buf)
        } else {
            None
        };
        drain_queue(
            &mut queue,
            &mut files,
            &mut file_texts,
            &mut file_search_dirs,
            &mut file_own_dirs,
            &mut file_crates,
            &mut file_mod_paths,
            &mut file_scope_macros,
            &mut path_to_id,
            &mut child_files,
            &mut extern_macros,
            &mut parsed_exported,
            &mut dep_map,
            &mut func_pm,
            primary_root_dir.as_deref(),
        );
    }

    let parse_ms = t_parse.map(|t| t.elapsed().as_secs_f64() * 1000.0);
    if let Some(p_ms) = parse_ms {
        eprintln!(
            "rust-stats: parse={p_ms:.1}ms rss={}MiB files={} extern_macros={}",
            cli_rss_mib(),
            files.len(),
            extern_macros.len()
        );
    }
    let t_pm = stats.then(std::time::Instant::now);
    let mut extra_file_meta: Vec<(String, String, LineMap)> = Vec::new();
    super::rust_proc_macro::expand_proc_macros(
        cli,
        &cfg,
        &mut files,
        &file_texts,
        &file_crates,
        &file_scope_macros,
        &extern_crates,
        &extern_macros,
        &dep_map,
        &func_pm,
        &mut extra_file_meta,
    );
    let pm_ms = t_pm.map(|t| t.elapsed().as_secs_f64() * 1000.0);
    if let Some(pm) = pm_ms {
        eprintln!(
            "rust-stats: proc_macro={pm:.1}ms rss={}MiB extra_files={}",
            cli_rss_mib(),
            extra_file_meta.len()
        );
    }

    let mut file_meta: Vec<(String, Option<String>, LineMap)> = files
        .iter()
        .zip(file_texts)
        .map(|(f, t)| {
            let keep_text = f.path == "-" || f.path.starts_with('<');
            (f.path.clone(), keep_text.then_some(t), f.line_map.clone())
        })
        .collect();
    file_meta.extend(extra_file_meta.into_iter().map(|(p, t, m)| (p, Some(t), m)));
    drop(file_search_dirs);
    drop(file_own_dirs);
    drop(file_crates);
    drop(file_scope_macros);
    drop(path_to_id);
    drop(extern_macros);
    drop(parsed_exported);
    drop(dep_map);
    drop(func_pm);
    fn strip_macro_defs(items: &mut Vec<badc::rust::ast::Item>) {
        items.retain_mut(|it| match &mut it.kind {
            badc::rust::ast::ItemKind::MacroDef(_) => false,
            badc::rust::ast::ItemKind::Mod(m) => {
                if let Some(sub) = &mut m.items {
                    strip_macro_defs(sub);
                }
                true
            }
            _ => true,
        });
    }
    for f in &mut files {
        strip_macro_defs(&mut f.ast.items);
    }
    maybe_trim_heap();
    if stats {
        eprintln!("rust-stats: post_pm_drop rss={}MiB", cli_rss_mib());
    }

    let mut extern_crate_deps: BTreeMap<(Option<String>, String), String> = BTreeMap::new();
    for (owner, alias, target) in &cli.front.rust_extern_deps {
        let owner_key = if owner.is_empty() {
            None
        } else {
            Some(owner.clone())
        };
        extern_crate_deps.insert((owner_key, alias.clone()), target.clone());
    }

    if let Some(ref cname) = cli.front.rust_crate_name {
        extern_crates.entry(cname.clone()).or_insert(FileId(0));
    }

    let graph = ModuleGraph {
        files,
        child_files,
        extern_crates,
        extern_crate_deps,
    };

    let t_sema = stats.then(std::time::Instant::now);
    let sema_res = analyze_graph(graph, &opts);
    if let (Some(p_ms), Some(pm), Some(ts)) = (parse_ms, pm_ms, t_sema) {
        let sema_ms = ts.elapsed().as_secs_f64() * 1000.0;
        eprintln!("rust-stats: parse={p_ms:.1}ms proc_macro={pm:.1}ms sema={sema_ms:.1}ms");
    }
    match sema_res {
        Ok(hir) => {
            drop(file_meta);
            maybe_trim_heap();
            (hir, opts)
        }
        Err(errs) => {
            print_rust_errors(&errs, &file_meta, &opts.library);
            std::process::exit(1);
        }
    }
}

fn print_rust_errors(
    errs: &[RustError],
    files: &[(String, Option<String>, LineMap)],
    library: &LibrarySources,
) {
    let mut disk_cache: BTreeMap<String, String> = BTreeMap::new();
    let load_src =
        |p: &str, inline: Option<&str>, cache: &mut BTreeMap<String, String>| -> String {
            if let Some(s) = inline {
                return String::from(s);
            }
            if let Some(cached) = cache.get(p) {
                return cached.clone();
            }
            let s = std::fs::read_to_string(p).unwrap_or_default();
            cache.insert(String::from(p), s.clone());
            s
        };
    for err in errs {
        if let Some(fname) = err.file.as_deref() {
            if let Some((p, s_opt, m)) = files.iter().find(|(p, _, _)| p == fname) {
                let s = load_src(p, s_opt.as_deref(), &mut disk_cache);
                eprint_diagnostic(err.render_rich(p, &s, m));
                continue;
            }
            if let Some(src) = library.text(fname) {
                let map = LineMap::new(src);
                eprint_diagnostic(err.render_rich(fname, src, &map));
                continue;
            }
        }
        match files.first() {
            Some((p, s_opt, m)) => {
                let s = load_src(p, s_opt.as_deref(), &mut disk_cache);
                eprint_diagnostic(err.render_rich(p, &s, m));
            }
            None => {
                eprint_diagnostic(err.render_rich("<rust>", "", &LineMap::default()));
            }
        }
    }
}

fn run_rust_in_process(
    cli: &Cli,
    rust_sources: &[String],
    inputs: &Inputs,
    stdin: &StdinSource,
) -> super::Exec {
    if !inputs.sources.is_empty() || !inputs.objects.is_empty() || !inputs.archives.is_empty() {
        eprint_diagnostic(format!(
            "badc: error: {} runs Rust sources directly and does not mix C/object/archive inputs",
            cli.mode.flag_name()
        ));
        std::process::exit(1);
    }
    let program = compile_rust_sources(cli, rust_sources, stdin);
    let mut prog_args: Vec<String> = vec![rust_sources[0].clone()];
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

fn rust_reloc_options(cli: &Cli, pic_link: bool) -> NativeOptions {
    let mut opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, pic_link, &cli.front.diag);
    opts.output_kind = OutputKind::Relocatable;
    opts
}

fn emit_rust_reloc_bytes(
    cli: &Cli,
    program: badc::Program,
    mut opts: NativeOptions,
) -> (Vec<u8>, String) {
    let want_listing = opts.listing;
    opts.output_kind = OutputKind::Relocatable;
    let t_emit = rust_stats_enabled().then(std::time::Instant::now);
    match badc::emit_native_reporting(program, cli.target, opts, None) {
        Ok(emitted) => {
            if let Some(te) = t_emit {
                let emit_ms = te.elapsed().as_secs_f64() * 1000.0;
                eprintln!(
                    "rust-stats: emit={emit_ms:.1}ms rss={}MiB obj_bytes={}",
                    cli_rss_mib(),
                    emitted.image.len()
                );
            }
            let bytes = if want_listing {
                emitted.listing.into_bytes()
            } else {
                emitted.image
            };
            (bytes, emitted.ssa_dump)
        }
        Err(e) => {
            eprint_diagnostic(format!("badc: error: {e}"));
            std::process::exit(1);
        }
    }
}

fn compile_rust_objects(cli: &Cli, rust_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let mut opts = rust_reloc_options(cli, pic_link);
    opts.listing = cli.assembly;
    let extension = if cli.assembly { "s" } else { "o" };

    if let Some(out) = cli.output_path.as_deref() {
        if !inputs.sources.is_empty() {
            eprint_diagnostic(
                "badc: error: -c -o cannot mix C and Rust inputs into a single output file",
            );
            std::process::exit(1);
        }
        let program = compile_rust_sources(cli, rust_sources, stdin);
        let (bytes, dump) = emit_rust_reloc_bytes(cli, program, opts);
        eprint!("{dump}");
        if cli.assembly && out == Path::new("-") {
            use std::io::Write;
            let _ = std::io::stdout().write_all(&bytes);
            return;
        }
        write_output(out, &bytes, cli.target, cli.quiet, false);
        return;
    }

    for src in rust_sources {
        let program = compile_rust_sources(cli, core::slice::from_ref(src), stdin);
        let (bytes, dump) = emit_rust_reloc_bytes(cli, program, opts.clone());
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

fn build_rust_archive(cli: &Cli, rust_sources: &[String], inputs: &Inputs, stdin: &StdinSource) {
    let Some(out_path) = cli.output_path.clone() else {
        eprint_diagnostic("badc: error: --ar requires -o <archive>.a");
        std::process::exit(1);
    };
    let pic_link = !cli.codegen.fno_pic && cli.codegen.code_model != badc::CodeModel::Kernel;
    let opts = rust_reloc_options(cli, pic_link);
    let program = compile_rust_sources(cli, rust_sources, stdin);
    let (bytes, dump) = emit_rust_reloc_bytes(cli, program, opts);
    eprint!("{dump}");
    let first = &rust_sources[0];
    let defined = native_defined_globals(&bytes, first, cli.target).unwrap_or_else(|e| {
        eprint_diagnostic(e);
        std::process::exit(1);
    });
    let base = Path::new(first)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("rust"));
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

fn link_rust_image(cli: &Cli, rust_sources: &[String], mut inputs: Inputs, stdin: &StdinSource) {
    let compiled = compile_rust_sources_with_links(cli, rust_sources, stdin);
    ingest_rust_native_links(
        &mut inputs,
        cli,
        &compiled.native_links,
        &compiled.raw_dylib_imports,
    );
    let program = compiled.program;
    let placed = cli.mode == Mode::NativeExecutable
        && cli.exec_form().placed()
        && cli.target.binary_format() == badc::BinaryFormat::Elf;
    let mut reloc_opts = rust_reloc_options(cli, !placed);
    if cli.mode == Mode::SharedLibrary {
        reloc_opts.pic = true;
        reloc_opts.pie = false;
    }
    let (bytes, dump) = emit_rust_reloc_bytes(cli, program, reloc_opts);
    eprint!("{dump}");
    let first = &rust_sources[0];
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

#[allow(clippy::too_many_arguments)]
fn prescan_dir_exported_macros(
    dir: &Path,
    cfg: &CfgContext,
    crate_name: Option<&str>,
    dep_map: &super::rust_proc_macro::DepMap,
    skip_extern: &std::collections::HashSet<PathBuf>,
    skip_loaded: &BTreeMap<PathBuf, FileId>,
    allow_file: Option<&Path>,
    allow_dir: Option<&Path>,
    out: &mut BTreeMap<String, BTreeMap<String, MacroDef>>,
) {
    #[allow(clippy::too_many_arguments)]
    fn walk(
        root_dir: &Path,
        dir: &Path,
        depth: usize,
        cfg: &CfgContext,
        crate_name: Option<&str>,
        dep_map: &super::rust_proc_macro::DepMap,
        skip_extern: &std::collections::HashSet<PathBuf>,
        skip_loaded: &BTreeMap<PathBuf, FileId>,
        allow_file: Option<&Path>,
        allow_dir: Option<&Path>,
        known_extern: &BTreeMap<String, BTreeMap<String, MacroDef>>,
        target: &mut BTreeMap<String, MacroDef>,
        reexported: &mut BTreeMap<String, MacroDef>,
        pub_use_mod_aliases: &mut BTreeMap<String, String>,
        crate_reexports: &mut Vec<(Vec<String>, String, String)>,
        local_aliases: &mut Vec<(String, String)>,
    ) {
        if depth > 6 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            let allowed = allow_file.is_some_and(|a| a == p.as_path())
                || allow_dir.is_some_and(|a| a == p.as_path());
            if !allowed && (skip_extern.contains(&p) || skip_loaded.contains_key(&p)) {
                continue;
            }
            if p.is_dir() {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if matches!(name, "tests" | "benches" | "examples" | "target" | ".git")
                    || p.join("Cargo.toml").exists()
                {
                    continue;
                }
                walk(
                    root_dir,
                    &p,
                    depth + 1,
                    cfg,
                    crate_name,
                    dep_map,
                    skip_extern,
                    skip_loaded,
                    allow_file,
                    allow_dir,
                    known_extern,
                    target,
                    reexported,
                    pub_use_mod_aliases,
                    crate_reexports,
                    local_aliases,
                );
            } else if p.extension().and_then(|s| s.to_str()) == Some("rs")
                && !(depth > 0
                    && matches!(
                        p.file_name().and_then(|s| s.to_str()),
                        Some("lib.rs" | "main.rs")
                    ))
                && let Ok(src) = std::fs::read_to_string(&p)
            {
                let mut mp: Vec<String> = Vec::new();
                if let Ok(rel) = p.strip_prefix(root_dir) {
                    for comp in rel.components() {
                        if let std::path::Component::Normal(os) = comp
                            && let Some(s) = os.to_str()
                        {
                            let s = s.strip_suffix(".rs").unwrap_or(s);
                            if !matches!(s, "lib" | "main" | "mod") {
                                mp.push(String::from(s));
                            }
                        }
                    }
                }
                if src.contains("macro_export")
                    || (src.contains("macro_rules") && src.contains("use "))
                    || src.contains("pub macro ")
                    || src.contains("pub(crate) macro ")
                    || src.contains("pub(super) macro ")
                {
                    let found = prescan_exported_macros(&src, cfg, crate_name);
                    for (k, mut v) in found {
                        canonicalize_macro_def_imports(&mut v, &mp);
                        if !mp.is_empty() {
                            let qkey = format!("{}::{}", mp.join("::"), k);
                            target.entry(qkey).or_insert_with(|| v.clone());
                        }
                        target.entry(k).or_insert(v);
                    }
                }
                if src.contains("pub use ") && !known_extern.is_empty() {
                    prescan_pub_use_extern_macros(
                        &src,
                        &mp,
                        crate_name,
                        dep_map,
                        known_extern,
                        reexported,
                        pub_use_mod_aliases,
                        crate_reexports,
                    );
                }
                if src.contains("use ") && src.contains(" as ") {
                    local_aliases.extend(prescan_local_macro_aliases(&src, cfg, crate_name));
                }
            }
        }
    }
    let key = crate_name.unwrap_or("").to_string();
    let mut collected = BTreeMap::new();
    let mut reexported = BTreeMap::new();
    let mut pub_use_mod_aliases = BTreeMap::new();
    let mut crate_reexports = Vec::new();
    let mut local_aliases = Vec::new();
    walk(
        dir,
        dir,
        0,
        cfg,
        crate_name,
        dep_map,
        skip_extern,
        skip_loaded,
        allow_file,
        allow_dir,
        out,
        &mut collected,
        &mut reexported,
        &mut pub_use_mod_aliases,
        &mut crate_reexports,
        &mut local_aliases,
    );
    for (mp, mod_alias, tail) in crate_reexports {
        if let Some(ext_crate) = pub_use_mod_aliases.get(&mod_alias)
            && let Some(crate_macros) = out.get(ext_crate)
        {
            if let Some(inner) = tail.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                for part in inner.split(',') {
                    let part = part.trim();
                    if part.is_empty() || part.contains('{') || part.contains("::") {
                        continue;
                    }
                    let (orig, alias) = match part.split_once(" as ") {
                        Some((o, a)) => (o.trim(), a.trim()),
                        None => (part, part),
                    };
                    if let Some(def) = crate_macros.get(orig) {
                        if !mp.is_empty() {
                            reexported
                                .entry(format!("{}::{}", mp.join("::"), alias))
                                .or_insert_with(|| def.clone());
                        }
                        reexported
                            .entry(String::from(alias))
                            .or_insert_with(|| def.clone());
                    }
                }
            } else if !tail.contains('{') && !tail.contains("::") {
                let (orig, alias) = match tail.split_once(" as ") {
                    Some((o, a)) => (o.trim(), a.trim()),
                    None => (tail.as_str(), tail.as_str()),
                };
                if let Some(def) = crate_macros.get(orig) {
                    if !mp.is_empty() {
                        reexported
                            .entry(format!("{}::{}", mp.join("::"), alias))
                            .or_insert_with(|| def.clone());
                    }
                    reexported
                        .entry(String::from(alias))
                        .or_insert_with(|| def.clone());
                }
            }
        }
    }
    for (k, v) in reexported {
        collected.entry(k).or_insert(v);
    }
    for (src_name, alias) in local_aliases {
        if let Some(mut def) = collected.get(&src_name).cloned() {
            def.name = alias.clone();
            collected.entry(alias).or_insert(def);
        }
    }
    if !collected.is_empty() {
        out.entry(key).or_default().extend(collected);
    }
}

/// Collect `pub use ext_crate::{..., macro_name, ...};` and `pub use ext_crate::macro_name [as alias];`
/// macro re-exports from a source file so forward references like `$crate::logger::log_enabled!`
/// resolve before submodules are parsed.
#[allow(clippy::too_many_arguments)]
fn prescan_pub_use_extern_macros(
    src: &str,
    mp: &[String],
    crate_name: Option<&str>,
    dep_map: &super::rust_proc_macro::DepMap,
    known_extern: &BTreeMap<String, BTreeMap<String, MacroDef>>,
    out: &mut BTreeMap<String, MacroDef>,
    pub_use_mod_aliases: &mut BTreeMap<String, String>,
    crate_reexports: &mut Vec<(Vec<String>, String, String)>,
) {
    let mut rest = src;
    while let Some(idx) = rest.find("pub use ") {
        let after = &rest[idx + 8..];
        let Some(semi) = after.find(';') else {
            break;
        };
        let stmt = after[..semi].trim().trim_start_matches("::");
        rest = &after[semi + 1..];
        let Some((head, tail)) = stmt.split_once("::") else {
            continue;
        };
        let cname = head.trim();
        let tail = tail.trim();
        if matches!(cname, "crate" | "self")
            && let Some((mod_seg, rest_tail)) = tail.split_once("::")
        {
            crate_reexports.push((
                mp.to_vec(),
                String::from(mod_seg.trim()),
                String::from(rest_tail.trim()),
            ));
            continue;
        }
        let eff_cname = dep_map
            .get(&crate_name.map(String::from))
            .and_then(|m| m.get(cname))
            .map(String::as_str)
            .unwrap_or(cname);
        let Some(crate_macros) = known_extern.get(eff_cname) else {
            continue;
        };
        if let Some(inner) = tail.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            for part in inner.split(',') {
                let part = part.trim();
                if part.is_empty() || part.contains('{') || part.contains("::") {
                    continue;
                }
                let (orig, alias) = match part.split_once(" as ") {
                    Some((o, a)) => (o.trim(), a.trim()),
                    None => (part, part),
                };
                if let Some(def) = crate_macros.get(orig) {
                    out.entry(String::from(alias))
                        .or_insert_with(|| def.clone());
                } else {
                    pub_use_mod_aliases
                        .entry(String::from(alias))
                        .or_insert_with(|| String::from(eff_cname));
                }
            }
        } else if !tail.contains('{') && !tail.contains("::") {
            let (orig, alias) = match tail.split_once(" as ") {
                Some((o, a)) => (o.trim(), a.trim()),
                None => (tail, tail),
            };
            if let Some(def) = crate_macros.get(orig) {
                out.entry(String::from(alias))
                    .or_insert_with(|| def.clone());
            } else {
                pub_use_mod_aliases
                    .entry(String::from(alias))
                    .or_insert_with(|| String::from(eff_cname));
            }
        }
    }
}

/// Resolve `use super::...` / `use self::...` macro imports inside a child module
/// file so local macro re-exports (e.g. `jiff`'s `use super::util::error::{err, Error}`)
/// shadow same-named crate-level macros during parsing.
fn collect_local_use_macro_overrides(
    child_path: &Path,
    cfg: &CfgContext,
    crate_name: Option<&str>,
    crate_root_dir: Option<&Path>,
) -> BTreeMap<String, MacroDef> {
    use badc::rust::token::{Kw, TokenKind};

    let mut out = BTreeMap::new();
    let Ok(src) = std::fs::read_to_string(child_path) else {
        return out;
    };
    if !src.contains("use ")
        || (!src.contains("super::") && !src.contains("self::") && !src.contains("crate::"))
    {
        return out;
    }
    let Ok(toks) = badc::rust::lexer::lex(&src) else {
        return out;
    };
    fn parse_tree(
        toks: &[badc::rust::token::Token],
        i: &mut usize,
        prefix: &[String],
        paths: &mut Vec<Vec<String>>,
    ) {
        let mut cur = prefix.to_vec();
        loop {
            match toks.get(*i).map(|t| &t.kind) {
                Some(TokenKind::Ident(s)) => {
                    cur.push(s.clone());
                    *i += 1;
                }
                Some(TokenKind::Kw(Kw::Super)) => {
                    cur.push(String::from("super"));
                    *i += 1;
                }
                Some(TokenKind::Kw(Kw::SelfLower)) => {
                    cur.push(String::from("self"));
                    *i += 1;
                }
                Some(TokenKind::Kw(Kw::Crate)) => {
                    cur.push(String::from("crate"));
                    *i += 1;
                }
                Some(TokenKind::LBrace) => {
                    *i += 1;
                    while *i < toks.len() && toks[*i].kind != TokenKind::RBrace {
                        parse_tree(toks, i, &cur, paths);
                        if toks.get(*i).is_some_and(|t| t.kind == TokenKind::Comma) {
                            *i += 1;
                        } else {
                            break;
                        }
                    }
                    if toks.get(*i).is_some_and(|t| t.kind == TokenKind::RBrace) {
                        *i += 1;
                    }
                    return;
                }
                _ => return,
            }
            if toks
                .get(*i)
                .is_some_and(|t| t.kind == TokenKind::ColonColon)
            {
                *i += 1;
            } else {
                if toks
                    .get(*i)
                    .is_some_and(|t| t.kind == TokenKind::Kw(Kw::As))
                {
                    *i += 2;
                }
                if !cur.is_empty() {
                    paths.push(cur);
                }
                return;
            }
        }
    }
    let mut use_paths: Vec<Vec<String>> = Vec::new();
    let mut i = 0usize;
    let mut depth = 0usize;
    while i < toks.len() {
        match &toks[i].kind {
            TokenKind::LBrace => {
                depth += 1;
                i += 1;
            }
            TokenKind::RBrace => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            TokenKind::Kw(Kw::Use) if depth == 0 => {
                i += 1;
                parse_tree(&toks, &mut i, &[], &mut use_paths);
            }
            _ => i += 1,
        }
    }
    let is_mod_rs = child_path.file_name().and_then(|s| s.to_str()) == Some("mod.rs");
    let Some(base_dir) = child_path.parent() else {
        return out;
    };
    let mut file_cache: BTreeMap<PathBuf, BTreeMap<String, MacroDef>> = BTreeMap::new();
    for up in use_paths {
        if up.len() < 3 || (up[0] != "super" && up[0] != "self" && up[0] != "crate") {
            continue;
        }
        let item = up.last().unwrap();
        let mut dir = base_dir.to_path_buf();
        let mut seg_idx = 0usize;
        if up[0] == "crate" {
            let Some(root_dir) = crate_root_dir else {
                continue;
            };
            dir = root_dir.to_path_buf();
            seg_idx = 1;
        } else if up[0] == "self" {
            if !is_mod_rs {
                let stem = child_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                dir = dir.join(stem);
            }
            seg_idx = 1;
        } else {
            let mut supers = 0usize;
            while seg_idx < up.len() - 1 && up[seg_idx] == "super" {
                supers += 1;
                seg_idx += 1;
            }
            let pop_count = if is_mod_rs {
                supers
            } else {
                supers.saturating_sub(1)
            };
            for _ in 0..pop_count {
                if let Some(p) = dir.parent() {
                    dir = p.to_path_buf();
                }
            }
        }
        let mod_segs = &up[seg_idx..up.len() - 1];
        if mod_segs.is_empty() {
            continue;
        }
        let mut target_dir = dir;
        for s in &mod_segs[..mod_segs.len() - 1] {
            target_dir = target_dir.join(s);
        }
        let last_mod = mod_segs.last().unwrap();
        let cand_rs = target_dir.join(format!("{last_mod}.rs"));
        let cand_mod = target_dir.join(last_mod).join("mod.rs");
        let mod_file = if cand_rs.is_file() {
            cand_rs
        } else if cand_mod.is_file() {
            cand_mod
        } else {
            continue;
        };
        let found = file_cache.entry(mod_file.clone()).or_insert_with(|| {
            if let Ok(msrc) = std::fs::read_to_string(&mod_file)
                && msrc.contains("macro_rules")
            {
                prescan_exported_macros(&msrc, cfg, crate_name)
            } else {
                BTreeMap::new()
            }
        });
        if let Some(mdef) = found.get(item) {
            out.insert(item.clone(), mdef.clone());
        }
    }
    out
}
