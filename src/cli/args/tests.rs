use super::*;

fn argv(args: &[&str]) -> Vec<String> {
    core::iter::once("badc")
        .chain(args.iter().copied())
        .map(String::from)
        .collect()
}

/// The options `args` parses to. Panics on any other outcome.
fn parse(args: &[&str]) -> Cli {
    match parse_args(argv(args)) {
        Ok(Parsed::Run(cli)) => *cli,
        other => panic!("{args:?}: expected a run, got {}", outcome(&other)),
    }
}

/// The diagnostic and the status the driver exits with for a
/// rejected command line.
fn reject(args: &[&str]) -> (String, i32) {
    match parse_args(argv(args)) {
        Err(e) => (e.message, ParseError::STATUS),
        other => panic!("{args:?}: expected a rejection, got {}", outcome(&other)),
    }
}

fn outcome(o: &Result<Parsed, ParseError>) -> String {
    match o {
        Ok(Parsed::Run(_)) => "a run".to_string(),
        Ok(Parsed::Print(_)) => "printed text".to_string(),
        Ok(Parsed::Install { .. }) => "an install".to_string(),
        Ok(Parsed::Diagnostics(_)) => "catalog text".to_string(),
        Ok(Parsed::PrintFileName(_)) => "a file name".to_string(),
        Ok(Parsed::EmitRuntimeSets(_)) => "runtime sets".to_string(),
        Ok(Parsed::VerifyRuntimeSets) => "a runtime set check".to_string(),
        Err(e) => format!("a rejection: {}", e.message),
    }
}

/// Targets every lane resolves the same way, so the checks that
/// depend on one do not follow the build host.
const X64: &str = "--target=linux-x64";
const A64: &str = "--target=linux-aarch64";

#[test]
fn output_path_takes_a_separate_operand() {
    assert_eq!(
        parse(&["-o", "out.bin", "a.c"]).output_path.unwrap(),
        PathBuf::from("out.bin")
    );
    assert_eq!(
        reject(&["-o"]),
        ("badc: error: -o requires a path argument".to_string(), 1)
    );
}

#[test]
fn compile_only_has_two_spellings() {
    assert!(parse(&["-c", "a.c"]).compile_only);
    assert!(parse(&["--compile-only", "a.c"]).compile_only);
    assert!(!parse(&["a.c"]).compile_only);
}

#[test]
fn defines_and_undefines_take_both_spellings() {
    let cli = parse(&["-DA", "-DB=2", "-D", "C=3", "-UD", "-U", "E", "a.c"]);
    assert_eq!(
        cli.front.defines,
        vec![
            ("A".to_string(), "1".to_string()),
            ("B".to_string(), "2".to_string()),
            ("C".to_string(), "3".to_string()),
        ]
    );
    assert_eq!(cli.front.undefines, vec!["D".to_string(), "E".to_string()]);
    assert_eq!(
        reject(&["-D"]),
        ("badc: error: -D requires NAME[=VALUE]".to_string(), 1)
    );
    assert_eq!(
        reject(&["-U"]),
        ("badc: error: -U requires a NAME".to_string(), 1)
    );
}

/// The driver's `-S` compiles as `-c` does and writes the listing; ld's
/// `-S` is reached through `-Wl,` or `--strip-debug`.
#[test]
fn driver_dash_s_lists_and_ld_dash_s_strips_debug() {
    let cli = parse(&["-S", "a.c"]);
    assert!(cli.assembly && cli.compile_only && !cli.link.strip_debug);
    assert!(parse(&["-Wl,-S", "a.o"]).link.strip_debug);
    assert!(parse(&["--strip-debug", "a.o"]).link.strip_debug);
}

/// The inline model follows the edition: GNU89's before C99, 6.7.4's from
/// C99 on, unless `-fgnu89-inline` or `-fno-gnu89-inline` names one.
#[test]
fn the_edition_picks_the_inline_model() {
    let gnu89 = |args: &[&str]| parse(args).front.compile_options("a.c").gnu89_inline;
    for std in ["-std=gnu89", "-std=c90", "-std=iso9899:199409"] {
        assert!(gnu89(&[std, "a.c"]), "{std}");
        assert!(!gnu89(&[std, "-fno-gnu89-inline", "a.c"]), "{std}");
    }
    for std in ["-std=gnu99", "-std=c17", "-std=c23"] {
        assert!(!gnu89(&[std, "a.c"]), "{std}");
        assert!(gnu89(&[std, "-fgnu89-inline", "a.c"]), "{std}");
    }
    assert!(!gnu89(&["a.c"]));
}

/// A `--jit` / `--interp` program takes everything after its input, as
/// `tcc -run` does, and `--` ends badc's arguments; with no input
/// before it, the first argument after `--` is the input.
#[test]
fn a_run_takes_the_arguments_after_its_input() {
    let cli = parse(&["--interp", "-O", "p.c", "-v", "q.c", "--", "-x"]);
    assert_eq!(cli.positional[1..], ["p.c", "-v", "q.c", "--", "-x"]);
    assert_eq!(cli.program_args_from, Some(2));
    let cli = parse(&["--interp", "p.c", "--", "-v"]);
    assert_eq!(cli.positional[1..], ["p.c", "-v"]);
    assert_eq!(cli.program_args_from, Some(2));
    let cli = parse(&["--interp", "--", "p.c", "-o", "x"]);
    assert_eq!(cli.positional[1..], ["p.c", "-o", "x"]);
    assert_eq!(cli.program_args_from, Some(2));
    assert_eq!(parse(&["--interp", "p.c"]).program_args_from, None);
    let cli = parse(&["--jit", "p.c", "h.o", "libl.a", "x.o.txt", "h.o"]);
    assert_eq!(
        cli.positional[1..],
        ["p.c", "h.o", "libl.a", "x.o.txt", "h.o"]
    );
    assert_eq!(cli.program_args_from, Some(4));
    let cli = parse(&["--interp", "p.c", "h.o"]);
    assert_eq!(cli.program_args_from, Some(2));
    let (message, _) = reject(&["a.c", "--", "-x"]);
    assert!(message.contains("`--` passes arguments"), "{message}");
}

#[test]
fn include_paths_keep_the_two_scopes_apart() {
    let cli = parse(&[
        "-Iinc",
        "-I",
        "inc2",
        "-iquoteq",
        "-iquote",
        "q2",
        "-isystems",
        "-isystem",
        "s2",
        "a.c",
    ]);
    assert_eq!(
        cli.front.isystem_paths,
        vec!["s".to_string(), "s2".to_string()]
    );
    assert_eq!(
        cli.front.include_paths,
        vec!["inc".to_string(), "inc2".to_string()]
    );
    assert_eq!(
        cli.front.quote_include_paths,
        vec!["q".to_string(), "q2".to_string()]
    );
    assert_eq!(
        reject(&["-I"]),
        ("badc: error: -I requires a path argument".to_string(), 1)
    );
    assert_eq!(
        reject(&["-iquote"]),
        (
            "badc: error: -iquote requires a path argument".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["-isystem"]),
        (
            "badc: error: -isystem requires a path argument".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["-include"]),
        (
            "badc: error: -include requires a header name".to_string(),
            1
        )
    );
}

fn lib(name: &str) -> LinkMarker {
    let (name, is_weak) = (name.to_string(), false);
    LinkMarker::Lib { name, is_weak }
}

/// ld64's options for libraries that may be missing when the program starts
/// keep their place among the inputs; a link of another format refuses them, as
/// it refuses `-ObjC`.
#[test]
fn weak_libraries_and_objc_are_for_mach_o_images() {
    let options = "-weak-lx,-weak_library,dir/liby.dylib,-weak_framework,Z,-framework,W";
    let options = format!("-Wl,{options}");
    let cli = parse(&["--target=macos-aarch64", "a.c", &options]);
    let named = |name: &str, is_weak| LinkMarker::Framework {
        name: name.to_string(),
        is_weak,
    };
    let x = LinkMarker::Lib {
        name: "x".to_string(),
        is_weak: true,
    };
    let y = LinkMarker::WeakPath("dir/liby.dylib".to_string());
    assert_eq!(
        cli.link.markers,
        [x, y, named("Z", true), named("W", false)].map(|m| (2, m))
    );
    let elf = parse(&[X64, "a.c", "-Wl,-weak-lx"]);
    let refusal = elf.link_refusal(false);
    assert!(refusal.is_some_and(|(what, _)| what.contains("-weak-l")));
    // The compiler's option of this name is another one.
    assert!(
        parse(&["--target=macos-aarch64", "a.c", "-Wl,-ObjC"])
            .link
            .objc_members
    );
    assert!(reject(&["a.c", "-ObjC"]).0.contains("-ObjC"));
    let elf = parse(&[X64, "a.c", "-Wl,-ObjC"]);
    assert!(
        elf.link_refusal(false)
            .is_some_and(|(what, _)| what == "-ObjC")
    );
    let missing = "badc: error: -weak_framework requires a framework name";
    assert_eq!(reject(&["a.c", "-Wl,-weak_framework"]).0, missing);
}

#[test]
fn libraries_take_both_spellings() {
    let cli = parse(&["-Ldir", "-L", "dir2", "-lm", "-l", "c", "a.c"]);
    assert_eq!(
        cli.link.library_paths,
        vec!["dir".to_string(), "dir2".to_string()]
    );
    assert_eq!(cli.link.markers, [(1, lib("m")), (1, lib("c"))]);
    assert_eq!(
        reject(&["-L"]),
        ("badc: error: -L requires a directory".to_string(), 1)
    );
    assert_eq!(
        reject(&["-l"]),
        ("badc: error: -l requires a library name".to_string(), 1)
    );
}

#[test]
fn every_optimization_level_selects_the_one_optimizer() {
    for flag in [
        "-O",
        "-O1",
        "-O2",
        "-O3",
        "-Os",
        "-Oz",
        "-Ofast",
        "-Og",
        "--optimize",
    ] {
        assert!(parse(&[flag, "a.c"]).front.optimize, "{flag}");
    }
    assert!(!parse(&["-O2", "-O0", "a.c"]).front.optimize);
    assert!(parse(&["-O0", "-O2", "a.c"]).front.optimize);
}

/// Whether `--zig-mode=<mode>`, with the `-O` options `extra`, selects the optimizer.
#[cfg(feature = "zig")]
fn zig_mode_optimizes(mode: &str, extra: &[&str]) -> bool {
    let flag = format!("--zig-mode={mode}");
    parse(&[&[flag.as_str()][..], extra, &["a.zig"]].concat())
        .front
        .optimize
}

#[cfg(feature = "zig")]
#[test]
fn the_zig_debug_mode_leaves_the_optimizer_off() {
    assert!(!zig_mode_optimizes("debug", &[]));
    assert!(zig_mode_optimizes("debug", &["-O"]));
}

#[cfg(feature = "zig")]
#[test]
fn the_zig_release_safe_mode_selects_the_optimizer() {
    assert!(zig_mode_optimizes("release-safe", &[]));
}

#[cfg(feature = "zig")]
#[test]
fn the_zig_release_fast_mode_selects_the_optimizer() {
    assert!(zig_mode_optimizes("release-fast", &[]));
}

#[cfg(feature = "zig")]
#[test]
fn the_zig_release_small_mode_selects_the_optimizer() {
    assert!(zig_mode_optimizes("release-small", &[]));
}

/// An `-O0` on the command line, before or after the mode, keeps the
/// optimizer off under a release mode.
#[cfg(feature = "zig")]
#[test]
fn an_explicit_o0_overrides_a_zig_release_mode() {
    assert!(!zig_mode_optimizes("release-fast", &["-O0"]));
    assert!(
        !parse(&["-O0", "--zig-mode=release-small", "a.zig"])
            .front
            .optimize
    );
}

#[test]
fn debug_info_is_last_flag_wins() {
    assert!(parse(&["-g", "a.c"]).codegen.emit_debug_info);
    assert!(parse(&["--debug", "a.c"]).codegen.emit_debug_info);
    assert!(!parse(&["-g", "-g0", "a.c"]).codegen.emit_debug_info);
    assert!(parse(&["-g0", "-g", "a.c"]).codegen.emit_debug_info);
}

/// Every level above 0 selects the one amount of detail badc emits,
/// and every `-gdwarf` spelling that names a version badc writes is
/// silent. `-gdwarf` names no version, so a version named earlier on
/// the line stands.
#[test]
fn the_debug_family_selects_debug_info_without_a_report() {
    for flag in ["-g1", "-g2", "-g3", "-ggdb", "-ggdb1", "-ggdb3", "-gdwarf"] {
        let cli = parse(&[flag, "a.c"]);
        assert!(cli.codegen.emit_debug_info, "{flag}");
        assert!(cli.diagnostics.is_empty(), "{flag}: {:?}", cli.diagnostics);
    }
    for flag in ["-g0", "-ggdb0"] {
        assert!(!parse(&[flag, "a.c"]).codegen.emit_debug_info, "{flag}");
    }
    // The format and the construct set badc already produces, and
    // neither turns debug information on by itself.
    for flag in ["-gdwarf32", "-gstrict-dwarf", "-gno-strict-dwarf"] {
        let cli = parse(&["-g", flag, "a.c"]);
        assert!(cli.codegen.emit_debug_info, "{flag}");
        assert!(cli.diagnostics.is_empty(), "{flag}: {:?}", cli.diagnostics);
        assert!(!parse(&[flag, "a.c"]).codegen.emit_debug_info, "{flag}");
    }
}

/// A version badc does not write is accepted; the report names what
/// is emitted instead so the object is not taken for what was asked.
#[test]
fn a_dwarf_version_badc_does_not_emit_is_accepted_and_reported() {
    for flag in ["-gdwarf-2", "-gdwarf-3", "-gdwarf-5"] {
        let cli = parse(&[flag, "a.c"]);
        assert!(cli.codegen.emit_debug_info, "{flag}");
        assert_eq!(cli.diagnostics.len(), 1, "{flag}: {:?}", cli.diagnostics);
        assert!(
            cli.diagnostics[0].contains(&format!("`{flag}` asks for DWARF version"))
                && cli.diagnostics[0].ends_with("[B7011] [-Wdwarf-output]"),
            "{flag}: {:?}",
            cli.diagnostics
        );
    }
    // Last spelling wins, and a line that writes no DWARF reports
    // nothing.
    assert!(
        parse(&["-gdwarf-5", "-gdwarf-4", "a.c"])
            .diagnostics
            .is_empty()
    );
    assert_eq!(
        parse(&["-gdwarf-4", "-gdwarf-5", "a.c"]).diagnostics.len(),
        1
    );
    assert!(parse(&["-gdwarf-5", "-g0", "a.c"]).diagnostics.is_empty());
    // A mode that writes no object or image writes no DWARF either.
    for mode in ["-E", "--jit", "--interp", "--dump-native-link"] {
        assert!(
            parse(&[mode, "-gdwarf-5", "a.c"]).diagnostics.is_empty(),
            "{mode}"
        );
    }
    assert_eq!(parse(&["-g", "-gdwarf64", "a.c"]).diagnostics.len(), 1);
    assert!(parse(&["-gdwarf64", "a.c"]).diagnostics.is_empty());
}

