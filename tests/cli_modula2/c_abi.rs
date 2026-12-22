//! Record, array, set and complex values crossing calls between Modula-2
//! and C by the target's C convention: as named and variadic arguments of
//! C functions, as their results, through procedure variables, and as the
//! parameters and results of Modula-2 procedures that C calls by name and
//! through a pointer.

use std::fmt::Write as _;
use std::process::Command;

use super::{TempDir, badc_bin, stdout_text};

/// A type with its Modula-2 and C declarations, the statements that give
/// `v` its test value, and those that clear `ok` / set `bad` when `v` holds
/// another.
struct Shape {
    name: String,
    m2: String,
    c: String,
    m2_fill: String,
    m2_check: String,
    c_fill: String,
    c_check: String,
}

fn shape(name: &str, m2: &str, c: &str, fill: (&str, &str), check: (&str, &str)) -> Shape {
    Shape {
        name: name.into(),
        m2: m2.into(),
        c: c.into(),
        m2_fill: fill.0.into(),
        m2_check: check.0.into(),
        c_fill: fill.1.into(),
        c_check: check.1.into(),
    }
}

const REAL2: (&str, &str) = ("v.x := 1.5; v.y := 2.5", "v->x = 1.5; v->y = 2.5;");
const REAL2_OK: (&str, &str) = (
    "ok := (v.x = 1.5) & (v.y = 2.5)",
    "bad = v.x != 1.5 || v.y != 2.5;",
);
fn shapes() -> Vec<Shape> {
    let mut out = vec![
        shape(
            "P2",
            "RECORD x, y: REAL END",
            "struct P2 { double x, y; }",
            REAL2,
            REAL2_OK,
        ),
        shape(
            "F3",
            "RECORD a, b, c: SHORTREAL END",
            "struct F3 { float a, b, c; }",
            (
                "v.a := 1.5; v.b := 2.5; v.c := 3.5",
                "v->a = 1.5f; v->b = 2.5f; v->c = 3.5f;",
            ),
            (
                "ok := (v.a = 1.5) & (v.b = 2.5) & (v.c = 3.5)",
                "bad = v.a != 1.5f || v.b != 2.5f || v.c != 3.5f;",
            ),
        ),
        shape(
            "D4",
            "RECORD a, b, c, d: REAL END",
            "struct D4 { double a, b, c, d; }",
            (
                "v.a := 1.5; v.b := 2.5; v.c := 3.5; v.d := 4.5",
                "v->a = 1.5; v->b = 2.5; v->c = 3.5; v->d = 4.5;",
            ),
            (
                "ok := (v.a = 1.5) & (v.b = 2.5) & (v.c = 3.5) & (v.d = 4.5)",
                "bad = v.a != 1.5 || v.b != 2.5 || v.c != 3.5 || v.d != 4.5;",
            ),
        ),
        shape(
            "MX",
            "RECORD i: INTEGER; d: REAL END",
            "struct MX { int i; double d; }",
            ("v.i := 7; v.d := 2.5", "v->i = 7; v->d = 2.5;"),
            (
                "ok := (v.i = 7) & (v.d = 2.5)",
                "bad = v.i != 7 || v.d != 2.5;",
            ),
        ),
        shape(
            "I24",
            "RECORD a, b, c: LONGINT END",
            "struct I24 { long long a, b, c; }",
            (
                "v.a := 1000000000000; v.b := -2; v.c := 3",
                "v->a = 1000000000000LL; v->b = -2; v->c = 3;",
            ),
            (
                "ok := (v.a = 1000000000000) & (v.b = -2) & (v.c = 3)",
                "bad = v.a != 1000000000000LL || v.b != -2 || v.c != 3;",
            ),
        ),
        shape(
            "NS",
            "RECORD h: CHAR; in: RECORD a: ARRAY [0..2] OF SHORTREAL; s: BITSET END; p: P8 END",
            "struct NS { char h; struct { float a[3]; unsigned long long s; } in; unsigned char p; }",
            (
                "v.h := 'H'; v.in.a[0] := 1.5; v.in.a[1] := 2.5; v.in.a[2] := 3.5; \
                 v.in.s := BITSET{1, 5, 63}; v.p := P8{0, 7}",
                "v->h = 'H'; v->in.a[0] = 1.5f; v->in.a[1] = 2.5f; v->in.a[2] = 3.5f; \
                 v->in.s = 1ULL << 1 | 1ULL << 5 | 1ULL << 63; v->p = 0x81;",
            ),
            (
                "ok := (v.h = 'H') & (v.in.a[0] = 1.5) & (v.in.a[1] = 2.5) & (v.in.a[2] = 3.5) \
                 & (v.in.s = BITSET{1, 5, 63}) & (v.p = P8{0, 7})",
                "bad = v.h != 'H' || v.in.a[0] != 1.5f || v.in.a[1] != 2.5f || v.in.a[2] != 3.5f \
                 || v.in.s != (1ULL << 1 | 1ULL << 5 | 1ULL << 63) || v.p != 0x81;",
            ),
        ),
        shape(
            "NF3",
            "RECORD a: RECORD x, y: SHORTREAL END; b: SHORTREAL END",
            "struct NF3 { struct { float x, y; } a; float b; }",
            (
                "v.a.x := 1.5; v.a.y := 2.5; v.b := 3.5",
                "v->a.x = 1.5f; v->a.y = 2.5f; v->b = 3.5f;",
            ),
            (
                "ok := (v.a.x = 1.5) & (v.a.y = 2.5) & (v.b = 3.5)",
                "bad = v.a.x != 1.5f || v.a.y != 2.5f || v.b != 3.5f;",
            ),
        ),
        shape(
            "A3",
            "ARRAY [0..2] OF CHAR",
            "struct A3 { char a[3]; }",
            (
                "v[0] := 'x'; v[1] := 'y'; v[2] := 'z'",
                "v->a[0] = 'x'; v->a[1] = 'y'; v->a[2] = 'z';",
            ),
            (
                "ok := (v[0] = 'x') & (v[1] = 'y') & (v[2] = 'z')",
                "bad = v.a[0] != 'x' || v.a[1] != 'y' || v.a[2] != 'z';",
            ),
        ),
        shape(
            "A12",
            "ARRAY [0..2] OF INTEGER",
            "struct A12 { int a[3]; }",
            (
                "v[0] := 11; v[1] := -22; v[2] := 33",
                "v->a[0] = 11; v->a[1] = -22; v->a[2] = 33;",
            ),
            (
                "ok := (v[0] = 11) & (v[1] = -22) & (v[2] = 33)",
                "bad = v.a[0] != 11 || v.a[1] != -22 || v.a[2] != 33;",
            ),
        ),
        shape(
            "AD2",
            "ARRAY [0..1] OF REAL",
            "struct AD2 { double a[2]; }",
            ("v[0] := 1.5; v[1] := 2.5", "v->a[0] = 1.5; v->a[1] = 2.5;"),
            (
                "ok := (v[0] = 1.5) & (v[1] = 2.5)",
                "bad = v.a[0] != 1.5 || v.a[1] != 2.5;",
            ),
        ),
        shape(
            "S128",
            "SET OF [0..127]",
            "struct S128 { unsigned long long w[2]; }",
            (
                "v := S128{0, 64, 127}",
                "v->w[0] = 1; v->w[1] = 1 | 1ULL << 63;",
            ),
            (
                "ok := v = S128{0, 64, 127}",
                "bad = v.w[0] != 1 || v.w[1] != (1 | 1ULL << 63);",
            ),
        ),
        shape(
            "CX",
            "COMPLEX",
            "struct CX { double re, im; }",
            ("v := CMPLX(1.5, 2.5)", "v->re = 1.5; v->im = 2.5;"),
            (
                "ok := (RE(v) = 1.5) & (IM(v) = 2.5)",
                "bad = v.re != 1.5 || v.im != 2.5;",
            ),
        ),
        shape(
            "SCX",
            "SHORTCOMPLEX",
            "struct SCX { float re, im; }",
            ("v := CMPLX(1.5, 2.5)", "v->re = 1.5f; v->im = 2.5f;"),
            (
                "ok := (RE(v) = 1.5) & (IM(v) = 2.5)",
                "bad = v.re != 1.5f || v.im != 2.5f;",
            ),
        ),
        shape(
            "V1",
            "RECORD CASE : BOOLEAN OF TRUE: a, b: REAL | FALSE: i: INTEGER END END",
            "struct V1 { union { struct { double a, b; } t; struct { int i; } f; } u; }",
            ("v.a := 1.5; v.b := 2.5", "v->u.t.a = 1.5; v->u.t.b = 2.5;"),
            (
                "ok := (v.a = 1.5) & (v.b = 2.5)",
                "bad = v.u.t.a != 1.5 || v.u.t.b != 2.5;",
            ),
        ),
        shape(
            "V2",
            "RECORD CASE k: CARDINAL OF 0: x: REAL ELSE y, z: SHORTREAL END END",
            "struct V2 { unsigned k; union { struct { double x; } t; struct { float y, z; } f; } u; }",
            (
                "v.k := 1; v.y := 1.5; v.z := 2.5",
                "v->k = 1; v->u.f.y = 1.5f; v->u.f.z = 2.5f;",
            ),
            (
                "ok := (v.k = 1) & (v.y = 1.5) & (v.z = 2.5)",
                "bad = v.k != 1 || v.u.f.y != 1.5f || v.u.f.z != 2.5f;",
            ),
        ),
        shape(
            "V3",
            "RECORD CASE : BOOLEAN OF TRUE: a: REAL | FALSE: b: REAL END; \
             CASE : BOOLEAN OF TRUE: c: REAL | FALSE: d: REAL END END",
            "struct V3 { union { struct { double a; } t; struct { double b; } f; } u1; \
             union { struct { double c; } t; struct { double d; } f; } u2; }",
            (
                "v.a := 1.5; v.d := 2.5",
                "v->u1.t.a = 1.5; v->u2.f.d = 2.5;",
            ),
            (
                "ok := (v.a = 1.5) & (v.d = 2.5)",
                "bad = v.u1.t.a != 1.5 || v.u2.f.d != 2.5;",
            ),
        ),
        shape(
            "V4",
            "RECORD CASE : BOOLEAN OF TRUE: a, b: REAL | FALSE: c: REAL END END",
            "struct V4 { union { struct { double a, b; } t; struct { double c; } f; } u; }",
            ("v.a := 1.5; v.b := 2.5", "v->u.t.a = 1.5; v->u.t.b = 2.5;"),
            (
                "ok := (v.a = 1.5) & (v.b = 2.5)",
                "bad = v.u.t.a != 1.5 || v.u.t.b != 2.5;",
            ),
        ),
        shape(
            "V5",
            "RECORD CASE : BOOLEAN OF TRUE: a: REAL; \
             CASE : BOOLEAN OF TRUE: b, c: REAL | FALSE: n: REAL END \
             | FALSE: i: REAL END END",
            "struct V5 { union { struct { double a; union { struct { double b, c; } t; \
             struct { double n; } f; } u; } t; struct { double i; } f; } u; }",
            (
                "v.a := 1.5; v.b := 2.5; v.c := 3.5",
                "v->u.t.a = 1.5; v->u.t.u.t.b = 2.5; v->u.t.u.t.c = 3.5;",
            ),
            (
                "ok := (v.a = 1.5) & (v.b = 2.5) & (v.c = 3.5)",
                "bad = v.u.t.a != 1.5 || v.u.t.u.t.b != 2.5 || v.u.t.u.t.c != 3.5;",
            ),
        ),
    ];
    // Records of 1 to 24 bytes of the general-purpose class.
    for len in [1, 2, 4, 8, 12, 16, 17, 24] {
        let high = len - 1;
        out.push(shape(
            &format!("C{len}"),
            &format!("RECORD c: ARRAY [0..{high}] OF CHAR END"),
            &format!("struct C{len} {{ char c[{len}]; }}"),
            (
                &format!("FOR i := 0 TO {high} DO v.c[i] := CHR(i * 7 + 3) END"),
                &format!("for (int i = 0; i < {len}; i++) v->c[i] = (char)(i * 7 + 3);"),
            ),
            (
                &format!("FOR i := 0 TO {high} DO ok := ok & (v.c[i] = CHR(i * 7 + 3)) END"),
                &format!("for (int i = 0; i < {len}; i++) bad |= v.c[i] != (char)(i * 7 + 3);"),
            ),
        ));
    }
    out
}

