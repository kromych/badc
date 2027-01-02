//! CLI integration tests for C3 (`.c3` / `.c3i`) compilation, execution,
//! multi-module imports, and mixed C + C3 single-command linking.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

mod common;
use common::TempDir;

fn badc() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    cmd
}

fn exe_path(dir: &std::path::Path, stem: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{stem}.exe"))
    } else {
        dir.join(stem)
    }
}

#[test]
fn c3_reflected_method_signatures_resolve_before_struct_layout() {
    let dir = TempDir::new("badc-c3-reflect-methods");
    let check = |method: &str| {
        let src = format!(
            r#"module data;
struct Data {{ int v; }}
alias Params = $Typefrom($Typeof(Data.apply)::param_struct);
struct Packet {{ Params args; }}
{method}
$assert Params::members.len == 2;
$assert Params::members[0].name == "self";
$assert Params::members[0].type == Data*;
$assert Params::members[1].name == "value";
$assert Params == $Typeof(Data.apply)::param_struct;
"#
        );
        std::fs::write(dir.join("data.c3"), src).unwrap();
        badc()
            .current_dir(&dir)
            .args(["-fsyntax-only", "--c3-no-stdlib", "data.c3"])
            .output()
            .unwrap()
    };
    let ok = check("fn void Data.apply(&self, int value) {}");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let bad = check("fn void Data.apply(&self, Missing value) {}");
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(
        !bad.status.success() && err.contains("unknown type `Missing`"),
        "{err}"
    );
    assert_eq!(err.matches("unknown type `Missing`").count(), 1, "{err}");
    let off = check("fn void Data.apply(&self, int value) @if(false) {}");
    assert!(!off.status.success());
    assert!(String::from_utf8_lossy(&off.stderr).contains("Data.apply"));
}

#[test]
fn c3_typeof_reports_the_recursive_field_in_its_own_declaration() {
    let dir = TempDir::new("badc-c3-field-typeof");
    let check = |source: &str| {
        std::fs::write(dir.join("fields.c3"), source).unwrap();
        badc()
            .current_dir(&dir)
            .args(["-fsyntax-only", "--c3-no-stdlib", "fields.c3"])
            .output()
            .unwrap()
    };
    let bad = check(
        "module fields;\nfn Foo foo() => (Foo){};\nfn Bar bar() => (Bar){};\n\
         struct Bar {\n    $Typeof(foo().foo)\n    bar;\n}\n\
         struct Foo { $Typeof(bar().bar) foo; }",
    );
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(!bad.status.success());
    assert!(
        err.contains("fields.c3:6:5: error: Recursive definition of 'bar'."),
        "{err}"
    );
    assert_eq!(err.matches("error:").count(), 1, "{err}");
    let ok = check(
        "module fields; fn Cell read() => (Cell){};\n\
         struct Cell { short value; $Typeof(read().value) copy; }\n\
         $assert Cell::size == 4;",
    );
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

#[test]
fn c3_duplicate_globals_report_both_declarations_in_each_object_mode() {
    let dir = TempDir::new("badc-c3-duplicate-global");
    std::fs::write(dir.join("a.c3"), "module t::one;\nfn int f() => 1;\n").unwrap();
    std::fs::write(dir.join("b.c3"), "module t::game;\n\nextern int shared;\n").unwrap();
    std::fs::write(
        dir.join("c.c3"),
        "module t::game;\n\n\nextern int shared;\n",
    )
    .unwrap();
    for combined in [true, false] {
        let mut cmd = badc();
        cmd.current_dir(&dir).args(["-c", "a.c3", "b.c3", "c.c3"]);
        if combined {
            cmd.args(["-o", "all.o"]);
        }
        let out = cmd.output().unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("c.c3:4:12: error: 'shared' would shadow a previous declaration"),
            "{err}"
        );
        assert!(
            err.contains("b.c3:3:12: note: Previous declaration here."),
            "{err}"
        );
        assert_eq!(err.matches("error:").count(), 1, "{err}");
        assert!(!err.contains("fn int f()"), "{err}");
        assert!(!dir.join("a.o").exists() && !dir.join("all.o").exists());
    }
}

#[test]
fn c3_path_aliases_bind_in_their_declaration_file() {
    let dir = TempDir::new("badc-c3-alias-scope");
    for (file, src) in [
        (
            "red.c3",
            "module red::store; const int COUNT = 4; int value = 7;",
        ),
        (
            "blue.c3",
            "module blue::store; const int COUNT = 9; long value = 3;",
        ),
        (
            "facade.c3",
            "module facade; import red::store; alias TOTAL = store::COUNT; alias number = store::value;",
        ),
        (
            "other.c3",
            "module facade; import blue::store; alias OTHER = store::COUNT;",
        ),
        (
            "app.c3",
            "module app; import facade; import blue::store; \
                    $assert facade::TOTAL == 4; $assert facade::OTHER == 9; \
                    $assert $Typeof(facade::number) == int;",
        ),
    ] {
        std::fs::write(dir.join(file), src).unwrap();
    }
    let mut files = ["red.c3", "blue.c3", "facade.c3", "other.c3", "app.c3"];
    for _ in 0..2 {
        let out = badc()
            .current_dir(&dir)
            .args(["-fsyntax-only", "--c3-no-stdlib"])
            .args(files)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        files.reverse();
    }
}

#[test]
fn c3_path_alias_targets_require_visibility_at_declaration() {
    let dir = TempDir::new("badc-c3-alias-visibility");
    for (decl, diagnostic) in [
        ("alias TOTAL = UNKNOWN;", "could not be found"),
        ("alias TOTAL = store::COUNT;", "could not be found"),
        (
            "alias src = module store; alias TOTAL = src::COUNT;",
            "could not be found",
        ),
        ("import store; alias TOTAL = store::SECRET;", "@private"),
    ] {
        let src = format!(
            "module store; const int COUNT = 4; const int SECRET @private = 9;\n\
             module facade; {decl}\n\
             module app; import store; import facade;\n"
        );
        std::fs::write(dir.join("names.c3"), src).unwrap();
        let out = badc()
            .current_dir(&dir)
            .args(["-fsyntax-only", "--c3-no-stdlib", "names.c3"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("names.c3:2:") && err.contains(diagnostic),
            "{err}"
        );
    }
}

#[test]
fn c3_path_alias_cycles_follow_the_selected_module() {
    let dir = TempDir::new("badc-c3-alias-cycles");
    for target in ["red", "blue"] {
        let src = format!(
            "module red::store; const int COUNT = 4;\n\
             module blue::store; import facade; alias COUNT = facade::TOTAL;\n\
             module facade; import {target}::store; alias TOTAL = store::COUNT;\n"
        );
        std::fs::write(dir.join("names.c3"), src).unwrap();
        let out = badc()
            .current_dir(&dir)
            .args(["-fsyntax-only", "--c3-no-stdlib", "names.c3"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), target == "red", "{err}");
        if target == "blue" {
            assert!(err.contains("Recursive definition of 'COUNT'."), "{err}");
        }
    }
}

#[test]
fn c3_macro_errors_use_the_definition_and_the_call_site() {
    let dir = TempDir::new("badc-c3-macro-diagnostics");
    std::fs::write(
        dir.join("helper.c3"),
        "module helper;\n\n\n\nmacro int fail() => missing;\nmacro int @pass(#x) => #x;\n",
    )
    .unwrap();
    for (expr, location) in [
        ("helper::fail()", "helper.c3:5:21"),
        ("helper::@pass(missing)", "app.c3:3:29"),
    ] {
        let call = format!("fn int f() => {expr};");
        std::fs::write(
            dir.join("app.c3"),
            format!("module app;\nimport helper;\n{call}\n"),
        )
        .unwrap();
        let out = badc()
            .current_dir(&dir)
            .args(["-fsyntax-only", "--c3-no-stdlib", "app.c3", "helper.c3"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!("{location}: error: undefined identifier")),
            "{err}"
        );
        assert!(err.contains(&call), "{err}");
        if expr == "helper::fail()" {
            assert!(err.contains("macro int fail() => missing;"), "{err}");
            assert!(
                err.contains("app.c3:3:15: note: Macro called here."),
                "{err}"
            );
        }
        assert_eq!(err.matches("error:").count(), 1, "{err}");
    }
}

#[test]
fn c3_macro_raw_line_uses_the_definition_file() {
    let dir = TempDir::new("badc-c3-macro-lines");
    std::fs::write(
        dir.join("helper.c3"),
        "module helper;\n\n\nmacro int loc() => $$LINE_RAW;\nmacro int caller_line() => $$LINE;\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app.c3"),
        "module app;\nimport helper;\nfn int f() { $assert helper::loc() == 4; \
         $assert helper::caller_line() == 3; return 0; }\n",
    )
    .unwrap();
    let out = badc()
        .current_dir(&dir)
        .args(["-fsyntax-only", "--c3-no-stdlib", "app.c3", "helper.c3"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn c3_macro_errors_stop_after_a_failed_constant_argument() {
    let dir = TempDir::new("badc-c3-macro-arguments");
    std::fs::write(
        dir.join("app.c3"),
        "module app;\nmacro foo()\n{\n    var h = $$str_hash(~\"\");\n}\n\
         macro bool @contains($needle, ...) @const { return $needle == $vaarg[0]; }\n\
         fn void f() { @contains($$asin(foo()), 1, 2, ); }\n",
    )
    .unwrap();
    let out = badc()
        .current_dir(&dir)
        .args(["-fsyntax-only", "--c3-no-stdlib", "app.c3"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("app.c3:4:24: error: Cannot bit negate 'String'."),
        "{err}"
    );
    assert!(
        err.contains("app.c3:7:32: note: Macro called here."),
        "{err}"
    );
    assert_eq!(err.matches("error:").count(), 1, "{err}");
}

#[test]
fn c3_interface_diagnostics_belong_to_the_declaring_file() {
    let dir = TempDir::new("badc-c3-interface-context");
    let src = dir.join("claims.c3");
    for (name, message) in [
        ("Printable", "`s::Printable` is not an interface"),
        ("Missing", "unknown type `Missing`"),
    ] {
        let decl = format!("struct Sx ({name}) {{ int y; }}");
        std::fs::write(
            &src,
            format!("module s;\nstruct Printable {{ int x; }}\n{decl}\n"),
        )
        .unwrap();
        let out = badc().arg("-fsyntax-only").arg(&src).output().unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!("claims.c3:3:12: error: {message}")),
            "{err}"
        );
        assert!(err.contains(&decl), "{err}");
        assert_eq!(err.matches("error:").count(), 1, "{err}");
    }
}

#[test]
fn c3_build_constants_follow_the_driver() {
    let dir = TempDir::new("badc-cli-c3-build-constants");
    let src = dir.join("probe.c3");
    std::fs::write(
        &src,
        r#"
        module probe;
        import std::io;
        fn int main() {
            io::printfn("%s %s %d %d", $$DATE, $$TIME, $$COMPILER_OPT_LEVEL, $$LLVM_VERSION);
            return 0;
        }
        "#,
    )
    .unwrap();
    for (opt, epoch, expected) in [
        ("-O0", "0", "1970-01-01 00:00:00 0 0"),
        ("-O", "951827696", "2000-02-29 12:34:56 2 0"),
    ] {
        let out = badc()
            .env("SOURCE_DATE_EPOCH", epoch)
            .args([opt, "--interp"])
            .arg(&src)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), expected);
    }
}

#[test]
fn c3_native_exe_o0_and_opt() {
    let dir = TempDir::new("badc-cli-c3-native");
    let src = dir.join("prog.c3");
    std::fs::write(
        &src,
        r#"
        import std::io;

        faultdef BAD_INPUT;

        fn int? double_pos(int x) {
            if (x < 0) return BAD_INPUT?;
            return x * 2;
        }

        fn int main(String[] args) {
            int n = (int)args.len;
            int v = double_pos(20) ?? 0;
            int e = double_pos(-3) ?? 2;
            io::printfn("res=%d argc=%d", v + e, n);
            return v + e + n;
        }
        "#,
    )
    .unwrap();

    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("prog_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );

        let run = Command::new(&bin).args(["alpha", "beta"]).output().unwrap();
        assert_eq!(
            run.status.code(),
            Some(45),
            "unexpected exit status ({tag}), stdout={}, stderr={}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert!(
            stdout.contains("res=42 argc=3"),
            "unexpected stdout ({tag}): {stdout:?}"
        );
    }
}