/// The report is a catalog row, so the `-W` family reaches it
/// wherever on the line it is written.
#[test]
fn the_dwarf_report_follows_the_w_family() {
    for args in [
        &["-gdwarf-5", "-Wno-dwarf-output", "a.c"][..],
        &["-Wno-dwarf-output", "-gdwarf-5", "a.c"],
        &["-w", "-gdwarf-5", "a.c"],
    ] {
        assert!(parse(args).diagnostics.is_empty(), "{args:?}");
    }
    for args in [
        &["-gdwarf-5", "-Werror", "a.c"][..],
        &["-Werror", "-gdwarf-5", "a.c"],
        &["-Werror=dwarf-output", "-gdwarf-5", "a.c"],
    ] {
        let (message, status) = reject(args);
        assert_eq!(status, 1, "{args:?}");
        assert!(
            message.contains("error: `-gdwarf-5` asks for DWARF version 5")
                && message.ends_with("badc: error: warnings treated as errors"),
            "{args:?}: {message}"
        );
    }
}

/// gcc options badc takes without a setting of its own: a request its
/// output satisfies is silent, an optimization it does not follow is
/// `ignored-optimization-argument`, and instrumentation it does not emit
/// is `unsupported-option`, an error `-Wno-error=` lowers.
/// gcc's diagnostic-presentation options are taken: the layout ones
/// change nothing, a format other than text is refused, and the color
/// one decides whether diagnostics are colored.
#[test]
fn diagnostic_presentation_options_are_taken() {
    for flag in [
        "-fdiagnostics-show-context=2",
        "-fmessage-length=0",
        "-fdiagnostics-show-option",
        "-fno-diagnostics-show-caret",
        "-fdiagnostics-format=text",
        "-fdiagnostics-urls=never",
    ] {
        assert!(
            parse(&["-Wall", flag, "-c", "a.c"]).diagnostics.is_empty(),
            "{flag}"
        );
    }
    let (message, status) = reject(&["-fdiagnostics-format=json", "-c", "a.c"]);
    assert!(
        status == 1 && message.contains("[-Wunsupported-option]"),
        "{message}"
    );
    let (message, _) = reject(&["-fdiagnostics-color=maybe", "-c", "a.c"]);
    assert!(
        message.contains("takes `always`, `never` or `auto`"),
        "{message}"
    );
    assert_eq!(
        parse(&["-fdiagnostics-color", "-c", "a.c"]).color,
        Some(true)
    );
    assert_eq!(
        parse(&["-fno-diagnostics-color", "-c", "a.c"]).color,
        Some(false)
    );
    assert_eq!(
        parse(&["-fdiagnostics-color=auto", "-c", "a.c"]).color,
        None
    );
    // The line's own warnings follow its choice, wherever it stands.
    let warning = |choice| parse(&["-fno-reorder-blocks", choice, "-c", "a.c"]).diagnostics;
    assert!(warning("-fdiagnostics-color=always")[0].contains("\u{1b}["));
    assert!(!warning("-fdiagnostics-color=never")[0].contains("\u{1b}["));
}

#[test]
fn gcc_options_badc_does_not_follow_are_reported_by_kind() {
    for flag in [
        "-fno-common",
        "-fno-delete-null-pointer-checks",
        "-fno-gcse",
        "-fno-tree-loop-im",
        "-falign-jumps=1",
        "-falign-loops=0",
        "-fno-var-tracking",
        "--param=asan-stack=1",
        "-fno-sanitize=kernel-address",
        "-fsanitize-trap=thread",
    ] {
        assert!(parse(&[flag, "-c", "a.c"]).diagnostics.is_empty(), "{flag}");
    }
    let warned = parse(&["-fno-reorder-blocks", "-falign-loops=32", "-c", "a.c"]).diagnostics;
    assert!(
        warned.len() == 2
            && (warned.iter()).all(|d| d.contains("[-Wignored-optimization-argument]")),
        "{warned:?}"
    );
    for flag in [
        "-fprofile-arcs",
        "-fsanitize-coverage=trace-pc",
        "-fsanitize=kernel-address",
        "-fzero-call-used-regs=all",
    ] {
        let (message, status) = reject(&[flag, "-c", "a.c"]);
        assert!(
            status == 1 && message.contains("[-Wunsupported-option]"),
            "{flag}: {message}"
        );
        let lowered = parse(&[
            "-Werror",
            flag,
            "-Wno-error=unsupported-option",
            "-c",
            "a.c",
        ]);
        assert!(
            lowered.diagnostics[0].contains("warning: `"),
            "{flag}: {:?}",
            lowered.diagnostics
        );
    }
    let (message, _) = reject(&["-fsanitize=kernel-adress", "-c", "a.c"]);
    assert!(
        message.contains("`kernel-adress` is neither a check nor a group"),
        "{message}"
    );
    assert!(
        reject(&["-falign-jumps=x", "-c", "a.c"])
            .0
            .contains("takes an alignment")
    );
}

/// The register-file options the kernel orders after `-mno-sse` ask for
/// what it already withholds; before it they are refused. Under `-m16` /
/// `-m32`, which only assemble, the C options select nothing; on x86-64
/// a stack boundary below the psABI's is not applied.
#[test]
fn x86_register_file_and_convention_options() {
    let line = [
        X64,
        "-mno-sse",
        "-mno-mmx",
        "-mno-sse2",
        "-mno-3dnow",
        "-mno-avx",
        "-mno-80387",
        "-mno-fp-ret-in-387",
        "-mhard-float",
        "-c",
        "a.c",
    ];
    assert!(parse(&line).diagnostics.is_empty());
    let (message, _) = reject(&[X64, "-mno-80387", "-mno-sse", "-c", "a.c"]);
    assert!(
        message.contains("`-mno-80387` needs `-mno-sse` before it"),
        "{message}"
    );
    let asm = [
        X64,
        "-m32",
        "-march=i386",
        "-mregparm=3",
        "-mpreferred-stack-boundary=2",
        "-c",
        "a.S",
    ];
    assert!(parse(&asm).diagnostics.is_empty());
    let (message, _) = reject(&[X64, "-mpreferred-stack-boundary=3", "-c", "a.c"]);
    assert!(
        message.contains("16-byte stack alignment on entry"),
        "{message}"
    );
    assert!(
        parse(&[X64, "-mpreferred-stack-boundary=4", "-c", "a.c"])
            .diagnostics
            .is_empty()
    );
    let (message, _) = reject(&[X64, "-mregparm=3", "-c", "a.c"]);
    assert!(message.contains("an i386 convention"), "{message}");
    let warned = parse(&[X64, "-mskip-rax-setup", "-c", "a.c"]).diagnostics;
    assert!(
        warned[0].contains("[-Wignored-optimization-argument]"),
        "{warned:?}"
    );
    for flag in ["-mskip-rax-setup", "-mregparm=3", "-mno-80387"] {
        let (message, _) = reject(&[A64, flag, "-c", "a.c"]);
        assert!(
            message.contains(&format!("`{flag}` is an x86 option")),
            "{message}"
        );
    }
    for flag in ["-mlittle-endian", "-mabi=lp64"] {
        assert!(
            parse(&[A64, flag, "-c", "a.c"]).diagnostics.is_empty(),
            "{flag}"
        );
        assert!(
            reject(&[X64, flag, "-c", "a.c"])
                .0
                .contains("is an AArch64 option"),
            "{flag}"
        );
    }
}

/// A spelling that names no request is refused.
/// The `-g` spellings badc does not implement stay unknown options:
/// each changes the file set or the section contents, so accepting
/// one would produce output the caller did not ask for.
#[test]
fn a_debug_spelling_that_names_no_request_is_rejected() {
    for (flag, message) in [
        (
            "-gdwarf-1",
            "badc: error: dwarf version 1 is not supported (supported: 2 .. 5)",
        ),
        (
            "-gdwarf-6",
            "badc: error: dwarf version 6 is not supported (supported: 2 .. 5)",
        ),
        // Leading zeros are digits; the message names the number they
        // spell.
        (
            "-gdwarf-006",
            "badc: error: dwarf version 6 is not supported (supported: 2 .. 5)",
        ),
        ("-gdwarf-", "badc: error: missing argument to `-gdwarf-`"),
        (
            "-gdwarf-4x",
            "badc: error: argument to `-gdwarf-` should be a non-negative integer",
        ),
        (
            "-gdwarf-aranges",
            "badc: error: argument to `-gdwarf-` should be a non-negative integer",
        ),
        (
            "-g4",
            "badc: error: debug output level `4` is too high (0 .. 3)",
        ),
        (
            "-ggdb9",
            "badc: error: debug output level `9` is too high (0 .. 3)",
        ),
        (
            "-gsplit-dwarf",
            "badc: error: unknown option `-gsplit-dwarf`",
        ),
        ("-gz", "badc: error: unknown option `-gz`"),
        ("-gdwarfx", "badc: error: unknown option `-gdwarfx`"),
    ] {
        assert_eq!(reject(&[flag, "a.c"]), (message.to_string(), 1), "{flag}");
    }
}

#[test]
fn target_selects_the_image_format() {
    assert_eq!(parse(&[X64, "a.c"]).target, Target::LinuxX64);
    assert_eq!(parse(&[A64, "a.c"]).target, Target::LinuxAarch64);
    assert_eq!(
        parse(&["--target=windows-x64", "a.c"]).target,
        Target::WindowsX64
    );
    assert!(reject(&["--target=nope", "a.c"]).0.contains("nope"));
}

/// `--jit` runs what it lowers in this process, so it takes only the
/// target this host runs; another OS on the same architecture is
/// another calling convention, data model and C library. `--interp`
/// takes every target.
#[test]
fn jit_takes_only_the_target_this_host_runs() {
    for target in Target::ALL {
        let spec = format!("--target={}", target.id_str());
        if Target::native_host() == Some(target) {
            assert_eq!(parse(&["--jit", &spec, "a.c"]).target, target);
        } else {
            let (message, _) = reject(&["--jit", &spec, "a.c"]);
            assert!(
                message.contains("`--jit` runs the program in this process")
                    && message.contains(&spec),
                "{spec}: {message}"
            );
        }
        assert_eq!(parse(&["--interp", &spec, "a.c"]).target, target);
    }
    if Target::native_host().is_some() {
        assert_eq!(parse(&["--jit", "a.c"]).mode, Mode::Jit);
    }
}

/// The catalog text `args` prints. Panics on any other outcome.
fn catalog(args: &[&str]) -> String {
    match parse_args(argv(args)) {
        Ok(Parsed::Diagnostics(text)) => text,
        other => panic!("{args:?}: expected catalog text, got {}", outcome(&other)),
    }
}

#[test]
fn list_diagnostics_prints_every_row() {
    let text = catalog(&["--list-diagnostics"]);
    assert_eq!(text.lines().count(), badc::diag::rows().count() + 1);
    assert!(text.contains("B7001  unknown-argument"));
}

#[test]
fn explain_takes_a_name_an_alias_or_a_code() {
    for selector in ["unknown-argument", "D9002", "B7001"] {
        let text = catalog(&["--explain", selector]);
        assert!(text.starts_with("B7001 unknown-argument\n"), "{selector}");
    }
    assert!(catalog(&["--explain=B7001"]).starts_with("B7001 unknown-argument\n"));
}

/// The error for an option of rustc names the one of badc.
#[cfg(feature = "rust")]
#[test]
fn options_of_rustc_get_a_hint() {
    let hint = |args: &[&str]| {
        let (message, _) = reject(args);
        let hint = message.split_once("; rustc's option is ");
        hint.map(|(_, hint)| String::from(hint))
    };
    let cases: &[(&[&str], &str)] = &[
        (&["-C", "opt-level=3", "a.rs"], "`-O`"),
        (&["-Copt-level=0", "a.rs"], "`-O0`"),
        (&["--codegen=debuginfo=2", "a.rs"], "`-g`"),
        (
            &["--codegen", "panic=abort", "a.rs"],
            "`--rust-panic=abort`",
        ),
        (&["--test", "a.rs"], "`--rust-test`"),
        (&["-V"], "`--version`"),
    ];
    for (args, want) in cases {
        assert_eq!(hint(args), Some(format!("{want} here")), "{args:?}");
    }
    assert_eq!(hint(&["-C", "lto", "a.rs"]), None);
    assert_eq!(hint(&["--no-such-option", "a.rs"]), None);
}

#[test]
fn an_unknown_diagnostic_selector_is_refused() {
    assert_eq!(
        reject(&["--explain", "no-such-thing"]),
        (
            "badc: error: unknown diagnostic `no-such-thing`".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["--explain"]),
        (
            "badc: error: --explain requires a diagnostic name, alias or `B` code".to_string(),
            1
        )
    );
}

/// The level `sel` reports at after `args`.
fn level(args: &[&str], sel: &str) -> badc::diag::Level {
    let code = badc::diag::Code::from_selector(sel).expect("a catalog row");
    parse(args).front.diag.level(code)
}

#[test]
fn vla_larger_than_takes_a_byte_size_and_keeps_the_w_grammar() {
    use badc::diag::Level;
    let bound = |args: &[&str]| parse(args).front.vla_larger_than;
    assert_eq!(bound(&["a.c"]), None);
    assert_eq!(bound(&["-Wvla-larger-than=1", "a.c"]), Some(1));
    assert_eq!(bound(&["-Wvla-larger-than=4KiB", "a.c"]), Some(4096));
    let sel = "vla-larger-than";
    assert_eq!(level(&["a.c"], sel), Level::Ignore);
    assert_eq!(level(&["-Wvla-larger-than=1", "a.c"], sel), Level::Warning);
    assert_eq!(
        level(&["-Wvla-larger-than=1", "-Wno-vla-larger-than", "a.c"], sel),
        Level::Ignore
    );
    assert_eq!(
        level(
            &["-Wvla-larger-than=1", "-Werror=vla-larger-than=", "a.c"],
            sel
        ),
        Level::Error
    );
}

