#[cfg(feature = "optimizer")]
use crate::c5::{NativeOptions, jit_run_with_options};
use crate::c5::{Vm, jit_run};

use super::*;

fn run_all_backends(source: &str, expected: i32) {
    let prog = compile(source).unwrap_or_else(|e| panic!("compile failed: {e:?}"));

    let vm_res = Vm::new(prog.clone())
        .run()
        .unwrap_or_else(|e| panic!("VM failed: {e}"));
    assert_eq!(vm_res as i32, expected, "VM result mismatch");

    let jit_o0 = jit_run(&prog, &[]).unwrap_or_else(|e| panic!("JIT -O0 failed: {e}"));
    assert_eq!(jit_o0, expected, "JIT -O0 result mismatch");

    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {})
            .unwrap_or_else(|e| panic!("JIT -O failed: {e}"));
        assert_eq!(jit_opt, expected, "JIT -O result mismatch");
    }
}

#[test]
fn exec_arithmetic_floor_div_mod_and_rem() {
    let src = "
MODULE Arith;
VAR
  a, b, q, m, r, sum: INTEGER;
  u1, u2: CARDINAL;
BEGIN
  a := -7;
  b := 3;
  q := a DIV b;
  m := a MOD b;
  r := a REM b;
  (* q = -3, m = 2, r = -1 *)
  sum := 0;
  IF (q = -3) & (m = 2) & (r = -1) THEN sum := sum + 10 END;
  IF (7 DIV 3 = 2) & (7 MOD 3 = 1) THEN sum := sum + 10 END;
  IF (-6 DIV 3 = -2) & (-6 MOD 3 = 0) THEN sum := sum + 10 END;
  IF (ABS(-12) = 12) & ODD(7) & ~ODD(8) THEN sum := sum + 10 END;
  u1 := 100;
  u2 := 7;
  IF (u1 DIV u2 = 14) & (u1 MOD u2 = 2) THEN sum := sum + 2 END;
  HALT(sum)
END Arith.
";
    run_all_backends(src, 42);
}

#[test]
fn exec_control_flow_and_for_boundary_wrap() {
    let src = "
MODULE Flow;
VAR
  i, total, ccount, bcount: INTEGER;
  ch: CHAR;
  b: BOOLEAN;
BEGIN
  total := 0;
  FOR i := 1 TO 10 BY 2 DO
    total := total + i
  END;
  (* 1+3+5+7+9 = 25 *)
  FOR i := 10 TO 1 BY -3 DO
    total := total + i
  END;
  (* + 10+7+4+1 = 47 *)
  FOR i := 5 TO 3 DO
    total := total + 100
  END;

  ccount := 0;
  FOR ch := 0C TO 377C DO
    INC(ccount)
  END;
  bcount := 0;
  FOR b := FALSE TO TRUE DO
    INC(bcount)
  END;

  IF (ccount = 256) & (bcount = 2) THEN
    INC(total, 3)
  END;

  (* CASE with ranges and negative values *)
  i := -5;
  CASE i OF
    -10..-1: INC(total, 10)
    | 0: INC(total, 100)
    | 1, 2..5: INC(total, 200)
  ELSE
    INC(total, 300)
  END;

  (* LOOP / EXIT and REPEAT / UNTIL *)
  i := 0;
  LOOP
    INC(i);
    IF i = 4 THEN EXIT END
  END;
  REPEAT
    DEC(i);
    INC(total)
  UNTIL i = 0;
  (* 47 + 3 + 10 + 4 = 64 *)
  HALT(total)
END Flow.
";
    run_all_backends(src, 64);
}