/// `$$sysclock` reads the processor's counter in a native executable: nonzero,
/// and not decreasing across a loop.
/// The inliner copies a result that the function does not build in place, whatever its size.
#[test]
fn c3_large_results_of_inlined_functions_are_copied_whole() {
    let dir = TempDir::new("badc-c3-large-results");
    let src = dir.join("large.c3");
    let text = r#"module large;
struct Big { int[30] a; long tail; }
Big stored;
fn Big pick(int x)
{
	if (x > 2) return stored;
	Big b;
	b.a[0] = x;
	b.a[29] = x + 1;
	b.tail = 7;
	return b;
}
fn Big copy(Big* p) => *p;
fn Big change(Big v, int x) { v.a[5] = x; return v; }
fn bool is(Big* v, int first, int last, long tail)
{
	return v.a[0] == first && v.a[29] == last && v.tail == tail;
}
fn int main()
{
	stored.a[0] = 11;
	stored.a[29] = 12;
	stored.tail = 13;
	Big made = pick(1);
	Big read = pick(5);
	Big copied = copy(&read);
	Big changed = change(copied, 99);
	if (!is(&made, 1, 2, 7)) return 1;
	if (!is(&read, 11, 12, 13)) return 2;
	if (!is(&copied, 11, 12, 13)) return 3;
	if (!is(&changed, 11, 12, 13) || changed.a[5] != 99) return 4;
	return 0;
}
"#;
    std::fs::write(&src, text).unwrap();
    for level in ["-O0", "-O"] {
        let exe = exe_path(&dir, "large");
        let mut build = badc();
        build.arg(level).arg("-o").arg(&exe).arg(&src);
        let out = build.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut runs = vec![Command::new(&exe)];
        for mode in ["--jit", "--interp"] {
            let mut run = badc();
            run.args([level, mode]).arg(&src);
            runs.push(run);
        }
        for mut run in runs {
            assert_eq!(run.status().unwrap().code(), Some(0), "{level}: {run:?}");
        }
    }
}

#[test]
fn c3_sysclock_reads_the_processors_counter_natively() {
    let dir = TempDir::new("badc-cli-c3-sysclock");
    let src = dir.join("clock.c3");
    std::fs::write(
        &src,
        r#"
        fn int main() {
            ulong t1 = $$sysclock();
            int x;
            for (int i = 0; i < 10000; i++) x += i;
            ulong t2 = $$sysclock();
            if (t1 == 0) return 1;
            return t2 >= t1 ? 100 : 2;
        }
        "#,
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("clock_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(100), "{tag}");
    }
}

#[test]
fn c3_jit_interp_and_stdin() {
    let dir = TempDir::new("badc-cli-c3-jit");
    let src = dir.join("calc.c3");
    std::fs::write(
        &src,
        r#"
        fn int main(String[] args) {
            return 30 + (int)args.len;
        }
        "#,
    )
    .unwrap();

    let jit = badc()
        .args(["--jit", "-O", "--verify-ssa"])
        .arg(&src)
        .args(["one", "two"])
        .output()
        .unwrap();
    assert_eq!(
        jit.status.code(),
        Some(33),
        "jit failed: {}",
        String::from_utf8_lossy(&jit.stderr)
    );

    let interp = badc()
        .arg("--interp")
        .arg(&src)
        .args(["one"])
        .output()
        .unwrap();
    assert_eq!(
        interp.status.code(),
        Some(32),
        "interp failed: {}",
        String::from_utf8_lossy(&interp.stderr)
    );

    // `-x c3 -` reading C3 source from stdin
    let mut child = badc()
        .args(["--interp", "-x", "c3", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"fn int main() => 27;\n")
        .unwrap();
    let stdin_out = child.wait_with_output().unwrap();
    assert_eq!(
        stdin_out.status.code(),
        Some(27),
        "stdin failed: {}",
        String::from_utf8_lossy(&stdin_out.stderr)
    );
}

/// Initializers run in ascending priority and finalizers in descending
/// priority, as GCC runs prioritized constructors and destructors; 65535 is
/// the default, and finalizers of one priority run in reverse declaration
/// order. The order holds natively, under `--jit`, and under `--interp`.
#[test]
fn c3_init_and_finalizer_priorities_order_the_calls() {
    let dir = TempDir::new("badc-cli-c3-xtor-priority");
    let src = dir.join("fin.c3");
    std::fs::write(
        &src,
        r#"
        module fin;
        import std::io;
        const PRIO = 30;
        fn void lo() @finalizer(10) { io::printn("finalizer 10"); }
        fn void hi() @finalizer(20) { io::printn("finalizer 20"); }
        fn void dflt() @finalizer { io::printn("finalizer default"); }
        fn void top() @finalizer(65535) { io::printn("finalizer 65535"); }
        fn void named() @finalizer(PRIO) { io::printn("finalizer 30"); }
        fn void late() @init(40) { io::printn("init 40"); }
        fn void idflt() @init { io::printn("init default"); }
        fn void early() @init(5) { io::printn("init 5"); }
        fn int main() { io::printn("main"); return 0; }
        "#,
    )
    .unwrap();
    let want = "init 5\ninit 40\ninit default\nmain\nfinalizer 65535\nfinalizer default\n\
                finalizer 30\nfinalizer 20\nfinalizer 10\n";
    let exe = exe_path(&dir, "fin");
    let build = badc().arg(&src).arg("-o").arg(&exe).output().unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let native = Command::new(&exe).output().unwrap();
    for (how, out) in [
        ("native", native),
        ("jit", badc().arg("--jit").arg(&src).output().unwrap()),
        ("interp", badc().arg("--interp").arg(&src).output().unwrap()),
    ] {
        assert!(
            out.status.success(),
            "{how}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        assert_eq!(
            stdout,
            want,
            "{how}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// A `-D` naming no declared feature warns in a C3-only build; in a build
/// that also preprocesses C sources it defines a C macro there, and does not.
#[test]
fn c3_unknown_feature_define_warns_only_without_c_sources() {
    let dir = TempDir::new("badc-cli-c3-unknown-feature");
    let c3_file = dir.join("main.c3");
    let c_file = dir.join("helper.c");
    std::fs::write(
        &c3_file,
        "extern fn int helper();\nfn int main() => helper();\n",
    )
    .unwrap();
    std::fs::write(&c_file, "int helper(void) { return NOPE; }\n").unwrap();
    let alone = badc()
        .args(["-DNOPE=3", "-fsyntax-only"])
        .arg(&c3_file)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&alone.stderr);
    assert!(alone.status.success(), "{err}");
    assert!(
        err.contains("an unknown feature 'NOPE' was defined"),
        "{err}"
    );
    let bin = exe_path(&dir, "mixed");
    let mixed = badc()
        .arg("-DNOPE=3")
        .arg(&c3_file)
        .arg(&c_file)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&mixed.stderr);
    assert!(mixed.status.success(), "{err}");
    assert!(!err.contains("unknown feature"), "{err}");
    assert_eq!(Command::new(&bin).status().unwrap().code(), Some(3));
}

/// A `-D` or `-U` naming a C3 built-in feature is a fatal error in a
/// C3-only build; in a build that also preprocesses C sources it is for C,
/// and C3 neither applies nor diagnoses it.
#[test]
fn c3_builtin_feature_define_is_for_c_in_a_mixed_build() {
    let dir = TempDir::new("badc-cli-c3-builtin-feature");
    let c3_file = dir.join("main.c3");
    let c_file = dir.join("helper.c");
    std::fs::write(
        &c3_file,
        "extern fn int helper();\nfn int main() => helper() + ($feat(ARCH_64_BIT) ? 10 : 0);\n",
    )
    .unwrap();
    std::fs::write(&c_file, "int helper(void) { return LINUX; }\n").unwrap();
    for (flag, want) in [
        ("-DLINUX", "cannot be set with '-D'"),
        ("-UARCH_64_BIT", "cannot be removed with '-U'"),
    ] {
        let alone = badc()
            .args([flag, "-fsyntax-only"])
            .arg(&c3_file)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&alone.stderr);
        assert_eq!(alone.status.code(), Some(1), "{flag}: {err}");
        assert!(err.contains(want), "{flag}: {err}");
    }
    let bin = exe_path(&dir, "mixed");
    let mixed = badc()
        .args(["-DLINUX=3", "-UARCH_64_BIT"])
        .arg(&c3_file)
        .arg(&c_file)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&mixed.stderr);
    assert!(mixed.status.success(), "{err}");
    assert!(!err.contains("built-in feature"), "{err}");
    assert_eq!(Command::new(&bin).status().unwrap().code(), Some(13));
}

#[test]
fn c3_mixed_with_c_single_command_link() {
    let dir = TempDir::new("badc-cli-c3-mixed");
    let c_file = dir.join("chelper.c");
    let c3_file = dir.join("main.c3");

    std::fs::write(
        &c_file,
        r#"
        extern int c3_triple(int x);

        int c_combine(int a, int b) {
            return c3_triple(a) + b;
        }
        "#,
    )
    .unwrap();

    std::fs::write(
        &c3_file,
        r#"
        extern fn int c_combine(int a, int b);

        fn int c3_triple(int x) @export("c3_triple") {
            return x * 3;
        }

        fn int main() {
            return c_combine(12, 6);
        }
        "#,
    )
    .unwrap();

    let bin = exe_path(&dir, "mixed");
    let out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&c3_file)
        .arg(&c_file)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mixed C+C3 link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

/// C calls exported C3 functions by their module-qualified names, so two
/// modules export the same function name and the program links.
#[test]
fn c3_exported_names_are_module_qualified_for_c() {
    let dir = TempDir::new("badc-cli-c3-exportname");
    let c_file = dir.join("caller.c");
    let c3_file = dir.join("lib.c3");
    std::fs::write(
        &c_file,
        "int a_x__get(void);\nint a_y__get(void);\nint c_d__twice(int);\n\
         int main(void) { return a_x__get() * 10 + a_y__get() + c_d__twice(10); }\n",
    )
    .unwrap();
    std::fs::write(
        &c3_file,
        "module a::x;\nfn int get() @export => 2;\nmodule a::y;\nfn int get() @export => 2;\n\
         module c::d @export;\nfn int twice(int v) => v * 2;\n",
    )
    .unwrap();
    let bin = exe_path(&dir, "exportname");
    let out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&c_file)
        .arg(&c3_file)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "C calling exported C3 failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn c3_multi_module_include_discovery_and_flags() {
    let dir = TempDir::new("badc-cli-c3-modules");
    let lib_dir = dir.join("libs");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::write(
        lib_dir.join("geom.c3"),
        r#"
        module geom;
        struct Rect { int w; int h; }
        fn int Rect.area(&self) => self.w * self.h;
        "#,
    )
    .unwrap();
    let app = dir.join("app.c3");
    std::fs::write(
        &app,
        r#"
        module app;
        import geom;
        fn int main() {
            Rect r = { 6, 7 };
            return r.area();
        }
        "#,
    )
    .unwrap();

    // -fsyntax-only
    let syn = badc()
        .args(["-fsyntax-only", "--c3-no-stdlib", "--c3-no-checks", "-I"])
        .arg(&lib_dir)
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        syn.status.success(),
        "-fsyntax-only failed: {}",
        String::from_utf8_lossy(&syn.stderr)
    );

    // -c and -S
    let obj = dir.join("app.o");
    let c_out = badc()
        .args(["-c", "-I"])
        .arg(&lib_dir)
        .arg(&app)
        .arg("-o")
        .arg(&obj)
        .output()
        .unwrap();
    assert!(
        c_out.status.success(),
        "-c failed: {}",
        String::from_utf8_lossy(&c_out.stderr)
    );
    assert!(std::fs::read(&obj).unwrap().starts_with(b"\x7fELF"));

    let asm_out = badc()
        .args(["-S", "-o", "-", "-I"])
        .arg(&lib_dir)
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        asm_out.status.success(),
        "-S failed: {}",
        String::from_utf8_lossy(&asm_out.stderr)
    );
    assert!(!asm_out.stdout.is_empty());

    // Link & run discovered module
    let bin = exe_path(&dir, "app");
    let link = badc()
        .arg("-I")
        .arg(&lib_dir)
        .arg(&app)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "link failed: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn c3_cross_target_object_emit_and_error_reporting() {
    let dir = TempDir::new("badc-cli-c3-cross");
    let src = dir.join("ok.c3");
    std::fs::write(&src, "fn int add(int a, int b) @export => a + b;\n").unwrap();

    for target in [
        "macos-aarch64",
        "linux-x64",
        "linux-aarch64",
        "windows-x64",
        "windows-arm64",
    ] {
        let obj = dir.join(format!("ok_{target}.o"));
        let out = badc()
            .args(["-c", "-O", "--verify-ssa", &format!("--target={target}")])
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "-c --target={target} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(std::fs::read(&obj).unwrap().starts_with(b"\x7fELF"));
    }

    let bad = dir.join("bad.c3");
    std::fs::write(&bad, "fn int main() {\n    return unknown_sym;\n}\n").unwrap();
    let err = badc().args(["-fsyntax-only"]).arg(&bad).output().unwrap();
    assert!(!err.status.success());
    let stderr = String::from_utf8_lossy(&err.stderr);
    assert!(stderr.contains("error:"), "expected diagnostic: {stderr}");
}

