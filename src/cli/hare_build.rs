//! Built-in multi-module Hare `build` / `run` / `test` driver (`badc --hare build|run|test`).
//!
//! Resolves `HAREPATH` and `-L` search roots, applies Hare build-tag filtering
//! (`+linux`/`+x86_64`/`+aarch64`/`+test` with specificity override), discovers
//! transitive module imports from parsed Hare ASTs, compiles modules in
//! topological order (passing `.td` typedefs in memory), assembles `.s` files
//! via `badc`, and links via `badc --ld` (with `rt/hare.sc` on Linux ELF when
//! `rt` is present) or `badc`'s native linker.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use badc::hare::ast::Subunit;
use badc::hare::hir::SymKind;
use badc::hare::lower::lower_unit;
use badc::hare::parse::Parser;
use badc::hare::{CheckOptions, parse_and_check};
use badc::{NativeOptions, Target, emit_native_reporting};

use super::diag::{eprint_diagnostic, eprint_diagnostics};
use super::hare::WarningOptions;
use super::hare::{NO_HARE_DRIVER_ENV, hare_error_text, parse_target, parse_target_with_host};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubCmd {
    Build,
    Run,
    Test,
}

struct BuildCli {
    subcmd: SubCmd,
    target: Target,
    output: Option<PathBuf>,
    optimize: bool,
    debug_info: bool,
    verify_ssa: bool,
    strict_const: bool,
    warnings: WarningOptions,
    verbose: bool,
    tag_mods: Vec<String>,
    defines: Vec<String>,
    search_paths: Vec<PathBuf>,
    namespace: String,
    root_path: PathBuf,
    run_args: Vec<String>,
    /// Libraries `-l` names; they link the program through the C library.
    libs: Vec<String>,
    /// Link options and `-Wl,` / `-Xlinker` groups, passed to the link.
    link_args: Vec<String>,
}

#[derive(Default)]
struct ModuleFiles {
    ha_files: Vec<PathBuf>,
    s_files: Vec<PathBuf>,
    o_files: Vec<PathBuf>,
    sc_files: Vec<PathBuf>,
    /// `def` lines of the module's `hare.ini`, as `ident=expr`.
    defines: Vec<String>,
    /// The `-l` and `-L` flags of the module's `hare.ini` `libs`.
    libs: Vec<String>,
}

struct DepGraph {
    root: String,
    order: Vec<String>,
    files: BTreeMap<String, ModuleFiles>,
}

struct ModuleCompileCfg<'a> {
    mod_name: &'a str,
    is_root: bool,
    is_test: bool,
    emit_native_init: bool,
    rename_user_main: bool,
    /// The symbol of the root module's `main`, when not `main`.
    main_sym: Option<&'a str>,
    extra_src: Option<(&'a str, &'a str)>,
    defines: &'a [String],
    /// See [`links_position_independent`].
    pic_link: bool,
}

/// The emitter options for a Hare unit: the C driver's for a relocatable
/// object, keeping every function's frame record, which the runtime's
/// `debug` module walks, as harec's code keeps it.
pub(crate) fn unit_options(
    (optimize, debug_info): (bool, bool),
    (verify_ssa, dump_ssa): (bool, bool),
    pic_link: bool,
    diag: &badc::diag::Config,
) -> NativeOptions {
    let codegen = super::args::Codegen {
        emit_debug_info: debug_info,
        verify_ssa,
        dump_ssa,
        omit_frame_pointer: Some(false),
        ..Default::default()
    };
    codegen.relocatable_options(optimize, pic_link, diag)
}

/// Whether an object for `target` goes to a link that applies its
/// relocations after mapping ([`NativeOptions::pic_link`]): this driver's
/// link writes a position-independent executable unless `link_args` place
/// it; a linker `script` links at fixed addresses.
pub(crate) fn links_position_independent(
    target: Target,
    script: bool,
    link_args: &[String],
) -> bool {
    let placed = target.binary_format() == badc::BinaryFormat::Elf
        && super::args::link_args_exec_form(link_args).placed();
    !script && !placed
}

struct CompiledModule {
    typedefs: String,
    /// The [`badc::hare::RUNTIME_ENTRY_POINTS`] the module defines.
    defines_rt: Vec<&'static str>,
}

fn usage(subcmd: SubCmd) -> &'static str {
    match subcmd {
        SubCmd::Build => {
            "Usage: badc --hare build [options] [<dir|file.ha>]\n\
             \n\
             Options:\n\
               -o <path>        Output executable path\n\
               -L <dir>         Add directory to module search path (prepends to HAREPATH)\n\
               -T <^|+tag|-tag> Modify Hare build tags (^ clears defaults, e.g. -T +debug-libc)\n\
               -D <ident=expr>  Override constant declaration in root module\n\
               -l <name>        Link the named library, with the C library (adds the libc tag)\n\
               -N <namespace>   Namespace of the root module (default: none)\n\
               -t, --target=<t> Target platform (linux-x64, linux-aarch64, macos-aarch64, windows-x64, windows-aarch64, wasm32, wasm32-wasi, wasm64, wasm64-wasi)\n\
               -a <arch>        Target architecture (x86_64, aarch64, wasm32, wasm64)\n\
               -O / -O0         Enable / disable SSA optimization\n\
               -g / -g0         Emit / disable DWARF debug info\n\
               --verify-ssa     Verify SSA invariants\n\
               --strict-const   Reject mutations to const bindings\n\
               -W<name>, -Wno-<name>, -Werror=<name>, -w\n\
                                Control a diagnostic, as for C (badc --list-diagnostics)\n\
               -v               Verbose build log\n\
               -h, --help       Show this help\n"
        }
        SubCmd::Run => {
            "Usage: badc --hare run [options] [<dir|file.ha>] [-- <args...>]\n\
             \n\
             Builds and executes a Hare module or single `.ha` file.\n\
             Accepts the same build options as `badc --hare build`.\n"
        }
        SubCmd::Test => {
            "Usage: badc --hare test [options] [<dir|file.ha>] [-- <args...>]\n\
             \n\
             Builds and executes `@test` functions in a Hare module or `.ha` file.\n\
             Pass -o <path> to emit a test binary without executing it.\n\
             Accepts the same build options as `badc --hare build`.\n"
        }
    }
}