#[test]
fn exec_short_circuit_and_or() {
    let src = "
MODULE ShortCircuit;
VAR
  hits: INTEGER;

PROCEDURE Bump(): BOOLEAN;
BEGIN
  INC(hits);
  RETURN TRUE
END Bump;

VAR
  ok: BOOLEAN;
  x: INTEGER;
BEGIN
  hits := 0;
  x := 0;
  ok := (x # 0) AND (10 DIV x > 0) AND Bump();
  IF ~ok & (hits = 0) THEN
    ok := (x = 0) OR (10 DIV x > 0) OR Bump();
    IF ok & (hits = 0) THEN
      ok := (x = 0) AND Bump();
      IF ok & (hits = 1) THEN
        HALT(99)
      END
    END
  END;
  HALT(0)
END ShortCircuit.
";
    run_all_backends(src, 99);
}

#[test]
fn exec_recursion_mutual_forward_var_and_many_args() {
    let src = "
MODULE Procs;

PROCEDURE IsOdd(n: INTEGER): BOOLEAN; FORWARD;

PROCEDURE IsEven(n: INTEGER): BOOLEAN;
BEGIN
  IF n = 0 THEN RETURN TRUE
  ELSE RETURN IsOdd(n - 1)
  END
END IsEven;

PROCEDURE IsOdd(n: INTEGER): BOOLEAN;
BEGIN
  IF n = 0 THEN RETURN FALSE
  ELSE RETURN IsEven(n - 1)
  END
END IsOdd;

PROCEDURE Fib(n: INTEGER): INTEGER;
BEGIN
  IF n <= 1 THEN RETURN n END;
  RETURN Fib(n - 1) + Fib(n - 2)
END Fib;

PROCEDURE Swap(VAR a, b: INTEGER);
  VAR t: INTEGER;
BEGIN
  t := a;
  a := b;
  b := t
END Swap;

PROCEDURE Sum10(a, b, c, d, e, f, g, h, i, j: INTEGER): INTEGER;
BEGIN
  RETURN a + b + c + d + e + f + g + h + i + j
END Sum10;

VAR
  x, y, res: INTEGER;
BEGIN
  x := 3;
  y := 7;
  Swap(x, y);
  res := Fib(10); (* 55 *)
  IF IsEven(12) & IsOdd(11) & (x = 7) & (y = 3) THEN
    res := res + Sum10(1, 2, 3, 4, 5, 6, 7, 8, 9, 10) (* + 55 = 110 *)
  END;
  HALT(res)
END Procs.
";
    run_all_backends(src, 110);
}

#[test]
fn exec_nested_procedures_static_links_and_sibling_calls() {
    let src = "
MODULE Nested;

PROCEDURE Outer(init: INTEGER; VAR out: INTEGER): INTEGER;
  VAR acc: INTEGER;

  PROCEDURE AddToAcc(delta: INTEGER);
    PROCEDURE Bump;
    BEGIN
      acc := acc + delta;
      out := out + 1
    END Bump;
  BEGIN
    Bump
  END AddToAcc;

  (* Sibling that does not directly touch acc or out, but calls AddToAcc. *)
  PROCEDURE Relay(v: INTEGER);
  BEGIN
    AddToAcc(v);
    AddToAcc(v * 2)
  END Relay;

BEGIN
  acc := init;
  Relay(5);
  RETURN acc
END Outer;

VAR
  calls, val: INTEGER;
BEGIN
  calls := 0;
  val := Outer(10, calls);
  (* acc = 10 + 5 + 10 = 25, calls = 2 -> 25 * 10 + 2 = 252 *)
  HALT(val * 10 + calls)
END Nested.
";
    run_all_backends(src, 252);
}

#[test]
fn exec_records_variants_with_and_constructors() {
    let src = "
MODULE Records;
TYPE
  Point = RECORD
    x, y: INTEGER;
  END;
  ShapeKind = (Circle, Rect);
  Shape = RECORD
    CASE kind: ShapeKind OF
      Circle: radius: INTEGER;
      | Rect: w, h: INTEGER;
    END;
  END;

CONST
  Origin = Point{3, 4};

PROCEDURE MakePoint(a, b: INTEGER): Point;
  VAR p: Point;
BEGIN
  p := Point{a, b};
  RETURN p
END MakePoint;

PROCEDURE MutateCopy(p: Point): INTEGER;
BEGIN
  p.x := p.x + 100;
  RETURN p.x + p.y
END MutateCopy;

PROCEDURE MutateRef(VAR p: Point);
BEGIN
  p.x := p.x * 2;
  p.y := p.y * 3
END MutateRef;

VAR
  p, q: Point;
  pts: ARRAY [0..1] OF Point;
  idx, total: INTEGER;
  s: Shape;
BEGIN
  p := Origin;
  q := MakePoint(10, 20);
  total := MutateCopy(q); (* 130; q stays {10, 20} *)
  MutateRef(p); (* p becomes {6, 12} *)

  pts[0] := p;
  pts[1] := q;
  idx := 0;
  (* WITH captures pts[0] address once even though idx changes inside. *)
  WITH pts[idx] DO
    idx := 1;
    x := x + 1;
    total := total + x + y (* 130 + 7 + 12 = 149 *)
  END;

  s.kind := Rect;
  s.w := 5;
  s.h := 6;
  IF (pts[0].x = 7) & (pts[1].x = 10) & (s.kind = Rect) THEN
    total := total + s.w * s.h (* 149 + 30 = 179 *)
  END;
  HALT(total)
END Records.
";
    run_all_backends(src, 179);
}

#[test]
fn exec_quicksort_open_arrays_and_strings() {
    let src = "
MODULE ArraysAndSort;
TYPE
  IntArr = ARRAY [0..7] OF INTEGER;
  Mat2 = ARRAY [0..1], [0..2] OF INTEGER;
  NegArr = ARRAY [-3..3] OF INTEGER;

PROCEDURE Sort(VAR a: ARRAY OF INTEGER);
  PROCEDURE QSort(lo, hi: INTEGER);
    VAR i, j, pivot, tmp: INTEGER;
  BEGIN
    i := lo;
    j := hi;
    pivot := a[(lo + hi) DIV 2];
    REPEAT
      WHILE a[i] < pivot DO INC(i) END;
      WHILE pivot < a[j] DO DEC(j) END;
      IF i <= j THEN
        tmp := a[i];
        a[i] := a[j];
        a[j] := tmp;
        INC(i);
        DEC(j)
      END
    UNTIL i > j;
    IF lo < j THEN QSort(lo, j) END;
    IF i < hi THEN QSort(i, hi) END
  END QSort;
BEGIN
  IF HIGH(a) > 0 THEN
    QSort(0, VAL(INTEGER, HIGH(a)))
  END
END Sort;

PROCEDURE MutateValueOpen(a: ARRAY OF INTEGER): INTEGER;
BEGIN
  a[0] := 999;
  RETURN a[0]
END MutateValueOpen;

PROCEDURE Sum2D(VAR m: ARRAY OF ARRAY OF INTEGER): INTEGER;
  VAR i, j, s: CARDINAL;
BEGIN
  s := 0;
  FOR i := 0 TO HIGH(m) DO
    FOR j := 0 TO HIGH(m[0]) DO
      s := s + VAL(CARDINAL, m[i, j])
    END
  END;
  RETURN VAL(INTEGER, s)
END Sum2D;

VAR
  arr: IntArr;
  mat: Mat2;
  neg: NegArr;
  str: ARRAY [0..15] OF CHAR;
  k, ok: INTEGER;
BEGIN
  arr := IntArr{40, 10, 80, 20, 70, 30, 60, 50};
  Sort(arr);
  ok := 0;
  IF (arr[0] = 10) & (arr[1] = 20) & (arr[6] = 70) & (arr[7] = 80) THEN
    INC(ok, 10)
  END;
  (* Value open array must copy and leave caller unchanged. *)
  IF (MutateValueOpen(arr) = 999) & (arr[0] = 10) THEN
    INC(ok, 10)
  END;
  mat := Mat2{{1, 2, 3}, {4, 5, 6}};
  IF Sum2D(mat) = 21 THEN
    INC(ok, 10)
  END;
  FOR k := -3 TO 3 DO
    neg[k] := k * k
  END;
  IF neg[-3] + neg[0] + neg[3] = 18 THEN
    INC(ok, 10)
  END;
  str := 'Modula-2';
  IF (LENGTH(str) = 8) & (CAP(str[1]) = 'O') & (ORD('A') = 65) & (CHR(65) = 'A') THEN
    INC(ok, 5)
  END;
  HALT(ok)
END ArraysAndSort.
";
    run_all_backends(src, 45);
}

#[test]
fn exec_sets_packedsets_and_dynamic_ranges() {
    let src = "
MODULE Sets;
TYPE
  Color = (Red, Green, Blue, Yellow);
  ColorSet = SET OF Color;
  SmallBits = PACKEDSET OF [0..7];

CONST
  Warm = ColorSet{Red, Yellow};

VAR
  s1, s2, s3: BITSET;
  c: ColorSet;
  p: SmallBits;
  lo, hi, score: INTEGER;
BEGIN
  score := 0;
  lo := 2;
  hi := 5;
  s1 := {0, lo..hi, 63};
  s2 := {3, 4, 10};
  s3 := s1 * s2; (* {3, 4} *)
  IF (3 IN s3) & (4 IN s3) & ~(2 IN s3) & (63 IN s1) & ~(-1 IN s1) & ~(64 IN s1) THEN
    INC(score, 10)
  END;
  INCL(s3, 7);
  EXCL(s3, 3);
  IF (7 IN s3) & ~(3 IN s3) & (s3 <= (s1 + {7})) THEN
    INC(score, 10)
  END;
  s3 := {1, 2} / {2, 3}; (* {1, 3} *)
  IF s3 = {1, 3} THEN
    INC(score, 10)
  END;
  c := Warm + ColorSet{Blue};
  IF (Red IN c) & (Blue IN c) & ~(Green IN c) & (Warm <= c) & (c >= Warm) THEN
    INC(score, 10)
  END;
  p := SmallBits{0, 7};
  IF (SIZE(SmallBits) = 1) & (0 IN p) & (7 IN p) & ~(3 IN p) THEN
    INC(score, 10)
  END;
  HALT(score)
END Sets.
";
    run_all_backends(src, 50);
}

#[test]
fn exec_reals_pointers_system_and_proc_vars() {
    let src = "
MODULE LowLevelAndFp;
IMPORT SYSTEM;

TYPE
  BinOp = PROCEDURE(INTEGER, INTEGER): INTEGER;
  NodePtr = POINTER TO Node;
  Node = RECORD
    val: INTEGER;
    next: NodePtr;
  END;

PROCEDURE Add(a, b: INTEGER): INTEGER;
BEGIN
  RETURN a + b
END Add;

PROCEDURE Mul(a, b: INTEGER): INTEGER;
BEGIN
  RETURN a * b
END Mul;

PROCEDURE Apply(op: BinOp; a, b: INTEGER): INTEGER;
BEGIN
  RETURN op(a, b)
END Apply;

PROCEDURE DistSq(x, y: LONGREAL): LONGREAL;
BEGIN
  RETURN x * x + y * y
END DistSq;

PROCEDURE ScaleF32(x, factor: REAL): REAL;
BEGIN
  RETURN (-x) * factor
END ScaleF32;

VAR
  fn: BinOp;
  n1, n2: Node;
  cur: NodePtr;
  d: LONGREAL;
  f: REAL;
  bits: CARDINAL;
  score: INTEGER;
BEGIN
  score := 0;
  fn := Add;
  IF (fn # NIL) & (Apply(fn, 6, 7) = 13) THEN INC(score, 10) END;
  fn := Mul;
  IF Apply(fn, 6, 7) = 42 THEN INC(score, 10) END;

  n1.val := 11;
  n2.val := 22;
  n2.next := NIL;
  n1.next := SYSTEM.ADR(n2);
  cur := SYSTEM.ADR(n1);
  IF cur^.val + cur^.next^.val = 33 THEN INC(score, 10) END;

  d := DistSq(LFLOAT(3), LFLOAT(4)); (* 25.0 *)
  f := ABS(ScaleF32(FLOAT(3), 2.5)); (* 7.5 *)
  IF (TRUNC(d) = 25) & (TRUNC(f * 2.0) = 15) THEN INC(score, 10) END;

  bits := SYSTEM.CAST(CARDINAL, FLOAT(1));
  IF bits = 3F800000H THEN INC(score, 10) END;

  HALT(score)
END LowLevelAndFp.
";
    run_all_backends(src, 50);
}

#[test]
fn exec_multi_module_opaque_local_module_and_init_finally() {
    let def = "
DEFINITION MODULE Counter;
TYPE
  Handle;
CONST
  Step = 5;
VAR
  Trace: INTEGER;
PROCEDURE Make(VAR storage: INTEGER; init: INTEGER): Handle;
PROCEDURE Bump(h: Handle);
PROCEDURE Read(h: Handle): INTEGER;
END Counter.
";
    let imp = "
IMPLEMENTATION MODULE Counter;
IMPORT SYSTEM;

TYPE
  Handle = POINTER TO INTEGER;

PROCEDURE Make(VAR storage: INTEGER; init: INTEGER): Handle;
  VAR h: Handle;
BEGIN
  storage := init;
  h := SYSTEM.ADR(storage);
  RETURN h
END Make;

PROCEDURE Bump(h: Handle);
BEGIN
  h^ := h^ + Step
END Bump;

PROCEDURE Read(h: Handle): INTEGER;
BEGIN
  RETURN h^
END Read;

BEGIN
  Trace := 100
FINALLY
  Trace := Trace + 1
END Counter.
";
    let main = "
MODULE Main;
FROM Counter IMPORT Handle, Trace, Make, Bump, Read;

MODULE Helper;
  EXPORT QUALIFIED Bonus;
  VAR secret: INTEGER;
  PROCEDURE Bonus(): INTEGER;
  BEGIN
    INC(secret, 7);
    RETURN secret
  END Bonus;
BEGIN
  secret := 3
END Helper;

VAR
  cell: INTEGER;
  h: Handle;
  res: INTEGER;
BEGIN
  h := Make(cell, 20);
  Bump(h);
  Bump(h);
  (* Read(h) = 30, Helper.Bonus() = 10, Trace = 100 -> 140 *)
  res := Read(h) + Helper.Bonus() + Trace;
  HALT(res)
END Main.
";
    let prog = compile_modules(&[def], &[imp], main, CompileOptions::default())
        .unwrap_or_else(|e| panic!("multi-module compile failed: {e:?}"));

    let vm_res = Vm::new(prog.clone()).run().expect("VM");
    assert_eq!(vm_res as i32, 140);
    let jit_res = jit_run(&prog, &[]).expect("JIT");
    assert_eq!(jit_res, 140);
    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O");
        assert_eq!(jit_opt, 140);
    }
}

#[test]
fn sema_rejects_invalid_modula2_constructs() {
    // Parenthesized expression cannot be passed to VAR parameter.
    let paren_var = "
MODULE Bad;
PROCEDURE Inc1(VAR x: INTEGER); BEGIN INC(x) END Inc1;
VAR a: INTEGER;
BEGIN
  Inc1((a))
END Bad.
";
    assert!(compile(paren_var).is_err());

    // Local procedure cannot be assigned to a procedure variable.
    let local_proc_val = "
MODULE Bad;
TYPE P = PROCEDURE;
PROCEDURE Outer;
  PROCEDURE Inner; BEGIN END Inner;
  VAR f: P;
BEGIN
  f := Inner
END Outer;
END Bad.
";
    assert!(compile(local_proc_val).is_err());

    // Cyclic value record type.
    let cyclic = "
MODULE Bad;
TYPE A = RECORD x: A END;
END Bad.
";
    assert!(compile(cyclic).is_err());

    // EXIT outside LOOP.
    assert!(compile("MODULE Bad; BEGIN EXIT END Bad.").is_err());

    // FOR step = 0.
    assert!(
        compile("MODULE Bad; VAR i: INTEGER; BEGIN FOR i := 1 TO 10 BY 0 DO END END Bad.").is_err()
    );

    // Discarding function return value in statement.
    let discard = "
MODULE Bad;
PROCEDURE F(): INTEGER; BEGIN RETURN 1 END F;
BEGIN F() END Bad.
";
    assert!(compile(discard).is_err());

    // String literal too long for fixed CHAR array.
    let long_str = "
MODULE Bad;
VAR s: ARRAY [0..2] OF CHAR;
BEGIN s := 'abcd' END Bad.
";
    assert!(compile(long_str).is_err());

    // Unmatched FORWARD declaration.
    assert!(compile("MODULE Bad; PROCEDURE F; FORWARD; END Bad.").is_err());
}

#[cfg(all(
    feature = "native-emit",
    feature = "optimizer",
    feature = "target-x86_64",
    feature = "target-aarch64"
))]
#[test]
fn emit_native_binaries_across_targets() {
    use alloc::vec::Vec;

    use crate::c5::{OutputKind, Target};

    let src = "
MODULE Cross;
PROCEDURE Fact(n: INTEGER): INTEGER;
BEGIN
  IF n <= 1 THEN RETURN 1 END;
  RETURN n * Fact(n - 1)
END Fact;
BEGIN
  HALT(Fact(5))
END Cross.
";
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let prog = compile_with_options(src, CompileOptions::for_target(target))
            .unwrap_or_else(|e| panic!("compile for {target:?} failed: {e:?}"));
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let bytes: Vec<u8> = crate::c5::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit executable for {target:?} failed: {e}"));
        assert!(!bytes.is_empty(), "empty executable for {target:?}");
    }

    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let prog = compile_with_options(src, CompileOptions::for_target(target))
            .unwrap_or_else(|e| panic!("compile for {target:?} failed: {e:?}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_verify_ssa()
        };
        let bytes: Vec<u8> = crate::c5::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit object for {target:?} failed: {e}"));
        assert!(!bytes.is_empty(), "empty object for {target:?}");
    }
}