#[test]
fn frame_larger_than_takes_a_byte_size_and_keeps_the_w_grammar() {
    use badc::diag::Level;
    let bound = |args: &[&str]| parse(args).codegen.frame_larger_than;
    assert_eq!(bound(&["a.c"]), None);
    assert_eq!(bound(&["-Wframe-larger-than=2048", "a.c"]), Some(2048));
    assert_eq!(bound(&["-Wframe-larger-than=0", "a.c"]), Some(0));
    assert_eq!(bound(&["-Wframe-larger-than=4KiB", "a.c"]), Some(4096));
    assert_eq!(bound(&["-Wframe-larger-than=1kB", "a.c"]), Some(1000));
    assert_eq!(bound(&["-Wframe-larger-than=2MiB", "a.c"]), Some(2 << 20));
    let sel = "frame-larger-than";
    assert_eq!(
        level(&["-Wframe-larger-than=2048", "a.c"], sel),
        Level::Warning
    );
    assert_eq!(
        level(
            &["-Wframe-larger-than=2048", "-Wno-frame-larger-than", "a.c"],
            sel
        ),
        Level::Ignore
    );
    assert_eq!(
        level(
            &["-Wno-frame-larger-than", "-Wframe-larger-than=2048", "a.c"],
            sel
        ),
        Level::Warning
    );
    assert_eq!(
        level(
            &[
                "-Werror=frame-larger-than",
                "-Wframe-larger-than=2048",
                "a.c"
            ],
            sel
        ),
        Level::Error
    );
    assert_eq!(
        level(&["-Werror", "-Wframe-larger-than=2048", "a.c"], sel),
        Level::Error
    );
    // The selector spelled with the `=` the option carries names the row too.
    assert_eq!(
        level(&["-Wno-frame-larger-than=", "a.c"], sel),
        Level::Ignore
    );
    for arg in [
        "-Wframe-larger-than",
        "-Wframe-larger-than=",
        "-Wframe-larger-than=big",
        "-Wframe-larger-than=2048x",
        "-Wframe-larger-than=99999999999999999999",
    ] {
        let (message, status) = reject(&[arg, "a.c"]);
        assert!(message.contains("takes a byte size"), "{arg}: {message}");
        assert_eq!(status, ParseError::STATUS, "{arg}");
    }
}

#[test]
fn a_selector_names_one_row_by_name_alias_or_code() {
    use badc::diag::Level;
    // `attributes` carries the gcc alias `ignored-attributes` and the
    // code B2008; all three spellings reach the same row.
    for sel in ["attributes", "ignored-attributes", "B2008"] {
        assert_eq!(
            level(&[&format!("-Wno-{sel}"), "a.c"], "attributes"),
            Level::Ignore,
            "-Wno-{sel}"
        );
    }
}

#[test]
fn the_warning_options_set_the_level_they_name() {
    use badc::diag::Level;
    // A row a group turns on is off until the group is asked for.
    assert_eq!(level(&["a.c"], "unused-variable"), Level::Ignore);
    assert_eq!(level(&["-Wall", "a.c"], "unused-variable"), Level::Warning);
    assert_eq!(level(&["-Wextra", "a.c"], "unused-variable"), Level::Ignore);
    assert_eq!(
        level(&["-Wextra", "a.c"], "unused-parameter"),
        Level::Warning
    );
    assert_eq!(
        level(&["-Wunused-variable", "a.c"], "unused-variable"),
        Level::Warning
    );
    // Options apply in the order written, so a later one wins.
    assert_eq!(
        level(&["-Wall", "-Wno-unused-variable", "a.c"], "unused-variable"),
        Level::Ignore
    );
    assert_eq!(
        level(&["-Wno-all", "-Wall", "a.c"], "return-type"),
        Level::Warning
    );
    // `-w` silences what is on; `-Werror` raises it.
    assert_eq!(level(&["a.c"], "pointer-sign"), Level::Warning);
    assert_eq!(level(&["-w", "a.c"], "pointer-sign"), Level::Ignore);
    assert_eq!(level(&["-Werror", "a.c"], "pointer-sign"), Level::Error);
    assert_eq!(
        level(&["-Werror", "-Wno-error", "a.c"], "pointer-sign"),
        Level::Warning
    );
    // `-Werror=<sel>` enables the row as well as raising it; the
    // `-Wno-error=` form puts one row back while `-Werror` stands.
    assert_eq!(
        level(&["-Werror=unused-variable", "a.c"], "unused-variable"),
        Level::Error
    );
    let one_back = ["-Werror", "-Wno-error=pointer-sign", "a.c"];
    assert_eq!(level(&one_back, "pointer-sign"), Level::Warning);
}

/// A row that is an error by default, as `-Wint-conversion` is, under
/// each option combination, with the level gcc 16 gives it.
#[test]
fn a_default_error_follows_gccs_options() {
    use badc::diag::Level::{Error, Ignore, Warning};
    #[rustfmt::skip]
        let cases = [
            (&[][..], Error),
            (&["-Wno-error=int-conversion"], Warning),
            (&["-Wno-int-conversion"], Ignore),
            (&["-Wno-error"], Error),
            (&["-w"], Error),
            (&["-fpermissive"], Warning),
            (&["-fpermissive", "-fno-permissive"], Error),
            (&["-fpermissive", "-Wint-conversion"], Warning),
            (&["-fpermissive", "-Werror"], Error),
            (&["-fpermissive", "-Werror=int-conversion"], Error),
            (&["-fpermissive", "-w"], Ignore),
            (&["-Werror", "-Wno-error=int-conversion"], Warning),
            (&["-Wno-error=int-conversion", "-Werror"], Warning),
            (&["-Wno-error=int-conversion", "-Werror=int-conversion"], Error),
            (&["-Werror=int-conversion", "-Wno-error=int-conversion"], Warning),
            (&["-Wno-error=int-conversion", "-Wint-conversion"], Warning),
            (&["-Wno-int-conversion", "-Wint-conversion"], Error),
            (&["-Wno-int-conversion", "-Werror"], Ignore),
            (&["-Wno-error=int-conversion", "-w"], Ignore),
            (&["-Wall", "-Wextra", "-Wpedantic"], Error),
            (&["-pedantic-errors"], Error),
            (&["-Wno-error=int-conversion", "-pedantic-errors"], Warning),
        ];
    for (args, want) in cases {
        let args = [args, &["a.c"]].concat();
        assert_eq!(level(&args, "int-conversion"), want, "{args:?}");
    }
    for row in [
        "implicit-int",
        "return-mismatch",
        "incompatible-pointer-types",
    ] {
        assert_eq!(level(&["-fpermissive", "a.c"], row), Warning, "{row}");
        let (off, on) = (format!("-Wno-{row}"), format!("-W{row}"));
        assert_eq!(level(&[off.as_str(), on.as_str(), "a.c"], row), Error);
    }
}

/// cl compiles each row gcc 14's `-fpermissive` lowers with a warning, or
/// none, so `--msvc` reports them as warnings; `-fno-permissive` and
/// `-Werror=<sel>` make them errors again, before or after it.
#[test]
fn msvc_takes_cls_levels_for_the_permissive_rows() {
    use badc::diag::Level::{Error, Warning};
    const WIN: &str = "--target=windows-x64";
    for row in [
        "int-conversion",
        "implicit-int",
        "return-mismatch",
        "incompatible-pointer-types",
    ] {
        let error = format!("-Werror={row}");
        assert_eq!(level(&[WIN, "a.c"], row), Error, "{row}");
        assert_eq!(level(&[WIN, "--msvc", "a.c"], row), Warning, "{row}");
        for args in [
            [WIN, "--msvc", "-fno-permissive", "a.c"],
            [WIN, "-fno-permissive", "--msvc", "a.c"],
            [WIN, "--msvc", error.as_str(), "a.c"],
        ] {
            assert_eq!(level(&args, row), Error, "{args:?}");
        }
    }
}

#[test]
fn an_unknown_warning_selector_is_refused() {
    // A name no compiler defines is refused, except in `-Wno-`, which
    // asks for nothing badc reports.
    for arg in [
        "-Wsuch-warning",
        "-Werror=such-warning",
        "-Wno-error=such-warning",
    ] {
        assert_eq!(
            reject(&[arg, "a.c"]),
            (format!("badc: error: unknown warning option `{arg}`"), 1),
        );
    }
    let cli = parse(&["-Wno-such-warning", "a.c"]);
    assert!(cli.diagnostics.is_empty(), "{:?}", cli.diagnostics);
}

/// A warning another compiler defines and badc does not implement is taken:
/// turned on, it reports that it has no effect, under the `-W` grammar
/// of its row; turned off, it already holds.
#[test]
fn a_warning_badc_does_not_implement_is_taken_and_reported() {
    let reported = |args: &[&str]| parse(args).diagnostics;
    for arg in ["-Wshadow", "-Werror=cast-align", "-Wimplicit-fallthrough=3"] {
        let lines = reported(&[arg, "a.c"]);
        assert_eq!(lines.len(), 1, "{arg}: {lines:?}");
        assert!(
            lines[0].contains(&format!("`{arg}` names a gcc or clang warning"))
                && lines[0].ends_with("[B7012] [-Wunimplemented-warning-option]"),
            "{arg}: {lines:?}"
        );
    }
    for args in [
        &["-Wno-shadow", "a.c"][..],
        &["-Wno-error=shadow", "a.c"],
        &["-Wshadow", "-Wno-unimplemented-warning-option", "a.c"],
    ] {
        assert!(reported(args).is_empty(), "{args:?}");
    }
    let (text, status) = reject(&["-Werror", "-Wshadow", "a.c"]);
    assert!(
        text.contains("[B7012]") && text.contains("warnings treated as errors"),
        "{text}"
    );
    assert_eq!(status, 1);
}

/// `-Wimplicit-fallthrough[=N]` is one setting, the last level
/// winning; badc implements level 5 and reports levels 1 to 4, which
/// also read comments, as not implemented. A level past 5 is refused.
#[test]
fn implicit_fallthrough_takes_its_level() {
    use badc::diag::Level;
    let row = "implicit-fallthrough=5";
    assert_eq!(
        level(&["-Wimplicit-fallthrough=5", "a.c"], row),
        Level::Warning
    );
    for args in [
        &[
            "-Wimplicit-fallthrough=5",
            "-Wno-implicit-fallthrough",
            "a.c",
        ][..],
        &[
            "-Wimplicit-fallthrough=5",
            "-Wimplicit-fallthrough=0",
            "a.c",
        ],
        &["-Wimplicit-fallthrough=5", "-Wimplicit-fallthrough", "a.c"],
    ] {
        assert_eq!(level(args, row), Level::Ignore, "{args:?}");
    }
    assert!(
        parse(&["-Wimplicit-fallthrough=5", "a.c"])
            .diagnostics
            .is_empty()
    );
    let lines = parse(&["-Wimplicit-fallthrough=3", "a.c"]).diagnostics;
    assert!(
        lines.len() == 1 && lines[0].contains("[B7012]"),
        "{lines:?}"
    );
    let (text, _) = reject(&["-Wimplicit-fallthrough=6", "a.c"]);
    assert!(text.contains("not between 0 and 5"), "{text}");
}

/// gcc's `-Wunused` names the `-Wunused-*` rows other than
/// `-Wunused-parameter`, which it turns on only beside `-Wextra`.
#[test]
fn wunused_selects_the_unused_rows() {
    use badc::diag::Level;
    for row in [
        "unused-variable",
        "unused-but-set-variable",
        "unused-function",
    ] {
        assert_eq!(level(&["-Wunused", "a.c"], row), Level::Warning, "{row}");
        assert_eq!(
            level(&["-Wall", "-Wno-unused", "a.c"], row),
            Level::Ignore,
            "{row}"
        );
    }
    assert_eq!(
        level(&["-Wunused", "a.c"], "unused-parameter"),
        Level::Ignore
    );
}

/// gcc's `-Wenum-conversion` names a row badc implements: taken with no
/// B7012, and turned on by `-Wextra`, not by `-Wall`.
#[test]
fn enum_conversion_names_its_row() {
    use badc::diag::Level;
    let row = "enum-conversion";
    assert!(parse(&["-Wenum-conversion", "a.c"]).diagnostics.is_empty());
    assert_eq!(level(&["-Wenum-conversion", "a.c"], row), Level::Warning);
    assert_eq!(level(&["-Wextra", "a.c"], row), Level::Warning);
    assert_eq!(level(&["-Wall", "a.c"], row), Level::Ignore);
}

#[test]
fn dead_store_warning_is_opt_in() {
    use badc::diag::Level;
    assert_eq!(level(&["a.c"], "dead-store"), Level::Ignore);
    assert_eq!(
        level(&["-Wdead-store", "a.c"], "dead-store"),
        Level::Warning
    );
    assert_eq!(
        level(&["-Wdead-store", "-Wno-dead-store", "a.c"], "dead-store"),
        Level::Ignore
    );
    // No group turns it on: it stays what the command line says.
    assert_eq!(
        level(&["-Wall", "-Wextra", "a.c"], "dead-store"),
        Level::Ignore
    );
}

#[test]
fn preprocessor_payload_carries_the_dependency_request() {
    let cli = parse(&["-Wp,-MMD,dep.d", "-Wp,-MP", "-c", "a.c"]);
    let deps = cli.deps.unwrap();
    assert_eq!(deps.kind, DepKind::WithOutput);
    assert!(!deps.system);
    assert_eq!(deps.file.as_deref(), Some("dep.d"));
    assert!(deps.phony);
    assert!(!deps.target_from_output);
    assert_eq!(
        reject(&["-Wp,-MD", "a.c"]),
        (
            "badc: error: `-Wp,-MD` requires a file operand".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["-Wp,-nope", "a.c"]),
        (
            "badc: error: unsupported preprocessor option `-nope` in `-Wp,-nope`".to_string(),
            1
        )
    );
}

#[test]
fn assembler_options_are_checked_against_what_the_assembler_does() {
    assert!(parse(&["-Wa,-L", "a.c"]).codegen.keep_local_labels);
    assert!(
        parse(&["-Xassembler", "--keep-locals", "a.c"])
            .codegen
            .keep_local_labels
    );
    assert!(
        !parse(&["-Wa,--fatal-warnings,-march=x86-64", "a.c"])
            .codegen
            .keep_local_labels
    );
    assert_eq!(
        reject(&["-Wa,--nope", "a.c"]),
        (
            "badc: error: unsupported assembler option `--nope`".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["-Xassembler"]),
        ("badc: error: -Xassembler requires an option".to_string(), 1)
    );
}

#[test]
fn dependency_family_picks_kind_and_system_headers() {
    for (flag, kind, system, from_output) in [
        ("-M", DepKind::Only, true, false),
        ("-MM", DepKind::Only, false, false),
        ("-MD", DepKind::WithOutput, true, true),
        ("-MMD", DepKind::WithOutput, false, true),
    ] {
        let cli = parse(&[flag, "-c", "a.c"]);
        let deps = cli.deps.unwrap();
        assert_eq!(deps.kind, kind, "{flag}");
        assert_eq!(deps.system, system, "{flag}");
        assert_eq!(deps.target_from_output, from_output, "{flag}");
    }
    let cli = parse(&["-M", "-MF", "d.mk", "-MT", "t", "-MQ", "q$x", "-MP", "a.c"]);
    let deps = cli.deps.unwrap();
    assert_eq!(deps.file.as_deref(), Some("d.mk"));
    assert_eq!(deps.targets, vec!["t".to_string(), badc::dep_escape("q$x")]);
    assert!(deps.phony);
    assert_eq!(
        reject(&["-MF"]),
        ("badc: error: -MF requires an argument".to_string(), 1)
    );
    // Under `-E` the `-o` operand names the preprocessed text, so
    // the rule keeps the source-derived default.
    assert!(
        !parse(&["-MD", "-E", "a.c"])
            .deps
            .unwrap()
            .target_from_output
    );
}