fn parse_build_args(subcmd: SubCmd, args: &[String]) -> Result<Option<BuildCli>, String> {
    let mut cli = BuildCli {
        subcmd,
        target: Target::host(),
        output: None,
        optimize: false,
        debug_info: false,
        verify_ssa: false,
        strict_const: false,
        warnings: WarningOptions::default(),
        verbose: false,
        tag_mods: Vec::new(),
        defines: Vec::new(),
        search_paths: Vec::new(),
        namespace: String::new(),
        root_path: PathBuf::from("."),
        run_args: Vec::new(),
        libs: Vec::new(),
        link_args: Vec::new(),
    };
    let mut saw_root = false;
    let next_val = |idx: &mut usize, flag: &str| -> Result<String, String> {
        *idx += 1;
        args.get(*idx)
            .cloned()
            .ok_or_else(|| format!("missing argument for '{flag}'"))
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" => {
                print!("{}", usage(subcmd));
                return Ok(None);
            }
            "-O" | "-O1" | "-O2" | "-O3" | "-Os" => cli.optimize = true,
            "-O0" => cli.optimize = false,
            "-g" | "-g1" | "-g2" | "-g3" | "-ggdb" | "--debug" => cli.debug_info = true,
            "-g0" | "-ggdb0" => cli.debug_info = false,
            "--verify-ssa" => cli.verify_ssa = true,
            "--strict-const" => cli.strict_const = true,
            "-v" => cli.verbose = true,
            "-N" => cli.namespace = parse_namespace(&next_val(&mut i, "-N")?)?,
            "-o" => cli.output = Some(PathBuf::from(next_val(&mut i, "-o")?)),
            "-L" | "-I" => cli.search_paths.push(PathBuf::from(next_val(&mut i, a)?)),
            "-T" => cli.tag_mods.push(next_val(&mut i, "-T")?),
            "-D" => cli.defines.push(next_val(&mut i, "-D")?),
            "-l" => cli.libs.push(next_val(&mut i, "-l")?),
            "-a" => cli.target = parse_target_with_host(&next_val(&mut i, "-a")?, true)?,
            "-t" | "--target" => cli.target = parse_target(&next_val(&mut i, a)?)?,
            "--" => {
                let tail = &args[i + 1..];
                if subcmd == SubCmd::Build {
                    for arg in tail {
                        if !saw_root {
                            cli.root_path = PathBuf::from(arg);
                            saw_root = true;
                        } else {
                            return Err(format!("unexpected extra positional argument '{arg}'"));
                        }
                    }
                } else {
                    cli.run_args.extend(tail.iter().cloned());
                }
                break;
            }
            s if s.starts_with("--target=") => {
                cli.target = parse_target(&s["--target=".len()..])?;
            }
            s if s.starts_with("-o") && s.len() > 2 => {
                cli.output = Some(PathBuf::from(&s[2..]));
            }
            s if (s.starts_with("-L") || s.starts_with("-I")) && s.len() > 2 => {
                cli.search_paths.push(PathBuf::from(&s[2..]));
            }
            s if s.starts_with("-N") && s.len() > 2 => {
                cli.namespace = parse_namespace(&s[2..])?;
            }
            s if s.starts_with("-T") && s.len() > 2 => {
                cli.tag_mods.push(String::from(&s[2..]));
            }
            s if s.starts_with("-l") && s.len() > 2 => cli.libs.push(String::from(&s[2..])),
            s if s.starts_with("-D") && s.len() > 2 => {
                cli.defines.push(String::from(&s[2..]));
            }
            s if s.starts_with("-a") && s.len() > 2 => {
                cli.target = parse_target_with_host(&s[2..], true)?;
            }
            s if s.starts_with("-t") && s.len() > 2 => {
                cli.target = parse_target(&s[2..])?;
            }
            s if s.starts_with("-Wl,") => cli.link_args.push(String::from(s)),
            s if s == "-w" || s.starts_with("-W") => cli.warnings.read(s)?,
            s if s.starts_with('-') => {
                let n = super::args::link_option_len(s, &args[i + 1..])
                    .ok_or_else(|| format!("unknown Hare build option '{s}'"))?;
                cli.link_args.extend_from_slice(&args[i..i + n]);
                i += n - 1;
            }
            path => {
                if !saw_root {
                    cli.root_path = PathBuf::from(path);
                    saw_root = true;
                } else if matches!(subcmd, SubCmd::Run | SubCmd::Test) {
                    cli.run_args.push(String::from(path));
                } else {
                    return Err(format!("unexpected extra positional argument '{path}'"));
                }
            }
        }
        i += 1;
    }
    Ok(Some(cli))
}

/// A module namespace: identifiers joined by `::`.
fn parse_namespace(ns: &str) -> Result<String, String> {
    let ok = ns.split("::").all(|part| {
        let mut chars = part.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    });
    if ok {
        Ok(String::from(ns))
    } else {
        Err(format!("invalid namespace '{ns}'"))
    }
}

/// A target's entry in the `hare` driver's platform table.
#[derive(Clone, Copy)]
struct Platform {
    /// The runtime starts from the C library's `main`: the `libc` tag
    /// selects its sources and the root's `main` is `.main`.
    need_libc: bool,
}

/// A library, named by `-l` or by a module's `hare.ini`, links the program
/// with the C library and adds the `libc` tag, as `hare build` does.
fn platform(target: Target, libc: bool) -> Option<Platform> {
    match target {
        Target::LinuxX64 | Target::LinuxAarch64 => Some(Platform { need_libc: libc }),
        Target::MacOSAarch64 | Target::WindowsX64 | Target::WindowsAarch64 => {
            Some(Platform { need_libc: true })
        }
        Target::CorgosX64
        | Target::CorgosAarch64
        | Target::UefiX64
        | Target::UefiAarch64
        | Target::Wasm32
        | Target::Wasm32Wasi
        | Target::Wasm64
        | Target::Wasm64Wasi => None,
    }
}