/// The C side: for each shape, functions that take, return, call back with
/// and call Modula-2 with a value, and `vtake`, which reads shape `k` from
/// its variadic part followed by a double and an int.
fn c_source(shapes: &[Shape]) -> String {
    let mut s = String::from("#include <stdarg.h>\n\n");
    let mut cases = String::new();
    for (k, sh) in shapes.iter().enumerate() {
        let n = &sh.name;
        let ty = sh.c.split(" {").next().unwrap();
        write!(
            s,
            "{c};\n\
             static void fill_{n}({ty} *v) {{ {fill} }}\n\
             static int check_{n}({ty} v) {{ int bad = 0; {check} return bad; }}\n\
             int take{n}({ty} v) {{ return check_{n}(v); }}\n\
             {ty} ret{n}(void) {{ {ty} v; fill_{n}(&v); return v; }}\n\
             int via{n}(int (*f)({ty})) {{ {ty} v; fill_{n}(&v); return f(v); }}\n\
             int retvia{n}({ty} (*f)(void)) {{ return check_{n}(f()); }}\n\
             int Shapes__Check{n}({ty} v);\n\
             {ty} Shapes__Make{n}(void);\n\
             int byname{n}(void) {{ {ty} v; fill_{n}(&v); \
             return Shapes__Check{n}(v) | check_{n}(Shapes__Make{n}()) << 1; }}\n\n",
            c = sh.c,
            fill = sh.c_fill,
            check = sh.c_check,
        )
        .unwrap();
        // An array goes as its address, as a C array does.
        let star = if sh.m2.starts_with("ARRAY") { "*" } else { "" };
        writeln!(
            cases,
            "    case {k}: bad = check_{n}({star}va_arg(ap, {ty} {star})); break;"
        )
        .unwrap();
    }
    write!(
        s,
        "int vtake(int k, ...)\n{{\n    va_list ap;\n    int bad = 0;\n    va_start(ap, k);\n    \
         switch (k) {{\n{cases}    }}\n    bad |= (va_arg(ap, double) != 3.5) << 1;\n    \
         bad |= (va_arg(ap, int) != 7) << 2;\n    va_end(ap);\n    return bad;\n}}\n"
    )
    .unwrap();
    s
}