#[test]
fn backend_threads_takes_both_spellings_and_rejects_zero() {
    for args in [
        &["--backend-threads", "3"][..],
        &["--backend-threads=3"][..],
    ] {
        let mut v = args.to_vec();
        v.push("a.c");
        assert_eq!(parse(&v).backend_threads, Some(3), "{args:?}");
    }
    assert_eq!(parse(&["a.c"]).backend_threads, None);
    assert_eq!(
        reject(&["--backend-threads=0", "a.c"]),
        (
            "badc: error: --backend-threads requires a positive integer, got `0`".to_string(),
            1
        )
    );
}

#[test]
fn jobs_takes_every_spelling_and_rejects_zero() {
    for args in [
        &["--jobs", "4"][..],
        &["--jobs=4"][..],
        &["-j", "4"][..],
        &["-j4"][..],
    ] {
        let mut v = args.to_vec();
        v.push("a.c");
        assert_eq!(parse(&v).jobs, Some(4), "{args:?}");
    }
    assert_eq!(parse(&["a.c"]).jobs, None);
    assert_eq!(
        reject(&["--jobs", "0", "a.c"]),
        (
            "badc: error: --jobs (-j) requires a positive integer, got `0`".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["-j"]),
        (
            "badc: error: --jobs (-j) requires a positive integer N".to_string(),
            1
        )
    );
    // A non-digit suffix is an unknown option, not a job count.
    assert_eq!(
        reject(&["-jx", "a.c"]),
        ("badc: error: unknown option `-jx`".to_string(), 1)
    );
}

#[test]
fn the_last_pic_flag_chooses_the_form_and_the_gcc_macros() {
    let macros = |args: &[&str]| -> Vec<(String, String)> {
        let cli = parse(args);
        (cli.front.defines.iter())
            .filter(|(n, _)| matches!(n.as_str(), "__pic__" | "__PIC__" | "__pie__" | "__PIE__"))
            .cloned()
            .collect()
    };
    let both = |pic: &str, pie: Option<&str>| {
        let mut v = vec![
            ("__pic__".to_string(), pic.to_string()),
            ("__PIC__".to_string(), pic.to_string()),
        ];
        if let Some(pie) = pie {
            v.push(("__pie__".to_string(), pie.to_string()));
            v.push(("__PIE__".to_string(), pie.to_string()));
        }
        v
    };
    let linux = "--target=linux-x64";
    assert_eq!(macros(&[linux, "a.c"]), vec![]);
    assert_eq!(macros(&[linux, "-fpic", "a.c"]), both("1", None));
    assert_eq!(macros(&[linux, "-fPIE", "a.c"]), both("2", Some("2")));
    assert_eq!(macros(&[linux, "-fPIE", "-fPIC", "a.c"]), both("2", None));
    assert_eq!(
        macros(&[linux, "-fPIC", "-fpie", "a.c"]),
        both("1", Some("1"))
    );
    assert_eq!(macros(&[linux, "-fPIE", "-fno-pic", "a.c"]), vec![]);
    assert_eq!(macros(&["--target=macos-aarch64", "-fPIE", "a.c"]), vec![]);
    let pie = parse(&[linux, "-fPIC", "-fPIE", "a.c"]).codegen;
    assert!(pie.fpic && pie.fpie);
    let pic = parse(&[linux, "-fPIE", "-fpic", "a.c"]).codegen;
    assert!(pic.fpic && !pic.fpie);
}

/// The last of `-fomit-frame-pointer` and `-fno-omit-frame-pointer`
/// wins, as does the last of `-mred-zone` and `-mno-red-zone`.
#[test]
fn the_frame_pointer_and_red_zone_options_reach_the_emitter() {
    let x64 = "--target=linux-x64";
    let c = parse(&[x64, "-fomit-frame-pointer", "-mno-red-zone", "a.c"]).codegen;
    assert_eq!((c.omit_frame_pointer, c.red_zone), (Some(true), false));
    let args = [
        x64,
        "-fomit-frame-pointer",
        "-fno-omit-frame-pointer",
        "-mno-red-zone",
    ];
    let c = parse(&[&args[..], &["-mred-zone", "a.c"]].concat()).codegen;
    assert_eq!((c.omit_frame_pointer, c.red_zone), (Some(false), true));
}

#[test]
fn f_family_reaches_the_front_end_and_the_emitter() {
    let cli = parse(&[
        "-fPIC",
        "-fno-jump-tables",
        "-fconserve-stack",
        "-fno-zero-initialized-in-bss",
        "-fno-optimize-sibling-calls",
        "-fsigned-char",
        "-fshort-wchar",
        "-fstrict-flex-arrays=2",
        "-ftrivial-auto-var-init=zero",
        "-fgnu89-inline",
        "-fno-builtin-memcpy",
        "-ffreestanding",
        "-fmin-function-alignment=16",
        "a.c",
    ]);
    assert!(cli.codegen.fpic && !cli.codegen.fno_pic);
    assert!(!cli.codegen.jump_tables);
    assert!(cli.codegen.conserve_stack);
    assert!(!cli.codegen.zero_init_in_bss);
    assert_eq!(cli.codegen.sibling_calls, Some(false));
    assert_eq!(cli.codegen.omit_frame_pointer, None);
    assert!(cli.codegen.red_zone);
    assert_eq!(cli.front.char_signed, Some(true));
    assert!(cli.front.short_wchar);
    assert_eq!(cli.front.strict_flex_arrays, 2);
    assert_eq!(cli.front.auto_var_init, badc::AutoVarInit::Zero);
    assert_eq!(cli.front.gnu89_inline, Some(true));
    assert_eq!(cli.front.no_builtin_fns, vec!["memcpy".to_string()]);
    assert!(cli.front.no_builtin);
    assert_eq!(cli.codegen.min_function_alignment, 16);
    // `-falign-functions=` rounds up to a power of two, and the larger
    // of it and `-fmin-function-alignment=` is the entry alignment.
    let entry = |args: &[&str]| {
        let c = parse(args).codegen;
        c.min_function_alignment.max(c.align_functions)
    };
    assert_eq!(entry(&["-falign-functions=8", "a.c"]), 8);
    assert_eq!(entry(&["-falign-functions=5:3", "a.c"]), 8);
    assert_eq!(
        entry(&["-falign-functions=8", "-fmin-function-alignment=16", "a.c"]),
        16
    );
    assert_eq!(
        entry(&["-falign-functions=32", "-fno-align-functions", "a.c"]),
        1
    );
    assert_eq!(entry(&["-falign-functions", "a.c"]), 1);
    assert!(parse(&["-fno-pic", "a.c"]).codegen.fno_pic);
    // The overflow pair: the last spelling given wins.
    assert!(!parse(&["a.c"]).front.wrapv);
    for (args, wrapv) in [
        (&["-fwrapv", "a.c"][..], true),
        (&["-fno-strict-overflow", "a.c"][..], true),
        (&["-fwrapv", "-fno-wrapv", "a.c"][..], false),
        (
            &["-fno-strict-overflow", "-fstrict-overflow", "a.c"][..],
            false,
        ),
        (&["-fstrict-overflow", "-fwrapv", "a.c"][..], true),
        (&["-fno-wrapv", "-fno-strict-overflow", "a.c"][..], true),
    ] {
        assert_eq!(parse(args).front.wrapv, wrapv, "{args:?}");
    }
    assert_eq!(
        reject(&["-fstrict-flex-arrays=9", "a.c"]).0,
        "badc: error: `-fstrict-flex-arrays=` takes a level 0..=3, got `9`"
    );
    assert_eq!(
        reject(&["-fmin-function-alignment=3", "a.c"]).0,
        "badc: error: `-fmin-function-alignment=` takes a power of two, got `3`"
    );
    assert_eq!(
        reject(&["-ffixed-", "a.c"]),
        (
            "badc: error: `-ffixed-` requires a register name".to_string(),
            1
        )
    );
}

/// The x86 extension options combine in order: the last `-march=` is
/// the base, each `-m<ext>` / `-mno-<ext>` applies on top in order,
/// and `-mno-` drops the extensions implying the one named.
/// `-mno-sse`, `-msse`, `-msse2` and `-mgeneral-regs-only` apply in order:
/// the last decides whether the code may use the SSE
/// registers, `-mno-sse` withdraws the extensions that need them but the
/// CPU's own POPCNT, an extension that needs them brings them back, and
/// `-mgeneral-regs-only` withdraws MMX until `-mmmx`.
#[test]
fn sse_options_apply_in_order_as_gccs() {
    let parsed = |args: &[&str]| {
        let mut all = vec![X64];
        all.extend_from_slice(args);
        all.extend_from_slice(&["-c", "a.c"]);
        let cli = parse(&all);
        (cli.codegen.no_fp_regs, cli.codegen.x86_features)
    };
    let macros = |f: badc::X86Features| f.macros().collect::<Vec<_>>();
    assert!(!parsed(&["-mno-sse", "-msse2"]).0);
    assert!(!parsed(&["-mgeneral-regs-only", "-msse"]).0);
    assert!(parsed(&["-msse2", "-mno-sse"]).0);
    // XSAVE, which `-mavx2` brought, needs no SSE register and stays.
    let (off, f) = parsed(&["-mavx2", "-mno-sse"]);
    assert!(off && macros(f) == ["__XSAVE__"], "{f:?}");
    let (off, f) = parsed(&["-march=haswell", "-mno-sse"]);
    assert!(
        off && !f.avx() && macros(f).contains(&"__POPCNT__"),
        "{f:?}"
    );
    let (off, f) = parsed(&["-mno-sse", "-mavx2"]);
    assert!(!off && f.avx2());
    assert!(!parsed(&["-mgeneral-regs-only"]).1.mmx());
    assert!(parsed(&["-mgeneral-regs-only", "-mmmx"]).1.mmx());
    assert!(parsed(&["-mno-sse"]).1.mmx());
}

#[test]
fn x86_extension_options_combine_as_gccs() {
    let features = |args: &[&str]| {
        let mut all = vec![X64];
        all.extend_from_slice(args);
        all.extend_from_slice(&["-c", "a.c"]);
        parse(&all).codegen.x86_features
    };
    let haswell = badc::X86Features::for_cpu("haswell").unwrap();
    assert!(haswell.avx2());
    assert!(features(&["-march=x86-64-v4", "-march=haswell"]).avx2());
    assert!(features(&["-mno-aes", "-march=haswell", "-maes"]).avx2());
    assert!(!features(&["-mno-sse", "-march=haswell", "-mno-avx"]).avx());
    assert!(!features(&["-mavx2", "-mgeneral-regs-only", "-mno-sse4.2"]).avx());
    assert_eq!(
        features(&["-msse", "-msse2", "-mmmx", "-mtune=nehalem"]),
        badc::X86Features::NONE
    );
    assert_eq!(
        features(&["-mno-avx512f", "-mno-sse4a"]),
        badc::X86Features::NONE
    );
    assert!(features(&["-march=znver4"]).avx512bw());
    assert!(!features(&["-march=znver4", "-mno-avx512f"]).avx512bw());
    assert!(!features(&["-march=alderlake"]).avx512f());
    // x86-64 code assumes x86-64-v3: a CPU below it is not applied, an
    // unsupported option, which `-Wno-error=` lowers to a warning with the
    // extensions left as if no `-march=` were given, as the kernel's
    // `-march=x86-64` is; the removal of an extension of it the code
    // generator emits is refused.
    let (message, status) = reject(&[X64, "-march=haswell", "-march=nehalem", "-c", "a.c"]);
    assert!(
        status == 1
            && message.contains(
                "`-march=nehalem` is not applied: x86-64 code assumes x86-64-v3, which the \
                     CPU lacks [B7007] [-Wunsupported-option]"
            ),
        "{message}"
    );
    // A `-m16` / `-m32` unit is assembly, which these options name the
    // CPU of; they change nothing, and `-Wall -Werror` finds nothing.
    let real_mode = &[X64, "-Wall", "-Werror", "-m16", "-march=i386", "-c", "a.S"];
    assert!(parse(real_mode).diagnostics.is_empty());
    let lowered = &[
        X64,
        "-march=x86-64",
        "-Wno-error=unsupported-option",
        "-c",
        "a.c",
    ];
    assert_eq!(features(lowered), badc::X86Features::NONE);
    assert!(parse(lowered).diagnostics[0].contains("warning: `-march=x86-64` is not applied"));
    for arg in ["-mno-avx", "-mno-bmi2"] {
        assert_eq!(
            reject(&[X64, arg, "-c", "a.c"]).0,
            format!(
                "badc: error: `{arg}`: x86-64 code assumes x86-64-v3, which includes the \
                     extension"
            )
        );
    }
    assert_eq!(
        reject(&[X64, "-mavx512vbmi", "-c", "a.c"]).0,
        "badc: error: `-mavx512vbmi`: badc does not implement the extension's intrinsics"
    );
    assert_eq!(
        reject(&[X64, "-march=pentium9", "-c", "a.c"]).0,
        "badc: error: unknown CPU `pentium9` (-march=)"
    );
    assert_eq!(
        reject(&[X64, "-mtune=pentium9", "-c", "a.c"]).0,
        "badc: error: unknown CPU `pentium9` (-mtune=)"
    );
    assert_eq!(
        reject(&[A64, "-mavx2", "-c", "a.c"]).0,
        "badc: error: `-mavx2` names an x86 extension; the AArch64 targets take \
             `-march=` and `-mcpu=`"
    );
    // WebAssembly `-msimd128` / `-mno-simd128` toggle in order and reject
    // non-WebAssembly targets.
    assert!(
        !parse(&["--target=wasm32", "-c", "a.c"])
            .codegen
            .wasm_simd128
    );
    assert!(
        parse(&["--target=wasm32", "-msimd128", "-c", "a.c"])
            .codegen
            .wasm_simd128
    );
    assert!(
        !parse(&[
            "--target=wasm32-wasi",
            "-msimd128",
            "-mno-simd128",
            "-c",
            "a.c"
        ])
        .codegen
        .wasm_simd128
    );
    assert!(
        parse(&[
            "--target=wasm32-wasi",
            "-mno-simd128",
            "-msimd128",
            "-c",
            "a.c"
        ])
        .codegen
        .wasm_simd128
    );
    assert_eq!(
        reject(&[X64, "-msimd128", "-c", "a.c"]).0,
        "badc: error: `-msimd128` is a WebAssembly option; only WebAssembly targets take it"
    );
    assert_eq!(
        reject(&[A64, "-mno-simd128", "-c", "a.c"]).0,
        "badc: error: `-mno-simd128` is a WebAssembly option; only WebAssembly targets take it"
    );
    // Extended WebAssembly proposal flags toggle in order and reject non-Wasm targets.
    let wasm_ext = parse(&[
        "--target=wasm64-wasi",
        "-mtail-call",
        "-fwasm-exceptions",
        "-matomics",
        "-c",
        "a.c",
    ]);
    assert_eq!(wasm_ext.target, Target::Wasm64Wasi);
    assert!(wasm_ext.codegen.wasm_tail_call);
    assert!(wasm_ext.codegen.wasm_exceptions);
    assert!(wasm_ext.codegen.wasm_atomics);
    let wasm_ext_off = parse(&[
        "--target=wasm64",
        "-mtail-call",
        "-mno-tail-call",
        "-fwasm-exceptions",
        "-fno-wasm-exceptions",
        "-matomics",
        "-mno-atomics",
        "-c",
        "a.c",
    ]);
    assert_eq!(wasm_ext_off.target, Target::Wasm64);
    assert!(!wasm_ext_off.codegen.wasm_tail_call);
    assert!(!wasm_ext_off.codegen.wasm_exceptions);
    assert!(!wasm_ext_off.codegen.wasm_atomics);
    for flag in ["-mtail-call", "-fwasm-exceptions", "-matomics"] {
        assert_eq!(
            reject(&[X64, flag, "-c", "a.c"]).0,
            format!(
                "badc: error: `{flag}` is a WebAssembly option; only WebAssembly targets take it"
            )
        );
    }
}

