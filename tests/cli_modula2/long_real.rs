//! The GNU dialects follow the target C long double in expressions,
//! data layout and calls. Other dialects keep their binary64 precision.

use super::{TempDir, badc_bin, stdout_text};
use badc::m2::{CompileOptions, Dialect, compile_with_options};
use badc::{Target, Vm};
use std::process::Command;

const GNU: [Dialect; 2] = [Dialect::Gm2Pim, Dialect::Gm2Iso];

#[test]
fn gm2_iso_checks_non_scalar_set_cast_widths() {
    let source = |statement: &str| {
        format!(
            "MODULE Transfer;
         FROM SYSTEM IMPORT CAST;
         TYPE B32=SET OF [0..31]; B33=SET OF [10..42];
              B57=SET OF [1..57]; B64=SET OF [0..63];
         VAR s: SHORTREAL; r: REAL; n: CARDINAL;
             small: B32; bits: B64; middle: B33; padded: B57;
         BEGIN {statement} END Transfer."
        )
    };
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Iso);
    for statement in [
        "bits := CAST(B64, s)",
        "s := CAST(SHORTREAL, bits)",
        "middle := CAST(B33, r)",
        "bits := CAST(B64, middle)",
    ] {
        let errors = compile_with_options(&source(statement), opts.clone()).expect_err(statement);
        assert!(
            errors[0].message.contains("requires equal widths"),
            "{statement}: {errors:?}"
        );
    }
    for statement in [
        "small := CAST(B32, s)",
        "bits := CAST(B64, r)",
        "padded := CAST(B57, r)",
        "bits := CAST(B64, FLOATS(1))",
        "n := CAST(CARDINAL, CAST(BITSET, n))",
    ] {
        compile_with_options(&source(statement), opts.clone()).expect(statement);
    }
}

#[test]
fn gm2_floats_and_floatl_choose_the_declared_precision() {
    let src = "MODULE Convert;
        CONST small = FLOATS(16777217); large = FLOATL(16777217);
        VAR n: INTEGER; s: SHORTREAL; l: LONGREAL;
        BEGIN
          n := 16777217; s := FLOATS(n); l := FLOATL(n);
          IF (s # small) OR (s # 16777216.0) THEN HALT(1) END;
          IF (l # large) OR (l # 16777217.0) THEN HALT(2) END;
          IF (FLOATS(TRUE) # 1.0) OR (FLOATL(s) # 16777216.0) THEN HALT(3) END
        END Convert.";
    for dialect in GNU {
        for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
            let opts = CompileOptions::for_target(target).with_dialect(dialect);
            let proc = compile_with_options(src, opts).unwrap();
            assert_eq!(Vm::new(proc).run().unwrap(), 0, "{dialect:?} {target:?}");
        }
    }
    for dialect in [Dialect::Iso, Dialect::Pim] {
        let opts = CompileOptions::default().with_dialect(dialect);
        let errs = compile_with_options(src, opts).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.message.contains("undeclared identifier 'FLOATS'"))
        );
        assert!(
            errs.iter()
                .any(|e| e.message.contains("undeclared identifier 'FLOATL'"))
        );
    }
}

#[test]
fn the_longreal_format_belongs_to_the_dialect_and_target() {
    let src = "MODULE Layout; IMPORT SYSTEM; BEGIN
        IF (SIZE(SYSTEM.REAL64) # 8) OR (SIZE(SYSTEM.COMPLEX64) # 16) OR (SIZE(REAL) # 8) THEN HALT(1) END;
        HALT(SIZE(LONGREAL) + SIZE(LONGCOMPLEX)) END Layout.";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::Wasm32Wasi,
        Target::Wasm64Wasi,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        for dialect in [Dialect::Pim, Dialect::Iso, GNU[0], GNU[1]] {
            let wide = GNU.contains(&dialect) && target.long_double().computes_wide();
            let opts = CompileOptions::for_target(target).with_dialect(dialect);
            let prog = compile_with_options(src, opts).unwrap();
            let status = Vm::new(prog).run().unwrap();
            assert_eq!(status, if wide { 48 } else { 24 }, "{target:?} {dialect:?}");
        }
    }
}

const PRECISION: &str = r#"MODULE precision;
IMPORT SYSTEM;
CONST
  base = 9007199254740992.0;
  k = (LFLOAT(9007199254740993) - base);
  lc = CMPLX(LONGCOMPLEX,9007199254740993.0,9007199254740992.0);
  diff = RE(lc) - IM(lc);
TYPE R = RECORD flag: CHAR; x: LONGREAL END;
VAR n: LONGINT; u,v: LONGCARD; x,y: LONGREAL; a,b: LONGCOMPLEX;
    r: REAL; s: SHORTREAL; i: INTEGER; ary: ARRAY [0..1] OF R;
