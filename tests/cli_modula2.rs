use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "cli_modula2/byte_alignment.rs"]
mod byte_alignment;
#[path = "cli_modula2/c_abi.rs"]
mod c_abi;
#[path = "cli_modula2/const_sweep.rs"]
mod const_sweep;
#[path = "cli_modula2/def_binding.rs"]
mod def_binding;
#[path = "cli_modula2/jit_c_library.rs"]
mod jit_c_library;
#[path = "cli_modula2/joined_units.rs"]
mod joined_units;
#[path = "cli_modula2/link_once.rs"]
mod link_once;
#[path = "cli_modula2/long_real.rs"]
mod long_real;
#[path = "cli_modula2/opaque.rs"]
mod opaque;
#[path = "cli_modula2/ordinal_operands.rs"]
mod ordinal_operands;
#[path = "cli_modula2/pragmas.rs"]
mod pragmas;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("badc-m2-cli-{}-{}-{}", tag, std::process::id(), id));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let p = self.path.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&p, content).expect("write file");
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn badc_bin() -> &'static str {
    env!("CARGO_BIN_EXE_badc")
}

/// A program's standard output with each CRLF read as LF: on Windows the C
/// runtime writes LF to a console or pipe in text mode as CRLF.
fn stdout_text(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn run_with_stdin(program: &str, args: &[&str], stdin_data: &str) -> std::process::Output {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn command");
    if !stdin_data.is_empty() {
        child
            .stdin
            .as_mut()
            .expect("stdin")
            .write_all(stdin_data.as_bytes())
            .expect("write stdin");
    }
    child.wait_with_output().expect("wait command")
}

#[test]
fn gm2_halt_reports_the_call_site_to_stderr() {
    for mode in ["--interp", "--jit"] {
        for (d, function, line, expected) in [
            (
                "--m2-dialect=gm2-pim",
                "Read",
                "123",
                "user.mod:123:in Read has caused unexpected value",
            ),
            (
                "--m2-dialect=gm2-iso",
                "",
                "0",
                "user.mod:0:unexpected value",
            ),
            (
                "--m2-dialect=gm2-iso",
                "",
                "4294967295",
                "user.mod:4294967295:unexpected value",
            ),
        ] {
            let source = format!(
                "MODULE Error; FROM M2RTS IMPORT Halt;
                BEGIN Halt('unexpected value', 'user.mod', '{function}', {line}); HALT(9) END Error."
            );
            let out = run_with_stdin(badc_bin(), &[mode, d, "-x", "m2", "-"], &source);
            let err = String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n");
            assert_eq!(out.status.code(), Some(1), "{mode} {d}: {err}");
            assert!(out.stdout.is_empty());
            assert_eq!(err, format!("{expected}\n"), "{mode} {d}");
        }
    }
}

#[test]
fn real_io_uses_compact_exponents_in_the_gnu_dialects() {
    let source = "MODULE Compact;
        FROM SRealIO IMPORT WriteFloat, WriteEng;
        FROM STextIO IMPORT WriteString;
        BEGIN
          WriteFloat(12.3456, 10, 15); WriteString('|');
          WriteEng(12.3456789, 3, 0); WriteString('|');
          WriteFloat(0.125, 3, 0); WriteString('|');
          WriteFloat(0.0, 3, 0); WriteString('|');
          WriteFloat(12500000000.0, 3, 0)
        END Compact.";
    for dialect in ["iso", "pim", "gm2-iso", "gm2-pim"] {
        let d = format!("--m2-dialect={dialect}");
        let expected = if dialect.starts_with("gm2-") {
            " 1.234560000E+1|12.3|1.25E-1|0.00|1.25E+10"
        } else {
            "1.234560000E+01|12.3E+00|1.25E-01|0.00E+00|1.25E+10"
        };
        let out = run_with_stdin(badc_bin(), &["--interp", &d, "-x", "m2", "-"], source);
        assert!(out.status.success(), "{dialect}: {out:?}");
        assert_eq!(stdout_text(&out), expected, "{dialect}");
    }
}

#[test]
fn cli_modula2_interp_jit_and_native_io_with_storage() {
    let dir = TempDir::new("io-storage");
    let src = "
MODULE Demo;
FROM Storage IMPORT ALLOCATE, DEALLOCATE;
FROM InOut IMPORT Done, ReadInt, WriteString, WriteInt, WriteLn;
IMPORT Strings;

TYPE
  NodePtr = POINTER TO Node;
  Node = RECORD
    val: INTEGER;
    next: NodePtr;
  END;

PROCEDURE ExitWith(code: INTEGER);
BEGIN
  HALT(code)
END ExitWith;

VAR
  head, cur, tmp: NodePtr;
  n, i, v, sum: INTEGER;
  label: ARRAY [0..31] OF CHAR;
BEGIN
  ReadInt(n);
  IF ~Done THEN ExitWith(1) END;
  head := NIL;
  FOR i := 1 TO n DO
    ReadInt(v);
    IF ~Done THEN ExitWith(2) END;
    NEW(cur);
    cur^.val := v;
    cur^.next := head;
    head := cur
  END;
  sum := 0;
  cur := head;
  WHILE cur # NIL DO
    sum := sum + cur^.val;
    tmp := cur^.next;
    DISPOSE(cur);
    cur := tmp
  END;
  Strings.Assign('sum=', label);
  WriteString(label);
  WriteInt(sum, 1);
  WriteLn;
  ExitWith(sum)
END Demo.
";
    let mod_path = dir.write("Demo.mod", src);
    let mod_str = mod_path.to_str().unwrap();
    let input = "4 10 20 30 15\n";

    // --interp with --track-pointers
    let out = run_with_stdin(
        badc_bin(),
        &["--interp", "--track-pointers", mod_str],
        input,
    );
    assert_eq!(
        out.status.code(),
        Some(75),
        "interp stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout_text(&out), "sum=75\n");

    // --jit -O0 and --jit -O
    for extra in [&[][..], &["-O", "--verify-ssa"][..]] {
        let mut args = vec!["--jit"];
        args.extend_from_slice(extra);
        args.push(mod_str);
        let out = run_with_stdin(badc_bin(), &args, input);
        assert_eq!(
            out.status.code(),
            Some(75),
            "jit {:?} stderr: {}",
            extra,
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(stdout_text(&out), "sum=75\n");
    }

    // Native executable on host
    let exe_path = dir.path.join("demo_bin");
    let exe_str = exe_path.to_str().unwrap();
    let compile_out = Command::new(badc_bin())
        .args(["-O", "--verify-ssa", mod_str, "-o", exe_str])
        .output()
        .expect("compile native");
    assert!(
        compile_out.status.success(),
        "native compile failed: {}",
        String::from_utf8_lossy(&compile_out.stderr)
    );

    let run_out = run_with_stdin(exe_str, &[], input);
    assert_eq!(
        run_out.status.code(),
        Some(75),
        "native run stderr: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    assert_eq!(stdout_text(&run_out), "sum=75\n");
}

#[test]
fn cli_modula2_multi_module_explicit_and_include_discovery() {
    let dir = TempDir::new("multimod");
    let def_path = dir.write(
        "lib/Calc.def",
        "
DEFINITION MODULE Calc;
PROCEDURE Square(x: INTEGER): INTEGER;
END Calc.
",
    );
    let imp_path = dir.write(
        "lib/Calc.mod",
        "
IMPLEMENTATION MODULE Calc;
PROCEDURE Square(x: INTEGER): INTEGER;
BEGIN
  RETURN x * x
END Square;
END Calc.
",
    );
    let main_path = dir.write(
        "App.mod",
        "
MODULE App;
FROM Calc IMPORT Square;
IMPORT STextIO, SWholeIO;
VAR r: INTEGER;
BEGIN
  r := Square(9);
  STextIO.WriteString('sq=');
  SWholeIO.WriteInt(r, 1);
  STextIO.WriteLn;
  HALT(r)
END App.
",
    );
    let inc_dir = dir.path.join("lib");

    // Explicit .def + .mod + main .mod compiled to native executable and executed
    let exe_path = dir.path.join("app_bin");
    let compile_out = Command::new(badc_bin())
        .args([
            "-O",
            def_path.to_str().unwrap(),
            imp_path.to_str().unwrap(),
            main_path.to_str().unwrap(),
            "-o",
            exe_path.to_str().unwrap(),
        ])
        .output()
        .expect("explicit multi-module native build");
    assert!(
        compile_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&compile_out.stderr)
    );
    let out = Command::new(&exe_path).output().expect("run multi-mod exe");
    assert_eq!(
        out.status.code(),
        Some(81),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout_text(&out), "sq=81\n");

    // Auto-discovery via -I
    let out = Command::new(badc_bin())
        .args([
            "--jit",
            "-I",
            inc_dir.to_str().unwrap(),
            main_path.to_str().unwrap(),
        ])
        .output()
        .expect("-I discovery jit");
    assert_eq!(
        out.status.code(),
        Some(81),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout_text(&out), "sq=81\n");
}

#[test]
fn cli_modula2_cross_targets_objects_listing_stdin_and_dialects() {
    let dir = TempDir::new("modes");
    let src = "
MODULE Modes;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;
BEGIN
  WriteString('ok=');
  WriteInt(42, 1);
  WriteLn;
  HALT(42)
END Modes.
";
    let mod_path = dir.write("Modes.mod", src);
    let mod_str = mod_path.to_str().unwrap();

    // All 5 targets produce non-empty native executables (including Windows PE via runtime link).
    for (target, out_name) in [
        ("linux-x64", "out_linux_x64"),
        ("linux-aarch64", "out_linux_a64"),
        ("macos-aarch64", "out_macos_a64"),
        ("windows-x64", "out_win_x64.exe"),
        ("windows-aarch64", "out_win_a64.exe"),
    ] {
        let out_path = dir.path.join(out_name);
        let out = Command::new(badc_bin())
            .args([
                "-O",
                &format!("--target={target}"),
                mod_str,
                "-o",
                out_path.to_str().unwrap(),
            ])
            .output()
            .expect("cross-compile");
        assert!(
            out.status.success(),
            "target {target} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let meta = std::fs::metadata(&out_path).expect("output exists");
        assert!(meta.len() > 0, "empty output for {target}");
    }

    // -c object emit
    let obj_path = dir.path.join("Modes.o");
    let out = Command::new(badc_bin())
        .args(["-c", mod_str, "-o", obj_path.to_str().unwrap()])
        .output()
        .expect("-c");
    assert!(out.status.success());
    assert!(std::fs::metadata(&obj_path).unwrap().len() > 0);

    // -S assembly listing to stdout
    let out = Command::new(badc_bin())
        .args(["-S", mod_str, "-o", "-"])
        .output()
        .expect("-S");
    assert!(out.status.success());
    assert!(!out.stdout.is_empty());

    // -fsyntax-only
    let out = Command::new(badc_bin())
        .args(["-fsyntax-only", mod_str])
        .output()
        .expect("-fsyntax-only");
    assert!(out.status.success());

    // --m2-dialect=pim with bundled InOut
    let out = Command::new(badc_bin())
        .args(["--m2-dialect=pim", "--jit", mod_str])
        .output()
        .expect("pim jit");
    assert_eq!(out.status.code(), Some(42));
    assert_eq!(stdout_text(&out), "ok=42\n");

    // -x modula2 - reading from stdin
    let out = run_with_stdin(badc_bin(), &["--jit", "-x", "modula2", "-"], src);
    assert_eq!(out.status.code(), Some(42));
    assert_eq!(stdout_text(&out), "ok=42\n");

    // Syntax error exits non-zero with formatted diagnostic.
    let bad_path = dir.write("Bad.mod", "MODULE Bad; BEGIN x := ; END Bad.");
    let out = Command::new(badc_bin())
        .args(["-fsyntax-only", bad_path.to_str().unwrap()])
        .output()
        .expect("bad mod");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Bad.mod"), "stderr: {stderr}");
}

#[test]
fn cli_modula2_mixed_c_object_and_archive_linking() {
    let dir = TempDir::new("mixed-c");
    let def_path = dir.write(
        "CBridge.def",
        "
DEFINITION MODULE FOR \"C\" CBridge;
PROCEDURE c_mul_add(a, b, c: INTEGER): INTEGER;
PROCEDURE c_scale(x: LONGREAL; k: INTEGER): LONGREAL;
END CBridge.
",
    );
    let helper_c = dir.write(
        "helper.c",
        "
int c_mul_add(int a, int b, int c) {
    return a * b + c;
}
",
    );
    let extra_c = dir.write(
        "extra.c",
        "
double c_scale(double x, int k) {
    return x * (double)k;
}
",
    );
    let main_mod = dir.write(
        "Main.mod",
        "
MODULE Main;
IMPORT CBridge, STextIO, SWholeIO, SLongIO;
VAR
  n: INTEGER;
  v: LONGREAL;
BEGIN
  n := CBridge.c_mul_add(6, 7, 3);
  v := CBridge.c_scale(2.5, 4);
  STextIO.WriteString('n=');
  SWholeIO.WriteInt(n, 1);
  STextIO.WriteString(' v=');
  SLongIO.WriteFixed(v, 1, 1);
  STextIO.WriteLn;
  HALT(n + VAL(INTEGER, v))
END Main.
",
    );

    // Build static archive libextra.a from extra.c using badc --ar.
    let lib_a = dir.path.join("libextra.a");
    let ar_out = Command::new(badc_bin())
        .args([
            "--ar",
            "-O",
            "-o",
            lib_a.to_str().unwrap(),
            extra_c.to_str().unwrap(),
        ])
        .output()
        .expect("build archive");
    assert!(
        ar_out.status.success(),
        "ar stderr: {}",
        String::from_utf8_lossy(&ar_out.stderr)
    );

    // Single-command mixed C + static archive + Modula-2 native link!
    let exe_path = dir.path.join("mixed_app");
    let link_out = Command::new(badc_bin())
        .args([
            "-O",
            "--verify-ssa",
            helper_c.to_str().unwrap(),
            lib_a.to_str().unwrap(),
            def_path.to_str().unwrap(),
            main_mod.to_str().unwrap(),
            "-o",
            exe_path.to_str().unwrap(),
        ])
        .output()
        .expect("mixed link");
    assert!(
        link_out.status.success(),
        "mixed link stderr: {}",
        String::from_utf8_lossy(&link_out.stderr)
    );

    let run_out = Command::new(&exe_path).output().expect("run mixed exe");
    assert_eq!(
        run_out.status.code(),
        Some(55),
        "mixed run stderr: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );
    assert_eq!(stdout_text(&run_out), "n=45 v=10.0\n");

    // Cross-compile mixed C + Modula-2 to linux-x64 and windows-x64.
    for (target, out_name) in [
        ("linux-x64", "mixed_linux"),
        ("windows-x64", "mixed_win.exe"),
    ] {
        let out_path = dir.path.join(out_name);
        let out = Command::new(badc_bin())
            .args([
                "-O",
                &format!("--target={target}"),
                helper_c.to_str().unwrap(),
                extra_c.to_str().unwrap(),
                def_path.to_str().unwrap(),
                main_mod.to_str().unwrap(),
                "-o",
                out_path.to_str().unwrap(),
            ])
            .output()
            .expect("cross mixed link");
        assert!(
            out.status.success(),
            "cross mixed {target} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(std::fs::metadata(&out_path).unwrap().len() > 0);
    }
}

#[test]
fn cli_modula2_program_args_math_and_streamfile() {
    let dir = TempDir::new("args-file");
    let src = "
MODULE ArgsFile;
IMPORT ProgramArgs, StreamFile, TextIO, WholeIO, LongMath, SLongIO, STextIO, Strings;
FROM ChanConsts IMPORT OpenResults;

VAR
  outPath, word: ARRAY [0..255] OF CHAR;
  cid: StreamFile.ChanId;
  res: OpenResults;
  n: INTEGER;
  root: LONGREAL;
BEGIN
  IF ~ProgramArgs.IsArgPresent() THEN HALT(1) END;
  TextIO.ReadRestLine(ProgramArgs.ArgChan(), outPath);
  ProgramArgs.NextArg;
  IF ~ProgramArgs.IsArgPresent() THEN HALT(2) END;
  WholeIO.ReadInt(ProgramArgs.ArgChan(), n);
  ProgramArgs.NextArg;
  IF ~ProgramArgs.IsArgPresent() THEN HALT(3) END;
  TextIO.ReadToken(ProgramArgs.ArgChan(), word);

  StreamFile.Open(cid, outPath, StreamFile.write + StreamFile.old + StreamFile.text, res);
  IF res # opened THEN HALT(4) END;
  TextIO.WriteString(cid, word);
  TextIO.WriteChar(cid, ':');
  WholeIO.WriteInt(cid, n * 2, 1);
  TextIO.WriteLn(cid);
  StreamFile.Close(cid);

  root := LongMath.sqrt(VAL(LONGREAL, n));
  STextIO.WriteString(word);
  STextIO.WriteChar('=');
  SLongIO.WriteFixed(root, 2, 1);
  STextIO.WriteLn;
  HALT(n)
END ArgsFile.
";
    let mod_path = dir.write("ArgsFile.mod", src);
    let mod_str = mod_path.to_str().unwrap();

    // --interp with program args
    let f1 = dir.path.join("out_interp.txt");
    let out = Command::new(badc_bin())
        .args(["--interp", mod_str, f1.to_str().unwrap(), "25", "m2"])
        .output()
        .expect("interp args");
    assert_eq!(
        out.status.code(),
        Some(25),
        "interp stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout_text(&out), "m2=5.00\n");
    assert_eq!(std::fs::read_to_string(&f1).unwrap(), "m2:50\n");

    // --jit -O with program args
    let f2 = dir.path.join("out_jit.txt");
    let out = Command::new(badc_bin())
        .args(["--jit", "-O", mod_str, f2.to_str().unwrap(), "25", "jit"])
        .output()
        .expect("jit args");
    assert_eq!(
        out.status.code(),
        Some(25),
        "jit stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(stdout_text(&out), "jit=5.00\n");
    assert_eq!(std::fs::read_to_string(&f2).unwrap(), "jit:50\n");

    // Native executable with program args
    let exe_path = dir.path.join("args_file_bin");
    let build = Command::new(badc_bin())
        .args(["-O", mod_str, "-o", exe_path.to_str().unwrap()])
        .output()
        .expect("build native args");
    assert!(
        build.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let f3 = dir.path.join("out_native.txt");
    let run = Command::new(&exe_path)
        .args([f3.to_str().unwrap(), "25", "nat"])
        .output()
        .expect("run native args");
    assert_eq!(
        run.status.code(),
        Some(25),
        "native stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(stdout_text(&run), "nat=5.00\n");
    assert_eq!(std::fs::read_to_string(&f3).unwrap(), "nat:50\n");
}

#[test]
fn cli_modula2_exceptions_and_runtime_checks_flags() {
    let dir = TempDir::new("checks");
    let exc_mod = dir.write(
        "ExcCli.mod",
        "
MODULE ExcCli;
IMPORT M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;
PROCEDURE Touch(i: INTEGER): INTEGER;
  VAR a: ARRAY [0..3] OF INTEGER;
BEGIN
  a[i] := 1;
  RETURN 10
EXCEPT
  IF M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = indexException) THEN
    RETURN 42
  END;
  RETURN 99
END Touch;
BEGIN
  HALT(Touch(10))
END ExcCli.
",
    );
    let out = Command::new(badc_bin())
        .args(["--jit", "-O", exc_mod.to_str().unwrap()])
        .output()
        .expect("exc jit");
    assert_eq!(
        out.status.code(),
        Some(42),
        "exc stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let subrange_mod = dir.write(
        "SubrangeCli.mod",
        "
MODULE SubrangeCli;
TYPE Small = [1..10];
VAR s: Small; x: INTEGER;
BEGIN
  x := 99;
  s := x;
  HALT(42)
END SubrangeCli.
",
    );
    // Default (--m2-checks) traps with exit status 1.
    let out = Command::new(badc_bin())
        .args(["--jit", subrange_mod.to_str().unwrap()])
        .output()
        .expect("checks default");
    assert_eq!(out.status.code(), Some(1));

    // --m2-no-checks skips the subrange trap and exits 42.
    let out = Command::new(badc_bin())
        .args(["--m2-no-checks", "--jit", subrange_mod.to_str().unwrap()])
        .output()
        .expect("no-checks");
    assert_eq!(
        out.status.code(),
        Some(42),
        "no-checks stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A C unit's definition of a C library function answers another C unit's
/// call to it in a Modula-2 program's in-process run, as in an image: under
/// `--interp` it outranks the interpreter's own function.
#[test]
fn cli_modula2_c_units_definition_of_a_library_function_answers_another_c_unit() {
    let dir = TempDir::new("c_defines_strtod");
    let caller = dir.write(
        "caller.c",
        "double strtod(const char *, char **);\n\
         int parsed(void) { return strtod(\"1.5\", 0) == 2.5 ? 7 : 1; }\n",
    );
    let definer = dir.write(
        "definer.c",
        "double strtod(const char *s, char **e) { (void)s; (void)e; return 2.5; }\n",
    );
    let def = dir.write(
        "CParse.def",
        "DEFINITION MODULE FOR \"C\" CParse;\nPROCEDURE parsed(): INTEGER;\nEND CParse.\n",
    );
    let main = dir.write(
        "ParseMain.mod",
        "MODULE ParseMain;\nIMPORT CParse;\nBEGIN\n  HALT(CParse.parsed())\nEND ParseMain.\n",
    );
    for mode in ["--interp", "--jit"] {
        let out = Command::new(badc_bin())
            .arg(mode)
            .args([&def, &main, &caller, &definer])
            .output()
            .expect("run");
        assert_eq!(
            out.status.code(),
            Some(7),
            "{mode} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn cli_modula2_mixed_c_jit_interp_and_c_owned_main() {
    let dir = TempDir::new("mixed_all");

    // 1. Modula-2 main calling a C helper under --interp and --jit -O.
    let helper_c = dir.write(
        "c_helper.c",
        "int add_scaled(int a, int b) { return a * 10 + b; }\n",
    );
    let bridge_def = dir.write(
        "CBridge.def",
        "
DEFINITION MODULE FOR \"C\" CBridge;
PROCEDURE add_scaled(a, b: INTEGER): INTEGER;
END CBridge.
",
    );
    let m2_main = dir.write(
        "M2Main.mod",
        "
MODULE M2Main;
IMPORT CBridge, SWholeIO, STextIO;
VAR r: INTEGER;
BEGIN
  r := CBridge.add_scaled(4, 7);
  SWholeIO.WriteInt(r, 1);
  STextIO.WriteLn;
  HALT(r)
END M2Main.
",
    );
    for args in [
        vec![
            "--interp",
            bridge_def.to_str().unwrap(),
            m2_main.to_str().unwrap(),
            helper_c.to_str().unwrap(),
        ],
        vec![
            "--jit",
            "-O",
            bridge_def.to_str().unwrap(),
            m2_main.to_str().unwrap(),
            helper_c.to_str().unwrap(),
        ],
    ] {
        let out = Command::new(badc_bin())
            .args(&args)
            .output()
            .expect("m2 main + c helper");
        assert_eq!(
            out.status.code(),
            Some(47),
            "args={args:?} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(stdout_text(&out), "47\n");
    }

    // 2. C main calling a Modula-2 library with BEGIN initializer and FINALLY finalizer.
    let lib_def = dir.write(
        "M2Lib.def",
        "
DEFINITION MODULE M2Lib;
PROCEDURE Accum(x: INTEGER): INTEGER;
END M2Lib.
",
    );
    let lib_mod = dir.write(
        "M2Lib.mod",
        "
IMPLEMENTATION MODULE M2Lib;
IMPORT STextIO;
VAR base: INTEGER;
PROCEDURE Accum(x: INTEGER): INTEGER;
BEGIN
  base := base + x;
  RETURN base
END Accum;
BEGIN
  base := 30
FINALLY
  STextIO.WriteString('M2FIN');
  STextIO.WriteLn
END M2Lib.
",
    );
    let c_main = dir.write(
        "c_main.c",
        "
#include <stdio.h>
extern int M2Lib__Accum(int x);
int main(int argc, char **argv) {
    int v = M2Lib__Accum(12);
    printf(\"v=%d argc=%d\\n\", v, argc);
    fflush(stdout);
    return v;
}
",
    );
    // Single-command --interp and --jit -O with C main + Modula-2 library + CLI arg!
    for mode in ["--interp", "--jit"] {
        let mut args = vec![mode];
        if mode == "--jit" {
            args.push("-O");
        }
        args.push(c_main.to_str().unwrap());
        args.push(lib_def.to_str().unwrap());
        args.push(lib_mod.to_str().unwrap());
        args.push("extra_arg");
        let out = Command::new(badc_bin())
            .args(&args)
            .output()
            .expect("c main + m2 lib in-process");
        assert_eq!(
            out.status.code(),
            Some(42),
            "mode={mode} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            stdout_text(&out),
            "v=42 argc=2\nM2FIN\n",
            "mode={mode} stdout mismatch"
        );
    }

    // Single-command native link with C main + Modula-2 library.
    let exe = dir.path.join("c_calls_m2");
    let build = Command::new(badc_bin())
        .args([
            "-O",
            c_main.to_str().unwrap(),
            lib_def.to_str().unwrap(),
            lib_mod.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .expect("build native c main + m2 lib");
    assert!(
        build.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe)
        .arg("extra_arg")
        .output()
        .expect("run native c main + m2 lib");
    assert_eq!(run.status.code(), Some(42));
    assert_eq!(stdout_text(&run), "v=42 argc=2\nM2FIN\n");

    // 3. Standalone library compilation: -fsyntax-only, -S, and -c (auto-discovering M2Lib.def) + link!
    let syn = Command::new(badc_bin())
        .args(["-fsyntax-only", lib_mod.to_str().unwrap()])
        .output()
        .expect("library syntax-only");
    assert!(
        syn.status.success(),
        "syntax-only stderr: {}",
        String::from_utf8_lossy(&syn.stderr)
    );
    let asm_out = dir.path.join("M2Lib.s");
    let asm = Command::new(badc_bin())
        .args([
            "-S",
            lib_mod.to_str().unwrap(),
            "-o",
            asm_out.to_str().unwrap(),
        ])
        .output()
        .expect("library -S");
    assert!(
        asm.status.success(),
        "-S stderr: {}",
        String::from_utf8_lossy(&asm.stderr)
    );
    assert!(!std::fs::read_to_string(&asm_out).unwrap().is_empty());

    let lib_obj = dir.path.join("M2Lib.o");
    let obj_build = Command::new(badc_bin())
        .args([
            "-c",
            "-O",
            lib_mod.to_str().unwrap(),
            "-o",
            lib_obj.to_str().unwrap(),
        ])
        .output()
        .expect("library -c");
    assert!(
        obj_build.status.success(),
        "-c stderr: {}",
        String::from_utf8_lossy(&obj_build.stderr)
    );
    let exe2 = dir.path.join("c_links_m2_obj");
    let link = Command::new(badc_bin())
        .args([
            "-O",
            c_main.to_str().unwrap(),
            lib_obj.to_str().unwrap(),
            "-o",
            exe2.to_str().unwrap(),
        ])
        .output()
        .expect("link c main + M2Lib.o");
    assert!(
        link.status.success(),
        "link stderr: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run2 = Command::new(&exe2)
        .arg("extra_arg")
        .output()
        .expect("run linked c + M2Lib.o");
    assert_eq!(run2.status.code(), Some(42));
    assert_eq!(stdout_text(&run2), "v=42 argc=2\nM2FIN\n");
}

#[test]
fn cli_modula2_coroutines_and_overflow_checks_end_to_end() {
    let dir = TempDir::new("coro_ovf");
    let coro_mod = dir.write(
        "CoroCli.mod",
        "
MODULE CoroCli;
IMPORT COROUTINES, SYSTEM, STextIO, SWholeIO;

VAR
  m, w: COROUTINES.COROUTINE;
  ws: ARRAY [0..16383] OF SYSTEM.LOC;
  n: INTEGER;

PROCEDURE Worker;
BEGIN
  n := n + 20;
  COROUTINES.TRANSFER(w, m);
  n := n + 22;
  COROUTINES.TRANSFER(w, m)
END Worker;

BEGIN
  n := 0;
  COROUTINES.NEWCOROUTINE(Worker, SYSTEM.ADR(ws), SIZE(ws), w, 1);
  COROUTINES.TRANSFER(m, w);
  COROUTINES.TRANSFER(m, w);
  SWholeIO.WriteInt(n, 1);
  STextIO.WriteLn;
  HALT(n)
END CoroCli.
",
    );

    for args in [
        vec!["--interp", coro_mod.to_str().unwrap()],
        vec!["--jit", "-O", coro_mod.to_str().unwrap()],
    ] {
        let out = Command::new(badc_bin())
            .args(&args)
            .output()
            .expect("coro cli");
        assert_eq!(
            out.status.code(),
            Some(42),
            "args={args:?} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(stdout_text(&out), "42\n");
    }

    let coro_exe = dir.path.join("coro_bin");
    let build = Command::new(badc_bin())
        .args([
            "-O",
            coro_mod.to_str().unwrap(),
            "-o",
            coro_exe.to_str().unwrap(),
        ])
        .output()
        .expect("build coro native");
    assert!(
        build.status.success(),
        "coro native stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&coro_exe).output().expect("run coro native");
    assert_eq!(run.status.code(), Some(42));
    assert_eq!(stdout_text(&run), "42\n");

    let ovf_mod = dir.write(
        "OvfCli.mod",
        "
MODULE OvfCli;
VAR x: INTEGER;
BEGIN
  x := MAX(INTEGER);
  x := x + 1;
  HALT(55)
END OvfCli.
",
    );
    // Default traps overflow with exit status 1.
    let trap = Command::new(badc_bin())
        .args(["--jit", ovf_mod.to_str().unwrap()])
        .output()
        .expect("ovf default");
    assert_eq!(trap.status.code(), Some(1));
    // --m2-no-checks lets two's complement wrap proceed and exits 55.
    let wrap = Command::new(badc_bin())
        .args(["--m2-no-checks", "--jit", ovf_mod.to_str().unwrap()])
        .output()
        .expect("ovf no-checks");
    assert_eq!(wrap.status.code(), Some(55));
}

#[test]
fn cli_modula2_foreign_c_and_variadic_ffi() {
    let dir = TempDir::new("foreign_var");
    let var_c = dir.write(
        "var_sum.c",
        "
#include <stdarg.h>
int sum_ints(int n, ...) {
    va_list ap;
    int total = 0;
    va_start(ap, n);
    for (int i = 0; i < n; i++) {
        total += va_arg(ap, int);
    }
    va_end(ap);
    return total;
}
",
    );
    let c_def = dir.write(
        "CPrint.def",
        "
DEFINITION MODULE FOR \"C\" CPrint;
PROCEDURE printf(fmt: ARRAY OF CHAR; ...): INTEGER;
END CPrint.
",
    );
    let foreign_def = dir.write(
        "VarSum.def",
        "
FOREIGN MODULE VarSum;
PROCEDURE sum_ints(n: INTEGER; ...): INTEGER;
END VarSum.
",
    );
    let main_mod = dir.write(
        "UseForeign.mod",
        "
MODULE UseForeign;
IMPORT CPrint, VarSum;
VAR r: INTEGER; x: REAL;
BEGIN
  x := 2.5;
  r := VarSum.sum_ints(3, 10, 12, 20);
  CPrint.printf('r=%d x=%.1f%c', r, x, 10);
  HALT(r)
END UseForeign.
",
    );

    for args in [
        vec![
            "--interp",
            c_def.to_str().unwrap(),
            foreign_def.to_str().unwrap(),
            main_mod.to_str().unwrap(),
            var_c.to_str().unwrap(),
        ],
        vec![
            "--jit",
            "-O",
            c_def.to_str().unwrap(),
            foreign_def.to_str().unwrap(),
            main_mod.to_str().unwrap(),
            var_c.to_str().unwrap(),
        ],
    ] {
        let out = Command::new(badc_bin())
            .args(&args)
            .output()
            .expect("foreign var");
        assert_eq!(
            out.status.code(),
            Some(42),
            "args={args:?} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(stdout_text(&out), "r=42 x=2.5\n");
    }

    let exe = dir.path.join("foreign_var_bin");
    let build = Command::new(badc_bin())
        .args([
            "-O",
            c_def.to_str().unwrap(),
            foreign_def.to_str().unwrap(),
            main_mod.to_str().unwrap(),
            var_c.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .expect("build foreign var");
    assert!(
        build.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).output().expect("run foreign var");
    assert_eq!(run.status.code(), Some(42));
    assert_eq!(stdout_text(&run), "r=42 x=2.5\n");
}

/// REAL is C's double and SHORTREAL C's float: a FOR "C" module declares
/// the C library's sqrt with REAL and sqrtf with SHORTREAL, and a REAL
/// passes to a variadic C function as a double.
#[test]
fn cli_modula2_real_is_c_double_in_foreign_calls() {
    let dir = TempDir::new("real_double");
    let def = dir.write(
        "CMath.def",
        "
DEFINITION MODULE FOR \"C\" CMath;
PROCEDURE sqrt(x: REAL): REAL;
PROCEDURE sqrtf(x: SHORTREAL): SHORTREAL;
PROCEDURE printf(fmt: ARRAY OF CHAR; ...): INTEGER;
END CMath.
",
    );
    let main_mod = dir.write(
        "Roots.mod",
        "
MODULE Roots;
IMPORT CMath;
VAR r, x: REAL; s: SHORTREAL;
BEGIN
  r := CMath.sqrt(2.0);
  s := CMath.sqrtf(2.0);
  x := 0.1;
  CMath.printf('%.9f %.5f %.17g%c', r, s, x, 10);
  IF (r > 1.414213562) AND (r < 1.414213563) AND (s > 1.41421) AND (s < 1.41422) THEN
    HALT(0)
  ELSE
    HALT(3)
  END
END Roots.
",
    );
    let libm: &[&str] = if cfg!(windows) { &[] } else { &["-lm"] };
    let sources = [def.to_str().unwrap(), main_mod.to_str().unwrap()];
    let expected = "1.414213562 1.41421 0.10000000000000001\n";
    let jit = Command::new(badc_bin())
        .arg("--jit")
        .args(sources)
        .args(libm)
        .output()
        .expect("jit real double");
    assert_eq!(
        jit.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&jit.stderr)
    );
    assert_eq!(stdout_text(&jit), expected);
    let exe = dir.path.join("real_double_bin");
    let build = Command::new(badc_bin())
        .args(sources)
        .args(libm)
        .args(["-o", exe.to_str().unwrap()])
        .output()
        .expect("build real double");
    assert!(
        build.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).output().expect("run real double");
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(stdout_text(&run), expected);
}

/// GNU Modula-2 reads a string constant bound to an open-array parameter or
/// variadic slot of a `FOR "C"` procedure with C's escape sequences; the same
/// string passed to a Modula-2 procedure or under ADR, and every string in the
/// PIM and ISO dialects, keeps its backslashes. The expected bytes are gm2
/// 16.2.1's, under -fpim and -fiso.
#[test]
fn cli_modula2_gm2_for_c_string_arguments_read_c_escapes() {
    let dir = TempDir::new("c_escapes");
    let c = dir.write(
        "cdump.c",
        "#include <stdarg.h>
#include <stdio.h>
static void show(const unsigned char *s, int n) {
    for (int i = 0; i < n; i++) printf(\" %02x\", s[i]);
    printf(\"\\n\");
}
void esc_dump(const unsigned char *s, int n) { show(s, n); }
void esc_adump(const unsigned char *s, int n) { show(s, n); }
void esc_vdump(int n, ...) {
    va_list ap;
    va_start(ap, n);
    const unsigned char *s = va_arg(ap, const unsigned char *);
    va_end(ap);
    show(s, n);
}
",
    );
    let def = dir.write(
        "CDump.def",
        "DEFINITION MODULE FOR \"C\" CDump;
FROM SYSTEM IMPORT ADDRESS;
PROCEDURE esc_dump(s: ARRAY OF CHAR; n: INTEGER);
PROCEDURE esc_adump(s: ADDRESS; n: INTEGER);
PROCEDURE esc_vdump(n: INTEGER; ...);
END CDump.
",
    );
    let main_mod = dir.write(
        "Esc.mod",
        "MODULE Esc;
IMPORT CDump;
FROM SYSTEM IMPORT ADR;
CONST K = \"x\\ny\" + \"\\000z\";
PROCEDURE M(s: ARRAY OF CHAR);
BEGIN
  CDump.esc_dump(s, HIGH(s) + 1)
END M;
BEGIN
  CDump.esc_dump(\"a\\nb\\tc\", 6);
  CDump.esc_dump('a\\\"b\\\\c\\q\\v', 8);
  CDump.esc_dump(\"\\101\\x41\\777\\e\\a\\b\\f\\r\", 9);
  CDump.esc_dump(\"a\\000b\", 3);
  CDump.esc_dump(K, 5);
  CDump.esc_dump(\"ab\\\", 3);
  CDump.esc_dump(\"\\\", 1);
  CDump.esc_vdump(4, \"a\\nb\");
  M(\"x\\ny\");
  CDump.esc_adump(ADR(\"a\\nb\"), 5)
END Esc.
",
    );
    let gm2 = " 61 0a 62 09 63 00
 61 22 62 5c 63 71 76 00
 41 41 ff 1b 07 08 0c 0d 00
 61 62 00
 78 0a 79 7a 00
 61 62 00
 00
 61 0a 62 00
 78 5c 6e 79 00
 61 5c 6e 62 00
";
    let raw = " 61 5c 6e 62 5c 74
 61 5c 22 62 5c 5c 63 5c
 5c 31 30 31 5c 78 34 31 5c
 61 5c 30
 78 5c 6e 79 5c
 61 62 5c
 5c
 61 5c 6e 62
 78 5c 6e 79 00
 61 5c 6e 62 00
";
    let sources = [
        def.to_str().unwrap(),
        main_mod.to_str().unwrap(),
        c.to_str().unwrap(),
    ];
    for (dialect, expected) in [
        ("gm2-pim", gm2),
        ("gm2-iso", gm2),
        ("pim", raw),
        ("iso", raw),
    ] {
        for mode in ["--interp", "--jit"] {
            let out = Command::new(badc_bin())
                .arg(format!("--m2-dialect={dialect}"))
                .arg(mode)
                .args(sources)
                .output()
                .expect("run c escapes");
            assert_eq!(
                out.status.code(),
                Some(0),
                "{dialect} {mode} stderr: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(stdout_text(&out), expected, "{dialect} {mode}");
        }
    }
    let exe = dir.path.join("c_escapes_bin");
    let build = Command::new(badc_bin())
        .arg("--m2-dialect=gm2-iso")
        .args(sources)
        .args(["-o", exe.to_str().unwrap()])
        .output()
        .expect("build c escapes");
    assert!(
        build.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).output().expect("run c escapes binary");
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(stdout_text(&run), gm2);
    // Malformed digit sequences read as in C; gm2 16 gives 01, nothing, 08, b,
    // and an empty string.
    let malformed = dir.write(
        "Mal.mod",
        "MODULE Mal;\nIMPORT CDump;\nBEGIN\n  CDump.esc_dump(\"a\\1b\", 4);\n  \
         CDump.esc_dump(\"a\\0b\", 3);\n  CDump.esc_dump(\"a\\8b\", 4);\n  \
         CDump.esc_dump(\"a\\xgb\", 5);\n  CDump.esc_dump(\"a\\x4g\", 4)\nEND Mal.\n",
    );
    let out = Command::new(badc_bin())
        .args(["--m2-dialect=gm2-iso", "--jit"])
        .args([sources[0], malformed.to_str().unwrap(), sources[2]])
        .output()
        .expect("run malformed escapes");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        stdout_text(&out),
        " 61 01 62 00\n 61 62 00\n 61 38 62 00\n 61 78 67 62 00\n 61 04 67 00\n"
    );
}

#[test]
fn cli_modula2_extension_based_frontend_selection() {
    let dir = TempDir::new("ext_dispatch");

    // 1. Uppercase .MOD / .DEF (with auto-discovery of .DEF/.MOD), .m2, and .md / .mi.
    dir.write(
        "UPPER.DEF",
        "DEFINITION MODULE Upper;\nPROCEDURE Triple(n: INTEGER): INTEGER;\nEND Upper.\n",
    );
    dir.write(
        "UPPER.MOD",
        "IMPLEMENTATION MODULE Upper;\nPROCEDURE Triple(n: INTEGER): INTEGER;\nBEGIN RETURN n * 3 END Triple;\nEND Upper.\n",
    );
    let upper_main = dir.write(
        "RUNUP.MOD",
        "MODULE RunUp;\nIMPORT Upper;\nBEGIN HALT(Upper.Triple(14)) END RunUp.\n",
    );
    let out = Command::new(badc_bin())
        .args(["--jit", upper_main.to_str().unwrap()])
        .output()
        .expect("run uppercase MOD");
    assert_eq!(
        out.status.code(),
        Some(42),
        "uppercase MOD stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let m2_prog = dir.write(
        "single.m2",
        "MODULE SingleM2;\nBEGIN HALT(33) END SingleM2.\n",
    );
    let out = Command::new(badc_bin())
        .args(["--interp", m2_prog.to_str().unwrap()])
        .output()
        .expect("run .m2");
    assert_eq!(
        out.status.code(),
        Some(33),
        ".m2 stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    dir.write(
        "ExtMdLib.md",
        "DEFINITION MODULE ExtMdLib;\nPROCEDURE AddOne(n: INTEGER): INTEGER;\nEND ExtMdLib.\n",
    );
    dir.write(
        "ExtMdLib.mi",
        "IMPLEMENTATION MODULE ExtMdLib;\nPROCEDURE AddOne(n: INTEGER): INTEGER;\nBEGIN RETURN n + 1 END AddOne;\nEND ExtMdLib.\n",
    );
    let mi_main = dir.write(
        "ExtMiMain.mi",
        "MODULE ExtMiMain;\nIMPORT ExtMdLib;\nBEGIN HALT(ExtMdLib.AddOne(40)) END ExtMiMain.\n",
    );
    let out = Command::new(badc_bin())
        .args(["--jit", mi_main.to_str().unwrap()])
        .output()
        .expect("run .md/.mi");
    assert_eq!(
        out.status.code(),
        Some(41),
        ".mi stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 2. Markdown .md is NOT misclassified as Modula-2.
    let readme_md = dir.write("README.md", "# Not Modula-2\nJust docs.\n");
    let bad_md = Command::new(badc_bin())
        .args(["-fsyntax-only", readme_md.to_str().unwrap()])
        .output()
        .expect("markdown rejected");
    assert!(!bad_md.status.success());
    assert!(
        String::from_utf8_lossy(&bad_md.stderr).contains("unrecognized input file extension"),
        "stderr: {}",
        String::from_utf8_lossy(&bad_md.stderr)
    );

    // 3. Pure C still picks C frontend; -x c overrides .mod extension.
    let pure_c = dir.write("pure.c", "int main(void) { return 27; }\n");
    let out = Command::new(badc_bin())
        .args(["--jit", pure_c.to_str().unwrap()])
        .output()
        .expect("pure c jit");
    assert_eq!(out.status.code(), Some(27));

    let c_as_mod = dir.write("actually_c.mod", "int main(void) { return 19; }\n");
    let out = Command::new(badc_bin())
        .args(["--jit", "-xc", c_as_mod.to_str().unwrap()])
        .output()
        .expect("-xc overrides .mod");
    assert_eq!(out.status.code(), Some(19));

    // 4. Mixed .c + .mod chooses frontends by extension in -fsyntax-only, -c, -S, --ar, --shared.
    let c_helper = dir.write("ext_helper.c", "int c_double(int x) { return x * 2; }\n");
    let c_bad = dir.write("ext_bad.c", "int broken( { return 1; }\n");
    dir.write(
        "ExtMod.def",
        "DEFINITION MODULE ExtMod;\nPROCEDURE M2Plus(x: INTEGER): INTEGER;\nEND ExtMod.\n",
    );
    let m2_lib = dir.write(
        "ExtMod.mod",
        "IMPLEMENTATION MODULE ExtMod;\nPROCEDURE M2Plus(x: INTEGER): INTEGER;\nBEGIN RETURN x + 5 END M2Plus;\nEND ExtMod.\n",
    );

    // Mixed -fsyntax-only passes when both valid, fails when C unit has an error.
    let syn_ok = Command::new(badc_bin())
        .args([
            "-fsyntax-only",
            c_helper.to_str().unwrap(),
            m2_lib.to_str().unwrap(),
        ])
        .output()
        .expect("mixed syntax-only ok");
    assert!(
        syn_ok.status.success(),
        "mixed syntax-only stderr: {}",
        String::from_utf8_lossy(&syn_ok.stderr)
    );
    let syn_err = Command::new(badc_bin())
        .args([
            "-fsyntax-only",
            c_bad.to_str().unwrap(),
            m2_lib.to_str().unwrap(),
        ])
        .output()
        .expect("mixed syntax-only err");
    assert!(!syn_err.status.success());

    // Mixed -c and -S emit per-source outputs in cwd.
    let out_dir = TempDir::new("ext_emit");
    let cc = Command::new(badc_bin())
        .current_dir(&out_dir.path)
        .args(["-c", c_helper.to_str().unwrap(), m2_lib.to_str().unwrap()])
        .output()
        .expect("mixed -c");
    assert!(
        cc.status.success(),
        "mixed -c stderr: {}",
        String::from_utf8_lossy(&cc.stderr)
    );
    assert!(out_dir.path.join("ext_helper.o").is_file());
    assert!(out_dir.path.join("ExtMod.o").is_file());

    let asm = Command::new(badc_bin())
        .current_dir(&out_dir.path)
        .args(["-S", c_helper.to_str().unwrap(), m2_lib.to_str().unwrap()])
        .output()
        .expect("mixed -S");
    assert!(
        asm.status.success(),
        "mixed -S stderr: {}",
        String::from_utf8_lossy(&asm.stderr)
    );
    assert!(
        !std::fs::read_to_string(out_dir.path.join("ext_helper.s"))
            .unwrap()
            .is_empty()
    );
    assert!(
        !std::fs::read_to_string(out_dir.path.join("ExtMod.s"))
            .unwrap()
            .is_empty()
    );

    // Mixed --ar builds a static archive containing both C and Modula-2 members; link and run it.
    let mixed_a = dir.path.join("libmixed.a");
    let ar = Command::new(badc_bin())
        .args([
            "--ar",
            "-O",
            "-o",
            mixed_a.to_str().unwrap(),
            c_helper.to_str().unwrap(),
            m2_lib.to_str().unwrap(),
        ])
        .output()
        .expect("mixed --ar");
    assert!(
        ar.status.success(),
        "mixed --ar stderr: {}",
        String::from_utf8_lossy(&ar.stderr)
    );
    let c_main = dir.write(
        "use_mixed_a.c",
        "extern int c_double(int); extern int ExtMod__M2Plus(int);\n\
         int main(void) { return c_double(ExtMod__M2Plus(16)); }\n",
    );
    let exe = dir.path.join("use_mixed_a");
    let link = Command::new(badc_bin())
        .args([
            "-O",
            c_main.to_str().unwrap(),
            mixed_a.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .expect("link mixed archive");
    assert!(
        link.status.success(),
        "link mixed archive stderr: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&exe).output().expect("run mixed archive exe");
    assert_eq!(run.status.code(), Some(42));

    // Pure Modula-2 and mixed C+Modula-2 --shared libraries (host + linux-x64).
    let host_so = dir.path.join("libmixed_host.so");
    let sh = Command::new(badc_bin())
        .args([
            "--shared",
            "-O",
            c_helper.to_str().unwrap(),
            m2_lib.to_str().unwrap(),
            "-o",
            host_so.to_str().unwrap(),
        ])
        .output()
        .expect("mixed --shared host");
    assert!(
        sh.status.success(),
        "mixed --shared host stderr: {}",
        String::from_utf8_lossy(&sh.stderr)
    );
    assert!(std::fs::metadata(&host_so).unwrap().len() > 0);

    let linux_so = dir.path.join("libm2_linux.so");
    let sh_linux = Command::new(badc_bin())
        .args([
            "--shared",
            "-O",
            "--target=linux-x64",
            m2_lib.to_str().unwrap(),
            "-o",
            linux_so.to_str().unwrap(),
        ])
        .output()
        .expect("m2 --shared linux-x64");
    assert!(
        sh_linux.status.success(),
        "m2 --shared linux-x64 stderr: {}",
        String::from_utf8_lossy(&sh_linux.stderr)
    );
    assert!(std::fs::metadata(&linux_so).unwrap().len() > 0);
}

#[test]
fn cli_modula2_jit_with_objects_archives_shared_libs_and_tagged_headers() {
    let dir = TempDir::new("jit-binary-inputs");
    let lib_dir = TempDir::new("jit-binary-libs");

    let tagged_def = dir.write(
        "TaggedBridge.def",
        "
<*+ CSTDLIB *>
<*+ M2EXTENSIONS *>
DEFINITION MODULE [2] TaggedBridge;
FROM SYSTEM IMPORT int, size_t, BYTE;

PROCEDURE [2] obj_add(a-, b-: int): int;
PROCEDURE [\"C\"] arc_mul(a, b: int): int;
PROCEDURE [2] sh_sub(a, b: int): int;
PROCEDURE snprintf(VAR buf: ARRAY OF CHAR; n: size_t; fmt-: ARRAY OF CHAR; SEQ x: BYTE): int;
END TaggedBridge.
",
    );
    let obj_c = dir.write(
        "helper_obj.c",
        "int obj_add(int a, int b) { return a + b; }\n",
    );
    let arc_c = dir.write(
        "helper_arc.c",
        "int arc_mul(int a, int b) { return a * b; }\n",
    );
    // A PE DLL exports its `dllexport` definitions alone.
    let export = if cfg!(windows) {
        "__declspec(dllexport) "
    } else {
        ""
    };
    let sh_c = dir.write(
        "helper_sh.c",
        &format!("{export}int sh_sub(int a, int b) {{ return a - b; }}\n"),
    );

    // Build precompiled .o, static .a, and host shared library.
    let helper_o = dir.path.join("helper_obj.o");
    let out = Command::new(badc_bin())
        .args([
            "-c",
            "-O",
            obj_c.to_str().unwrap(),
            "-o",
            helper_o.to_str().unwrap(),
        ])
        .output()
        .expect("compile helper_obj.o");
    assert!(
        out.status.success(),
        "compile .o stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let lib_a = lib_dir.path.join("libm2arc.a");
    let out = Command::new(badc_bin())
        .args([
            "--ar",
            "-O",
            "-o",
            lib_a.to_str().unwrap(),
            arc_c.to_str().unwrap(),
        ])
        .output()
        .expect("archive libm2arc.a");
    assert!(
        out.status.success(),
        "archive .a stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let shared_ext = if cfg!(target_os = "macos") {
        "dylib"
    } else if cfg!(target_os = "windows") {
        "dll"
    } else {
        "so"
    };
    let lib_sh = lib_dir.path.join(format!("libm2sh.{shared_ext}"));
    let out = Command::new(badc_bin())
        .args([
            "--shared",
            "-O",
            sh_c.to_str().unwrap(),
            "-o",
            lib_sh.to_str().unwrap(),
        ])
        .output()
        .expect("build shared lib");
    assert!(
        out.status.success(),
        "shared lib stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 1. `--jit` with a precompiled `.o` (both leading and trailing position) + program args.
    let main_obj = dir.write(
        "UseObj.mod",
        "
MODULE UseObj;
IMPORT TaggedBridge, ProgramArgs, STextIO, SWholeIO;
VAR
  buf: ARRAY [0..31] OF CHAR;
  sum, n: INTEGER;
BEGIN
  sum := TaggedBridge.obj_add(19, 23);
  n := TaggedBridge.snprintf(buf, SIZE(buf), '%d', sum);
  STextIO.WriteString(buf);
  STextIO.WriteString(' argc=');
  SWholeIO.WriteInt(ProgramArgs.ArgCount(), 1);
  STextIO.WriteLn;
  HALT(sum + n)
END UseObj.
",
    );
    let run_obj1 = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            helper_o.to_str().unwrap(),
            tagged_def.to_str().unwrap(),
            main_obj.to_str().unwrap(),
            "--",
            "alpha",
            "beta",
        ])
        .output()
        .expect("jit with .o leading");
    assert_eq!(
        run_obj1.status.code(),
        Some(44),
        "jit .o leading stderr: {}",
        String::from_utf8_lossy(&run_obj1.stderr)
    );
    assert_eq!(stdout_text(&run_obj1), "42 argc=3\n");

    let run_obj2 = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            tagged_def.to_str().unwrap(),
            main_obj.to_str().unwrap(),
            helper_o.to_str().unwrap(),
            "gamma",
        ])
        .output()
        .expect("jit with .o trailing");
    assert_eq!(
        run_obj2.status.code(),
        Some(44),
        "jit .o trailing stderr: {}",
        String::from_utf8_lossy(&run_obj2.stderr)
    );
    assert_eq!(stdout_text(&run_obj2), "42 argc=2\n");

    // 2. `--jit` with a static archive `.a` (direct path and via `-L` + `-l`).
    let main_arc = dir.write(
        "UseArc.mod",
        "
MODULE UseArc;
IMPORT TaggedBridge;
BEGIN
  HALT(TaggedBridge.arc_mul(6, 7))
END UseArc.
",
    );
    let run_arc1 = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            lib_a.to_str().unwrap(),
            tagged_def.to_str().unwrap(),
            main_arc.to_str().unwrap(),
        ])
        .output()
        .expect("jit with .a path");
    assert_eq!(
        run_arc1.status.code(),
        Some(42),
        "jit .a path stderr: {}",
        String::from_utf8_lossy(&run_arc1.stderr)
    );
    let run_arc2 = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            "-L",
            lib_dir.path.to_str().unwrap(),
            "-lm2arc",
            tagged_def.to_str().unwrap(),
            main_arc.to_str().unwrap(),
        ])
        .output()
        .expect("jit with -L -lm2arc");
    assert_eq!(
        run_arc2.status.code(),
        Some(42),
        "jit -lm2arc stderr: {}",
        String::from_utf8_lossy(&run_arc2.stderr)
    );

    // 3. `--jit` with a host shared library ONLY (direct in-process JIT via Program::add_runtime_dylib).
    let main_sh = dir.write(
        "UseSh.mod",
        "
MODULE UseSh;
IMPORT TaggedBridge;
BEGIN
  HALT(TaggedBridge.sh_sub(50, 8))
END UseSh.
",
    );
    let run_sh1 = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            lib_sh.to_str().unwrap(),
            tagged_def.to_str().unwrap(),
            main_sh.to_str().unwrap(),
        ])
        .output()
        .expect("jit with shared lib path");
    assert_eq!(
        run_sh1.status.code(),
        Some(42),
        "jit shared lib path stderr: {}",
        String::from_utf8_lossy(&run_sh1.stderr)
    );
    let run_sh2 = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            "-L",
            lib_dir.path.to_str().unwrap(),
            "-lm2sh",
            tagged_def.to_str().unwrap(),
            main_sh.to_str().unwrap(),
        ])
        .output()
        .expect("jit with -L -lm2sh");
    assert_eq!(
        run_sh2.status.code(),
        Some(42),
        "jit -lm2sh stderr: {}",
        String::from_utf8_lossy(&run_sh2.stderr)
    );

    // 4. `--jit` combining `.o`, `.a`, and host shared library from a separate directory all at once.
    let main_all = dir.write(
        "UseAll.mod",
        "
MODULE UseAll;
IMPORT TaggedBridge;
BEGIN
  HALT(TaggedBridge.obj_add(TaggedBridge.arc_mul(5, 6), TaggedBridge.sh_sub(20, 8)))
END UseAll.
",
    );
    let run_all = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            "-L",
            lib_dir.path.to_str().unwrap(),
            helper_o.to_str().unwrap(),
            "-lm2arc",
            "-lm2sh",
            tagged_def.to_str().unwrap(),
            main_all.to_str().unwrap(),
        ])
        .output()
        .expect("jit with .o + .a + shared lib");
    assert_eq!(
        run_all.status.code(),
        Some(42),
        "jit all stderr: {}",
        String::from_utf8_lossy(&run_all.stderr)
    );

    // 5. `--jit` with a precompiled C `.o` owning `main()` calling a Modula-2 library
    //    (verifying the Modula-2 library's BEGIN initializer runs on load).
    let m2_def = dir.write(
        "JitLib.def",
        "
DEFINITION MODULE JitLib;
PROCEDURE GetTotal(delta: INTEGER): INTEGER;
END JitLib.
",
    );
    let m2_imp = dir.write(
        "JitLib.mod",
        "
IMPLEMENTATION MODULE JitLib;
IMPORT STextIO;
VAR base: INTEGER;
PROCEDURE GetTotal(delta: INTEGER): INTEGER;
BEGIN
  RETURN base + delta
END GetTotal;
BEGIN
  base := 30
FINALLY
  STextIO.WriteString('jitlib-done');
  STextIO.WriteLn
END JitLib.
",
    );
    let c_main_src = dir.write(
        "c_main_entry.c",
        "extern int JitLib__GetTotal(int);\nint main(void) { return JitLib__GetTotal(12); }\n",
    );
    let c_main_o = dir.path.join("c_main_entry.o");
    let out = Command::new(badc_bin())
        .args([
            "-c",
            "-O",
            c_main_src.to_str().unwrap(),
            "-o",
            c_main_o.to_str().unwrap(),
        ])
        .output()
        .expect("compile c_main_entry.o");
    assert!(
        out.status.success(),
        "compile c_main.o stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run_c_main = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            c_main_o.to_str().unwrap(),
            m2_def.to_str().unwrap(),
            m2_imp.to_str().unwrap(),
        ])
        .output()
        .expect("jit with C .o owning main");
    assert_eq!(
        run_c_main.status.code(),
        Some(42),
        "jit c_main.o stderr: {}",
        String::from_utf8_lossy(&run_c_main.stderr)
    );
    assert_eq!(stdout_text(&run_c_main), "jitlib-done\n");

    // 6. `--interp` with precompiled objects still refuses cleanly with a helpful diagnostic.
    let bad_interp = Command::new(badc_bin())
        .args([
            "--interp",
            helper_o.to_str().unwrap(),
            tagged_def.to_str().unwrap(),
            main_obj.to_str().unwrap(),
        ])
        .output()
        .expect("interp with .o");
    assert!(!bad_interp.status.success());
    let err = String::from_utf8_lossy(&bad_interp.stderr);
    assert!(
        err.contains("--jit or native linking"),
        "unexpected --interp error: {err}"
    );
}

#[test]
fn cli_modula2_argument_parsing_separate_compile_and_jit_halt_finally() {
    let dir = TempDir::new("cli-arguments-and-halt");

    // 1. C-only `--jit tool.c go.mod` passes `go.mod` as argv[1] instead of hijacking into Modula-2.
    let c_tool = dir.write(
        "tool.c",
        "#include <stdio.h>\n#include <string.h>\nint main(int argc, char **argv) {\n\
         if (argc == 2 && strcmp(argv[1], \"go.mod\") == 0) { puts(argv[1]); return 21; }\n\
         return 1;\n}\n",
    );
    let _go_mod = dir.write("go.mod", "module example.com/foo\n\ngo 1.22\n");
    let run_go_mod = Command::new(badc_bin())
        .current_dir(&dir.path)
        .args(["--jit", c_tool.to_str().unwrap(), "go.mod"])
        .output()
        .expect("run C --jit with go.mod arg");
    assert_eq!(
        run_go_mod.status.code(),
        Some(21),
        "C --jit go.mod stderr: {}",
        String::from_utf8_lossy(&run_go_mod.stderr)
    );
    assert_eq!(stdout_text(&run_go_mod), "go.mod\n");

    // 2. Separate compilation `-c Helper.mod` + `-c Main.mod` links cleanly with no duplicate symbols.
    dir.write(
        "SepHelp.def",
        "DEFINITION MODULE SepHelp;\nPROCEDURE AddTen(x: INTEGER): INTEGER;\nEND SepHelp.\n",
    );
    let sep_help = dir.write(
        "SepHelp.mod",
        "IMPLEMENTATION MODULE SepHelp;\nPROCEDURE AddTen(x: INTEGER): INTEGER;\nBEGIN RETURN x + 10 END AddTen;\nEND SepHelp.\n",
    );
    let sep_main = dir.write(
        "SepMain.mod",
        "MODULE SepMain;\nIMPORT SepHelp;\nBEGIN HALT(SepHelp.AddTen(32)) END SepMain.\n",
    );
    let help_o = dir.path.join("SepHelp.o");
    let main_o = dir.path.join("SepMain.o");
    let exe = dir.path.join(if cfg!(windows) {
        "sep_app.exe"
    } else {
        "sep_app"
    });

    for (src, obj) in [(&sep_help, &help_o), (&sep_main, &main_o)] {
        let out = Command::new(badc_bin())
            .args([
                "-c",
                "-O",
                src.to_str().unwrap(),
                "-o",
                obj.to_str().unwrap(),
            ])
            .output()
            .expect("compile separate .mod");
        assert!(
            out.status.success(),
            "separate -c stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let link_sep = Command::new(badc_bin())
        .args([
            main_o.to_str().unwrap(),
            help_o.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .expect("link separate .o");
    assert!(
        link_sep.status.success(),
        "separate link stderr: {}",
        String::from_utf8_lossy(&link_sep.stderr)
    );
    let run_sep = Command::new(&exe).output().expect("run separate exe");
    assert_eq!(run_sep.status.code(), Some(42));

    // 3. `--jit` with a precompiled `.o` + Modula-2 library calling `HALT(42)` runs FINALLY on exit.
    let c_exit = dir.write(
        "c_exit_helper.c",
        "extern void HaltLib__Stop(int);\nint main(void) { HaltLib__Stop(42); return 9; }\n",
    );
    let c_exit_o = dir.path.join("c_exit_helper.o");
    let out = Command::new(badc_bin())
        .args([
            "-c",
            "-O",
            c_exit.to_str().unwrap(),
            "-o",
            c_exit_o.to_str().unwrap(),
        ])
        .output()
        .expect("compile c_exit_helper.o");
    assert!(out.status.success());

    let halt_def = dir.write(
        "HaltLib.def",
        "DEFINITION MODULE HaltLib;\nPROCEDURE Stop(code: INTEGER);\nEND HaltLib.\n",
    );
    let halt_imp = dir.write(
        "HaltLib.mod",
        "IMPLEMENTATION MODULE HaltLib;\nIMPORT STextIO;\nPROCEDURE Stop(code: INTEGER);\nBEGIN HALT(code) END Stop;\nFINALLY\n  STextIO.WriteString('halt-fini');\n  STextIO.WriteLn\nEND HaltLib.\n",
    );
    let run_halt = Command::new(badc_bin())
        .args([
            "--jit",
            "-O",
            c_exit_o.to_str().unwrap(),
            halt_def.to_str().unwrap(),
            halt_imp.to_str().unwrap(),
        ])
        .output()
        .expect("jit halt finally");
    assert_eq!(
        run_halt.status.code(),
        Some(42),
        "jit halt stderr: {}",
        String::from_utf8_lossy(&run_halt.stderr)
    );
    assert_eq!(stdout_text(&run_halt), "halt-fini\n");

    // 4. Unsupported C-only flags are refused cleanly on Modula-2 inputs.
    let bad_m32 = Command::new(badc_bin())
        .args(["-m32", "-fsyntax-only", sep_main.to_str().unwrap()])
        .output()
        .expect("refuse -m32");
    assert!(!bad_m32.status.success());
    assert!(
        String::from_utf8_lossy(&bad_m32.stderr).contains("not supported"),
        "unexpected -m32 stderr: {}",
        String::from_utf8_lossy(&bad_m32.stderr)
    );

    // 5. `-D` and `-U` defines control `<* IF ... *>` conditional compilation pragmas.
    let pragma_mod = dir.write(
        "PragmaCli.mod",
        "
MODULE PragmaCli;
IMPORT WholeConv, STextIO, SComplexIO;
CONST
<* IF ENABLED & (LEVEL = 3) & ~DEFINED(BADC) THEN *>
  RESULT = 42;
<* ELSE *>
  RESULT = 7;
<* END *>
BEGIN
  SComplexIO.WriteFixed(CMPLX(COMPLEX, 1.5, -2.5), 1, 0);
  STextIO.WriteLn;
  HALT(WholeConv.ValueInt('42') - 42 + RESULT)
END PragmaCli.
",
    );
    let run_def = Command::new(badc_bin())
        .args([
            "--jit",
            "-DENABLED",
            "-D",
            "LEVEL=3",
            "-UBADC",
            pragma_mod.to_str().unwrap(),
        ])
        .output()
        .expect("jit with -D/-U defines");
    assert_eq!(
        run_def.status.code(),
        Some(42),
        "-D/-U jit stderr: {}",
        String::from_utf8_lossy(&run_def.stderr)
    );
    assert_eq!(stdout_text(&run_def), "(1.5, -2.5)\n");

    let run_undef = Command::new(badc_bin())
        .args(["--jit", pragma_mod.to_str().unwrap()])
        .output()
        .expect("jit without -D");
    assert_eq!(
        run_undef.status.code(),
        Some(7),
        "default pragma jit stderr: {}",
        String::from_utf8_lossy(&run_undef.stderr)
    );
}

/// A failed runtime check that nothing handles writes its message to the
/// standard error stream and exits with status 1 under `--interp` and
/// `--jit`, with and without the exception machinery in the program.
#[test]
fn cli_modula2_uncaught_exception_writes_its_message() {
    let dir = TempDir::new("uncaught");
    let plain = dir.write(
        "Oob.mod",
        "MODULE Oob;\nVAR a: ARRAY [0..3] OF INTEGER; i: INTEGER;\nBEGIN\n  i := 7;\n  a[i] := 1\nEND Oob.\n",
    );
    let with_exc = dir.write(
        "OobExc.mod",
        "MODULE OobExc;\nIMPORT M2EXCEPTION;\nVAR a: ARRAY [0..3] OF INTEGER; i: INTEGER;\nBEGIN\n  i := 7;\n  a[i] := 1\nEND OobExc.\n",
    );
    for src in [&plain, &with_exc] {
        for mode in ["--interp", "--jit"] {
            let out = run_with_stdin(badc_bin(), &[mode, src.to_str().unwrap()], "");
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(1), "{mode} {src:?}: {err}");
            assert!(
                err.contains("uncaught exception: array index out of bounds"),
                "{mode} {src:?}: {err}"
            );
        }
    }
}

/// A constant stored in a subrange that excludes it draws a warning that
/// the `-W` options control as they control C's, and the statement raises
/// when it runs.
#[test]
fn cli_modula2_range_exception_warning_follows_the_warning_options() {
    let dir = TempDir::new("range-warning");
    let src = dir.write(
        "Month.mod",
        "MODULE Month;\nVAR m: [1..12];\nBEGIN\n  m := 1;\n  m := 0\nEND Month.\n",
    );
    let path = src.to_str().unwrap();
    let text = "the constant 0 is outside the subrange 1..12";
    for mode in ["--interp", "--jit"] {
        let out = run_with_stdin(badc_bin(), &[mode, path], "");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{mode}: {err}");
        assert!(
            err.contains(&format!("Month.mod:5: warning: {text}")),
            "{mode}: {err}"
        );
        assert!(err.contains("[-Wrange-exception]"), "{mode}: {err}");
        assert!(
            err.contains("uncaught exception: value out of subrange bounds"),
            "{mode}: {err}"
        );
    }
    let out = run_with_stdin(badc_bin(), &["-Werror", "--jit", path], "");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.contains(&format!("Month.mod:5: error: {text}")),
        "{err}"
    );
    assert!(err.contains("warnings treated as errors"), "{err}");
    assert!(!err.contains("uncaught exception"), "{err}");
    for quiet in ["-w", "-Wno-range-exception"] {
        let out = run_with_stdin(badc_bin(), &[quiet, "-fsyntax-only", path], "");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!((out.status.code(), err.as_ref()), (Some(0), ""), "{quiet}");
    }
}

/// A diagnostic in an imported implementation module names that module's
/// file and line, not the program module's.
#[test]
fn cli_modula2_diagnostic_names_the_unit_it_lies_in() {
    let dir = TempDir::new("unit-span");
    dir.write(
        "A.def",
        "DEFINITION MODULE A;\nPROCEDURE F(): INTEGER;\nEND A.\n",
    );
    dir.write(
        "A.mod",
        "IMPLEMENTATION MODULE A;\n\nPROCEDURE F(): INTEGER;\nBEGIN\n  RETURN TRUE\nEND F;\nEND A.\n",
    );
    let main = dir.write(
        "Main.mod",
        "MODULE Main;\nIMPORT A;\nVAR i: INTEGER;\nBEGIN\n  i := A.F()\nEND Main.\n",
    );
    let inc = dir.path.to_str().unwrap().to_string();
    let out = run_with_stdin(
        badc_bin(),
        &["-fsyntax-only", "-I", &inc, main.to_str().unwrap()],
        "",
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("A.mod:5: error:"), "{err}");
    assert!(err.contains("RETURN TRUE"), "{err}");
    assert!(!err.contains("Main.mod"), "{err}");
}

/// An error from code generation is printed once as an error, without a
/// second "error:" from the driver's own prefix.
#[test]
fn cli_modula2_codegen_error_reads_as_one_error() {
    let dir = TempDir::new("codegen-error");
    let src = dir.write(
        "Big.mod",
        "MODULE Big;\nPROCEDURE P;\nVAR a: ARRAY [0..3000000000] OF CHAR;\nBEGIN a[0] := \"x\" END P;\nBEGIN P END Big.\n",
    );
    let obj = dir.path.join("Big.o");
    let out = run_with_stdin(
        badc_bin(),
        &["-c", "-o", obj.to_str().unwrap(), src.to_str().unwrap()],
        "",
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.starts_with("badc: error: function `Big__P`: stack frame"),
        "{err}"
    );
    assert!(!err.contains("error: error:"), "{err}");
}

/// Each coroutine keeps its own floating-point control state: a rounding
/// mode one sets is not the other's after a TRANSFER, and is its own again
/// when it resumes.
#[test]
fn cli_modula2_coroutine_keeps_its_rounding_mode() {
    let dir = TempDir::new("coro-fenv");
    dir.write(
        "Fenv.def",
        "DEFINITION MODULE FOR \"C\" Fenv;\nPROCEDURE set_upward;\nPROCEDURE is_upward(): INTEGER;\nEND Fenv.\n",
    );
    let c_src = dir.write(
        "fenv_c.c",
        "#include <fenv.h>\n\
         void set_upward(void) { fesetround(FE_UPWARD); }\n\
         int is_upward(void) { return fegetround() == FE_UPWARD; }\n",
    );
    let main = dir.write(
        "Main.mod",
        "MODULE Main;\nIMPORT COROUTINES, SYSTEM, Fenv;\n\
         VAR m, w: COROUTINES.COROUTINE; ws: ARRAY [0..16383] OF SYSTEM.LOC; r: INTEGER;\n\
         PROCEDURE Worker;\nBEGIN\n  Fenv.set_upward;\n  COROUTINES.TRANSFER(w, m);\n\
         \x20 r := r + 10 * Fenv.is_upward();\n  COROUTINES.TRANSFER(w, m)\nEND Worker;\n\
         BEGIN\n  r := 0;\n  COROUTINES.NEWCOROUTINE(Worker, SYSTEM.ADR(ws), SIZE(ws), w, 1);\n\
         \x20 COROUTINES.TRANSFER(m, w);\n  r := r + 1 - Fenv.is_upward();\n\
         \x20 COROUTINES.TRANSFER(m, w);\n  HALT(r)\nEND Main.\n",
    );
    let inc = dir.path.to_str().unwrap().to_string();
    let exe = dir.path.join("coro_fenv");
    let build = Command::new(badc_bin())
        .args([
            "-O",
            "-I",
            &inc,
            main.to_str().unwrap(),
            c_src.to_str().unwrap(),
            "-o",
        ])
        .arg(&exe)
        .output()
        .expect("build");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).output().expect("run");
    assert_eq!(run.status.code(), Some(11));
    let jit = Command::new(badc_bin())
        .args([
            "--jit",
            "-I",
            &inc,
            main.to_str().unwrap(),
            c_src.to_str().unwrap(),
        ])
        .output()
        .expect("jit");
    assert_eq!(
        jit.status.code(),
        Some(11),
        "{}",
        String::from_utf8_lossy(&jit.stderr)
    );
}

/// A module the source directory or an `-I` directory defines overrides the
/// bundled library module of the same name, for a program that imports it
/// and for the module's own implementation compiled alone.
#[test]
fn cli_modula2_a_search_path_module_overrides_the_bundled_one() {
    let dir = TempDir::new("m2-cli-override");
    let lib = dir.path.join("lib");
    std::fs::create_dir_all(&lib).expect("mkdir lib");
    std::fs::write(
        lib.join("InOut.def"),
        "DEFINITION MODULE InOut;\nPROCEDURE OpenInput(defext: ARRAY OF CHAR): CARDINAL;\nEND InOut.\n",
    )
    .expect("write def");
    std::fs::write(
        lib.join("InOut.mod"),
        "IMPLEMENTATION MODULE InOut;\nPROCEDURE OpenInput(defext: ARRAY OF CHAR): CARDINAL;\n\
         BEGIN\n  RETURN HIGH(defext) + 40\nEND OpenInput;\nEND InOut.\n",
    )
    .expect("write mod");
    let main = dir.write(
        "UseOwn.mod",
        "MODULE UseOwn;\nIMPORT InOut;\nBEGIN\n  HALT(InOut.OpenInput('ab'))\nEND UseOwn.\n",
    );
    let lib_s = lib.to_str().unwrap();
    let out = Command::new(badc_bin())
        .args(["--jit", "-I", lib_s, main.to_str().unwrap()])
        .output()
        .expect("run badc");
    // HIGH('ab') is 2: the literal carries the nul GNU Modula-2 appends.
    assert_eq!(
        out.status.code(),
        Some(42),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let obj = dir.path.join("InOut.o");
    let out = Command::new(badc_bin())
        .args([
            "-c",
            lib.join("InOut.mod").to_str().unwrap(),
            "-o",
            obj.to_str().unwrap(),
        ])
        .output()
        .expect("run badc -c");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// NEW and DISPOSE call the ALLOCATE and DEALLOCATE of a module compiled
/// separately, as a call to any of its procedures does.
#[test]
fn cli_modula2_new_calls_an_allocate_compiled_separately() {
    let dir = TempDir::new("m2-cli-new-separate");
    dir.write(
        "Pool.def",
        "DEFINITION MODULE Pool;\nFROM SYSTEM IMPORT ADDRESS;\n\
         PROCEDURE ALLOCATE(VAR a: ADDRESS; n: CARDINAL);\n\
         PROCEDURE DEALLOCATE(VAR a: ADDRESS; n: CARDINAL);\nEND Pool.\n",
    );
    let pool = dir.write(
        "Pool.mod",
        "IMPLEMENTATION MODULE Pool;\nFROM SYSTEM IMPORT ADDRESS, ADR;\nVAR cell: INTEGER;\n\
         PROCEDURE ALLOCATE(VAR a: ADDRESS; n: CARDINAL);\n\
         BEGIN\n  cell := VAL(INTEGER, n) + 30; a := ADR(cell)\nEND ALLOCATE;\n\
         PROCEDURE DEALLOCATE(VAR a: ADDRESS; n: CARDINAL);\n\
         BEGIN\n  a := NIL\nEND DEALLOCATE;\nEND Pool.\n",
    );
    let main = dir.write(
        "UsePool.mod",
        "MODULE UsePool;\nFROM Pool IMPORT ALLOCATE, DEALLOCATE;\n\
         VAR p: POINTER TO INTEGER; x: INTEGER;\n\
         BEGIN\n  NEW(p); x := p^; DISPOSE(p);\n  IF p = NIL THEN HALT(x) END;\n  HALT(1)\nEND UsePool.\n",
    );
    let mut objs = Vec::new();
    for src in [&pool, &main] {
        let obj = src.with_extension("o");
        let out = Command::new(badc_bin())
            .args(["-c", src.to_str().unwrap(), "-o", obj.to_str().unwrap()])
            .output()
            .expect("run badc -c");
        assert!(
            out.status.success(),
            "-c stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        objs.push(obj);
    }
    let exe = dir.path.join(if cfg!(windows) {
        "use_pool.exe"
    } else {
        "use_pool"
    });
    let link = Command::new(badc_bin())
        .args([
            objs[1].to_str().unwrap(),
            objs[0].to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .expect("link");
    assert!(
        link.status.success(),
        "link stderr: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&exe).output().expect("run");
    assert_eq!(run.status.code(), Some(34));
}

/// A procedure of a module compiled separately is a procedure value: it is
/// assigned, passed, and called through the variable and the parameter.
#[test]
fn cli_modula2_a_separately_compiled_procedure_is_a_procedure_value() {
    let dir = TempDir::new("m2-cli-proc-value-separate");
    dir.write(
        "Procs.def",
        "DEFINITION MODULE Procs;\nTYPE P = PROCEDURE (INTEGER): INTEGER;\n\
         PROCEDURE Twice(x: INTEGER): INTEGER;\nEND Procs.\n",
    );
    let procs = dir.write(
        "Procs.mod",
        "IMPLEMENTATION MODULE Procs;\n\
         PROCEDURE Twice(x: INTEGER): INTEGER;\nBEGIN RETURN 2 * x END Twice;\nEND Procs.\n",
    );
    let main = dir.write(
        "UseProcs.mod",
        "MODULE UseProcs;\nIMPORT Procs;\nVAR p: Procs.P;\n\
         PROCEDURE Apply(f: Procs.P; x: INTEGER): INTEGER;\nBEGIN RETURN f(x) END Apply;\n\
         BEGIN\n  p := Procs.Twice;\n  HALT(Apply(p, 10) + Apply(Procs.Twice, 1))\nEND UseProcs.\n",
    );
    for opt in [None, Some("-O")] {
        let mut objs = Vec::new();
        for src in [&main, &procs] {
            let obj = src.with_extension("o");
            let out = Command::new(badc_bin())
                .args(opt)
                .args(["-c", src.to_str().unwrap(), "-o", obj.to_str().unwrap()])
                .output()
                .expect("run badc -c");
            assert!(
                out.status.success(),
                "-c stderr: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            objs.push(obj);
        }
        let exe = dir.path.join(if cfg!(windows) {
            "use_procs.exe"
        } else {
            "use_procs"
        });
        let link = Command::new(badc_bin())
            .args([objs[0].to_str().unwrap(), objs[1].to_str().unwrap()])
            .args(["-o", exe.to_str().unwrap()])
            .output()
            .expect("link");
        assert!(
            link.status.success(),
            "link stderr: {}",
            String::from_utf8_lossy(&link.stderr)
        );
        let run = Command::new(&exe).output().expect("run");
        assert_eq!(run.status.code(), Some(22), "{opt:?}");
    }
}

/// The standard error channel of `StdChans` writes to the standard error
/// stream, the standard output channel to the standard output stream.
#[test]
fn cli_modula2_the_error_channel_writes_to_standard_error() {
    let dir = TempDir::new("m2-cli-errchan");
    let main = dir.write(
        "ErrChan.mod",
        "MODULE ErrChan;\nIMPORT StdChans, TextIO, RawIO;\n\
         VAR raw: ARRAY [0..1] OF CHAR;\n\
         BEGIN\n  TextIO.WriteString(StdChans.ErrChan(), 'to err');\n\
         \x20 raw[0] := '!'; raw[1] := 12C;\n  RawIO.Write(StdChans.ErrChan(), raw);\n\
         \x20 TextIO.WriteString(StdChans.OutChan(), 'to out');\n  TextIO.WriteLn(StdChans.OutChan())\nEND ErrChan.\n",
    );
    for mode in ["--jit", "--interp"] {
        let out = Command::new(badc_bin())
            .args([mode, main.to_str().unwrap()])
            .output()
            .expect("run badc");
        assert!(out.status.success(), "{mode}");
        assert_eq!(stdout_text(&out), "to out\n", "{mode}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n"),
            "to err!\n",
            "{mode}"
        );
    }
}

/// On Windows a coroutine runs on the stack its thread's TEB describes:
/// the switch moves NT_TIB StackBase and StackLimit with the stack, so a
/// frame of the coroutine and one of the main program each lie inside the
/// bounds the TEB holds while it runs.
#[cfg(windows)]
#[test]
fn cli_modula2_coroutine_runs_on_the_stack_its_teb_describes() {
    let dir = TempDir::new("coro-teb");
    dir.write(
        "Teb.def",
        "DEFINITION MODULE FOR \"C\" Teb;\nPROCEDURE in_teb_stack(): INTEGER;\nEND Teb.\n",
    );
    let c_src = dir.write(
        "teb_c.c",
        "#include <stdint.h>\n\
         static uint64_t tib_field(unsigned long off) {\n\
         #if defined(_M_X64) || defined(__x86_64__)\n\
         \x20   return __readgsqword(off);\n\
         #else\n\
         \x20   return __readx18qword(off);\n\
         #endif\n\
         }\n\
         int in_teb_stack(void) {\n\
         \x20   volatile char here = 0;\n\
         \x20   uintptr_t p = (uintptr_t)&here;\n\
         \x20   return tib_field(16) <= p && p < tib_field(8);\n\
         }\n",
    );
    let main = dir.write(
        "TebMain.mod",
        "MODULE TebMain;\nIMPORT COROUTINES, SYSTEM, Teb;\n\
         VAR m, w: COROUTINES.COROUTINE; ws: ARRAY [0..65535] OF SYSTEM.LOC; r: INTEGER;\n\
         PROCEDURE Worker;\nBEGIN\n  r := r + 10 * Teb.in_teb_stack();\n\
         \x20 COROUTINES.TRANSFER(w, m)\nEND Worker;\n\
         BEGIN\n  r := 0;\n  COROUTINES.NEWCOROUTINE(Worker, SYSTEM.ADR(ws), SIZE(ws), w, 1);\n\
         \x20 COROUTINES.TRANSFER(m, w);\n  r := r + Teb.in_teb_stack();\n  HALT(r)\nEND TebMain.\n",
    );
    let inc = dir.path.to_str().unwrap().to_string();
    let exe = dir.path.join("teb.exe");
    let build = Command::new(badc_bin())
        .args([
            "-O",
            "-I",
            &inc,
            main.to_str().unwrap(),
            c_src.to_str().unwrap(),
            "-o",
        ])
        .arg(&exe)
        .output()
        .expect("build");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).output().expect("run");
    assert_eq!(run.status.code(), Some(11));
    let jit = Command::new(badc_bin())
        .args([
            "--jit",
            "-I",
            &inc,
            main.to_str().unwrap(),
            c_src.to_str().unwrap(),
        ])
        .output()
        .expect("jit");
    assert_eq!(
        jit.status.code(),
        Some(11),
        "{}",
        String::from_utf8_lossy(&jit.stderr)
    );
}

/// A coroutine's body does not return: one that does raises coException
/// (ISO/IEC 10514-1 COROUTINES, M2EXCEPTION's coException). An exception
/// the body leaves unhandled, coException among them, ends the program as
/// one the program body leaves does: its message on standard error and
/// status 1. Under the interpreter, the JIT and a native executable.
#[test]
fn cli_modula2_a_coroutine_body_that_returns_or_raises_is_reported() {
    let dir = TempDir::new("m2-coro-end");
    let program = |name: &str, body: &str| {
        dir.write(
            &format!("{name}.mod"),
            &format!(
                "MODULE {name};\nIMPORT COROUTINES, SYSTEM;\n\
                 VAR m, w: COROUTINES.COROUTINE;\n    ws: ARRAY [0..16383] OF SYSTEM.LOC;\n\
                 PROCEDURE Body;\n  VAR a: ARRAY [0..1] OF INTEGER; i: INTEGER;\n\
                 BEGIN\n{body}\nEND Body;\n\
                 BEGIN\n  COROUTINES.NEWCOROUTINE(Body, SYSTEM.ADR(ws), SIZE(ws), w, 0);\n\
                 \x20 COROUTINES.TRANSFER(m, w);\n  HALT(7)\nEND {name}.\n"
            ),
        )
    };
    let cases = [
        (
            program("CoroReturns", "  i := 1"),
            "uncaught exception: coroutine runtime exception",
        ),
        (
            program("CoroRaises", "  i := 5;\n  a[i] := 1"),
            "uncaught exception: array index out of bounds",
        ),
    ];
    for (src, message) in &cases {
        let src = src.to_str().unwrap();
        let exe = dir
            .path
            .join(format!("coro-end{}", std::env::consts::EXE_SUFFIX));
        let build = Command::new(badc_bin())
            .args([src, "-o", exe.to_str().unwrap()])
            .output()
            .expect("build");
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let runs = [
            Command::new(badc_bin()).args(["--interp", src]).output(),
            Command::new(badc_bin()).args(["--jit", src]).output(),
            Command::new(&exe).output(),
        ];
        for out in runs {
            let out = out.expect("run");
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(1), "{src}: {stderr}");
            assert!(stderr.contains(message), "{src}: {stderr}");
        }
    }
}

/// A driver, an EFI image and a freestanding image have no C library to
/// report a failed run-time check through, so the check traps there: a
/// module with its checks on links into each.
#[test]
fn cli_modula2_checks_trap_in_an_image_without_a_c_library() {
    let dir = TempDir::new("no-c-library");
    let src = dir.write(
        "Drv7.mod",
        "MODULE Drv7;\nVAR n: INTEGER;\n\
         PROCEDURE [\"C\"] Entry(a, b: LONGCARD): INTEGER;\nBEGIN INC(n); RETURN n END Entry;\n\
         BEGIN\nEND Drv7.\n",
    );
    for (target, kind) in [
        ("windows-x64", "--subsystem=driver"),
        ("windows-arm64", "--subsystem=efi_application"),
        ("windows-x64", "--subsystem=efi_application"),
        ("linux-x64", "--freestanding"),
        ("linux-aarch64", "--freestanding"),
    ] {
        let out = Command::new(badc_bin())
            .arg(format!("--target={target}"))
            .args([kind, "--entry=Entry"])
            .args([src.to_str().unwrap(), "-o"])
            .arg(dir.path.join("image"))
            .output()
            .expect("run badc");
        assert!(
            out.status.success(),
            "{target} {kind}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// GNU Modula-2's ASM statement, under `--m2-dialect=gm2-iso`, runs in the
/// interpreter for either target's instruction, chosen by the `TARGET_CPU`
/// pragma symbol, and natively on the host; ISO Modula-2 reads ASM as an
/// identifier.
#[test]
fn cli_modula2_gm2_asm_statement_runs_interpreted_and_native() {
    let dir = TempDir::new("gm2-asm");
    let src = dir.write(
        "InlineAsm.mod",
        "MODULE InlineAsm;\nFROM STextIO IMPORT WriteString, WriteLn;\n\
         FROM SWholeIO IMPORT WriteCard;\n\
         PROCEDURE AddViaAsm(a, b: LONGCARD): LONGCARD;\nVAR out: LONGCARD;\nBEGIN\n\
         <* IF TARGET_CPU = \"AARCH64\" THEN *>\n\
         ASM(\"add %0, %1, %2\" : \"=r\" (out) : \"r\" (a), \"r\" (b));\n\
         <* ELSE *>\n\
         ASM(\"addq %2, %0\" : \"=r\" (out) : \"0\" (a), \"r\" (b));\n\
         <* END *>\n\
         RETURN out\nEND AddViaAsm;\n\
         BEGIN\n  WriteString(\"20 + 22 = \");\n\
         WriteCard(VAL(CARDINAL, AddViaAsm(20, 22)), 1);\n  WriteLn\nEND InlineAsm.\n",
    );
    let src = src.to_str().unwrap();
    let gm2 = "--m2-dialect=gm2-iso";
    let runs: [&[&str]; 4] = [
        &["--interp"],
        &["--interp", "--target=linux-x64"],
        &["--interp", "--target=linux-aarch64"],
        &["--jit", "-O"],
    ];
    for args in runs {
        let out = Command::new(badc_bin())
            .arg(gm2)
            .args(args)
            .arg(src)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {err}");
        assert_eq!(stdout_text(&out), "20 + 22 = 42\n", "{args:?}");
    }
    let exe = dir.path.join("inline_asm");
    let out = Command::new(badc_bin())
        .args([gm2, "-O"])
        .args([src, "-o", exe.to_str().unwrap()])
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).output().expect("run the executable");
    assert_eq!(stdout_text(&run), "20 + 22 = 42\n");
    let iso = Command::new(badc_bin())
        .args(["--interp", src])
        .output()
        .expect("run badc");
    assert!(!iso.status.success());
}

/// Each byte of a source file between a string literal's quotes is one
/// CHAR: a Latin-1 letter is one, a UTF-8 encoded one is two.
#[test]
fn cli_modula2_string_literals_hold_the_source_bytes() {
    let dir = TempDir::new("srcbytes");
    let program = |text: &[u8], len: u8| {
        let mut src = b"MODULE Bytes;\nCONST s = \"".to_vec();
        src.extend_from_slice(text);
        src.extend_from_slice(b"\";\nVAR a: ARRAY [0..7] OF CHAR;\nBEGIN\n  a := s;\n");
        src.extend_from_slice(
            format!(
                "  IF (LENGTH(s) = {len}) & (ORD(a[0]) = {}) THEN HALT(7) END\nEND Bytes.\n",
                text[0]
            )
            .as_bytes(),
        );
        src
    };
    for (name, text, len) in [
        ("Latin1.mod", &b"\xE9t\xE9"[..], 3),
        ("Utf8.mod", &b"\xC3\xA9t\xC3\xA9"[..], 5),
    ] {
        let path = dir.path.join(name);
        std::fs::write(&path, program(text, len)).expect("write source");
        let out = run_with_stdin(badc_bin(), &["--jit", path.to_str().unwrap()], "");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(7), "{name}: {err}");
    }
}

#[test]
fn stdin_language_preserves_the_explicit_dialect() {
    let src = r#"MODULE M; BEGIN ASM("nop") END M."#;
    for args in [
        ["-x", "m2", "--m2-dialect=gm2-pim"],
        ["--m2-dialect=gm2-iso", "-x", "modula2"],
    ] {
        let [a, b, c] = args;
        let out = run_with_stdin(badc_bin(), &["-fsyntax-only", a, b, c, "-"], src);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn pim_requires_div_for_whole_number_operands() {
    let check = |dialect: &str, src: &str| {
        run_with_stdin(
            badc_bin(),
            &["-fsyntax-only", dialect, "-x", "m2", "-"],
            src,
        )
    };
    for source in [
        "MODULE D; CONST q = 7 / 2; BEGIN END D.",
        "MODULE D; VAR x: INTEGER; BEGIN x := 7; x := x / 2 END D.",
    ] {
        let out = check("--m2-dialect=pim", source);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains("use DIV"), "{err}");
        let out = check("--m2-dialect=iso", source);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let out = check(
        "--m2-dialect=pim",
        "MODULE D; CONST q = 7 DIV 2; r = 7.0 / 2.0; s = {1,2} / {2,3}; BEGIN END D.",
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