fn default_tags(cli: &BuildCli, is_test: bool, libc: bool) -> BTreeSet<String> {
    let target = cli.target;
    let mut tags = BTreeSet::new();
    if platform(target, libc).is_some_and(|p| p.need_libc) {
        tags.insert(String::from("libc"));
    }
    match target {
        Target::LinuxX64 => {
            tags.insert(String::from("linux"));
            tags.insert(String::from("x86_64"));
        }
        Target::LinuxAarch64 => {
            tags.insert(String::from("linux"));
            tags.insert(String::from("aarch64"));
        }
        Target::CorgosX64 => {
            tags.insert(String::from("corgos"));
            tags.insert(String::from("x86_64"));
        }
        Target::CorgosAarch64 => {
            tags.insert(String::from("corgos"));
            tags.insert(String::from("aarch64"));
        }
        Target::UefiX64 => {
            tags.insert(String::from("uefi"));
            tags.insert(String::from("x86_64"));
        }
        Target::UefiAarch64 => {
            tags.insert(String::from("uefi"));
            tags.insert(String::from("aarch64"));
        }
        Target::MacOSAarch64 => {
            tags.insert(String::from("darwin"));
            tags.insert(String::from("macos"));
            tags.insert(String::from("aarch64"));
        }
        Target::WindowsX64 => {
            tags.insert(String::from("windows"));
            tags.insert(String::from("x86_64"));
        }
        Target::WindowsAarch64 => {
            tags.insert(String::from("windows"));
            tags.insert(String::from("aarch64"));
        }
        Target::Wasm32 => {
            tags.insert(String::from("wasm32"));
        }
        Target::Wasm32Wasi => {
            tags.insert(String::from("wasi"));
            tags.insert(String::from("wasm32"));
        }
        Target::Wasm64 => {
            tags.insert(String::from("wasm64"));
        }
        Target::Wasm64Wasi => {
            tags.insert(String::from("wasi"));
            tags.insert(String::from("wasm64"));
        }
    }
    if is_test {
        tags.insert(String::from("test"));
    }
    tags
}

/// Parse a non-empty sequence of `+tag` / `-tag` clauses. Rejects empty tags
/// (`+`, `-`, `foo+`) and any non-prefixed leading text.
fn parse_tag_clauses(spec: &str) -> Option<Vec<(bool, &str)>> {
    let bytes = spec.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let sign = bytes[i];
        if sign != b'+' && sign != b'-' {
            return None;
        }
        let start = i + 1;
        let mut end = start;
        while end < bytes.len() && bytes[end] != b'+' && bytes[end] != b'-' {
            end += 1;
        }
        let name = &spec[start..end];
        if name.is_empty() {
            return None;
        }
        out.push((sign == b'+', name));
        i = end;
    }
    Some(out)
}

fn apply_tag_mods(tags: &mut BTreeSet<String>, mods: &[String]) -> Result<(), String> {
    for spec in mods {
        let rest = if let Some(after) = spec.strip_prefix('^') {
            tags.clear();
            if after.is_empty() {
                continue;
            }
            after
        } else {
            spec.as_str()
        };
        let Some(clauses) = parse_tag_clauses(rest) else {
            return Err(format!("invalid build-tag modifier '-T {spec}'"));
        };
        for (inc, name) in clauses {
            if inc {
                tags.insert(String::from(name));
            } else {
                tags.remove(name);
            }
        }
    }
    Ok(())
}

struct TaggedName<'a> {
    base: &'a str,
    ext: &'a str,
    clauses: Vec<(bool, &'a str)>,
}

/// Split a Hare file or tag-directory name into `(base, ext, clauses)`.
/// Returns `None` if a tag suffix is malformed (e.g. empty tag like `foo+.ha` or `+`).
fn parse_tagged_name(name: &str) -> Option<TaggedName<'_>> {
    let (stem, ext) = SOURCE_EXTS
        .iter()
        .find_map(|ext| name.strip_suffix(ext).map(|s| (s, *ext)))
        .unwrap_or((name, ""));
    let Some(first_tag) = stem.find(['+', '-']) else {
        return Some(TaggedName {
            base: stem,
            ext,
            clauses: Vec::new(),
        });
    };
    let base = &stem[..first_tag];
    let clauses = parse_tag_clauses(&stem[first_tag..])?;
    Some(TaggedName { base, ext, clauses })
}

fn clauses_match(clauses: &[(bool, &str)], active: &BTreeSet<String>) -> bool {
    clauses
        .iter()
        .all(|&(inc, tag)| active.contains(tag) == inc)
}

fn is_tag_dir(name: &str) -> bool {
    name.starts_with('+') || name.starts_with('-')
}

/// The extensions of a module's source files.
const SOURCE_EXTS: [&str; 4] = [".ha", ".s", ".o", ".sc"];

/// Collect a module's source files: those its `hare.ini` lists for the active
/// tags, or else the matching files of the directory tree, applying Hare
/// build-tag filtering and specificity override (including `+tag/`
/// subdirectories) and rejecting ambiguous ties.
fn collect_module_dir(dir: &Path, active: &BTreeSet<String>) -> Result<ModuleFiles, String> {
    let (config, listed) = read_module_config(dir, active)?.unwrap_or_default();
    if listed {
        return Ok(config);
    }
    let mut groups: BTreeMap<(String, String), (usize, Vec<PathBuf>)> = BTreeMap::new();
    collect_dir_recursive(dir, active, 0, &mut groups)?;
    let mut mf = ModuleFiles::default();
    for ((base, ext), (_, mut paths)) in groups {
        paths.sort();
        if paths.len() > 1 {
            let list: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
            return Err(format!(
                "conflicting build-tag candidates for '{base}{ext}': {}",
                list.join(", ")
            ));
        }
        if let Some(p) = paths.pop() {
            mf.add_source(p);
        }
    }
    mf.ha_files.sort();
    mf.s_files.sort();
    mf.o_files.sort();
    mf.sc_files.sort();
    mf.defines = config.defines;
    mf.libs = config.libs;
    Ok(mf)
}

impl ModuleFiles {
    fn add_source(&mut self, p: PathBuf) {
        let list = match p.extension().and_then(|e| e.to_str()) {
            Some("ha") => &mut self.ha_files,
            Some("s") => &mut self.s_files,
            Some("o") => &mut self.o_files,
            Some("sc") => &mut self.sc_files,
            _ => return,
        };
        list.push(p);
    }
}