/// The runtime sources a link compiles itself see the target the
/// user's units see: under `-mgeneral-regs-only` no FP macro is
/// defined, so a runtime source leaves out what needs those registers.
#[test]
fn the_runtime_sources_are_compiled_for_the_target_of_the_units() {
    for target in [X64, A64] {
        let cli = parse(&[target, "-mgeneral-regs-only", "-c", "a.c"]);
        let opts = super::super::native_link::embedded_compile_options(&cli, "rt.c")
            .with_no_entry_point(true);
        let src = "#if defined __SSE2__ || defined __ARM_FP\n#error FP\n#endif\nint x;\n";
        badc::Compiler::with_options(src.to_string(), cli.target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target}: {e:?}"));
    }
}

#[test]
fn m_family_is_checked_against_the_target() {
    let cli = parse(&[X64, "-m32", "-mno-sse", "-mcmodel=kernel", "-c", "a.c"]);
    assert_eq!(cli.codegen.code_mode_flag.as_deref(), Some("-m32"));
    assert!(cli.codegen.no_fp_regs);
    assert_eq!(cli.codegen.code_model, badc::CodeModel::Kernel);
    assert_eq!(cli.codegen.elf_class, badc::ElfClass::Elf32);
    assert_eq!(
        parse(&[X64, "a.c"]).codegen.elf_class,
        badc::ElfClass::Elf64
    );
    assert_eq!(
        reject(&["-m31", "a.c"]),
        (
            "badc: error: `-m31` selects an ABI badc does not emit".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&[X64, "-mcpu=generic", "a.c"]),
        (
            "badc: error: `-mcpu=` names an AArch64 CPU; the x86-64 targets take none".to_string(),
            1
        )
    );
    // `+crypto` defines what `+aes+sha2` does.
    let macros = |args: &[&str]| {
        parse(args)
            .front
            .aarch64_features
            .unwrap()
            .macros(false, false)
    };
    assert_eq!(
        macros(&[A64, "-mcpu=generic+crypto", "-c", "a.c"]),
        macros(&[A64, "-march=armv8-a+aes+sha2", "-c", "a.c"])
    );
    assert_eq!(
        reject(&[A64, "-mcpu=generic+nope", "-c", "a.c"]).0,
        "badc: error: unknown extension `nope` (-mcpu=generic+nope)"
    );
    assert_eq!(
        reject(&[A64, "-march=armv8.2-a+sve", "-c", "a.c"]).0,
        "badc: error: `+sve` (-march=armv8.2-a+sve) enables `sve`, whose intrinsics badc \
             does not implement in full"
    );
    // The name half is checked as the extension half is.
    assert_eq!(
        reject(&[A64, "-mcpu=frobnicate", "-c", "a.c"]).0,
        "badc: error: unknown CPU `frobnicate` (-mcpu=)"
    );
    assert_eq!(
        reject(&[A64, "-march=armv7-a", "-c", "a.c"]).0,
        "badc: error: unknown architecture `armv7-a` (-march=)"
    );
    for spec in [
        "-mcpu=cortex-a53+crypto",
        "-mcpu=apple-m1",
        "-mtune=neoverse-n1",
    ] {
        parse(&[A64, spec, "-c", "a.c"]);
    }
    // `-march=` gives the set whatever the order; `-mcpu=` is checked.
    let n1 = parse(&[A64, "-mcpu=neoverse-n1", "-march=armv8-a", "-c", "a.c"]);
    assert_eq!(
        n1.front.aarch64_features,
        badc::Aarch64Features::for_arch("armv8-a")
    );
    assert_eq!(
        reject(&[X64, "-mcmodel=tiny", "-c", "a.c"]).0,
        "badc: error: `-mcmodel=tiny` requires an aarch64 ELF target (--target=linux-aarch64)"
    );
    // The kernel model shapes relocatable objects only.
    assert_eq!(
        reject(&[X64, "-mcmodel=kernel", "a.c"]).0,
        "badc: error: `-mcmodel=kernel` shapes relocatable objects; it requires `-c` or `--ar`"
    );
}

#[test]
fn hardening_flags_reject_what_is_not_emitted() {
    let cli = parse(&[
        X64,
        "-mharden-sls=all",
        "-fcf-protection=branch",
        "-c",
        "a.c",
    ]);
    assert!(cli.codegen.hardening.sls_return && cli.codegen.hardening.sls_indirect_jmp);
    assert!(cli.codegen.hardening.cf_protection_branch);
    assert_eq!(
        reject(&["-fcf-protection=full", "a.c"]).0,
        "badc: error: unsupported argument `full` to `-fcf-protection=` \
             (supported: none, branch)"
    );
    assert_eq!(
        reject(&["-mbranch-protection=gcs", "a.c"]).0,
        "badc: error: unsupported feature `gcs` in `-mbranch-protection=` \
             (supported: none, bti, pac-ret, pac-ret+leaf, standard)"
    );
    // An AArch64 target refuses an x86-64 mitigation it would not emit;
    // `keep` and `none` request nothing.
    for flag in [
        "-mindirect-branch=thunk-extern",
        "-mindirect-branch=thunk-inline",
        "-mfunction-return=thunk-extern",
        "-mharden-sls=all",
        "-fcf-protection=branch",
    ] {
        for target in ["linux-aarch64", "macos-aarch64", "windows-arm64"] {
            let spec = format!("--target={target}");
            assert_eq!(
                reject(&[spec.as_str(), flag, "-c", "a.c"]).0,
                format!(
                    "badc: error: `{flag}` is an x86-64 mitigation; \
                         {target} does not implement it"
                )
            );
        }
    }
    parse(&[A64, "-mharden-sls=all", "-mharden-sls=none", "-c", "a.c"]);
    parse(&[
        A64,
        "-fcf-protection=none",
        "-mindirect-branch=keep",
        "-c",
        "a.c",
    ]);
}

/// `leaf` modifies the `pac-ret` before it
/// (`-mbranch-protection=pac-ret+leaf+bti`); alone or after another
/// feature it is refused, as `b-key` is.
#[test]
fn branch_protection_leaf_modifies_pac_ret() {
    let h = |flag: &str| parse(&[A64, flag, "-c", "a.c"]).codegen.hardening;
    let k = h("-mbranch-protection=pac-ret+leaf+bti");
    assert!(k.pac_ret && k.pac_ret_leaf && k.bti);
    let p = h("-mbranch-protection=pac-ret");
    assert!(p.pac_ret && !p.pac_ret_leaf);
    let n = h("-mbranch-protection=pac-ret+leaf+none");
    assert!(!n.pac_ret && !n.pac_ret_leaf);
    for bad in ["leaf", "bti+leaf", "standard+leaf", "pac-ret+b-key"] {
        let flag = format!("-mbranch-protection={bad}");
        let (msg, _) = reject(&[flag.as_str(), "a.c"]);
        assert!(msg.contains("unsupported feature"), "{bad}: {msg}");
    }
}

/// An x86-64 target refuses every `-mbranch-protection=`, `none` too.
#[test]
fn branch_protection_is_an_aarch64_option() {
    for flag in ["-mbranch-protection=pac-ret", "-mbranch-protection=none"] {
        for target in [X64, "--target=windows-x64"] {
            let (msg, _) = reject(&[flag, target, "-c", "a.c"]);
            assert!(
                msg.contains(&format!("`{flag}` is an AArch64 option")),
                "{msg}"
            );
        }
        parse(&["--target=windows-arm64", flag, "-c", "a.c"]);
        parse(&["--target=macos-aarch64", flag, "-c", "a.c"]);
    }
}

#[test]
fn the_macos_deployment_target_is_a_version_on_macos() {
    let mac = "--target=macos-aarch64";
    for flag in ["-mmacosx-version-min=12.3.1", "-mmacos-version-min=12.3.1"] {
        assert_eq!(
            parse(&[mac, flag, "-c", "a.c"]).front.macos_min,
            Some(0x000c_0301)
        );
        assert_eq!(
            reject(&[X64, flag, "-c", "a.c"]).0,
            format!("badc: error: `{flag}` is a macOS option; linux-x64 has no deployment target")
        );
    }
    assert_eq!(
        reject(&[mac, "-mmacosx-version-min=12.x", "-c", "a.c"]).0,
        "badc: error: invalid version number in '-mmacosx-version-min=12.x'"
    );
}

#[test]
fn stack_clash_protection_is_accepted_in_both_senses() {
    for flag in ["-fstack-clash-protection", "-fno-stack-clash-protection"] {
        parse(&[X64, flag, "-c", "a.c"]);
        parse(&["--target=linux-aarch64", flag, "-c", "a.c"]);
    }
}

#[test]
fn stack_protector_needs_a_compiled_output_and_a_reachable_guard() {
    let cli = parse(&[
        X64,
        "-fstack-protector-strong",
        "--param",
        "ssp-buffer-size=4",
        "-c",
        "a.c",
    ]);
    assert_eq!(cli.codegen.stack_protect.mode, badc::StackProtector::Strong);
    assert_eq!(cli.codegen.stack_protect.buffer_size, 4);
    assert_eq!(
        reject(&["-fstack-protector", "--jit", "a.c"]).0,
        "badc: error: `-fstack-protector*` needs a compiled output: \
             `--jit` and `--interp` execute in this process and reach no \
             `__stack_chk_fail`"
    );
    // On x86-64 a named register implies the `tls` default.
    assert_eq!(
        reject(&[X64, "-mstack-protector-guard-reg=r15", "a.c"]).0,
        "badc: error: unsupported argument `r15` to \
             `-mstack-protector-guard-reg=` under `=tls` (supported: fs, gs)"
    );
    // Elsewhere the operands only make sense with the form flag.
    assert_eq!(
        reject(&[A64, "-mstack-protector-guard-reg=sp_el0", "a.c"]).0,
        "badc: error: `-mstack-protector-guard-reg=` / \
             `-mstack-protector-guard-offset=` need `-mstack-protector-guard=`"
    );
    assert_eq!(
        reject(&["--param", "nope=1", "a.c"]).0,
        "badc: error: unsupported `--param` name `nope` (supported: ssp-buffer-size)"
    );
}

/// A `tls` guard that names no segment takes the code model's, wherever
/// `-mcmodel=` stands on the line; a named one is kept.
#[test]
fn an_unnamed_guard_segment_follows_the_code_model() {
    let guard = |flags: &[&str]| {
        let mut args = vec![X64, "-fstack-protector-all", "-c", "a.c"];
        args.extend_from_slice(flags);
        parse(&args).codegen.stack_protect.guard
    };
    let tls = |seg| badc::StackGuard::Tls {
        seg,
        offset: badc::SYSV_TLS_GUARD_OFFSET,
    };
    let (fs, gs) = (badc::GuardSeg::Fs, badc::GuardSeg::Gs);
    for (flags, want) in [
        (
            &["-mcmodel=kernel", "-mstack-protector-guard=tls"][..],
            tls(gs),
        ),
        (&["-mstack-protector-guard=tls", "-mcmodel=kernel"], tls(gs)),
        (
            &["-mcmodel=kernel", "-mstack-protector-guard-reg=fs"],
            tls(fs),
        ),
        (&["-mstack-protector-guard=tls"], tls(fs)),
        (&["-mstack-protector-guard-reg=gs"], tls(gs)),
        // A symbol alone selects `tls` as a register does.
        (&["-mstack-protector-guard-symbol=g"], tls(fs)),
        (
            &["-mcmodel=kernel", "-mstack-protector-guard-symbol=g"],
            tls(gs),
        ),
        // No form named: the ABI's, which emission resolves per model.
        (&["-mcmodel=kernel"], badc::StackGuard::Abi),
    ] {
        assert_eq!(guard(flags), want, "{flags:?}");
    }
    let cli = parse(&[X64, "-mstack-protector-guard-symbol=g", "-c", "a.c"]);
    assert_eq!(cli.codegen.stack_protect.guard_symbol.as_str(), "g");
}

#[test]
fn freestanding_and_shared_pick_the_image_shape() {
    assert!(parse(&["--freestanding", "a.c"]).freestanding);
    assert_eq!(parse(&["--shared", "a.c"]).mode, Mode::SharedLibrary);
    assert_eq!(parse(&["-shared", "a.c"]).mode, Mode::SharedLibrary);
    assert_eq!(parse(&["a.c"]).mode, Mode::NativeExecutable);
}

/// `-fno-plt` and `-fno-unroll-loops` reach the codegen options, the
/// last of a pair winning; `-fms-extensions` is accepted;
/// `-mno-outline-atomics` is an AArch64 option.
#[test]
fn plt_unroll_ms_extensions_and_outline_atomics_options() {
    let a64 = "--target=linux-aarch64";
    let cli = parse(&[
        X64,
        "-fno-plt",
        "-fno-unroll-loops",
        "-fms-extensions",
        "a.c",
    ]);
    assert!(cli.codegen.no_plt && !cli.codegen.unroll_loops);
    let cli = parse(&[
        X64,
        "-fno-plt",
        "-fplt",
        "-fno-unroll-loops",
        "-funroll-loops",
        "a.c",
    ]);
    assert!(!cli.codegen.no_plt && cli.codegen.unroll_loops);
    let cli = parse(&[X64, "-fno-tree-vectorize", "a.c"]);
    assert!(!cli.codegen.vectorize_loops && !cli.codegen.vectorize_slp);
    let cli = parse(&[X64, "-fno-tree-vectorize", "-ftree-slp-vectorize", "a.c"]);
    assert!(!cli.codegen.vectorize_loops && cli.codegen.vectorize_slp);
    let cli = parse(&[
        X64,
        "-fno-tree-slp-vectorize",
        "-fno-tree-loop-vectorize",
        "-ftree-vectorize",
        "a.c",
    ]);
    assert!(cli.codegen.vectorize_loops && cli.codegen.vectorize_slp);
    parse(&[a64, "-mno-outline-atomics", "a.c"]);
    assert!(
        reject(&[X64, "-mno-outline-atomics", "a.c"])
            .0
            .contains("AArch64 option")
    );
}