/// A static initializer can hold the addresses of functions that another
/// object defines, on every target.
#[test]
fn c3_static_tables_hold_functions_of_other_objects() {
    let dir = TempDir::new("badc-cli-c3-function-tables");
    let (c, c3, exe) = (
        dir.join("ops.c"),
        dir.join("table.c3"),
        exe_path(&dir, "table"),
    );
    let c_text = "int c_triple(int x) { return 3 * x; }\nint c_negate(int x) { return -x; }\n";
    std::fs::write(&c, c_text).unwrap();
    std::fs::write(
        &c3,
        r#"
module table;
extern fn int triple(int x) @cname("c_triple");
extern fn int c_negate(int x);
fn int own(int x) => x + 1;
alias Op = fn int(int);
struct Stage { Op[2] ops; Op last; }
Op alone = &triple;
Stage[2] stages = { { { &triple, &own }, &c_negate }, { .last = &own, .ops = { &c_negate, &triple } } };
fn int main() {
    int sum = alone(1);
    foreach (stage : stages) sum += 10 * stage.ops[0](2) + stage.ops[1](3) + stage.last(4);
    return sum;
}
"#,
    )
    .unwrap();
    for level in ["-O0", "-O"] {
        for target in [
            "macos-aarch64",
            "linux-x64",
            "linux-aarch64",
            "windows-x64",
            "windows-arm64",
        ] {
            let mut compile = badc();
            compile.args(["-c", level, "--verify-ssa", "--target", target, "-o"]);
            let out = compile.arg(dir.join("table.o")).arg(&c3).output().unwrap();
            assert!(out.status.success(), "{target} {level}: {out:?}");
        }
        let out = badc()
            .args([level, "-o"])
            .args([&exe, &c3, &c])
            .output()
            .unwrap();
        assert!(out.status.success(), "{level}: {out:?}");
        assert_eq!(
            Command::new(&exe).status().unwrap().code(),
            Some(57),
            "{level}"
        );
    }
}

/// A Windows image links dbghelp's functions with no `@link`, as c3c links
/// every program with that DLL, and the UCRT's `_aligned_recalloc`, which
/// msvcrt.dll does not export, from badc's C library.
#[test]
fn c3_windows_link_takes_dbghelp_and_aligned_recalloc() {
    let dir = TempDir::new("badc-cli-c3-win-defaults");
    let src = dir.join("main.c3");
    std::fs::write(
        &src,
        "extern fn int symCleanup(void* process) @cname(\"SymCleanup\");\n\
         extern fn void* _aligned_recalloc(void* p, usz n, usz size, usz align);\n\
         fn int main() => symCleanup(_aligned_recalloc(null, 1, 8, 16));\n",
    )
    .unwrap();
    for target in ["windows-x64", "windows-arm64"] {
        let out = badc()
            .arg(format!("--target={target}"))
            .arg(&src)
            .arg("-o")
            .arg(dir.join(format!("{target}.exe")))
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{target}: {err}");
        let image = std::fs::read(dir.join(format!("{target}.exe"))).unwrap();
        assert!(image.windows(11).any(|w| w == b"dbghelp.dll"), "{target}");
    }
}

#[test]
fn c3_tlocal_and_archive_link() {
    let dir = TempDir::new("badc-cli-c3-tls-ar");
    let lib_src = dir.join("counter.c3");
    std::fs::write(
        &lib_src,
        r#"
        module counter;
        tlocal int tl_val = 15;
        fn int bump_tls(int delta) @export("bump_tls") {
            tl_val += delta;
            return tl_val;
        }
        "#,
    )
    .unwrap();
    let archive = dir.join("libcounter.a");
    let ar_out = badc()
        .args(["--ar", "-O", "--verify-ssa"])
        .arg(&lib_src)
        .arg("-o")
        .arg(&archive)
        .output()
        .unwrap();
    assert!(
        ar_out.status.success(),
        "--ar failed:\n{}",
        String::from_utf8_lossy(&ar_out.stderr)
    );

    let main_src = dir.join("main.c3");
    std::fs::write(
        &main_src,
        r#"
        extern fn int bump_tls(int delta);
        fn int main() {
            int a = bump_tls(5);
            int b = bump_tls(22);
            return b - (a - 20);
        }
        "#,
    )
    .unwrap();
    let bin = exe_path(&dir, "tls_app");
    let link_out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&main_src)
        .arg(&archive)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link_out.status.success(),
        "archive link failed:\n{}",
        String::from_utf8_lossy(&link_out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

/// Symbols spelled with `.` and `$` link from an archive's index, stay
/// under `--gc-sections`, and resolve through a shared library's exports.
#[test]
fn c3_dotted_and_dollar_names_link_through_archives_gc_and_shared_libraries() {
    let dir = TempDir::new("badc-cli-c3-extern-names");
    std::fs::write(
        dir.join("lib.c3"),
        "module a::b;\nstruct Sx { int v; }\nfn int Sx.meth(&self) @export => self.v + 1;\n\
         module g <Type> @export;\nfn Type gf(Type x) => x * 2;\n\
         module u;\nimport g;\nfn int use() @export => g::gf{int}(20);\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("m.c3"),
        "struct Sx { int v; }\nextern fn int meth(Sx* s) @cname(\"a.b.Sx__meth\");\n\
         extern fn int gfi(int x) @cname(\"g__gf$int$\");\n\
         extern fn int use() @cname(\"u__use\");\n\
         fn int main() { Sx s = { 40 }; return meth(&s) + gfi(0) + use() - 81; }\n",
    )
    .unwrap();
    let build = |args: &[&str]| {
        let out = badc().args(args).current_dir(&*dir).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "badc {args:?}:\n{err}");
    };
    let run = |exe: &std::path::Path| {
        let status = Command::new(exe)
            .env("LD_LIBRARY_PATH", &*dir)
            .env("DYLD_LIBRARY_PATH", &*dir)
            .current_dir(&*dir)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "{}", exe.display());
    };
    let exe = |stem: &str| exe_path(&dir, stem).to_string_lossy().into_owned();
    build(&["--ar", "lib.c3", "-o", "libn.a"]);
    build(&["m.c3", "libn.a", "-o", &exe("from_archive")]);
    run(&exe_path(&dir, "from_archive"));
    build(&["--gc-sections", "m.c3", "lib.c3", "-o", &exe("gc")]);
    run(&exe_path(&dir, "gc"));
    let lib = if cfg!(windows) {
        "n.dll"
    } else if cfg!(target_os = "macos") {
        "libn.dylib"
    } else {
        "libn.so"
    };
    build(&["--shared", "lib.c3", "-o", lib]);
    build(&["m.c3", "-L.", "-ln", "-o", &exe("from_shared")]);
    run(&exe_path(&dir, "from_shared"));
}

/// A definition of the standard library's `libc` module is local to each
/// unit that uses it, as `std::` ones are: a program and an archive that
/// both carry it link.
#[test]
fn c3_libc_module_definitions_are_local_to_each_unit() {
    let dir = TempDir::new("badc-cli-c3-libc-local");
    let std_dir = dir.join("custom").join("std");
    std::fs::create_dir_all(std_dir.join("core")).unwrap();
    std::fs::create_dir_all(std_dir.join("libc")).unwrap();
    std::fs::write(
        std_dir.join("core").join("builtin.c3"),
        "module std::core::builtin;\nconst int UNUSED @builtin = 1;\n",
    )
    .unwrap();
    std::fs::write(
        std_dir.join("libc").join("libc.c3"),
        "module libc;\nfn int errno_like() => 7;\n",
    )
    .unwrap();
    let lib = "module l;\nimport libc;\n\
               fn int twice() @export(\"twice\") => libc::errno_like() * 2;\n";
    let main = "module m;\nimport libc;\nextern fn int twice();\n\
                fn int main() => twice() + libc::errno_like() - 21;\n";
    std::fs::write(dir.join("l.c3"), lib).unwrap();
    std::fs::write(dir.join("m.c3"), main).unwrap();
    let build = |args: &[&str]| {
        let out = (badc().args(["--c3-stdlib", "custom/std"]).args(args))
            .current_dir(&*dir)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "badc {args:?}:\n{err}");
    };
    build(&["--ar", "l.c3", "-o", "libl.a"]);
    let exe = exe_path(&dir, "app");
    build(&["m.c3", "libl.a", "-o", &exe.to_string_lossy()]);
    assert_eq!(Command::new(&exe).status().unwrap().code(), Some(0));
}

#[test]
fn c3_c_abi_aggregate_interop() {
    let dir = TempDir::new("badc-cli-c3-abi");
    let c_file = dir.join("c_side.c");
    let c3_file = dir.join("c3_side.c3");

    std::fs::write(
        &c_file,
        r#"
        typedef struct { int a; int b; } PairI;
        typedef struct { long long a; long long b; } PairL;
        typedef struct { double x; double y; double z; } Vec3D;
        typedef struct { float x; float y; float z; float w; } Vec4F;
        typedef struct { long long a; long long b; long long c; long long d; } Big4;

        extern PairI c3_make_pair_i(PairI p, int k);
        extern PairL c3_add_pair_l(PairL p, PairL q);
        extern Vec3D c3_scale_vec3(Vec3D v, double s);
        extern Vec4F c3_add_vec4f(Vec4F a, Vec4F b);
        extern Big4 c3_mutate_big(Big4 b, long long delta);

        PairI c_roundtrip_pair_i(PairI p, int k) {
            p.a += k;
            p.b -= k;
            return c3_make_pair_i(p, 2);
        }

        PairL c_roundtrip_pair_l(PairL p, PairL q) {
            PairL r = c3_add_pair_l(p, q);
            r.a += 1;
            return r;
        }

        Vec3D c_roundtrip_vec3(Vec3D v, double s) {
            Vec3D r = c3_scale_vec3(v, s);
            r.z += 0.5;
            return r;
        }

        Vec4F c_roundtrip_vec4f(Vec4F a, Vec4F b) {
            return c3_add_vec4f(a, b);
        }

        Big4 c_roundtrip_big(Big4 b, long long delta) {
            /* Mutate local copy to verify caller isolation. */
            b.a += 100;
            Big4 r = c3_mutate_big(b, delta);
            r.d += 3;
            return r;
        }

        long long c_call_cb(PairL (*cb)(PairL, int), PairL p, int k) {
            PairL r = cb(p, k);
            return r.a + r.b;
        }
        "#,
    )
    .unwrap();

    std::fs::write(
        &c3_file,
        r#"
        struct PairI { int a; int b; }
        struct PairL { long a; long b; }
        struct Vec3D { double x; double y; double z; }
        struct Vec4F { float x; float y; float z; float w; }
        struct Big4 { long a; long b; long c; long d; }

        alias PairCb = fn PairL(PairL, int);

        extern fn PairI c_roundtrip_pair_i(PairI p, int k);
        extern fn PairL c_roundtrip_pair_l(PairL p, PairL q);
        extern fn Vec3D c_roundtrip_vec3(Vec3D v, double s);
        extern fn Vec4F c_roundtrip_vec4f(Vec4F a, Vec4F b);
        extern fn Big4 c_roundtrip_big(Big4 b, long delta);
        extern fn long c_call_cb(PairCb cb, PairL p, int k);

        fn PairI c3_make_pair_i(PairI p, int k) @export("c3_make_pair_i") {
            return { p.a * k, p.b * k };
        }

        fn PairL c3_add_pair_l(PairL p, PairL q) @export("c3_add_pair_l") {
            return { p.a + q.a, p.b + q.b };
        }

        fn Vec3D c3_scale_vec3(Vec3D v, double s) @export("c3_scale_vec3") {
            return { v.x * s, v.y * s, v.z * s };
        }

        fn Vec4F c3_add_vec4f(Vec4F a, Vec4F b) @export("c3_add_vec4f") {
            return { a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w };
        }

        fn Big4 c3_mutate_big(Big4 b, long delta) @export("c3_mutate_big") {
            b.b += delta;
            b.c += delta * 2;
            return b;
        }

        fn PairL cb_scale(PairL p, int k) {
            return { p.a * (long)k, p.b + (long)k };
        }

        fn int main() {
            PairI pi = c_roundtrip_pair_i({ 10, 4 }, 3);
            if (pi.a != 26 || pi.b != 2) return 1;

            PairL pl = c_roundtrip_pair_l({ 100, 200 }, { 5, 6 });
            if (pl.a != 106 || pl.b != 206) return 2;

            Vec3D v3 = c_roundtrip_vec3({ 1.0, 2.0, 3.0 }, 2.0);
            if ((int)(v3.x + v3.y + v3.z * 2.0) != 19) return 3;

            Vec4F v4 = c_roundtrip_vec4f({ 1.0f, 2.0f, 3.0f, 4.0f }, { 4.0f, 3.0f, 2.0f, 1.0f });
            if ((int)(v4.x + v4.y + v4.z + v4.w) != 20) return 4;

            Big4 orig = { 1, 2, 3, 4 };
            Big4 res = c_roundtrip_big(orig, 10);
            if (orig.a != 1 || orig.b != 2) return 5;
            if (res.a != 101 || res.b != 12 || res.c != 23 || res.d != 7) return 6;

            long cb_sum = c_call_cb(&cb_scale, { 7, 5 }, 3);
            if (cb_sum != 29) return 7;

            return 42;
        }
        "#,
    )
    .unwrap();

    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("abi_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&c3_file)
            .arg(&c_file)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "C <-> C3 ABI link ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(
            run.status.code(),
            Some(42),
            "C <-> C3 ABI run ({tag}) failed: status={:?}",
            run.status
        );
    }
}