/// Read `dir/hare.ini` as the `hare` build driver does: the keys before any
/// section always apply, a `[+tag -tag]` section's when the active tags match
/// it, and a `[^]` section's when no tag section before it has applied.
/// `sources` lists the module's files, which replace the directory scan,
/// `def NAME = expr` defines a constant, and `libs` gives `-l` and `-L` flags.
/// The flag is whether `sources` listed the files.
fn read_module_config(
    dir: &Path,
    active: &BTreeSet<String>,
) -> Result<Option<(ModuleFiles, bool)>, String> {
    let path = dir.join("hare.ini");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let mut mf = ModuleFiles::default();
    let mut has_sources = false;
    let (mut applies, mut is_tag_section, mut tag_matched) = (true, false, false);
    for (n, raw) in text.lines().enumerate() {
        let at = || format!("{}:{}", path.display(), n + 1);
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(sec) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            is_tag_section = !sec.is_empty() && sec != "^";
            applies = match sec {
                "" => true,
                "^" => !tag_matched,
                _ => {
                    let spec: String = sec.split_whitespace().collect();
                    let clauses = parse_tag_clauses(&spec)
                        .ok_or_else(|| format!("{}: invalid tag section '[{sec}]'", at()))?;
                    clauses_match(&clauses, active)
                }
            };
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            return Err(format!("{}: expected 'key = value'", at()));
        };
        if !applies {
            continue;
        }
        tag_matched |= is_tag_section;
        let (key, val) = (key.trim(), val.trim());
        if let Some(name) = key.strip_prefix("def ") {
            mf.defines.push(format!("{}={val}", name.trim()));
            continue;
        }
        match key {
            "sources" => {
                has_sources = true;
                for word in val.split_whitespace() {
                    if word.contains(['$', '`', '*', '?', '[', '~', '\\', '"', '\'']) {
                        return Err(format!("{}: source '{word}' needs word expansion", at()));
                    }
                    let src = dir.join(word);
                    if !src.is_file() {
                        return Err(format!("{}: no source file '{}'", at(), src.display()));
                    }
                    mf.add_source(src);
                }
            }
            "libs" => {
                let flags = link_flags(val)
                    .ok_or_else(|| format!("{}: invalid link flag in '{val}'", at()))?;
                mf.libs.extend(flags);
            }
            "dependencies" => {
                return Err(format!("{}: '{key}' is not supported", at()));
            }
            _ => {}
        }
    }
    Ok(Some((mf, has_sources)))
}

/// `-lname`, `-l name`, `-Ldir` and `-L dir`, each as one word; None for any
/// other word, as `hare build` refuses it.
fn link_flags(val: &str) -> Option<Vec<String>> {
    let mut words = val.split_whitespace();
    let mut flags = Vec::new();
    while let Some(w) = words.next() {
        let opt = w.get(..2).filter(|o| *o == "-l" || *o == "-L")?;
        let arg = if w.len() > 2 { &w[2..] } else { words.next()? };
        flags.push(format!("{opt}{arg}"));
    }
    Some(flags)
}

/// The namespace of a `def` override `a::b::NAME[: type] = expr`: `a::b`.
fn define_namespace(def: &str) -> &str {
    let end = def.find(['=', ' ']).unwrap_or(def.len());
    let ident = def[..end].trim_end_matches(':');
    let ident = ident.split_once(": ").map_or(ident, |(i, _)| i);
    ident.rsplit_once("::").map_or("", |(ns, _)| ns)
}

fn collect_dir_recursive(
    dir: &Path,
    active: &BTreeSet<String>,
    dir_tag_depth: usize,
    groups: &mut BTreeMap<(String, String), (usize, Vec<PathBuf>)>,
) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|d| d.path()))
        .collect();
    entries.sort();

    let mut tag_dirs: Vec<(PathBuf, usize)> = Vec::new();
    for path in entries {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if is_tag_dir(name)
                && let Some(tn) = parse_tagged_name(name)
                && !tn.clauses.is_empty()
                && clauses_match(&tn.clauses, active)
            {
                let depth = dir_tag_depth + tn.clauses.len();
                tag_dirs.push((path, depth));
            }
        } else if path.is_file() && SOURCE_EXTS.iter().any(|ext| name.ends_with(ext)) {
            let Some(tn) = parse_tagged_name(name) else {
                continue;
            };
            if !clauses_match(&tn.clauses, active) {
                continue;
            }
            let spec = dir_tag_depth + tn.clauses.len();
            let entry = groups
                .entry((String::from(tn.base), String::from(tn.ext)))
                .or_insert_with(|| (spec, Vec::new()));
            if spec > entry.0 {
                entry.0 = spec;
                entry.1.clear();
                entry.1.push(path);
            } else if spec == entry.0 {
                entry.1.push(path);
            }
        }
    }

    for (td, depth) in tag_dirs {
        collect_dir_recursive(&td, active, depth, groups)?;
    }
    Ok(())
}

fn collect_search_roots(cli: &BuildCli) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for p in &cli.search_paths {
        roots.push(p.clone());
    }
    if let Ok(hp) = std::env::var("HAREPATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        for seg in hp.split(sep) {
            if !seg.is_empty() {
                roots.push(PathBuf::from(seg));
            }
        }
    }
    if cli.root_path.is_dir() {
        roots.push(cli.root_path.clone());
    }
    if let Some(parent) = cli.root_path.parent() {
        let p = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        roots.push(p.to_path_buf());
    }
    roots
}

/// Return true if `dir` looks like a Hare module directory (contains a `.ha`
/// file directly or in a tag subdirectory, a `hare.ini`, or a `README`).
fn is_hare_module_dir(dir: &Path) -> bool {
    if dir.join("hare.ini").is_file() || dir.join("README").is_file() {
        return true;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if p.is_file() && name.ends_with(".ha") {
            return true;
        }
        if p.is_dir() && is_tag_dir(name) && is_hare_module_dir(&p) {
            return true;
        }
    }
    false
}

fn resolve_module_dir(mod_name: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let rel: PathBuf = mod_name.split("::").collect();
    for root in roots {
        let cand = root.join(&rel);
        if cand.is_dir() && is_hare_module_dir(&cand) {
            return Some(cand);
        }
    }
    None
}

fn read_ha_sources(ha_files: &[PathBuf]) -> Result<Vec<(String, String)>, String> {
    let mut owned = Vec::with_capacity(ha_files.len());
    for p in ha_files {
        let src = std::fs::read_to_string(p)
            .map_err(|e| format!("failed to read '{}': {e}", p.display()))?;
        owned.push((p.to_string_lossy().into_owned(), src));
    }
    Ok(owned)
}

/// Extract raw `use` target module names from parsed Hare subunits.
fn extract_imports(ha_files: &[PathBuf]) -> Result<BTreeSet<String>, String> {
    let mut deps = BTreeSet::new();
    for (idx, path) in ha_files.iter().enumerate() {
        let src = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
        let sub: Subunit = Parser::new(&src, idx).parse_subunit(idx).map_err(|e| {
            let pstr = path.to_string_lossy();
            let e = e.with_file(pstr.as_ref());
            e.render_with_sources(&[(pstr.as_ref(), &src)])
        })?;
        for imp in &sub.imports {
            deps.insert(imp.ident.unparse());
        }
    }
    Ok(deps)
}