/// The ld64 options CMake's Darwin platform passes on every link:
/// `-search_paths_first` names the search order the link keeps, and
/// the header pads size the free space after the load commands.
#[test]
fn ld64_header_pad_and_search_order_options_parse() {
    let mac = "--target=macos-aarch64";
    let cli = parse(&[
        mac,
        "-Wl,-search_paths_first",
        "-Wl,-headerpad_max_install_names",
        "a.c",
    ]);
    assert!(cli.link.mach_o.header_pad_max_install_names);
    let cli = parse(&[mac, "-Wl,-headerpad,0x2000", "a.c"]);
    assert_eq!(cli.link.mach_o.header_pad, 0x2000);
    let cli = parse(&[mac, "-Xlinker", "-headerpad", "-Xlinker", "100", "a.c"]);
    assert_eq!(cli.link.mach_o.header_pad, 0x100);
    assert!(
        reject(&[mac, "-Wl,-headerpad,1k", "a.c"])
            .0
            .contains("not hexadecimal")
    );
}

/// ld64's `-stack_size` is hexadecimal with or without `0x`, a
/// multiple of the page, at most 512 MiB on arm64, and sizes a main
/// executable's stack only.
#[test]
fn ld64_stack_size_parses_and_applies_to_a_main_executable() {
    let mac = "--target=macos-aarch64";
    for (arg, size) in [("0x10000000", 0x1000_0000), ("4000000", 0x400_0000)] {
        let cli = parse(&[mac, &format!("-Wl,-stack_size,{arg}"), "a.c"]);
        assert_eq!(cli.link.mach_o.stack_size, size, "{arg}");
        assert_eq!(cli.link_refusal(false), None, "{arg}");
    }
    for (arg, why) in [
        ("1m", "not hexadecimal"),
        ("0x4001", "not a multiple of the 0x4000-byte page"),
        ("0x20004000", "exceeds 512 MiB"),
    ] {
        let err = reject(&[mac, &format!("-Wl,-stack_size,{arg}"), "a.c"]).0;
        assert!(err.contains(why), "{arg}: {err}");
    }
    let refusal = |args: &[&str]| parse(args).link_refusal(false).map(|r| r.1);
    assert_eq!(
        refusal(&[mac, "-shared", "-Wl,-stack_size,0x10000", "a.c"]),
        Some("it sizes a main executable's stack")
    );
    assert_eq!(
        refusal(&["--target=linux-x64", "-Wl,-stack_size,0x10000", "a.c"]),
        Some("it is ld64's, for a Mach-O image")
    );
}

/// The linker's arguments take link.exe's options, in any case, for what badc's own options say
/// as well. An absolute path is an input.
#[test]
fn linker_arguments_take_the_options_of_link_exe() {
    const WIN: &str = "--target=windows-arm64";
    let cli = parse(&[
        WIN,
        "a.c",
        "-Wl,/STACK:0x200000",
        "-Xlinker",
        "/stack:8388608,65536",
        "-Wl,/SUBSYSTEM:WINDOWS,/ENTRY:start,/OPT:REF,/INCLUDE:kept,/NOLOGO,/DYNAMICBASE",
        "-Wl,/DelayLoad:user32.dll,/IMPLIB:a.lib,/LIBPATH:/libs,/guard:cf,/INTEGRITYCHECK",
        "-Wl,/DEF:a.def,/opt/lib/b.lib",
    ]);
    let link = &cli.link;
    assert_eq!(link.pe.stack, Some((8 << 20, 1 << 16)));
    assert_eq!(link.subsystem, Some(badc::Subsystem::Windows));
    assert_eq!(link.entry.as_deref(), Some("start"));
    assert_eq!(link.gc_sections, Some(true));
    assert_eq!(link.required, ["kept"]);
    assert_eq!(link.delay_load, ["user32.dll"]);
    assert_eq!(
        link.out_implib.as_deref(),
        Some(std::path::Path::new("a.lib"))
    );
    assert_eq!(link.library_paths, ["/libs"]);
    assert!(link.pe.guard_cf && link.pe.force_integrity);
    assert_eq!(cli.positional[1..], ["a.c", "a.def", "/opt/lib/b.lib"]);
    let (message, _) = reject(&[WIN, "a.c", "-Wl,/STACK:many"]);
    assert!(message.contains("reserve[,commit]"), "{message}");
}

/// `-Wl,` and `-Xlinker` hand their arguments to the link options
/// one by one, an operand possibly from the next group; an argument
/// that is no option is an input in its place; the linker's `-O1`
/// is not the compiler's; an option the link does not implement is
/// refused by name.
#[test]
fn linker_arguments_reach_the_link_options() {
    let cli = parse(&[X64, "-Wl,-z,max-page-size=65536,-Map=out.map", "a.c"]);
    assert_eq!(cli.link.z.max_page_size(), Some(65536));
    assert_eq!(cli.link.map_path, Some(PathBuf::from("out.map")));
    let cli = parse(&[
        X64,
        "-Xlinker",
        "-z",
        "-Xlinker",
        "max-page-size=4096",
        "a.c",
    ]);
    assert_eq!(cli.link.z.max_page_size(), Some(4096));
    let cli = parse(&[X64, "-Wl,-z", "-Wl,max-page-size=8192", "a.c"]);
    assert_eq!(cli.link.z.max_page_size(), Some(8192));
    let cli = parse(&[X64, "-Wl,-O1,--as-needed,-no-pie", "a.c"]);
    assert!(
        !cli.front.optimize,
        "the linker's -O1 is not the compiler's"
    );
    assert_eq!(cli.exec_form(), badc::ExecForm::Placed);
    let cli = parse(&[X64, "-Wl,--whole-archive,libx.a,--no-whole-archive", "a.c"]);
    assert_eq!(cli.positional[1..], ["libx.a", "a.c"]);
    assert_eq!(
        cli.link.markers,
        [
            (1, LinkMarker::WholeArchive(true)),
            (2, LinkMarker::WholeArchive(false))
        ]
    );
    for (args, want) in [
        (
            &[X64, "-Wl,--version-script=v.map", "a.c"][..],
            "badc: error: unsupported linker option `--version-script=v.map`",
        ),
        (
            &[X64, "a.c", "-Wl,-rpath"][..],
            "badc: error: -rpath requires a directory",
        ),
        (
            &[X64, "a.c", "-Wl,-z"][..],
            "badc: error: -z requires a keyword",
        ),
        (
            &[X64, "a.c", "-Xlinker"][..],
            "badc: error: -Xlinker requires an argument",
        ),
        (
            &[X64, "-Wl,", "a.c"][..],
            "badc: error: `-Wl,` passes the linker an empty argument",
        ),
    ] {
        assert_eq!(reject(args).0, want, "{args:?}");
    }
}

/// GNU ld's `--gc-sections` / `--no-gc-sections` and ld64's
/// `-dead_strip` are taken on each format, plainly and through `-Wl,`
/// and `-Xlinker`; the last one holds.
#[test]
fn gc_sections_and_dead_strip_are_taken_on_each_format() {
    for target in [
        "--target=linux-x64",
        "--target=linux-aarch64",
        "--target=macos-aarch64",
        "--target=windows-x64",
        "--target=windows-arm64",
    ] {
        for spelling in ["--gc-sections", "-dead_strip"] {
            let wl = format!("-Wl,{spelling}");
            for args in [
                &[target, spelling, "a.c"][..],
                &[target, wl.as_str(), "a.c"],
                &[target, "-Xlinker", spelling, "a.c"],
            ] {
                let cli = parse(args);
                assert!(cli.gc_sections(), "{args:?}");
                assert_eq!(cli.link_refusal(false), None, "{args:?}");
            }
        }
        let off = parse(&[target, "-Wl,-dead_strip,--no-gc-sections", "a.c"]);
        assert!(!off.gc_sections(), "{target}");
        assert!(!parse(&[target, "a.c"]).gc_sections(), "{target}");
    }
}

/// A WebAssembly link collects unreached functions and data segments
/// unless `--no-gc-sections` comes last, as wasm-ld does.
#[test]
fn a_wasm_link_collects_sections_by_default() {
    for target in ["--target=wasm32", "--target=wasm32-wasi"] {
        assert!(parse(&[target, "a.c"]).gc_sections(), "{target}");
        for off in ["--no-gc-sections", "-Wl,--no-gc-sections"] {
            assert!(
                !parse(&[target, off, "a.c"]).gc_sections(),
                "{target} {off}"
            );
        }
        let on = parse(&[target, "-Wl,--no-gc-sections,--gc-sections", "a.c"]);
        assert!(on.gc_sections(), "{target}");
    }
}

/// A reference no input defines is a load-time import in an ELF shared
/// library unless `-z defs`, in a Mach-O image under the last
/// `-undefined` that is not `error`, and never in a PE image.
#[test]
fn each_format_allows_undefined_as_its_linker() {
    const MAC: &str = "--target=macos-aarch64";
    let allows = |args: &[&str]| parse(args).allows_undefined();
    assert!(allows(&[X64, "-shared", "a.c"]));
    assert!(!allows(&[X64, "-shared", "-Wl,-z,defs", "a.c"]));
    assert!(!allows(&[X64, "a.c"]));
    assert!(!allows(&[MAC, "-shared", "a.c"]));
    assert!(!allows(&[MAC, "-shared", "-Wl,-undefined,error", "a.c"]));
    for treatment in ["warning", "suppress", "dynamic_lookup"] {
        assert!(allows(&[MAC, "-shared", "-undefined", treatment, "a.c"]));
        let wl = format!("-Wl,-undefined,{treatment}");
        assert!(allows(&[MAC, wl.as_str(), "a.c"]), "{treatment}");
    }
    let last = [MAC, "-Wl,-undefined,dynamic_lookup,-undefined,error", "a.c"];
    assert!(!allows(&last));
    assert!(!allows(&["--target=windows-x64", "-shared", "a.c"]));
    let (msg, _) = reject(&[MAC, "-Wl,-undefined,lazy", "a.c"]);
    assert_eq!(
        msg,
        "badc: error: -undefined `lazy`: expected error, warning, suppress or dynamic_lookup"
    );
}

/// The last of `-pie` / `-no-pie` picks an ELF executable's form,
/// `--freestanding` places the image whatever else is given, and a
/// form the output cannot take is refused rather than ignored.
#[test]
fn pie_and_no_pie_pick_the_executable_form() {
    use badc::ExecForm;
    let form = |args: &[&str]| parse(args).exec_form();
    assert_eq!(form(&[X64, "a.c"]), ExecForm::Pie);
    assert_eq!(form(&[X64, "-no-pie", "a.c"]), ExecForm::Placed);
    assert_eq!(form(&[A64, "-pie", "-no-pie", "a.c"]), ExecForm::Placed);
    assert_eq!(form(&[X64, "-no-pie", "-pie", "a.c"]), ExecForm::Pie);
    assert_eq!(
        form(&[X64, "--freestanding", "-no-pie", "a.c"]),
        ExecForm::Freestanding
    );
    assert_eq!(form(&[X64, "-no-pie", "-c", "a.c"]), ExecForm::Placed);
    let (msg, _) = reject(&[X64, "--freestanding", "-pie", "a.c"]);
    assert!(msg.contains("`-pie` contradicts `--freestanding`"), "{msg}");
    for target in ["--target=macos-aarch64", "--target=windows-x64"] {
        let (msg, _) = reject(&[target, "-no-pie", "a.c"]);
        assert!(
            msg.contains("always position-independent"),
            "{target}: {msg}"
        );
        parse(&[target, "-no-pie", "-c", "a.c"]);
        parse(&[target, "-no-pie", "--shared", "a.c"]);
    }
}

#[test]
fn print_file_name_answers_whatever_else_the_line_asks() {
    // The name is printed and the run exits, compiling nothing.
    for args in [
        &["-print-file-name=include"][..],
        &["-c", "a.c", "--target=nonesuch", "-print-file-name=include"],
    ] {
        match parse_args(argv(args)) {
            Ok(Parsed::PrintFileName(name)) => assert_eq!(name, "include"),
            other => panic!("{args:?}: expected a file name, got {}", outcome(&other)),
        }
    }
}

#[test]
fn install_is_decided_before_the_target() {
    match parse_args(argv(&["--install", "/tmp/dest"])) {
        Ok(Parsed::Install { dir, quiet }) => {
            assert_eq!(dir.unwrap(), PathBuf::from("/tmp/dest"));
            assert!(!quiet);
        }
        other => panic!("expected an install, got {}", outcome(&other)),
    }
    match parse_args(argv(&["--install", "-q"])) {
        Ok(Parsed::Install { dir, quiet }) => {
            assert!(dir.is_none());
            assert!(quiet);
        }
        other => panic!("expected an install, got {}", outcome(&other)),
    }
}

#[test]
fn vm_modes_take_their_own_flags() {
    let cli = parse(&["--interp", "--track-pointers", "--trace", "a.c"]);
    assert_eq!(cli.mode, Mode::Interp);
    assert!(cli.track_pointers && cli.trace);
    assert_eq!(parse(&["--jit", "a.c"]).mode, Mode::Jit);
    assert_eq!(
        reject(&["--track-pointers", "a.c"]).0,
        "badc: --track-pointers / --trace require --interp (current mode is (default))"
    );
    assert_eq!(
        reject(&["--jit", "-o", "x", "a.c"]).0,
        "badc: -o is only meaningful for native compilation (current mode is --jit)"
    );
}

#[test]
fn preprocess_only_has_two_spellings() {
    assert_eq!(parse(&["-E", "a.c"]).mode, Mode::DumpPp);
    assert_eq!(parse(&["--dump-pp", "a.c"]).mode, Mode::DumpPp);
}

#[test]
fn syntax_only_combines_with_the_output_modes() {
    let cli = parse(&["-fsyntax-only", "-c", "a.c"]);
    assert!(cli.syntax_only && cli.compile_only);
    assert!(!parse(&["a.c"]).syntax_only);
}

#[test]
fn link_map_takes_both_spellings_and_requires_a_link() {
    assert_eq!(
        parse(&[X64, "-Map=link.map", "a.c"]).link.map_path.unwrap(),
        PathBuf::from("link.map")
    );
    assert_eq!(
        parse(&[X64, "-Map", "link.map", "a.c"])
            .link
            .map_path
            .unwrap(),
        PathBuf::from("link.map")
    );
    assert!(parse(&[X64, "--print-map", "a.c"]).link.print_map);
    assert_eq!(
        reject(&["-Map"]),
        ("badc: error: -Map requires a file argument".to_string(), 1)
    );
    assert_eq!(
        reject(&["-c", "-Map=x.map", "a.c"]).0,
        "badc: -Map / --print-map require a link (current mode is -c)"
    );
}