#[test]
fn c3_inner_aggregate_layout_matches_c() {
    // A member after an inner struct or union starts past the inner type's
    // padded size, as in C; the structs cross the C ABI by value and by
    // pointer, and C reports its offsets.
    let dir = TempDir::new("badc-cli-c3-inner-layout");
    let c_file = dir.join("c_side.c");
    let c3_file = dir.join("c3_side.c3");
    std::fs::write(
        &c_file,
        r#"
        #include <stddef.h>
        struct Anon { struct { int a; char b; }; char c; };
        struct Named { char a; struct { int b; char c; } inner; char d; };
        struct Uni { union { long long a; char b[9]; }; char c; };

        long long c_layout(void) {
            return offsetof(struct Anon, c) * 1000000 + sizeof(struct Anon) * 10000
                + offsetof(struct Named, d) * 100 + offsetof(struct Uni, c);
        }
        struct Anon c_bump_anon(struct Anon s) { s.a += 1; s.b += 2; s.c += 3; return s; }
        void c_set_named(struct Named *n) { n->inner.c = 6; n->d = 7; }
        int c_read_uni(struct Uni u) { return u.b[8] * 100 + u.c; }
        "#,
    )
    .unwrap();
    std::fs::write(
        &c3_file,
        r#"
        struct Anon { struct { int a; char b; } char c; }
        struct Named { char a; struct inner { int b; char c; } char d; }
        struct Uni { union { long a; char[9] b; } char c; }

        extern fn long c_layout();
        extern fn Anon c_bump_anon(Anon s);
        extern fn void c_set_named(Named* n);
        extern fn int c_read_uni(Uni u);

        fn int main() {
            long mine = $reflect(Anon.c).offset * 1000000 + Anon::size * 10000
                + $reflect(Named.d).offset * 100 + $reflect(Uni.c).offset;
            if (c_layout() != mine || mine != 8120000 + 1200 + 16) return 1;
            Anon a = c_bump_anon({ .a = 10, .b = 20, .c = 30 });
            if (a.a != 11 || a.b != 22 || a.c != 33) return 2;
            Named n;
            n.a = 1;
            n.inner.b = 5;
            c_set_named(&n);
            if (n.a != 1 || n.inner.b != 5 || n.inner.c != 6 || n.d != 7) return 3;
            Uni u;
            u.b[8] = 4;
            u.c = 9;
            if (c_read_uni(u) != 409) return 4;
            return 42;
        }
        "#,
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("inner_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&c3_file)
            .arg(&c_file)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "C <-> C3 inner layout link ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(42), "inner layout run ({tag})");
    }
}

#[test]
fn c3_separate_objects_share_analysis_and_match_individual_compilations() {
    let dir = TempDir::new("badc-c3-objects");
    let sources = [
        (
            "base",
            "module base; int value = 9; fn int add(int n) => value + n;",
        ),
        (
            "other",
            "module other; import std::io; fn void show() { static int n = 4; io::printfn(\"%d\", ++n); }",
        ),
        (
            "app",
            "module app; import base; fn int main() => base::add(24) + base::value;",
        ),
    ];
    for (name, src) in sources {
        std::fs::write(dir.join(format!("{name}.c3")), src).unwrap();
    }
    for (name, _) in sources {
        let build = badc()
            .current_dir(&dir)
            .args([
                "-c",
                "-O",
                "--verify-ssa",
                &format!("{name}.c3"),
                "-o",
                &format!("{name}-single.o"),
            ])
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
    }
    for jobs in ["-j1", "-j2"] {
        let output = badc()
            .current_dir(&dir)
            .args([
                "-c",
                "-O",
                "--verify-ssa",
                jobs,
                "-DNOPE",
                "base.c3",
                "other.c3",
                "app.c3",
            ])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{err}");
        assert_eq!(
            err.matches("an unknown feature 'NOPE' was defined").count(),
            1,
            "{err}"
        );
        for (name, _) in sources {
            let object = std::fs::read(dir.join(format!("{name}.o"))).unwrap();
            let expected = std::fs::read(dir.join(format!("{name}-single.o"))).unwrap();
            assert!(object == expected, "{name}.o differs for {jobs}");
        }
    }
    let program = exe_path(&dir, "app");
    let link = badc()
        .current_dir(&dir)
        .args(["base.o", "other.o", "app.o", "-o"])
        .arg(&program)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "{}",
        String::from_utf8_lossy(&link.stderr)
    );
    assert_eq!(Command::new(program).status().unwrap().code(), Some(42));
}

#[test]
fn c3_separate_objects_keep_independent_entry_points_and_debug_files() {
    let dir = TempDir::new("badc-c3-entries");
    std::fs::write(
        dir.join("first.c3"),
        "module first; import std::io; fn int main() { io::printfn(\"first\"); return 7; }",
    )
    .unwrap();
    std::fs::write(
        dir.join("second.c3"),
        "module second; fn int main(int argc, char** argv) => argc;",
    )
    .unwrap();
    let compile = |files: &[&str]| {
        let output = badc()
            .current_dir(&dir)
            .args(["--target=linux-x64", "-c", "-g"])
            .args(files)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    compile(&["first.c3", "second.c3"]);
    for name in ["first", "second"] {
        let path = dir.join(format!("{name}.o"));
        let batch = std::fs::read(&path).unwrap();
        compile(&[&format!("{name}.c3")]);
        assert!(batch == std::fs::read(path).unwrap(), "{name}.o differs");
    }
}

#[test]
fn c3_separate_test_objects_link_and_report_one_combined_result() {
    let dir = TempDir::new("badc-c3-split-tests");
    std::fs::write(dir.join("ta.c3"), "module ta; fn void t1() @test {}\n").unwrap();
    for fail in [false, true] {
        let extra = if fail {
            "faultdef EXPECTED_FAIL; fn void? t3() @test { return EXPECTED_FAIL?; }"
        } else {
            ""
        };
        std::fs::write(
            dir.join("tb.c3"),
            format!("module tb; fn void t2() @test {{}} {extra}\n"),
        )
        .unwrap();
        let build = badc()
            .current_dir(&dir)
            .args(["--c3-test", "-c", "-O", "--verify-ssa", "ta.c3", "tb.c3"])
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let runner = exe_path(&dir, if fail { "fail" } else { "pass" });
        let link = badc()
            .current_dir(&dir)
            .args(["tb.o", "ta.o", "-o"])
            .arg(&runner)
            .output()
            .unwrap();
        assert!(
            link.status.success(),
            "{}",
            String::from_utf8_lossy(&link.stderr)
        );
        let run = Command::new(runner).output().unwrap();
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert_eq!(run.status.code(), Some(i32::from(fail)), "{stdout}");
        assert_eq!(stdout.matches("PASS t1").count(), 1, "{stdout}");
        assert_eq!(stdout.matches("PASS t2").count(), 1, "{stdout}");
        assert_eq!(
            stdout.matches("FAIL t3").count(),
            usize::from(fail),
            "{stdout}"
        );
        assert_eq!(stdout.matches("c3 test:").count(), 1, "{stdout}");
        assert!(
            stdout.contains(&format!("2 passed, {} failed", usize::from(fail))),
            "{stdout}"
        );
    }
}

#[test]
fn c3_test_runner_and_shared_library() {
    let dir = TempDir::new("badc-cli-c3-test-so");
    let test_src = dir.join("suite.c3");
    std::fs::write(
        &test_src,
        r#"
        faultdef BAD_STATE;
        fn void test_arith() @test {
            assert(6 * 7 == 42);
        }
        fn void? test_opt_ok() @test {
            int x = 10;
            if (x != 10) return BAD_STATE?;
        }
        "#,
    )
    .unwrap();

    let runner = exe_path(&dir, "suite_runner");
    let build = badc()
        .args(["--c3-test", "-O", "--verify-ssa"])
        .arg(&test_src)
        .arg("-o")
        .arg(&runner)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "--c3-test build failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&runner).output().unwrap();
    assert_eq!(run.status.code(), Some(0));
    let out = String::from_utf8_lossy(&run.stdout);
    assert!(
        out.contains("c3 test: 2 passed, 0 failed"),
        "unexpected test runner stdout: {out:?}"
    );

    // Also test failing `@test` under `--jit --c3-test`
    let fail_src = dir.join("fail_suite.c3");
    std::fs::write(
        &fail_src,
        r#"
        faultdef EXPECTED_FAIL;
        fn void? test_fails() @test {
            return EXPECTED_FAIL?;
        }
        "#,
    )
    .unwrap();
    let jfail = badc()
        .args(["--jit", "--c3-test"])
        .arg(&fail_src)
        .output()
        .unwrap();
    assert_eq!(jfail.status.code(), Some(1));

    // Shared library emission from C3 source
    let lib_src = dir.join("libcalc.c3");
    std::fs::write(
        &lib_src,
        r#"
        module libcalc;
        fn int c3_add_export(int a, int b) @export("c3_add_export") => a + b;
        "#,
    )
    .unwrap();
    let so_ext = if cfg!(target_os = "macos") {
        "dylib"
    } else if cfg!(windows) {
        "dll"
    } else {
        "so"
    };
    let so_path = dir.join(format!("libcalc.{so_ext}"));
    let so_out = badc()
        .args(["--shared", "-O", "--verify-ssa"])
        .arg(&lib_src)
        .arg("-o")
        .arg(&so_path)
        .output()
        .unwrap();
    assert!(
        so_out.status.success(),
        "--shared build failed:\n{}",
        String::from_utf8_lossy(&so_out.stderr)
    );
    assert!(std::fs::metadata(&so_path).unwrap().len() > 0);
}

/// The generated `main` has no line for its call of the program's `main`, so the code that the
/// call is replaced with keeps its own lines.
#[test]
fn c3_optimized_main_has_the_lines_of_the_program() {
    let dir = common::TempDir::new("badc-c3-lines");
    let source = dir.join("a.c3");
    std::fs::write(
        &source,
        "import std::io;\n\nfn void main()\n{\n\tio::printfn(\"%d\", 1);\n\tio::printfn(\"x\");\n}\n",
    )
    .unwrap();
    for target in ["linux-x64", "linux-aarch64"] {
        let out = badc()
            .args(["-q", "-O", "-g", "-S", "-o", "-"])
            .arg(format!("--target={target}"))
            .arg(&source)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let main = text.split("\nmain:\n").nth(1).expect("main");
        let lines: Vec<_> = (main.lines().take_while(|l| !l.is_empty()))
            .filter_map(|l| l.split_once("a.c3:"))
            .map(|(_, line)| line)
            .collect();
        assert!(
            lines.starts_with(&["5"]) && lines.contains(&"6"),
            "{target}: {lines:?}"
        );
    }
}

#[test]
fn c3_debug_dwarf_and_mixed_compile_only() {
    let dir = TempDir::new("badc-cli-c3-dwarf-c");
    let c3_src = dir.join("app.c3");
    let c_src = dir.join("helper.c");
    std::fs::write(
        &c_src,
        r#"
        int c_add_ten(int x) { return x + 10; }
        "#,
    )
    .unwrap();
    std::fs::write(
        &c3_src,
        r#"
        extern fn int c_add_ten(int x);
        fn int main() {
            int base = 32;
            return c_add_ten(base);
        }
        "#,
    )
    .unwrap();

    // `-g -c` emits ELF object containing `.debug_line`
    let dbg_obj = dir.join("dbg.o");
    let dbg_out = badc()
        .args(["-g", "-c"])
        .arg(&c3_src)
        .arg("-o")
        .arg(&dbg_obj)
        .output()
        .unwrap();
    assert!(
        dbg_out.status.success(),
        "-g -c failed:\n{}",
        String::from_utf8_lossy(&dbg_out.stderr)
    );
    let dbg_bytes = std::fs::read(&dbg_obj).unwrap();
    assert!(
        dbg_bytes
            .windows(b".debug_line".len())
            .any(|w| w == b".debug_line"),
        "expected .debug_line DWARF section in -g object"
    );

    // Mixed `-c helper.c app.c3` emits both `helper.o` and `app.o` in cwd
    let mix_c = badc()
        .current_dir(&*dir)
        .arg("-c")
        .arg(&c_src)
        .arg(&c3_src)
        .output()
        .unwrap();
    assert!(
        mix_c.status.success(),
        "mixed -c failed:\n{}",
        String::from_utf8_lossy(&mix_c.stderr)
    );
    let obj_c = dir.join("helper.o");
    let obj_c3 = dir.join("app.o");
    assert!(obj_c.is_file(), "expected helper.o");
    assert!(obj_c3.is_file(), "expected app.o");

    // Link both objects into a working native executable
    let bin = exe_path(&dir, "mixed_from_objs");
    let link = badc()
        .arg(&obj_c3)
        .arg(&obj_c)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "link from mixed -c objects failed:\n{}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn c3_stdlib_file_and_end_to_end_corpus() {
    let dir = TempDir::new("badc-cli-c3-corpus");
    let data_file = dir.join("sample.txt");
    let src = dir.join("corpus.c3");
    std::fs::write(
        &src,
        r#"
        import std::io::file;
        import std::core::dstring;
        import std::collections::list;
        import std::collections::map;

        interface Scorer {
            fn int score();
        }

        struct Bonus (Scorer) { int base; }
        fn int Bonus.score(&self) @dynamic => self.base * 2;

        struct Vec2 { int x; int y; }
        fn Vec2 Vec2.add(self, Vec2 o) @operator(+) => { self.x + o.x, self.y + o.y };

        macro void @repeat(int n; @body(int idx)) {
            for (int i = 0; i < n; i++) @body(i);
        }

        fn int sum_va(int... xs) {
            int s = 0;
            foreach (x : xs) s += x;
            return s;
        }

        fn int? run_app(char* path) {
            DString ds;
            ds.init(16);
            defer ds.free();
            ds.append_str("C3-OK:");
            ds.append_cstr("42");
            file::save(path, ds.str_view())!;

            char[] loaded = file::load_new(path)!;
            int file_ok = (loaded.len == 8 && loaded[0] == 'C' && loaded[7] == '2') ? 10 : 0;

            List{int} nums;
            nums.init(4);
            defer nums.free();
            @repeat(4; int k) {
                nums.push(k + 1); // 1, 2, 3, 4
            }

            HashMap{int, int} hm;
            hm.init(8);
            defer hm.free();
            for (usz i = 0; i < nums.len; i++) {
                hm.set((int)i, nums[i] * 3);
            }
            int map_val = hm.get(2)!; // 3 * 3 = 9

            Bonus b = { 5 };
            Scorer sc = &b;
            int sc_val = sc.score(); // 10

            Vec2 v = (Vec2){ 2, 3 } + (Vec2){ 1, 2 }; // (3, 5)
            int[<4>] sv = { 1, 2, 3, 4 };
            int[<4>] sv2 = sv.wzyx + 1; // { 5, 4, 3, 2 }

            int va = sum_va(1, 2, 3); // 6
            // file_ok(10) + map_val(9) + sc_val(10) + v.x(3) + sv2.x(5) + va(6) - 1 = 42
            return file_ok + map_val + sc_val + v.x + sv2.x + va - 1;
        }

        fn int main(String[] args) {
            if (args.len < 2) return 1;
            return run_app(args[1].ptr) ?? 2;
        }
        "#,
    )
    .unwrap();

    let bin = exe_path(&dir, "corpus");
    let build = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "corpus build failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&bin).arg(&data_file).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(42),
        "corpus run failed: status={:?}",
        run.status
    );
}