/// The status a POSIX shell reports for a program that ended with `status`:
/// its exit status, or 128 plus the number of the signal that ended it.
fn exit_status_code(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(sig) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + sig;
    }
    status.code().unwrap_or(1)
}

/// Discover transitive module graph starting from the root module, keyed by
/// namespace. A root without a namespace (`""`) is placed last, unless its
/// directory holds a module of the graph: then it is that module.
fn discover_dep_graph(
    root_path: &Path,
    root_ns: &str,
    root_files: ModuleFiles,
    roots: &[PathBuf],
    prod_tags: &BTreeSet<String>,
    has_rt: bool,
    is_test: bool,
) -> Result<DepGraph, String> {
    let root_canon = root_path.canonicalize().ok();
    let mut files_map: BTreeMap<String, ModuleFiles> = BTreeMap::new();
    let mut deps_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    let root_deps = extract_imports(&root_files.ha_files)?;
    files_map.insert(String::from(root_ns), root_files);
    deps_map.insert(String::from(root_ns), root_deps.clone());

    let mut queue: VecDeque<String> = root_deps.into_iter().collect();
    if has_rt && !deps_map[root_ns].contains("rt") {
        // Ensure `rt` (startup `_start`, `rt.abort*`, `rt.ensure`, etc.) is compiled
        // and linked without adding an edge from `rt`'s own dependencies (`sys`, etc.).
        queue.push_back(String::from("rt"));
    }
    // A test build links the `test` module, as `hare test` does: test sources
    // declare its functions without importing it.
    if is_test && !deps_map[root_ns].contains("test") && resolve_module_dir("test", roots).is_some()
    {
        queue.push_back(String::from("test"));
    }
    let mut root_ns = String::from(root_ns);
    while let Some(mod_name) = queue.pop_front() {
        if files_map.contains_key(&mod_name) {
            continue;
        }
        let Some(mdir) = resolve_module_dir(&mod_name, roots) else {
            return Err(format!(
                "cannot find Hare module '{mod_name}' in search paths (set HAREPATH or pass -L <dir>)"
            ));
        };
        if root_ns.is_empty() && root_canon.is_some() && mdir.canonicalize().ok() == root_canon {
            let files = files_map.remove("").unwrap_or_else(|| unreachable!());
            let deps = deps_map.remove("").unwrap_or_default();
            files_map.insert(mod_name.clone(), files);
            deps_map.insert(mod_name.clone(), deps);
            root_ns = mod_name;
            continue;
        }
        let mf = collect_module_dir(&mdir, prod_tags)?;
        if mf.ha_files.is_empty() {
            return Err(format!(
                "module '{mod_name}' at '{}' contains no matching .ha files",
                mdir.display()
            ));
        }
        let mdeps = extract_imports(&mf.ha_files)?;
        if mdeps.contains(&mod_name) {
            return Err(format!(
                "circular module dependency detected involving: {mod_name}"
            ));
        }
        for d in &mdeps {
            if !files_map.contains_key(d) {
                queue.push_back(d.clone());
            }
        }
        files_map.insert(mod_name.clone(), mf);
        deps_map.insert(mod_name, mdeps);
    }

    // Kahn's topological sort (dependencies before dependents); an unnamed
    // root goes last so library and runtime `@init` arrays precede its own.
    let mut in_deg: BTreeMap<String, usize> = BTreeMap::new();
    let mut rev: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (m, ds) in &deps_map {
        if m.is_empty() {
            continue;
        }
        in_deg.insert(m.clone(), ds.len());
        for d in ds {
            rev.entry(d.clone()).or_default().push(m.clone());
        }
    }
    let mut ready: VecDeque<String> = in_deg
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(m, _)| m.clone())
        .collect();
    let mut order = Vec::with_capacity(deps_map.len());
    while let Some(m) = ready.pop_front() {
        order.push(m.clone());
        if let Some(dependents) = rev.get(&m) {
            for dep in dependents {
                let e = in_deg.get_mut(dep).unwrap();
                *e -= 1;
                if *e == 0 {
                    ready.push_back(dep.clone());
                }
            }
        }
    }
    let unnamed_root = root_ns.is_empty();
    if order.len() + usize::from(unnamed_root) != deps_map.len() {
        let mut cyc: Vec<String> = in_deg
            .into_iter()
            .filter(|(_, d)| *d > 0)
            .map(|(m, _)| m)
            .collect();
        cyc.sort();
        return Err(format!(
            "circular module dependency detected involving: {}",
            cyc.join(", ")
        ));
    }
    if unnamed_root {
        order.push(String::new());
    }
    Ok(DepGraph {
        root: root_ns,
        order,
        files: files_map,
    })
}

