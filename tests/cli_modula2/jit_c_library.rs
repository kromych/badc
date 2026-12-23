//! `--jit` with a foreign object links an image that stands in for an
//! executable: a C function a `FOR "C"` module names binds to the C library
//! an executable takes, a definition in the link wins over the library's,
//! and a part of the library nothing names is not loaded.

use super::{TempDir, badc_bin};
use std::path::PathBuf;
use std::process::{Command, Output};

const CM_DEF: &str = "DEFINITION MODULE FOR \"C\" cm;
PROCEDURE cbrt (x: REAL) : REAL;
PROCEDURE unused_helper () : INTEGER;
END cm.
";

const CBRT: &str = "MODULE m;
IMPORT cm;
VAR x: REAL;
BEGIN
  x := 8.0;
  HALT(VAL(INTEGER, cm.cbrt(x)))
END m.
";

const PLAIN: &str = "MODULE n;
IMPORT cm;
BEGIN
  HALT(cm.unused_helper() + 3)
END n.
";

fn tree(tag: &str) -> (TempDir, PathBuf, PathBuf) {
    let dir = TempDir::new(tag);
    dir.write("cm.def", CM_DEF);
    dir.write("m.mod", CBRT);
    dir.write("n.mod", PLAIN);
    dir.write("u.c", "int unused_helper(void) { return 0; }\n");
    dir.write(
        "own.c",
        "int unused_helper(void) { return 0; }\ndouble cbrt(double x) { return x + 1.0; }\n",
    );
    let object = |name: &str| {
        let obj = dir.path.join(format!("{name}.o"));
        let src = dir.path.join(format!("{name}.c"));
        let out = (Command::new(badc_bin())
            .arg("-c")
            .arg(&src)
            .arg("-o")
            .arg(&obj))
        .output()
        .expect("run badc");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        obj
    };
    let (u, own) = (object("u"), object("own"));
    (dir, u, own)
}

fn jit(dir: &TempDir, dialect: &str, module: &str, obj: &PathBuf, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(badc_bin());
    cmd.current_dir(&dir.path).envs(env.iter().copied());
    cmd.args([&format!("--m2-dialect={dialect}"), "--jit", module])
        .arg(obj);
    cmd.output().expect("run badc")
}

#[test]
fn a_c_function_a_for_c_module_names_binds_under_the_jit_with_a_foreign_object() {
    let (dir, u, own) = tree("jit-c-library");
    for dialect in ["pim", "gm2-iso"] {
        let out = jit(&dir, dialect, "m.mod", &u, &[]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{dialect}: {err}");
        let out = jit(&dir, dialect, "m.mod", &own, &[]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            out.status.code(),
            Some(9),
            "{dialect}: the object's cbrt: {err}"
        );
    }
}

/// glibc's loader names each library it opens under `LD_DEBUG=files`.
#[cfg(target_os = "linux")]
#[test]
fn the_jit_image_loads_libm_only_when_a_name_needs_it() {
    let (dir, u, _) = tree("jit-c-library-needed");
    let env = [("LD_DEBUG", "files")];
    let plain = jit(&dir, "pim", "n.mod", &u, &env);
    let err = String::from_utf8_lossy(&plain.stderr);
    assert_eq!(plain.status.code(), Some(3), "{err}");
    assert!(!err.contains("file=libm.so.6"), "{err}");
    let cbrt = jit(&dir, "pim", "m.mod", &u, &env);
    let err = String::from_utf8_lossy(&cbrt.stderr);
    assert_eq!(cbrt.status.code(), Some(2), "{err}");
    assert!(err.contains("file=libm.so.6"), "{err}");
}