#[test]
fn c3_cross_tu_interfaces_typeid_faultdef_init_and_mixed_archive() {
    let dir = TempDir::new("badc-cli-c3-cross-tu");

    // 1. Separate `-c` compilation across 3 C3 TUs sharing `shape_api`:
    //    - Cross-TU open-world `interface` dispatch (both `&self` and by-value `self`!)
    //    - Cross-TU `typeid` identity
    //    - Cross-TU `faultdef` equality
    //    - Shared `@export` imports compiled per-file with `badc -c` without duplicate symbols.
    let api = dir.join("shape_api.c3");
    let impl_tu = dir.join("circle_impl.c3");
    let app = dir.join("app.c3");
    std::fs::write(
        &api,
        r#"
        module shape_api;
        faultdef BAD_DIM;
        interface Shape {
            fn int area();
            fn int tag();
        }
        int exported_bias @export("exported_bias") = 10;
        fn int eval_shape(Shape s) @export("eval_shape") {
            return s.area() + s.tag() + exported_bias;
        }
        fn int? check_dim(int d) @export("check_dim") {
            if (d <= 0) return BAD_DIM?;
            return d * 2;
        }
        "#,
    )
    .unwrap();
    std::fs::write(
        &impl_tu,
        r#"
        module circle_impl;
        import shape_api;

        struct Circle (Shape) {
            int radius;
            int id;
        }
        fn int Circle.area(&self) @dynamic => self.radius * self.radius;
        fn int Circle.tag(&self) @dynamic => self.id;

        Circle g_circle = { 4, 7 };
        fn Shape get_circle_shape() @export("get_circle_shape") => &g_circle;
        fn typeid remote_circle_typeid() @export("remote_circle_typeid") => Circle::typeid;
        "#,
    )
    .unwrap();
    std::fs::write(
        &app,
        r#"
        module app;
        import shape_api;
        import circle_impl;

        fn int main() {
            // Cross-TU open-world interface dispatch (area=16, tag=7 via by-val trampoline, bias=10 => 33)
            Shape s = circle_impl::get_circle_shape();
            int v = shape_api::eval_shape(s);
            if (v != 33) return 1;

            // Cross-TU `typeid` stability
            if (s.type != Circle::typeid) return 2;
            if (Circle::typeid != circle_impl::remote_circle_typeid()) return 3;

            // Cross-TU `faultdef` equality
            int? bad = shape_api::check_dim(-5);
            if (catch err = bad) {
                if (err != shape_api::BAD_DIM) return 4;
            } else {
                return 5;
            }
            if ((shape_api::check_dim(6) ?? 0) != 12) return 6;
            return 0;
        }
        "#,
    )
    .unwrap();

    // Compile all 3 separately with one `badc -c` invocation (into dir).
    let compile = badc()
        .current_dir(dir.join("."))
        .args(["-c", "-O", "--verify-ssa"])
        .arg(&api)
        .arg(&impl_tu)
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "separate -c failed:\n{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let bin = exe_path(&dir, "cross_tu_app");
    let link = badc()
        .args(["-O", "--verify-ssa"])
        .arg(dir.join("shape_api.o"))
        .arg(dir.join("circle_impl.o"))
        .arg(dir.join("app.o"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "cross-TU link failed:\n{}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(0),
        "cross-TU app failed: status={:?}",
        run.status
    );

    // 2. `@init`, `@finalizer`, runtime global init, and mixed C+C3 `--ar` linked with a C `main()`.
    let c3_mod = dir.join("c3_init.c3");
    let c_part = dir.join("c_part.c");
    let c_main = dir.join("c_main.c");
    std::fs::write(
        &c3_mod,
        r#"
        module c3_init;
        fn int compute_seed() => 20;
        int init_state @export("init_state") = 0;
        fn void seed_on_load() @init(10) {
            init_state = compute_seed();
        }
        fn void bump_on_load() @init(50) {
            init_state += 12;
        }
        fn int c3_read_state() @export("c3_read_state") => init_state;
        "#,
    )
    .unwrap();
    std::fs::write(
        &c_part,
        r#"
        int c_bonus(void) { return 10; }
        "#,
    )
    .unwrap();
    std::fs::write(
        &c_main,
        r#"
        extern int init_state;
        extern int c3_read_state(void);
        extern int c_bonus(void);
        int main(void) {
            if (init_state != 32) return 1;
            return c3_read_state() + c_bonus();
        }
        "#,
    )
    .unwrap();

    let mix_ar = dir.join("libmix.a");
    let ar = badc()
        .args(["--ar", "-O", "--verify-ssa"])
        .arg(&c3_mod)
        .arg(&c_part)
        .arg("-o")
        .arg(&mix_ar)
        .output()
        .unwrap();
    assert!(
        ar.status.success(),
        "mixed C+C3 --ar failed:\n{}",
        String::from_utf8_lossy(&ar.stderr)
    );
    let mix_bin = exe_path(&dir, "mix_c_main");
    let mix_link = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&c_main)
        .arg(&mix_ar)
        .arg("-o")
        .arg(&mix_bin)
        .output()
        .unwrap();
    assert!(
        mix_link.status.success(),
        "C main + mixed archive link failed:\n{}",
        String::from_utf8_lossy(&mix_link.stderr)
    );
    let mix_run = Command::new(&mix_bin).output().unwrap();
    assert_eq!(
        mix_run.status.code(),
        Some(42),
        "C main + C3 @init archive run failed: status={:?}",
        mix_run.status
    );
}

#[test]
fn c3_cli_defines_embed_printfn_and_dwarf() {
    let dir = TempDir::new("badc-cli-c3-defines");
    let data_file = dir.join("greeting.txt");
    let src_file = dir.join("app.c3");
    let out_bin = exe_path(&dir, "app");

    std::fs::write(&data_file, b"EMBED!").unwrap();
    std::fs::write(
        &src_file,
        r#"
        import std::io;

        struct Item { int id; int count; }
        enum Status : int { OK = 0, DONE = 7 }

        fn int main() {
            char[6] raw = $embed("greeting.txt");
            String emb = (String)raw[0:6];
            String tag = $feature(ENABLE_TAG) ??? "ON" : "OFF";
            ZString cstr = "world";
            Item it = { 3, 9 };
            Status st = DONE;
            io::printfn("emb=%s tag=%s c=%s n=%d hex=%04x f=%.2f b=%b %%",
                emb, tag, cstr, -7, 0x2a, 1.5, true);
            return it.id + it.count + (int)st;
        }
        "#,
    )
    .unwrap();

    let comp = badc()
        .args(["-g", "-DENABLE_TAG", "-O", "--verify-ssa"])
        .arg(&src_file)
        .arg("-o")
        .arg(&out_bin)
        .output()
        .unwrap();
    assert!(
        comp.status.success(),
        "badc -g -DENABLE_TAG compile failed:\n{}",
        String::from_utf8_lossy(&comp.stderr)
    );

    let run = Command::new(&out_bin).output().unwrap();
    assert_eq!(run.status.code(), Some(19));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert_eq!(
        stdout.trim(),
        "emb=EMBED! tag=ON c=world n=-7 hex=002a f=1.50 b=1 %",
        "unexpected printfn output: {stdout:?}"
    );
}