#[cfg(all(
    feature = "std",
    feature = "native-emit",
    feature = "optimizer",
    any(
        all(
            target_os = "macos",
            target_arch = "aarch64",
            feature = "target-aarch64"
        ),
        all(target_os = "linux", target_arch = "x86_64", feature = "target-x86_64"),
        all(
            target_os = "linux",
            target_arch = "aarch64",
            feature = "target-aarch64"
        )
    )
))]
#[test]
fn run_emitted_host_native_executable() {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    use crate::c5::Target;

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let target = Target::MacOSAarch64;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let target = Target::LinuxX64;
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let target = Target::LinuxAarch64;

    let src = "
MODULE NativeFact;
PROCEDURE Fact(n: INTEGER): INTEGER;
BEGIN
  IF n <= 1 THEN RETURN 1 END;
  RETURN n * Fact(n - 1)
END Fact;
BEGIN
  HALT(Fact(5))
END NativeFact.
";
    let prog = compile_with_options(src, CompileOptions::for_target(target))
        .unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let opts = NativeOptions::new().with_optimize().with_verify_ssa();
    let bytes = crate::c5::emit_native_with_options(&prog, target, opts)
        .unwrap_or_else(|e| panic!("emit failed: {e}"));

    let path = std::env::temp_dir().join(alloc::format!(
        "badc-m2-native-fact-{}.bin",
        std::process::id()
    ));
    {
        let mut f = std::fs::File::create(&path).expect("create temp binary");
        f.write_all(&bytes).expect("write temp binary");
    }
    let mut perms = std::fs::metadata(&path).expect("stat").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&path, perms).expect("chmod");

    let output = std::process::Command::new(&path).output();
    let _ = std::fs::remove_file(&path);
    let output = output.expect("execute emitted Modula-2 binary");
    assert_eq!(output.status.code(), Some(120));
}