/// `Shapes`, a Modula-2 module whose procedures make and check each shape.
fn shapes_modules(shapes: &[Shape]) -> (String, String) {
    let mut def = String::from("DEFINITION MODULE Shapes;\nTYPE\n  P8 = PACKEDSET OF [0..7];\n");
    let mut imp = String::from("IMPLEMENTATION MODULE Shapes;\n\n");
    for sh in shapes {
        writeln!(def, "  {} = {};", sh.name, sh.m2).unwrap();
    }
    for sh in shapes {
        let n = &sh.name;
        writeln!(
            def,
            "PROCEDURE Check{n}(v: {n}): INTEGER;\nPROCEDURE Make{n}(): {n};"
        )
        .unwrap();
        write!(
            imp,
            "PROCEDURE Check{n}(v: {n}): INTEGER;\nVAR ok: BOOLEAN; i: CARDINAL;\nBEGIN\n  \
             ok := TRUE; i := 0;\n  {check};\n  IF ok THEN RETURN 0 END;\n  RETURN 1\nEND Check{n};\n\n\
             PROCEDURE Make{n}(): {n};\nVAR v: {n}; i: CARDINAL;\nBEGIN\n  i := 0;\n  {fill};\n  \
             RETURN v\nEND Make{n};\n\n",
            check = sh.m2_check,
            fill = sh.m2_fill,
        )
        .unwrap();
    }
    def.push_str("END Shapes.\n");
    imp.push_str("END Shapes.\n");
    (def, imp)
}