#[test]
fn at_most_one_mode_flag_applies() {
    assert_eq!(
        reject(&["--jit", "--interp", "a.c"]).0,
        "badc: --interp can't be combined with --jit -- both pick an \
             output mode (Mode::Interp vs Mode::Jit). See --help."
    );
}

#[test]
fn help_and_version_stop_reading_the_rest() {
    for flag in ["-h", "--help"] {
        match parse_args(argv(&[flag, "--no-such-option"])) {
            Ok(Parsed::Print(text)) => assert!(text.starts_with("usage: badc")),
            other => panic!("{flag}: expected the usage, got {}", outcome(&other)),
        }
    }
    match parse_args(argv(&["--version", "--no-such-option"])) {
        Ok(Parsed::Print(text)) => assert_eq!(text, badc::BUILD_INFO),
        other => panic!(
            "--version: expected the build info, got {}",
            outcome(&other)
        ),
    }
}

/// gcc's `-v`: alone it reports the version; with inputs the build
/// goes on and reports it first. The linker's `-v` reports the
/// linker's own version line.
#[test]
fn v_reports_the_version_and_the_build_goes_on() {
    for args in [&["-v"][..], &["-Wl,-v"][..]] {
        match parse_args(argv(args)) {
            Ok(Parsed::Print(text)) => assert_eq!(text, badc::BUILD_INFO),
            other => panic!("{args:?}: expected the build info, got {}", outcome(&other)),
        }
    }
    let cli = parse(&["-v", "-Wl,-v", "-c", "a.c"]);
    assert_eq!(
        cli.diagnostics.first().map(String::as_str),
        Some(badc::BUILD_INFO)
    );
    assert_eq!(cli.diagnostics.last(), Some(&badc::ld_identity()));
    assert!(
        reject(&["-v", "--no-such-option", "a.c"])
            .0
            .contains("unknown option")
    );
}

/// clang's `-fgnuc-version=`: the claimed GNU C version, turning the
/// identity on; `0` turns it off; the last of it and `--gnu` wins.
#[test]
fn gnuc_version_sets_the_claimed_version() {
    let front = parse(&["-fgnuc-version=4.7", "a.c"]).front;
    assert!(front.gnu && front.gnuc_version == Some([4, 7, 0]));
    let front = parse(&["--gnu", "-fgnuc-version=0", "a.c"]).front;
    assert!(!front.gnu);
    let front = parse(&["-fgnuc-version=0", "--gnu", "a.c"]).front;
    assert!(front.gnu && front.gnuc_version.is_none());
    for bad in ["4.x", "1.2.3.4", ""] {
        let arg = format!("-fgnuc-version={bad}");
        assert!(
            reject(&[&arg, "a.c"]).0.contains("is not a version"),
            "{bad}"
        );
    }
}

/// `-x`: the language of the inputs after it, until the next
/// `-x`; `-x none` returns to the file name's suffix.
#[test]
fn x_names_the_language_of_the_inputs_after_it() {
    use SourceKind::{Asm, C};
    let cli = parse(&[
        "-c",
        "a.c",
        "-x",
        "assembler",
        "b",
        "c.c",
        "-xc",
        "d.s",
        "-x",
        "none",
        "e.s",
    ]);
    let kinds: Vec<_> = ["a.c", "b", "c.c", "d.s", "e.s"]
        .map(|p| cli.front.source_kind(p))
        .into();
    let asm = Asm { preprocess: false };
    let c = C {
        preprocessed: false,
    };
    assert!(kinds == [c, asm, asm, c, asm]);
    let cli = parse(&[
        "-c",
        "-x",
        "assembler-with-cpp",
        "f",
        "-x",
        "cpp-output",
        "g",
    ]);
    assert!(cli.front.source_kind("f") == Asm { preprocess: true });
    assert!(cli.front.source_kind("g") == C { preprocessed: true });
    assert_eq!(
        reject(&["-x", "c++", "a.c"]),
        ("badc: error: language `c++` not recognized".to_string(), 1)
    );
    assert_eq!(
        reject(&["-c", "a.c", "-x"]),
        ("badc: error: -x requires a language".to_string(), 1)
    );
}

#[test]
fn an_unknown_dash_token_is_an_option_not_an_input() {
    assert_eq!(
        reject(&["--no-such-option", "a.c"]),
        (
            "badc: error: unknown option `--no-such-option`".to_string(),
            1
        )
    );
    // `-` alone is the stdin source and stays a positional.
    assert_eq!(
        parse(&["-c", "-"]).positional,
        vec!["badc".to_string(), "-".to_string()]
    );
}

#[test]
fn the_ld_option_surface_reaches_the_link_options() {
    let cli = parse(&[
        "-T",
        "link.ld",
        "--orphan-handling=warn",
        "--build-id=sha1",
        "-z",
        "max-page-size=0x1000",
        "-z",
        "pack-relative-relocs",
        "--emit-relocs",
        "--export-all",
        "--export-data",
        "-X",
        "--discard-none",
        "--no-apply-dynamic-relocs",
        "--strip-debug",
        "--fix-cortex-a53-843419",
        "a.o",
    ]);
    assert_eq!(cli.link.script_path.unwrap(), PathBuf::from("link.ld"));
    assert_eq!(cli.link.orphan_handling, badc::OrphanHandling::Warn);
    assert_eq!(cli.link.build_id, badc::BuildId::Sha1);
    assert_eq!(cli.link.z.max_page_size(), Some(0x1000));
    assert!(cli.link.z.pack_relative_relocs());
    assert!(cli.link.emit_relocs && cli.link.export_all && cli.link.export_data);
    assert!(
        !cli.link.discard_locals && cli.link.discard_none,
        "the last of -X and --discard-none holds"
    );
    assert!(!cli.link.apply_dynamic_relocs);
    assert!(cli.link.strip_debug && cli.link.fix_cortex_a53_843419);
    assert_eq!(
        parse(&["--script=x.ld", "a.o"]).link.script_path.unwrap(),
        PathBuf::from("x.ld")
    );
    assert_eq!(
        parse(&["-Tx.ld", "a.o"]).link.script_path.unwrap(),
        PathBuf::from("x.ld")
    );
    assert_eq!(
        reject(&["-z", "nope", "a.o"]),
        ("badc: error: unsupported -z keyword `nope`".to_string(), 1)
    );
    assert_eq!(
        reject(&["-z", "max-page-size=3", "a.o"]),
        (
            "badc: error: -z max-page-size requires a power of two".to_string(),
            1
        )
    );
    assert_eq!(
        reject(&["-T"]),
        (
            "badc: error: -T/--script requires a file argument".to_string(),
            1
        )
    );
}

#[test]
fn ld_emulation_names_a_target_only_when_none_was_given() {
    assert_eq!(parse(&["-melf_x86_64", "a.c"]).target, Target::LinuxX64);
    assert_eq!(
        parse(&["-m", "aarch64linux", "a.c"]).target,
        Target::LinuxAarch64
    );
    assert_eq!(
        parse(&[X64, "-maarch64linux", "a.c"]).target,
        Target::LinuxX64
    );
    assert_eq!(
        reject(&["-m", "nope", "a.c"]),
        ("badc: error: unknown emulation `nope`".to_string(), 1)
    );
    assert_eq!(
        reject(&["-m"]),
        ("badc: error: -m requires an emulation name".to_string(), 1)
    );
}

/// Each marker stands before the positional input it precedes
/// (`positional[0]` is argv[0]), so a `-l` inside a span stays inside.
#[test]
fn link_markers_keep_their_place_among_the_positionals() {
    let cli = parse(&[
        "a.o",
        "--whole-archive",
        "b.a",
        "-lx",
        "--no-whole-archive",
        "-Wl,--start-group,-ly,c.a,-)",
        "-lz",
    ]);
    assert_eq!(cli.positional[1..], ["a.o", "b.a", "c.a"]);
    assert_eq!(
        cli.link.markers,
        [
            (2, LinkMarker::WholeArchive(true)),
            (3, lib("x")),
            (3, LinkMarker::WholeArchive(false)),
            (3, LinkMarker::Group(true)),
            (3, lib("y")),
            (4, LinkMarker::Group(false)),
            (4, lib("z")),
        ]
    );
    for (args, msg) in [
        (
            &["--start-group", "--start-group", "a.a"][..],
            "may not be nested",
        ),
        (&["a.a", "--end-group"], "--end-group without --start-group"),
        (&["-Wl,-(", "a.a"], "--start-group without --end-group"),
    ] {
        let (text, code) = reject(args);
        assert!(text.contains(msg) && code == 1, "{args:?}: {text}");
    }
}

#[test]
fn home_and_sysroot_take_both_spellings() {
    use std::path::Path;
    let cli = parse(&["--badc-home=/h", "--sysroot=/r", "a.c"]);
    assert_eq!(cli.badc_home.as_deref(), Some(Path::new("/h")));
    assert_eq!(cli.sysroot.as_deref(), Some(Path::new("/r")));
    let cli = parse(&["--badc-home", "/h", "--sysroot", "/r", "a.c"]);
    assert_eq!(cli.badc_home.as_deref(), Some(Path::new("/h")));
    assert_eq!(cli.sysroot.as_deref(), Some(Path::new("/r")));
    // An empty operand is the withdrawal the driver acts on.
    let cli = parse(&["--badc-home=", "--sysroot=", "a.c"]);
    assert_eq!(cli.badc_home.as_deref(), Some(Path::new("")));
    assert_eq!(cli.sysroot.as_deref(), Some(Path::new("")));
    assert!(reject(&["a.c", "--badc-home"]).0.contains("--badc-home"));
    assert!(reject(&["a.c", "--sysroot"]).0.contains("--sysroot"));
}

#[test]
fn entry_and_subsystem_override_the_source_pragmas() {
    let cli = parse(&["--entry=start", "--subsystem=efi_application", "a.o"]);
    assert_eq!(cli.link.entry.as_deref(), Some("start"));
    let cli = parse(&["-e", "efi_main", "--subsystem=efi_application", "a.o"]);
    assert_eq!(cli.link.entry.as_deref(), Some("efi_main"));
    assert!(
        reject(&["a.o", "-e"])
            .0
            .contains("-e requires a symbol name")
    );
    assert_eq!(cli.link.subsystem, Some(badc::Subsystem::EfiApplication));
    assert!(
        reject(&["--subsystem=nope", "a.o"])
            .0
            .contains("unknown kind `nope`")
    );
    let gui = parse(&["-mconsole", "-mwindows", "a.o"]);
    assert_eq!(gui.link.subsystem, Some(badc::Subsystem::Windows));
    let cui = parse(&["-mwindows", "-mconsole", "a.o"]);
    assert_eq!(cui.link.subsystem, Some(badc::Subsystem::Console));
}

#[test]
fn subsystem_kinds_are_taken_in_any_case_and_with_dashes_for_underscores() {
    use badc::Subsystem::*;
    for (spelling, want) in [
        ("console", Console),
        ("CONSOLE", Console),
        ("Console", Console),
        ("cui", Console),
        ("WINDOWS", Windows),
        ("GUI", Windows),
        ("NT", Native),
        ("Native", Native),
        ("Driver", Driver),
        ("efi-application", EfiApplication),
        ("EFI_Application", EfiApplication),
        ("EFI-BOOT-SERVICE-DRIVER", EfiBootServiceDriver),
        ("efi_runtime_driver", EfiRuntimeDriver),
        ("EFI-ROM", EfiRom),
        ("Efi-Rom", EfiRom),
    ] {
        let cli = parse(&[&format!("--subsystem={spelling}"), "a.o"]);
        assert_eq!(cli.link.subsystem, Some(want), "{spelling}");
    }
    let (msg, _) = reject(&["--subsystem=efi", "a.o"]);
    assert!(
        msg.contains("unknown kind `efi`") && msg.contains(badc::Subsystem::KINDS),
        "got: {msg}"
    );
}

/// `-std=` selects the GNU dialect and the edition, as gcc 16 names
/// them; any other name is rejected.
#[test]
fn dialect_selects_the_edition_and_strict_conformance() {
    assert!(parse(&["-std=gnu11", "a.c"]).front.gnu_dialect);
    assert!(!parse(&["-std=c99", "a.c"]).front.gnu_dialect);
    assert!(!parse(&["-std=iso9899:1999", "a.c"]).front.gnu_dialect);
    assert!(parse(&["--gnu", "a.c"]).front.gnu);
    // Trigraphs follow an ISO dialect before C23 unless a flag says.
    let trigraphs = |args: &[&str]| parse(args).front.compile_options("a.c").trigraphs;
    assert!(trigraphs(&["-std=c17", "a.c"]) && trigraphs(&["-std=iso9899:1999", "a.c"]));
    assert!(!trigraphs(&["a.c"]) && !trigraphs(&["-std=gnu17", "a.c"]));
    assert!(!trigraphs(&["-std=c23", "a.c"]));
    assert!(trigraphs(&["-std=gnu11", "-trigraphs", "a.c"]));
    assert!(!trigraphs(&["-std=c99", "-fno-trigraphs", "a.c"]));
    assert!(parse(&["--target=windows-x64", "--msvc", "a.c"]).front.msvc);
    let (message, _) = reject(&[X64, "--msvc", "-c", "a.c"]);
    assert!(
        message.contains("`--msvc` applies to the Windows targets"),
        "{message}"
    );
    assert!(parse(&["-nostdinc", "a.c"]).front.nostdinc);
    let lib = parse(&["-nostdlibinc", "a.c"]).front;
    assert!(lib.nostdlibinc && !lib.nostdinc);
    let edition = |s: &str| parse(&[s, "a.c"]).front.std.0;
    assert_eq!(parse(&["a.c"]).front.std.0, Some(201710));
    assert_eq!(edition("-std=gnu89"), None);
    assert_eq!(edition("-std=iso9899:199409"), Some(199409));
    assert_eq!(edition("-std=c9x"), Some(199901));
    assert_eq!(edition("-std=gnu18"), Some(201710));
    assert_eq!(edition("-std=c2x"), Some(202311));
    assert_eq!(edition("-std=iso9899:2024"), Some(202311));
    assert_eq!(edition("-std=gnu2y"), Some(202500));
    for name in ["fortran", "c95", "c24", "gnu", "c"] {
        assert_eq!(
            reject(&[&format!("-std={name}"), "a.c"]),
            (
                format!("badc: error: unknown C dialect `{name}` (-std=)"),
                1
            )
        );
    }
}

