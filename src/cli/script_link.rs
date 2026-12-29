use super::args::Cli;
use super::diag::{eprint_diagnostic, eprint_error};
use super::options::Mode;

/// One link input in command-line position: placement follows the
/// order files are loaded, so archives keep their place in the line.
pub(crate) enum LinkInputCli {
    Object(String),
    Archive { path: String, whole: bool },
    Shared(String),
}

/// Script-driven link: parse the script, read every object (pulling
/// archive members on demand, or wholly under `--whole-archive`), and
/// hand the set to the `lds_link` engine.
pub(crate) fn run_script_link(cli: &Cli, script: &std::path::Path, inputs: Vec<LinkInputCli>) {
    let shared = cli.mode == Mode::SharedLibrary;
    let fail = |msg: String| -> ! {
        eprint_diagnostic(format!("badc: {msg}"));
        std::process::exit(1);
    };
    let script_text = match std::fs::read_to_string(script) {
        Ok(t) => t,
        Err(e) => fail(format!("error: {}", badc::script_unreadable(script, &e))),
    };
    let missing = |path: &str, e: &std::io::Error| -> ! {
        fail(format!(
            "error: cannot find {path}: {}",
            badc::os_error_text(e)
        ))
    };
    let script = match badc::parse_linker_script(&script_text) {
        Ok(s) => s,
        Err(e) => fail(format!("{e}")),
    };
    // Load inputs in command-line order: input-section placement
    // follows load order, so an archive's members belong at the
    // archive's position. `--whole-archive` includes every member;
    // other members are pulled while they define a still-undefined
    // symbol, rescanning to a fixed point (group semantics), and land
    // at their archive's slot in pull order.
    enum Slot {
        Ready(Vec<badc::LdsObject>),
        Lazy {
            members: Vec<Option<Lazy>>,
            pulled: Vec<badc::LdsObject>,
        },
    }
    // A member the link may pull: the names it defines, from the symbol
    // index -- so it is read only once pulled -- or, without one, from the
    // member read up front.
    struct Lazy {
        label: String,
        bytes: Vec<u8>,
        names: Vec<String>,
        read: Option<badc::LdsObject>,
    }
    let defined_names =
        |o: &badc::LdsObject| -> Vec<String> { o.defined_globals().map(String::from).collect() };
    let read = |label: &str, bytes: Vec<u8>| match badc::parse_lds_object(label, bytes) {
        Ok(o) => o,
        Err(e) => fail(format!("{e}")),
    };
    // The members of the archive `path`; those of a thin one are in `dir`.
    let members_of = |path: &str, blob: &[u8], dir: Option<&std::path::Path>, whole: bool| {
        let ar = match badc::read_indexed_archive_at(blob, dir) {
            Ok(a) => a,
            Err(e) => fail(format!("error: {path}: {e}")),
        };
        let mut index = ar.symbols.map(Vec::into_iter);
        let mut members = Vec::new();
        for m in ar.members {
            let label = format!("{path}({})", m.name);
            let names = index.as_mut().map(|x| x.next().unwrap_or_default());
            members.push(match (whole, names) {
                (false, Some(names)) => Lazy {
                    label,
                    bytes: m.bytes,
                    names,
                    read: None,
                },
                _ => {
                    let o = read(&label, m.bytes);
                    let names = defined_names(&o);
                    Lazy {
                        label,
                        bytes: Vec::new(),
                        names,
                        read: Some(o),
                    }
                }
            });
        }
        members
    };
    let mut slots: Vec<Slot> = Vec::new();
    let mut libs: Vec<badc::SharedInput> = Vec::new();
    for input in &inputs {
        match input {
            // A shared object resolves the references it defines and is
            // recorded as a dependency (System V gABI, "Dynamic Linking").
            LinkInputCli::Shared(path) => {
                let bytes = match std::fs::read(path) {
                    Ok(b) => b,
                    Err(e) => missing(path, &e),
                };
                let name = (std::path::Path::new(path).file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                match badc::SharedInput::read(&bytes, &name, false) {
                    Ok(lib) => libs.push(lib),
                    Err(e) => fail(format!("error: {path}: {e}")),
                }
            }
            LinkInputCli::Object(path) => {
                let bytes = match std::fs::read(path) {
                    Ok(b) => b,
                    Err(e) => missing(path, &e),
                };
                match badc::parse_lds_object(path, bytes) {
                    Ok(o) => slots.push(Slot::Ready(vec![o])),
                    Err(e) => fail(format!("{e}")),
                }
            }
            LinkInputCli::Archive { path, whole } => {
                let blob = match std::fs::read(path) {
                    Ok(b) => b,
                    Err(e) => missing(path, &e),
                };
                let dir = std::path::Path::new(path).parent();
                let members = members_of(path, &blob, dir, *whole);
                if *whole {
                    slots.push(Slot::Ready(
                        members.into_iter().filter_map(|m| m.read).collect(),
                    ));
                } else {
                    slots.push(Slot::Lazy {
                        members: members.into_iter().map(Some).collect(),
                        pulled: Vec::new(),
                    });
                }
            }
        }
    }
    let mut defined: badc::hash::HashSet<String> = badc::hash::HashSet::default();
    // `-u` names a reference ahead of every input.
    let mut undefined: badc::hash::HashSet<String> = cli.link.required.iter().cloned().collect();
    let account = |o: &badc::LdsObject,
                   defined: &mut badc::hash::HashSet<String>,
                   undefined: &mut badc::hash::HashSet<String>| {
        for name in o.defined_globals() {
            undefined.remove(name);
            defined.insert(name.to_string());
        }
        for name in o.strong_undefs() {
            if !defined.contains(name) {
                undefined.insert(name.to_string());
            }
        }
    };
    for slot in &slots {
        if let Slot::Ready(objs) = slot {
            for o in objs {
                account(o, &mut defined, &mut undefined);
            }
        }
    }
    let mut has_runtime = false;
    loop {
        let mut progress = false;
        for slot in slots.iter_mut() {
            let Slot::Lazy { members, pulled } = slot else {
                continue;
            };
            for m in members.iter_mut() {
                let wanted = m
                    .as_ref()
                    .is_some_and(|l| l.names.iter().any(|n| undefined.contains(n)));
                if wanted {
                    let l = m.take().expect("wanted member is occupied");
                    let o = match l.read {
                        Some(o) => o,
                        None => match badc::parse_lds_object(&l.label, l.bytes) {
                            Ok(o) => o,
                            Err(e) => fail(format!("{e}")),
                        },
                    };
                    account(&o, &mut defined, &mut undefined);
                    pulled.push(o);
                    progress = true;
                }
            }
        }
        if progress {
            continue;
        }
        // The support functions of the compiler are the last archive.
        if undefined.is_empty() || has_runtime || !cli.target.is_corgos() {
            break;
        }
        has_runtime = true;
        let set = match badc::generate_runtime_set(cli.target, cli.front.optimize) {
            Ok(set) => set,
            Err(e) => fail(format!("{e}")),
        };
        slots.push(Slot::Lazy {
            members: members_of("<runtime>", &set, None, false)
                .into_iter()
                .map(Some)
                .collect(),
            pulled: Vec::new(),
        });
    }
    let mut inputs: Vec<badc::LdsObject> = Vec::new();
    for slot in slots {
        match slot {
            Slot::Ready(objs) => inputs.extend(objs),
            Slot::Lazy { pulled, .. } => inputs.extend(pulled),
        }
    }
    if inputs.is_empty() {
        fail("error: no input objects".to_string());
    }
    let machine = inputs[0].machine;
    let out = cli
        .output_path
        .clone()
        .unwrap_or_else(|| std::path::PathBuf::from("a.out"));
    // An image for CorgOS is a PIE, whose loader applies the relocations.
    let pie = cli.link.pie.unwrap_or(cli.target.is_corgos());
    let mut opts = badc::LdsOptions {
        emit: if shared || pie {
            badc::LdsEmit::Dyn
        } else {
            badc::LdsEmit::Exec
        },
        map: cli.link.map_path.is_some() || cli.link.print_map,
        shared,
        entry_override: cli.link.entry.clone(),
        // The defaults: 2 MiB on x86-64 -- for CorgOS a page --, 64 KiB on
        // aarch64, 4 KiB on i386; `-z max-page-size=` replaces it below.
        max_page_size: match machine {
            183 => 0x10000,
            3 => 0x1000,
            _ if cli.target.is_corgos() => 0x1000,
            _ => 0x200000,
        },
        orphan_handling: cli.link.orphan_handling,
        build_id: cli.link.build_id,
        strip_debug: cli.link.strip_debug,
        discard_locals: cli.link.discard_locals,
        discard_none: cli.link.discard_none,
        apply_dynamic_relocs: cli.link.apply_dynamic_relocs,
        emit_relocs: cli.link.emit_relocs,
        gc_sections: cli.gc_sections(),
        // The `-W` family the command line left, `-w` among them. A link
        // diagnostic has no position in a translation unit, so no pragma
        // applies.
        diag: cli.front.diag.clone(),
        fix_cortex_a53_843419: cli.link.fix_cortex_a53_843419,
        symbolic: cli.link.symbolic,
        symbolic_functions: cli.link.symbolic_functions,
        warn_execstack: cli.link.warn_execstack,
        warn_rwx_segments: cli.link.warn_rwx_segments,
        output_name: (out.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        undefined: cli.link.required.clone(),
        rpath: cli.link.rpath.clone(),
        new_dtags: true,
        shared_libs: libs,
        ..Default::default()
    };
    // `refuse_link_options` asked the same table before the link began.
    if let Err((kw, why)) = opts.take_z_keywords(&cli.link.z) {
        fail(format!("error: -z {} is not supported: {why}", kw.name()));
    }
    let res = match badc::link_with_script(&script, inputs, &opts) {
        Ok(r) => r,
        Err(e) => {
            eprint_error("badc: ", &e);
            std::process::exit(1);
        }
    };
    for w in &res.warnings {
        eprintln!("badc: {w}");
    }
    if cli.link.fatal_warnings && !res.warnings.is_empty() {
        fail("error: warnings treated as errors (--fatal-warnings)".to_string());
    }
    if let Err(e) = badc::write_output_file(&out, &res.image, true) {
        fail(format!("error: failed to write {}: {e}", out.display()));
    }
    if !cli.quiet {
        eprint_diagnostic(format!("info: wrote file {}", out.display()));
    }
    if let Some(p) = &cli.link.map_path
        && let Err(e) = std::fs::write(p, &res.map)
    {
        fail(format!("error: cannot write map file {}: {e}", p.display()));
    }
    if cli.link.print_map {
        out!("{}", res.map);
    }
}