PROCEDURE calc(x:LONGREAL):LONGREAL;
BEGIN RETURN (x + 1.0) - x END calc;
PROCEDURE mult(a,b:LONGCOMPLEX):LONGCOMPLEX;
BEGIN RETURN a*b END mult;
BEGIN
  IF (SIZE(LONGREAL) # 16) OR (SIZE(LONGCOMPLEX) # 32) OR
      (SIZE(SYSTEM.REAL64) # 8) OR (SIZE(SYSTEM.COMPLEX64) # 16) OR (SIZE(R) # 32) THEN HALT(1) END;
  IF (k # 1.0) OR (diff # 1.0) THEN HALT(2) END;
  n := 9007199254740993;
  x := LFLOAT(n); y := calc(x);
  IF (y # 1.0) OR (VAL(LONGINT,x) # n) THEN HALT(3) END;
  ary[1].x := x * 3.0;
  IF (ary[1].x / 3.0 # x) OR (ABS(-x) <= base) THEN HALT(4) END;
  u := 18446744073709551615; v := VAL(LONGCARD, LFLOAT(u));
  IF v # u THEN HALT(5) END;
  a := CMPLX(LONGCOMPLEX,x,1.0);
  b := CMPLX(LONGCOMPLEX,1.0,1.0);
  b := mult(a,b);
  IF (RE(b) # base) OR (IM(b) # base+2.0) THEN HALT(6) END;
  IF ((-a + b) # (b - a)) OR (a / a # CMPLX(LONGCOMPLEX,1.0,0.0)) THEN HALT(7) END;
  s := VAL(SHORTREAL,y); r := FLOAT(s); i := TRUNC(LFLOAT(r));
  IF i # 1 THEN HALT(8) END;
  a := CMPLX(LONGCOMPLEX,3.0,4.0);
  IF ABS(a) # 5.0 THEN HALT(10) END;
  x := 1.0E4000;
  IF (x <= 1.0E3999) OR (x >= MAX(LONGREAL)) THEN HALT(9) END;
  HALT(0)
END precision."#;

#[test]
fn wide_arithmetic_keeps_the_bit_above_binary64_precision() {
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::Wasm32Wasi,
        Target::Wasm64Wasi,
    ] {
        for dialect in GNU {
            let opts = CompileOptions::for_target(target).with_dialect(dialect);
            let prog = compile_with_options(PRECISION, opts).unwrap();
            assert_eq!(Vm::new(prog).run().unwrap(), 0, "{target:?} {dialect:?}");
        }
    }
}

#[test]
fn longreal_math_and_io_keep_the_extended_exponent_range() {
    let src = r#"MODULE library;
IMPORT LongMath, LongStr;
VAR x,y:LONGREAL; st:LongStr.ConvResults; buf: ARRAY [0..80] OF CHAR;
BEGIN
  LongStr.StrToReal("9007199254740993123", x, st);
  IF (st # LongStr.strAllRight) OR (x # 9007199254740993123.0) THEN HALT(6) END;
  LongStr.StrToReal("1.0E4000", x, st);
  IF (st # LongStr.strAllRight) OR (x <= 1.0E3999) THEN HALT(1) END;
  y := LongMath.sqrt(x);
  IF (y <= 1.0E1999) OR (y >= 1.0E2001) THEN HALT(2) END;
  LongStr.RealToFloat(y, 20, buf);
  LongStr.StrToReal(buf, y, st);
  IF (st # LongStr.strAllRight) OR (y <= 1.0E1999) OR (y >= 1.0E2001) THEN HALT(3) END;
  IF LongMath.exp(1000.0) < 1.0E400 THEN HALT(4) END;
  IF LongMath.ln(x) > 10000.0 THEN HALT(5) END;
  HALT(0)
END library."#;
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = CompileOptions::for_target(target).with_dialect(Dialect::Gm2Iso);
        let prog = compile_with_options(src, opts).unwrap();
        assert_eq!(Vm::new(prog).run().unwrap(), 0, "{target:?}");
    }
}

#[test]
fn binary128_keeps_more_significand_bits_than_x87() {
    let src = "MODULE Precision;
        CONST c = 1.000000000000000000000000000001;
        VAR x: LONGREAL;
        BEGIN x := c; IF (c = 1.0) # (x = 1.0) THEN HALT(2) END;
        IF x > 1.0 THEN HALT(1) END END Precision.";
    for (target, expected) in [(Target::LinuxX64, 0), (Target::LinuxAarch64, 1)] {
        let opts = CompileOptions::for_target(target).with_dialect(Dialect::Gm2Pim);
        let prog = compile_with_options(src, opts).unwrap();
        assert_eq!(Vm::new(prog).run().unwrap(), expected, "{target:?}");
    }
}

#[test]
fn long_double_calls_and_default_argument_promotions() {
    let dir = TempDir::new("gm2-long-double");
    dir.write(
        "cl.def",
        r#"DEFINITION MODULE FOR "C" cl;
PROCEDURE log10l (x: LONGREAL) : LONGREAL;
PROCEDURE fabsl (x: LONGREAL) : LONGREAL;
PROCEDURE powl (x,y: LONGREAL) : LONGREAL;
END cl."#,
    );
    dir.write(
        "probe.mod",
        r#"MODULE probe;
FROM cl IMPORT log10l, fabsl, powl;
FROM libc IMPORT printf;
IMPORT SYSTEM;
VAR r,x: LONGREAL; i: INTEGER; y: REAL; s: SHORTREAL;
BEGIN r := log10l(100.0); i := TRUNC(r);
  x := fabsl(-r); x := powl(x,3.0);
  y := FLOAT(5); s := VAL(SHORTREAL,6.0);
  printf("%d %d %d %.1Lf %.1f %.1f\n",i,SIZE(LONGREAL),SIZE(LONGCOMPLEX),x,y,s)
END probe."#,
    );
    let size = Target::host().long_double().size();
    for dialect in ["gm2-iso", "gm2-pim"] {
        for opt in [false, true] {
            let mut cmd = Command::new(badc_bin());
            cmd.current_dir(&dir.path)
                .arg(format!("--m2-dialect={dialect}"));
            if opt {
                cmd.arg("-O");
            }
            let out = cmd.args(["probe.mod", "-o", "probe.exe"]).output().unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let run = Command::new(dir.path.join("probe.exe")).output().unwrap();
            assert!(run.status.success(), "{:?}", run.status);
            assert_eq!(
                stdout_text(&run),
                format!("2 {size} {} 8.0 5.0 6.0\n", 2 * size)
            );
        }
    }
}

/// System V AMD64 returns a long complex result in st(0) and st(1).
/// AAPCS64 returns its two binary128 parts in v0 and v1.
#[cfg(target_os = "linux")]
#[test]
fn long_complex_arguments_and_results_agree_with_cc() {
    let dir = TempDir::new("gm2-long-complex");
    dir.write(
        "wide.def",
        r#"DEFINITION MODULE wide;
PROCEDURE echo(x:LONGREAL):LONGREAL;
PROCEDURE conj(z:LONGCOMPLEX):LONGCOMPLEX;
END wide."#,
    );
    dir.write(
        "wide.mod",
        r#"IMPLEMENTATION MODULE wide;
PROCEDURE echo(x:LONGREAL):LONGREAL; BEGIN RETURN x + 1.0 END echo;
PROCEDURE conj(z:LONGCOMPLEX):LONGCOMPLEX;
BEGIN RETURN CMPLX(LONGCOMPLEX,RE(z),-IM(z)) END conj;
END wide."#,
    );
    dir.write(
        "bridge.c",
        r#"#include <complex.h>
#include <stdio.h>
extern long double wide__echo(long double);
extern long double _Complex wide__conj(long double _Complex);
int main(void) {
    long double x = wide__echo(9007199254740992.L);
    long double _Complex z = wide__conj(x + 5.L * I);
    printf("%.0Lf %.0Lf %.1Lf\n", x,creall(z),cimagl(z));
    return x != 9007199254740993.L || creall(z) != x || cimagl(z) != -5.L;
}"#,
    );
    dir.write(
        "cross.def",
        r#"DEFINITION MODULE FOR "C" cross;
PROCEDURE echo(x:LONGREAL):LONGREAL;
PROCEDURE reflect(z:LONGCOMPLEX):LONGCOMPLEX;
END cross."#,
    );
    dir.write(
        "cross.c",
        r#"#include <complex.h>
long double echo(long double x) { return x + 1.L; }
long double _Complex reflect(long double _Complex z) { return conjl(z); }"#,
    );
    dir.write(
        "use.mod",
        r#"MODULE use;
FROM cross IMPORT echo, reflect;
VAR x:LONGREAL; z:LONGCOMPLEX;
BEGIN
  x := echo(9007199254740992.0);
  z := reflect(CMPLX(LONGCOMPLEX,x,5.0));
  IF (x # 9007199254740993.0) OR (RE(z) # x) OR (IM(z) # -5.0) THEN HALT(1) END
END use."#,
    );
    for (unit, c) in [("wide", "bridge.c"), ("use", "cross.c")] {
        let obj = format!("{unit}.o");
        let out = Command::new(badc_bin())
            .current_dir(&dir.path)
            .args([
                "--m2-dialect=gm2-iso",
                "-c",
                &format!("{unit}.mod"),
                "-o",
                &obj,
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let out = Command::new("cc")
            .current_dir(&dir.path)
            .args([c, &obj, "-lm", "-o", unit])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(dir.path.join(unit)).output().unwrap();
        assert!(run.status.success(), "{unit}: {:?}", run.status);
    }
}