/// Compile one Hare module from pre-loaded sources + optional synthetic subunit
/// to an object file and return its `.td` typedefs and runtime symbol flags.
fn compile_hare_module(
    owned_sources: &[(String, String)],
    module_tds: &BTreeMap<String, String>,
    cli: &BuildCli,
    cfg: ModuleCompileCfg<'_>,
    obj_out: &Path,
) -> Result<CompiledModule, String> {
    let mut refs: Vec<(&str, &str)> = owned_sources
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();
    if let Some((name, src)) = cfg.extra_src {
        refs.push((name, src));
    }

    let mut opts = CheckOptions::new(cli.target);
    if !cfg.mod_name.is_empty() {
        opts.ns = cfg.mod_name.split("::").map(String::from).collect();
    }
    opts.is_test = cfg.is_test;
    opts.strict_const = cli.strict_const;
    opts.diag = cli.warnings.config.clone();
    opts.module_tds = module_tds.clone();
    opts.read_env_tds = false;
    opts.emit_native_init_funcs = cfg.emit_native_init;
    if cfg.rename_user_main {
        opts.main_sym = String::from("__badc_user_main");
    } else if let Some(sym) = cfg.main_sym {
        opts.main_sym = String::from(sym);
    }
    if cfg.is_root {
        opts.defines = cli.defines.clone();
    }
    let own_ns = |d: &&String| define_namespace(d) == cfg.mod_name;
    opts.defines
        .extend(cfg.defines.iter().filter(own_ns).cloned());

    let (mut hir, typedefs) =
        parse_and_check(&refs, opts).map_err(|e| hare_error_text(&e, &refs))?;
    if eprint_diagnostics(&hir.warnings).is_err() {
        let name = if cfg.mod_name.is_empty() {
            "the root module"
        } else {
            cfg.mod_name
        };
        return Err(format!("error: {name} has a diagnostic at the error level"));
    }
    if cfg.rename_user_main {
        // Rename any user-defined `main` (including explicit `@symbol("main")`)
        // so the test runner's `main` never collides with it.
        for sym in &mut hir.symbols {
            if matches!(
                sym.kind,
                SymKind::Func {
                    defined_here: true,
                    ..
                }
            ) && sym.link_name == "main"
                && sym.ident.last() != "__badc_test_main"
            {
                sym.link_name = String::from("__badc_user_main");
            }
        }
    }
    let defines_fn = |name: &str| {
        hir.symbols.iter().any(|s| {
            matches!(
                s.kind,
                SymKind::Func {
                    defined_here: true,
                    ..
                }
            ) && s.link_name == name
        })
    };
    let defines_rt: Vec<&'static str> = (badc::hare::RUNTIME_ENTRY_POINTS.iter().copied())
        .filter(|n| defines_fn(n))
        .collect();

    let program = lower_unit(&hir, cli.target).map_err(|e| hare_error_text(&e, &refs))?;
    let nopts = unit_options(
        (cli.optimize, cli.debug_info),
        (cli.verify_ssa, false),
        cfg.pic_link,
        &cli.warnings.config,
    );
    let emitted = emit_native_reporting(program, cli.target, nopts, None).map_err(|e| {
        format!(
            "codegen error in module '{}': {e}",
            if cfg.mod_name.is_empty() {
                "<root>"
            } else {
                cfg.mod_name
            }
        )
    })?;
    std::fs::write(obj_out, &emitted.image)
        .map_err(|e| format!("failed to write '{}': {e}", obj_out.display()))?;
    Ok(CompiledModule {
        typedefs,
        defines_rt,
    })
}