/// Each numeric type and the difference between text, a character slice
/// and a character pointer. The C3 library, when present, prints the same bytes.
#[test]
fn c3_printf_formats_every_integer_and_float_type() {
    let dir = TempDir::new("badc-cli-c3-printf-types");
    let src = dir.join("fmt.c3");
    std::fs::write(
        &src,
        r#"
        import std::io;
        fn int main() {
            String text = "text";
            ZString zstr = "terminated";
            char[] bytes = {65, 66};
            char* address = (char*)(uptr)0xabc;
            io::printfn("%s|%s", String::typeid == char[]::typeid, ZString::typeid == char*::typeid);
            io::printfn("%s|%s|%s|%s|%s|%s", text, zstr, bytes, address, "literal", $$FUNC);
            ulong x = 9223372036854775808;
            int128 z = int128::min;
            short s = -1;
            io::printfn("%d|%d|%s|%s|%d", x, z, s, 1.5, 2.5);
            io::printfn("%d %d|%d %d|%d %d|%d %d|%d %d", ichar::min, ichar::max, short::min, short::max,
                        int::min, int::max, long::min, long::max, int128::min, int128::max);
            io::printfn("%d %d|%d %d|%d %d|%d %d|%d %d", char::min, char::max, ushort::min, ushort::max,
                        uint::min, uint::max, ulong::min, ulong::max, uint128::min, uint128::max);
            io::printfn("%s %x %o|%s %x|%s %X|%s %#x|%s %b", ichar::min, ichar::min, ichar::max, short::min, short::max,
                        int::min, int::max, long::min, long::max, int128::min, (ichar)5);
            io::printfn("%s %x|%s %x|%s %x|%s %X|%s %x", char::max, char::max, ushort::max, ushort::max,
                        uint::max, uint::max, ulong::max, ulong::max, uint128::max, uint128::max);
            io::printfn("%f %e %g %s %a", (float16)-65504.0, (float16)0.000061035, (float16)1.5, (float16)2.5, (float16)-3.0);
            io::printfn("%f %e %g %s %a", (bfloat)-1.5, (bfloat)3.3895313892515355e38, (bfloat)0.1, (bfloat)2.5, (bfloat)-3.0);
            io::printfn("%f %e %g %s %a", float::max, float::min, (float)0.1, (float)-2.5, (float)1e-45);
            io::printfn("%.3f %e %.17g %s %a", double::max, double::min, 0.1, -0.0, 5e-324);
            io::printfn("%f|%F|%e|%g|%10.4s|%-8d|%08.3f|%+.2e|%#.0f|%.3a", double::inf, -double::inf, double::nan,
                        1e-5, 3.14159, -42, -3.14159, 12345.678, 2.5, 1.0 / 3);
            return 0;
        }
        "#,
    )
    .unwrap();
    let expected = concat!(
        "false|false\n",
        "text|terminated|[65, 66]|0xabc|literal|main\n",
        "9223372036854775808|-170141183460469231731687303715884105728|-1|1.500000|2\n",
        "-128 127|-32768 32767|-2147483648 2147483647|-9223372036854775808 9223372036854775807|-170141183460469231731687303715884105728 170141183460469231731687303715884105727\n",
        "0 255|0 65535|0 4294967295|0 18446744073709551615|0 340282366920938463463374607431768211455\n",
        "-128 -80 177|-32768 7fff|-2147483648 7FFFFFFF|-9223372036854775808 0x7fffffffffffffff|-170141183460469231731687303715884105728 101\n",
        "255 ff|65535 ffff|4294967295 ffffffff|18446744073709551615 FFFFFFFFFFFFFFFF|340282366920938463463374607431768211455 ffffffffffffffffffffffffffffffff\n",
        "-65504.000000 6.103516e-05 1.5 2.500000 -0x1.8p+1\n",
        "-1.500000 3.389531e+38 0.100098 2.500000 -0x1.8p+1\n",
        "340282346638528859811704183484516925440.000000 -3.402823e+38 0.1 -2.500000 0x1p-149\n",
        "179769313486231570814527423731704356798070567525844996598917476803157260780028538760589558632766878171540458953514382464234321326889464182768467546703537516986049910576551282076245490090389328944075868508455133942304583236903222948165808559332123348274797826204144723168738177180919299881250404026184124858368.000 -1.797693e+308 0.10000000000000001 -0.000000 0x1p-1074\n",
        "inf|-INF|nan|1e-05|  3.141590|-42     |-003.142|+1.23e+04|2.|0x1.554p-2\n",
    );
    let c3_std = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demos/c3/src/lib/std");
    let mut libraries = vec![None];
    if c3_std.is_dir() {
        libraries.push(Some(c3_std));
    }
    for library in libraries {
        let exe = exe_path(&dir, "fmt");
        let mut cmd = badc();
        if let Some(std_dir) = &library {
            cmd.arg("--c3-stdlib").arg(std_dir);
        }
        let comp = cmd.arg(&src).arg("-o").arg(&exe).output().unwrap();
        assert!(
            comp.status.success(),
            "compile with {library:?} failed:\n{}",
            String::from_utf8_lossy(&comp.stderr)
        );
        let run = Command::new(&exe).output().unwrap();
        assert_eq!(run.status.code(), Some(0));
        let stdout = String::from_utf8(run.stdout).unwrap().replace("\r\n", "\n");
        assert_eq!(stdout, expected, "output with {library:?}");
    }
}

#[test]
fn c3_separate_compile_c_o_shared_globals_and_printfn_precision() {
    let dir = TempDir::new("badc-cli-c3-separate");
    let shared = dir.join("shared.c3");
    let main_c3 = dir.join("main.c3");
    let shared_o = dir.join("shared.o");
    let main_o = dir.join("main.o");
    let bin = exe_path(&dir, "shared_app");

    // Non-@export public global + function shared across separate `badc -c -o` TUs (#10, #11),
    // plus `%.3s` / `%6.3s` precision on String and null-safe printfn (#24).
    std::fs::write(
        &shared,
        r#"
        module shared;
        int counter = 10;
        fn int bump(int d) {
            counter += d;
            return counter;
        }
        "#,
    )
    .unwrap();
    std::fs::write(
        &main_c3,
        r#"
        module app;
        import shared;
        import std::io;
        fn int main() {
            shared::counter += 5;
            int v = shared::bump(7);
            String word = "abcdef";
            ZString np = null;
            short ch = 65;
            int nz = 256;
            io::printfn("%.3s|%5.3s|%s|%c|%b", word, word, np, ch, nz);
            return v + shared::counter;
        }
        "#,
    )
    .unwrap();

    for (src, obj) in [(&shared, &shared_o), (&main_c3, &main_o)] {
        let out = badc()
            .args(["-c", "-O", "--verify-ssa"])
            .arg(src)
            .arg("-o")
            .arg(obj)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc -c -o failed for {}:\n{}",
            src.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let link = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&shared_o)
        .arg(&main_o)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "link of separate -c -o TUs failed:\n{}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    // counter starts 10, +5 = 15, bump(7) -> 22, v + counter = 44.
    assert_eq!(run.status.code(), Some(44));
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).trim(),
        "abc|  abc|(null)|A|100000000"
    );
}

/// A constset member defined by an earlier member's name has that member's
/// value: in the C3 stdlib, `Errno.EWOULDBLOCK` is `EAGAIN` on macOS and
/// Linux and a value of its own on Windows, for every native target.
#[test]
fn c3_errno_members_naming_others_take_their_values() {
    let c3_std = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demos/c3/src/lib/std");
    if !c3_std.is_dir() {
        return;
    }
    let dir = TempDir::new("badc-cli-c3-errno");
    let src = dir.join("errno.c3");
    for (target, would_block, again) in [
        ("macos-aarch64", 35, 35),
        ("linux-x64", 11, 11),
        ("linux-aarch64", 11, 11),
        ("windows-x64", 140, 11),
        ("windows-arm64", 140, 11),
    ] {
        std::fs::write(
            &src,
            format!(
                "import libc;\n$assert (int)libc::Errno.EWOULDBLOCK == {would_block};\n\
                 $assert (int)libc::Errno.EAGAIN == {again};\nfn int main() => 0;\n"
            ),
        )
        .unwrap();
        let out = badc()
            .arg("-fsyntax-only")
            .arg(format!("--target={target}"))
            .arg("--c3-stdlib")
            .arg(&c3_std)
            .arg(&src)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{target}:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// A member whose `@feat` does not hold on the target is dropped before the
/// rest are numbered: in the C3 stdlib, `SocketOption.REUSEPORT` is
/// `@feat(!WIN32)`, so on Windows the members after it move down one.
#[test]
fn c3_socket_options_are_numbered_without_the_disabled_member() {
    let c3_std = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demos/c3/src/lib/std");
    if !c3_std.is_dir() {
        return;
    }
    let dir = TempDir::new("badc-cli-c3-sockopt");
    let src = dir.join("sockopt.c3");
    for target in [
        "macos-aarch64",
        "linux-x64",
        "linux-aarch64",
        "windows-x64",
        "windows-arm64",
    ] {
        let (keepalive, dontroute, defined, len) = match target.starts_with("windows") {
            true => (1, 4, "!", 5),
            false => (2, 5, "", 6),
        };
        std::fs::write(
            &src,
            format!(
                "import std::net;\n$assert (int)net::SocketOption.REUSEADDR == 0;\n\
                 $assert (int)net::SocketOption.KEEPALIVE == {keepalive};\n\
                 $assert (int)net::SocketOption.DONTROUTE == {dontroute};\n\
                 $assert {defined}$defined(net::SocketOption.REUSEPORT);\n\
                 $assert net::SocketOption::values.len == {len};\nfn int main() => 0;\n"
            ),
        )
        .unwrap();
        let out = badc()
            .arg("-fsyntax-only")
            .arg(format!("--target={target}"))
            .arg("--c3-stdlib")
            .arg(&c3_std)
            .arg(&src)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{target}:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// An array associated value is a constant: the SHA-512 and SHA-384
/// initial states read at compile time, and the SHA-512 digest of "abc"
/// (FIPS 180-4) computed at run time from them.
#[test]
fn c3_sha512_reads_its_initial_state_from_an_associated_value() {
    let c3_std = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demos/c3/src/lib/std");
    if !c3_std.is_dir() {
        return;
    }
    let dir = TempDir::new("badc-cli-c3-sha512");
    let src = dir.join("sha.c3");
    std::fs::write(
        &src,
        "import std::hash::sha512;\n\
         $assert sha512::HashTruncationType.SHA512.initial_state[0] == 0x6a09e667f3bcc908;\n\
         $assert sha512::HashTruncationType.SHA384.initial_state[7] == 0x47b5481dbefa4fa4;\n\
         fn int main() {\n  char[64] d = sha512::hash(\"abc\");\n\
         char[64] want = x\"ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
         2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f\";\n\
         return d == want ? 100 : 1;\n}\n",
    )
    .unwrap();
    let bin = exe_path(&dir, "sha");
    let out = badc()
        .arg("--c3-stdlib")
        .arg(&c3_std)
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(100));
}

/// What makes a definition the standard library's is its file, bundled or
/// under `--c3-stdlib`, not its module's name: a user's `libc::` or `std::`
/// module, and a method a user adds to `String`, are defined in their own
/// object, compiled with the program or apart from it.
#[test]
fn c3_user_modules_with_standard_names_are_defined_in_their_own_object() {
    let dir = TempDir::new("badc-cli-c3-user-std-names");
    let std_dir = dir.join("custom").join("std");
    std::fs::create_dir_all(std_dir.join("core")).unwrap();
    std::fs::write(
        std_dir.join("core").join("builtin.c3"),
        "module std::core::builtin;\nconst int UNUSED @builtin = 1;\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("lib.c3"),
        "module libc::extra;\nfn int twice(int x) => 2 * x;\n\
         module std::mine;\nfn int thrice(int x) => 3 * x;\n\
         module ext;\nfn int String.dlen(self) => (int)self.len * 2;\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app.c3"),
        "module app;\nimport libc::extra, std::mine, ext;\n\
         fn int main() => extra::twice(4) + mine::thrice(1) + \"abc\".dlen() - 17;\n",
    )
    .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("custom"), dir.join("linked")).unwrap();
    let libs = [
        None,
        Some(std_dir),
        #[cfg(unix)]
        Some(dir.join("linked").join("std")),
    ];
    let exe = |name: String| format!("{name}{}", std::env::consts::EXE_SUFFIX);
    for (i, lib) in libs.iter().enumerate() {
        let run = |args: &[&str]| {
            let mut cmd = badc();
            cmd.current_dir(&dir);
            if let Some(l) = lib {
                cmd.arg("--c3-stdlib").arg(l);
            }
            cmd.args(args).output().unwrap()
        };
        let ok = |out: std::process::Output, what: &str| {
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{what} with {lib:?}:\n{err}");
        };
        let runs = |name: &str| Command::new(dir.join(name)).status().unwrap().code();
        let (together, apart) = (exe(format!("together{i}")), exe(format!("apart{i}")));
        ok(run(&["lib.c3", "app.c3", "-o", &together]), "together");
        assert_eq!(runs(&together), Some(0), "together with {lib:?}");
        ok(run(&["-c", "lib.c3", "app.c3"]), "-c both");
        ok(run(&["-c", "lib.c3", "-o", "alone.o"]), "-c lib");
        ok(run(&["app.o", "alone.o", "-o", &apart]), "link");
        assert_eq!(runs(&apart), Some(0), "apart with {lib:?}");
        let only = run(&["app.o", "-o", &exe(String::from("only"))]);
        assert!(
            !only.status.success(),
            "app.o carries the library's definitions"
        );
    }
}

/// A `.c3i` interface file declares definitions another object holds:
/// its variables and bodiless functions, methods and generic functions
/// included, take the names their definitions have, an `@export` its
/// external name, and an `extern fn` its C name.
#[test]
fn c3_interface_declarations_link_to_their_definitions() {
    let dir = TempDir::new("badc-cli-c3-interface");
    let lib = "module mylib::extra;\nimport g;\nint counter = 5;\nstruct Foo { int v; }\n\
               fn int Foo.get(&self) => self.v;\nfn int twice(int x) => 2 * x;\n\
               fn int ex1() @export => 11;\nfn int ex2() @export(\"ex_two\") => 12;\n\
               fn int use_id() @export => g::id{int}(1);\n\
               module g <Type> @export;\nfn Type id(Type x) => x;\n";
    let iface = "module mylib::extra;\nint counter;\nstruct Foo { int v; }\n\
                 fn int Foo.get(&self);\nfn int twice(int x);\nfn int ex1() @export;\n\
                 fn int ex2() @export(\"ex_two\");\nextern fn int abs(int x);\n\
                 module g <Type> @export;\nfn Type id(Type x);\n";
    let app = "module app;\nimport mylib::extra, g;\nfn int main() {\n\
               Foo f = { 3 };\n\
               return extra::twice(4) + extra::counter + f.get() + extra::ex1() + extra::ex2()\n\
               + extra::abs(-2) + g::id{int}(5) - 46;\n}\n";
    std::fs::write(dir.join("lib.c3"), lib).unwrap();
    std::fs::write(dir.join("lib.c3i"), iface).unwrap();
    std::fs::write(dir.join("app.c3"), app).unwrap();
    let build = |args: &[&str]| {
        let out = badc().args(args).current_dir(&*dir).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "badc {args:?}:\n{err}");
    };
    build(&["-c", "lib.c3", "-o", "lib.o"]);
    let exe = exe_path(&dir, "app");
    build(&["app.c3", "lib.c3i", "lib.o", "-o", &exe.to_string_lossy()]);
    assert_eq!(Command::new(&exe).status().unwrap().code(), Some(0));
}