#[test]
fn an_unknown_target_is_a_command_line_error() {
    // A misspelled target is the user's input, not a broken
    // invariant, so it reports like every other rejected option.
    assert_eq!(
        reject(&["--target=linux-x86", "-c", "a.c"]),
        (
            "badc: error: unknown target `linux-x86` (--target=); badc targets \
                 `macos-aarch64`, `linux-aarch64`, `linux-x64`, `windows-x64`, \
                 `windows-arm64`, `corgos-aarch64`, `corgos-x64`, `uefi-aarch64`, \
                 `uefi-x64`, `wasm32`, `wasm32-wasi`, `wasm64`, `wasm64-wasi`"
                .to_string(),
            1
        )
    );
    assert_eq!(
        parse(&["--target=x86_64-unknown-linux-gnu", "-c", "a.c"])
            .target
            .id_str(),
        "linux-x64"
    );
    assert_eq!(
        parse(&["--target=wasm64-unknown-unknown", "-c", "a.c"])
            .target
            .id_str(),
        "wasm64"
    );
    assert_eq!(
        parse(&["--target=wasm64-wasip1", "-c", "a.c"])
            .target
            .id_str(),
        "wasm64-wasi"
    );
}

#[test]
fn quiet_and_include_tracing_are_flags_of_the_run() {
    assert!(parse(&["-q", "a.c"]).quiet);
    assert!(parse(&["--quiet", "a.c"]).quiet);
    assert!(parse(&["-H", "a.c"]).front.show_includes);
    assert!(parse(&["--show-includes", "a.c"]).front.show_includes);
    assert_eq!(parse(&["--inline-cap=7", "a.c"]).codegen.inline_cap, 7);
    assert_eq!(
        reject(&["--inline-cap=x", "a.c"]),
        (
            "badc: error: --inline-cap=N requires a non-negative integer".to_string(),
            1
        )
    );
}

/// `-Winline` reaches the emitter in the codegen options' diagnostic
/// configuration, and the diagnostic grammar's negation, ordering
/// and `-Werror=` forms apply to it.
#[test]
fn the_inline_report_follows_its_diagnostic_level() {
    use badc::diag::{Code, Level};
    let level = |args: &[&str]| {
        let cli = parse(args);
        cli.codegen
            .relocatable_options(false, false, &cli.front.diag)
            .diag
            .level(Code::INLINE)
    };
    assert_eq!(level(&["a.c"]), Level::Ignore);
    assert_eq!(level(&["-Winline", "a.c"]), Level::Warning);
    assert_eq!(level(&["-Winline", "-Wno-inline", "a.c"]), Level::Ignore);
    assert_eq!(level(&["-Werror=inline", "a.c"]), Level::Error);
    // Not a member of any group.
    assert_eq!(level(&["-Wall", "-Wextra", "a.c"]), Level::Ignore);
}

/// gcc's `-pthread`, `-pedantic` / `-pedantic-errors` and `-dM`, and the
/// Darwin driver's `-arch`, which names the macOS target's arm64 alone.
#[test]
fn gcc_and_darwin_driver_options_take_their_meanings() {
    let defines = parse(&["-pthread", "-c", "a.c"]).front.defines;
    assert!(defines.contains(&("_REENTRANT".to_string(), "1".to_string())));
    let diag = |args: &[&str]| format!("{:?}", parse(args).front.diag);
    assert_eq!(diag(&["-pedantic", "a.c"]), diag(&["-Wpedantic", "a.c"]));
    assert_eq!(
        diag(&["-pedantic-errors", "a.c"]),
        diag(&["-Werror=pedantic", "a.c"])
    );
    assert!(parse(&["-dM", "-E", "a.c"]).front.dump_macros);
    let mac = "--target=macos-aarch64";
    parse(&[mac, "-arch", "arm64", "-c", "a.c"]);
    for (args, want) in [
        (
            &[mac, "-arch", "x86_64"][..],
            "badc does not build for macOS",
        ),
        (
            &[mac, "-arch", "sparc"][..],
            "invalid arch name `-arch sparc`",
        ),
        (
            &[X64, "-arch", "x86_64"][..],
            "unsupported option `-arch` for target `linux-x64`",
        ),
    ] {
        let args = [args, &["-c", "a.c"]].concat();
        let (message, _) = reject(&args);
        assert!(message.contains(want), "{args:?}: {message}");
    }
    let hidden = parse(&["-fvisibility=hidden", "-c", "a.c"])
        .front
        .default_visibility;
    assert_eq!(hidden, Some(badc::SymVisibility::Hidden));
    let last = parse(&["-fvisibility=hidden", "-fvisibility=default", "-c", "a.c"]);
    assert_eq!(last.front.default_visibility, None);
    let (message, _) = reject(&["-fvisibility=secret", "-c", "a.c"]);
    assert!(
        message.contains("unrecognized visibility value"),
        "{message}"
    );
}

#[test]
fn help_lists_the_code_generation_link_and_debug_options() {
    for opt in [
        "-mcmodel=",
        "-mno-sse",
        "-mgeneral-regs-only",
        "-mstrict-align",
        "-mindirect-branch=",
        "-mfunction-return=",
        "-mharden-sls=",
        "-fcf-protection=",
        "-mbranch-protection=",
        "-T <script>",
        "--whole-archive",
        "--start-group",
        "--ld <args>",
        "--dump-ssa",
        "--verify-ssa",
        "--inline-cap=",
        "--dump-native-link",
        "\n  -P ",
    ] {
        assert!(USAGE.contains(opt), "--help omits `{}`", opt.trim());
    }
}

#[test]
fn used_gprs_are_cleared_only_for_native_linux() {
    let flag = "-fzero-call-used-regs=used-gpr";
    let off = "-fzero-call-used-regs=skip";
    for target in ["--target=linux-x64", "--target=linux-aarch64"] {
        let on = parse(&[target, off, flag, "-c", "a.c"]);
        assert!(on.codegen.hardening.zero_call_used_gprs);
        let off = parse(&[target, flag, off, "-c", "a.c"]);
        assert!(!off.codegen.hardening.zero_call_used_gprs);
    }
    for args in [
        ["--target=windows-x64", "-c", flag, "a.c"],
        ["--target=linux-x64", "--interp", flag, "a.c"],
    ] {
        assert!(reject(&args).0.contains("compiled Linux"));
    }
}

#[test]
fn shadow_call_stack_is_separate_from_ubsan_and_requires_an_aarch64_runtime() {
    let target = "--target=linux-aarch64";
    let scs = "-fsanitize=shadow-call-stack";
    let both = "-fsanitize=shift,shadow-call-stack";
    let on = parse(&[target, "-c", both, "-fno-sanitize=undefined", "a.c"]);
    assert!(on.codegen.hardening.shadow_call_stack);
    assert_eq!(on.front.sanitize.enabled, 0);
    let ubsan = parse(&[target, "-c", both, "-fno-sanitize=shadow-call-stack", "a.c"]);
    assert!(!ubsan.codegen.hardening.shadow_call_stack);
    assert_eq!(
        ubsan.front.sanitize.enabled,
        badc::SanitizerCheck::named("shift").unwrap()
    );
    for off in ["-fno-sanitize=all", "-fno-sanitize"] {
        let cli = parse(&[target, "-c", both, off, "a.c"]);
        assert!(!cli.codegen.hardening.shadow_call_stack);
        assert_eq!(cli.front.sanitize.enabled, 0);
    }
    assert!(
        reject(&["--target=linux-x64", "-c", scs, "a.c"])
            .0
            .contains("linux-aarch64")
    );
    assert!(reject(&[target, scs, "a.c"]).0.contains("x18"));
    assert!(reject(&[target, "--interp", scs, "a.c"]).0.contains("x18"));
}

/// `all` names every check where checks are turned off, trapped or
/// recovered, `bounds-strict` included. It turns no check on, so
/// `-fsanitize=all` is an error that lists the checks and groups. A bare
/// `-fsanitize-trap` is `-fsanitize-trap=all`.
#[test]
fn sanitize_all_names_every_check_and_enables_none() {
    let every = (badc::SanitizerCheck::ALL.iter()).fold(0, |m, c| m | c.bit());
    let strict = badc::SanitizerCheck::named("bounds-strict").unwrap();
    let (message, _) = reject(&["-fsanitize=all", "a.c"]);
    assert!(
        message.starts_with("badc: error: -fsanitize=all"),
        "{message}"
    );
    for name in [
        "bounds-strict",
        "returns-nonnull-attribute",
        "undefined",
        "integer",
    ] {
        assert!(message.contains(name), "{name}: {message}");
    }
    let off = parse(&["-fsanitize=bounds-strict", "-fno-sanitize=all", "a.c"]);
    assert_eq!(off.front.sanitize.enabled, 0);
    for trap in [
        "-fsanitize-trap=all",
        "-fsanitize-trap",
        "-fsanitize-undefined-trap-on-error",
    ] {
        let cli = parse(&["-fsanitize=undefined,bounds-strict", trap, "a.c"]);
        assert_eq!(cli.front.sanitize.trap & every, every, "{trap}");
    }
    let abort = parse(&[
        "-fsanitize=bounds-strict",
        "-fno-sanitize-recover=all",
        "a.c",
    ]);
    assert_eq!(abort.front.sanitize.recover & strict, 0);
}

/// `-march=native` reads each extension of the x86-64-v3 baseline from
/// the host; one the map does not know reads as absent and the option
/// fails on every CPU.
#[cfg(target_arch = "x86_64")]
#[test]
fn the_host_map_reads_every_baseline_extension() {
    for name in badc::X86Features::baseline_names() {
        assert!(host_x86_ext(name).is_some(), "{name}");
    }
}

/// gcc's `-finline-stringops[=fn,...]`: bare, every function; a list,
/// those; `-fno-inline-stringops[=fn,...]` takes them out, in order. A
/// name outside the four is refused.
#[test]
fn inline_stringops_takes_gcc_lists() {
    use badc::InlineStringOps as S;
    let named = |n| S::named(n).unwrap();
    let ops = |args: &[&str]| parse(args).front.inline_stringops;
    assert_eq!(ops(&["-finline-stringops", "a.c"]), S::ALL);
    assert_eq!(ops(&["-finline-stringops=memset", "a.c"]), named("memset"));
    assert_eq!(
        ops(&[
            "-finline-stringops=memset,memcpy",
            "-fno-inline-stringops=memset",
            "a.c"
        ]),
        named("memcpy")
    );
    assert_eq!(
        ops(&["-finline-stringops", "-fno-inline-stringops", "a.c"]),
        S::default()
    );
    let (message, _) = reject(&["-finline-stringops=strlen", "a.c"]);
    assert!(message.contains("strlen"), "{message}");
}

#[test]
fn aliasing_fast_math_isysroot_and_target_spellings() {
    // `-fno-strict-aliasing` is a no-op because aliasing is not assumed;
    // `-fno-fast-math` clears a `Fast` FP contract without disturbing an
    // explicit `Off`.
    let _ = parse(&["-fno-strict-aliasing", "a.c"]);
    assert_eq!(
        parse(&["-ffp-contract=fast", "-fno-fast-math", "a.c"])
            .front
            .fp_contract,
        badc::FpContract::On
    );
    assert_eq!(
        parse(&["-ffp-contract=off", "-fno-fast-math", "a.c"])
            .front
            .fp_contract,
        badc::FpContract::Off
    );

    // `-isysroot <dir>` aliases `--sysroot <dir>`.
    assert_eq!(
        parse(&["-isysroot", "/sdk", "a.c"]).sysroot.as_deref(),
        Some(std::path::Path::new("/sdk"))
    );
    assert!(reject(&["a.c", "-isysroot"]).0.contains("-isysroot"));

    // `-target <spec>` and `--target <spec>` alias `--target=<spec>`, and
    // Clang's versioned Darwin triples map to `macos-aarch64`.
    for spec in [
        "aarch64-apple-macosx12.0.0",
        "aarch64-apple-macos15",
        "aarch64-apple-darwin24.1",
        "arm64-apple-macosx14.5",
        "arm64-apple-darwin",
    ] {
        assert_eq!(
            parse(&["-target", spec, "-c", "a.c"]).target.id_str(),
            "macos-aarch64",
            "{spec}"
        );
    }
    assert_eq!(
        parse(&["--target", "linux-x64", "-c", "a.c"])
            .target
            .id_str(),
        "linux-x64"
    );
    assert!(
        reject(&["-target", "aarch64-apple-macosxfoo", "-c", "a.c"])
            .0
            .contains("unknown target")
    );
    assert!(reject(&["a.c", "-target"]).0.contains("-target"));
}

#[cfg(feature = "modula2")]
#[test]
fn modula2_extensions_select_the_frontend() {
    use SourceKind::{Asm, C, Modula2};
    let cli = parse(&[
        "-c",
        "a.c",
        "b.s",
        "c.mod",
        "D.MOD",
        "e.m2",
        "f.mi",
        "g.def",
        "H.DEF",
        "i.md",
        "-xc",
        "j.mod",
        "-x",
        "modula2-pim",
        "k.txt",
        "-x",
        "none",
        "l.c",
    ]);
    let c = C {
        preprocessed: false,
    };
    let asm = Asm { preprocess: false };
    let m2 = Modula2 { dialect: None };
    let m2_pim = Modula2 {
        dialect: Some(badc::m2::Dialect::Pim),
    };
    assert!(cli.front.source_kind("a.c") == c);
    assert!(cli.front.source_kind("b.s") == asm);
    for p in ["c.mod", "D.MOD", "e.m2", "f.mi", "g.def", "H.DEF", "i.md"] {
        assert!(cli.front.source_kind(p) == m2, "{p}");
    }
    assert!(cli.front.source_kind("j.mod") == c);
    assert!(cli.front.source_kind("k.txt") == m2_pim);
    assert!(cli.front.source_kind("l.c") == c);
    let cli = parse(&["--m2-dialect=gm2-pim", "a.mod"]);
    assert_eq!(cli.front.m2_dialect, badc::m2::Dialect::Gm2Pim);
    assert!(reject(&["--m2-dialect=gnu", "a.mod"]).0.contains("gm2-iso"));
}

#[cfg(feature = "modula2")]
#[test]
fn implied_and_explicit_dialects_must_agree() {
    for args in [
        &["-x", "m2-pim", "--m2-dialect=iso", "-"][..],
        &["--m2-dialect=gm2-pim", "-x", "modula2-pim", "-"],
        &["-x", "modula2-iso", "a", "-x", "m2-pim", "b"],
    ] {
        assert!(reject(args).0.contains("conflicting Modula-2 dialects"));
    }
    let cli = parse(&["-x", "m2-pim", "--m2-dialect=pim", "-"]);
    assert_eq!(cli.front.m2_dialect, badc::m2::Dialect::Pim);
}

#[test]
fn help_lists_the_enabled_language_options() {
    assert!(USAGE.contains("(nt), driver, efi_application"));
    for (enabled, spelling) in [
        (cfg!(feature = "modula2"), "m2-pim"),
        (cfg!(feature = "hare"), "-x hare"),
        (cfg!(feature = "c3"), "A failed `!!` still traps"),
        (cfg!(feature = "zig"), "-x zig"),
        (cfg!(feature = "fortran"), "fortran-fixed-cpp-input"),
    ] {
        assert_eq!(USAGE.contains(spelling), enabled, "{spelling}");
    }
}
