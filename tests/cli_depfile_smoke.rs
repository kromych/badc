//! End-to-end tests for the `-M` dependency-output flag family,
//! exercised through the actual badc binary.
//!
//! The expected text is gcc's, observed from gcc 16.1.1 on a Linux
//! host: the source is always the first prerequisite, the rule's
//! default target is the source's base name with its suffix replaced
//! by `.o` (directory components dropped), `-MD` / `-MMD` take the
//! rule name from `-o` -- except under `-E`, where `-o` names the
//! preprocessed text -- while the `-Wp,` spellings keep the default,
//! lists wrap past column 72 onto ` \`-continued lines, and `-MP`
//! appends one empty rule per prerequisite after the source with no
//! blank lines between them.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

/// A temp directory holding `main.c` -> `a.h` -> `sub/deep.h`, plus
/// `b.h`. `main.c` includes `a.h` then `b.h`.
fn fixture(name: &str) -> TempDir {
    let dir = TempDir::new(&format!("badc-dep-test-{name}"));
    std::fs::create_dir_all(dir.join("sub")).expect("create sub dir");
    std::fs::create_dir_all(dir.join("obj")).expect("create obj dir");
    write(&dir, "sub/deep.h", "int deep;\n");
    write(&dir, "a.h", "#include \"sub/deep.h\"\nint a;\n");
    write(&dir, "b.h", "int b;\n");
    write(
        &dir,
        "main.c",
        "#include \"a.h\"\n#include \"b.h\"\nint main(void){return 0;}\n",
    );
    dir
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).expect("write file");
    p
}