#[test]
fn c3_custom_stdlib_dir() {
    let dir = TempDir::new("badc-cli-c3-stdlib");
    let std_dir = dir.join("custom_lib").join("std");
    std::fs::create_dir_all(std_dir.join("core")).unwrap();
    std::fs::create_dir_all(std_dir.join("io")).unwrap();

    std::fs::write(
        std_dir.join("core").join("builtin.c3"),
        r#"
        module std::core::builtin;
        const int MAGIC_BIAS @builtin = 10;
        "#,
    )
    .unwrap();
    std::fs::write(
        std_dir.join("io").join("io.c3"),
        r#"
        module std::io;
        fn int custom_add(int a, int b) => a + b + MAGIC_BIAS;
        "#,
    )
    .unwrap();
    // Duplicate .c3i alongside .c3 should be ignored.
    std::fs::write(
        std_dir.join("io").join("io.c3i"),
        "module std::io;\nfn int custom_add(int a, int b);\n",
    )
    .unwrap();

    let app = dir.join("app.c3");
    std::fs::write(
        &app,
        r#"
        module app;
        import std::io;
        fn int main() {
            return io::custom_add(12, 20);
        }
        "#,
    )
    .unwrap();

    for stdlib_arg in [std_dir.clone(), dir.join("custom_lib")] {
        let out = badc()
            .args(["--jit", "--c3-stdlib"])
            .arg(&stdlib_arg)
            .arg(&app)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(42),
            "--c3-stdlib={} failed:\n{}",
            stdlib_arg.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn c3_library_c3l_manifest() {
    let dir = TempDir::new("badc-cli-c3-c3l");
    let lib_dir = dir.join("calc.c3l");
    std::fs::create_dir_all(lib_dir.join("inc")).unwrap();
    std::fs::write(lib_dir.join("inc").join("bias.h"), "#define C_BIAS 7\n").unwrap();
    std::fs::write(
        lib_dir.join("helper.c"),
        r#"
        #include "bias.h"
        int c_helper_mul(int x) { return x * 3 + C_BIAS; }
        "#,
    )
    .unwrap();
    std::fs::write(
        lib_dir.join("calc.c3"),
        r#"
        module calc;
        extern fn int c_helper_mul(int x);
        fn int compute(int x) => c_helper_mul(x) + 5;
        "#,
    )
    .unwrap();
    std::fs::write(
        lib_dir.join("manifest.json"),
        r#"
        {
            // A .c3l manifest with comments and trailing commas
            "provides": "calc",
            "c-sources": [ "helper.c", ],
            "c-include-dirs": [ "inc", ],
        }
        "#,
    )
    .unwrap();

    let main_c3 = dir.join("main.c3");
    std::fs::write(
        &main_c3,
        r#"
        module app;
        import calc;
        fn int main() => calc::compute(10); // 10*3 + 7 + 5 = 42
        "#,
    )
    .unwrap();
    let bin = exe_path(&dir, "c3l_app");
    let out = badc()
        .arg(format!("--c3-lib={}", lib_dir.display()))
        .arg(&main_c3)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "--c3-lib native link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn c3_project_json_build_and_targets() {
    let dir = TempDir::new("badc-cli-c3-project");
    let proj = dir.join("demo_proj");
    std::fs::create_dir_all(proj.join("src").join("sub")).unwrap();
    std::fs::create_dir_all(proj.join("csource").join("inc")).unwrap();
    std::fs::create_dir_all(proj.join("lib").join("greeter.c3l")).unwrap();

    std::fs::write(
        proj.join("csource").join("inc").join("cfg.h"),
        "#define PROJ_K 4\n",
    )
    .unwrap();
    std::fs::write(
        proj.join("csource").join("native.c"),
        r#"
        #include "cfg.h"
        int c_bonus(int x) { return x + PROJ_K; }
        "#,
    )
    .unwrap();
    std::fs::write(
        proj.join("lib").join("greeter.c3l").join("manifest.json"),
        r#"{ "provides": "greeter", "sources": [ "greeter.c3" ], }"#,
    )
    .unwrap();
    std::fs::write(
        proj.join("lib").join("greeter.c3l").join("greeter.c3"),
        "module greeter;\nfn int base_val() => 20;\n",
    )
    .unwrap();
    std::fs::write(
        proj.join("src").join("sub").join("math.c3"),
        r#"
        module demo::math;
        fn int feat_val() @feat(EXTRA_BOOST) => 18;
        fn int feat_val() @feat(!EXTRA_BOOST) => 1;
        "#,
    )
    .unwrap();
    std::fs::write(
        proj.join("src").join("main.c3"),
        r#"
        module demo;
        import demo::math, greeter;
        extern fn int c_bonus(int x);
        fn int main() {
            return c_bonus(greeter::base_val() + math::feat_val()); // 20 + 18 + 4 = 42
        }
        "#,
    )
    .unwrap();
    std::fs::write(
        proj.join("project.json"),
        r#"
        {
            // C3 project.json with relaxed JSON syntax
            "version": "0.1.0",
            "sources": [ "src/**" ],
            "dependency-search-paths": [ "./lib" ],
            "dependencies": [ "greeter", ],
            "features": [ "EXTRA_BOOST", ],
            "targets": {
                "demo_app": {
                    "type": "executable",
                    "c-sources": [ "./csource/*.c" ],
                    "c-include-dirs": [ "./csource/inc" ],
                },
                "demo_lib": {
                    "type": "static-lib",
                    "sources-override": [ "src/sub/**" ],
                },
            },
        }
        "#,
    )
    .unwrap();

    // 1. Default executable target (linked with C source + .c3l dep + feature).
    let bin = exe_path(&dir, "demo_app");
    let out = badc()
        .arg("--c3-project")
        .arg(&proj)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "--c3-project build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));

    // 2. Static library target selected explicitly via --c3-target=demo_lib.
    let lib_a = dir.join("libdemo.a");
    let out_lib = badc()
        .arg(format!(
            "--c3-project={}",
            proj.join("project.json").display()
        ))
        .arg("--c3-target=demo_lib")
        .arg("-o")
        .arg(&lib_a)
        .output()
        .unwrap();
    assert!(
        out_lib.status.success(),
        "--c3-project --c3-target=demo_lib failed:\n{}",
        String::from_utf8_lossy(&out_lib.stderr)
    );
    assert!(std::fs::read(&lib_a).unwrap().starts_with(b"!<arch>\n"));
}

#[test]
fn c3_cli_json_paths_symlinks_and_printf() {
    let dir = TempDir::new("badc-cli-c3-paths");

    // 1. Unterminated `/*` block comment in project.json must fail.
    let bad_comment = dir.join("bad_comment.json");
    std::fs::write(&bad_comment, r#"{ /* unterminated"#).unwrap();
    let out = badc()
        .arg("--c3-project")
        .arg(&bad_comment)
        .arg("-fsyntax-only")
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "unterminated block comment in project.json should fail"
    );

    // 2. Dependency traversal (`../evil`) and escaping source glob (`../..`) must fail.
    let bad_dep = dir.join("bad_dep");
    std::fs::create_dir_all(bad_dep.join("src")).unwrap();
    std::fs::write(bad_dep.join("src").join("main.c3"), "fn int main() => 0;").unwrap();
    std::fs::write(
        bad_dep.join("project.json"),
        r#"{ "sources": ["src/**"], "dependencies": ["../evil"] }"#,
    )
    .unwrap();
    let out = badc()
        .arg("--c3-project")
        .arg(&bad_dep)
        .arg("-fsyntax-only")
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "dependency path traversal must be rejected"
    );

    let bad_src = dir.join("bad_src");
    std::fs::create_dir_all(&bad_src).unwrap();
    std::fs::write(
        bad_src.join("project.json"),
        r#"{ "sources": ["../../escape.c3"] }"#,
    )
    .unwrap();
    let out = badc()
        .arg("--c3-project")
        .arg(&bad_src)
        .arg("-fsyntax-only")
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "source glob escaping project root must be rejected"
    );

    // 3. `$embed("../secret.txt")` escaping source root must fail.
    std::fs::write(dir.join("secret.txt"), "TOPSECRET").unwrap();
    let emb_sub = dir.join("emb_sub");
    std::fs::create_dir_all(&emb_sub).unwrap();
    let bad_emb = emb_sub.join("bad_emb.c3");
    std::fs::write(
        &bad_emb,
        r#"fn int main() { char[9] s = $embed("../secret.txt"); return (int)s[0]; }"#,
    )
    .unwrap();
    let out = badc().arg("-fsyntax-only").arg(&bad_emb).output().unwrap();
    assert!(
        !out.status.success(),
        "$embed escaping source/search root must be rejected"
    );

    // 4. A symlinked source, an unpaired surrogate and a UTF-8 escape, a bare
    //    `project.json` in the working directory, `sources-override: []`, and
    //    `output` against the target's `name` for an executable.
    let proj = dir.join("cwd_proj");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::create_dir_all(proj.join("lib").join("empty_lib.c3l")).unwrap();
    // Unused file inside empty_lib.c3l has a deliberate syntax error; `sources-override: []`
    // must skip loading it instead of falling back to directory discovery.
    std::fs::write(
        proj.join("lib").join("empty_lib.c3l").join("broken.c3"),
        "this is invalid c3 syntax @@@@",
    )
    .unwrap();
    std::fs::write(
        proj.join("lib").join("empty_lib.c3l").join("manifest.json"),
        r#"{ "provides": "empty_lib", "sources-override": [] }"#,
    )
    .unwrap();
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(proj.join("src"), proj.join("src").join("loop_link"));
    }
    std::fs::write(
        proj.join("src").join("main.c3"),
        r#"
        module app;
        import std::io;
        fn int main() {
            ZString cstr = "hello";
            void* p = null;
            void* q = (void*)(uptr)0xabc;
            io::printfn("%s|%p|%p|%8p|%4p", cstr, p, q, q, p);
            return 0;
        }
        "#,
    )
    .unwrap();
    std::fs::write(
        proj.join("project.json"),
        "{\n  \"note\": \"\\uD800\\u0041 \\\u{00e9}\",\n  \"output\": \"ignored_root_out\",\n  \"sources\": [ \"src/**\" ],\n  \"dependencies\": [ \"empty_lib\" ],\n  \"targets\": {\n    \"app_bin\": { \"type\": \"executable\", \"name\": \"my_exe\" },\n    \"lib_tgt\": { \"type\": \"static-lib\", \"name\": \"my_lib\" }\n  }\n}\n",
    )
    .unwrap();

    // Bare `project.json` in CWD without `-o` -> creates `my_exe` (or `my_exe.exe` on Windows).
    let out_exe = badc()
        .current_dir(&proj)
        .args(["--c3-project", "project.json"])
        .output()
        .unwrap();
    assert!(
        out_exe.status.success(),
        "bare project.json in CWD failed:\n{}",
        String::from_utf8_lossy(&out_exe.stderr)
    );
    let built_exe = exe_path(&proj, "my_exe");
    assert!(
        built_exe.is_file(),
        "expected executable at {:?}",
        built_exe
    );
    let run = Command::new(&built_exe).output().unwrap();
    assert_eq!(run.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&run.stdout);
    // `%s` prints `hello` (not raw pointer bytes), and `%p` prints a null
    // pointer as the C3 library's formatter does on every host.
    assert_eq!(
        stdout.replace("\r\n", "\n"),
        "hello|0|0xabc|0x00000abc|0000\n",
        "unexpected printfn %s|%p output"
    );

    // A static library target creates `libmy_lib.a`, not `libignored_root_out.a`.
    let out_lib = badc()
        .current_dir(&proj)
        .args(["--c3-project", "project.json", "--c3-target=lib_tgt"])
        .output()
        .unwrap();
    assert!(
        out_lib.status.success(),
        "static-lib target failed:\n{}",
        String::from_utf8_lossy(&out_lib.stderr)
    );
    assert!(
        proj.join("libmy_lib.a").is_file(),
        "expected libmy_lib.a (target name, not root output)"
    );
}