/// `CSide`, the C functions; and the program, which reports each call that
/// sees a wrong value and exits with their number.
fn main_modules(shapes: &[Shape]) -> (String, String) {
    let names: Vec<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
    let mut def = format!(
        "DEFINITION MODULE FOR \"C\" CSide;\nFROM Shapes IMPORT {};\nTYPE\n",
        names.join(", ")
    );
    for n in &names {
        writeln!(
            def,
            "  Chk{n} = PROCEDURE ({n}): INTEGER;\n  Mk{n} = PROCEDURE (): {n};"
        )
        .unwrap();
    }
    for n in &names {
        writeln!(
            def,
            "PROCEDURE take{n}(v: {n}): INTEGER;\nPROCEDURE ret{n}(): {n};\n\
             PROCEDURE via{n}(f: Chk{n}): INTEGER;\nPROCEDURE retvia{n}(f: Mk{n}): INTEGER;\n\
             PROCEDURE byname{n}(): INTEGER;"
        )
        .unwrap();
    }
    def.push_str("PROCEDURE vtake(k: INTEGER; ...): INTEGER;\nEND CSide.\n");
    let mut main = String::from(
        "MODULE AbiMain;\nIMPORT Shapes, CSide;\nFROM libc IMPORT printf;\n\
         VAR fails, m: INTEGER; d: REAL;\n",
    );
    for n in &names {
        writeln!(main, "  chk{n}: CSide.Chk{n};").unwrap();
    }
    main.push_str(
        "\nPROCEDURE Report(shape, call, r: INTEGER);\nBEGIN\n  \
         IF r # 0 THEN printf(\"%d %d %d\\n\", shape, call, r); INC(fails) END\nEND Report;\n\n\
         BEGIN\n  fails := 0; d := 3.5; m := 7;\n",
    );
    for (k, n) in names.iter().enumerate() {
        write!(
            main,
            "  Report({k}, 0, CSide.take{n}(Shapes.Make{n}()));\n  \
             Report({k}, 1, Shapes.Check{n}(CSide.ret{n}()));\n  \
             Report({k}, 2, CSide.via{n}(Shapes.Check{n}));\n  \
             Report({k}, 3, CSide.retvia{n}(Shapes.Make{n}));\n  \
             Report({k}, 4, CSide.byname{n}());\n  \
             Report({k}, 5, CSide.vtake({k}, Shapes.Make{n}(), d, m));\n  \
             chk{n} := CSide.take{n};\n  Report({k}, 6, chk{n}(Shapes.Make{n}()));\n"
        )
        .unwrap();
    }
    main.push_str("  HALT(fails)\nEND AbiMain.\n");
    (def, main)
}