/// Run badc in `dir` and return stdout, requiring success.
fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(badc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn badc");
    assert!(
        out.status.success(),
        "badc {args:?} failed: status={} stderr={:?}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Run badc in `dir` and return stderr, requiring failure.
fn run_fail(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(badc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn badc");
    assert!(
        !out.status.success(),
        "badc {args:?} unexpectedly succeeded"
    );
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Run badc in `dir` and return stderr, requiring success.
fn run_stderr(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(badc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn badc");
    assert!(
        out.status.success(),
        "badc {args:?} failed: status={} stderr={:?}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
}

/// The prerequisites of a one-rule dependency file, unwrapping the
/// ` \`-continued lines. Order is not asserted: they are emitted in
/// include order, but a set comparison is what makes the file
/// equivalent for make's purposes.
fn prereqs(text: &str) -> Vec<String> {
    let rule = text
        .split('\n')
        .take_while(|l| !l.is_empty())
        .collect::<Vec<_>>();
    let joined = rule.join(" ").replace(" \\", " ");
    let (_, rhs) = joined.split_once(':').expect("rule has a colon");
    let mut v: Vec<String> = rhs.split_whitespace().map(str::to_string).collect();
    v.sort();
    v
}

#[test]
fn framework_headers_are_user_dependencies_after_the_include_paths() {
    let dir = fixture("framework");
    for d in [
        "first/Kit.framework/Headers/sub",
        "first/Kit.framework/PrivateHeaders",
        "second/Kit.framework/Headers",
        "inc/Kit",
    ] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    write(
        &dir,
        "first/Kit.framework/Headers/Api.h",
        "#include_next <Kit/Api.h>\n",
    );
    write(
        &dir,
        "first/Kit.framework/PrivateHeaders/Api.h",
        "#error private before public\n",
    );
    write(
        &dir,
        "first/Kit.framework/PrivateHeaders/Detail.h",
        "#define DETAIL 5\n",
    );
    write(
        &dir,
        "first/Kit.framework/Headers/sub/Sub.h",
        "#define SUB 2\n",
    );
    write(
        &dir,
        "second/Kit.framework/Headers/Api.h",
        "#define API 3\n",
    );
    write(&dir, "inc/Kit/Api.h", "#define API 7\n");
    write(
        &dir,
        "main.c",
        r#"
        #if !__has_include(<Kit/Detail.h>) || __has_include(<Kit/Missing.h>)
        #error wrong framework lookup
        #endif
        #include <Kit/Api.h>
        #include "Kit/Detail.h"
        #include <Kit/sub/Sub.h>
        int value = API + DETAIL + SUB;
    "#,
    );
    let deps = run(
        &dir,
        &["-MM", "-nostdinc", "-Ffirst", "-F", "second", "main.c"],
    );
    assert_eq!(
        prereqs(&deps),
        [
            "first/Kit.framework/Headers/Api.h",
            "first/Kit.framework/Headers/sub/Sub.h",
            "first/Kit.framework/PrivateHeaders/Detail.h",
            "main.c",
            "second/Kit.framework/Headers/Api.h"
        ]
    );
    let out = run(&dir, &["-E", "-Ffirst", "-Iinc", "main.c"]);
    assert!(out.contains("7 + 5 + 2"), "{out}");
    let err = run_fail(&dir, &["-E", "-Wl,-F,first", "main.c"]);
    assert!(err.contains("wrong framework lookup"), "{err}");
}

/// As clang has it, a header of a framework names those of the frameworks
/// inside the outermost one, and only where no search path has them.
#[test]
fn a_framework_header_finds_the_frameworks_inside_its_own() {
    let dir = fixture("subframework");
    let files = [
        (
            "fw/Outer.framework/Headers/Outer.h",
            "#include <One/One.h>\n#include <Two/Private.h>\n",
        ),
        (
            "fw/Outer.framework/Frameworks/One.framework/Headers/One.h",
            "#include <Two/Two.h>\n#if __has_include_next(<One/One.h>)\n#error found again\n#endif\n\
             #define ONE 1\n",
        ),
        (
            "fw/Outer.framework/Frameworks/Two.framework/Headers/Two.h",
            "#define TWO 20\n",
        ),
        (
            "fw/Outer.framework/Frameworks/Two.framework/PrivateHeaders/Private.h",
            "#define PRIVATE 300\n",
        ),
        ("inc/Two/Two.h", "#define TWO 7\n"),
        (
            "sub.c",
            "#if __has_include(<One/One.h>)\n#error found outside the framework\n#endif\n\
             #include <Outer/Outer.h>\nint value = ONE + TWO + PRIVATE;\n",
        ),
    ];
    for (name, text) in files {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        write(&dir, name, text);
    }
    let out = run(&dir, &["-E", "-F", "fw", "sub.c"]);
    assert!(out.contains("1 + 20 + 300"), "{out}");
    let out = run(&dir, &["-E", "-F", "fw", "-Iinc", "sub.c"]);
    assert!(out.contains("1 + 7 + 300"), "{out}");
}

#[test]
fn dash_m_writes_the_rule_to_stdout_and_compiles_nothing() {
    let dir = fixture("m-stdout");
    let out = run(&dir, &["-MM", "main.c"]);
    assert_eq!(out, "main.o: main.c a.h sub/deep.h b.h\n");
    // No object, no executable: `-M` / `-MM` stop after preprocessing.
    for stray in ["main.o", "a.out"] {
        assert!(
            !dir.join(stray).exists(),
            "-MM must not emit {stray}: {:?}",
            std::fs::read_dir(&dir).unwrap().count()
        );
    }
}

/// The unused-binding warnings take the split `-MM` does: a header the
/// unit's directory or `-I` supplied is the project's and its bindings are
/// reported at their own file; the bundled headers and an `-isystem`
/// directory's are system headers and are not. An unused `inline` function
/// is reported nowhere.
#[test]
fn unused_binding_warnings_cover_the_projects_headers_only() {
    let dir = TempDir::new("badc-dep-test-unused");
    std::fs::create_dir_all(dir.join("inc")).expect("create inc dir");
    std::fs::create_dir_all(dir.join("sys")).expect("create sys dir");
    write(
        &dir,
        "sys/lib.h",
        "static int sf(int sp) { int sv; return 2; }\n",
    );
    write(
        &dir,
        "inc/proj.h",
        "static inline int hi(int unused_p) { return 1; }\n\
         static int hs(void) { return 2; }\n\
         int hdef(int hp) { int hv; return 3; }\n",
    );
    write(
        &dir,
        "main.c",
        "#include \"proj.h\"\n#include <stdio.h>\n#include <lib.h>\n\
         static inline int mi(void) { return 4; }\n\
         int main(int argc, char **argv) { return 0; }\n",
    );
    let args = [
        "-Wall", "-Wextra", "-Iinc", "-isystem", "sys", "-c", "main.c", "-o", "main.o",
    ];
    let err = run_stderr(&dir, &args);
    for want in [
        "inc/proj.h:1:26: warning: unused parameter `unused_p`",
        "inc/proj.h:2:12: warning: unused function `hs`",
        "inc/proj.h:3:14: warning: unused parameter `hp`",
        "inc/proj.h:3:24: warning: unused variable `hv`",
        "main.c:5:14: warning: unused parameter `argc`",
    ] {
        assert!(err.contains(want), "{want}: {err}");
    }
    assert!(!err.contains("`mi`"), "{err}");
    for line in err.lines().filter(|l| l.contains(": warning: ")) {
        assert!(
            line.starts_with("main.c:") || line.starts_with("inc/proj.h:"),
            "{line}"
        );
    }
    let deps = run(&dir, &["-Iinc", "-isystem", "sys", "-MM", "main.c"]);
    assert_eq!(
        prereqs(&deps),
        vec!["inc/proj.h".to_string(), "main.c".to_string()]
    );
}

/// A system header's warnings are suppressed, the preprocessor's and the
/// compiler's alike, but `#warning`; the same lines in a project header
/// warn.
#[test]
fn a_system_headers_warnings_are_suppressed_but_warning_directives() {
    let dir = TempDir::new("badc-dep-test-system-warnings");
    std::fs::create_dir_all(dir.join("inc")).expect("create inc dir");
    std::fs::create_dir_all(dir.join("sys")).expect("create sys dir");
    let body = "#pragma deprecated(old_name)\n\
                #pragma intrinsic(no_such_builtin)\n\
                typedef __declspec(dllimport) int (*hook)(void);\n\
                #warning from the header\n";
    write(&dir, "sys/sysnoisy.h", body);
    write(&dir, "inc/projnoisy.h", body);
    write(
        &dir,
        "main.c",
        "#include <sysnoisy.h>\n#include \"projnoisy.h\"\nint main(void) { return 0; }\n",
    );
    let args = [
        "--target=windows-x64",
        "-Iinc",
        "-isystem",
        "sys",
        "-c",
        "main.c",
        "-o",
        "main.o",
    ];
    let err = run_stderr(&dir, &args);
    let warnings: Vec<&str> = (err.lines())
        .filter(|l| l.contains(": warning: "))
        .map(|l| l.split(": warning: ").next().unwrap())
        .collect();
    assert_eq!(
        warnings,
        [
            "sys/sysnoisy.h:4",
            "inc/projnoisy.h:1",
            "inc/projnoisy.h:4",
            "inc/projnoisy.h:3:20",
            "inc/projnoisy.h:2"
        ],
        "{err}"
    );
}

#[test]
fn dash_m_lists_system_headers_that_dash_mm_drops() {
    let dir = fixture("m-vs-mm");
    // badc's system set is its own header set plus the system
    // fallback directories. `-M` may add entries from it (the
    // auto-included builtins header when badc runs from its source
    // tree); `-MM` keeps only user headers, and never fewer.
    let m = prereqs(&run(&dir, &["-M", "main.c"]));
    let mm = prereqs(&run(&dir, &["-MM", "main.c"]));
    for p in &mm {
        assert!(m.contains(p), "-M must be a superset of -MM: {p} missing");
    }
    assert_eq!(
        mm,
        vec!["a.h", "b.h", "main.c", "sub/deep.h"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
}

#[test]
fn dash_mt_is_verbatim_and_dash_mq_quotes_for_make() {
    let dir = fixture("mt-mq");
    assert!(run(&dir, &["-MM", "-MT", "my/target.o", "main.c"]).starts_with("my/target.o:"));
    assert!(run(&dir, &["-MM", "-MT", "a$b.o", "main.c"]).starts_with("a$b.o:"));
    assert!(run(&dir, &["-MM", "-MQ", "a$b.o", "main.c"]).starts_with("a$$b.o:"));
    // Both forms accumulate and share one colon.
    assert!(run(&dir, &["-MM", "-MT", "t1.o", "-MT", "t2.o", "main.c"]).starts_with("t1.o t2.o: "));
    assert!(
        run(&dir, &["-MM", "-MT", "t1.o", "-MQ", "t$2.o", "main.c"]).starts_with("t1.o t$$2.o: ")
    );
}

#[test]
fn dash_mp_adds_an_empty_rule_per_prerequisite_after_the_source() {
    let dir = fixture("mp");
    let out = run(&dir, &["-MM", "-MP", "main.c"]);
    assert_eq!(
        out,
        "main.o: main.c a.h sub/deep.h b.h\na.h:\nsub/deep.h:\nb.h:\n"
    );
    // A unit with no headers gets no phony block at all.
    write(&dir, "lone.c", "int lone;\n");
    assert_eq!(run(&dir, &["-MM", "-MP", "lone.c"]), "lone.o: lone.c\n");
}

#[test]
fn dash_mf_names_the_output_and_leaves_stdout_empty() {
    let dir = fixture("mf");
    assert_eq!(run(&dir, &["-MM", "-MF", "out1.d", "main.c"]), "");
    assert_eq!(read(&dir, "out1.d"), "main.o: main.c a.h sub/deep.h b.h\n");
    // `-M` / `-MM` also honor `-o` as the dependency output.
    assert_eq!(run(&dir, &["-MM", "-o", "out2.d", "main.c"]), "");
    assert_eq!(read(&dir, "out2.d"), "main.o: main.c a.h sub/deep.h b.h\n");
}

#[test]
fn dash_mmd_compiles_and_names_the_file_and_rule_after_the_object() {
    let dir = fixture("mmd");
    run(&dir, &["-q", "-c", "-MMD", "-o", "obj/main.o", "main.c"]);
    assert!(dir.join("obj/main.o").is_file(), "-MMD must still compile");
    assert_eq!(
        read(&dir, "obj/main.d"),
        "obj/main.o: main.c a.h sub/deep.h b.h\n"
    );
    // Without `-o` the file is the source base name in the current
    // directory and the rule takes the base-name default.
    run(&dir, &["-q", "-c", "-MMD", "main.c"]);
    assert_eq!(read(&dir, "main.d"), "main.o: main.c a.h sub/deep.h b.h\n");
    // `-MF` overrides the derived path, the rule name still from `-o`.
    run(
        &dir,
        &[
            "-q",
            "-c",
            "-MMD",
            "-MF",
            "custom.d",
            "-o",
            "obj/main.o",
            "main.c",
        ],
    );
    assert_eq!(
        read(&dir, "custom.d"),
        "obj/main.o: main.c a.h sub/deep.h b.h\n"
    );
}

/// `-E` produces a translation unit's expansion, which is enough for
/// `-MD` / `-MMD` to describe: the run preprocesses and writes the rule.
/// The dependency file is named as it is for a compile -- `-MF` and the
/// `-Wp,` payload first, else `-o` with a `.d` suffix, else the source base
/// name -- but `-o` names the preprocessed text here, not an object, so the
/// rule keeps the default target rather than naming it.
#[test]
fn dash_e_writes_the_rule_and_preprocesses() {
    let dir = fixture("dumppp");
    let out = run(&dir, &["-q", "-E", "-Wp,-MMD,pp.d", "main.c", "-o", "pp.i"]);
    let text = read(&dir, "pp.i");
    assert!(text.contains("int main(void)"), "-E must expand: {text}");
    assert!(out.is_empty(), "-o takes the expansion off stdout: {out:?}");
    assert_eq!(read(&dir, "pp.d"), "main.o: main.c a.h sub/deep.h b.h\n");
    // `-o` with no `-MF` names the file, never the rule.
    run(&dir, &["-q", "-E", "-MMD", "main.c", "-o", "obj/pp.i"]);
    assert_eq!(
        read(&dir, "obj/pp.d"),
        "main.o: main.c a.h sub/deep.h b.h\n"
    );
    // Without `-o` the source base name does.
    run(&dir, &["-q", "-E", "-MMD", "main.c"]);
    assert_eq!(read(&dir, "main.d"), "main.o: main.c a.h sub/deep.h b.h\n");
}

/// Under `-E`, `-o` names the file the expansion is written to and `-o -`
/// names stdout; without `-o` it goes to stdout. One output stream holds
/// one expansion, so `-o` with several sources is refused.
#[test]
fn dash_e_writes_the_expansion_to_the_o_operand() {
    let dir = fixture("dumppp-o");
    let streamed = run(&dir, &["-q", "-E", "main.c"]);
    assert!(streamed.contains("int main(void)"), "{streamed}");

    let out = run(&dir, &["-q", "-E", "main.c", "-o", "pp.i"]);
    assert!(out.is_empty(), "expansion stayed on stdout: {out:?}");
    assert_eq!(read(&dir, "pp.i"), streamed);

    // A `-` operand is the stream, not a file of that name.
    assert_eq!(run(&dir, &["-q", "-E", "main.c", "-o", "-"]), streamed);
    assert!(!dir.join("-").exists(), "`-o -` wrote a file named `-`");

    write(&dir, "other.c", "int other(void){return 1;}\n");
    let err = run_fail(&dir, &["-q", "-E", "main.c", "other.c", "-o", "both.i"]);
    assert!(err.contains("requires exactly one source input"), "{err}");
    assert!(!dir.join("both.i").exists(), "refused run wrote its output");
}

#[test]
fn wp_spellings_carry_the_path_and_keep_the_default_rule_name() {
    let dir = fixture("wp");
    // `-Wp,-MMD,file`: the payload reaches the preprocessor directly, so
    // `-o` does not name the rule.
    run(
        &dir,
        &["-q", "-c", "-Wp,-MMD,dep3.d", "-o", "obj/main.o", "main.c"],
    );
    assert!(
        dir.join("obj/main.o").is_file(),
        "-Wp,-MMD must still compile"
    );
    assert_eq!(read(&dir, "dep3.d"), "main.o: main.c a.h sub/deep.h b.h\n");
    // A dot-prefixed name works the same.
    run(
        &dir,
        &[
            "-q",
            "-c",
            "-Wp,-MMD,obj/.main.o.d",
            "-o",
            "obj/main.o",
            "main.c",
        ],
    );
    assert_eq!(
        read(&dir, "obj/.main.o.d"),
        "main.o: main.c a.h sub/deep.h b.h\n"
    );
    // An explicit `-MT` still wins over the default.
    run(
        &dir,
        &[
            "-q",
            "-c",
            "-Wp,-MMD,dep5.d",
            "-MT",
            "lib/t.o",
            "-o",
            "obj/main.o",
            "main.c",
        ],
    );
    assert!(read(&dir, "dep5.d").starts_with("lib/t.o: "));
    // `-Wp,-MD,` is the system-header-including spelling.
    run(
        &dir,
        &["-q", "-c", "-Wp,-MD,dep4.d", "-o", "obj/main.o", "main.c"],
    );
    let md = prereqs(&read(&dir, "dep4.d"));
    for p in ["main.c", "a.h", "b.h", "sub/deep.h"] {
        assert!(md.contains(&p.to_string()), "-Wp,-MD must list {p}");
    }
}

#[test]
fn long_prerequisite_lists_wrap_at_column_72() {
    let dir = fixture("wrap");
    // `T: w1.c haaaaaaa.h ` leaves the column at 18, so a 54-char
    // name lands exactly on 72 and stays while a 55-char one wraps.
    let h1 = "haaaaaaa.h";
    let fits = format!("{}.h", "b".repeat(52));
    let wraps = format!("{}.h", "b".repeat(53));
    for n in [h1, fits.as_str(), wraps.as_str()] {
        write(&dir, n, "int x;\n");
    }
    write(
        &dir,
        "w1.c",
        &format!("#include \"{h1}\"\n#include \"{fits}\"\n"),
    );
    write(
        &dir,
        "w2.c",
        &format!("#include \"{h1}\"\n#include \"{wraps}\"\n"),
    );
    assert_eq!(
        run(&dir, &["-MM", "-MT", "T", "w1.c"]),
        format!("T: w1.c {h1} {fits}\n")
    );
    assert_eq!(
        run(&dir, &["-MM", "-MT", "T", "w2.c"]),
        format!("T: w2.c {h1} \\\n {wraps}\n")
    );
    // A name longer than the bound sits alone rather than being split.
    let huge = format!("{}.h", "c".repeat(96));
    write(&dir, &huge, "int x;\n");
    write(&dir, "w3.c", &format!("#include \"{huge}\"\n"));
    assert_eq!(
        run(&dir, &["-MM", "-MT", "T", "w3.c"]),
        format!("T: w3.c \\\n {huge}\n")
    );
}

#[test]
fn a_missing_header_fails_the_run_and_writes_no_file() {
    let dir = fixture("missing");
    write(&dir, "bad.c", "#include \"nope.h\"\nint x;\n");
    let out = Command::new(badc())
        .args(["-MM", "-MF", "bad.d", "bad.c"])
        .current_dir(&dir)
        .output()
        .expect("spawn badc");
    assert!(!out.status.success(), "an unresolved include must fail");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("nope.h"),
        "the diagnostic must name the header"
    );
    assert!(
        !dir.join("bad.d").exists(),
        "no dependency file for a failed preprocess"
    );
}

#[test]
fn one_dependency_file_cannot_describe_several_units() {
    let dir = fixture("multi");
    write(&dir, "second.c", "int second;\n");
    let out = Command::new(badc())
        .args(["-c", "-MMD", "-MF", "one.d", "main.c", "second.c"])
        .current_dir(&dir)
        .output()
        .expect("spawn badc");
    assert!(
        !out.status.success(),
        "-MF with two sources must be refused"
    );
    // Without the shared file each unit names its own, which is fine.
    run(&dir, &["-q", "-c", "-MMD", "main.c", "second.c"]);
    assert_eq!(read(&dir, "main.d"), "main.o: main.c a.h sub/deep.h b.h\n");
    assert_eq!(read(&dir, "second.d"), "second.o: second.c\n");
}

#[test]
fn dep_output_is_refused_where_it_would_write_nothing() {
    let dir = fixture("no-tu-output");
    // `--ar` bundles objects rather than describing a compile, so
    // `-MMD` there must say so instead of being dropped.
    let out = Command::new(badc())
        .args(["--ar", "-MMD", "-o", "out.a", "main.c"])
        .current_dir(&dir)
        .output()
        .expect("spawn badc");
    assert!(!out.status.success(), "-MMD with --ar must be refused");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--ar"),
        "the diagnostic must name the mode"
    );
    // `-M` still works there: it describes the source, not the output.
    assert_eq!(
        run(&dir, &["--ar", "-M" /* stdout */, "-MM", "main.c"]),
        "main.o: main.c a.h sub/deep.h b.h\n"
    );
}

#[test]
fn an_unsupported_wp_payload_is_rejected_rather_than_dropped() {
    let dir = fixture("wp-unknown");
    let out = Command::new(badc())
        .args(["-c", "-Wp,-fno-such-thing", "main.c"])
        .current_dir(&dir)
        .output()
        .expect("spawn badc");
    assert!(!out.status.success(), "an unknown -Wp, payload must fail");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("-fno-such-thing"),
        "the diagnostic must name the piece it does not implement"
    );
}

/// `-O` predefines `__OPTIMIZE__` for the compile, so the rule is computed
/// under it too: conditional inclusion that tests it names the header the
/// compile reads.
#[test]
fn the_rule_is_computed_under_the_predefines_dash_o_implies() {
    let dir = fixture("dash-o");
    std::fs::create_dir_all(dir.join("inc")).expect("create inc dir");
    write(&dir, "inc/opt_only.h", "int opt_only;\n");
    write(&dir, "inc/dbg_only.h", "int dbg_only;\n");
    write(
        &dir,
        "dep.c",
        "#ifdef __OPTIMIZE__\n#include \"opt_only.h\"\n#else\n#include \"dbg_only.h\"\n#endif\n\
         int main(void){return 0;}\n",
    );
    let has = |v: &[String], n: &str| v.iter().any(|p| p == n);
    for flag in ["-M", "-MM"] {
        let opt = prereqs(&run(&dir, &["-O", flag, "-Iinc", "dep.c"]));
        assert!(has(&opt, "inc/opt_only.h"), "{flag} -O: {opt:?}");
        assert!(!has(&opt, "inc/dbg_only.h"), "{flag} -O: {opt:?}");
        let dbg = prereqs(&run(&dir, &[flag, "-Iinc", "dep.c"]));
        assert!(has(&dbg, "inc/dbg_only.h"), "{flag}: {dbg:?}");
        assert!(!has(&dbg, "inc/opt_only.h"), "{flag}: {dbg:?}");
    }
}

/// `-H` prints the include trace under `-E` too, on stderr, whether the
/// preprocessed text goes to stdout or to `-o`.
#[test]
fn show_includes_prints_the_trace_under_dash_e() {
    let dir = fixture("h-dash-e");
    std::fs::create_dir_all(dir.join("inc")).expect("create inc dir");
    write(&dir, "inc/a.h", "#include \"b.h\"\n");
    write(&dir, "inc/b.h", "int b;\n");
    write(
        &dir,
        "e.c",
        "#include \"inc/a.h\"\nint main(void){return 0;}\n",
    );
    for out in [&["-o", "e.i"][..], &[]] {
        let args: Vec<&str> = ["-H", "-E", "e.c"]
            .iter()
            .copied()
            .chain(out.iter().copied())
            .collect();
        let err = run_stderr(&dir, &args);
        let lines: Vec<&str> = err.lines().collect();
        assert!(
            lines.contains(&". inc/a.h") && lines.contains(&".. inc/b.h"),
            "{out:?}: {err}"
        );
    }
}

#[test]
fn show_includes_names_the_resolved_path() {
    // `-H` names the path each include opened: two spellings of
    // one file print the same line, and the `-I` directory that served
    // a header is visible in it.
    let dir = fixture("h-path");
    std::fs::create_dir_all(dir.join("inc/deep")).expect("create inc dir");
    write(&dir, "inc/deep/d.h", "int d;\n");
    write(
        &dir,
        "h.c",
        "#include \"deep/d.h\"\n#include \"inc/deep/d.h\"\nint main(void){return 0;}\n",
    );
    let err = run_stderr(&dir, &["-H", "-Iinc", "-c", "h.c", "-o", "obj/h.o"]);
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines.iter().filter(|l| **l == ". inc/deep/d.h").count(),
        2,
        "{err}"
    );
    assert!(!lines.contains(&". deep/d.h"), "{err}");
}

/// A reader that closes the pipe early ends the run as it ends a C
/// program: by `SIGPIPE`, or, where the failed write returns
/// before the signal is taken (macOS, other hosts), with a failure status
/// and no message; never with a panic report.
#[test]
fn a_closed_output_pipe_ends_the_run_without_a_panic() {
    let dir = fixture("closed-pipe");
    // Far more text than a pipe buffers once its reader is gone.
    write(&dir, "big.c", &"int x;\n".repeat(200_000));
    let mut child = Command::new(badc())
        .args(["-E", "big.c"])
        .current_dir(&dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn badc");
    drop(child.stdout.take());
    let out = child.wait_with_output().expect("wait for badc");
    let err = String::from_utf8_lossy(&out.stderr);
    #[cfg(unix)]
    let by_signal = std::os::unix::process::ExitStatusExt::signal(&out.status) == Some(13);
    #[cfg(not(unix))]
    let by_signal = false;
    assert!(
        by_signal || out.status.code() == Some(1) && err.is_empty(),
        "{} {err}",
        out.status
    );
}