/// An `asm { }` block clobbers the registers its instructions write without
/// naming them: SYSCALL loads RCX with the return address and R11 with
/// RFLAGS (SDM vol. 2), so no value computed before it is read from either.
#[test]
fn c3_asm_block_syscall_clobbers_rcx_and_r11() {
    let dir = TempDir::new("badc-cli-c3-asm-syscall");
    let src = dir.join("clob.c3");
    std::fs::write(
        &src,
        r#"module clob;
fn long f(long a, long b, long c, long d, long e)
{
    long x = a * 3; long y = b * 5; long z = c * 7; long w = d * 11; long v = e * 13;
    asm { movq $rax, 39; syscall; }
    return x + y + z + w + v;
}
fn int main() { return (int)f(1, 2, 3, 4, 5); }
"#,
    )
    .unwrap();
    let asm = dir.join("clob.s");
    let out = badc()
        .args(["--target", "linux-x64", "-O", "-S"])
        .arg(&src)
        .arg("-o")
        .arg(&asm)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(&asm).unwrap();
    let body = text
        .split("__c3_clob_f:")
        .nth(1)
        .and_then(|f| f.split("syscall").nth(1))
        .and_then(|tail| tail.split("ret").next())
        .unwrap_or_else(|| panic!("no syscall in f:\n{text}"));
    for reg in ["%rcx", "%ecx", "%r11"] {
        assert!(!body.contains(reg), "{reg} read after the syscall:\n{text}");
    }
}

/// `@export` publishes a symbol to other units; a freestanding executable
/// with nothing to bind stays static, its export or not.
#[test]
fn c3_freestanding_export_leaves_the_image_static() {
    let dir = TempDir::new("badc-cli-c3-freestanding-export");
    let src = dir.join("fs.c3");
    std::fs::write(
        &src,
        "module fs;\n\
         fn void sys_exit(long code) { asm { movq $rax, 60; movq $rdi, code; syscall; } }\n\
         fn void start() @export(\"_start\") { sys_exit(7); }\n",
    )
    .unwrap();
    let image = dir.join("fs");
    let out = badc()
        .args(["--target", "linux-x64", "--freestanding", "--entry=_start"])
        .arg(&src)
        .arg("-o")
        .arg(&image)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let elf = std::fs::read(&image).unwrap();
    let u64at = |o: usize| u64::from_le_bytes(elf[o..o + 8].try_into().unwrap()) as usize;
    let u16at = |o: usize| u16::from_le_bytes(elf[o..o + 2].try_into().unwrap()) as usize;
    let p_types: Vec<u32> = (0..u16at(56))
        .map(|i| u32::from_le_bytes(elf[u64at(32) + i * 56..][..4].try_into().unwrap()))
        .collect();
    const PT_DYNAMIC: u32 = 2;
    const PT_INTERP: u32 = 3;
    assert_eq!(u16at(16), 2, "ET_EXEC");
    assert!(
        !p_types.contains(&PT_INTERP) && !p_types.contains(&PT_DYNAMIC),
        "{p_types:x?}"
    );
}

/// `float16` and `bfloat` conversions from `float` and `double` round once to
/// nearest even, and a NaN keeps its sign and leading payload and is quiet, as
/// compiler-rt's truncation gives; a `float16` widens exactly, a NaN quieted.
#[test]
fn c3_half_conversions_round_once_and_quiet_a_nan() {
    let dir = TempDir::new("badc-cli-c3-half");
    let src = dir.join("half.c3");
    std::fs::write(
        &src,
        r#"
        fn ushort h32(float f) => bitcast((float16)f, ushort);
        fn ushort h64(double d) => bitcast((float16)d, ushort);
        fn ushort b32(float f) => bitcast((bfloat)f, ushort);
        fn ushort b64(double d) => bitcast((bfloat)d, ushort);
        fn uint w16(ushort h) => bitcast((float)bitcast(h, float16), uint);

        fn int main() {
            uint[2][12] hs = {
                { 0x7fc00000, 0x7e00 }, { 0x7f800001, 0x7e00 }, { 0xffc12345, 0xfe09 },
                { 0x7f800000, 0x7c00 }, { 0x33000000, 0x0000 }, { 0x33400000, 0x0001 },
                { 0x33c00000, 0x0002 }, { 0x3f801000, 0x3c00 }, { 0x3f803000, 0x3c02 },
                { 0x477ff000, 0x7c00 }, { 0x477fefff, 0x7bff }, { 0x80000001, 0x8000 },
            };
            ulong[2][7] hd = {
                { 0x3ff0020000010000, 0x3c01 }, { 0x3ff0020000000000, 0x3c00 },
                { 0x7ff8000000000000, 0x7e00 }, { 0xfff0000000000001, 0xfe00 },
                { 0x3e60000000000000, 0x0000 }, { 0x3e60000000000001, 0x0001 },
                { 0x40effdffffffffff, 0x7bff },
            };
            uint[2][11] bs = {
                { 0x7fc00000, 0x7fc0 }, { 0x7f800001, 0x7fc0 }, { 0xffc12345, 0xffc1 },
                { 0x3f808000, 0x3f80 }, { 0x3f818000, 0x3f82 }, { 0x3f808001, 0x3f81 },
                { 0x7f7f8000, 0x7f80 }, { 0x00010000, 0x0001 }, { 0x00018000, 0x0002 },
                { 0x00008000, 0x0000 }, { 0x80000001, 0x8000 },
            };
            ulong[2][8] bd = {
                { 0x3ff0100000000000, 0x3f80 }, { 0x3ff0100000000001, 0x3f81 },
                { 0x3ff0100000010000, 0x3f81 }, { 0x7ff8000000000000, 0x7fc0 },
                { 0xfff0000000000001, 0xffc0 }, { 0x47efffffffffffff, 0x7f80 },
                { 0x3800000000000000, 0x0040 }, { 0x37f0000000000000, 0x0020 },
            };
            uint[2][4] ws = {
                { 0x7c01, 0x7fc02000 }, { 0xfd55, 0xffeaa000 }, { 0x0001, 0x33800000 },
                { 0x03ff, 0x387fc000 },
            };
            foreach (i, c : hs) if (h32(bitcast(c[0], float)) != c[1]) return 1 + (int)i;
            foreach (i, c : hd) if (h64(bitcast(c[0], double)) != c[1]) return 20 + (int)i;
            foreach (i, c : bs) if (b32(bitcast(c[0], float)) != c[1]) return 30 + (int)i;
            foreach (i, c : bd) if (b64(bitcast(c[0], double)) != c[1]) return 50 + (int)i;
            foreach (i, c : ws) if (w16((ushort)c[0]) != c[1]) return 60 + (int)i;
            return 42;
        }
        "#,
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("half_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(42), "{tag}");
    }
}

#[test]
fn freestanding_library_keeps_weak_nostrip_stubs() {
    let dir = TempDir::new("badc-c3-weak-stubs");
    std::fs::write(
        dir.join("m.c3"),
        r#"module m;
           import libc;
           fn void* entry(usz n) @export("entry") { return libc::malloc(n); }"#,
    )
    .unwrap();
    for (flag, freestanding) in [
        ("-ffreestanding", true),
        ("--freestanding", true),
        ("-fhosted", false),
    ] {
        let out = badc()
            .current_dir(&dir)
            .args(["--target=linux-x64", flag, "-c", "m.c3"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let obj = badc::parse_native_elf(&std::fs::read(dir.join("m.o")).unwrap()).unwrap();
        for name in ["malloc", "strlen", "__stack_chk_fail"] {
            let weak = obj.symbols.iter().any(|s| {
                s.name == name && s.binding == 2 && s.section == badc::NativeSymSection::Text
            });
            assert_eq!(weak, freestanding, "{flag}: {name}");
        }
    }
}

#[test]
fn library_nostrip_retains_weak_code_and_data() {
    let dir = TempDir::new("badc-c3-nostrip");
    let stdlib = dir.join("custom/std/util");
    std::fs::create_dir_all(&stdlib).unwrap();
    std::fs::write(
        stdlib.join("stubs.c3"),
        r#"module std::util;
        fn int stub() @weak @nostrip @cname("stub") { return 4; }
        int fallback @weak @nostrip @cname("fallback") = 8;
        fn int unused_fn() @cname("absent") { return 3; }
    "#,
    )
    .unwrap();
    std::fs::write(
        dir.join("use.c3"),
        r#"module caller; import std::util;
        fn int run() @export("run") => 1;"#,
    )
    .unwrap();
    let out = badc()
        .current_dir(&dir)
        .args([
            "--target=linux-x64",
            "--c3-stdlib=custom/std",
            "-c",
            "use.c3",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let obj = badc::parse_native_elf(&std::fs::read(dir.join("use.o")).unwrap()).unwrap();
    for name in ["stub", "fallback"] {
        assert!(
            obj.symbols.iter().any(|s| s.name == name && s.binding == 2),
            "{name}"
        );
    }
    assert!(!obj.symbols.iter().any(|s| s.name == "absent"));
}

#[test]
fn project_c_sources_cannot_reintroduce_a_whole_program_input() {
    let dir = TempDir::new("badc-c3-project-sources");
    std::fs::create_dir(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/unit.c3"), "module unit; fn int value() => 5;").unwrap();
    std::fs::write(
        dir.join("project.json"),
        r#"{
        "sources": ["src/*.c3"],
        "targets": {
            "invalid": {"type":"executable", "c-sources":["src/*.c3"]},
            "lib": {"type":"static-lib"}
        }
    }"#,
    )
    .unwrap();
    let check = |args: &[&str], message: &str| {
        let out = badc()
            .current_dir(&dir)
            .args(["--c3-project", "."])
            .args(args)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.code() == Some(1) && err.contains(message),
            "{args:?}: {err}"
        );
    };
    check(&["--c3-target=invalid", "-fsyntax-only"], "in c-sources");
    #[cfg(feature = "zig")]
    check(&["--c3-target=lib", "other.zig"], "cannot combine");
}