#[test]
fn aggregates_cross_calls_with_c_by_the_c_convention() {
    let shapes = shapes();
    let dir = TempDir::new("c-abi");
    let (sdef, simp) = shapes_modules(&shapes);
    let (cdef, main) = main_modules(&shapes);
    let files = [
        dir.write("Shapes.def", &sdef),
        dir.write("Shapes.mod", &simp),
        dir.write("CSide.def", &cdef),
        dir.write("AbiMain.mod", &main),
        dir.write("cside.c", &c_source(&shapes)),
    ];
    let exe = dir.path.join(if cfg!(windows) { "abi.exe" } else { "abi" });
    let calls = [
        "take", "ret", "via", "retvia", "byname", "vararg", "variable",
    ];
    let named = |out: &std::process::Output| -> Vec<String> {
        let text = stdout_text(out);
        let mut failed: Vec<String> = text
            .lines()
            .filter_map(|l| {
                let f: Vec<usize> = l.split(' ').filter_map(|w| w.parse().ok()).collect();
                let (s, c) = (f.first()?, f.get(1)?);
                Some(format!("{} {}", shapes.get(*s)?.name, calls.get(*c)?))
            })
            .collect();
        if out.status.code() != Some(0) && failed.is_empty() {
            failed.push(format!(
                "{:?}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        failed
    };
    for opt in ["-O0", "-O"] {
        let build = Command::new(badc_bin())
            .args(["--m2-dialect=gm2-iso", opt])
            .args(&files)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("build");
        let err = String::from_utf8_lossy(&build.stderr);
        assert!(build.status.success(), "{opt}: {err}");
        let out = Command::new(&exe).output().expect("run");
        assert_eq!(named(&out), Vec::<String>::new(), "native {opt}");
    }
    for mode in [&["--jit"][..], &["--jit", "-O"], &["--interp"]] {
        let out = Command::new(badc_bin())
            .arg("--m2-dialect=gm2-iso")
            .args(mode)
            .args(&files)
            .output()
            .expect("run in process");
        assert_eq!(named(&out), Vec::<String>::new(), "{mode:?}");
    }
}

/// Each kind of constant in the variadic part of a C call, followed by a
/// variable that a wrong width would move: `variadic_constants/VConst.mod`.
/// The plain dialects read no C escapes, so its `\n` is printed as written.
#[test]
fn constants_in_a_c_variadic_part_pass_as_their_type() {
    let dir = TempDir::new("c-variadic-constants");
    let files = [
        dir.write("CP.def", include_str!("variadic_constants/CP.def")),
        dir.write("VConst.mod", include_str!("variadic_constants/VConst.mod")),
    ];
    let want = include_str!("variadic_constants/VConst.out").replace("\r\n", "\n");
    let exe = dir.path.join(if cfg!(windows) {
        "vconst.exe"
    } else {
        "vconst"
    });
    let seen = |out: &std::process::Output| (out.status.code(), stdout_text(out));
    for dialect in ["pim", "iso", "gm2-pim", "gm2-iso"] {
        let want = match dialect.starts_with("gm2") {
            true => want.clone(),
            false => want.replace('\n', "\\n"),
        };
        let d = format!("--m2-dialect={dialect}");
        for opt in ["-O0", "-O"] {
            let build = Command::new(badc_bin())
                .args([d.as_str(), opt])
                .args(&files)
                .arg("-o")
                .arg(&exe)
                .output()
                .expect("build");
            let err = String::from_utf8_lossy(&build.stderr);
            assert!(build.status.success(), "{dialect} {opt}: {err}");
            let out = Command::new(&exe).output().expect("run");
            assert_eq!(seen(&out), (Some(0), want.clone()), "{dialect} {opt}");
        }
        for mode in ["--jit", "--interp"] {
            let out = Command::new(badc_bin())
                .args([d.as_str(), mode])
                .args(&files)
                .output()
                .expect("run in process");
            assert_eq!(seen(&out), (Some(0), want.clone()), "{dialect} {mode}");
        }
    }
}

/// Arrays in the variadic part of a C call pass the address of their first
/// element, as C's arrays do: `variadic_arrays/VArr.mod`.
#[test]
fn arrays_in_a_c_variadic_part_pass_their_address() {
    let dir = TempDir::new("c-variadic-arrays");
    let files = [
        dir.write("CV.def", include_str!("variadic_arrays/CV.def")),
        dir.write("VArr.mod", include_str!("variadic_arrays/VArr.mod")),
        dir.write("cv.c", include_str!("variadic_arrays/cv.c")),
    ];
    let want = include_str!("variadic_arrays/VArr.out").replace("\r\n", "\n");
    let exe = dir
        .path
        .join(if cfg!(windows) { "varr.exe" } else { "varr" });
    let seen = |out: &std::process::Output| (out.status.code(), stdout_text(out));
    for dialect in ["pim", "iso", "gm2-pim", "gm2-iso"] {
        let d = format!("--m2-dialect={dialect}");
        for opt in ["-O0", "-O"] {
            let build = Command::new(badc_bin())
                .args([d.as_str(), opt])
                .args(&files)
                .arg("-o")
                .arg(&exe)
                .output()
                .expect("build");
            let err = String::from_utf8_lossy(&build.stderr);
            assert!(build.status.success(), "{dialect} {opt}: {err}");
            let out = Command::new(&exe).output().expect("run");
            assert_eq!(seen(&out), (Some(0), want.clone()), "{dialect} {opt}");
        }
        for mode in ["--jit", "--interp"] {
            let out = Command::new(badc_bin())
                .args([d.as_str(), mode])
                .args(&files)
                .output()
                .expect("run in process");
            assert_eq!(seen(&out), (Some(0), want.clone()), "{dialect} {mode}");
        }
    }
}