/// Assemble a `.s` file to a relocatable `.o` via the current `badc` binary.
fn assemble_s_file(
    badc_exe: &Path,
    target: Target,
    src: &Path,
    obj_out: &Path,
) -> Result<(), String> {
    let out = Command::new(badc_exe)
        .env(NO_HARE_DRIVER_ENV, "1")
        .args(["-q", &format!("--target={}", target.id_str()), "-c", "-o"])
        .arg(obj_out)
        .arg(src)
        .output()
        .map_err(|e| format!("failed to invoke badc assembler: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "failed to assemble '{}': {}",
            src.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

/// Synthesize a standalone Hare test runner subunit for the root module when no
/// `rt/hare.sc` test-array linker script is active.
fn build_standalone_test_harness(
    owned_sources: &[(String, String)],
    module_tds: &BTreeMap<String, String>,
    cli: &BuildCli,
    ns: &str,
) -> Result<(String, usize), String> {
    let refs: Vec<(&str, &str)> = owned_sources
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();
    let mut opts = CheckOptions::new(cli.target);
    if !ns.is_empty() {
        opts.ns = ns.split("::").map(String::from).collect();
    }
    opts.is_test = true;
    opts.strict_const = cli.strict_const;
    opts.module_tds = module_tds.clone();
    opts.read_env_tds = false;
    opts.defines = cli.defines.clone();
    opts.main_sym = String::from("__badc_user_main");
    // The module's own compile reports its diagnostics.
    opts.diag.inhibit_warnings(true);
    let (hir, _) = parse_and_check(&refs, opts).map_err(|e| hare_error_text(&e, &refs))?;

    let mut test_links: Vec<String> = Vec::new();
    for sym in &hir.symbols {
        if let SymKind::Func {
            flags,
            defined_here: true,
            ..
        } = sym.kind
            && flags.test
        {
            test_links.push(sym.link_name.clone());
        }
    }

    let mut harness = String::new();
    for (idx, link_name) in test_links.iter().enumerate() {
        let escaped = link_name.replace('\\', "\\\\").replace('"', "\\\"");
        harness.push_str(&format!(
            "@symbol(\"{escaped}\") fn __badc_test_{idx}() void;\n"
        ));
    }
    harness.push_str("export @symbol(\"main\") fn __badc_test_main() int = {\n");
    for idx in 0..test_links.len() {
        harness.push_str(&format!("    __badc_test_{idx}();\n"));
    }
    harness.push_str("    return 0;\n};\n");
    Ok((harness, test_links.len()))
}

pub(crate) fn link_with_badc(
    badc_exe: &Path,
    target: Target,
    objs: &[PathBuf],
    out_path: &Path,
    args: &[String],
) -> Result<(), String> {
    let mut cmd = Command::new(badc_exe);
    cmd.env(NO_HARE_DRIVER_ENV, "1")
        .args([&format!("--target={}", target.id_str()), "-o"])
        .arg(out_path)
        .args(objs)
        .args(args);
    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke badc linker: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "link failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

fn link_executable(
    cli: &BuildCli,
    badc_exe: &Path,
    rt: &RuntimeLink<'_>,
    objs: &[PathBuf],
    libs: &[String],
    out_path: &Path,
) -> Result<(), String> {
    if let Some(script) = rt.script {
        let mut ld_args: Vec<String> = vec![
            String::from("--gc-sections"),
            String::from("-z"),
            String::from("noexecstack"),
            String::from("-T"),
            script.to_string_lossy().into_owned(),
            String::from("-o"),
            out_path.to_string_lossy().into_owned(),
        ];
        for o in objs {
            ld_args.push(o.to_string_lossy().into_owned());
        }
        let mut groups = cli.link_args.iter();
        while let Some(arg) = groups.next() {
            match arg.strip_prefix("-Wl,") {
                Some(list) => ld_args.extend(list.split(',').map(String::from)),
                None if arg == "-Xlinker" => ld_args.extend(groups.next().cloned()),
                None => ld_args.push(arg.clone()),
            }
        }
        let rc = badc::run_ld(&ld_args);
        if rc != 0 {
            return Err(format!("badc --ld failed with exit code {rc}"));
        }
        return Ok(());
    }
    link_with_badc(badc_exe, cli.target, objs, out_path, libs)
}

fn default_out_path(root: &Path, target: Target) -> PathBuf {
    let stem: String = if root.is_file() {
        root.file_stem()
            .and_then(|s| s.to_str())
            .map(String::from)
            .unwrap_or_else(|| String::from("a.out"))
    } else {
        root.canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| String::from("a.out"))
    };
    let cand = if target.is_windows() {
        PathBuf::from(format!("{stem}.exe"))
    } else if target.is_uefi() {
        PathBuf::from(format!("{stem}.efi"))
    } else if target.is_wasm() {
        PathBuf::from(format!("{stem}.wasm"))
    } else {
        PathBuf::from(&stem)
    };
    if cand.is_dir() {
        PathBuf::from(format!("{stem}.out"))
    } else {
        cand
    }
}

pub(crate) fn make_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for seq in 0u64..10_000 {
        let cand = base.join(format!("{prefix}-{pid}-{seq}"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut b = std::fs::DirBuilder::new();
            b.mode(0o700);
            if b.create(&cand).is_ok() {
                return Ok(cand);
            }
        }
        #[cfg(not(unix))]
        {
            if std::fs::create_dir(&cand).is_ok() {
                return Ok(cand);
            }
        }
    }
    Err(String::from("failed to create temporary build directory"))
}

pub(crate) fn mark_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perm = meta.permissions();
            perm.set_mode(perm.mode() | 0o111);
            let _ = std::fs::set_permissions(path, perm);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn emit_rt_fallback(
    cli: &BuildCli,
    module_tds: &BTreeMap<String, String>,
    work_dir: &Path,
    missing: &[&str],
    pic_link: bool,
) -> Result<PathBuf, String> {
    let rt_stub = badc::hare::runtime_fallback_source(cli.target, missing, true);
    let stub_o = work_dir.join("998_rt_fallback.o");
    compile_hare_module(
        &[],
        module_tds,
        cli,
        ModuleCompileCfg {
            mod_name: "",
            is_root: false,
            is_test: false,
            emit_native_init: false,
            rename_user_main: false,
            main_sym: None,
            extra_src: Some(("<badc_rt_fallback>", &rt_stub)),
            defines: &[],
            pic_link,
        },
        &stub_o,
    )?;
    Ok(stub_o)
}

fn emit_table_test_runner(
    cli: &BuildCli,
    module_tds: &BTreeMap<String, String>,
    work_dir: &Path,
    main_sym: Option<&str>,
    pic_link: bool,
) -> Result<PathBuf, String> {
    let (start, end) = match cli.target {
        Target::MacOSAarch64 => (
            "section$start$__DATA$__hare_test",
            "section$end$__DATA$__hare_test",
        ),
        Target::PeX64(_) | Target::PeAarch64(_) => ("__start_hare_test", "__stop_hare_test"),
        _ => ("__hare_test_array_start", "__hare_test_array_end"),
    };
    let runner_src = format!(
        "type __badc_test_entry = struct {{ name: str, func: *fn() void }};\n\
@symbol(\"{start}\") const __badc_ts: [*]__badc_test_entry;\n\
@symbol(\"{end}\") const __badc_te: [*]__badc_test_entry;\n\
export fn main() void = {{\n\
    const n = ((&__badc_te: uintptr - &__badc_ts: uintptr): size) / size(__badc_test_entry);\n\
    for (let i = 0z; i < n; i += 1) {{\n\
        __badc_ts[i].func();\n\
    }};\n\
}};\n"
    );
    let runner_o = work_dir.join("999_test_runner.o");
    compile_hare_module(
        &[],
        module_tds,
        cli,
        ModuleCompileCfg {
            mod_name: "",
            is_root: false,
            is_test: false,
            emit_native_init: false,
            rename_user_main: false,
            main_sym,
            extra_src: Some(("<badc_test_runner>", &runner_src)),
            defines: &[],
            pic_link,
        },
        &runner_o,
    )?;
    Ok(runner_o)
}

pub(crate) fn run(subcmd: SubCmd, args: &[String]) -> i32 {
    let cli = match parse_build_args(subcmd, args) {
        Ok(Some(c)) => c,
        Ok(None) => return 0,
        Err(e) => {
            eprint_diagnostic(format!("badc: hare: error: {e}"));
            return 1;
        }
    };
    if cli.warnings.report().is_err() {
        return 1;
    }
    match execute(&cli) {
        Ok(code) => code,
        Err(e) => {
            eprint_diagnostic(format!("badc: hare: {e}"));
            1
        }
    }
}

fn execute(cli: &BuildCli) -> Result<i32, String> {
    let will_execute = match cli.subcmd {
        SubCmd::Build => false,
        SubCmd::Run => true,
        SubCmd::Test => cli.output.is_none(),
    };
    if will_execute && cli.target != Target::host() {
        return Err(format!(
            "cannot execute target '{}' on host '{}'; pass -o <path> or use `badc --hare build` to cross-compile",
            cli.target.id_str(),
            Target::host().id_str()
        ));
    }

    let mut gathered = gather(cli, !cli.libs.is_empty())?;
    let module_libs = gathered.graph.files.values().any(|m| !m.libs.is_empty());
    if module_libs && gathered.platform.is_some_and(|p| !p.need_libc) {
        gathered = gather(cli, true)?;
    }
    let Gathered {
        graph,
        platform,
        module_runner,
    } = gathered;
    let use_rt = platform.is_some();
    // The runtime names its linker script among its sources.
    let hare_sc = (graph.files.values())
        .find_map(|m| m.sc_files.first().cloned())
        .filter(|_| use_rt);
    if hare_sc.is_some() && platform.is_some_and(|p| p.need_libc) {
        // TODO(#3018): a -T script with INSERT augments a hosted link, as in GNU ld.
        return Err(String::from(
            "a library link: the runtime's INSERT linker script does not take part \
             in a link with the C library",
        ));
    }

    let work_dir = make_temp_dir("badc-hare-build")?;
    let res = build_and_maybe_run(
        cli,
        &graph.root,
        &graph.order,
        &graph.files,
        RuntimeLink {
            script: hare_sc.as_deref(),
            platform,
            module_runner,
        },
        &work_dir,
    );
    let _ = std::fs::remove_dir_all(&work_dir);
    res
}

/// The modules a build takes and how its runtime starts.
struct Gathered {
    graph: DepGraph,
    platform: Option<Platform>,
    module_runner: bool,
}

/// The module graph for the tags of the target, with the C library or not.
fn gather(cli: &BuildCli, libc: bool) -> Result<Gathered, String> {
    let is_test = cli.subcmd == SubCmd::Test;
    let mut root_tags = default_tags(cli, is_test, libc);
    apply_tag_mods(&mut root_tags, &cli.tag_mods)?;
    let mut prod_tags = default_tags(cli, false, libc);
    apply_tag_mods(&mut prod_tags, &cli.tag_mods)?;

    let root_files = if cli.root_path.is_file() {
        ModuleFiles {
            ha_files: vec![cli.root_path.clone()],
            ..ModuleFiles::default()
        }
    } else if cli.root_path.is_dir() {
        collect_module_dir(&cli.root_path, &root_tags)?
    } else {
        return Err(format!("path '{}' does not exist", cli.root_path.display()));
    };
    if root_files.ha_files.is_empty() {
        return Err(format!(
            "no matching .ha files found in '{}'",
            cli.root_path.display()
        ));
    }

    let search_roots = collect_search_roots(cli);
    let platform =
        platform(cli.target, libc).filter(|_| resolve_module_dir("rt", &search_roots).is_some());
    let use_rt = platform.is_some();
    // With the runtime and the `test` module at hand, a test build selects
    // every module's sources with the `test` tag, as `hare test` does: the
    // runtime's test entry then runs the `test` module's runner.
    let module_runner = is_test && use_rt && resolve_module_dir("test", &search_roots).is_some();
    let dep_tags = if module_runner {
        &root_tags
    } else {
        &prod_tags
    };

    let graph = discover_dep_graph(
        &cli.root_path,
        &cli.namespace,
        root_files,
        &search_roots,
        dep_tags,
        use_rt,
        is_test,
    )?;
    Ok(Gathered {
        graph,
        platform,
        module_runner,
    })
}

/// How the runtime takes part in a link.
struct RuntimeLink<'a> {
    /// The runtime's linker script.
    script: Option<&'a Path>,
    /// The platform of the linked runtime; None links the library's fallback.
    platform: Option<Platform>,
    /// The `test` module's runner runs the tests.
    module_runner: bool,
}

fn build_and_maybe_run(
    cli: &BuildCli,
    root: &str,
    order: &[String],
    files_map: &BTreeMap<String, ModuleFiles>,
    rt: RuntimeLink<'_>,
    work_dir: &Path,
) -> Result<i32, String> {
    let badc_exe = std::env::current_exe()
        .map_err(|e| format!("failed to locate current badc binary: {e}"))?;
    let is_test = cli.subcmd == SubCmd::Test;
    let emit_native_init = rt.platform.is_none();
    let pic_link = links_position_independent(cli.target, rt.script.is_some(), &cli.link_args);
    let libc_main = (rt.platform)
        .is_some_and(|p| p.need_libc)
        .then_some(".main");

    let mut module_tds: BTreeMap<String, String> = BTreeMap::new();
    let mut objs: Vec<PathBuf> = Vec::new();
    let mut standalone_test_count: Option<usize> = None;
    let mut defined_rt: BTreeSet<&'static str> = BTreeSet::new();

    for (idx, mod_name) in order.iter().enumerate() {
        let mf = &files_map[mod_name];
        let is_root = mod_name == root;
        let safe = if mod_name.is_empty() {
            String::from("_root")
        } else {
            mod_name.replace("::", "__")
        };
        if cli.verbose {
            eprintln!(
                "badc --hare: compiling {} ({} .ha, {} .s)",
                if is_root { "<root>" } else { mod_name },
                mf.ha_files.len(),
                mf.s_files.len()
            );
        }

        let owned_sources = read_ha_sources(&mf.ha_files)?;
        let (extra_harness, rename_user_main) = if is_root && is_test && rt.platform.is_none() {
            let (hsrc, ntests) =
                build_standalone_test_harness(&owned_sources, &module_tds, cli, mod_name)?;
            standalone_test_count = Some(ntests);
            (Some(hsrc), true)
        } else if is_root && is_test {
            (None, true)
        } else {
            (None, false)
        };

        let obj_path = work_dir.join(format!("{idx:03}_{safe}.o"));
        let cm = compile_hare_module(
            &owned_sources,
            &module_tds,
            cli,
            ModuleCompileCfg {
                mod_name,
                is_root,
                is_test: is_root && is_test,
                emit_native_init,
                rename_user_main,
                main_sym: libc_main.filter(|_| is_root),
                extra_src: extra_harness.as_deref().map(|s| ("<badc_test_harness>", s)),
                defines: &mf.defines,
                pic_link,
            },
            &obj_path,
        )?;
        defined_rt.extend(cm.defines_rt);
        objs.push(obj_path);
        if !mod_name.is_empty() {
            module_tds.insert(mod_name.clone(), cm.typedefs);
        }

        for (si, sf) in mf.s_files.iter().enumerate() {
            let ao = work_dir.join(format!("{idx:03}_{safe}_s{si}.o"));
            assemble_s_file(&badc_exe, cli.target, sf, &ao)?;
            objs.push(ao);
        }
        objs.extend(mf.o_files.iter().cloned());
    }

    let missing: Vec<&str> = (badc::hare::RUNTIME_ENTRY_POINTS.iter().copied())
        .filter(|n| !defined_rt.contains(n))
        .collect();
    if rt.platform.is_none() && !missing.is_empty() {
        objs.push(emit_rt_fallback(
            cli,
            &module_tds,
            work_dir,
            &missing,
            pic_link,
        )?);
    }

    if is_test && rt.platform.is_some() && !rt.module_runner {
        objs.push(emit_table_test_runner(
            cli,
            &module_tds,
            work_dir,
            libc_main,
            pic_link,
        )?);
    }

    let out_path = match (&cli.output, cli.subcmd) {
        (Some(p), _) => p.clone(),
        (None, SubCmd::Build) => default_out_path(&cli.root_path, cli.target),
        (None, SubCmd::Run | SubCmd::Test) => work_dir.join("hare_run_out"),
    };

    let libs: Vec<String> = (cli.libs.iter().map(|l| format!("-l{l}")))
        .chain(order.iter().flat_map(|m| files_map[m].libs.iter().cloned()))
        .chain(cli.link_args.iter().cloned())
        .collect();
    link_executable(cli, &badc_exe, &rt, &objs, &libs, &out_path)?;
    if !cli.target.is_wasm() {
        mark_executable(&out_path);
    }

    if cli.subcmd == SubCmd::Build || (cli.subcmd == SubCmd::Test && cli.output.is_some()) {
        return Ok(0);
    }

    let status = Command::new(&out_path)
        .args(&cli.run_args)
        .status()
        .map_err(|e| format!("failed to execute '{}': {e}", out_path.display()))?;
    let code = exit_status_code(status);
    if code == 0
        && let Some(n) = standalone_test_count
    {
        println!("badc --hare test: {n} test(s) passed");
    }
    Ok(code)
}
