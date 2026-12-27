#[cfg(feature = "optimizer")]
use crate::{NativeOptions, jit_run_with_options};
use crate::{Vm, jit_run};

use super::*;

fn run_all_backends(source: &str, expected: i32) {
    let prog = compile(source).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    run_program(prog, expected);
}

/// [`run_all_backends`] for a program in `dialect`.
fn run_all_backends_in(dialect: Dialect, source: &str, expected: i32) {
    let opts = CompileOptions::default().with_dialect(dialect);
    let prog =
        compile_with_options(source, opts).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    run_program(prog, expected);
}

fn run_program(prog: Program, expected: i32) {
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

/// An operation on two complex literals is a complex literal, which each
/// complex type stores, as a real literal's sum is a real literal.
#[test]
fn complex_literal_operations_keep_the_literal_type() {
    let src = r#"
MODULE C;
CONST
  a = CMPLX(1.5, -2.0);
  s = a + a; d = a - a; m = a * a; q = a / a;
VAR sc: SHORTCOMPLEX; c: COMPLEX; lc: LONGCOMPLEX; r: REAL; ok: INTEGER;
BEGIN
  ok := 0;
  sc := s; IF (RE(sc) = 3.0) AND (IM(sc) = -4.0) THEN INC(ok) END;
  c := m; IF (RE(c) = -1.75) AND (IM(c) = -6.0) THEN INC(ok) END;
  lc := q; IF (RE(lc) = 1.0) AND (IM(lc) = 0.0) THEN INC(ok) END;
  c := d; IF (RE(c) = 0.0) AND (IM(c) = 0.0) THEN INC(ok) END;
  sc := a * a; IF RE(sc) = -1.75 THEN INC(ok) END;
  r := RE(a * a) + IM(a + a); IF r = -5.75 THEN INC(ok) END;
  HALT(ok)
END C.
"#;
    run_all_backends_in(Dialect::Iso, src, 6);
}

#[test]
fn exec_arithmetic_floor_div_mod_and_rem() {
    let src = "
MODULE Arith;
VAR
  a, b, q, m, r, sum: INTEGER;
  x, y: LONGINT;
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
  x := 7;
  y := -3;
  IF (x DIV y # -3) OR (x MOD y # -2) OR (x REM y # 1) THEN HALT(1) END;
  x := -6;
  IF (x DIV y # 2) OR (x MOD y # 0) OR (x REM y # 0) THEN HALT(2) END;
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
fn for_limit_is_evaluated_once_and_last_index_is_representable() {
    let src = "
MODULE Bounds;
VAR i, limit, calls, n: INTEGER; m: LONGINT; u: LONGCARD;
PROCEDURE Last(): INTEGER;
BEGIN INC(calls); RETURN limit END Last;
BEGIN
  limit := MAX(INTEGER);
  FOR i := MAX(INTEGER)-1 TO Last() DO
    limit := 0; INC(n);
    IF n > 2 THEN HALT(1) END
  END;
  IF (calls # 1) OR (i # MAX(INTEGER)) OR (n # 2) THEN HALT(2) END;
  FOR i := 7 TO 3 DO HALT(3) END;
  IF i # MAX(INTEGER) THEN HALT(4) END;
  FOR m := MAX(LONGINT)-1 TO MAX(LONGINT) DO
    INC(n); IF n > 4 THEN HALT(5) END
  END;
  FOR u := MAX(LONGCARD)-1 TO MAX(LONGCARD) DO
    INC(n); IF n > 6 THEN HALT(6) END
  END;
  IF (m # MAX(LONGINT)) OR (u # MAX(LONGCARD)) OR (n # 6) THEN HALT(7) END;
  HALT(0)
END Bounds.
";
    for checked in [false, true] {
        let opts = CompileOptions::default().with_runtime_checks(checked);
        run_program(compile_with_options(src, opts).unwrap(), 0);
    }
}

#[cfg(feature = "optimizer")]
#[test]
fn unchecked_for_with_unit_step_vectorizes_a_column_update() {
    let src = "
MODULE Columns;
VAR x, y: ARRAY [0..639] OF LONGREAL;
PROCEDURE Add(k: LONGREAL);
VAR i: INTEGER;
BEGIN
  FOR i := 1 TO 638 DO y[i] := y[i] + k*x[i] END
END Add;
BEGIN
  x[1] := 3.0; x[638] := 4.0; x[639] := 5.0;
  Add(2.0);
  IF (y[1] # 6.0) OR (y[638] # 8.0) OR (y[639] # 0.0) THEN HALT(1) END
END Columns.
";
    let opts = CompileOptions::default().with_runtime_checks(false);
    run_program(compile_with_options(src, opts).unwrap(), 0);
    for target in [
        #[cfg(badc_x86_64)]
        crate::badc_codegen::Target::LinuxX64,
        #[cfg(badc_aarch64)]
        crate::badc_codegen::Target::LinuxAarch64,
    ] {
        let opts = CompileOptions::for_target(target).with_runtime_checks(false);
        let prog = compile_with_options(src, opts).unwrap();
        let native = NativeOptions::new()
            .with_optimize()
            .with_dump_ssa()
            .with_inline_cap(0);
        let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || {
                crate::badc_codegen::lower_for(&prog, target, native)
                    .unwrap()
                    .ssa_dump
            },
        );
        assert!(
            dump.contains("VecBinop { op=Fadd, lane=F64"),
            "{target:?}: {dump}"
        );
    }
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
fn frame_reuse_keeps_captured_and_returned_values_live() {
    use crate::badc_codegen::ssa;
    let src = "
MODULE Frame;
TYPE Wide = RECORD x, y, z, w, u, v: INTEGER END;
PROCEDURE Make(n: INTEGER): Wide;
BEGIN RETURN Wide{n, 2, 3, 4, 5, 6} END Make;
PROCEDURE Chain(n: INTEGER): INTEGER;
VAR a, b, c, d, e: INTEGER;
BEGIN
  a := n + 1; b := a + 2; c := b + 3; d := c + 4; e := d + 5;
  RETURN e
END Chain;
PROCEDURE Outer(n: INTEGER): INTEGER;
VAR x, y: Wide;
  PROCEDURE Set(VAR dst: Wide);
  BEGIN dst := Make(n); INC(n) END Set;
BEGIN
  Set(x); Set(y);
  RETURN Chain(x.x) + y.x + x.v + n
END Outer;
BEGIN HALT(Outer(1)) END Frame.";
    run_all_backends(src, 16 + 2 + 6 + 3);
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
        let prog = compile_with_options(src, CompileOptions::for_target(target)).unwrap();
        let mut funcs = ssa::bodies::prebuilt(&prog).to_vec();
        let idx = funcs
            .iter()
            .position(|f| f.name.ends_with("Chain"))
            .expect("Chain");
        let before = funcs[idx].locals;
        ssa::slot_coalesce::run_with_parameters(
            &mut funcs,
            false,
            Default::default(),
            &prog.variables,
        );
        assert!(funcs[idx].locals < before, "{target:?}: {before} cells");
    }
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

/// Folded and run-time relations agree when the only differing bit is
/// in the first or last word, and when a later word disproves inclusion.
#[test]
fn set_comparisons_use_the_declared_range() {
    for high in [46, 146] {
        let source = format!(
            "MODULE Sets;
TYPE S = SET OF [17..{high}];
CONST
  A = S{{17}};
  B = S{{17, {high}}};
  C = S{{{high}}};
  proper = (A < B) AND (B > C) AND (A # C);
VAR a, b, c: S; first, last: INTEGER;
BEGIN
  first := 17; last := {high};
  a := S{{first}}; b := a; INCL(b, last);
  c := b; EXCL(c, first);
  IF (a # A) OR (b # B) OR (c # C) THEN HALT(1) END;
  IF NOT proper OR NOT ((a < b) AND (b > c) AND (a # c)) THEN HALT(2) END;
  IF (a < c) OR (c < a) OR (a > c) OR (c > a) THEN HALT(3) END;
  IF (b < B) OR (b > B) OR NOT ((b <= B) AND (b >= B)) THEN HALT(4) END;
  IF (b <= a) OR (c >= b) OR (a = c) THEN HALT(5) END;
  HALT(42)
END Sets."
        );
        run_all_backends(&source, 42);
    }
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

PROCEDURE ScaleF32(x, factor: SHORTREAL): SHORTREAL;
BEGIN
  RETURN (-x) * factor
END ScaleF32;

VAR
  fn: BinOp;
  n1, n2: Node;
  cur: NodePtr;
  d: LONGREAL;
  f: SHORTREAL;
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
  f := ABS(ScaleF32(VAL(SHORTREAL, 3), 2.5)); (* 7.5 *)
  IF (TRUNC(d) = 25) & (TRUNC(f * 2.0) = 15) THEN INC(score, 10) END;

  bits := SYSTEM.CAST(CARDINAL, VAL(SHORTREAL, 1.0));
  IF (bits = 3F800000H) & (SYSTEM.CAST(LONGCARD, FLOAT(1)) = 3FF0000000000000H)
     & (SYSTEM.TSIZE(REAL) = 8) THEN
    INC(score, 10)
  END;

  HALT(score)
END LowLevelAndFp.
";
    run_all_backends(src, 50);
}

/// Import a later sibling by name and by an unqualified export passed
/// through two nested modules. Each call runs the initializers in text order.
#[test]
fn local_modules_import_later_siblings_in_a_procedure() {
    let src = "MODULE Chain;
PROCEDURE Compute(seed: INTEGER): INTEGER;
  MODULE Writer;
    IMPORT value, seed, Step;
    FROM Step IMPORT one;
  BEGIN
    value := seed + Step.one + one
  END Writer;
  MODULE Bridge;
    EXPORT value;
    MODULE Source;
      EXPORT value;
      VAR value: INTEGER;
    BEGIN
      INC(value, 2)
    END Source;
  BEGIN
    value := value * 2
  END Bridge;
  MODULE Step;
    EXPORT QUALIFIED one;
    CONST one = 1;
  END Step;
BEGIN
  RETURN value
END Compute;
BEGIN
  HALT(Compute(6) + Compute(7))
END Chain.";
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
    }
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

    use crate::{OutputKind, Target};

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
        let bytes: Vec<u8> = crate::emit_native_with_options(&prog, target, opts)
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
        let bytes: Vec<u8> = crate::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit object for {target:?} failed: {e}"));
        assert!(!bytes.is_empty(), "empty object for {target:?}");
    }
}

/// A variable gm2's `<* bytealignment (n) *>` aligns, by its type, its own
/// pragma, or a field's, sits at a multiple of n in a section of at least
/// that alignment in each target's object.
#[cfg(all(
    feature = "linker",
    feature = "std",
    feature = "target-x86_64",
    feature = "target-aarch64",
    feature = "target-wasm"
))]
#[test]
fn byte_aligned_variables_keep_their_alignment_in_the_object() {
    use crate::{NativeMachine, OutputKind, Target, parse_native_object_for, parse_wasm_object};

    let src = "
MODULE G;
TYPE T = INTEGER <* bytealignment (1024) *>;
VAR
  c: CHAR;
  g: CHAR <* bytealignment (4096) *>;
  t: T;
  r: RECORD a: CHAR; b: CHAR <* bytealignment (512) *> END;
BEGIN
  c := g; t := 1; r.b := c
END G.
";
    let want = [("G__g", 4096), ("G__t", 1024), ("G__r", 512)];
    let (x64, a64) = (NativeMachine::X86_64, NativeMachine::Aarch64);
    let targets = [
        (Target::LinuxX64, Some(x64)),
        (Target::LinuxAarch64, Some(a64)),
        (Target::MacOSAarch64, Some(a64)),
        (Target::WindowsX64, Some(x64)),
        (Target::WindowsAarch64, Some(a64)),
        (Target::Wasm32Wasi, None),
        (Target::Wasm64Wasi, None),
    ];
    for (target, machine) in targets {
        let prog = compile_with_options(src, CompileOptions::for_target(target))
            .unwrap_or_else(|e| panic!("compile for {target:?} failed: {e:?}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        let bytes = crate::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("emit object for {target:?} failed: {e}"));
        for (name, align) in want {
            let (section_align, offset) = match machine {
                Some(m) => {
                    let obj = parse_native_object_for(&bytes, m).expect("parse object");
                    let sym = (obj.symbols.iter())
                        .find(|s| s.name.trim_start_matches('_') == name.trim_start_matches('_'))
                        .unwrap_or_else(|| panic!("{target:?}: no {name}"));
                    let sec = sym.input_section.expect("defined in a section") as usize;
                    (obj.sections[sec].align, sym.value)
                }
                None => {
                    let obj = parse_wasm_object(&bytes, "g.o").expect("parse object");
                    let sym = (obj.symbols.iter())
                        .find(|s| s.name == name)
                        .unwrap_or_else(|| panic!("{target:?}: no {name}"));
                    let seg = &obj.data_segments[sym.data_seg as usize];
                    (1 << seg.align_log2, u64::from(sym.data_off))
                }
            };
            assert!(
                section_align >= align,
                "{target:?} {name}: section {section_align}"
            );
            assert_eq!(offset % align, 0, "{target:?} {name}: offset {offset}");
        }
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

    use crate::badc_codegen::Target;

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
    let bytes = crate::emit_native_with_options(&prog, target, opts)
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

struct SharedBufHost {
    stdin: alloc::vec::Vec<u8>,
    pos: usize,
    stdout: alloc::rc::Rc<core::cell::RefCell<alloc::vec::Vec<u8>>>,
}

impl SharedBufHost {
    fn new(
        input: &str,
    ) -> (
        Self,
        alloc::rc::Rc<core::cell::RefCell<alloc::vec::Vec<u8>>>,
    ) {
        let out = alloc::rc::Rc::new(core::cell::RefCell::new(alloc::vec::Vec::new()));
        (
            Self {
                stdin: input.as_bytes().to_vec(),
                pos: 0,
                stdout: alloc::rc::Rc::clone(&out),
            },
            out,
        )
    }
}

/// The standard output a [`SharedBufHost`] took, with CR LF read as LF.
fn output_text(
    out: &alloc::rc::Rc<core::cell::RefCell<alloc::vec::Vec<u8>>>,
) -> alloc::string::String {
    let text = alloc::string::String::from_utf8(out.borrow().clone()).expect("utf8");
    text.replace("\r\n", "\n")
}

impl crate::badc_backend::Host for SharedBufHost {
    fn open(&mut self, _name: &str) -> i64 {
        -1
    }
    fn close(&mut self, _fd: i64) -> i64 {
        -1
    }
    fn read(&mut self, fd: i64, buf: &mut [u8]) -> i64 {
        if fd != 0 {
            return -1;
        }
        let avail = self.stdin.len().saturating_sub(self.pos);
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.stdin[self.pos..self.pos + n]);
        self.pos += n;
        n as i64
    }
    fn write(&mut self, fd: i64, buf: &[u8]) -> i64 {
        if fd == 1 {
            self.stdout.borrow_mut().extend_from_slice(buf);
            buf.len() as i64
        } else {
            -1
        }
    }
    fn getenv(&mut self, _name: &str) -> Option<alloc::string::String> {
        None
    }
    fn setenv(&mut self, _name: &str, _value: &str, _overwrite: crate::badc_backend::Overwrite) {}
    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }
    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }
    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }
    fn dlerror(&mut self) -> Option<alloc::string::String> {
        None
    }
}

#[test]
fn exec_storage_new_dispose_and_linked_list() {
    let src = "
MODULE HeapList;
FROM Storage IMPORT ALLOCATE, DEALLOCATE, Available;

TYPE
  NodePtr = POINTER TO Node;
  Node = RECORD
    val: INTEGER;
    next: NodePtr;
  END;

VAR
  head, cur, tmp: NodePtr;
  i, sum: INTEGER;
BEGIN
  head := NIL;
  IF ~Available(64) THEN HALT(1) END;
  FOR i := 1 TO 6 DO
    NEW(cur);
    cur^.val := i * 10;
    cur^.next := head;
    head := cur
  END;
  sum := 0;
  cur := head;
  WHILE cur # NIL DO
    sum := sum + cur^.val;
    tmp := cur^.next;
    DISPOSE(cur);
    IF cur # NIL THEN HALT(2) END;
    cur := tmp
  END;
  (* 10 + 20 + 30 + 40 + 50 + 60 = 210 *)
  HALT(sum)
END HeapList.
";
    let prog = compile(src).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let vm_res = Vm::new(prog.clone())
        .with_pointer_tracking()
        .run()
        .unwrap_or_else(|e| panic!("VM pointer-tracked failed: {e}"));
    assert_eq!(vm_res as i32, 210);
    run_all_backends(src, 210);

    // NEW/DISPOSE require ALLOCATE/DEALLOCATE in scope.
    let missing_alloc = "
MODULE NoAlloc;
TYPE P = POINTER TO INTEGER;
VAR p: P;
BEGIN NEW(p) END NoAlloc.
";
    assert!(compile(missing_alloc).is_err());

    let missing_dealloc = "
MODULE NoDealloc;
FROM Storage IMPORT ALLOCATE;
TYPE P = POINTER TO INTEGER;
VAR p: P;
BEGIN NEW(p); DISPOSE(p) END NoDealloc.
";
    assert!(compile(missing_dealloc).is_err());
}

#[test]
fn exec_inout_read_write_and_pim_dialect() {
    let src = "
MODULE IoTest;
FROM InOut IMPORT Done, termCH, Read, ReadString, ReadInt, ReadCard,
                  Write, WriteLn, WriteString, WriteInt, WriteCard, WriteOct, WriteHex;
CONST
  Banner = 'M2:';
VAR
  a, b: INTEGER;
  c: CARDINAL;
  s: ARRAY [0..15] OF CHAR;
  ch: CHAR;
BEGIN
  ReadInt(a);
  IF ~Done THEN HALT(1) END;
  ReadInt(b);
  IF ~Done THEN HALT(2) END;
  ReadCard(c);
  IF ~Done THEN HALT(3) END;
  ReadString(s);
  IF ~Done THEN HALT(4) END;
  Read(ch);
  IF ~Done THEN HALT(5) END;

  WriteString(Banner);
  WriteInt(a, 1);
  Write(',');
  WriteInt(b, 5);
  Write(',');
  WriteCard(c, 1);
  Write(',');
  WriteOct(64, 1);
  Write(',');
  WriteHex(255, 4);
  Write(',');
  WriteString(s);
  Write(':');
  Write(ch);
  WriteLn
END IoTest.
";
    let opts = CompileOptions::default().with_dialect(Dialect::Pim);
    let prog = compile_with_options(src, opts).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let (host, shared_out) = SharedBufHost::new("  -2147483648  -42  4294967295  Hello Z");
    let res = Vm::with_host(prog, host).run().expect("VM run");
    assert_eq!(res, 0);
    let text = output_text(&shared_out);
    assert_eq!(text, "M2:-2147483648,  -42,4294967295,100,  FF,Hello:Z\n");
}

#[test]
fn exec_iso_stextio_swholeio_and_sioresult() {
    let src = "
MODULE IsoIo;
IMPORT STextIO, SWholeIO, SIOResult;
FROM IOConsts IMPORT ReadResults;

VAR
  n: INTEGER;
  c: CARDINAL;
  tok, line: ARRAY [0..31] OF CHAR;
  ch: CHAR;
BEGIN
  SWholeIO.ReadInt(n);
  IF SIOResult.ReadResult() # allRight THEN HALT(1) END;
  SWholeIO.ReadCard(c);
  IF SIOResult.ReadResult() # allRight THEN HALT(2) END;
  STextIO.SkipLine;
  IF SIOResult.ReadResult() # allRight THEN HALT(3) END;

  STextIO.ReadToken(tok);
  IF SIOResult.ReadResult() # allRight THEN HALT(4) END;
  STextIO.ReadChar(ch);
  IF (SIOResult.ReadResult() # allRight) OR (ch # ' ') THEN HALT(5) END;
  STextIO.ReadRestLine(line);
  IF SIOResult.ReadResult() # allRight THEN HALT(6) END;
  (* EOL is still pending until SkipLine. *)
  STextIO.ReadChar(ch);
  IF SIOResult.ReadResult() # endOfLine THEN HALT(7) END;
  STextIO.SkipLine;

  (* Overflow -> outOfRange, then skip line and hit EOF -> endOfInput. *)
  SWholeIO.ReadInt(n);
  IF SIOResult.ReadResult() # outOfRange THEN HALT(8) END;
  STextIO.SkipLine;
  SWholeIO.ReadInt(n);
  IF SIOResult.ReadResult() # endOfInput THEN HALT(9) END;

  STextIO.WriteString(tok);
  STextIO.WriteChar('=');
  STextIO.WriteString(line);
  STextIO.WriteChar(':');
  SWholeIO.WriteCard(c, 1);
  STextIO.WriteLn
END IsoIo.
";
    let prog = compile(src).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let (host, shared_out) = SharedBufHost::new(" -17 9001\n  key rest of line\n999999999999\n");
    let res = Vm::with_host(prog, host).run().expect("VM run");
    assert_eq!(res, 0);
    let text = output_text(&shared_out);
    assert_eq!(text, "key=rest of line:9001\n");
}

#[test]
fn exec_strings_module_and_halt_from_helper_proc() {
    let src = "
MODULE StringsAndHalt;
IMPORT Strings;
FROM Strings IMPORT CompareResults;

PROCEDURE AbortWith(code: INTEGER);
BEGIN
  HALT(code)
END AbortWith;

VAR
  a, b, sub: ARRAY [0..31] OF CHAR;
  found: BOOLEAN;
  pos: CARDINAL;
  score: INTEGER;
BEGIN
  score := 0;
  Strings.Assign('hello', a);
  Strings.Concat(a, ' world', b);
  IF Strings.Equal(b, 'hello world') THEN INC(score, 10) END;
  Strings.Extract(b, 6, 5, sub);
  IF Strings.Equal(sub, 'world') THEN INC(score, 10) END;
  Strings.Insert('modula2 ', 6, b);
  IF Strings.Equal(b, 'hello modula2 world') THEN INC(score, 10) END;
  Strings.Delete(b, 6, 8);
  IF Strings.Equal(b, 'hello world') THEN INC(score, 10) END;
  Strings.FindNext('wor', b, 0, found, pos);
  IF found & (pos = 6) THEN INC(score, 10) END;
  Strings.Capitalize(sub);
  IF Strings.Equal(sub, 'WORLD') & (Strings.Compare('abc', 'abd') = less) THEN
    INC(score, 10)
  END;
  AbortWith(score)
END StringsAndHalt.
";
    run_all_backends(src, 60);
}

/// The standalone GNU run/pass copies have stale expectations. Account for
/// leading comments in __LINE__ and reindex an open array from zero.
#[test]
fn gm2_source_lines_and_rebased_open_array_bounds() {
    let source = format!(
        "{}MODULE Positions;
TYPE Values = ARRAY [1..20] OF INTEGER;
VAR data: Values;
PROCEDURE Check(a: ARRAY OF INTEGER);
BEGIN
  IF (HIGH(a) # 19) OR (a[0] # 5) OR (a[19] # 9) THEN HALT(1) END
END Check;
BEGIN
  IF __LINE__ # 27 THEN HALT(2) END;
  data[1] := 5; data[20] := 9;
  Check(data)
END Positions.",
        "(* header *)\n".repeat(18)
    );
    run_all_backends_in(Dialect::Gm2Pim, &source, 0);
}

#[test]
fn gm2_constant_square_roots_use_the_bundled_procedure() {
    let src = r#"
MODULE Roots;
FROM RealMath IMPORT sqrt;
IMPORT LongMath;
CONST root = sqrt(2.0);
      exact = LongMath.sqrt(9.0);
VAR x: REAL;
BEGIN
  x := 2.0;
  IF (sqrt(x) # root) OR (root < 1.41) OR (root > 1.42) OR (exact # 3.0) THEN HALT(1) END
END Roots.
"#;
    for d in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        run_all_backends_in(d, src, 0);
        let opts = CompileOptions::default().with_dialect(d);
        let local = "MODULE User; PROCEDURE sqrt(x: REAL): REAL; BEGIN RETURN x END sqrt;
             CONST y = sqrt(4.0); END User.";
        let errors = compile_with_options(local, opts.clone()).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("compile-time constant")),
            "{errors:?}"
        );
        let def = "DEFINITION MODULE RealMath; PROCEDURE sqrt(x: REAL): REAL; END RealMath.";
        let imp = "IMPLEMENTATION MODULE RealMath; PROCEDURE sqrt(x: REAL): REAL;
                   BEGIN RETURN x END sqrt; END RealMath.";
        let main = "MODULE User; FROM RealMath IMPORT sqrt; CONST y = sqrt(4.0); END User.";
        let errors = compile_modules(&[def], &[imp], main, opts).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("compile-time constant")),
            "{errors:?}"
        );
    }
    for d in [Dialect::Iso, Dialect::Pim] {
        let errors =
            compile_with_options(src, CompileOptions::default().with_dialect(d)).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("compile-time constant")),
            "{errors:?}"
        );
    }
    let complex = "MODULE Sample; FROM RealMath IMPORT sqrt;
        CONST z = CMPLX(0.0, 1.0 / sqrt(2.0));
        BEGIN IF (IM(z) < 0.707) OR (IM(z) > 0.708) THEN HALT(1) END END Sample.";
    run_all_backends_in(Dialect::Gm2Iso, complex, 0);
}

/// The full CARDINAL domain needs a 33-bit count. The type itself is
/// cheap to declare and query. Use a smaller set to exercise actual bits.
#[test]
fn gm2_sets_cover_the_cardinal_domain() {
    let src = r#"
MODULE Wider;
FROM SYSTEM IMPORT TSIZE, TBITSIZE, ROTATE, SHIFT;
TYPE Every = SET OF CARDINAL;
     Wide = SET OF [0..100000];
CONST Last = Wide{100000};
      First = ROTATE(Last, 1);
VAR x: Wide;
BEGIN
  IF TSIZE(Every) # 536870912 THEN HALT(1) END;
  IF TBITSIZE(Every) # 4294967296 THEN HALT(2) END;
  IF TSIZE(Wide) # 12504 THEN HALT(3) END;
  x := First;
  IF NOT (0 IN x) THEN HALT(4) END;
  x := SHIFT(x, 100000);
  IF x # Last THEN HALT(5) END;
  x := ROTATE(x, 1);
  IF x # First THEN HALT(6) END
END Wider.
"#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 0);
        for (invalid, message) in [
            ("TYPE S = SET OF LONGCARD;", "4294967296-element limit"),
            (
                "TYPE S = SET OF CARDINAL; CONST X = S{};",
                "constant set exceeds",
            ),
            (
                "TYPE S = SET OF CARDINAL; R = RECORD x: S END; CONST X = R{S{}};",
                "constant set exceeds",
            ),
        ] {
            let src = format!("MODULE Bad; {invalid} END Bad.");
            let errors =
                compile_with_options(&src, CompileOptions::default().with_dialect(dialect))
                    .expect_err(invalid);
            assert!(errors[0].message.contains(message), "{errors:?}");
        }
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let errors = compile_with_options(
            "MODULE Bad; TYPE S = SET OF [0..65536]; END Bad.",
            CompileOptions::default().with_dialect(dialect),
        )
        .unwrap_err();
        assert!(
            errors[0].message.contains("65536-element limit"),
            "{errors:?}"
        );
    }
}

/// Like GNU's iso/run/pass/testsystem, but stop at the end of the set
/// when searching for a member after the last one.
#[test]
fn gm2_wide_set_scans_stop_at_the_upper_bound() {
    let src = r#"
MODULE Scan;
FROM SYSTEM IMPORT SHIFT, ROTATE;
TYPE Members = SET OF [0..1023];
VAR s, shifted: Members;
PROCEDURE Next(start: CARDINAL; VAR m: Members): CARDINAL;
BEGIN
  WHILE (start < 1024) AND NOT (start IN m) DO INC(start) END;
  RETURN start
END Next;
BEGIN
  s := Members{0, 63..65, 129};
  IF (Next(1, s) # 63) OR (Next(130, s) # 1024) THEN HALT(1) END;
  shifted := SHIFT(s, -1);
  IF shifted # Members{62..64, 128} THEN HALT(2) END;
  shifted := ROTATE(s, -1);
  IF (Next(129, shifted) # 1023) OR (Next(1024, shifted) # 1024) THEN HALT(3) END;
  IF ROTATE(shifted, 1) # s THEN HALT(4) END
END Scan.
"#;
    run_all_backends_in(Dialect::Gm2Iso, src, 0);
}

#[test]
fn exec_wide_sets_char_set_and_complex_longcomplex() {
    let src = "
MODULE WideSetAndComplex;
TYPE
  CharSet = SET OF CHAR;

CONST
  Vowels = CharSet{'a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U'};
  UnitI = CMPLX(LONGCOMPLEX, 0.0, 1.0);
  ThreeFour = CMPLX(COMPLEX, 3.0, 4.0);

PROCEDURE CountIn(s: ARRAY OF CHAR; cs: CharSet): INTEGER;
  VAR i: CARDINAL; n: INTEGER;
BEGIN
  n := 0;
  FOR i := 0 TO HIGH(s) DO
    IF s[i] = 0C THEN RETURN n END;
    IF s[i] IN cs THEN INC(n) END
  END;
  RETURN n
END CountIn;

PROCEDURE MulC(a, b: LONGCOMPLEX): LONGCOMPLEX;
BEGIN
  RETURN a * b
END MulC;

VAR
  letters, digits, alnum, diff: CharSet;
  z1, z2, z3: LONGCOMPLEX;
  c1, c2: COMPLEX;
  score: INTEGER;
BEGIN
  score := 0;
  letters := CharSet{'a'..'z', 'A'..'Z'};
  digits := CharSet{'0'..'9'};
  alnum := letters + digits;
  IF (SIZE(CharSet) = 32) & ('m' IN letters) & ('7' IN alnum) & ~('!' IN alnum) THEN
    INC(score, 10)
  END;
  INCL(alnum, '_');
  EXCL(alnum, '0');
  IF ('_' IN alnum) & ~('0' IN alnum) & (Vowels <= letters) & (letters >= Vowels) THEN
    INC(score, 10)
  END;
  diff := alnum - letters;
  IF ('9' IN diff) & ('_' IN diff) & ~('a' IN diff) & (diff # digits) THEN
    INC(score, 10)
  END;
  IF CountIn('Modula-2 ISO', Vowels) = 5 THEN
    INC(score, 10)
  END;

  (* LONGCOMPLEX: (3 + 4i) * i = (-4 + 3i), |3 + 4i| = 5 *)
  z1 := CMPLX(LONGCOMPLEX, 3.0, 4.0);
  z2 := MulC(z1, UnitI);
  z3 := (-z2) / UnitI; (* -( -4 + 3i ) / i = (4 - 3i) / i = -3 - 4i *)
  IF (TRUNC(RE(z2)) = -4) & (TRUNC(IM(z2)) = 3) & (TRUNC(ABS(z1)) = 5)
     & (TRUNC(RE(z3)) = -3) & (TRUNC(IM(z3)) = -4) THEN
    INC(score, 10)
  END;

  (* COMPLEX (f32 pair) *)
  c1 := ThreeFour;
  c2 := c1 + CMPLX(COMPLEX, 1.0, -4.0); (* 4 + 0i *)
  IF (c1 = ThreeFour) & (c1 # c2) & (TRUNC(RE(c2)) = 4) & (TRUNC(ABS(c1)) = 5) THEN
    INC(score, 10)
  END;

  HALT(score)
END WideSetAndComplex.
";
    run_all_backends(src, 60);
}

#[test]
fn exec_exceptions_except_retry_and_propagation() {
    let src = "
MODULE ExcDemo;
IMPORT EXCEPTIONS, M2EXCEPTION, Strings;
FROM M2EXCEPTION IMPORT M2Exceptions;

VAR
  mySrc, otherSrc: EXCEPTIONS.ExceptionSource;
  attempts, score: INTEGER;
  msgBuf: ARRAY [0..63] OF CHAR;

PROCEDURE DeepRaise(code: CARDINAL);
BEGIN
  EXCEPTIONS.RAISE(mySrc, code, 'boom from deep')
END DeepRaise;

PROCEDURE MidForward(code: CARDINAL);
BEGIN
  DeepRaise(code)
EXCEPT
  IF EXCEPTIONS.IsCurrentSource(mySrc) & (EXCEPTIONS.CurrentNumber(mySrc) = 99) THEN
    RETURN
  END
  (* Fall off EXCEPT to re-propagate to caller. *)
END MidForward;

PROCEDURE CatchAndReturn(code: CARDINAL): CARDINAL;
BEGIN
  MidForward(code);
  RETURN 0
EXCEPT
  IF EXCEPTIONS.IsCurrentSource(mySrc) THEN
    EXCEPTIONS.GetMessage(msgBuf);
    RETURN EXCEPTIONS.CurrentNumber(mySrc)
  END
END CatchAndReturn;

PROCEDURE RetryUntilThree(): INTEGER;
BEGIN
  INC(attempts);
  IF attempts < 3 THEN
    EXCEPTIONS.RAISE(mySrc, 7, 'try again')
  END;
  RETURN attempts * 10
EXCEPT
  IF EXCEPTIONS.IsCurrentSource(mySrc) & (EXCEPTIONS.CurrentNumber(mySrc) = 7) THEN
    RETRY
  END
END RetryUntilThree;

PROCEDURE WrongSourceTest(): INTEGER;
  VAR n: CARDINAL;
BEGIN
  DeepRaise(12);
  RETURN 0
EXCEPT
  (* Querying CurrentNumber with the wrong source raises M2EXCEPTION.exException. *)
  n := EXCEPTIONS.CurrentNumber(otherSrc);
  RETURN VAL(INTEGER, n)
END WrongSourceTest;

PROCEDURE CatchWrongSource(): INTEGER;
BEGIN
  RETURN WrongSourceTest()
EXCEPT
  IF M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = exException) THEN
    RETURN 1
  END;
  RETURN 0
END CatchWrongSource;

BEGIN
  score := 0;
  EXCEPTIONS.AllocateSource(mySrc);
  EXCEPTIONS.AllocateSource(otherSrc);
  IF EXCEPTIONS.IsExceptionalExecution() THEN HALT(1) END;

  (* Swallowed inside MidForward (code 99). *)
  IF (CatchAndReturn(99) = 0) & ~EXCEPTIONS.IsExceptionalExecution() THEN
    INC(score, 10)
  END;

  (* Propagated through MidForward to CatchAndReturn (code 42). *)
  IF (CatchAndReturn(42) = 42) & ~EXCEPTIONS.IsExceptionalExecution()
     & Strings.Equal(msgBuf, 'boom from deep') THEN
    INC(score, 10)
  END;

  (* RETRY succeeds on the 3rd attempt. *)
  attempts := 0;
  IF (RetryUntilThree() = 30) & (attempts = 3) & ~EXCEPTIONS.IsExceptionalExecution() THEN
    INC(score, 10)
  END;

  (* Raising inside EXCEPT unwinds to caller. *)
  IF (CatchWrongSource() = 1) & ~EXCEPTIONS.IsExceptionalExecution() THEN
    INC(score, 10)
  END;

  HALT(score)
END ExcDemo.
";
    run_all_backends(src, 40);

    // RETRY outside EXCEPT must be rejected by sema.
    let bad_retry = "
MODULE BadRetry;
BEGIN
  RETRY
END BadRetry.
";
    assert!(compile(bad_retry).is_err());
}

#[test]
fn exec_runtime_checks_and_m2exception() {
    let src = "
MODULE ChecksDemo;
IMPORT M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;

TYPE
  Small = [10..20];
  IntPtr = POINTER TO INTEGER;

PROCEDURE CheckFixedIndex(i: INTEGER): BOOLEAN;
  VAR a: ARRAY [0..3] OF INTEGER;
BEGIN
  a[i] := 1;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = indexException)
END CheckFixedIndex;

PROCEDURE TouchOpen(VAR a: ARRAY OF INTEGER; i: INTEGER);
BEGIN
  a[i] := 7
END TouchOpen;

PROCEDURE CheckOpenIndex(i: INTEGER): BOOLEAN;
  VAR a: ARRAY [0..2] OF INTEGER;
BEGIN
  TouchOpen(a, i);
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = indexException)
END CheckOpenIndex;

PROCEDURE CheckSubrange(v: INTEGER): BOOLEAN;
  VAR s: Small;
BEGIN
  s := v;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = rangeException)
END CheckSubrange;

PROCEDURE CheckNilDeref(): BOOLEAN;
  VAR p: IntPtr; x: INTEGER;
BEGIN
  p := NIL;
  x := p^;
  RETURN x = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = invalidLocation)
END CheckNilDeref;

PROCEDURE CheckDivZero(d: INTEGER): BOOLEAN;
  VAR q: INTEGER;
BEGIN
  q := 100 DIV d;
  RETURN q = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeDivException)
END CheckDivZero;

PROCEDURE CheckCaseMiss(x: INTEGER): BOOLEAN;
BEGIN
  CASE x OF
    1: RETURN FALSE
  | 2: RETURN FALSE
  END;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = caseSelectException)
END CheckCaseMiss;

PROCEDURE MissingReturn(flag: BOOLEAN): INTEGER;
BEGIN
  IF flag THEN RETURN 1 END
END MissingReturn;

PROCEDURE CheckFunctionFalloff(): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := MissingReturn(FALSE);
  RETURN r = 99
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = functionException)
END CheckFunctionFalloff;

VAR
  score: INTEGER;
BEGIN
  score := 0;
  IF CheckFixedIndex(4) & CheckFixedIndex(-1) THEN INC(score, 10) END;
  IF CheckOpenIndex(3) THEN INC(score, 10) END;
  IF CheckSubrange(9) & CheckSubrange(21) THEN INC(score, 10) END;
  IF CheckNilDeref() THEN INC(score, 10) END;
  IF CheckDivZero(0) THEN INC(score, 10) END;
  IF CheckCaseMiss(99) THEN INC(score, 10) END;
  IF CheckFunctionFalloff() THEN INC(score, 10) END;
  HALT(score)
END ChecksDemo.
";
    run_all_backends(src, 70);

    // Uncaught runtime trap exits with status 1 and runs FINALLY.
    let uncaught_src = "
MODULE UncaughtTrap;
IMPORT STextIO;
PROCEDURE Bad(d: INTEGER): INTEGER;
BEGIN
  RETURN 10 DIV d
END Bad;
BEGIN
  IF Bad(0) = 0 THEN END
FINALLY
  STextIO.WriteString('FIN')
END UncaughtTrap.
";
    let prog = compile(uncaught_src).expect("compile uncaught");
    let (host, out) = SharedBufHost::new("");
    let res = Vm::with_host(prog, host).run().expect("VM run");
    assert_eq!(res as i32, 1);
    assert_eq!(output_text(&out), "FIN");

    // Disabling runtime checks skips subrange/CASE traps.
    let no_checks_src = "
MODULE NoChecks;
TYPE Small = [10..20];
VAR s: Small; x: INTEGER;
BEGIN
  x := 99;
  s := x;
  CASE x OF
    1: HALT(2)
  END;
  HALT(42)
END NoChecks.
";
    let prog = compile_with_options(
        no_checks_src,
        CompileOptions::default().with_runtime_checks(false),
    )
    .expect("compile no_checks");
    assert_eq!(Vm::new(prog).run().expect("VM run") as i32, 42);
}

#[test]
fn exec_math_longmath_realmath_and_mathlib0() {
    let src = "
MODULE MathDemo;
IMPORT LongMath, RealMath, MathLib0;

PROCEDURE Near(a, b, tol: LONGREAL): BOOLEAN;
BEGIN
  RETURN ABS(a - b) <= tol
END Near;

PROCEDURE NearF(a, b, tol: REAL): BOOLEAN;
BEGIN
  RETURN ABS(a - b) <= tol
END NearF;

VAR
  x, y, s, c: LONGREAL;
  r: REAL;
  score: INTEGER;
BEGIN
  score := 0;

  (* LongMath sqrt, exp, ln, power *)
  IF Near(LongMath.sqrt(2.0), 1.4142135623730951, 1.0E-14)
     & Near(LongMath.exp(1.0), LongMath.exp1, 1.0E-14)
     & Near(LongMath.ln(LongMath.exp1), 1.0, 1.0E-14)
     & Near(LongMath.exp(LongMath.ln(12345.6789)), 12345.6789, 1.0E-10)
     & Near(LongMath.ln(LongMath.exp(-50.5)), -50.5, 1.0E-12)
     & Near(LongMath.ln(1.0E100), 100.0 * LongMath.ln(10.0), 1.0E-11)
     & Near(LongMath.power(2.0, 10.0), 1024.0, 1.0E-11)
     & Near(LongMath.power(-2.0, 3.0), -8.0, 1.0E-12) THEN
    INC(score, 1)
  END;

  (* LongMath trig and inverse trig *)
  s := LongMath.sin(LongMath.pi / 6.0);
  c := LongMath.cos(LongMath.pi / 3.0);
  x := LongMath.sin(100.0);
  y := LongMath.cos(100.0);
  IF Near(s, 0.5, 1.0E-14)
     & Near(c, 0.5, 1.0E-14)
     & Near(LongMath.tan(LongMath.pi / 4.0), 1.0, 1.0E-14)
     & Near(x * x + y * y, 1.0, 1.0E-14)
     & Near(4.0 * LongMath.arctan(1.0), LongMath.pi, 1.0E-14)
     & Near(LongMath.arctan(10.0) + LongMath.arctan(0.1), LongMath.pi * 0.5, 1.0E-14)
     & Near(LongMath.arcsin(0.5), LongMath.pi / 6.0, 1.0E-14)
     & Near(LongMath.arccos(0.5), LongMath.pi / 3.0, 1.0E-14)
     & Near(LongMath.arccos(0.9999), LongMath.sqrt(2.0 * 0.0001), 1.0E-5) THEN
    INC(score, 2)
  END;

  (* LongMath.round *)
  IF (LongMath.round(2.6) = 3) & (LongMath.round(-2.6) = -3) & (LongMath.round(2.4) = 2) THEN
    INC(score, 4)
  END;

  (* RealMath (f32) *)
  r := RealMath.sqrt(9.0);
  IF ~NearF(r, 3.0, 1.0E-6) THEN HALT(101) END;
  IF ~NearF(RealMath.sin(RealMath.pi / 2.0), 1.0, 1.0E-6) THEN HALT(102) END;
  IF ~NearF(RealMath.cos(0.0), 1.0, 1.0E-6) THEN HALT(103) END;
  IF ~NearF(RealMath.exp(RealMath.ln(7.5)), 7.5, 1.0E-5) THEN HALT(104) END;
  IF ~NearF(RealMath.power(3.0, 4.0), 81.0, 1.0E-4) THEN HALT(105) END;
  IF RealMath.round(-4.7) # -5 THEN HALT(106) END;
  INC(score, 8);

  (* PIM MathLib0 *)
  IF ~NearF(MathLib0.sqrt(16.0), 4.0, 1.0E-6) THEN HALT(107) END;
  IF ~NearF(MathLib0.real(-7), -7.0, 1.0E-6) THEN HALT(108) END;
  IF MathLib0.entier(2.9) # 2 THEN HALT(109) END;
  IF MathLib0.entier(-1.2) # -2 THEN HALT(110) END;
  IF MathLib0.entier(-2.0) # -2 THEN HALT(111) END;
  IF ~NearF(MathLib0.arctan(1.0) * 4.0, 3.1415926, 1.0E-5) THEN HALT(112) END;
  IF ~NearF(MathLib0.tan(MathLib0.pi / 4.0), 1.0, 1.0E-6) THEN HALT(113) END;
  IF ~NearF(MathLib0.exp1, MathLib0.exp(1.0), 1.0E-6) THEN HALT(114) END;
  INC(score, 16);

  HALT(score)
END MathDemo.
";
    run_all_backends(src, 31);
}

#[test]
fn exec_real_io_slongio_srealio_and_realinout() {
    let src = "
MODULE RealIoDemo;
IMPORT SLongIO, SRealIO, STextIO, SIOResult;
FROM IOConsts IMPORT ReadResults;

VAR
  a, b: LONGREAL;
  f: REAL;
BEGIN
  SLongIO.ReadReal(a);
  IF SIOResult.ReadResult() # allRight THEN HALT(1) END;
  SLongIO.ReadReal(b);
  IF SIOResult.ReadResult() # allRight THEN HALT(2) END;
  SRealIO.ReadReal(f);
  IF SIOResult.ReadResult() # allRight THEN HALT(3) END;
  STextIO.SkipLine;

  SLongIO.ReadReal(b);
  IF SIOResult.ReadResult() # wrongFormat THEN HALT(4) END;
  STextIO.SkipLine;
  SLongIO.ReadReal(b);
  IF SIOResult.ReadResult() # endOfInput THEN HALT(5) END;

  SLongIO.WriteFixed(a, 2, 1);
  STextIO.WriteChar(',');
  SLongIO.WriteFloat(a, 4, 1);
  STextIO.WriteChar(',');
  SLongIO.WriteEng(12345.0, 5, 1);
  STextIO.WriteChar(',');
  SLongIO.WriteFixed(0.0099, 2, 1);
  STextIO.WriteChar(',');
  SRealIO.WriteFixed(f, 1, 6);
  STextIO.WriteLn
END RealIoDemo.
";
    let prog = compile(src).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let (host, out) = SharedBufHost::new("  -3.14159  2.5E+02  42.5\nabc\n");
    let res = Vm::with_host(prog, host).run().expect("VM run");
    assert_eq!(res, 0);
    let text = output_text(&out);
    assert_eq!(text, "-3.14,-3.142E+00,12.345E+03,0.01,  42.5\n");

    let pim_src = "
MODULE PimRealIo;
IMPORT RealInOut, InOut;
VAR x: REAL;
BEGIN
  RealInOut.ReadReal(x);
  IF ~RealInOut.Done THEN HALT(1) END;
  RealInOut.WriteFixPt(x * 2.0, 7, 2);
  InOut.WriteLn
END PimRealIo.
";
    let prog = compile_with_options(
        pim_src,
        CompileOptions::default().with_dialect(Dialect::Pim),
    )
    .unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let (host, out) = SharedBufHost::new("  12.25\n");
    let res = Vm::with_host(prog, host).run().expect("VM run");
    assert_eq!(res, 0);
    let text = output_text(&out);
    assert_eq!(text, "  24.50\n");
}

#[cfg(feature = "std")]
#[test]
fn exec_streamfile_textio_wholeio_rawio_and_stdchans() {
    let dir = std::env::temp_dir().join(format!("badc_m2_fileio_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let txt_path = dir.join("sample.txt");
    let bin_path = dir.join("sample.bin");
    let missing_path = dir.join("does_not_exist.txt");
    let txt_s = txt_path.to_str().unwrap().replace('\\', "/");
    let bin_s = bin_path.to_str().unwrap().replace('\\', "/");
    let mis_s = missing_path.to_str().unwrap().replace('\\', "/");

    let src = alloc::format!(
        "
MODULE FileIoDemo;
IMPORT IOChan, StreamFile, TextIO, WholeIO, RawIO, StdChans, Strings;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT OpenResults;

TYPE
  Header = RECORD
    magic: INTEGER;
    count: CARDINAL;
  END;

VAR
  cid: IOChan.ChanId;
  res: OpenResults;
  tok, rest: ARRAY [0..63] OF CHAR;
  iv: INTEGER;
  cv: CARDINAL;
  hw, hr: Header;
  aw, ar: ARRAY [0..3] OF INTEGER;
  score: INTEGER;
BEGIN
  score := 0;

  (* Opening non-existent file for read -> noSuchFile *)
  StreamFile.Open(cid, '{mis_s}', StreamFile.read, res);
  IF (res = noSuchFile) & ~StreamFile.IsStreamFile(cid) THEN INC(score, 10) END;

  (* Create text file, write tokens and integers, close *)
  StreamFile.Open(cid, '{txt_s}', StreamFile.write + StreamFile.old + StreamFile.text, res);
  IF (res # opened) OR ~StreamFile.IsStreamFile(cid) THEN HALT(1) END;
  TextIO.WriteString(cid, 'alpha ');
  WholeIO.WriteInt(cid, -1234, 1);
  TextIO.WriteChar(cid, ' ');
  WholeIO.WriteCard(cid, 5678, 1);
  TextIO.WriteLn(cid);
  TextIO.WriteString(cid, 'second line');
  TextIO.WriteLn(cid);
  IOChan.Flush(cid);
  StreamFile.Close(cid);

  (* write without old on existing file -> fileExists *)
  StreamFile.Open(cid, '{txt_s}', StreamFile.write, res);
  IF res = fileExists THEN INC(score, 10) END;

  (* Read text file back *)
  StreamFile.Open(cid, '{txt_s}', StreamFile.read + StreamFile.text, res);
  IF res # opened THEN HALT(2) END;
  TextIO.ReadToken(cid, tok);
  WholeIO.ReadInt(cid, iv);
  WholeIO.ReadCard(cid, cv);
  TextIO.SkipLine(cid);
  TextIO.ReadRestLine(cid, rest);
  IF Strings.Equal(tok, 'alpha') & (iv = -1234) & (cv = 5678)
     & Strings.Equal(rest, 'second line') & (IOChan.ReadResult(cid) = allRight) THEN
    INC(score, 10)
  END;
  TextIO.SkipLine(cid);
  TextIO.ReadToken(cid, tok);
  IF IOChan.ReadResult(cid) = endOfInput THEN INC(score, 10) END;
  StreamFile.Close(cid);

  (* Raw binary write & read of a RECORD and an ARRAY OF INTEGER *)
  hw.magic := 13579;
  hw.count := 4;
  aw[0] := 11; aw[1] := -22; aw[2] := 33; aw[3] := -44;
  StreamFile.Open(cid, '{bin_s}', StreamFile.write + StreamFile.old + StreamFile.raw, res);
  IF res # opened THEN HALT(3) END;
  RawIO.Write(cid, hw);
  RawIO.Write(cid, aw);
  StreamFile.Close(cid);

  StreamFile.Open(cid, '{bin_s}', StreamFile.read + StreamFile.raw, res);
  IF res # opened THEN HALT(4) END;
  RawIO.Read(cid, hr);
  RawIO.Read(cid, ar);
  StreamFile.Close(cid);
  IF (hr.magic = 13579) & (hr.count = 4)
     & (ar[0] = 11) & (ar[1] = -22) & (ar[2] = 33) & (ar[3] = -44) THEN
    INC(score, 10)
  END;

  (* StdChans.OutChan works with TextIO *)
  IF StdChans.OutChan() # IOChan.InvalidChan() THEN
    INC(score, 10)
  END;

  HALT(score)
END FileIoDemo.
"
    );
    let prog = compile(&src).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let vm_res = Vm::new(prog.clone()).run().expect("VM run");
    assert_eq!(vm_res as i32, 60);

    let jit_o0 = jit_run(&prog, &[]).expect("JIT -O0 run");
    assert_eq!(jit_o0, 60);

    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O run");
        assert_eq!(jit_opt, 60);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exec_program_args_iso_and_helpers() {
    let src = "
MODULE ArgsDemo;
IMPORT ProgramArgs, TextIO, WholeIO, Strings;

VAR
  a0, a1, a3, tok: ARRAY [0..63] OF CHAR;
  n: INTEGER;
  score: INTEGER;
BEGIN
  score := 0;
  IF ProgramArgs.ArgCount() = 4 THEN INC(score, 10) END;
  IF (ProgramArgs.GetArg(0, a0) = 4) & Strings.Equal(a0, 'prog') THEN INC(score, 10) END;
  IF (ProgramArgs.GetArg(1, a1) = 5) & Strings.Equal(a1, 'hello') THEN INC(score, 10) END;

  (* ISO ProgramArgs channel iteration over argv[1..] *)
  IF ProgramArgs.IsArgPresent() THEN
    TextIO.ReadToken(ProgramArgs.ArgChan(), tok);
    IF Strings.Equal(tok, 'hello') THEN INC(score, 10) END
  END;
  ProgramArgs.NextArg;
  IF ProgramArgs.IsArgPresent() THEN
    WholeIO.ReadInt(ProgramArgs.ArgChan(), n);
    IF n = -42 THEN INC(score, 10) END
  END;
  ProgramArgs.NextArg;
  IF ProgramArgs.IsArgPresent() THEN
    TextIO.ReadRestLine(ProgramArgs.ArgChan(), a3);
    IF Strings.Equal(a3, 'world') THEN INC(score, 10) END
  END;
  ProgramArgs.NextArg;
  IF ~ProgramArgs.IsArgPresent() THEN INC(score, 10) END;

  HALT(score)
END ArgsDemo.
";
    let prog = compile(src).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    let args = alloc::vec![
        alloc::string::String::from("prog"),
        alloc::string::String::from("hello"),
        alloc::string::String::from("-42"),
        alloc::string::String::from("world"),
    ];
    let vm_res = Vm::new(prog.clone())
        .with_args(args.clone())
        .run()
        .expect("VM run");
    assert_eq!(vm_res as i32, 70);

    let jit_o0 = jit_run(&prog, &args).expect("JIT -O0 run");
    assert_eq!(jit_o0, 70);

    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &args, opts, &mut |_| {}).expect("JIT -O run");
        assert_eq!(jit_opt, 70);
    }
}

#[test]
fn exec_forward_consts_strings_system_and_extra_stdlib() {
    let src = "
MODULE ExtraStdDemo;
IMPORT SYSTEM, WholeStr, RealStr, LongStr, ComplexMath, LongComplexMath,
       IOResult, ASCII, Strings;

CONST
  C1 = Rec{10, 20};
  Arr = IntArr{3, 5, 7};
  StrC = 'ABCD';

TYPE
  Rec = RECORD a, b: INTEGER END;
  IntArr = ARRAY [0..2] OF INTEGER;
  ByteSet = SET OF [0..7];

VAR
  flags: ARRAY ['A'..'Z'] OF BOOLEAN;
  buf: ARRAY [0..31] OF CHAR;
  iv: INTEGER;
  cv: CARDINAL;
  rv: REAL;
  lv: LONGREAL;
  cres: WholeStr.ConvResults;
  z: COMPLEX;
  lz: LONGCOMPLEX;
  bs: ByteSet;
  p0, p1: SYSTEM.ADDRESS;
  score: INTEGER;
BEGIN
  score := 0;

  (* Forward CONST record/array/string indexing *)
  IF (C1.a = 10) & (C1.b = 20) & (Arr[1] = 5) & (StrC[2] = 'C') THEN
    INC(score, 10)
  END;

  (* CHAR subrange array indexing + CHAR to ARRAY OF CHAR assignment *)
  flags['A'] := TRUE;
  flags['L'] := TRUE;
  flags['Z'] := FALSE;
  buf := 'X';
  IF flags['A'] & flags['L'] & (~flags['Z']) & (buf[0] = 'X') & (buf[1] = 0C) THEN
    INC(score, 10)
  END;

  (* WholeStr, RealStr, LongStr, ASCII, IOResult enum re-export *)
  WholeStr.IntToStr(-1234, buf);
  WholeStr.StrToInt(buf, iv, cres);
  IF (cres = WholeStr.strAllRight) & (iv = -1234) THEN INC(score, 10) END;
  WholeStr.CardToStr(4567, buf);
  WholeStr.StrToCard(buf, cv, cres);
  IF (cres = WholeStr.strAllRight) & (cv = 4567) THEN INC(score, 10) END;

  RealStr.StrToReal('3.25', rv, cres);
  LongStr.StrToReal('2.5', lv, cres);
  IF (cres = LongStr.strAllRight) & (rv > 3.2) & (rv < 3.3) & (lv > 2.4) & (lv < 2.6) THEN
    INC(score, 10)
  END;
  IF (ORD(ASCII.lf) = 10) & (ORD(ASCII.cr) = 13) & (ASCII.eof = ASCII.eot)
     & (ORD(ASCII.eof) = 4) & (IOResult.allRight = IOResult.allRight) THEN
    INC(score, 10)
  END;

  (* ISO 2-arg CMPLX + ComplexMath / LongComplexMath *)
  z := CMPLX(3.0, 4.0);
  lz := CMPLX(3.0, 4.0);
  IF (ComplexMath.abs(z) > 4.99) & (ComplexMath.abs(z) < 5.01)
     & (LongComplexMath.abs(lz) > 4.99) & (LongComplexMath.abs(lz) < 5.01) THEN
    INC(score, 10)
  END;

  (* SYSTEM extensions: BITSPERLOC, TBITSIZE, ADDADR/SUBADR/DIFADR, ROTATE/SHIFT *)
  p0 := SYSTEM.ADR(iv);
  p1 := SYSTEM.ADDADR(p0, 16);
  IF (SYSTEM.BITSPERLOC = 8) & (SYSTEM.TBITSIZE(INTEGER) = 32)
     & (SYSTEM.DIFADR(p1, p0) = 16)
     & (SYSTEM.SUBADR(p1, 16) = p0) THEN
    INC(score, 10)
  END;

  bs := ByteSet{0, 7};
  bs := SYSTEM.ROTATE(bs, 1);
  IF (0 IN bs) & (1 IN bs) & (~(7 IN bs)) THEN INC(score, 10) END;
  bs := SYSTEM.SHIFT(ByteSet{1, 2}, -1);
  IF (0 IN bs) & (1 IN bs) & (~(2 IN bs)) THEN INC(score, 10) END;

  (* PIM type-transfer T(x) *)
  iv := INTEGER(cv);
  IF iv = 4567 THEN INC(score, 10) END;

  HALT(score)
END ExtraStdDemo.
";
    run_all_backends(src, 110);
}

#[test]
fn exec_integer_overflow_traps() {
    let src = "
MODULE OvfDemo;
IMPORT M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;

PROCEDURE CatchAdd32(a, b: INTEGER): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := a + b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchAdd32;

PROCEDURE CatchSub32(a, b: INTEGER): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := a - b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchSub32;

PROCEDURE CatchMul32(a, b: INTEGER): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := a * b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchMul32;

PROCEDURE CatchDivMin32(a, b: INTEGER): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := a DIV b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchDivMin32;

PROCEDURE CatchNegMin32(a: INTEGER): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := -a;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchNegMin32;

PROCEDURE CatchAbsMin32(a: INTEGER): BOOLEAN;
  VAR r: INTEGER;
BEGIN
  r := ABS(a);
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchAbsMin32;

PROCEDURE CatchAdd64(a, b: LONGINT): BOOLEAN;
  VAR r: LONGINT;
BEGIN
  r := a + b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchAdd64;

PROCEDURE CatchMul64(a, b: LONGINT): BOOLEAN;
  VAR r: LONGINT;
BEGIN
  r := a * b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchMul64;

PROCEDURE CatchDivMin64(a, b: LONGINT): BOOLEAN;
  VAR r: LONGINT;
BEGIN
  r := a DIV b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchDivMin64;

PROCEDURE CatchCardSub(a, b: CARDINAL): BOOLEAN;
  VAR r: CARDINAL;
BEGIN
  r := a - b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchCardSub;

PROCEDURE CatchU64Mul(a, b: LONGCARD): BOOLEAN;
  VAR r: LONGCARD;
BEGIN
  r := a * b;
  RETURN r = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchU64Mul;

PROCEDURE CatchIncShort(x: SHORTINT): BOOLEAN;
BEGIN
  INC(x);
  RETURN x = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchIncShort;

PROCEDURE CatchDecU64(x: LONGCARD): BOOLEAN;
BEGIN
  DEC(x);
  RETURN x = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchDecU64;

PROCEDURE CatchNarrowVal(x: INTEGER): BOOLEAN;
  VAR s: SHORTINT;
BEGIN
  s := VAL(SHORTINT, x);
  RETURN s = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchNarrowVal;

PROCEDURE CatchNegToCard(x: INTEGER): BOOLEAN;
  VAR c: CARDINAL;
BEGIN
  c := VAL(CARDINAL, x);
  RETURN c = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException)
END CatchNegToCard;

VAR
  score: INTEGER;
  min64: LONGINT;
  big64: LONGCARD;
BEGIN
  score := 0;
  min64 := MIN(LONGINT);
  big64 := MAX(LONGCARD);
  IF CatchAdd32(MAX(INTEGER), 1) THEN INC(score, 10) END;
  IF CatchSub32(MIN(INTEGER), 1) THEN INC(score, 10) END;
  IF CatchMul32(100000, 100000) THEN INC(score, 10) END;
  IF CatchDivMin32(MIN(INTEGER), -1) THEN INC(score, 10) END;
  IF CatchNegMin32(MIN(INTEGER)) THEN INC(score, 10) END;
  IF CatchAbsMin32(MIN(INTEGER)) THEN INC(score, 10) END;
  IF CatchAdd64(MAX(LONGINT), 1) THEN INC(score, 10) END;
  IF CatchMul64(min64, -1) & CatchMul64(MAX(LONGINT), 2) THEN INC(score, 10) END;
  IF CatchDivMin64(min64, -1) THEN INC(score, 10) END;
  IF CatchCardSub(0, 1) THEN INC(score, 10) END;
  IF CatchU64Mul(big64, 2) THEN INC(score, 10) END;
  IF CatchIncShort(127) THEN INC(score, 10) END;
  IF CatchDecU64(0) THEN INC(score, 10) END;
  IF CatchNarrowVal(200) & CatchNegToCard(-1) THEN INC(score, 10) END;
  (* Non-overflow boundary checks including I64 MIN MOD/REM -1 *)
  IF (min64 REM (-1) = 0) & (min64 MOD (-1) = 0) & (MAX(INTEGER) + 0 = MAX(INTEGER)) THEN
    INC(score, 10)
  END;
  HALT(score)
END OvfDemo.
";
    run_all_backends(src, 150);

    // With runtime checks disabled, integer arithmetic wraps without trapping.
    let wrap_src = "
MODULE WrapDemo;
VAR x: INTEGER;
BEGIN
  x := MAX(INTEGER);
  x := x + 1;
  IF x = MIN(INTEGER) THEN HALT(77) END;
  HALT(1)
END WrapDemo.
";
    let prog = compile_with_options(
        wrap_src,
        CompileOptions::default().with_runtime_checks(false),
    )
    .expect("compile wrap");
    assert_eq!(Vm::new(prog).run().expect("VM wrap") as i32, 77);
}

#[test]
fn exec_coroutines_pim_iso_and_priorities() {
    // 1. ISO COROUTINES: ping-pong producer/consumer, CURRENT(), PROT(),
    //    ATTACH/DETACH/IsATTACHED/HANDLER/LISTEN/IOTRANSFER, coException on NIL,
    //    and module priority enforcement + protException.
    let iso_src = "
MODULE CoroIsoDemo;
IMPORT COROUTINES, SYSTEM, M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;

MODULE HighMod [5];
  IMPORT COROUTINES, M2EXCEPTION;
  FROM M2EXCEPTION IMPORT M2Exceptions;
  EXPORT GetProtInHigh, CallLowFromHigh;

  MODULE LowMod [2];
    IMPORT COROUTINES;
    EXPORT GetProtInLow;
    PROCEDURE GetProtInLow(): CARDINAL;
    BEGIN
      RETURN COROUTINES.PROT()
    END GetProtInLow;
  END LowMod;

  PROCEDURE GetProtInHigh(): CARDINAL;
  BEGIN
    RETURN COROUTINES.PROT()
  END GetProtInHigh;

  PROCEDURE CallLowFromHigh(): BOOLEAN;
    VAR p: CARDINAL;
  BEGIN
    p := GetProtInLow();
    RETURN p = 999
  EXCEPT
    RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = protException)
  END CallLowFromHigh;
END HighMod;

VAR
  mainCr, prodCr, consCr: COROUTINES.COROUTINE;
  wsProd, wsCons: ARRAY [0..16383] OF SYSTEM.LOC;
  shared, prodSum, consSum, workerProt: INTEGER;
  score: INTEGER;

PROCEDURE Producer;
  VAR i: INTEGER;
BEGIN
  workerProt := VAL(INTEGER, COROUTINES.PROT());
  FOR i := 1 TO 5 DO
    shared := i * 10;
    INC(prodSum, shared);
    COROUTINES.TRANSFER(prodCr, consCr)
  END;
  shared := -1;
  COROUTINES.TRANSFER(prodCr, consCr)
END Producer;

PROCEDURE Consumer;
BEGIN
  LOOP
    IF shared < 0 THEN EXIT END;
    INC(consSum, shared);
    COROUTINES.TRANSFER(consCr, prodCr)
  END;
  COROUTINES.TRANSFER(consCr, mainCr)
END Consumer;

PROCEDURE CatchNilCoro(): BOOLEAN;
  VAR c: COROUTINES.COROUTINE;
BEGIN
  COROUTINES.NEWCOROUTINE(Producer, NIL, 0, c, 0);
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = coException)
END CatchNilCoro;

BEGIN
  score := 0;
  prodSum := 0;
  consSum := 0;
  workerProt := -1;

  (* Initial main coroutine + protection 0 *)
  IF (COROUTINES.CURRENT() # NIL) & (COROUTINES.PROT() = 0) THEN
    INC(score, 10)
  END;

  (* Producer/consumer ping-pong across 3 coroutines *)
  COROUTINES.NEWCOROUTINE(Producer, SYSTEM.ADR(wsProd), SIZE(wsProd), prodCr, 3);
  COROUTINES.NEWCOROUTINE(Consumer, SYSTEM.ADR(wsCons), SIZE(wsCons), consCr, 1);
  COROUTINES.TRANSFER(mainCr, prodCr);
  IF (prodSum = 150) & (consSum = 150) & (workerProt = 3) & (COROUTINES.PROT() = 0) THEN
    INC(score, 20)
  END;

  (* Interrupt attach/detach/handler/listen *)
  COROUTINES.ATTACH(7);
  IF COROUTINES.IsATTACHED(7) & (COROUTINES.HANDLER(7) = COROUTINES.CURRENT()) THEN
    INC(score, 10)
  END;
  COROUTINES.LISTEN(0);
  COROUTINES.DETACH(7);
  IF ~COROUTINES.IsATTACHED(7) & (COROUTINES.HANDLER(7) = NIL) THEN
    INC(score, 10)
  END;

  (* Module priority enforcement: raising 0 -> 5 succeeds, lowering 5 -> 2 traps protException *)
  IF (GetProtInHigh() = 5) & (COROUTINES.PROT() = 0) THEN
    INC(score, 10)
  END;
  IF CallLowFromHigh() & (COROUTINES.PROT() = 0) THEN
    INC(score, 10)
  END;

  (* coException on NIL workspace *)
  IF CatchNilCoro() THEN
    INC(score, 10)
  END;

  HALT(score)
END CoroIsoDemo.
";
    run_all_backends(iso_src, 80);

    // 2. PIM SYSTEM.PROCESS / NEWPROCESS / TRANSFER / IOTRANSFER.
    let pim_src = "
MODULE CoroPimDemo;
FROM SYSTEM IMPORT PROCESS, ADDRESS, ADR, NEWPROCESS, TRANSFER, IOTRANSFER;

VAR
  mainP, w1, w2: PROCESS;
  ws1, ws2: ARRAY [0..16383] OF CHAR;
  acc: INTEGER;

PROCEDURE Worker1;
BEGIN
  acc := acc * 10 + 1;
  TRANSFER(w1, w2);
  acc := acc * 10 + 3;
  IOTRANSFER(w1, mainP, 4)
END Worker1;

PROCEDURE Worker2;
BEGIN
  acc := acc * 10 + 2;
  TRANSFER(w2, w1)
END Worker2;

BEGIN
  acc := 0;
  NEWPROCESS(Worker1, ADR(ws1), SIZE(ws1), w1);
  NEWPROCESS(Worker2, ADR(ws2), SIZE(ws2), w2);
  TRANSFER(mainP, w1);
  IF acc = 123 THEN HALT(55) END;
  HALT(acc)
END CoroPimDemo.
";
    run_all_backends(pim_src, 55);

    // 3. Cross-compile coroutines across all 5 native targets (exercises both AArch64 and x86-64 codegen).
    #[cfg(all(
        feature = "native-emit",
        feature = "optimizer",
        feature = "target-x86_64",
        feature = "target-aarch64"
    ))]
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ] {
        let prog = compile_with_options(iso_src, CompileOptions::for_target(target))
            .unwrap_or_else(|e| panic!("coro compile for {target:?} failed: {e:?}"));
        let opts = NativeOptions {
            output_kind: crate::badc_codegen::OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_verify_ssa()
        };
        let bytes = crate::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("coro emit_native for {target:?} failed: {e}"));
        assert!(!bytes.is_empty(), "empty binary for {target:?}");
    }
}

#[test]
fn exec_language_edges_wide_shift_out_of_order_open_arrays_and_iso_div() {
    let src = r#"
MODULE EdgeSuite;
IMPORT EdgeSuite, Strings, M2EXCEPTION;
FROM SYSTEM IMPORT ADDRESS, ADR, BYTE, CAST, ROTATE, SHIFT,
                   BITSET8, BITSET16, BITSET32, BITSET64,
                   REAL32, REAL64, COMPLEX32, COMPLEX64;
FROM M2EXCEPTION IMPORT M2Exceptions;

MODULE M1;
  EXPORT Color;
  TYPE Color = (red, green, blue);
END M1;

MODULE M2;
  IMPORT Color;
  EXPORT ColorAlias;
  TYPE ColorAlias = Color;
END M2;

(* Out-of-order VAR, CONST, TYPE, deferred inline POINTER TO RECORD, proc consts *)
VAR
  head: NodePtr;
  gScore: INTEGER;

CONST
  FavColor = M2.blue;
  IsoDivConst = (-7) / 3;
  StrA = 33C + "[1m";
  StrB = StrA + "ok";
  AlphaConst = Alpha { "ABCDEF", "GHIJKL", "MNOPQR", "STUVWX", "YZ" };
  AlphaHigh = HIGH(AlphaConst);
  ConstWideRot = ROTATE(OddSet{0, 199}, 1);
  ConstWideShift = SHIFT(OddSet{1, 64}, -1);
  ConstWideComp = -OddSet{0..198};
  ConstBitCard = CARDINAL(BITSET{0, 3});
  ConstCplx = CMPLX(1.5, -2.5);
  AliasDouble = Double;
  AliasLen = Strings.Length;

TYPE
  NodePtr = POINTER TO RECORD
    tag: SmallSub;
    next: NodePtr;
  END;
  SmallSub = [3..9];
  Alpha = ARRAY [0..25] OF CHAR;
  BigSet = SET OF [0..1023];
  OddSet = SET OF [0..199];
  ColorSet = SET OF Color;
  Vec3 = ARRAY [0..2] OF INTEGER;
  Inner = RECORD x, y: INTEGER END;
  Outer = RECORD name: ARRAY [0..7] OF CHAR; pt: Inner END;
  PtrChar = POINTER TO CHAR;

PROCEDURE Double(x: INTEGER): INTEGER;
BEGIN
  RETURN x * 2
END Double;

PROCEDURE SumVec(v: ARRAY OF INTEGER): INTEGER;
VAR i: CARDINAL; s: INTEGER;
BEGIN
  s := 0;
  FOR i := 0 TO HIGH(v) DO
    INC(s, v[i])
  END;
  RETURN s
END SumVec;

PROCEDURE CountBytes(b: ARRAY OF BYTE): CARDINAL;
BEGIN
  RETURN HIGH(b) + 1
END CountBytes;

PROCEDURE CheckOpen2D(a: ARRAY OF ARRAY OF INTEGER): CARDINAL;
BEGIN
  IF (SIZE(a) = 24) & (SIZE(a[0]) = 12) & (CountBytes(a) = 24) THEN
    RETURN 1
  END;
  RETURN 0
END CheckOpen2D;

PROCEDURE MutateByValCopy(b: ARRAY OF CHAR);
VAR p: PtrChar;
BEGIN
  b[0] := 'X';
  p := ADR(b);
  INC(p, VAL(PtrChar, 2));
  p^ := 'Y'
END MutateByValCopy;

PROCEDURE AddrBytesEq(a, b: ADDRESS): BOOLEAN;
BEGIN
  RETURN a^ = b^
END AddrBytesEq;

PROCEDURE CheckMagic(file, func: ARRAY OF CHAR; ln, col: CARDINAL): BOOLEAN;
BEGIN
  RETURN (AliasLen(file) > 0) & (AliasLen(func) > 0) & (ln > 0) & (col > 0)
END CheckMagic;

PROCEDURE CheckStrParam(s: ARRAY OF CHAR): CARDINAL;
BEGIN
  RETURN AliasLen(s)
END CheckStrParam;

PROCEDURE TrapDivZero(x: INTEGER): BOOLEAN;
VAR q: INTEGER;
BEGIN
  q := x / 0;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = wholeDivException)
END TrapDivZero;

PROCEDURE TrapDivMin(): BOOLEAN;
VAR m, neg1, q: INTEGER;
BEGIN
  m := MIN(INTEGER);
  neg1 := -1;
  q := m / neg1;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = wholeValueException)
END TrapDivMin;

PROCEDURE BumpSelf;
BEGIN
  INC(gScore, 1)
END BumpSelf;

VAR
  bs, bs2: BigSet;
  os, os2: OddSet;
  b8: BITSET8;
  b16: BITSET16;
  b32: BITSET32;
  b64: BITSET64;
  c32: COMPLEX;
  c64: LONGCOMPLEX;
  mat: ARRAY [0..1], [0..2] OF INTEGER;
  buf: ARRAY [0..5] OF CHAR;
  ch1, ch2: CHAR;
  p: PtrChar;
  rtAlpha: Alpha;
  rec: Outer;
  u: CARDINAL;
  n: NodePtr;
BEGIN
  gScore := 0;

  (* 1. Wide-set SHIFT & ROTATE (including self-aliasing & non-multiple-of-64) *)
  bs := BigSet{0, 63, 64, 511, 1023};
  bs := SHIFT(bs, 65);
  IF (65 IN bs) & (128 IN bs) & (129 IN bs) & (576 IN bs) & ~(0 IN bs) & ~(1023 IN bs) THEN
    INC(gScore, 1)
  END;
  bs := SHIFT(bs, -65);
  IF (0 IN bs) & (63 IN bs) & (64 IN bs) & (511 IN bs) & ~(1023 IN bs) THEN
    INC(gScore, 1)
  END;
  bs2 := SHIFT(bs, 2000);
  IF bs2 = BigSet{} THEN
    INC(gScore, 1)
  END;

  os := OddSet{0, 1, 198, 199};
  os := ROTATE(os, 5);
  IF (5 IN os) & (6 IN os) & (3 IN os) & (4 IN os) & ~(0 IN os) & ~(199 IN os) THEN
    INC(gScore, 1)
  END;
  os := ROTATE(os, -5);
  IF os = OddSet{0, 1, 198, 199} THEN
    INC(gScore, 1)
  END;
  IF (ConstWideRot = OddSet{0, 1}) & (ConstWideShift = OddSet{0, 63}) & (ConstWideComp = OddSet{199}) THEN
    INC(gScore, 1)
  END;

  (* 2. Strict subset/superset & unary complement on scalar and wide sets *)
  os2 := -OddSet{1..199};
  IF (OddSet{0} < OddSet{0, 199}) & ~(OddSet{0} < OddSet{0}) &
     (OddSet{0, 199} > OddSet{199}) & (os2 = OddSet{0}) &
     (BITSET{1} < BITSET{1, 2}) & (-BITSET{1..63} = BITSET{0}) THEN
    INC(gScore, 1)
  END;

  (* 3. SYSTEM fixed-width BITSET/REAL/COMPLEX sizes *)
  b8 := BITSET8{0, 7};
  b16 := BITSET16{15};
  b32 := BITSET32{31};
  b64 := BITSET64{63};
  IF (SIZE(b8) = 1) & (SIZE(b16) = 2) & (SIZE(b32) = 4) & (SIZE(b64) = 8) &
     (SIZE(REAL32) = 4) & (SIZE(REAL64) = 8) &
     (SIZE(COMPLEX32) = 8) & (SIZE(COMPLEX64) = 16) &
     (7 IN b8) & (63 IN b64) THEN
    INC(gScore, 1)
  END;

  (* 4. ISO truncated '/' division + traps *)
  u := 17;
  IF (IsoDivConst = -2) & (((-7) / 3) = -2) & ((7 / (-3)) = -2) & (((-7) / (-3)) = 2) &
     (((-7) DIV 3) = -3) & ((u / 5) = 3) & TrapDivZero(5) & TrapDivMin() THEN
    INC(gScore, 1)
  END;

  (* 5. Out-of-order types, local module enum alias, proc consts, MIN/MAX *)
  IF (FavColor = blue) & (MIN(ColorSet) = red) & (MAX(ColorSet) = blue) &
     (MIN(u) = 0) & (ConstBitCard = 9) &
     (AliasDouble(21) = 42) & (AlphaHigh = 25) & (AlphaConst[25] = 'Z') THEN
    INC(gScore, 1)
  END;
  head := NIL;
  n := head;
  IF n = NIL THEN
    INC(gScore, 1)
  END;

  (* 6. Polymorphic CMPLX *)
  c32 := ConstCplx;
  c64 := -ConstCplx;
  IF (RE(c32) = 1.5) & (IM(c32) = -2.5) & (RE(c64) = -1.5) & (IM(c64) = 2.5) THEN
    INC(gScore, 1)
  END;

  (* 7. Open arrays: rvalue ctors, SIZE, multi-D to BYTE, by-value copy, string+ *)
  IF (SumVec(Vec3{10, 20, 30}) = 60) & (CheckOpen2D(mat) = 1) &
     (CountBytes("hello world") = 12) &
     (CheckStrParam(StrB + "!") = 7) THEN
    INC(gScore, 1)
  END;
  buf := "abcdef";
  MutateByValCopy(buf);
  IF (buf[0] = 'a') & (buf[2] = 'c') THEN
    INC(gScore, 1)
  END;

  (* 8. ADR(proc/string/const), ADDRESS^ eq, INC(ptr, VAL), __FILE__/__LINE__/__FUNCTION__ *)
  p := ADR("hello");
  INC(p, VAL(PtrChar, 2));
  ch1 := 'A';
  ch2 := 'A';
  IF (ADR(Double) # NIL) & (ADR(AlphaConst) # NIL) & (p^ = 'l') &
     AddrBytesEq(ADR(ch1), ADR(ch2)) &
     CheckMagic(__FILE__, __FUNCTION__, __LINE__, __COLUMN__) THEN
    INC(gScore, 1)
  END;

  (* 9. Empty string as 0C, multi-string CHAR ctor, nested anonymous ctor, self-import *)
  ch1 := "";
  rtAlpha := Alpha { "0123456789", "abcdefghij", "KLMNOP" };
  rec := Outer { "abc", { 7, 8 } };
  IF (ch1 = 0C) & (ch1 = "") & (rtAlpha[0] = '0') & (rtAlpha[25] = 'P') &
     (rec.name[2] = 'c') & (rec.name[3] = 0C) & (rec.pt.x = 7) & (rec.pt.y = 8) THEN
    INC(gScore, 1)
  END;
  EdgeSuite.BumpSelf;

  HALT(gScore)
END EdgeSuite.
"#;
    run_all_backends(src, 17);

    #[cfg(all(
        feature = "native-emit",
        feature = "optimizer",
        feature = "target-x86_64",
        feature = "target-aarch64"
    ))]
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ] {
        let prog = compile_with_options(src, CompileOptions::for_target(target))
            .unwrap_or_else(|e| panic!("language edges compile for {target:?} failed: {e:?}"));
        let opts = NativeOptions {
            output_kind: crate::badc_codegen::OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_verify_ssa()
        };
        let bytes = crate::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("language edges emit_native for {target:?} failed: {e}"));
        assert!(!bytes.is_empty(), "empty binary for {target:?}");
    }
}

#[test]
fn exec_float_complex_traps_and_pim_edges() {
    let src = r#"
<* +USE_NEW_PATH *>
MODULE FloatAndPimEdges;
IMPORT M2EXCEPTION;
FROM SYSTEM IMPORT ADDRESS;
FROM M2EXCEPTION IMPORT M2Exceptions;

CONST
  HexDigits = "0123456789ABCDEF";
  NullCardPtr = CardPtr(NIL);

TYPE
  CardPtr = POINTER TO CARDINAL;
  MyShort = SHORTREAL;
  HexArr = ARRAY [0..HIGH(HexDigits)] OF CHAR;

PROCEDURE TrapRealDivZero(): BOOLEAN;
  VAR a, b, c: REAL;
BEGIN
  a := 5.0;
  b := 0.0;
  c := a / b;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = realDivException)
END TrapRealDivZero;

PROCEDURE TrapLongRealDivZero(): BOOLEAN;
  VAR a, b, c: LONGREAL;
BEGIN
  a := 5.0;
  b := 0.0;
  c := a / b;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = realDivException)
END TrapLongRealDivZero;

PROCEDURE TrapRealOverflow(): BOOLEAN;
  VAR a, b, c: SHORTREAL;
BEGIN
  a := 1.0E30;
  b := 1.0E30;
  c := a * b;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = realValueException)
END TrapRealOverflow;

PROCEDURE TrapRealNarrowOverflow(): BOOLEAN;
  VAR big: LONGREAL;
      small: SHORTREAL;
BEGIN
  big := 1.0E100;
  small := big;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = realValueException)
END TrapRealNarrowOverflow;

PROCEDURE TrapTruncOverflow(): BOOLEAN;
  VAR big: LONGREAL;
      n: INTEGER;
BEGIN
  big := 1.0E20;
  n := TRUNC(big);
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = realValueException)
END TrapTruncOverflow;

PROCEDURE TrapComplexDivZero(): BOOLEAN;
  VAR z1, z2, z3: LONGCOMPLEX;
BEGIN
  z1 := CMPLX(1.0, 2.0);
  z2 := CMPLX(0.0, 0.0);
  z3 := z1 / z2;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = complexDivException)
END TrapComplexDivZero;

PROCEDURE TrapComplexOverflow(): BOOLEAN;
  VAR z1, z2, z3: SHORTCOMPLEX;
BEGIN
  z1 := CMPLX(SHORTCOMPLEX, 1.0E30, 0.0);
  z2 := CMPLX(SHORTCOMPLEX, 1.0E30, 0.0);
  z3 := z1 * z2;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = complexValueException)
END TrapComplexOverflow;

PROCEDURE TrapConstNullDeref(): BOOLEAN;
  VAR x: CARDINAL;
BEGIN
  x := NullCardPtr^;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() &
         (M2EXCEPTION.M2Exception() = invalidLocation)
END TrapConstNullDeref;

VAR
  score: INTEGER;
  sr: SHORTREAL;
  lr: LONGREAL;
  a1: ARRAY [0..1] OF REAL;
  a2: ARRAY [0..1] OF MyShort;
  ha: HexArr;
  bs: BITSET;
  p1, p2, p3: ADDRESS;
BEGIN
  score := 0;
  IF TrapRealDivZero() THEN INC(score, 1) END;
  IF TrapLongRealDivZero() THEN INC(score, 1) END;
  IF TrapRealOverflow() THEN INC(score, 1) END;
  IF TrapRealNarrowOverflow() THEN INC(score, 1) END;
  IF TrapTruncOverflow() THEN INC(score, 1) END;
  IF TrapComplexDivZero() THEN INC(score, 1) END;
  IF TrapComplexOverflow() THEN INC(score, 1) END;
  IF TrapConstNullDeref() THEN INC(score, 1) END;

  (* SHORTREAL, REAL -> LONGREAL widening, element assignment *)
  sr := 2.5;
  lr := sr;
  a2[0] := 1.25;
  a2[1] := 3.75;
  a1[0] := a2[0];
  a1[1] := a2[1];
  IF (lr = 2.5) & (a1[0] = 1.25) & (a1[1] = 3.75) THEN INC(score, 1) END;

  (* HIGH(const_str), ADDRESS identity, CASE on scalar BITSET *)
  ha := HexArr { HexDigits };
  p1 := VAL(ADDRESS, 42);
  p2 := VAL(ADDRESS, 5);
  p3 := p1;
  bs := BITSET{1, 3};
  CASE bs OF
    BITSET{}: |
    BITSET{1, 3}:
      IF (ha[15] = 'F') & (p3 = p1) THEN INC(score, 1) END
  END;

<* IF USE_NEW_PATH & BADC THEN *>
  INC(score, 1);
<* ELSE *>
  HALT(99);
<* END *>

  HALT(score)
END FloatAndPimEdges.
"#;
    run_all_backends(src, 11);

    // With runtime_checks = false, IEEE-754 division by zero produces +Inf without trapping.
    let unchecked_src = "
MODULE UncheckedFp;
VAR a, b, c: LONGREAL;
BEGIN
  a := 1.0;
  b := 0.0;
  c := a / b;
  IF c > 1.0E300 THEN HALT(77) END;
  HALT(1)
END UncheckedFp.
";
    let prog = compile_with_options(
        unchecked_src,
        CompileOptions::default().with_runtime_checks(false),
    )
    .expect("compile unchecked fp");
    assert_eq!(Vm::new(prog.clone()).run().expect("vm") as i32, 77);
    assert_eq!(jit_run(&prog, &[]).expect("jit"), 77);
}

#[test]
fn exec_sysclock_termination_charclass_terminal_and_listen() {
    // 1. SysClock + CharClass + SYSTEM.LISTEN + TERMINATION (normal exit -> IsTerminating=TRUE, HasHalted=FALSE).
    let norm_src = "
MODULE StdCheckNorm;
IMPORT SysClock, CharClass, TERMINATION, STextIO;
FROM SYSTEM IMPORT LISTEN;

VAR
  dt, bad: SysClock.DateTime;
  ok: BOOLEAN;
BEGIN
  ok := ~TERMINATION.IsTerminating() & ~TERMINATION.HasHalted();
  IF ~SysClock.CanGetClock() OR SysClock.CanSetClock() THEN ok := FALSE END;
  SysClock.GetClock(dt);
  IF ~SysClock.IsValidDateTime(dt) OR (dt.year < 2020) THEN ok := FALSE END;

  (* Leap-year checks in IsValidDateTime *)
  bad := dt;
  bad.year := 2024; bad.month := 2; bad.day := 29;
  IF ~SysClock.IsValidDateTime(bad) THEN ok := FALSE END;
  bad.year := 2023; bad.month := 2; bad.day := 29;
  IF SysClock.IsValidDateTime(bad) THEN ok := FALSE END;
  bad.year := 1900; bad.month := 2; bad.day := 29;
  IF SysClock.IsValidDateTime(bad) THEN ok := FALSE END;
  bad.year := 2000; bad.month := 2; bad.day := 29;
  IF ~SysClock.IsValidDateTime(bad) THEN ok := FALSE END;

  (* CharClass *)
  IF ~CharClass.IsNumeric('7') OR CharClass.IsNumeric('a') THEN ok := FALSE END;
  IF ~CharClass.IsUpper('Z') OR ~CharClass.IsLower('m') OR ~CharClass.IsLetter('Q') THEN ok := FALSE END;
  IF ~CharClass.IsControl(0C) OR ~CharClass.IsControl(177C) OR CharClass.IsControl(' ') THEN ok := FALSE END;
  IF ~CharClass.IsWhiteSpace(' ') OR ~CharClass.IsWhiteSpace(11C) OR CharClass.IsWhiteSpace('x') THEN ok := FALSE END;

  (* PIM SYSTEM.LISTEN (both 0-arg and 1-arg forms) *)
  LISTEN;
  LISTEN(0);

  IF ~ok THEN HALT(1) END
FINALLY
  IF ~TERMINATION.IsTerminating() OR TERMINATION.HasHalted() THEN
    HALT(2)
  END
END StdCheckNorm.
";
    let prog = compile(norm_src).expect("compile norm_src");
    // Run on JIT & VM (default host has real clock).
    assert_eq!(jit_run(&prog, &[]).expect("jit norm"), 0);
    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        assert_eq!(
            jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("jit -O norm"),
            0
        );
    }

    // Verify TERMINATION + Terminal I/O output via VM with SharedBufHost (note: SharedBufHost
    // returns host.time() default, so test TERMINATION & Terminal directly on SharedBufHost).
    let term_halt_src = "
MODULE TermHaltDemo;
IMPORT TERMINATION, Terminal;

VAR
  ch1, ch2, ch3: CHAR;
BEGIN
  IF ~TERMINATION.IsTerminating() & ~TERMINATION.HasHalted() THEN
    Terminal.WriteString('B:')
  END;
  Terminal.Read(ch1);
  Terminal.ReadAgain;
  Terminal.BusyRead(ch2);
  Terminal.Read(ch3);
  Terminal.Write(ch1);
  Terminal.Write(ch2);
  Terminal.Write(ch3);
  Terminal.WriteLn;
  HALT(0)
FINALLY
  IF TERMINATION.IsTerminating() & TERMINATION.HasHalted() THEN
    Terminal.WriteString('HALTED')
  END
END TermHaltDemo.
";
    let hprog = compile(term_halt_src).expect("compile term_halt_src");
    let (host, out) = SharedBufHost::new("AZ");
    let rc = Vm::with_host(hprog.clone(), host)
        .run()
        .expect("vm term_halt") as i32;
    assert_eq!(rc, 0);
    assert_eq!(output_text(&out), "B:AAZ\nHALTED");

    let term_norm_src = "
MODULE TermNormDemo;
IMPORT TERMINATION, Terminal;
BEGIN
  IF ~TERMINATION.IsTerminating() & ~TERMINATION.HasHalted() THEN
    Terminal.WriteString('RUN:')
  END
FINALLY
  IF TERMINATION.IsTerminating() & ~TERMINATION.HasHalted() THEN
    Terminal.WriteString('DONE')
  END
END TermNormDemo.
";
    let nprog = compile(term_norm_src).expect("compile term_norm_src");
    let (host2, out2) = SharedBufHost::new("");
    let rc2 = Vm::with_host(nprog, host2).run().expect("vm term_norm") as i32;
    assert_eq!(rc2, 0);
    assert_eq!(output_text(&out2), "RUN:DONE");
}

#[test]
fn exec_realio_longio_seqfile_rndfile_and_processes() {
    let dir = std::env::temp_dir().join(alloc::format!("badc_m2_isostd_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let seq_path = dir.join("seq.txt").to_str().unwrap().replace('\\', "/");
    let rnd_path = dir.join("rnd.bin").to_str().unwrap().replace('\\', "/");

    let src = alloc::format!(
        "
MODULE IsoStdSuite;
IMPORT IOChan, SeqFile, RndFile, TextIO, RealIO, LongIO, RawIO, Processes, SYSTEM;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT OpenResults;

TYPE
  Rec = RECORD
    id: INTEGER;
    val: INTEGER;
  END;
  IntPtr = POINTER TO INTEGER;

VAR
  cid: IOChan.ChanId;
  res: OpenResults;
  r1, r2: REAL;
  d1, d2: LONGREAL;
  rec, got: Rec;
  p0, p1, pEnd: RndFile.FilePos;
  score: INTEGER;

  pMain, pHigh, pLow, pSw: Processes.ProcessId;
  order, swVal, highArg: INTEGER;
  info: Processes.Parameter;

PROCEDURE HighWorker;
  VAR ip: IntPtr;
BEGIN
  ip := Processes.MyParam();
  order := order * 10 + ip^;
  Processes.Reschedule;
  order := order * 10 + 3;
  Processes.StopMe
END HighWorker;

PROCEDURE LowWorker;
BEGIN
  order := order * 10 + 4;
  Processes.Activate(pMain);
  Processes.StopMe
END LowWorker;

PROCEDURE SwitchWorker;
  VAR ip: IntPtr;
BEGIN
  ip := Processes.MyParam();
  INC(ip^, 100);
  Processes.Switch(pMain, info);
  Processes.StopMe
END SwitchWorker;

PROCEDURE CatchPassive(): BOOLEAN;
BEGIN
  Processes.SuspendMe;
  RETURN FALSE
EXCEPT
  RETURN Processes.IsProcessesException() &
         (Processes.ProcessesException() = Processes.passiveProgram)
END CatchPassive;

BEGIN
  score := 0;

  (* 1. SeqFile + RealIO + LongIO + Reread + OpenAppend *)
  SeqFile.OpenWrite(cid, '{seq_path}', SeqFile.write + SeqFile.old + SeqFile.text, res);
  IF (res # opened) OR ~SeqFile.IsSeqFile(cid) THEN HALT(1) END;
  RealIO.WriteFixed(cid, 3.25, 2, 1);
  TextIO.WriteChar(cid, ' ');
  LongIO.WriteFloat(cid, -12.5, 4, 1);
  TextIO.WriteLn(cid);
  SeqFile.Reread(cid);
  RealIO.ReadReal(cid, r1);
  LongIO.ReadReal(cid, d1);
  IF (r1 = 3.25) & (d1 = -12.5) THEN INC(score, 10) END;
  SeqFile.Close(cid);

  SeqFile.OpenAppend(cid, '{seq_path}', SeqFile.write + SeqFile.text, res);
  IF res # opened THEN HALT(2) END;
  RealIO.WriteReal(cid, 7.5, 1);
  TextIO.WriteLn(cid);
  SeqFile.Close(cid);

  SeqFile.OpenRead(cid, '{seq_path}', SeqFile.read + SeqFile.text, res);
  IF res # opened THEN HALT(3) END;
  RealIO.ReadReal(cid, r2);
  LongIO.ReadReal(cid, d2);
  TextIO.SkipLine(cid);
  RealIO.ReadReal(cid, r1);
  IF (r2 = 3.25) & (d2 = -12.5) & (r1 = 7.5) THEN INC(score, 10) END;
  SeqFile.Close(cid);

  (* 2. RndFile + RawIO random-access seek/overwrite/EndPos *)
  RndFile.OpenClean(cid, '{rnd_path}', RndFile.write + RndFile.old + RndFile.raw, res);
  IF (res # opened) OR ~RndFile.IsRndFile(cid) THEN HALT(4) END;
  rec.id := 1; rec.val := 111; RawIO.Write(cid, rec);
  rec.id := 2; rec.val := 222; RawIO.Write(cid, rec);
  rec.id := 3; rec.val := 333; RawIO.Write(cid, rec);
  p0 := RndFile.StartPos(cid);
  pEnd := RndFile.EndPos(cid);
  p1 := RndFile.NewPos(cid, 1, SIZE(Rec), p0);
  RndFile.SetPos(cid, p1);
  rec.id := 2; rec.val := 999; RawIO.Write(cid, rec);
  IF (pEnd = VAL(RndFile.FilePos, 3 * SIZE(Rec))) & (RndFile.CurrentPos(cid) = VAL(RndFile.FilePos, 2 * SIZE(Rec))) THEN
    INC(score, 10)
  END;
  RndFile.Close(cid);

  RndFile.OpenOld(cid, '{rnd_path}', RndFile.read + RndFile.raw, res);
  IF res # opened THEN HALT(5) END;
  RndFile.SetPos(cid, RndFile.NewPos(cid, 1, SIZE(Rec), RndFile.StartPos(cid)));
  RawIO.Read(cid, got);
  IF (got.id = 2) & (got.val = 999) THEN INC(score, 10) END;
  RndFile.Close(cid);

  (* 3. ISO Processes: Create/Start/Urgency/Reschedule/SuspendMeAndActivate/Switch/Attach/passiveProgram *)
  pMain := Processes.Me();
  order := 1;
  highArg := 2;
  Processes.Create(LowWorker, 4096, 0, NIL, pLow);
  Processes.Start(HighWorker, 4096, 5, SYSTEM.ADR(highArg), pHigh);
  IF (order = 123) & (Processes.UrgencyOf(pHigh) = 5) & (Processes.UrgencyOf(pLow) = 0) THEN
    INC(score, 10)
  END;
  Processes.SuspendMeAndActivate(pLow);
  IF order = 1234 THEN INC(score, 10) END;

  swVal := 23;
  info := SYSTEM.ADR(swVal);
  Processes.Create(SwitchWorker, 4096, 0, NIL, pSw);
  Processes.Switch(pSw, info);
  IF swVal = 123 THEN INC(score, 10) END;

  Processes.Attach(3);
  IF Processes.IsAttached(3) & (Processes.Handler(3) = pMain) THEN INC(score, 5) END;
  Processes.Detach(3);
  IF ~Processes.IsAttached(3) & (Processes.Handler(3) = NIL) THEN INC(score, 5) END;

  IF CatchPassive() THEN INC(score, 10) END;

  HALT(score)
END IsoStdSuite.
"
    );

    run_all_backends(&src, 90);
    let _ = std::fs::remove_dir_all(&dir);

    #[cfg(all(
        feature = "native-emit",
        feature = "optimizer",
        feature = "target-x86_64",
        feature = "target-aarch64"
    ))]
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
    ] {
        let prog = compile_with_options(&src, CompileOptions::for_target(target))
            .unwrap_or_else(|e| panic!("isostd compile for {target:?} failed: {e:?}"));
        let opts = NativeOptions {
            output_kind: crate::badc_codegen::OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_verify_ssa()
        };
        let bytes = crate::emit_native_with_options(&prog, target, opts)
            .unwrap_or_else(|e| panic!("isostd emit_native for {target:?} failed: {e}"));
        assert!(!bytes.is_empty(), "empty binary for {target:?}");
    }
}

#[test]
fn exec_tagged_c_binding_headers_and_system_types() {
    let tagged_def = r#"
<*+ CSTDLIB *>
<*+ M2EXTENSIONS *>
DEFINITION MODULE [2] TaggedCStd;
FROM SYSTEM IMPORT int, unsigned, size_t, BYTE;

PROCEDURE [2] abs(n: int): int;
PROCEDURE ["C"] strlen(s-: ARRAY OF CHAR): size_t;
PROCEDURE snprintf(VAR buf: ARRAY OF CHAR; sz: size_t; fmt-: ARRAY OF CHAR; SEQ x: BYTE): int;
END TaggedCStd.
"#;
    let tagged_main = r#"
MODULE TaggedMain;
IMPORT TaggedCStd;
FROM SYSTEM IMPORT
  int, unsigned, size_t,
  INT8, INT16, INT32, INT64,
  CARD8, CARD16, CARD32, CARD64,
  SET8, SET16, SET32,
  BOOL8, BOOL16, BOOL32;

VAR
  buf: ARRAY [0..63] OF CHAR;
  s8: SET8;
  s16: SET16;
  s32: SET32;
  i16: INT16;
  u32: unsigned;
  n: int;
  len: size_t;
  score: INTEGER;
BEGIN
  score := 0;
  IF (SIZE(INT8) = 1) & (SIZE(INT16) = 2) & (SIZE(INT32) = 4) & (SIZE(INT64) = 8) &
     (SIZE(CARD8) = 1) & (SIZE(CARD16) = 2) & (SIZE(CARD32) = 4) & (SIZE(CARD64) = 8) &
     (SIZE(SET8) = 1) & (SIZE(SET16) = 2) & (SIZE(SET32) = 4) &
     (SIZE(BOOL8) = 1) & (SIZE(BOOL16) = 2) & (SIZE(BOOL32) = 4) THEN
    INC(score, 10)
  END;

  s8 := SET8{1, 7};
  s16 := SET16{0, 15};
  s32 := SET32{3, 31};
  i16 := -123;
  u32 := 100;
  IF (7 IN s8) & ~(2 IN s8) & (15 IN s16) & (31 IN s32) & (i16 = -123) & (u32 = 100) THEN
    INC(score, 10)
  END;

  n := TaggedCStd.abs(-17);
  len := TaggedCStd.strlen("modula2");
  IF (n = 17) & (len = 7) THEN
    INC(score, 10)
  END;

  n := TaggedCStd.snprintf(buf, SIZE(buf), "%d:%s", 42, "tag");
  IF (n = 6) & (buf[0] = '4') & (buf[1] = '2') & (buf[2] = ':') &
     (buf[3] = 't') & (buf[4] = 'a') & (buf[5] = 'g') & (buf[6] = 0C) THEN
    INC(score, 12)
  END;

  HALT(score)
END TaggedMain.
"#;

    let prog = compile_modules(&[tagged_def], &[], tagged_main, CompileOptions::default())
        .unwrap_or_else(|e| panic!("tagged C-binding compile failed: {e:?}"));

    let jit_res = jit_run(&prog, &[]).expect("JIT");
    assert_eq!(jit_res, 42);
    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O");
        assert_eq!(jit_opt, 42);
    }

    // Pure Modula-2 C-interop SYSTEM types + tagged IMPLEMENTATION MODULE also run on VM + JIT.
    let pure_def = r#"
DEFINITION MODULE ["C"] TaggedTypes;
FROM SYSTEM IMPORT INT16, CARD32, SET8, SET32;
PROCEDURE CheckTypes(a-: INT16; b-: CARD32): INTEGER;
END TaggedTypes.
"#;
    let pure_imp = r#"
IMPLEMENTATION MODULE ["C"] TaggedTypes;
FROM SYSTEM IMPORT INT16, CARD32, SET8, SET32;
PROCEDURE CheckTypes(a-: INT16; b-: CARD32): INTEGER;
  VAR s8: SET8; s32: SET32;
BEGIN
  s8 := SET8{0, 6};
  s32 := SET32{1, 30};
  IF (6 IN s8) & (30 IN s32) THEN
    RETURN VAL(INTEGER, a) + VAL(INTEGER, b)
  END;
  RETURN 0
END CheckTypes;
END TaggedTypes.
"#;
    let pure_main = r#"
MODULE PureTagged;
IMPORT TaggedTypes;
BEGIN
  HALT(TaggedTypes.CheckTypes(12, 30))
END PureTagged.
"#;
    let pure_prog = compile_modules(
        &[pure_def],
        &[pure_imp],
        pure_main,
        CompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("pure tagged compile failed: {e:?}"));
    assert_eq!(Vm::new(pure_prog.clone()).run().expect("VM") as i32, 42);
    assert_eq!(jit_run(&pure_prog, &[]).expect("JIT"), 42);
}

#[test]
fn exec_irgen_aliasing_static_links_subranges_and_complex_safety() {
    let src = "
MODULE IrgenAudit;
IMPORT SYSTEM, EXCEPTIONS, M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;

TYPE
  Pair = RECORD a, b: INTEGER END;
  Small = [0..10];
  Arr2 = ARRAY [0..1] OF INTEGER;

VAR
  score: INTEGER;
  evalCount: INTEGER;
  r: Pair;
  arr: Arr2;
  ch: CHAR;
  cbuf: ARRAY [0..7] OF CHAR;
  u64: LONGCARD;
  r2: Pair;
  c32: COMPLEX;
  c64: LONGCOMPLEX;
  d64: LONGCOMPLEX;
  nz: LONGREAL;
  zbits: LONGCARD;
  srcOuter, srcInner: EXCEPTIONS.ExceptionSource;

PROCEDURE SwapPair(p: Pair): Pair;
BEGIN
  RETURN Pair{p.b, p.a}
END SwapPair;

PROCEDURE MultiHopStaticLink(x: INTEGER): INTEGER;
  PROCEDURE B(): INTEGER;
    PROCEDURE B2(): INTEGER;
    BEGIN
      RETURN x + 5
    END B2;
    PROCEDURE C(): INTEGER;
    BEGIN
      RETURN B2()
    END C;
  BEGIN
    RETURN C()
  END B;
BEGIN
  RETURN B()
END MultiHopStaticLink;

PROCEDURE NestedLocalModule(base: INTEGER): INTEGER;
  VAR acc: INTEGER;
  MODULE Inner;
    IMPORT base, acc;
    EXPORT Bump;
    PROCEDURE Bump(d: INTEGER);
    BEGIN
      acc := acc + base + d
    END Bump;
  BEGIN
    acc := base
  END Inner;
BEGIN
  Bump(3);
  RETURN acc
END NestedLocalModule;

PROCEDURE RaiseInner;
BEGIN
  EXCEPTIONS.RAISE(srcInner, 77, 'inner')
EXCEPT
  IF EXCEPTIONS.IsCurrentSource(srcInner) & (EXCEPTIONS.CurrentNumber(srcInner) = 77) THEN
    RETURN
  END
END RaiseInner;

PROCEDURE TestNestedExcept(): BOOLEAN;
  VAR msg: ARRAY [0..31] OF CHAR;
BEGIN
  EXCEPTIONS.RAISE(srcOuter, 42, 'outer');
  RETURN FALSE
EXCEPT
  RaiseInner();
  EXCEPTIONS.GetMessage(msg);
  RETURN EXCEPTIONS.IsCurrentSource(srcOuter)
         & (EXCEPTIONS.CurrentNumber(srcOuter) = 42)
         & (msg[0] = 'o') & (msg[4] = 'r') & (msg[5] = 0C)
END TestNestedExcept;

PROCEDURE CatchSubrangeTrunc(): BOOLEAN;
  VAR s: Small; big: LONGINT;
BEGIN
  big := 4294967296;
  s := VAL(Small, big);
  RETURN s = 0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = rangeException)
END CatchSubrangeTrunc;

PROCEDURE CatchInclOob(): BOOLEAN;
  VAR bs: BITSET; idx: INTEGER;
BEGIN
  bs := BITSET{};
  idx := 64;
  INCL(bs, idx);
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = rangeException)
END CatchInclOob;

PROCEDURE NextIdx(): INTEGER;
BEGIN
  INC(evalCount);
  RETURN 1
END NextIdx;

BEGIN
  score := 0;
  EXCEPTIONS.AllocateSource(srcOuter);
  EXCEPTIONS.AllocateSource(srcInner);

  IF MultiHopStaticLink(10) = 15 THEN INC(score, 10) END;
  IF NestedLocalModule(7) = 17 THEN INC(score, 10) END;
  IF TestNestedExcept() THEN INC(score, 10) END;

  r := Pair{11, 22};
  r := Pair{r.b, r.a};
  IF (r.a = 22) & (r.b = 11) THEN INC(score, 10) END;
  r := SwapPair(r);
  IF (r.a = 11) & (r.b = 22) THEN INC(score, 10) END;

  arr := Arr2{3, 9};
  arr := Arr2{arr[1], arr[0]};
  IF (arr[0] = 9) & (arr[1] = 3) THEN INC(score, 10) END;

  cbuf := 'ZZZZZZZ';
  ch := 'q';
  cbuf := CAP(ch);
  IF (cbuf[0] = 'Q') & (cbuf[1] = 0C) & (cbuf[6] = 0C) THEN INC(score, 10) END;

  u64 := SYSTEM.CAST(LONGCARD, r);
  r2 := SYSTEM.CAST(Pair, u64);
  IF (r2.a = 11) & (r2.b = 22) THEN INC(score, 10) END;

  c32 := CMPLX(COMPLEX, 1.5, -2.5);
  c64 := VAL(LONGCOMPLEX, c32);
  c32 := VAL(COMPLEX, c64);
  IF (RE(c64) = 1.5) & (IM(c64) = -2.5) & (RE(c32) = 1.5) & (IM(c32) = -2.5) THEN
    INC(score, 10)
  END;

  IF CatchSubrangeTrunc() & CatchInclOob() THEN INC(score, 10) END;

  evalCount := 0;
  INC(arr[NextIdx()], 4);
  IF (evalCount = 1) & (arr[1] = 7) THEN INC(score, 10) END;

  d64 := CMPLX(LONGCOMPLEX, 1.0E-200, 1.0E-200) / CMPLX(LONGCOMPLEX, 1.0E-200, 0.0);
  IF (RE(d64) > 0.99) & (RE(d64) < 1.01) & (IM(d64) > 0.99) & (IM(d64) < 1.01) THEN
    INC(score, 10)
  END;

  nz := ABS(-0.0);
  zbits := SYSTEM.CAST(LONGCARD, nz);
  IF zbits = 0 THEN INC(score, 10) END;

  HALT(score)
END IrgenAudit.
";
    run_all_backends(src, 130);
}

#[test]
fn exec_stdlib_edge_cases_and_interpreter_coroutine_pointers() {
    let tmp_path = std::env::temp_dir().join(format!("badc_m2_stdlib_{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&tmp_path);
    let path_str = tmp_path.to_str().unwrap().replace('\\', "/");

    let src = format!(
        "
MODULE StdlibAudit;
IMPORT Strings, SeqFile, StreamFile, RndFile, IOChan, StdChans, TextIO,
       LongStr, RealStr, LongMath, LongComplexMath, Processes,
       M2EXCEPTION, SYSTEM;
FROM IOConsts IMPORT ReadResults;
FROM M2EXCEPTION IMPORT M2Exceptions;
FROM ConvTypes IMPORT ConvResults;

VAR
  score: INTEGER;
  s: ARRAY [0..15] OF CHAR;
  longBad: ARRAY [0..159] OF CHAR;
  cid, rcid: IOChan.ChanId;
  ores: SeqFile.OpenResults;
  buf: ARRAY [0..31] OF CHAR;
  lr: LONGREAL;
  r32: REAL;
  cres: ConvResults;
  z: LONGCOMPLEX;
  i: CARDINAL;
  pinfo: Processes.Parameter;
  savedRes: ReadResults;
  ep: RndFile.FilePos;

PROCEDURE CatchPowerNegFrac(): BOOLEAN;
  VAR v: LONGREAL;
BEGIN
  v := LongMath.power(-4.0, 0.5);
  RETURN v = 0.0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = realValueException)
END CatchPowerNegFrac;

PROCEDURE CatchPowerZeroNeg(): BOOLEAN;
  VAR v: LONGREAL;
BEGIN
  v := LongMath.power(0.0, -1.0);
  RETURN v = 0.0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = realDivException)
END CatchPowerZeroNeg;

PROCEDURE CatchSinOverflowNotDiv(): BOOLEAN;
  VAR c: LONGCOMPLEX;
BEGIN
  c := LongComplexMath.sin(CMPLX(LONGCOMPLEX, 0.0, -750.0));
  RETURN RE(c) = 0.0
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = realValueException)
END CatchSinOverflowNotDiv;

BEGIN
  score := 0;

  (* Strings.Delete must not overflow startIndex + numberToDelete. *)
  s := 'abcdef';
  Strings.Delete(s, 1, MAX(CARDINAL));
  IF (Strings.Length(s) = 1) & (s[0] = 'a') THEN INC(score, 10) END;

  (* SeqFile.Rewrite must truncate and StreamFile.IsStreamFile must reject SeqFile. *)
  SeqFile.OpenWrite(cid, '{path_str}', SeqFile.write + SeqFile.old + SeqFile.text, ores);
  IF (ores = SeqFile.opened) & SeqFile.IsSeqFile(cid) & ~StreamFile.IsStreamFile(cid) THEN
    TextIO.WriteString(cid, '0123456789');
    SeqFile.Rewrite(cid);
    TextIO.WriteString(cid, 'hi');
    SeqFile.Reread(cid);
    TextIO.ReadString(cid, buf);
    IF (Strings.Length(buf) = 2) & (buf[0] = 'h') & (buf[1] = 'i') THEN
      INC(score, 10)
    END;
    SeqFile.Close(cid)
  END;

  (* RndFile.EndPos must preserve ReadResult and NullChan must be valid. *)
  RndFile.OpenOld(rcid, '{path_str}', RndFile.read + RndFile.text, ores);
  IF (ores = RndFile.opened) & RndFile.IsRndFile(rcid) & ~StreamFile.IsStreamFile(rcid) THEN
    TextIO.ReadString(rcid, buf);
    savedRes := IOChan.ReadResult(rcid);
    ep := RndFile.EndPos(rcid);
    IF (ep = 2) & (IOChan.ReadResult(rcid) = savedRes) THEN
      INC(score, 10)
    END;
    RndFile.Close(rcid)
  END;
  IF StdChans.NullChan() # IOChan.InvalidChan() THEN
    TextIO.WriteString(StdChans.NullChan(), 'discarded');
    TextIO.ReadString(StdChans.NullChan(), buf);
    IF IOChan.ReadResult(StdChans.NullChan()) = endOfInput THEN
      INC(score, 10)
    END
  END;

  (* LongStr/RealStr range and long-string validation without trapping. *)
  LongStr.StrToReal('1.7976931348623157E308', lr, cres);
  IF (cres = strAllRight) & (lr > 1.79E308) THEN INC(score, 10) END;
  LongStr.StrToReal('2.0E308', lr, cres);
  IF cres = strOutOfRange THEN INC(score, 10) END;
  RealStr.StrToReal('2.0E308', r32, cres);
  IF cres = strOutOfRange THEN INC(score, 10) END;

  FOR i := 0 TO 135 DO longBad[i] := '0' END;
  longBad[136] := '1';
  longBad[137] := 'X';
  longBad[138] := 0C;
  LongStr.StrToReal(longBad, lr, cres);
  IF cres = strWrongFormat THEN INC(score, 10) END;

  (* LongMath round edge cases and domain errors. *)
  IF (LongMath.round(-2147483648.0) = MIN(INTEGER))
     & (LongMath.round(0.49999999999999994) = 0) THEN
    INC(score, 10)
  END;
  IF CatchPowerNegFrac() & CatchPowerZeroNeg() THEN INC(score, 10) END;

  (* LongComplexMath sin overflow type and tan saturation. *)
  z := LongComplexMath.tan(CMPLX(LONGCOMPLEX, 1.0, -750.0));
  IF CatchSinOverflowNotDiv() & (ABS(RE(z)) < 1.0E-12) & (ABS(IM(z) + 1.0) < 1.0E-12) THEN
    INC(score, 10)
  END;

  (* Processes self-switch leaves current runnable. *)
  pinfo := NIL;
  Processes.Switch(Processes.Me(), pinfo);
  Processes.Reschedule;
  INC(score, 10);

  HALT(score)
END StdlibAudit.
"
    );
    run_all_backends(&src, 120);
    let _ = std::fs::remove_file(&tmp_path);

    // VM with --track-pointers must allow coroutines to access variables on the main stack.
    let coro_src = "
MODULE CoroTrack;
IMPORT SYSTEM, COROUTINES;
VAR
  mainC, workerC: COROUTINES.COROUTINE;
  ws: ARRAY [0..16383] OF SYSTEM.LOC;
  target: POINTER TO INTEGER;
PROCEDURE Worker;
BEGIN
  target^ := target^ + 30;
  COROUTINES.TRANSFER(workerC, mainC)
END Worker;
VAR
  mainLocal: INTEGER;
BEGIN
  mainLocal := 12;
  target := SYSTEM.ADR(mainLocal);
  COROUTINES.NEWCOROUTINE(Worker, SYSTEM.ADR(ws), SIZE(ws), workerC, 0);
  COROUTINES.TRANSFER(mainC, workerC);
  HALT(mainLocal)
END CoroTrack.
";
    let prog = compile(coro_src).expect("compile coro track");
    let vm_exit = Vm::new(prog)
        .with_pointer_tracking()
        .run()
        .expect("VM --track-pointers with coroutine") as i32;
    assert_eq!(vm_exit, 42);
}

#[test]
fn exec_iso_wholeconv_realconv_longconv_srawio_and_complex_io() {
    let tmp_path = std::env::temp_dir().join(format!(
        "badc_m2_conv_complex_io_{}.txt",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&tmp_path);
    let path_str = tmp_path.to_str().unwrap().replace('\\', "/");

    let src = format!(
        "
MODULE IsoConvComplexDemo;
IMPORT ConvTypes, WholeConv, RealConv, LongConv,
       ComplexIO, LongComplexIO, SeqFile, IOChan, TextIO, Strings;
FROM IOConsts IMPORT ReadResults;

VAR
  score: INTEGER;
  st: ConvTypes.ScanState;
  cl: ConvTypes.ScanClass;
  cid: IOChan.ChanId;
  ores: SeqFile.OpenResults;
  z32: COMPLEX;
  z64: LONGCOMPLEX;
  buf: ARRAY [0..63] OF CHAR;
  s: ARRAY [0..15] OF CHAR;
  i, validCount: CARDINAL;
  lr: LONGREAL;
  r32: REAL;

PROCEDURE CatchWholeConv(str: ARRAY OF CHAR): BOOLEAN;
  VAR v: INTEGER;
BEGIN
  v := WholeConv.ValueInt(str);
  RETURN v = 99999
EXCEPT
  RETURN WholeConv.IsWholeConvException()
END CatchWholeConv;

PROCEDURE CatchCardConv(str: ARRAY OF CHAR): BOOLEAN;
  VAR v: CARDINAL;
BEGIN
  v := WholeConv.ValueCard(str);
  RETURN v = 99999
EXCEPT
  RETURN WholeConv.IsWholeConvException()
END CatchCardConv;

PROCEDURE CatchRealConv(str: ARRAY OF CHAR): BOOLEAN;
  VAR v: REAL;
BEGIN
  v := RealConv.ValueReal(str);
  RETURN v = 99.0
EXCEPT
  RETURN RealConv.IsRConvException()
END CatchRealConv;

PROCEDURE CatchLongConv(str: ARRAY OF CHAR): BOOLEAN;
  VAR v: LONGREAL;
BEGIN
  v := LongConv.ValueReal(str);
  RETURN v = 99.0
EXCEPT
  RETURN LongConv.IsRConvException()
END CatchLongConv;

BEGIN
  score := 0;

  (* WholeConv: ScanInt / ScanCard FSM, Format*, Value*, Length*, exceptions *)
  IF (WholeConv.FormatInt(' -42') = ConvTypes.strAllRight)
     & (WholeConv.FormatInt('99999999999') = ConvTypes.strOutOfRange)
     & (WholeConv.FormatInt('abc') = ConvTypes.strWrongFormat)
     & (WholeConv.FormatInt('   ') = ConvTypes.strEmpty)
     & (WholeConv.ValueInt(' -42') = -42)
     & (WholeConv.LengthInt(-42) = 3)
     & (WholeConv.ValueCard('4294967295') = MAX(CARDINAL))
     & (WholeConv.LengthCard(4294967295) = 10) THEN
    INC(score, 10)
  END;

  IF CatchWholeConv('bad') & CatchWholeConv('99999999999')
     & CatchCardConv('-1') & CatchCardConv('99999999999') THEN
    INC(score, 10)
  END;

  s := ' -123x';
  st := WholeConv.ScanInt;
  validCount := 0;
  FOR i := 0 TO 5 DO
    st(s[i], cl, st);
    IF cl = ConvTypes.valid THEN INC(validCount) END
  END;
  IF (validCount = 4) & (cl = ConvTypes.terminator) THEN INC(score, 10) END;

  (* RealConv & LongConv: ScanReal FSM, FormatReal, ValueReal, Length*, exceptions *)
  s := ' +1.5E-2!';
  st := RealConv.ScanReal;
  validCount := 0;
  FOR i := 0 TO 8 DO
    st(s[i], cl, st);
    IF cl = ConvTypes.valid THEN INC(validCount) END
  END;
  IF (validCount = 7) & (cl = ConvTypes.terminator) THEN INC(score, 10) END;

  r32 := RealConv.ValueReal(' 3.25');
  lr := LongConv.ValueReal('1.7976931348623157E308');
  IF (RealConv.FormatReal('2.0E308') = ConvTypes.strOutOfRange)
     & (LongConv.FormatReal('2.0E308') = ConvTypes.strOutOfRange)
     & (r32 > 3.2) & (r32 < 3.3) & (lr > 1.79E308)
     & (RealConv.LengthFixedReal(12.5, 2) = 5)
     & (LongConv.LengthFloatReal(1.25, 3) >= 7)
     & (LongConv.LengthEngReal(1250.0, 4) >= 7) THEN
    INC(score, 10)
  END;

  IF CatchRealConv('2.0E308') & CatchRealConv('nope')
     & CatchLongConv('2.0E308') & CatchLongConv('') THEN
    INC(score, 10)
  END;

  (* ComplexIO / LongComplexIO round-trip over SeqFile *)
  SeqFile.OpenWrite(cid, '{path_str}', SeqFile.write + SeqFile.old + SeqFile.text, ores);
  IF ores = SeqFile.opened THEN
    LongComplexIO.WriteComplex(cid, CMPLX(LONGCOMPLEX, 1.5, -2.25), 0);
    TextIO.WriteLn(cid);
    ComplexIO.WriteFixed(cid, CMPLX(COMPLEX, 3.5, 4.25), 2, 0);
    TextIO.WriteLn(cid);
    TextIO.WriteString(cid, '7.5');
    TextIO.WriteLn(cid);
    TextIO.WriteString(cid, '(2.0E308, 0.0)');
    TextIO.WriteLn(cid);
    SeqFile.Reread(cid);

    LongComplexIO.ReadComplex(cid, z64);
    IF (IOChan.ReadResult(cid) = allRight)
       & (ABS(RE(z64) - 1.5) < 1.0E-9) & (ABS(IM(z64) + 2.25) < 1.0E-9) THEN
      INC(score, 10)
    END;
    TextIO.SkipLine(cid);

    ComplexIO.ReadComplex(cid, z32);
    IF (IOChan.ReadResult(cid) = allRight)
       & (ABS(RE(z32) - 3.5) < 1.0E-5) & (ABS(IM(z32) - 4.25) < 1.0E-5) THEN
      INC(score, 10)
    END;
    TextIO.SkipLine(cid);

    LongComplexIO.ReadComplex(cid, z64);
    IF (IOChan.ReadResult(cid) = allRight)
       & (ABS(RE(z64) - 7.5) < 1.0E-9) & (IM(z64) = 0.0) THEN
      INC(score, 10)
    END;
    TextIO.SkipLine(cid);

    ComplexIO.ReadComplex(cid, z32);
    IF IOChan.ReadResult(cid) = outOfRange THEN
      INC(score, 10)
    END;
    SeqFile.Close(cid)
  END;

  HALT(score)
END IsoConvComplexDemo.
"
    );
    run_all_backends(&src, 100);
    let _ = std::fs::remove_file(&tmp_path);

    // SRawIO, SComplexIO, SLongComplexIO over standard channels via Vm stdio buffers.
    let stdio_src = "
MODULE StdRawComplex;
IMPORT SRawIO, SComplexIO, SLongComplexIO, SIOResult, STextIO, SYSTEM;
FROM IOConsts IMPORT ReadResults;
VAR
  tagIn, tagOut: ARRAY [0..3] OF CHAR;
  c32: COMPLEX;
  c64: LONGCOMPLEX;
  score: INTEGER;
BEGIN
  score := 0;
  SRawIO.Read(tagIn);
  IF (SIOResult.ReadResult() = allRight)
     & (tagIn[0] = 'M') & (tagIn[1] = '2') & (tagIn[2] = '!') & (tagIn[3] = 12C) THEN
    INC(score, 10)
  END;
  SComplexIO.ReadComplex(c32);
  IF (SIOResult.ReadResult() = allRight)
     & (ABS(RE(c32) - 2.5) < 1.0E-5) & (ABS(IM(c32) + 1.25) < 1.0E-5) THEN
    INC(score, 10)
  END;
  STextIO.SkipLine;
  SLongComplexIO.ReadComplex(c64);
  IF (SIOResult.ReadResult() = allRight)
     & (ABS(RE(c64) + 3.0) < 1.0E-9) & (ABS(IM(c64) - 4.5) < 1.0E-9) THEN
    INC(score, 10)
  END;
  tagOut := 'OK:';
  SRawIO.Write(tagOut);
  SComplexIO.WriteFixed(c32, 2, 0);
  SLongComplexIO.WriteFixed(c64, 1, 0);
  HALT(score)
END StdRawComplex.
";
    let stdio_prog = compile(stdio_src).expect("compile SRawIO/SComplexIO/SLongComplexIO");
    let (host, out_buf) = SharedBufHost::new("M2!\n(2.5, -1.25)\n(-3.0, 4.5)\n");
    let rc = Vm::with_host(stdio_prog, host).run().expect("run stdio vm") as i32;
    assert_eq!(rc, 30);
    let out_bytes = out_buf.borrow().clone();
    assert_eq!(out_bytes, b"OK:\0(2.50, -1.25)(-3.0, 4.5)");

    // CompileOptions::with_define / with_undefine select conditional pragma branches.
    let def_prog = compile_with_options(
        "
MODULE PragmaDefines;
CONST
<* IF MODE = 2 & ~DEFINED(BADC) THEN *>
  CODE = 42;
<* ELSE *>
  CODE = 1;
<* END *>
BEGIN
  HALT(CODE)
END PragmaDefines.
",
        CompileOptions::default()
            .with_define("MODE", "2")
            .with_undefine("BADC"),
    )
    .expect("compile with defines");
    assert_eq!(Vm::new(def_prog.clone()).run().expect("VM") as i32, 42);
    assert_eq!(jit_run(&def_prog, &[]).expect("JIT"), 42);
}

#[test]
fn exec_win32_dialect_extensions() {
    let def_src = r#"
DEFINITION MODULE ["StdCall"] FakeWin;
FROM SYSTEM IMPORT BOOL32, CARD16;
TYPE
  PCSTR = POINTER TO CHAR;
  WCHAR = CARD16;
CONST
  FLAG_A = 01h;
  FLAG_B = 04h;
  FLAG_C = 0ffh;
  TAG_A  = "hello";
  TAG_W  = ARRAY OF WCHAR {ORD('h'), ORD('i'), 0};
  TAG_N  = LEN(TAG_A);
PROCEDURE Check(s: PCSTR; VAR [NIL] out: CARDINAL; flags: CARDINAL): BOOL32;
END FakeWin.
"#;

    let impl_src = r#"
IMPLEMENTATION MODULE FakeWin;
FROM SYSTEM IMPORT BOOL32, CAST, ADDRESS;
PROCEDURE Check(s: PCSTR; VAR [NIL] out: CARDINAL; flags: CARDINAL): BOOL32;
VAR p: ADDRESS;
BEGIN
  p := CAST(ADDRESS, out);
  IF (s # NIL) & (s^ = 'A') & (flags = 5) THEN
    IF p # NIL THEN out := 99 END;
    RETURN CAST(BOOL32, 0100h)
  END;
  RETURN FALSE
END Check;
END FakeWin.
"#;

    let main_src = r#"
MODULE WinExtTest;
FROM SYSTEM IMPORT ADR, CAST, FILL, FUNC, BOOL32, CARD16;
FROM Storage IMPORT ALLOCATE, DEALLOCATE;
FROM FakeWin IMPORT FLAG_A, FLAG_B, FLAG_C, TAG_A, TAG_W, TAG_N, PCSTR;
IMPORT Strings;

TYPE
  IntArr = ARRAY [0..2] OF INTEGER;
  DynChars = POINTER TO ARRAY OF CHAR;
  DynInts = POINTER TO ARRAY OF INTEGER;

CONST
  C_BITS  = (0ffh BAND 0f0h) BOR 05h BXOR 01h;
  C_NOT   = BNOT 0FFFFFFF0h;
  C_INTS  = IntArr {10, 20, 30};
  C_OPEN  = ARRAY OF CARD16 {1, 2, 3, 4};

VAR
  side: INTEGER;

PROCEDURE Bump(n: INTEGER): INTEGER [EXPORT, OSCall];
BEGIN
  INC(side, n);
  RETURN side
END Bump;

PROCEDURE FillStr(VAR dst: ARRAY OF CHAR; src: ARRAY OF CHAR);
BEGIN
  Strings.Assign(src, dst)
END FillStr;

PROCEDURE Run(): INTEGER;
VAR
  score: INTEGER;
  a, b: CARDINAL;
  p: DynChars;
  ip: DynInts;
  raw: ARRAY [0..7] OF CHAR;
  b32: BOOL32;
  b8: BOOLEAN;
  arrLen: CARDINAL;
  s: BITSET;
BEGIN
  score := 0;
  side := 0;

  (* Bitwise BOR/BAND/BXOR/BNOT in CONST and runtime (integers and sets) *)
  a := 0aah;
  b := 00fh;
  IF (C_BITS = 0f4h) & ((C_NOT BAND 0ffh) = 0fh)
     & ((a BAND b) = 0ah) & ((a BOR b) = 0afh) & ((a BXOR b) = 0a5h)
     & (((BNOT b) BAND 0ffh) = 0f0h) THEN
    INC(score, 10)
  END;
  s := ({0, 2} BOR {1, 2}) BAND ({0, 1, 3} BXOR {3});
  IF s = {0, 1} THEN INC(score, 10) END;

  (* FUNC discard-return-value statement *)
  FUNC Bump(7);
  SYSTEM.FUNC Bump(5);
  IF side = 12 THEN INC(score, 10) END;

  (* POINTER TO ARRAY OF T + 2-arg NEW / indexing / VAR open array / DISPOSE *)
  NEW(p, 16);
  IF p # NIL THEN
    FILL(ADR(p^), CHR(0), 16);
    FillStr(p^, "Abc");
    IF (p^[0] = 'A') & (p^[1] = 'b') & (p^[2] = 'c') & (p^[3] = 0C) THEN
      INC(score, 10)
    END;
    DISPOSE(p);
    IF p = NIL THEN INC(score, 5) END
  END;

  NEW(ip, 4);
  IF ip # NIL THEN
    ip^[0] := 3; ip^[1] := 6; ip^[2] := 9; ip^[3] := 12;
    IF ip^[0] + ip^[1] + ip^[2] + ip^[3] = 30 THEN INC(score, 10) END;
    DISPOSE(ip)
  END;

  (* SYSTEM.FILL (including zero-length no-op) *)
  FILL(ADR(raw), CHR(65), SIZE(raw));
  FILL(ADR(raw), CHR(66), 0);
  IF (raw[0] = 'A') & (raw[7] = 'A') THEN INC(score, 10) END;

  (* LEN vs LENGTH, ARRAY OF T {...}, SIZE(const_array) *)
  arrLen := LEN(raw);
  IF (TAG_N = 6) & (LENGTH(TAG_A) = 5) & (LEN(TAG_A) = 6)
     & (LEN(TAG_W) = 3) & (arrLen = 8)
     & (SIZE(C_INTS) = 12) & (SIZE(C_OPEN) = 8) & (FLAG_C = 255) THEN
    INC(score, 10)
  END;

  (* BOOL32 condition + narrowing normalization (0x100 -> TRUE) + StringLit -> PCSTR *)
  b32 := CAST(BOOL32, 0100h);
  b8 := b32;
  IF b32 & b8 & (b32 = TRUE) THEN INC(score, 10) END;
  IF (FLAG_A BOR FLAG_B) = 5 THEN INC(score, 5) END;
  (* Verify PCSTR accepts string literals directly *)
  IF CAST(PCSTR, ADR(raw)) # NIL THEN INC(score, 10) END;

  RETURN score
END Run;

BEGIN
  HALT(Run())
END WinExtTest.
"#;

    let prog = compile_modules(&[def_src], &[impl_src], main_src, CompileOptions::default())
        .expect("compile the Win32 dialect extensions");
    assert_eq!(Vm::new(prog.clone()).run().expect("VM") as i32, 100);
    assert_eq!(jit_run(&prog, &[]).expect("JIT -O0"), 100);
    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O");
        assert_eq!(jit_opt, 100);
    }

    // Passing dereferenced POINTER TO ARRAY OF T by value to a Modula-2 proc is rejected.
    let bad_byval = "
MODULE BadDynByVal;
TYPE P = POINTER TO ARRAY OF CHAR;
PROCEDURE Take(s: ARRAY OF CHAR); BEGIN END Take;
VAR p: P;
BEGIN
  Take(p^)
END BadDynByVal.
";
    assert!(compile(bad_byval).is_err());

    // Passing NIL to a regular (non-[NIL]) VAR parameter is still rejected.
    let bad_var_nil = "
MODULE BadVarNil;
PROCEDURE P(VAR x: CARDINAL); BEGIN x := 1 END P;
BEGIN
  P(NIL)
END BadVarNil.
";
    assert!(compile(bad_var_nil).is_err());

    // VAR [NIL] in a foreign C definition module accepts both NIL and a VAR lvalue.
    let foreign_def = r#"
DEFINITION MODULE ["StdCall"] ForeignNil;
FROM SYSTEM IMPORT BOOL32;
TYPE PCSTR = POINTER TO CHAR;
PROCEDURE Probe(s: PCSTR; VAR [NIL] out: CARDINAL): BOOL32;
END ForeignNil.
"#;
    let foreign_use = r#"
MODULE UseForeignNil;
FROM ForeignNil IMPORT Probe;
VAR
  x: CARDINAL;
  buf: ARRAY [0..7] OF CHAR;
BEGIN
  buf := "ok";
  IF Probe("hi", NIL) THEN END;
  IF Probe(buf, x) THEN END
END UseForeignNil.
"#;
    let _ = compile_modules(&[foreign_def], &[], foreign_use, CompileOptions::default())
        .expect("compile foreign VAR [NIL] and PCSTR string/array args");
}

#[test]
fn exec_char_open_array_and_sized_int_aliases() {
    let src = r#"
MODULE CharOpenAndSized;
IMPORT Strings, WholeStr;
FROM ConvTypes IMPORT ConvResults;

TYPE
  UpperCh = ['A'..'Z'];
  Holder = RECORD
    c: CHAR;
  END;

PROCEDURE InspectVal(s: ARRAY OF CHAR): INTEGER;
BEGIN
  RETURN VAL(INTEGER, HIGH(s)) * 1000 + VAL(INTEGER, LENGTH(s)) * 100 + VAL(INTEGER, ORD(s[0]))
END InspectVal;

PROCEDURE WriteFirst(VAR dst: ARRAY OF CHAR; ch: CHAR);
BEGIN
  IF HIGH(dst) = 0 THEN
    dst[0] := ch
  END
END WriteFirst;

PROCEDURE TestShadow(): INTEGER;
VAR
  CARDINAL16: INTEGER;
BEGIN
  CARDINAL16 := 77;
  RETURN CARDINAL16
END TestShadow;

PROCEDURE Run(): INTEGER;
VAR
  score: INTEGER;
  ch, nul, outCh: CHAR;
  sub: UpperCh;
  h: Holder;
  buf: ARRAY [0..7] OF CHAR;
  num: CARDINAL;
  cres: ConvResults;
  i8: INTEGER8;
  i16: INTEGER16;
  i32: INTEGER32;
  i64: INTEGER64;
  c8: CARDINAL8;
  c16: CARDINAL16;
  c32: CARDINAL32;
  c64: CARDINAL64;
BEGIN
  score := 0;

  (* Value ARRAY OF CHAR from CHAR var, NUL var, array elem, field, subrange, rvalue expr *)
  ch := 'A';
  nul := 0C;
  sub := 'Z';
  h.c := 'M';
  buf := "S5xy";
  IF InspectVal(ch) = 165 THEN INC(score, 10) END;
  IF InspectVal(nul) = 0 THEN INC(score, 10) END;
  IF InspectVal(buf[1]) = 153 THEN INC(score, 10) END;
  IF InspectVal(h.c) = 177 THEN INC(score, 10) END;
  IF InspectVal(sub) = 190 THEN INC(score, 10) END;
  IF InspectVal(CHR(66)) = 166 THEN INC(score, 10) END;
  IF InspectVal(CAP('k')) = 175 THEN INC(score, 5) END;

  (* WholeStr.StrToCard on a single CHAR array element *)
  WholeStr.StrToCard(buf[1], num, cres);
  IF (cres = strAllRight) & (num = 5) THEN INC(score, 10) END;

  (* VAR ARRAY OF CHAR from CHAR var and array elem (as in RegularExpressions.StrSeg) *)
  outCh := ' ';
  WriteFirst(outCh, 'Q');
  IF outCh = 'Q' THEN INC(score, 5) END;
  Strings.Extract("abcdef", 3, 1, outCh);
  IF outCh = 'd' THEN INC(score, 5) END;
  WriteFirst(buf[2], '9');
  IF (buf[0] = 'S') & (buf[1] = '5') & (buf[2] = '9') & (buf[3] = 'y') THEN INC(score, 5) END;

  (* Pervasive fixed-width integer/cardinal aliases + local shadowing *)
  i8 := -5; i16 := -1000; i32 := -100000; i64 := -1000000;
  c8 := 200; c16 := 50000; c32 := 100000; c64 := 200000;
  IF (SIZE(i8) = 1) & (SIZE(i16) = 2) & (SIZE(i32) = 4) & (SIZE(i64) = 8)
     & (SIZE(c8) = 1) & (SIZE(c16) = 2) & (SIZE(c32) = 4) & (SIZE(c64) = 8)
     & (i8 = -5) & (i16 = -1000) & (c16 = 50000) & (TestShadow() = 77) THEN
    INC(score, 10)
  END;

  RETURN score
END Run;

BEGIN
  HALT(Run())
END CharOpenAndSized.
"#;

    let prog = compile(src).expect("compile CharOpenAndSized");
    assert_eq!(Vm::new(prog.clone()).run().expect("VM") as i32, 100);
    assert_eq!(jit_run(&prog, &[]).expect("JIT -O0"), 100);
    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O");
        assert_eq!(jit_opt, 100);
    }

    // Negative checks: rvalue CHAR cannot bind to VAR ARRAY OF CHAR; subrange CHAR cannot bind to VAR ARRAY OF CHAR;
    // INTEGER cannot bind to ARRAY OF CHAR; CHAR cannot bind to 2D ARRAY OF ARRAY OF CHAR.
    for bad in [
        "MODULE Bad1; PROCEDURE P(VAR s: ARRAY OF CHAR); BEGIN END P; BEGIN P(CHR(65)) END Bad1.",
        "MODULE Bad2; TYPE U = ['A'..'Z']; PROCEDURE P(VAR s: ARRAY OF CHAR); BEGIN END P; VAR u: U; BEGIN P(u) END Bad2.",
        "MODULE Bad3; PROCEDURE P(s: ARRAY OF CHAR); BEGIN END P; VAR x: INTEGER; BEGIN P(x) END Bad3.",
        "MODULE Bad4; PROCEDURE P(s: ARRAY OF ARRAY OF CHAR); BEGIN END P; VAR c: CHAR; BEGIN P(c) END Bad4.",
    ] {
        assert!(compile(bad).is_err(), "expected sema rejection for: {bad}");
    }
}

#[test]
fn exec_iolink_termfile_stdchans_redirect_and_iochan_extensions() {
    let dev_def = r#"
DEFINITION MODULE MemChan;
IMPORT IOChan, ChanConsts;

PROCEDURE Open(VAR cid: IOChan.ChanId; VAR res: ChanConsts.OpenResults);
PROCEDURE Close(VAR cid: IOChan.ChanId);
PROCEDURE IsMemChan(cid: IOChan.ChanId): BOOLEAN;
PROCEDURE OpenPartial(VAR cid: IOChan.ChanId);
PROCEDURE ClosePartial(VAR cid: IOChan.ChanId);
PROCEDURE TriggerWrongDevPtr(cid: IOChan.ChanId);
PROCEDURE TriggerWrongUnMake(cid: IOChan.ChanId);
PROCEDURE TriggerSkipAtEnd(cid: IOChan.ChanId);
PROCEDURE FlushCount(cid: IOChan.ChanId): CARDINAL;

END MemChan.
"#;

    let dev_imp = r#"
IMPLEMENTATION MODULE MemChan;
FROM SYSTEM IMPORT ADDRESS, CAST;
FROM Storage IMPORT ALLOCATE, DEALLOCATE;
IMPORT IOChan, IOLink, IOConsts, ChanConsts, Strings;

CONST
  CAP = 512;

TYPE
  BytePtr = POINTER TO CHAR;
  BufPtr = POINTER TO BufRec;
  BufRec = RECORD
    data: ARRAY [0..CAP - 1] OF CHAR;
    len: CARDINAL;
    pos: CARDINAL;
    flushes: CARDINAL;
  END;

VAR
  memDid, otherDid: IOLink.DeviceId;

PROCEDURE DoLook(p: IOLink.DeviceTablePtr; VAR ch: CHAR; VAR res: IOConsts.ReadResults);
  VAR b: BufPtr;
BEGIN
  b := p^.cd;
  IF b^.pos >= b^.len THEN
    res := IOConsts.endOfInput
  ELSIF (b^.data[b^.pos] = 12C) OR (b^.data[b^.pos] = 15C) THEN
    res := IOConsts.endOfLine
  ELSE
    ch := b^.data[b^.pos];
    res := IOConsts.allRight
  END;
  p^.result := res
END DoLook;

PROCEDURE DoSkip(p: IOLink.DeviceTablePtr);
  VAR b: BufPtr;
BEGIN
  b := p^.cd;
  IF b^.pos >= b^.len THEN
    p^.result := IOConsts.endOfInput;
    IOLink.RAISEdevException(p^.cid, p^.did, IOChan.skipAtEnd, "mem skip at end")
  END;
  INC(b^.pos);
  p^.result := IOConsts.allRight
END DoSkip;

PROCEDURE DoSkipLook(p: IOLink.DeviceTablePtr; VAR ch: CHAR; VAR res: IOConsts.ReadResults);
BEGIN
  DoSkip(p);
  DoLook(p, ch, res)
END DoSkipLook;

PROCEDURE DoWriteLn(p: IOLink.DeviceTablePtr);
  VAR b: BufPtr;
BEGIN
  b := p^.cd;
  IF b^.len < CAP THEN
    b^.data[b^.len] := 12C;
    INC(b^.len)
  END
END DoWriteLn;

PROCEDURE DoTextRead(p: IOLink.DeviceTablePtr; to: ADDRESS; maxChars: CARDINAL; VAR charsRead: CARDINAL);
  VAR ch: CHAR; res: IOConsts.ReadResults; bp: BytePtr; addr: LONGCARD;
BEGIN
  charsRead := 0;
  addr := CAST(LONGCARD, to);
  DoLook(p, ch, res);
  WHILE (charsRead < maxChars) & (res = IOConsts.allRight) DO
    bp := CAST(BytePtr, addr + VAL(LONGCARD, charsRead));
    bp^ := ch;
    INC(charsRead);
    IF charsRead < maxChars THEN
      DoSkipLook(p, ch, res)
    ELSE
      DoSkip(p)
    END
  END
END DoTextRead;

PROCEDURE DoTextWrite(p: IOLink.DeviceTablePtr; from: ADDRESS; charsToWrite: CARDINAL);
  VAR b: BufPtr; i: CARDINAL; bp: BytePtr; addr: LONGCARD;
BEGIN
  b := p^.cd;
  addr := CAST(LONGCARD, from);
  i := 0;
  WHILE (i < charsToWrite) & (b^.len < CAP) DO
    bp := CAST(BytePtr, addr + VAL(LONGCARD, i));
    b^.data[b^.len] := bp^;
    INC(b^.len);
    INC(i)
  END
END DoTextWrite;

PROCEDURE DoRawRead(p: IOLink.DeviceTablePtr; to: ADDRESS; maxLocs: CARDINAL; VAR locsRead: CARDINAL);
  VAR b: BufPtr; bp: BytePtr; addr: LONGCARD;
BEGIN
  b := p^.cd;
  locsRead := 0;
  addr := CAST(LONGCARD, to);
  WHILE (locsRead < maxLocs) & (b^.pos < b^.len) DO
    bp := CAST(BytePtr, addr + VAL(LONGCARD, locsRead));
    bp^ := b^.data[b^.pos];
    INC(b^.pos);
    INC(locsRead)
  END;
  IF locsRead > 0 THEN
    p^.result := IOConsts.allRight
  ELSE
    p^.result := IOConsts.endOfInput
  END
END DoRawRead;

PROCEDURE DoRawWrite(p: IOLink.DeviceTablePtr; from: ADDRESS; locsToWrite: CARDINAL);
BEGIN
  DoTextWrite(p, from, locsToWrite)
END DoRawWrite;

PROCEDURE DoGetName(p: IOLink.DeviceTablePtr; VAR s: ARRAY OF CHAR);
BEGIN
  Strings.Assign("MemChan0", s)
END DoGetName;

PROCEDURE DoReset(p: IOLink.DeviceTablePtr);
  VAR b: BufPtr;
BEGIN
  b := p^.cd;
  b^.pos := 0;
  p^.result := IOConsts.notKnown
END DoReset;

PROCEDURE DoFlush(p: IOLink.DeviceTablePtr);
  VAR b: BufPtr;
BEGIN
  b := p^.cd;
  INC(b^.flushes)
END DoFlush;

PROCEDURE DoFree(p: IOLink.DeviceTablePtr);
  VAR b: BufPtr;
BEGIN
  b := p^.cd;
  DISPOSE(b);
  p^.cd := NIL
END DoFree;

PROCEDURE Open(VAR cid: IOChan.ChanId; VAR res: ChanConsts.OpenResults);
  VAR p: IOLink.DeviceTablePtr; b: BufPtr;
BEGIN
  IOLink.MakeChan(memDid, cid);
  IF cid = IOChan.InvalidChan() THEN
    res := ChanConsts.outOfChans;
    RETURN
  END;
  p := IOLink.DeviceTablePtrValue(cid, memDid, IOChan.notAvailable, "bad");
  NEW(b);
  b^.len := 0;
  b^.pos := 0;
  b^.flushes := 0;
  p^.cd := b;
  p^.errNum := 42;
  p^.flags := ChanConsts.read + ChanConsts.write + ChanConsts.text + ChanConsts.raw;
  p^.doLook := DoLook;
  p^.doSkip := DoSkip;
  p^.doSkipLook := DoSkipLook;
  p^.doLnWrite := DoWriteLn;
  p^.doTextRead := DoTextRead;
  p^.doTextWrite := DoTextWrite;
  p^.doRawRead := DoRawRead;
  p^.doRawWrite := DoRawWrite;
  p^.doGetName := DoGetName;
  p^.doReset := DoReset;
  p^.doFlush := DoFlush;
  p^.doFree := DoFree;
  res := ChanConsts.opened
END Open;

PROCEDURE Close(VAR cid: IOChan.ChanId);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF IOLink.IsDevice(cid, memDid) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doFree(p);
    IOLink.UnMakeChan(memDid, cid)
  END
END Close;

PROCEDURE IsMemChan(cid: IOChan.ChanId): BOOLEAN;
BEGIN
  RETURN IOLink.IsDevice(cid, memDid)
END IsMemChan;

PROCEDURE OpenPartial(VAR cid: IOChan.ChanId);
BEGIN
  IOLink.MakeChan(otherDid, cid)
END OpenPartial;

PROCEDURE ClosePartial(VAR cid: IOChan.ChanId);
BEGIN
  IOLink.UnMakeChan(otherDid, cid)
END ClosePartial;

PROCEDURE TriggerWrongDevPtr(cid: IOChan.ChanId);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  p := IOLink.DeviceTablePtrValue(cid, otherDid, IOChan.softDeviceError, "wrong device ptr")
END TriggerWrongDevPtr;

PROCEDURE TriggerWrongUnMake(cid: IOChan.ChanId);
BEGIN
  IOLink.UnMakeChan(otherDid, cid)
END TriggerWrongUnMake;

PROCEDURE TriggerSkipAtEnd(cid: IOChan.ChanId);
BEGIN
  IOChan.Skip(cid)
END TriggerSkipAtEnd;

PROCEDURE FlushCount(cid: IOChan.ChanId): CARDINAL;
  VAR p: IOLink.DeviceTablePtr; b: BufPtr;
BEGIN
  p := CAST(IOLink.DeviceTablePtr, cid);
  b := p^.cd;
  RETURN b^.flushes
END FlushCount;

BEGIN
  IOLink.AllocateDeviceId(memDid);
  IOLink.AllocateDeviceId(otherDid)
END MemChan.
"#;

    let main_src = r#"
MODULE TestIOLinkAll;
FROM SYSTEM IMPORT LOC;
IMPORT IOChan, IOLink, IOConsts, ChanConsts, StdChans, TermFile,
       TextIO, WholeIO, LongIO, LongComplexIO, RawIO, IOResult,
       STextIO, SWholeIO, SIOResult, Strings, EXCEPTIONS, MemChan;

PROCEDURE CatchNotAvail(cid: IOChan.ChanId): BOOLEAN;
  VAR ch: CHAR; res: IOConsts.ReadResults;
BEGIN
  IOChan.Look(cid, ch, res);
  RETURN FALSE
EXCEPT
  RETURN IOChan.IsChanException() & IOLink.IsIOException()
         & (IOChan.ChanException() = IOChan.notAvailable)
         & (IOLink.IOException() = IOChan.notAvailable)
END CatchNotAvail;

PROCEDURE CatchWrongPtr(cid: IOChan.ChanId): BOOLEAN;
BEGIN
  MemChan.TriggerWrongDevPtr(cid);
  RETURN FALSE
EXCEPT
  RETURN IOChan.IsChanException() & (IOChan.ChanException() = IOChan.softDeviceError)
END CatchWrongPtr;

PROCEDURE CatchWrongUnMake(cid: IOChan.ChanId): BOOLEAN;
BEGIN
  MemChan.TriggerWrongUnMake(cid);
  RETURN FALSE
EXCEPT
  RETURN IOChan.IsChanException() & (IOChan.ChanException() = IOChan.wrongDevice)
END CatchWrongUnMake;

PROCEDURE CatchSkipAtEnd(cid: IOChan.ChanId): BOOLEAN;
  VAR msg: ARRAY [0..63] OF CHAR;
BEGIN
  MemChan.TriggerSkipAtEnd(cid);
  RETURN FALSE
EXCEPT
  EXCEPTIONS.GetMessage(msg);
  RETURN IOChan.IsChanException()
         & (IOChan.ChanException() = IOChan.skipAtEnd)
         & Strings.Equal(msg, "mem skip at end")
END CatchSkipAtEnd;

PROCEDURE Run(): INTEGER;
VAR
  score: INTEGER;
  mc, part, tty: IOChan.ChanId;
  ores: ChanConsts.OpenResults;
  line, tok, name: ARRAY [0..63] OF CHAR;
  iv: INTEGER;
  cv: CARDINAL;
  rv: LONGREAL;
  zv: LONGCOMPLEX;
  rawOut, rawIn: ARRAY [0..3] OF LOC;
  ch: CHAR;
BEGIN
  score := 0;

  (* 1. Open custom IOLink device, verify identity, flags, name, DeviceError *)
  MemChan.Open(mc, ores);
  IOChan.GetName(mc, name);
  IF (ores = ChanConsts.opened) & MemChan.IsMemChan(mc)
     & ~MemChan.IsMemChan(StdChans.StdOutChan())
     & ~MemChan.IsMemChan(IOChan.InvalidChan())
     & (IOChan.DeviceError(mc) = 42)
     & (ChanConsts.textFlag IN IOChan.CurrentFlags(mc))
     & Strings.Equal(name, "MemChan0") THEN
    INC(score, 10)
  END;

  (* 2. Redirect StdChans InChan/OutChan to MemChan and write via STextIO/SWholeIO/LongIO/LongComplexIO *)
  StdChans.SetOutChan(mc);
  StdChans.SetInChan(mc);
  STextIO.WriteString("hello world");
  STextIO.WriteLn;
  SWholeIO.WriteInt(-123, 5);
  STextIO.WriteChar(' ');
  SWholeIO.WriteCard(456, 0);
  STextIO.WriteLn;
  LongIO.WriteFixed(mc, 3.25, 2, 0);
  STextIO.WriteLn;
  LongComplexIO.WriteComplex(mc, CMPLX(LONGCOMPLEX, 1.5, -2.5), 0);
  STextIO.WriteLn;
  StdChans.Synchronize;

  (* Verify StdOutChan/StdInChan/StdErrChan are distinct and untouched by redirection *)
  IF (StdChans.OutChan() = mc) & (StdChans.InChan() = mc)
     & (StdChans.StdOutChan() # mc) & (StdChans.StdOutChan() # StdChans.StdErrChan())
     & (MemChan.FlushCount(mc) >= 1) THEN
    INC(score, 10)
  END;

  (* 3. Reset and read everything back through STextIO/SWholeIO/SIOResult/LongIO/LongComplexIO *)
  IOChan.Reset(mc);
  STextIO.ReadToken(tok);
  STextIO.ReadRestLine(line);
  IF (SIOResult.ReadResult() = IOConsts.allRight)
     & Strings.Equal(tok, "hello") & Strings.Equal(line, " world") THEN
    INC(score, 10)
  END;
  STextIO.SkipLine;

  SWholeIO.ReadInt(iv);
  SWholeIO.ReadCard(cv);
  IF (SIOResult.ReadResult() = IOConsts.allRight) & (iv = -123) & (cv = 456) THEN
    INC(score, 10)
  END;
  STextIO.SkipLine;

  LongIO.ReadReal(mc, rv);
  IF (IOResult.ReadResult(mc) = IOConsts.allRight) & (rv > 3.24) & (rv < 3.26) THEN
    INC(score, 10)
  END;
  TextIO.SkipLine(mc);

  LongComplexIO.ReadComplex(mc, zv);
  IF (IOResult.ReadResult(mc) = IOConsts.allRight)
     & (RE(zv) > 1.49) & (RE(zv) < 1.51)
     & (IM(zv) < -2.49) & (IM(zv) > -2.51) THEN
    INC(score, 10)
  END;
  TextIO.SkipLine(mc);

  (* Now at end of input -> Skip raises skipAtEnd via IOLink.RAISEdevException *)
  IF CatchSkipAtEnd(mc) THEN INC(score, 10) END;

  (* Restore standard channels *)
  StdChans.SetOutChan(StdChans.StdOutChan());
  StdChans.SetInChan(StdChans.StdInChan());
  StdChans.SetErrChan(StdChans.StdErrChan());

  (* 4. RawIO round-trip on MemChan *)
  MemChan.Close(mc);
  IF (mc = IOChan.InvalidChan()) & ~MemChan.IsMemChan(mc) THEN INC(score, 5) END;
  MemChan.Open(mc, ores);
  rawOut[0] := VAL(LOC, 65); rawOut[1] := VAL(LOC, 66);
  rawOut[2] := VAL(LOC, 67); rawOut[3] := VAL(LOC, 68);
  RawIO.Write(mc, rawOut);
  IOChan.Reset(mc);
  RawIO.Read(mc, rawIn);
  IF (IOResult.ReadResult(mc) = IOConsts.allRight)
     & (rawIn[0] = rawOut[0]) & (rawIn[3] = rawOut[3]) THEN
    INC(score, 5)
  END;

  (* 5. IOLink exception paths: default notAvailable, wrong DeviceTablePtrValue, wrong UnMakeChan *)
  MemChan.OpenPartial(part);
  IOChan.GetName(part, name);
  IF Strings.Equal(name, "")
     & CatchNotAvail(part)
     & CatchWrongPtr(mc)
     & CatchWrongUnMake(mc) THEN
    INC(score, 10)
  END;
  MemChan.ClosePartial(part);
  MemChan.Close(mc);

  (* 6. TermFile + built-in StdChans GetName *)
  TermFile.Open(tty, TermFile.read + TermFile.write, ores);
  IOChan.GetName(tty, name);
  IF (ores = ChanConsts.opened) & TermFile.IsTermFile(tty)
     & ~TermFile.IsTermFile(StdChans.StdOutChan())
     & (ChanConsts.interactiveFlag IN IOChan.CurrentFlags(tty))
     & (ChanConsts.textFlag IN IOChan.CurrentFlags(tty))
     & Strings.Equal(name, "terminal") THEN
    INC(score, 5)
  END;
  TermFile.Close(tty);
  IOChan.GetName(StdChans.StdErrChan(), name);
  IOChan.SetReadResult(StdChans.NullChan(), IOConsts.endOfInput);
  IF ~TermFile.IsTermFile(tty) & (tty = IOChan.InvalidChan())
     & Strings.Equal(name, "stderr")
     & (IOChan.ReadResult(StdChans.NullChan()) = IOConsts.endOfInput) THEN
    INC(score, 5)
  END;

  (* Avoid unused var warning *)
  ch := 'x';
  IF ch # 'x' THEN RETURN 0 END;
  RETURN score
END Run;

BEGIN
  HALT(Run())
END TestIOLinkAll.
"#;

    let prog = compile_modules(&[dev_def], &[dev_imp], main_src, CompileOptions::default())
        .expect("compile IOLink / TermFile / StdChans / IOChan test");
    assert_eq!(Vm::new(prog.clone()).run().expect("VM") as i32, 100);
    assert_eq!(jit_run(&prog, &[]).expect("JIT -O0"), 100);
    #[cfg(feature = "optimizer")]
    {
        let opts = NativeOptions::new().with_optimize().with_verify_ssa();
        let jit_opt = jit_run_with_options(&prog, &[], opts, &mut |_| {}).expect("JIT -O");
        assert_eq!(jit_opt, 100);
    }

    // Regression test for data_align_marks / Symbol.data_align on native Mach-O & ELF codegen
    // when exceptions + strings + globals are repacked in .data.
    #[cfg(feature = "optimizer")]
    {
        use crate::badc_codegen::Target;
        for target in [Target::MacOSAarch64, Target::LinuxAarch64, Target::LinuxX64] {
            let tprog = compile_modules(
                &[dev_def],
                &[dev_imp],
                main_src,
                CompileOptions::for_target(target),
            )
            .unwrap_or_else(|e| panic!("compile IOLink native for {target:?} failed: {e:?}"));
            let opts = NativeOptions::new().with_optimize().with_verify_ssa();
            let bytes = crate::emit_native_with_options(&tprog, target, opts)
                .unwrap_or_else(|e| panic!("emit IOLink native for {target:?} failed: {e}"));
            assert!(!bytes.is_empty(), "empty native binary for {target:?}");
        }
    }
}

/// A type transfer between a record and a scalar of its size reinterprets
/// the bytes.
#[test]
fn exec_type_transfer_to_a_record_of_the_same_size() {
    let src = "
MODULE T;
TYPE R = RECORD f: INTEGER END;
VAR r: R; i: INTEGER;
BEGIN
  i := 42;
  r := R(i);
  HALT(r.f)
END T.
";
    run_all_backends(src, 42);
}

/// Variables are zero-filled storage the image does not hold, so a large one
/// costs no memory to compile; one past the largest object is diagnosed.
#[test]
fn a_large_variable_is_zero_filled_storage() {
    let big = "MODULE M; VAR a: ARRAY [0..1073741823] OF CHAR; BEGIN a[0] := 'x' END M.";
    let prog = compile(big).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(prog.data.len() < 1 << 20, "{}", prog.data.len());
    assert!(prog.zero_fill_len >= 1 << 30, "{}", prog.zero_fill_len);
    let huge = "MODULE M; VAR a: ARRAY [0..4000000000000000000] OF CHAR; END M.";
    let errs = compile(huge).expect_err("past the largest object");
    assert!(
        errs.iter().any(|e| e.message.contains("exceeds")),
        "{errs:?}"
    );
}

#[test]
fn gm2_math_imports_keep_the_declared_precision() {
    let src = r#"MODULE Maths;
IMPORT Builtins, cbuiltin, libm, SMathLib0;
VAR s: SHORTREAL; r: REAL; l: LONGREAL;
BEGIN
  s := 2.75;
  IF (SMathLib0.entier(s) # 2) OR (SMathLib0.entier(-s) # -3) THEN HALT(1) END;
  IF SMathLib0.sqrt(9.0) # 3.0 THEN HALT(2) END;
  r := Builtins.sin(0.0) + cbuiltin.cos(0.0);
  IF (r # 1.0) OR (cbuiltin.fabsf(-s) # s) THEN HALT(3) END;
  l := libm.powl(10.0, 2.0);
  IF ABS(Builtins.log10l(l) - 2.0) > 0.000001 THEN HALT(4) END;
  IF (cbuiltin.sinl(0.0) # 0.0) OR (Builtins.fabsl(-l) # l) THEN HALT(5) END;
  HALT(42)
END Maths."#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
    }
}

#[test]
fn bundled_long_double_math_requires_a_gnu_dialect() {
    let src = "MODULE T; FROM Builtins IMPORT sinl; END T.";
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::for_target(crate::Target::LinuxX64).with_dialect(dialect);
        let errors = compile_with_options(src, opts).expect_err("LONGREAL uses binary64");
        assert!(
            errors.iter().any(|e| e.message.contains("sinl")),
            "{errors:?}"
        );
    }
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Pim);
    compile_with_options(src, opts.clone().with_stdlib(false)).expect_err("no bundled Builtins");
    let def = "DEFINITION MODULE Builtins; CONST id = 42; END Builtins.";
    let main = "MODULE T; IMPORT Builtins; BEGIN HALT(Builtins.id) END T.";
    run_program(
        compile_modules(&[def], &[], main, opts).expect("user module"),
        42,
    );
}

#[test]
fn gm2_runtime_length_observes_nul_and_the_array_bound() {
    let src = r#"MODULE Bounded;
FROM M2RTS IMPORT Length;
VAR text: ARRAY [1..4] OF CHAR;
BEGIN
  text := "four";
  IF Length(text) # 4 THEN HALT(1) END;
  text[2] := 0C;
  IF Length(text) # 1 THEN HALT(2) END;
  IF (Length("") # 0) OR (Length("hello") # 5) THEN HALT(3) END;
  HALT(42)
END Bounded."#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
    }
    let opts = CompileOptions::default().with_stdlib(false);
    compile_with_options(src, opts).expect_err("Length needs M2RTS");
}

/// The modules with GNU Modula-2's base library interfaces: number and
/// string conversions, a redirected `StdIO` output, `FIO` files and the C
/// library through `libc`.
#[test]
fn exec_base_library_modules() {
    let dir = std::env::temp_dir().join(format!("badc_m2_baselib_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("fio.txt").to_str().unwrap().replace('\\', "/");
    let missing = dir.join("missing.txt").to_str().unwrap().replace('\\', "/");
    let src = alloc::format!(
        "
MODULE BaseLibs;
FROM SYSTEM IMPORT ADR;
FROM NumberIO IMPORT CardToStr, IntToStr, HexToStr, BinToStr, StrToInt, StrToCard, StrToHex;
FROM FpuIO IMPORT StrToLongReal, RealToStr, LongIntToStr, StrToLongInt;
FROM StrLib IMPORT StrConCat, StrLen, StrEqual, StrLess, IsSubString, StrRemoveWhitePrefix;
FROM StrIO IMPORT WriteString;
FROM StdIO IMPORT PushOutput, PopOutput;
IMPORT FIO, libc;

VAR
  a: ARRAY [0..63] OF CHAR;
  i: INTEGER;
  c, count: CARDINAL;
  r: LONGREAL;
  l: LONGINT;
  f: FIO.File;

PROCEDURE Count(ch: CHAR);
BEGIN
  INC(count)
END Count;

PROCEDURE Check(ok: BOOLEAN; n: CARDINAL);
BEGIN
  IF NOT ok THEN HALT(n) END
END Check;

BEGIN
  CardToStr(123, 5, a); Check(StrEqual(a, '  123'), 1);
  IntToStr(-45, 4, a); Check(StrEqual(a, ' -45'), 2);
  HexToStr(255, 4, a); Check(StrEqual(a, '00FF'), 3);
  BinToStr(5, 0, a); Check(StrEqual(a, '101'), 4);
  StrToInt('  -321x', i); Check(i = -321, 5);
  StrToCard('n=77', c); Check(c = 77, 6);
  StrToHex('ff', c); Check(c = 255, 7);
  StrConCat('ab', 'cd', a); Check(StrEqual(a, 'abcd') AND (StrLen(a) = 4), 8);
  Check(StrLess('abc', 'abd') AND StrLess('ab', 'abc') AND NOT StrLess('b', 'a'), 9);
  Check(IsSubString('hello world', 'o w') AND NOT IsSubString('abc', 'abd'), 10);
  StrRemoveWhitePrefix('   xy', a); Check(StrEqual(a, 'xy'), 11);
  StrToLongReal(' 2.5e1 ', r); Check(r = 25.0, 12);
  RealToStr(3.14159, 8, 2, a); Check(StrEqual(a, '    3.14'), 13);
  StrToLongInt('-9000000000', l); Check(l = -9000000000, 14);
  LongIntToStr(-12, 4, a); Check(StrEqual(a, ' -12'), 15);
  count := 0;
  PushOutput(Count);
  WriteString('hidden');
  PopOutput;
  Check(count = 6, 16);
  f := FIO.OpenToWrite('{path}');
  Check(FIO.IsNoError(f), 17);
  FIO.WriteString(f, 'line one');
  FIO.WriteLine(f);
  FIO.WriteCardinal(f, 4660);
  FIO.Close(f);
  Check(FIO.Exists('{path}') AND NOT FIO.Exists('{missing}'), 18);
  f := FIO.OpenToRead('{path}');
  FIO.ReadString(f, a); Check(StrEqual(a, 'line one') AND FIO.WasEOLN(f), 19);
  Check(FIO.ReadCardinal(f) = 4660, 20);
  Check((FIO.ReadChar(f) = 0C) AND FIO.EOF(f), 21);
  Check(FIO.GetUnixFileDescriptor(f) > 2, 22);
  FIO.SetPositionFromBeginning(f, 5);
  Check((FIO.ReadChar(f) = 'o') AND (FIO.FindPosition(f) = 6), 23);
  FIO.Close(f);
  f := FIO.OpenToRead('{missing}');
  Check(NOT FIO.IsNoError(f), 24);
  FIO.Close(f);
  a := 'libc';
  Check(libc.strlen(ADR(a)) = 4, 25);
  HALT(100)
END BaseLibs.
"
    );
    run_all_backends(&src, 100);
    let _ = std::fs::remove_dir_all(&dir);
}

/// GNU Modula-2's `: [T]` marks a result a call may discard: the procedure
/// runs as a statement, through a procedure variable of such a type too,
/// and its type stays compatible with the type written `: T`.
#[test]
fn exec_gm2_optional_result_is_discarded_by_a_statement_call() {
    let src = r#"
MODULE OptionalResult;
TYPE
  Get = PROCEDURE (INTEGER): [INTEGER];
  Plain = PROCEDURE (INTEGER): INTEGER;
VAR
  calls, r: INTEGER;
  g: Get;
  p: Plain;

PROCEDURE Bump (n: INTEGER): [INTEGER];
BEGIN
  INC(calls, n);
  RETURN calls
END Bump;

BEGIN
  calls := 0;
  Bump(1);
  r := Bump(2);
  g := Bump;
  g(4);
  p := Bump;
  r := r + p(5);
  HALT(r + calls)
END OptionalResult.
"#;
    run_all_backends_in(Dialect::Gm2Pim, src, 27);
    run_all_backends_in(Dialect::Gm2Iso, src, 27);
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        assert!(compile_with_options(src, opts).is_err(), "{dialect:?}");
    }
    let discarded = "MODULE D; PROCEDURE F(): INTEGER; BEGIN RETURN 1 END F; \
                     BEGIN F() END D.";
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Pim);
    assert!(compile_with_options(discarded, opts).is_err());
}

#[test]
fn gm2_convert_transfers_procedure_values_and_converts_numbers() {
    let src = r#"MODULE Conversion;
FROM SYSTEM IMPORT ADDRESS;
TYPE Handler = PROCEDURE(INTEGER);
VAR original: PROC; handler: Handler; n: INTEGER;
PROCEDURE Set;
BEGIN n := CONVERT(INTEGER, 42.75) END Set;
BEGIN
  original := Set;
  handler := CONVERT(Handler, original);
  IF CONVERT(ADDRESS, handler) = NIL THEN HALT(1) END;
  original := CONVERT(PROC, handler);
  original();
  HALT(n)
END Conversion."#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
        let opts = CompileOptions::default().with_dialect(dialect);
        let bad = "MODULE M; VAR i: INTEGER; BEGIN i := CONVERT(INTEGER, 'ab') END M.";
        let errors = compile_with_options(bad, opts).unwrap_err();
        assert!(
            errors[0].message.contains("CONVERT takes no array"),
            "{errors:?}"
        );
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        compile_with_options(src, opts).expect_err("GNU conversion in a strict dialect");
    }
}

/// GNU Modula-2's built-in marks, `__BUILTIN__` in a definition and
/// `__ATTRIBUTE__ __BUILTIN__ ((name))` in an implementation, leave the
/// procedure called as declared.
#[test]
fn exec_gm2_builtin_marks_leave_the_procedure_as_declared() {
    let src = r#"
MODULE BuiltinMark;
PROCEDURE __ATTRIBUTE__ __BUILTIN__ ((__builtin_abs)) Magnitude (x: INTEGER): INTEGER;
BEGIN
  IF x < 0 THEN RETURN -x END;
  RETURN x
END Magnitude;
BEGIN
  HALT(Magnitude(-5) + Magnitude(3))
END BuiltinMark.
"#;
    run_all_backends_in(Dialect::Gm2Pim, src, 8);
    let opts = CompileOptions::default().with_dialect(Dialect::Pim);
    assert!(compile_with_options(src, opts).is_err());
    let def = "DEFINITION MODULE Maths; PROCEDURE __BUILTIN__ sinf (x: REAL): REAL; \
               PROCEDURE __INLINE__ cosf (x: REAL): REAL; END Maths.";
    let gm2 = ParseOptions {
        dialect: Dialect::Gm2Iso,
        ..ParseOptions::iso()
    };
    parse_with_options(def, gm2).expect("gm2 reads __BUILTIN__ and __INLINE__");
}

/// GNU Modula-2's PIM reserves FINALLY as ISO does; badc's gm2-pim reads it
/// as the keyword only where a module body's FINALLY section can start, so
/// a PIM program may still name a variable FINALLY.
#[test]
fn exec_gm2_pim_reads_finally_where_a_module_finally_section_starts() {
    let src = r#"
MODULE Fin;
VAR FINALLY: INTEGER;

PROCEDURE Two (): INTEGER;
  VAR FINALLY: INTEGER;
BEGIN
  FINALLY := 2;
  RETURN FINALLY
END Two;

BEGIN
  FINALLY := Two()
FINALLY
  HALT(FINALLY + 40)
END Fin.
"#;
    run_all_backends_in(Dialect::Gm2Pim, src, 42);
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        assert!(compile_with_options(src, opts).is_err(), "{dialect:?}");
    }
    let no_body = "MODULE NoBody; VAR x: INTEGER; FINALLY HALT(7) END NoBody.";
    run_all_backends_in(Dialect::Gm2Pim, no_body, 7);
}

/// PIM makes ADDRESS compatible with CARDINAL; under PIM GNU Modula-2 mixes
/// an ADDRESS with an ADDRESS, INTEGER, CARDINAL or whole-number constant
/// in the whole-number operators, the result an ADDRESS, and orders two
/// addresses. ISO/IEC 10514-1 has no ADDRESS arithmetic or ordering.
#[test]
fn exec_pim_address_arithmetic_and_ordering() {
    let src = r#"
MODULE AddrPim;
FROM SYSTEM IMPORT ADDRESS, ADR;
VAR
  a, b, c: ADDRESS;
  x: ARRAY [0..7] OF INTEGER;
  n, score: INTEGER;
  size: CARDINAL;
BEGIN
  score := 0;
  a := ADR(x);
  b := a + 16;
  n := -4;
  size := 4;
  c := b + n;
  IF c - a = ADDRESS(12) THEN INC(score) END;
  IF (b > a) & (a < c) & (c <= b) & (b >= c) & (a # b) THEN INC(score) END;
  c := a + size * ((b - a) DIV (2 * size));
  IF c = a + 8 THEN INC(score) END;
  IF (b - a) MOD size = ADDRESS(0) THEN INC(score) END;
  HALT(score)
END AddrPim.
"#;
    run_all_backends_in(Dialect::Pim, src, 4);
    run_all_backends_in(Dialect::Gm2Pim, src, 4);
    let opts = CompileOptions::default().with_dialect(Dialect::Iso);
    let errs = compile_with_options(src, opts).expect_err("ISO refuses ADDRESS arithmetic");
    assert!(errs[0].message.contains("ADDADR"), "{errs:?}");
}

#[test]
fn pim_transfers_cardinal_values_to_and_from_addresses() {
    let decls = r#"MODULE M;
FROM SYSTEM IMPORT ADDRESS;
TYPE CP = PROCEDURE(CARDINAL); AP = PROCEDURE(ADDRESS);
VAR a: ADDRESS; c, n: CARDINAL; b: BOOLEAN; cp: CP; ap: AP;
PROCEDURE A(v: ADDRESS); BEGIN a := v END A;
PROCEDURE C(v: CARDINAL); BEGIN n := v END C;
PROCEDURE VA(VAR v: ADDRESS); BEGIN v := ADDRESS(17) END VA;
PROCEDURE VC(VAR v: CARDINAL);
BEGIN
  v := 19;
  (* The write must be visible through the original address before return. *)
  IF a # ADDRESS(19) THEN HALT(8) END
END VC;
BEGIN "#;
    let src = format!(
        "{decls}
  c := 7; a := c; c := c + a; IF c # 14 THEN HALT(1) END;
  a := a + c; c := a; IF c # 21 THEN HALT(2) END;
  a := NIL; A(c); IF a # ADDRESS(21) THEN HALT(3) END;
  C(a); IF n # 21 THEN HALT(4) END;
  VC(a); c := a; IF c # 19 THEN HALT(5) END;
  VA(c); IF c # 17 THEN HALT(9) END;
  ap := C; ap(a); IF n # 19 THEN HALT(6) END;
  cp := A; c := 0FFFFFFFFH; cp(c); IF a # ADDRESS(0FFFFFFFFH) THEN HALT(7) END;
  HALT(0)
END M."
    );
    for dialect in [Dialect::Pim, Dialect::Gm2Pim] {
        run_all_backends_in(dialect, &src, 0);
        let opts = CompileOptions::default().with_dialect(dialect);
        for relation in ["a = c", "c # a", "a < c", "c <= a", "a > 0", "0 >= a"] {
            let src = format!("{decls} b := {relation} END M.");
            let errors = compile_with_options(&src, opts.clone()).expect_err(relation);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(
                errors[0].message.contains("cannot be compared"),
                "{errors:?}"
            );
        }
        let src = format!("{decls} VA(c) END M.");
        let for_target = |t| CompileOptions::for_target(t).with_dialect(dialect);
        compile_with_options(&src, for_target(Target::Wasm32)).unwrap();
        compile_with_options(&src, for_target(Target::LinuxX64)).unwrap();
        compile_with_options(&src, for_target(Target::Wasm64)).unwrap();
        let indirect = format!("{decls} ap := C END M.");
        compile_with_options(&indirect, for_target(Target::Wasm32)).unwrap();
        compile_with_options(&indirect, for_target(Target::Wasm64)).unwrap_err();
    }
    for dialect in [Dialect::Iso, Dialect::Gm2Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        compile_with_options(&format!("{decls} END M."), opts.clone()).unwrap();
        for transfer in ["A(c)", "C(a)", "VA(c)", "VC(a)", "ap := C", "cp := A"] {
            let src = format!("{decls} {transfer} END M.");
            let errors = compile_with_options(&src, opts.clone()).expect_err(transfer);
            assert_eq!(errors.len(), 1, "{dialect:?} {transfer}: {errors:?}");
            assert_eq!(errors[0].kind, ErrorKind::Type, "{transfer}: {errors:?}");
        }
    }
}

/// A VAR argument still designates the caller's variable during a call.
/// Check aliases, forwarding and recursion as well as an adjacent canary.
#[test]
fn pim_var_address_uses_the_cardinal_arguments_storage() {
    let source = r#"
MODULE Narrow;
FROM SYSTEM IMPORT ADDRESS;
TYPE R = RECORD value, guard: CARDINAL END;
VAR r: R; a: ADDRESS;
PROCEDURE Put(VAR x: ADDRESS; VAR y: CARDINAL);
BEGIN
  IF x # ADDRESS(0FFFFFFFFH) THEN HALT(1) END;
  x := x + 2;
  IF (y # 1) OR (r.value # 1) OR (x # ADDRESS(1)) THEN HALT(2) END;
  y := 7;
  IF x # ADDRESS(7) THEN HALT(3) END;
  x := x + 4
END Put;
PROCEDURE Relay(VAR z: ADDRESS; n: INTEGER);
BEGIN
  IF n = 0 THEN Put(z, r.value) ELSE Relay(z, n - 1) END
END Relay;
PROCEDURE Pair(VAR x, y: ADDRESS);
BEGIN
  x := ADDRESS(42);
  IF y # ADDRESS(42) THEN HALT(4) END;
  y := ADDRESS(43)
END Pair;
PROCEDURE Forward(VAR x: ADDRESS);
BEGIN
  Pair(r.value, x)
END Forward;
PROCEDURE Increment(VAR x: ADDRESS): ADDRESS;
BEGIN
  x := x + 1;
  RETURN x
END Increment;
BEGIN
  r.value := 0FFFFFFFFH; r.guard := 99;
  Relay(r.value, 2);
  IF (r.value # 11) OR (r.guard # 99) THEN HALT(5) END;
  Forward(r.value);
  IF (r.value # 43) OR (r.guard # 99) THEN HALT(6) END;
  IF (Increment(r.value) # ADDRESS(44)) OR (r.value # 44) OR (r.guard # 99) THEN HALT(7) END;
  a := ADDRESS(0FFFFFFFFH);
  IF Increment(a) # ADDRESS(0FFFFFFFFH) + 1 THEN HALT(8) END;
  HALT(0)
END Narrow.
"#;
    for dialect in [Dialect::Pim, Dialect::Gm2Pim] {
        run_all_backends_in(dialect, source, 0);
        for target in [
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::WindowsX64,
            Target::Wasm32,
            Target::Wasm64,
        ] {
            compile_with_options(
                source,
                CompileOptions::for_target(target).with_dialect(dialect),
            )
            .unwrap();
        }
    }
}

#[test]
fn pim_var_address_rejects_unchecked_access_to_cardinal_storage() {
    let decls = "MODULE M; FROM SYSTEM IMPORT ADDRESS, ADR; TYPE T = PROCEDURE(VAR ADDRESS);
                 VAR c: CARDINAL; a: ADDRESS; f: T; PROCEDURE P(VAR x: ADDRESS);";
    for dialect in [Dialect::Pim, Dialect::Gm2Pim] {
        for (tail, message) in [
            ("BEGIN a := ADR(x) END P; BEGIN P(c)", "cannot escape"),
            ("BEGIN f(x) END P; BEGIN P(c)", "cannot escape"),
            (
                "PROCEDURE Q; BEGIN x := NIL END Q; BEGIN Q END P; BEGIN P(c)",
                "noncaptured",
            ),
            (
                "BEGIN x := NIL END P; BEGIN f := P; f(c)",
                "VAR ADDRESS would access",
            ),
        ] {
            let source = format!("{decls} {tail} END M.");
            let opts = |target| CompileOptions::for_target(target).with_dialect(dialect);
            let errors = compile_with_options(&source, opts(Target::LinuxX64)).expect_err(tail);
            assert_eq!(errors.len(), 1, "{tail}: {errors:?}");
            assert!(errors[0].message.contains(message), "{tail}: {errors:?}");
            compile_with_options(&source, opts(Target::Wasm32)).expect(tail);
        }
    }
}

/// Under ISO GNU Modula-2 orders two addresses as unsigned values and
/// subtracts them to an ADDRESS; its other ADDRESS arithmetic and strict
/// ISO/IEC 10514-1 stay rejected.
#[test]
fn exec_gm2_iso_orders_and_subtracts_addresses() {
    let src = r#"
MODULE AddrIso;
FROM SYSTEM IMPORT ADDRESS, CAST;
CONST
  Folded = CAST(ADDRESS, 0FFFFFFFFFFFFFFF0H) > CAST(ADDRESS, 16);
VAR
  hi, lo, d: ADDRESS;
  score: INTEGER;
BEGIN
  hi := CAST(ADDRESS, 0FFFFFFFFFFFFFFF0H);
  lo := CAST(ADDRESS, 16);
  score := 0;
  IF (hi > lo) & (lo < hi) THEN INC(score) END;
  IF (hi >= lo) & (lo <= hi) & (hi <= hi) & (lo >= lo) THEN INC(score, 2) END;
  IF NOT (hi < lo) & NOT (lo > hi) THEN INC(score, 4) END;
  d := hi - lo;
  IF d = CAST(ADDRESS, 0FFFFFFFFFFFFFFE0H) THEN INC(score, 8) END;
  IF Folded THEN INC(score, 16) END;
  HALT(score)
END AddrIso.
"#;
    run_all_backends_in(Dialect::Gm2Iso, src, 31);
    let opts = CompileOptions::default().with_dialect(Dialect::Iso);
    let errs = compile_with_options(src, opts).expect_err("ISO refuses ADDRESS ordering");
    assert!(
        errs.iter().all(|e| e.message.contains("ADDADR")),
        "{errs:?}"
    );
    let refused = "MODULE R;\nFROM SYSTEM IMPORT ADDRESS;\nVAR a, p: ADDRESS; c: CARDINAL;\nBEGIN\n\
                   a := a + 1; a := a + c; a := a - 1; c := a - p; c := a; a := c\nEND R.\n";
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Iso);
    let errs = compile_with_options(refused, opts).expect_err("gm2-iso ADDRESS arithmetic");
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages.len(), 6, "{errs:?}");
    assert!(
        messages[..3].iter().all(|m| m.contains("ADDADR")),
        "{errs:?}"
    );
    assert!(
        messages[3..]
            .iter()
            .all(|m| m.contains("assignment-compatible")),
        "{errs:?}"
    );
}

/// A whole-number constant stored by an assignment, a RETURN, or a
/// constructor element in a subrange that excludes it, but inside the
/// subrange's host type, draws a warning and raises a range exception when
/// the statement runs; one not reached raises nothing. A constant formed
/// outside its subrange, a value parameter given one, and a constant outside
/// the host type are refused.
#[test]
fn exec_subrange_constant_outside_raises_when_the_statement_runs() {
    let src = r#"
MODULE RangeConst;
IMPORT M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;
TYPE
  Month = [1..12];
  R = RECORD f: Month END;
  A = ARRAY [0..1] OF Month;
VAR
  m: Month;
  r: R;
  a: A;
  n, score: INTEGER;

PROCEDURE Ret(): Month;
BEGIN
  RETURN 0
END Ret;

PROCEDURE Raises(k: INTEGER): BOOLEAN;
BEGIN
  CASE k OF
    0: m := 0
  | 1: m := Ret()
  | 2: r := R{13}
  | 3: a := A{1, 0}
  END;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = rangeException)
END Raises;

BEGIN
  m := 1; n := 0; score := 0;
  IF n = 1 THEN m := 0 END;
  IF m = 1 THEN INC(score) END;
  IF Raises(0) THEN INC(score, 2) END;
  IF Raises(1) THEN INC(score, 4) END;
  IF Raises(2) THEN INC(score, 8) END;
  IF Raises(3) THEN INC(score, 16) END;
  HALT(score)
END RangeConst.
"#;
    run_all_backends_in(Dialect::Iso, src, 31);
    let prog = compile_with_options(src, CompileOptions::default()).expect("compiles");
    let texts: Vec<&str> = prog.warnings.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(texts.len(), 5, "{texts:?}");
    for (w, v) in prog.warnings.iter().zip(["0", "0", "13", "0", "0"]) {
        assert_eq!(w.code, crate::badc_codegen::diag::Code::RANGE_EXCEPTION);
        let head = format!("the constant {v} is outside the subrange 1..12");
        assert!(w.text.starts_with(&head), "{texts:?}");
    }
    for (decl, stmt) in [
        ("CONST c = VAL(Month, 0);", "m := c"),
        ("CONST c = R{0};", "r := c"),
        ("PROCEDURE P(x: Month); BEGIN END P;", "P(0)"),
        ("", "m := -1"),
    ] {
        let src = format!(
            "MODULE Refused;\nTYPE Month = [1..12]; R = RECORD f: Month END;\n\
             VAR m: Month; r: R;\n{decl}\nBEGIN\n  {stmt}\nEND Refused.\n"
        );
        let errs = compile_with_options(&src, CompileOptions::default()).expect_err(stmt);
        assert!(
            errs[0].message.contains("outside the type's range"),
            "{stmt}: {errs:?}"
        );
    }
}

#[test]
fn gm2_checks_constant_membership_against_the_set_base() {
    let source = |expression: &str| {
        alloc::format!(
            "MODULE Membership;
         TYPE Colour = (red, green, blue); Shades = [green..blue];
         CONST missing = 7 + 1;
         VAR s: SET OF [5..7]; wide: SET OF [1..1024];
             colours: SET OF Shades; letters: SET OF ['b'..'f'];
             b: BOOLEAN; n: INTEGER;
         BEGIN n := 8; b := {expression} END Membership."
        )
    };
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        let opts = CompileOptions::default().with_dialect(dialect);
        for (expr, bounds) in [
            ("red IN colours", "1..2"),
            ("missing IN s", "5..7"),
            ("4 IN s", "5..7"),
            ("1025 IN wide", "1..1024"),
            ("'a' IN letters", "98..102"),
        ] {
            let errors = compile_with_options(&source(expr), opts.clone()).expect_err(expr);
            assert!(
                errors[0].message.contains("IN operand") && errors[0].message.contains(bounds),
                "{expr}: {errors:?}"
            );
        }
        for expr in [
            "green IN colours",
            "5 IN s",
            "7 IN s",
            "n IN s",
            "1024 IN wide",
        ] {
            compile_with_options(&source(expr), opts.clone()).expect(expr);
        }
    }
    for dialect in [Dialect::Iso, Dialect::Pim] {
        run_all_backends_in(
            dialect,
            "MODULE Membership; VAR s: SET OF [5..7];
             BEGIN IF 8 IN s THEN HALT(1) END END Membership.",
            0,
        );
    }
}

#[test]
fn gm2_for_bound_and_step_use_expression_compatibility() {
    for dialect in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        run_all_backends_in(
            dialect,
            "MODULE Bounds;
             TYPE Digit = [0..9];
             VAR i, n: INTEGER; c: CARDINAL; d: Digit;
             PROCEDURE Count;
             BEGIN FOR i := c TO 4 BY 1 DO INC(n) END END Count;
             BEGIN
               c := 2; n := 0;
               Count;
               FOR d := 0 TO c BY CARDINAL(1) DO INC(n) END;
               FOR c := 2 TO 0 BY -1 DO INC(n) END;
               HALT(n)
             END Bounds.",
            9,
        );
        for (bound, role) in [
            ("c", "TO bound"),
            ("l", "TO bound"),
            ("10 BY stride", "BY step"),
        ] {
            let src = alloc::format!(
                "MODULE Bounds;
                 CONST stride = CARDINAL(1);
                 VAR i: INTEGER; c: CARDINAL; l: LONGINT;
                 BEGIN FOR i := 0 TO {bound} DO END END Bounds."
            );
            let opts = CompileOptions::default().with_dialect(dialect);
            let errors = compile_with_options(&src, opts).expect_err(bound);
            assert!(errors[0].message.contains(role), "{errors:?}");
        }
    }
}

/// Under the gm2 dialects an operation on subranges declared without a host
/// type and whole-number literals computes in LONGINT, or LONGCARD when only
/// that holds the operands' ranges, and its result stays unhosted; such a
/// value meeting another whole type is converted to that type. Exact values
/// match GNU Modula-2's; a value gm2 wraps silently raises unless run-time
/// checks are off, and then matches gm2's.
#[test]
fn exec_gm2_unhosted_subrange_mixes_with_whole_numbers() {
    let exact = r#"
MODULE Exact;
TYPE B = [-5..5]; W = [0..5000000000]; Sec = [0..59];
CONST k = MAX(Sec); k1 = MAX(Sec) + 1;
VAR
  b: B; w: W; s: Sec; c: CARDINAL; l, l2: LONGCARD; i, i2: INTEGER; n, n2: LONGINT;
  a: ARRAY [0..k1] OF CHAR;
  score: INTEGER;
BEGIN
  b := -3; c := 10; l := 10; i := 10; s := 7; score := 0;
  w := 7;
  IF (i + w = 17) & (w < i) & (b < w) & (w + b = 4) THEN INC(score) END;
  w := 5000000000;
  l2 := w + b;
  IF NOT (w < b) & (b < w) & NOT (w = b) & (l2 = 4999999997) THEN INC(score, 2) END;
  IF (l * (MAX(Sec) + 1) = 600) & (l + s = 17) & (l * k = 590) & (l + k1 = 70)
     & (HIGH(a) = 60) THEN
    INC(score, 4)
  END;
  IF (c + MAX(Sec) = 69) & (i + MAX(Sec) = 69) & (l DIV s = 1) & (s = l - 3) THEN
    INC(score, 8)
  END;
  IF (l + (s + 1) = 18) & (l * (s * 2) = 140) & ((s + 1) * l = 80) & (i + (s - 1) = 16)
     & (l + (s + s) = 24) & (l + (k + 1) = 70) & (l + ABS(s) = 17) & (l + VAL(Sec, 3) = 13)
     & (l + (s + b) = 14) THEN
    INC(score, 16)
  END;
  s := 0;
  i2 := s - 1;
  n := (s - 1) * 3000000000;
  IF (i + (s - 1) = 9) & ((s - 1) + i = 9) & (i2 = -1) & (s - 1 < 0) & (n = -3000000000) THEN
    INC(score, 32)
  END;
  w := 0;
  n := w - 1;
  n2 := (s - 1) DIV 2;
  IF (n2 = -1) & ((s - 1) MOD 2 = 1) & ((s - 3) DIV 2 = -2) & ((s - 3) MOD 2 = 1) & (n = -1) THEN
    INC(score, 64)
  END;
  HALT(score)
END Exact.
"#;
    let wrapped = r#"
MODULE Wrapped;
TYPE B = [-5..5]; W = [0..5000000000]; Sec = [0..59];
VAR
  b: B; w: W; s: Sec; c, c2, c3: CARDINAL; l, l2, l3: LONGCARD; i, i2: INTEGER;
  score: INTEGER;
BEGIN
  b := -3; c := 10; l := 10; i := 10; s := 7; score := 0;
  IF NOT (b < c) & NOT (c > b) & NOT (b < l) & NOT (b = c) THEN INC(score) END;
  c2 := c + b;
  IF c2 = 7 THEN INC(score, 2) END;
  w := 5000000000;
  i2 := i + w;
  l2 := c + w;
  IF (i2 = 705032714) & (l2 = 705032714) THEN INC(score, 4) END;
  w := 4294967306;
  IF w = c THEN INC(score, 8) END;
  s := 0;
  b := -5;
  c2 := c + (s - 1);
  l3 := l + (b + 1);
  c3 := s - 1;
  IF (c2 = 9) & (l3 = 6) & (c3 = 4294967295) THEN INC(score, 16) END;
  HALT(score)
END Wrapped.
"#;
    let raises = r#"
MODULE Raises;
IMPORT M2EXCEPTION;
TYPE B = [-5..5]; W = [0..5000000000]; Sec = [0..59];
VAR
  b: B; w: W; s: Sec; c, c2: CARDINAL; l, l2: LONGCARD; i, i2: INTEGER; bo: BOOLEAN;
  k, score: INTEGER;

PROCEDURE Lost(k: INTEGER): BOOLEAN;
BEGIN
  b := -3; c := 10; l := 10; i := 10; s := 7;
  CASE k OF
    0: bo := b < c
  | 1: bo := c > b
  | 2: bo := b < l
  | 3: bo := b = c
  | 4: c2 := c + b
  | 5: w := 5000000000; i2 := i + w
  | 6: w := 5000000000; l2 := c + w
  | 7: w := 4294967306; bo := w = c
  | 8: s := 0; c2 := c + (s - 1)
  | 9: b := -5; l2 := l + (b + 1)
  | 10: s := 0; c2 := s - 1
  END;
  RETURN FALSE
EXCEPT
  RETURN M2EXCEPTION.IsM2Exception()
    & (M2EXCEPTION.M2Exception() = M2EXCEPTION.wholeValueException)
END Lost;

BEGIN
  score := 0;
  FOR k := 0 TO 10 DO
    IF Lost(k) THEN INC(score) END
  END;
  HALT(score)
END Raises.
"#;
    let sweep = r#"
MODULE Sweep;
FROM SYSTEM IMPORT BYTE;
TYPE Sec = [0..59];
VAR
  s: Sec; c: CARDINAL; n1, n2, k: LONGINT; r1, r2: INTEGER; score: INTEGER;

PROCEDURE Bytes(a: ARRAY OF BYTE): CARDINAL;
BEGIN
  RETURN HIGH(a) + 1
END Bytes;

PROCEDURE Id(x: LONGINT): LONGINT;
BEGIN
  RETURN x
END Id;

BEGIN
  s := 7; c := 7; score := 0;
  CASE s + 1 OF 8: r1 := 1 ELSE r1 := 2 END;
  CASE VAL(LONGINT, c) + 1 OF 8: r2 := 1 ELSE r2 := 2 END;
  IF (r1 = 1) & (r1 = r2) THEN INC(score) END;
  r1 := 0;
  FOR k := 0 TO s + 1 DO INC(r1) END;
  r2 := 0;
  FOR k := 0 TO VAL(LONGINT, c) + 1 DO INC(r2) END;
  IF (r1 = 9) & (r1 = r2) THEN INC(score, 2) END;
  IF (SIZE(s + 1) = SIZE(VAL(LONGINT, c) + 1)) & (Bytes(s + 1) = Bytes(VAL(LONGINT, c) + 1)) THEN
    INC(score, 4)
  END;
  IF (ORD(s + 1) = ORD(VAL(LONGINT, c) + 1)) & (FLOAT(s + 1) = FLOAT(VAL(LONGINT, c) + 1))
     & (VAL(CARDINAL, s + 1) = VAL(CARDINAL, VAL(LONGINT, c) + 1)) THEN
    INC(score, 8)
  END;
  n1 := 100; n2 := 100;
  INC(n1, s + 1); INC(n2, VAL(LONGINT, c) + 1);
  DEC(n1, s * 2); DEC(n2, VAL(LONGINT, c) * 2);
  IF (n1 = 94) & (n1 = n2) THEN INC(score, 16) END;
  IF (ABS(s - 9) = ABS(VAL(LONGINT, c) - 9)) & (ODD(s + 1) = ODD(VAL(LONGINT, c) + 1))
     & (Id(s + 1) = Id(VAL(LONGINT, c) + 1)) THEN
    INC(score, 32)
  END;
  HALT(score)
END Sweep.
"#;
    let unchecked = |d: Dialect| {
        CompileOptions::default()
            .with_dialect(d)
            .with_runtime_checks(false)
    };
    for d in [Dialect::Gm2Iso, Dialect::Gm2Pim] {
        run_all_backends_in(d, exact, 127);
        run_program(
            compile_with_options(exact, unchecked(d)).expect("exact"),
            127,
        );
        run_program(
            compile_with_options(wrapped, unchecked(d)).expect("wrapped"),
            31,
        );
        run_all_backends_in(d, sweep, 63);
    }
    run_all_backends_in(Dialect::Gm2Iso, raises, 11);
    for (d, body, want) in [
        (
            Dialect::Iso,
            "l := l + s",
            "incompatible binary operand types",
        ),
        (
            Dialect::Pim,
            "l := l + s",
            "incompatible binary operand types",
        ),
        (
            Dialect::Gm2Iso,
            "l := l + h",
            "incompatible binary operand types",
        ),
        (
            Dialect::Gm2Iso,
            "l := l + (s + c)",
            "incompatible binary operand types",
        ),
        (
            Dialect::Gm2Iso,
            "bo := m < u",
            "incompatible binary operand types",
        ),
        (
            Dialect::Gm2Iso,
            "i := i + MAX(W)",
            "the constant 5000000000 is outside",
        ),
        (
            Dialect::Gm2Iso,
            "c := c + (k - 60)",
            "the constant -1 is outside",
        ),
    ] {
        let src = format!(
            "MODULE Refused;\nTYPE Sec = [0..59]; H = CARDINAL[0..59]; W = [0..5000000000];\n\
             M = [-1..1]; U = [0..18446744073709551615];\nCONST k = MAX(Sec);\n\
             VAR l: LONGCARD; c: CARDINAL; i: INTEGER; s: Sec; h: H; m: M; u: U; bo: BOOLEAN;\n\
             BEGIN\n  {body}\nEND Refused.\n"
        );
        let opts = CompileOptions::default().with_dialect(d);
        let errs = compile_with_options(&src, opts).expect_err(body);
        assert!(errs[0].message.starts_with(want), "{d:?} {body}: {errs:?}");
    }
}

/// An operand held by address and changed by a later operand's call reads
/// either its value before the call or after it, never a mix, for sets wider
/// than a register, COMPLEX and LONGCOMPLEX values, value parameters of record
/// and array type, and constructors; a value parameter is a copy; and an
/// assignment's designator and value each run once.
#[test]
fn exec_operand_changed_by_a_later_operand() {
    let src = r#"
MODULE Order;
TYPE
  Big = SET OF [0..255];
  R = RECORD x, y: INTEGER END;
  A = ARRAY [0..3] OF INTEGER;
VAR
  s, t: Big; z, w: COMPLEX; lz, lw: LONGCOMPLEX; r: R; a: A; n, i, score: INTEGER;
  rs: ARRAY [0..1] OF R;

PROCEDURE ChangeS(): Big;
BEGIN s := Big{64, 200}; RETURN Big{1} END ChangeS;

PROCEDURE ChangeS2(): Big;
BEGIN s := Big{1, 200}; RETURN Big{0, 200} END ChangeS2;

PROCEDURE ChangeZ(): COMPLEX;
BEGIN z := CMPLX(100.0, 100.0); RETURN CMPLX(1.0, 2.0) END ChangeZ;

PROCEDURE ChangeLZ(): LONGCOMPLEX;
BEGIN lz := CMPLX(100.0, 100.0); RETURN CMPLX(1.0, 2.0) END ChangeLZ;

PROCEDURE ChangeR(): INTEGER;
BEGIN r.x := 100; r.y := 200; RETURN 0 END ChangeR;

PROCEDURE ChangeA(): INTEGER;
BEGIN a[0] := 100; a[3] := 300; RETURN 0 END ChangeA;

PROCEDURE Take(v: R; k: INTEGER): INTEGER;
BEGIN RETURN v.x * 1000 + v.y END Take;

PROCEDURE TakeLate(k: INTEGER; v: R): INTEGER;
BEGIN RETURN v.x * 1000 + v.y END TakeLate;

PROCEDURE TakeA(v: A; k: INTEGER): INTEGER;
BEGIN RETURN v[0] * 1000 + v[3] END TakeA;

PROCEDURE Alias(v: R): INTEGER;
BEGIN r.x := 7; RETURN v.x END Alias;

PROCEDURE AliasA(v: A): INTEGER;
BEGIN a[0] := 7; RETURN v[0] END AliasA;

PROCEDURE Rx(): INTEGER;
BEGIN RETURN r.x END Rx;

PROCEDURE Ry(): INTEGER;
BEGIN RETURN r.y END Ry;

PROCEDURE Ai(i: INTEGER): INTEGER;
BEGIN RETURN a[i] END Ai;

PROCEDURE Idx(): INTEGER;
BEGIN INC(n); RETURN n END Idx;

PROCEDURE Check(ok: BOOLEAN);
BEGIN IF ok THEN INC(score) END END Check;

BEGIN
  score := 0;
  s := Big{0, 255};
  t := s + ChangeS();
  Check((t = Big{0, 1, 255}) OR (t = Big{1, 64, 200}));
  s := Big{0, 255};
  Check(NOT (s = ChangeS2()));
  s := Big{0, 255};
  Check(NOT (ChangeS2() <= s));
  z := CMPLX(1.0, 1.0);
  w := z + ChangeZ();
  Check((w = CMPLX(2.0, 3.0)) OR (w = CMPLX(101.0, 102.0)));
  z := CMPLX(1.0, 1.0);
  w := z * ChangeZ();
  Check((w = CMPLX(-1.0, 3.0)) OR (w = CMPLX(-100.0, 300.0)));
  lz := CMPLX(1.0, 1.0);
  lw := lz - ChangeLZ();
  Check((lw = CMPLX(0.0, -1.0)) OR (lw = CMPLX(99.0, 98.0)));
  lz := CMPLX(1.0, 1.0);
  Check(NOT (lz = ChangeLZ()));
  r.x := 1; r.y := 2;
  i := Take(r, ChangeR());
  Check((i = 1002) OR (i = 100200));
  r.x := 1; r.y := 2;
  i := TakeLate(ChangeR(), r);
  Check((i = 1002) OR (i = 100200));
  a[0] := 1; a[3] := 2;
  i := TakeA(a, ChangeA());
  Check((i = 1002) OR (i = 100300));
  r.x := 1; r.y := 2;
  Check(Alias(r) = 1);
  a[0] := 1;
  Check(AliasA(a) = 1);
  r.x := 1; r.y := 2;
  r := R{Ry(), Rx()};
  Check((r.x = 2) & (r.y = 1));
  a[0] := 1; a[1] := 2; a[2] := 3; a[3] := 4;
  a := A{Ai(3), Ai(2), Ai(1), Ai(0)};
  Check((a[0] = 4) & (a[1] = 3) & (a[2] = 2) & (a[3] = 1));
  r.x := 1; r.y := 2;
  r := R{Ry(), ChangeR()};
  Check(((r.x = 2) OR (r.x = 200)) & (r.y = 0));
  n := 0;
  s := Big{Idx(), Idx() + 100, 255 - Idx()};
  Check((n = 3) & ((1 IN s) & (102 IN s) & (252 IN s) OR (1 IN s) & (103 IN s) & (253 IN s)
    OR (2 IN s) & (101 IN s) & (252 IN s) OR (2 IN s) & (103 IN s) & (254 IN s)
    OR (3 IN s) & (101 IN s) & (253 IN s) OR (3 IN s) & (102 IN s) & (254 IN s)));
  n := 0;
  a[0] := 0; a[1] := 0; a[2] := 0; a[3] := 0;
  a[Idx()] := Idx();
  Check((n = 2) & ((a[1] = 2) & (a[2] = 0) OR (a[1] = 0) & (a[2] = 1)));
  rs[0].x := 0; rs[1].x := 0; n := -1;
  rs[Idx()].x := Idx() + 10;
  Check((n = 1) & ((rs[0].x = 11) & (rs[1].x = 0) OR (rs[0].x = 0) & (rs[1].x = 10)));
  rs[0].x := 1; rs[0].y := 2; rs[1].x := 3; rs[1].y := 4; n := -1;
  rs[Idx()] := rs[Idx()];
  Check((n = 1) & ((rs[0].x = 3) & (rs[0].y = 4) & (rs[1].x = 3) & (rs[1].y = 4)
    OR (rs[0].x = 1) & (rs[0].y = 2) & (rs[1].x = 1) & (rs[1].y = 2)));
  HALT(score)
END Order.
"#;
    for d in [Dialect::Iso, Dialect::Gm2Iso] {
        run_all_backends_in(d, src, 19);
    }
}

/// An unhosted whole-number expression passed for a C variadic parameter is
/// passed as a LONGINT, which a `%d` conversion reads in full.
#[test]
fn exec_gm2_unhosted_expression_passed_to_a_c_variadic() {
    let def = r#"
DEFINITION MODULE FOR "C" CVar;
FROM SYSTEM IMPORT ADDRESS, CSIZE_T;
PROCEDURE snprintf(dest: ADDRESS; size: CSIZE_T; format: ARRAY OF CHAR; ...): INTEGER;
END CVar.
"#;
    let main = r#"
MODULE Variadic;
IMPORT CVar;
FROM SYSTEM IMPORT ADR;
TYPE Sec = [0..59];
VAR s: Sec; c: CARDINAL; n: INTEGER; buf: ARRAY [0..63] OF CHAR;
BEGIN
  s := 0; c := 7;
  n := CVar.snprintf(ADR(buf), SIZE(buf), "%d %d %d|%lld %d", s + 1, c, 9, s - 1, c);
  IF (n = 10) & (buf[0] = '1') & (buf[2] = '7') & (buf[4] = '9') & (buf[5] = '|')
     & (buf[6] = '-') & (buf[7] = '1') & (buf[9] = '7') & (buf[10] = 0C) THEN
    HALT(42)
  END;
  HALT(1)
END Variadic.
"#;
    let opts = || CompileOptions::default().with_dialect(Dialect::Gm2Iso);
    let prog = compile_modules(&[def], &[], main, opts()).expect("variadic");
    assert_eq!(jit_run(&prog, &[]).expect("JIT"), 42);
    #[cfg(feature = "optimizer")]
    {
        let o = NativeOptions::new().with_optimize().with_verify_ssa();
        assert_eq!(
            jit_run_with_options(&prog, &[], o, &mut |_| {}).expect("JIT -O"),
            42
        );
    }
}

/// GNU Modula-2 appends a nul to a string constant passed for an ARRAY OF
/// CHAR parameter: HIGH of an n-character string is n and element n is 0C
/// ("Behavior of the high procedure function"; PIM and ISO leave it open).
/// An array passed keeps its own bound.
#[test]
fn exec_high_of_a_string_constant_counts_the_appended_nul() {
    let src = r#"
MODULE HighTests;
CONST Four = "1234";
VAR
  str0: ARRAY [0..0] OF CHAR;
  str2: ARRAY [0..2] OF CHAR;
  code: INTEGER;

PROCEDURE Check (a: ARRAY OF CHAR; expected: CARDINAL; first: CHAR; nul: BOOLEAN; tag: INTEGER);
BEGIN
  IF (HIGH(a) # expected) OR (a[0] # first) OR (nul & (a[HIGH(a)] # 0C)) THEN
    code := tag
  END
END Check;

BEGIN
  code := 0;
  str0 := '_';
  str2 := '_2';
  Check('', 0, 0C, TRUE, 1);
  Check('1', 1, '1', TRUE, 2);
  Check('12', 2, '1', TRUE, 3);
  Check('123', 3, '1', TRUE, 4);
  Check('1234', 4, '1', TRUE, 5);
  Check(Four, 4, '1', TRUE, 6);
  Check(str0, 0, '_', FALSE, 7);
  Check(str2, 2, '_', TRUE, 8);
  IF HIGH("1234") # 4 THEN code := 9 END;
  IF HIGH(Four) # 4 THEN code := 10 END;
  HALT(code)
END HighTests.
"#;
    run_all_backends(src, 0);
    run_all_backends_in(Dialect::Pim, src, 0);
}

/// Each statement names the file of the parse unit it came from, by the
/// names the caller gave the units; the first is the program's
/// `source_path`, `<source>` in its table.
#[test]
fn statements_name_the_file_of_their_unit() {
    let main =
        "MODULE hello;\nIMPORT Twice;\nVAR x: INTEGER;\nBEGIN\n  x := Twice.Of(3)\nEND hello.\n";
    let def = "DEFINITION MODULE Twice;\nPROCEDURE Of(n: INTEGER): INTEGER;\nEND Twice.\n";
    let imp = "IMPLEMENTATION MODULE Twice;\nPROCEDURE Of(n: INTEGER): INTEGER;\nBEGIN\n  \
               RETURN n * 2\nEND Of;\nEND Twice.\n";
    let names = alloc::vec![
        (1, alloc::string::String::from("hello.mod")),
        (2, alloc::string::String::from("Twice.def")),
        (3, alloc::string::String::from("Twice.mod")),
    ];
    let opts = CompileOptions::default().with_source_names(names);
    let unit = |src: &str, n: u32| {
        parse_with_options(src, opts.parse.clone().with_unit(n)).expect("parses")
    };
    let (defs, impls) = ([unit(def, 2)], [unit(imp, 3)]);
    let program = compile_parsed_modules(&defs, &impls, Some(&unit(main, 1)), opts.clone())
        .expect("compiles");
    let lines: alloc::collections::BTreeSet<(&str, u32)> =
        (crate::badc_codegen::ssa::bodies::prebuilt(&program).iter())
            .flat_map(|f| f.inst_src.iter())
            .filter(|s| s.line != 0)
            .map(|s| (program.source_file_name(s.file as usize), s.line))
            .collect();
    assert!(
        lines.contains(&("Twice.mod", 4)) && lines.contains(&("hello.mod", 5)),
        "{lines:?}"
    );
    assert_eq!(program.source_path, "hello.mod");
}

/// `<* LINK "name" {, "name"} *>` in a compiled module requests its libraries
/// as `-l` would; one in a skipped conditional group does not, and a name
/// out of quotes is an error at the pragma.
#[test]
fn link_pragmas_request_libraries() {
    let def = "DEFINITION MODULE FOR \"C\" Win;\n\
               <* LINK \"user32\", 'gdi32' *>\n\
               <* IF NEVER THEN *> <* LINK \"skipped\" *> <* END *>\n\
               PROCEDURE CharUpperA(s: INTEGER): INTEGER;\n\
               END Win.\n";
    let main = "MODULE Main;\n<* LINK \"user32\" *>\nIMPORT Win;\n\
                BEGIN IF Win.CharUpperA(0) = 0 THEN END END Main.\n";
    let prog = compile_modules(&[def], &[], main, CompileOptions::default()).expect("compiles");
    assert_eq!(prog.default_libs, ["user32", "gdi32"]);
    let bad = "MODULE Main;\n<* LINK user32 *>\nEND Main.\n";
    let errs = compile_modules(&[], &[], bad, CompileOptions::default()).unwrap_err();
    assert!(
        errs.iter().any(|e| e.message.contains("`<* LINK *>`")),
        "{errs:?}"
    );
}

/// A procedure whose heading carries the XDS `"C"` language tag is named by
/// its identifier and has external linkage, in a library module and in a
/// program module; units with no program module compile as a library. The
/// tag on a nested procedure, or on only one of a procedure's two
/// declarations, is an error.
#[test]
fn a_c_tagged_procedure_is_named_by_its_identifier() {
    let def = "DEFINITION MODULE Lib;\nPROCEDURE [\"C\"] add_i64(a, b: LONGINT): LONGINT;\n\
               PROCEDURE Plain(a: LONGINT): LONGINT;\nEND Lib.\n";
    let imp = "IMPLEMENTATION MODULE Lib;\n\
               PROCEDURE [\"C\"] add_i64(a, b: LONGINT): LONGINT;\nBEGIN RETURN a + b END add_i64;\n\
               PROCEDURE Plain(a: LONGINT): LONGINT;\nBEGIN RETURN a END Plain;\nEND Lib.\n";
    let opts = CompileOptions::default();
    let unit = |src: &str| parse_with_options(src, opts.parse.clone()).expect("parses");
    let external = |p: &Program, name: &str| {
        (crate::badc_codegen::ssa::bodies::prebuilt(p).iter())
            .find(|f| f.name == name)
            .map(|f| !f.is_internal)
    };
    let lib = compile_parsed_modules(&[unit(def)], &[unit(imp)], None, opts.clone())
        .expect("a library compiles");
    assert_eq!(external(&lib, "add_i64"), Some(true));
    assert_eq!(external(&lib, "Lib__Plain"), Some(true));
    let drv = "MODULE Drv;\nPROCEDURE [\"C\"] DriverEntry(): INTEGER;\n\
               BEGIN RETURN 0 END DriverEntry;\nBEGIN\nEND Drv.\n";
    let prog = compile_modules(&[], &[], drv, opts.clone()).expect("compiles");
    assert_eq!(external(&prog, "DriverEntry"), Some(true));

    let nested = "MODULE N;\nPROCEDURE Outer;\n  PROCEDURE [\"C\"] inner; BEGIN END inner;\n\
                  BEGIN inner END Outer;\nBEGIN Outer END N.\n";
    let one_side = "IMPLEMENTATION MODULE Lib;\n\
                    PROCEDURE add_i64(a, b: LONGINT): LONGINT;\nBEGIN RETURN a + b END add_i64;\n\
                    PROCEDURE Plain(a: LONGINT): LONGINT;\nBEGIN RETURN a END Plain;\nEND Lib.\n";
    let errs = compile_modules(&[], &[], nested, opts.clone()).unwrap_err();
    assert!(
        errs.iter()
            .any(|e| e.message.contains("not declared at module level")),
        "{errs:?}"
    );
    let errs = compile_parsed_modules(&[unit(def)], &[unit(one_side)], None, opts).unwrap_err();
    assert!(
        errs.iter()
            .any(|e| e.message.contains("in only one of its declarations")),
        "{errs:?}"
    );
}

/// A failed run-time check reports through the C library -- `write`,
/// `strlen`, `exit` -- in a hosted image, and traps in an image without
/// one (a driver, an EFI or a freestanding image).
#[test]
fn a_failed_check_traps_in_an_image_without_a_c_library() {
    use crate::badc_codegen::Target;
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::op::Intrinsic;
    let def = "DEFINITION MODULE Lib7;\nPROCEDURE [\"C\"] Entry(a, b: LONGCARD): INTEGER;\n\
               END Lib7.\n";
    let imp = "IMPLEMENTATION MODULE Lib7;\nVAR n: INTEGER;\n\
               PROCEDURE [\"C\"] Entry(a, b: LONGCARD): INTEGER;\n\
               BEGIN INC(n); RETURN n END Entry;\nEND Lib7.\n";
    for target in [Target::LinuxX64, Target::WindowsX64, Target::WindowsAarch64] {
        for hosted in [true, false] {
            let opts = CompileOptions::for_target(target).with_hosted(hosted);
            let unit = |src: &str| parse_with_options(src, opts.parse.clone()).expect("parses");
            let prog = compile_parsed_modules(&[unit(def)], &[unit(imp)], None, opts.clone())
                .expect("compiles");
            let bound: alloc::vec::Vec<&str> = (prog.dylibs.iter())
                .flat_map(|d| &d.bindings)
                .map(|b| b.local_name.as_str())
                .collect();
            let reports = ["exit", "strlen"].iter().all(|n| bound.contains(n));
            assert_eq!(reports, hosted, "{target:?} hosted={hosted}: {bound:?}");
            let traps = (crate::badc_codegen::ssa::bodies::prebuilt(&prog)
                .iter()
                .flat_map(|f| &f.insts))
            .any(|i| matches!(i, Inst::Intrinsic { kind, .. } if *kind == Intrinsic::Trap as i64));
            assert!(traps || hosted, "{target:?}: no trap");
        }
    }
}

/// The runtime's C library calls bind as the target's headers bind each name, and a
/// name they bind to no library, `fflush` on Windows, is an external function the
/// link takes from badc's C library.
#[test]
fn a_c_library_call_binds_as_the_headers_bind_it() {
    use crate::badc_codegen::Target;
    let src = "MODULE Fl;\nIMPORT FIO;\nBEGIN\n  FIO.FlushBuffer(FIO.StdOut)\nEND Fl.\n";
    for target in Target::ALL {
        let prog =
            compile_modules(&[], &[], src, CompileOptions::for_target(target)).expect("compiles");
        let bound = (prog.dylibs.iter())
            .flat_map(|d| d.bindings.iter().map(move |b| (d, b)))
            .find(|(_, b)| b.local_name == "fflush")
            .map(|(d, b)| (d.path.as_str(), b.real_symbol.as_str()));
        let export = target.c_library_binding("fflush");
        assert_eq!(bound, export.map(|e| (e.path, e.symbol)), "{target:?}");
        let external = (prog.extern_function_imports.iter()).any(|(_, n)| n == "fflush");
        assert_eq!(external, export.is_none(), "{target:?}");
    }
}

/// `-g` describes a Modula-2 program's variables: a global under its
/// qualified name and its record type's name, each procedure's parameters
/// and locals, and the variables a nested procedure captures at their
/// offsets in the capture frame, which their natural alignment gives
/// (CHAR at 8, BOOLEAN at 9, INTEGER at 12, past the static link).
#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_describes_globals_locals_and_captured_variables() {
    use crate::badc_backend::debug_model::{Location, Register, Type};
    let src = "\
MODULE Main;
TYPE Pt = RECORD x: INTEGER; y: LONGREAL END;
VAR g: Pt;
PROCEDURE Add(a, b: INTEGER): INTEGER;
VAR sum: INTEGER;
BEGIN sum := a + b; RETURN sum END Add;
PROCEDURE Outer(): INTEGER;
VAR c: CHAR; flag: BOOLEAN; n: INTEGER;
  PROCEDURE Inner(): INTEGER;
  BEGIN
    IF flag THEN RETURN VAL(INTEGER, ORD(c)) + n ELSE RETURN 0 END
  END Inner;
BEGIN
  c := 'A'; flag := TRUE; n := 7;
  RETURN Inner()
END Outer;
BEGIN
  g.x := Add(1, 2) + Outer()
END Main.
";
    let mut opts = CompileOptions {
        target: crate::Target::LinuxX64,
        ..Default::default()
    };
    opts.source_names.push((1, "Main.mod".into()));
    let unit = parse_with_options(src, opts.parse.clone().with_unit(1)).expect("parse");
    let prog = compile_parsed_modules(&[], &[], Some(&unit), opts).expect("compile");
    let g = prog.symbols.iter().find(|s| s.name == "Main.g").expect("g");
    assert_eq!(g.binding.decl_line, 3);
    for (name, line) in [
        ("a", 4),
        ("b", 4),
        ("sum", 5),
        ("c", 8),
        ("flag", 8),
        ("n", 8),
    ] {
        let v = prog.variables.iter().find(|v| v.name == name).expect(name);
        assert_eq!(v.decl_line, line, "{name}");
    }
    let info = crate::badc_backend::elf_debug_info(&prog, crate::Target::LinuxX64);
    let unit = &info.units[0];
    let global = unit
        .globals
        .iter()
        .find(|g| g.name == "Main.g")
        .expect("Main.g");
    assert!(
        matches!(&info.types[global.ty.expect("typed")], Type::Aggregate { name: Some(n), .. } if n == "Pt"),
        "{:?}",
        info.types[global.ty.unwrap()]
    );
    let func = |name: &str| {
        (unit.functions.iter())
            .find(|f| f.name.contains(name))
            .unwrap_or_else(|| panic!("no `{name}`"))
    };
    let names = |f: &crate::badc_backend::debug_model::Function| -> Vec<(String, bool)> {
        (f.scope.variables.iter())
            .map(|v| (v.name.clone(), v.is_parameter))
            .collect()
    };
    let expected = |v: &[(&str, bool)]| -> Vec<(String, bool)> {
        v.iter().map(|&(n, p)| (n.to_string(), p)).collect()
    };
    assert_eq!(
        names(func("Add")),
        expected(&[("a", true), ("b", true), ("sum", false)])
    );
    let outer = func("Outer");
    let offset = |name: &str| match outer.scope.variables.iter().find(|v| v.name == name) {
        Some(v) => match v.location {
            Location::RegisterRelative {
                base: Register::FramePointer,
                offset,
            } => offset,
            other => panic!("`{name}` at {other:?}"),
        },
        None => panic!("no `{name}` in {:?}", outer.scope.variables),
    };
    let c = offset("c");
    assert_eq!((offset("flag") - c, offset("n") - c), (1, 4));
}

#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_describes_declared_procedure_results() {
    use crate::badc_backend::debug_model::Type;
    let src = "MODULE Debug;
        TYPE Pixel = RECORD x: INTEGER END;
             PPixel = POINTER TO Pixel;
             Row = ARRAY [1..8] OF INTEGER;
             Callback = PROCEDURE (): INTEGER;
        VAR p: Pixel; r: REAL; ptr: PPixel; row: Row; callback: Callback;
        PROCEDURE Set(); BEGIN p.x := 1 END Set;
        PROCEDURE Number(): INTEGER; BEGIN RETURN 42 END Number;
        PROCEDURE Value(): REAL; BEGIN RETURN 2.0 END Value;
        PROCEDURE Copy(): Pixel; BEGIN RETURN p END Copy;
        PROCEDURE Ptr(): PPixel; BEGIN RETURN NIL END Ptr;
        PROCEDURE All(): Row; BEGIN RETURN row END All;
        PROCEDURE Fn(): Callback; BEGIN RETURN Number END Fn;
        BEGIN
          Set(); p.x := Number(); p := Copy(); r := Value();
          ptr := Ptr(); row := All(); callback := Fn()
        END Debug.";
    let target = crate::Target::LinuxX64;
    let prog = compile_with_options(
        src,
        CompileOptions {
            target,
            ..Default::default()
        },
    )
    .expect("compile");
    let info = crate::badc_backend::elf_debug_info(&prog, target);
    let result = |name| {
        let f = info.units[0]
            .functions
            .iter()
            .find(|f| f.name.ends_with(name))
            .unwrap_or_else(|| panic!("no {name}"));
        let Type::Function { ret, .. } = info.types[f.ty] else {
            panic!("{name}")
        };
        ret
    };
    assert_eq!(result("Set"), None);
    let int = result("Number").expect("INTEGER");
    assert_eq!(result("main"), Some(int));
    assert!(matches!(&info.types[int], Type::Base { name, size: 4, .. } if name == "int"));
    assert!(matches!(&info.types[result("Value").expect("REAL")],
        Type::Base { name, size: 8, .. } if name == "double"));
    let pixel = result("Copy").expect("Pixel");
    assert!(matches!(&info.types[pixel], Type::Aggregate { name: Some(n), .. } if n == "Pixel"));
    assert!(matches!(info.types[result("Ptr").expect("pointer")],
        Type::Pointer { pointee: Some(id), .. } if id == pixel));
    assert!(matches!(&info.types[result("All").expect("array")],
        Type::Array { element: Some(id), dims } if *id == int && dims == &[Some(8)]));
    let Type::Typedef {
        inner: Some(ptr), ..
    } = info.types[result("Fn").expect("callback")]
    else {
        panic!("missing procedure type");
    };
    let Type::Pointer {
        pointee: Some(sig), ..
    } = info.types[ptr]
    else {
        panic!("missing procedure pointer");
    };
    assert!(matches!(info.types[sig], Type::Function { ret: Some(id), .. } if id == int));
}

#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_points_enum_members_and_results_to_their_definitions() {
    use crate::badc_backend::debug_model::Type;
    let src = "MODULE Debug;
        TYPE Unused = (one, two);
             Shade = (red, green, blue);
             Direction = (left, right);
             Pixel = RECORD shade: Shade; direction: Direction END;
        VAR pixel: Pixel;
        PROCEDURE Read(): Shade; BEGIN RETURN pixel.shade END Read;
        BEGIN pixel.shade := Read(); pixel.direction := left END Debug.";
    let target = crate::Target::LinuxX64;
    let prog = compile_with_options(
        src,
        CompileOptions {
            target,
            ..Default::default()
        },
    )
    .expect("compile");
    assert_eq!(prog.enums.len(), 2);
    let info = crate::badc_backend::elf_debug_info(&prog, target);
    let unit = &info.units[0];
    let pixel = unit
        .globals
        .iter()
        .find(|g| g.name == "Debug.pixel")
        .expect("pixel");
    let Type::Aggregate { members, .. } = &info.types[pixel.ty.expect("Pixel")] else {
        panic!("missing Pixel record");
    };
    let shade = members[0].ty.expect("Shade");
    let direction = members[1].ty.expect("Direction");
    assert!(matches!(&info.types[shade],
        Type::Enum { name: Some(n), size: 1, enumerators }
        if n == "Shade" && enumerators == &[("red".into(), 0), ("green".into(), 1), ("blue".into(), 2)]));
    assert!(matches!(&info.types[direction],
        Type::Enum { name: Some(n), .. } if n == "Direction"));
    let read = unit
        .functions
        .iter()
        .find(|f| f.name.ends_with("Read"))
        .expect("Read");
    assert!(matches!(info.types[read.ty], Type::Function { ret: Some(id), .. } if id == shade));
}

/// A program exercising GNU Modula-2's ASM statement in `x86` or AArch64
/// form: an output tied to an input by a matching constraint, a named
/// read-write operand and, with `imm_and_memory`, an immediate and a memory
/// input. Its exit status is 42.
#[cfg(feature = "inline-asm")]
fn asm_operands_program(x86: bool, imm_and_memory: bool) -> alloc::string::String {
    let (add, twice, bump, load) = if x86 {
        (
            r#"ASM("addq %2, %0" : "=r" (out) : "0" (a), "r" (b))"#,
            r#"ASM VOLATILE("addq %[x], %[x]" : [x] "+r" (v) : : "cc")"#,
            r#"ASM("addq %2, %0" : "=r" (out) : "0" (a), "i" (2))"#,
            r#"ASM("movq %1, %0" : "=r" (out) : "m" (g))"#,
        )
    } else {
        (
            r#"ASM("add %0, %1, %2" : "=r" (out) : "r" (a), "r" (b))"#,
            r#"ASM VOLATILE("add %[x], %[x], %[x]" : [x] "+r" (v) : : "cc")"#,
            r#"ASM("add %0, %1, %2" : "=r" (out) : "r" (a), "i" (2))"#,
            r#"ASM("ldr %0, %1" : "=r" (out) : "m" (g))"#,
        )
    };
    let tail = if imm_and_memory {
        "HALT(VAL(INTEGER, Add(n, Bump(Load() + 15))))"
    } else {
        "HALT(VAL(INTEGER, Add(n, 22)))"
    };
    alloc::format!(
        "MODULE AsmOps;\nVAR g, n: LONGCARD;\n\
         PROCEDURE Add(a, b: LONGCARD): LONGCARD;\nVAR out: LONGCARD;\n\
         BEGIN {add}; RETURN out END Add;\n\
         PROCEDURE Twice(VAR v: LONGCARD);\nBEGIN {twice} END Twice;\n\
         PROCEDURE Bump(a: LONGCARD): LONGCARD;\nVAR out: LONGCARD;\n\
         BEGIN {bump}; RETURN out END Bump;\n\
         PROCEDURE Load(): LONGCARD;\nVAR out: LONGCARD;\n\
         BEGIN {load}; RETURN out END Load;\n\
         BEGIN\n  g := 5; n := 10; Twice(n);\n  {tail}\nEND AsmOps.\n"
    )
}

/// GNU Modula-2's ASM statement lowers to the inline assembly C's asm
/// statement lowers to: the interpreter runs either target's template, and
/// the host's runs natively, an immediate and a memory operand included.
#[cfg(feature = "inline-asm")]
#[test]
fn exec_gm2_asm_statement_binds_its_operands() {
    use crate::badc_codegen::Target;
    for (target, x86) in [(Target::LinuxX64, true), (Target::LinuxAarch64, false)] {
        let opts = CompileOptions::for_target(target).with_dialect(Dialect::Gm2Iso);
        let prog = compile_with_options(&asm_operands_program(x86, false), opts)
            .unwrap_or_else(|e| panic!("{target:?}: {e:?}"));
        let status = Vm::new(prog)
            .run()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert_eq!(status, 42, "{target:?}");
    }
    let x86 = cfg!(target_arch = "x86_64");
    run_all_backends_in(Dialect::Gm2Iso, &asm_operands_program(x86, false), 42);
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Iso);
    let prog = compile_with_options(&asm_operands_program(x86, true), opts).expect("compiles");
    assert_eq!(jit_run(&prog, &[]).expect("JIT"), 42);
}

/// Each target's code holds the ASM statement's instruction with its
/// operands bound to registers, and the memory operand addressed through
/// one.
#[cfg(all(feature = "inline-asm", feature = "listing"))]
#[test]
fn gm2_asm_statement_emits_its_instruction_with_bound_operands() {
    use crate::{NativeOptions, OutputKind, Target, emit_native_reporting};
    let x86_reg = |s: &str| s.starts_with("%r") && s.len() <= 4;
    let a64_reg = |s: &str| s.starts_with('x') && s[1..].parse::<u8>().is_ok();
    for (target, x86) in [(Target::LinuxX64, true), (Target::LinuxAarch64, false)] {
        let opts = CompileOptions::for_target(target).with_dialect(Dialect::Gm2Iso);
        let prog = compile_with_options(&asm_operands_program(x86, true), opts).expect("compiles");
        let native = NativeOptions {
            output_kind: OutputKind::Relocatable,
            listing: true,
            ..NativeOptions::new()
        };
        let out = emit_native_reporting(prog, target, native, None).expect("emits");
        let insns: alloc::vec::Vec<(&str, alloc::vec::Vec<&str>)> = (out.listing.lines())
            .filter_map(|l| {
                let (head, ops) = l.split_once('\t')?;
                Some((head.split_whitespace().last()?, ops.split(", ").collect()))
            })
            .collect();
        let has =
            |m: &str, f: &dyn Fn(&[&str]) -> bool| insns.iter().any(|(mn, ops)| *mn == m && f(ops));
        if x86 {
            assert!(has("addq", &|o| o.len() == 2 && o.iter().all(|r| x86_reg(r))));
            assert!(has("addq", &|o| o.len() == 2
                && o[0] == "$0x2"
                && x86_reg(o[1])));
            assert!(has("movq", &|o| o.len() == 2
                && o[0].starts_with("(%r")
                && x86_reg(o[1])));
        } else {
            assert!(has("add", &|o| o.len() == 3 && o.iter().all(|r| a64_reg(r))));
            assert!(has("add", &|o| o.len() == 3
                && o[2] == "#0x2"
                && a64_reg(o[1])));
            assert!(has("ldr", &|o| o.len() == 2
                && a64_reg(o[0])
                && o[1].starts_with("[x")));
        }
    }
}

/// `Flush`, which the FINALLY part of `InOut` runs, flushes `stdout`, not
/// every stream of the process: the JIT runs a program in a process that
/// holds the lock of a stream the program does not own.
#[test]
#[cfg(all(unix, feature = "std"))]
fn console_flush_leaves_other_streams() {
    use core::ffi::c_void;
    unsafe extern "C" {
        fn tmpfile() -> *mut c_void;
        fn flockfile(f: *mut c_void);
        fn funlockfile(f: *mut c_void);
        fn fclose(f: *mut c_void) -> i32;
    }
    let src = "MODULE T;\nFROM InOut IMPORT WriteLn;\nBEGIN\n  WriteLn\nEND T.\n";
    let prog = compile(src).unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    assert_eq!(Vm::new(prog.clone()).run().expect("VM failed"), 0);
    let held = unsafe { tmpfile() };
    assert!(!held.is_null(), "tmpfile");
    unsafe { flockfile(held) };
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(jit_run(&prog, &[]).map_err(|e| alloc::format!("{e}")));
    });
    let status = ended.recv_timeout(std::time::Duration::from_secs(20));
    unsafe {
        funlockfile(held);
        fclose(held);
    }
    let status = status.expect("the program's end waited on a stream it does not own");
    assert_eq!(status, Ok(0));
}

/// GNU WORD is four bytes even with eight-byte addresses. VAR arguments
/// alias a same-size object, including a SHORTREAL's raw representation.
#[test]
fn gm2_word_is_word32_and_aliases_four_byte_storage() {
    let src = r#"
MODULE Words;
FROM SYSTEM IMPORT WORD, WORD32, ADDRESS, TSIZE, LOCSPERWORD;
TYPE R = RECORD i: INTEGER; x: SHORTREAL; guard: CARDINAL END;
     F = PROCEDURE(VAR WORD32);
VAR r: R; f: F; w: WORD;
PROCEDURE Put(VAR v: WORD);
BEGIN v := INTEGER(1) END Put;
PROCEDURE Float(VAR v: WORD);
BEGIN v := 3F800000H END Float;
PROCEDURE Count(VAR a: ARRAY OF WORD): CARDINAL;
BEGIN RETURN HIGH(a) + 1 END Count;
BEGIN
  IF (TSIZE(WORD) # 4) OR (TSIZE(ADDRESS) # 8) OR (LOCSPERWORD # 8) THEN HALT(1) END;
  r.guard := 77; r.x := 2.0;
  f := Put; f(r.i);
  IF (r.i # 1) OR (r.x # 2.0) THEN HALT(2) END;
  Float(r.x);
  IF (r.x # 1.0) OR (r.guard # 77) THEN HALT(3) END;
  IF Count(r) # 3 THEN HALT(4) END;
  w := r.x; r.i := w;
  IF r.i # 3F800000H THEN HALT(5) END
END Words.
"#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 0);
        for ty in ["SHORTINT", "CHAR", "LONGINT", "ADDRESS"] {
            let source = format!(
                "MODULE W; FROM SYSTEM IMPORT ADDRESS, WORD; VAR x:{ty};
                 PROCEDURE P(VAR y: WORD); BEGIN END P; BEGIN P(x) END W."
            );
            let options = CompileOptions::for_target(Target::LinuxX64).with_dialect(dialect);
            let errors = compile_with_options(&source, options).expect_err(ty);
            assert!(
                errors[0].message.contains("VAR argument type"),
                "{ty}: {errors:?}"
            );
        }
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        run_all_backends_in(
            dialect,
            "MODULE W; FROM SYSTEM IMPORT WORD, TSIZE;
            BEGIN IF TSIZE(WORD) # 8 THEN HALT(1) END END W.",
            0,
        );
    }
}

/// An `ARRAY OF WORD` formal holds `SIZE(actual) DIV SIZE(WORD)` whole words of
/// its actual, an open-array actual smaller than a word raises, and a string
/// constant is padded with 0C to whole words.
#[test]
fn exec_array_of_word_covers_whole_words_of_the_actual() {
    let src = "
MODULE WordUnits;
FROM SYSTEM IMPORT WORD;
TYPE R12 = RECORD a, b, c: INTEGER END;
     R16 = RECORD a, b, c, d: INTEGER END;
VAR r12: R12; r16: R16; a3: ARRAY [0..2] OF INTEGER; s: ARRAY [0..2] OF CHAR;
    score: CARDINAL;
PROCEDURE HighVar(VAR x: ARRAY OF WORD): CARDINAL;
BEGIN RETURN HIGH(x) END HighVar;
PROCEDURE HighVal(x: ARRAY OF WORD): CARDINAL;
BEGIN RETURN HIGH(x) END HighVal;
PROCEDURE Pass(VAR c: ARRAY OF CHAR): BOOLEAN;
BEGIN
  RETURN HighVar(c) = 0
EXCEPT
  RETURN TRUE
END Pass;
BEGIN
  score := 0;
  IF HighVar(r12) = 0 THEN INC(score) END;
  IF HighVar(r16) = 1 THEN INC(score) END;
  IF HighVal(a3) = 0 THEN INC(score) END;
  IF Pass(s) THEN INC(score) END;
  IF HighVal('ABCDEFGHI') = 1 THEN INC(score) END;
  HALT(score)
END WordUnits.
";
    run_all_backends(src, 5);
}

/// A WITH statement's field identifiers hide outer names of the same
/// spelling in its body: in calls as statements and in expressions, in
/// reads and writes, and an inner WITH's fields hide an outer one's.
#[test]
fn exec_with_fields_hide_outer_names() {
    let src = "
MODULE WithScope;
TYPE Act = PROCEDURE (): CARDINAL;
     Run = PROCEDURE;
     R = RECORD act: Act; run: Run; v: CARDINAL END;
     S = RECORD v: CARDINAL END;
VAR r: R; s: S; v, score: CARDINAL;
PROCEDURE act(): CARDINAL; BEGIN RETURN 1 END act;
PROCEDURE run; BEGIN score := 1000 END run;
PROCEDURE Field(): CARDINAL; BEGIN RETURN 10 END Field;
PROCEDURE FieldRun; BEGIN INC(score, 100) END FieldRun;
BEGIN
  score := 0; v := 7; s.v := 3;
  r.act := Field; r.run := FieldRun; r.v := 0;
  WITH r DO
    INC(score, act());
    run;
    v := 20;
    WITH s DO INC(score, v) END;
    INC(score, v)
  END;
  IF (v = 7) & (r.v = 20) THEN INC(score, 1) END;
  HALT(score)
END WithScope.
";
    run_all_backends(src, 134);
}

/// A CHAR in 200C..377C is one byte of a string constant, in a literal and
/// in a concatenation, as a constant and inline.
#[test]
fn exec_high_chars_are_one_byte_of_a_string() {
    let src = "
MODULE HighChars;
CONST s = 'a' + 300C; t = 377C + 'b' + 200C;
VAR buf: ARRAY [0..7] OF CHAR; c: CHAR; score: CARDINAL;
BEGIN
  score := 0;
  IF LENGTH(s) = 2 THEN INC(score) END;
  buf := s;
  IF (ORD(buf[1]) = 192) & (buf[2] = 0C) THEN INC(score) END;
  buf := t;
  IF (ORD(buf[0]) = 255) & (buf[1] = 'b') & (ORD(buf[2]) = 128) & (LENGTH(t) = 3) THEN
    INC(score)
  END;
  c := 300C;
  buf := 'x' + 300C;
  IF (ORD(buf[1]) = ORD(c)) & (buf[2] = 0C) THEN INC(score) END;
  HALT(score)
END HighChars.
";
    run_all_backends(src, 4);
}

/// A string constant of length 0 or 1 where a scalar is expected is the
/// CHAR it holds: VAL, INT, ORD, CAP, a relation, IN, a set element and an
/// assignment to BYTE. CAST of a longer string transfers its bytes.
#[test]
fn exec_a_one_character_string_is_a_char_operand() {
    let src = "
MODULE OneChar;
FROM SYSTEM IMPORT BYTE, CAST;
TYPE CS = SET OF CHAR;
CONST a = 'A'; e = '';
VAR c: CARDINAL; i: INTEGER; s: CS; score: CARDINAL; b: BYTE;
BEGIN
  score := 0;
  b := 'A';
  IF CAST(CHAR, b) = 'A' THEN INC(score) END;
  c := CAST(CARDINAL, 'abc'); IF c = 636261H THEN INC(score) END;
  c := VAL(CARDINAL, 'A'); IF c = 65 THEN INC(score) END;
  c := VAL(CARDINAL, a); IF c = 65 THEN INC(score) END;
  i := INT('A'); IF i = 65 THEN INC(score) END;
  c := ORD(''); IF c = 0 THEN INC(score) END;
  c := ORD(e); IF c = 0 THEN INC(score) END;
  IF CAP('b') = 'B' THEN INC(score) END;
  IF 'A' < 'B' THEN INC(score) END;
  s := CS{'x'}; INCL(s, 'y');
  IF ('x' IN s) & ('y' IN s) & ~('z' IN s) THEN INC(score) END;
  HALT(score)
END OneChar.
";
    run_all_backends(src, 10);
}

/// A constant equals the same expression evaluated at run time: CAST
/// transfers bits, VAL converts the value, REAL operations round to REAL
/// after each step, and a real literal expression is one constant inline
/// and declared.
#[test]
fn exec_constants_fold_as_the_run_time_computes() {
    let src = "
MODULE Fold;
FROM SYSTEM IMPORT CAST;
CONST bits = CAST(CARDINAL, FLOAT(1));
      tiny = CAST(REAL, VAL(CARDINAL, 1));
      one = VAL(REAL, TRUE);
      d = FLOAT(16777217) - FLOAT(16777216);
      s = 0.1 + 0.6;
      a = INT('A');
      o = ORD(BITSET{1});
      big = VAL(LONGCARD, 18446744073709551615) DIV 2;
VAR c: CARDINAL; r, x: REAL; n, m: LONGCARD; score: CARDINAL;
BEGIN
  score := 0;
  r := 1.0; IF bits = CAST(CARDINAL, r) THEN INC(score) END;
  c := 1; IF tiny = CAST(REAL, c) THEN INC(score) END;
  IF one = 1.0 THEN INC(score) END;
  c := 16777217; r := FLOAT(c); c := 16777216; x := FLOAT(c);
  IF d = r - x THEN INC(score) END;
  x := 0.1 + 0.6; r := s;
  IF r = x THEN INC(score) END;
  IF (a = 65) & (o = 2) THEN INC(score) END;
  n := MAX(LONGCARD); m := n DIV 2;
  IF big = m THEN INC(score) END;
  HALT(score)
END Fold.
";
    run_all_backends(src, 7);
}

/// CASE labels, subrange and array bounds, FOR steps and LEN dimensions
/// are folded by the rules a CONST declaration is folded by.
#[test]
fn exec_constant_sites_fold_as_declarations() {
    let src = "
MODULE Sites;
TYPE Color = (red, green, blue, black, white);
     Mid = [green..VAL(Color, ORD(white) - 1)];
     Low = ['a'..CHR(ORD('a') + 2)];
     Neg = [-(2 * 3)..ABS(-3)];
VAR a: ARRAY [0..2 * 3 - 1] OF Mid; i, n, score: INTEGER; c: CHAR;
BEGIN
  score := 0;
  IF (ORD(MAX(Mid)) = 3) & (MAX(Low) = 'c') & (MIN(Neg) = -6) THEN INC(score) END;
  IF (HIGH(a) = 5) & (LEN(a, 2 DIV 2 - 1) = 6) THEN INC(score) END;
  i := 9;
  CASE i OF ORD(TRUE): | 3 * 3: INC(score) ELSE END;
  c := 'b';
  CASE c OF 'a': | CHR(ORD('a') + 1): INC(score) ELSE END;
  n := 0;
  FOR i := 10 TO 1 BY -(2 * 2) DO INC(n) END;
  IF n = 3 THEN INC(score) END;
  HALT(score)
END Sites.
";
    run_all_backends(src, 5);
}

/// A literal operand of ABS, BNOT, CAST and a type transfer gives the same
/// value declared as a constant and written inline.
#[test]
fn exec_a_literal_operand_takes_its_context_type() {
    let src = "
MODULE Lits;
FROM SYSTEM IMPORT CAST;
CONST k = ABS(-3000000000);
      m = CAST(LONGCARD, 18446744073709551615);
      n = LONGINT(3000000000);
VAR l: LONGINT; c: CARDINAL; lc: LONGCARD; i: INTEGER; score: CARDINAL;
BEGIN
  score := 0;
  l := ABS(-3000000000); IF l = k THEN INC(score) END;
  i := CAST(INTEGER, 0FFFFFFFFH); IF i = -1 THEN INC(score) END;
  c := BNOT 0; IF c = MAX(CARDINAL) THEN INC(score) END;
  l := BNOT 0; IF l = -1 THEN INC(score) END;
  lc := CAST(LONGCARD, 18446744073709551615); IF lc = m THEN INC(score) END;
  l := LONGINT(3000000000); IF l = n THEN INC(score) END;
  HALT(score)
END Lits.
";
    run_all_backends(src, 6);
}

/// A WORD takes a value of its size by a bit transfer, in an assignment and
/// for a value parameter: a record's bytes, not its address, and a
/// LONGREAL's bits, at -O as at -O0.
#[test]
fn exec_word_compatibility_transfers_the_bits() {
    let src = "
MODULE WordBits;
FROM SYSTEM IMPORT WORD, CAST;
TYPE R = RECORD a, b: INTEGER END;
VAR r: R; w: WORD; x: LONGREAL; score: CARDINAL;
PROCEDURE Bits(v: WORD): LONGCARD;
BEGIN
  RETURN CAST(LONGCARD, v)
END Bits;
BEGIN
  score := 0;
  r.a := 1; r.b := 2;
  IF Bits(r) = 200000001H THEN INC(score) END;
  w := r;
  IF CAST(LONGCARD, w) = 200000001H THEN INC(score) END;
  x := 1.5;
  IF Bits(x) = 3FF8000000000000H THEN INC(score) END;
  w := x; x := 0.0; x := w;
  IF x = 1.5 THEN INC(score) END;
  HALT(score)
END WordBits.
";
    run_all_backends(src, 4);
}

/// A procedure a separately compiled module defines is a procedure value, in
/// an assignment, as an argument, and as an operand of `=` and ADR. A
/// variadic procedure and a C procedure with an open-array parameter are not.
#[test]
fn a_separately_compiled_procedure_is_a_procedure_value() {
    let def = "DEFINITION MODULE Procs;\nTYPE P = PROCEDURE (INTEGER): INTEGER;\n\
               PROCEDURE Twice(x: INTEGER): INTEGER;\nEND Procs.\n";
    let main = "MODULE Main;\nFROM SYSTEM IMPORT ADR;\nIMPORT Procs;\nFROM Procs IMPORT Twice;\n\
                VAR p: Procs.P;\n\
                PROCEDURE Apply(f: Procs.P; x: INTEGER): INTEGER;\nBEGIN RETURN f(x) END Apply;\n\
                BEGIN\n  p := Procs.Twice;\n  IF (p = Twice) AND (ADR(Twice) # NIL) THEN\n\
                    HALT(Apply(p, 10) + Apply(Twice, 1))\n  END\nEND Main.\n";
    compile_modules(&[def], &[], main, CompileOptions::default()).expect("compiles");
    let c_def = "DEFINITION MODULE FOR \"C\" CLib;\n\
                 PROCEDURE printf(f: ARRAY OF CHAR; ...): INTEGER;\n\
                 PROCEDURE puts(s: ARRAY OF CHAR): INTEGER;\n\
                 PROCEDURE abs(x: INTEGER): INTEGER;\nEND CLib.\n";
    let values = "MODULE Main;\nIMPORT CLib;\n\
                  TYPE S = PROCEDURE (ARRAY OF CHAR): INTEGER;\n\
                  VAR s: S; a: PROCEDURE (INTEGER): INTEGER;\n\
                  BEGIN\n  a := CLib.abs;\n  s := CLib.puts;\n  s := CLib.printf\nEND Main.\n";
    let errs = compile_modules(&[c_def], &[], values, CompileOptions::default()).unwrap_err();
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert!(
        (errs.iter()).all(|e| e.message.contains("cannot be a procedure value")),
        "{errs:?}"
    );
}

/// A variant part's labels are case labels of its tag type: constants of
/// that type, nonempty ranges, and no value labeling two variants. The tag
/// type is ordinal.
#[test]
fn variant_labels_are_checked_as_case_labels() {
    let ok = "MODULE V;\nTYPE C = (red, green, blue);\n\
              R = RECORD CASE c: C OF red: a: CHAR | green..blue: b: INTEGER END END;\n\
              S = RECORD CASE : CARDINAL OF 0, 2..4: x: CHAR | 1, 5: y: REAL\n\
              ELSE z: BOOLEAN END END;\n\
              VAR r: R; s: S;\nBEGIN r.c := red; s.x := 'a'\nEND V.\n";
    compile_modules(&[], &[], ok, CompileOptions::default()).expect("compiles");
    let bad = "MODULE V;\nTYPE R = RECORD CASE t: CARDINAL OF\n\
               'x': a: CHAR\n| undeclared: b: INTEGER\n| 5..2: c: REAL\n\
               | 1: d: BOOLEAN\n| 0..1: e: CHAR\nEND END;\n\
               Q = RECORD CASE u: REAL OF 1: f: CHAR END END;\nBEGIN\nEND V.\n";
    let errs = compile_modules(&[], &[], bad, CompileOptions::default()).unwrap_err();
    for want in [
        "a CASE label is not of the selector's type",
        "undeclared identifier 'undeclared'",
        "CASE label range lower bound exceeds upper bound",
        "a CASE label repeats a value of an earlier label",
        "a variant tag must have ordinal type",
    ] {
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{want}: {errs:?}"
        );
    }
}

/// A standard procedure has no procedure value: a constant naming one, an
/// assignment of one, and one passed as an argument are refused, while a
/// constant naming a library procedure stays its alias. A call of a refused
/// constant adds no diagnostic; a call of another constant is refused.
#[test]
fn a_standard_procedure_is_not_a_procedure_value() {
    let ok = "MODULE P;\nIMPORT STextIO;\nCONST ws = STextIO.WriteString;\n\
              BEGIN ws('x')\nEND P.\n";
    compile_modules(&[], &[], ok, CompileOptions::default()).expect("compiles");
    let bad = "MODULE P;\nFROM SYSTEM IMPORT ADR;\nTYPE F = PROCEDURE (CHAR): CHAR;\n\
               CONST myfunc = CAP;\nVAR f: F;\n\
               PROCEDURE Take(g: F); BEGIN END Take;\n\
               CONST five = 5;\n\
               BEGIN\n  f := CAP;\n  Take(CAP);\n  IF ADR = NIL THEN END;\n\
               IF myfunc('a') = 'A' THEN END;\n  five(1)\nEND P.\n";
    let errs = compile_modules(&[], &[], bad, CompileOptions::default()).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let refused = "a standard procedure cannot be a procedure value";
    assert_eq!(
        messages,
        [
            refused,
            refused,
            refused,
            refused,
            "a constant is not a procedure"
        ],
        "{errs:?}"
    );
}

/// SYSTEM.DIFADR is an INTEGER: it compares with and assigns to INTEGER, and a
/// difference outside INTEGER raises the conversion's exception.
#[test]
fn exec_difadr_is_an_integer_difference() {
    let src = "
MODULE DifAdr;
IMPORT M2EXCEPTION;
FROM M2EXCEPTION IMPORT M2Exceptions;
FROM SYSTEM IMPORT ADDRESS, ADR, ADDADR, DIFADR, MAKEADR, TSIZE, LOC;
VAR a: ARRAY [0..3] OF INTEGER; p, q: ADDRESS; n: INTEGER; score: CARDINAL;
PROCEDURE Far(x, y: ADDRESS): CARDINAL;
VAR d: INTEGER;
BEGIN
  d := DIFADR(x, y);
  RETURN 0
EXCEPT
  IF M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = rangeException) THEN RETURN 2 END;
  IF M2EXCEPTION.IsM2Exception() & (M2EXCEPTION.M2Exception() = wholeValueException) THEN RETURN 3 END;
  RETURN 4
END Far;
BEGIN
  score := 0;
  p := ADR(a[0]); q := ADR(a[1]);
  IF DIFADR(q, p) = INTEGER(TSIZE(INTEGER)) THEN INC(score) END;
  n := DIFADR(p, q);
  IF n = -4 THEN INC(score) END;
  q := ADDADR(p, 100000000H);
  INC(score, 10 * Far(q, p));
  HALT(score)
END DifAdr.
";
    run_all_backends(src, 32);
}

/// A case label is a constant of the selector's type and so lies in its
/// range, in a CASE statement and in a variant part, as an out-of-range
/// constant is refused in an assignment.
#[test]
fn a_case_label_lies_in_the_selector_range() {
    let ok = "MODULE L;\nTYPE C = (red, green, blue); G = [green..blue]; D = ['0'..'9'];\n\
              R = RECORD CASE g: G OF green: a: CHAR | blue: b: INTEGER END END;\n\
              VAR g: G; d: D; s: [1..5]; r: R;\nBEGIN\n\
              g := blue; d := '7'; s := 5;\n\
              CASE g OF green: | blue: END;\n\
              CASE d OF '0'..'4': | '5'..'9': END;\n\
              CASE s OF 1..3: | 4, 5: END\nEND L.\n";
    compile_modules(&[], &[], ok, CompileOptions::default()).expect("compiles");
    let bad = "MODULE L;\nTYPE C = (red, green, blue); G = [green..blue]; Digit = [0..9];\n\
               R = RECORD CASE t: Digit OF 0: a: CHAR | 10: b: INTEGER END END;\n\
               VAR c: CARDINAL; g: G; d: ['0'..'9']; s: [1..5];\nBEGIN\n\
               CASE c OF -1: | 1: END;\n\
               CASE g OF red: | blue: END;\n\
               CASE d OF 'a': | '0': END;\n\
               CASE s OF 3..7: END\nEND L.\n";
    let errs = compile_modules(&[], &[], bad, CompileOptions::default()).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "the constant 10 is outside the type's range 0..9",
            "the constant -1 is outside the type's range 0..4294967295",
            "the constant 0 is outside the type's range 1..2",
            "the constant 97 is outside the type's range 48..57",
            "the constant 7 is outside the type's range 1..5",
        ],
        "{errs:?}"
    );
}

/// A set constructor without a type identifier is a BITSET in an expression,
/// whatever set its context expects; as a component of a typed constructor
/// it is a value of the component's type.
#[test]
fn an_untyped_set_constructor_is_a_bitset() {
    let bad = "MODULE U;\nTYPE Small = SET OF [0..31];\nVAR s: Small; b: BITSET;\n\
               BEGIN\n  b := {1, 3};\n  s := {1, 3};\n  IF s = {} THEN END\nEND U.\n";
    let errs = compile_modules(&[], &[], bad, CompileOptions::default()).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "expression type is not assignment-compatible with target type",
            "incompatible SET operand types",
        ],
        "{errs:?}"
    );
}

/// Components of typed array and record constructors that are untyped set
/// constructors take the component's set type, in a constant and at run
/// time.
#[test]
fn exec_an_untyped_component_takes_the_component_type() {
    let src = "
MODULE Components;
TYPE S = SET OF [0..7]; A = ARRAY [0..1] OF S; R = RECORD s: S; n: INTEGER END;
CONST c = A{{1}, {2}}; r = R{{3}, 4};
VAR a: A; x: R; k: INTEGER; score: CARDINAL;
BEGIN
  score := 0;
  a := c; x := r;
  IF (1 IN a[0]) AND (2 IN a[1]) AND (3 IN x.s) AND (x.n = 4) THEN INC(score) END;
  k := 5;
  a := A{{k}, {}};
  x := R{{k, 6}, k};
  IF (a[0] = S{5}) AND (a[1] = S{}) AND (x.s = S{5, 6}) AND (x.n = 5) THEN INC(score) END;
  HALT(score)
END Components.
";
    run_all_backends(src, 2);
}

/// WORD16 and WORD32 are storage types of their size: they take a value of a
/// type of that size bit for bit, and a whole-number constant that fits.
/// CSIZE_T and CSSIZE_T are C's size_t and ssize_t.
#[test]
fn exec_sized_words_transfer_their_bits() {
    let src = "
MODULE Words;
FROM SYSTEM IMPORT WORD16, WORD32, BYTE, CSIZE_T, CSSIZE_T, TSIZE;
VAR w16: WORD16; w32: WORD32; b: BYTE; c16: CARDINAL16; i16: INTEGER16;
    c: CARDINAL; n: CSIZE_T; m: CSSIZE_T; score: CARDINAL;
PROCEDURE Less(k: CSIZE_T): CSSIZE_T;
BEGIN
  RETURN VAL(CSSIZE_T, k) - 11
END Less;
BEGIN
  score := 0;
  IF (TSIZE(WORD16) = 2) & (TSIZE(WORD32) = 4) & (TSIZE(CSIZE_T) = 8) THEN INC(score) END;
  c16 := 65535; w16 := c16; i16 := w16;
  IF i16 = -1 THEN INC(score) END;
  w16 := -2; c16 := w16;
  IF c16 = 65534 THEN INC(score) END;
  w32 := 1; c := w32;
  IF c = 1 THEN INC(score) END;
  b := 255; w32 := 4294967295; c := w32;
  IF c = 4294967295 THEN INC(score) END;
  n := 10; m := Less(n);
  IF m = -1 THEN INC(score) END;
  HALT(score)
END Words.
";
    run_all_backends(src, 6);
}

/// A constant taken by a storage type fits in its size, and a storage type
/// has no arithmetic.
#[test]
fn a_constant_fits_its_storage_type() {
    let bad = "MODULE S;\nFROM SYSTEM IMPORT WORD16, WORD32, BYTE;\n\
               VAR w: WORD16; v: WORD32; b: BYTE; c: CARDINAL;\nBEGIN\n\
               w := 65536; b := 256; b := -129; v := v + v; w := c\nEND S.\n";
    let errs = compile_modules(&[], &[], bad, CompileOptions::default()).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "the constant 65536 is outside the type's range -32768..65535",
            "the constant 256 is outside the type's range -128..255",
            "the constant -129 is outside the type's range -128..255",
            "incompatible binary operand types",
            "expression type is not assignment-compatible with target type",
        ],
        "{errs:?}"
    );
}

/// gm2's CSIZE_T and CSSIZE_T are whole-number types of their own: an
/// operation with one takes the other operand's type, and a VAR parameter of
/// either takes a whole-number variable of its size.
#[test]
fn c_size_types_are_compatible_with_whole_numbers() {
    let decls = "MODULE S;\nFROM SYSTEM IMPORT CSIZE_T, CSSIZE_T;\n\
                 VAR i: INTEGER; c: CARDINAL; l: LONGINT; lc: LONGCARD; sc: SHORTCARD;\n\
                 n: CSIZE_T; s: CSSIZE_T; b: BOOLEAN;\n\
                 PROCEDURE V(VAR x: CSIZE_T); BEGIN END V;\n\
                 PROCEDURE VS(VAR x: CSSIZE_T); BEGIN END VS;\n\
                 PROCEDURE X(x: INTEGER); BEGIN END X;\nBEGIN\n";
    let accepted = "i := n; n := i; c := n; n := c; l := s; s := l; lc := n; i := s;\n\
                    s := n; n := s; lc := s; b := n = i; b := n = c; b := n = lc;\n\
                    b := n = l; b := s = i; b := s = c; b := s = l; b := n = s;\n\
                    b := n < i; b := n = sc; i := n + i; l := n + i; n := n + i;\n\
                    c := s * c; i := s DIV i; n := n + 1; lc := n + lc; i := i + n;\n\
                    s := s + n; b := (n + n) = i; b := (s + n) = i; b := (n + c) = c;\n\
                    V(lc); V(n); VS(n); VS(l); X(n); X(s); INC(n, i); INC(i, n);\n\
                    FOR n := 1 TO 10 DO END; CASE n OF 1: | 2: ELSE END\nEND S.\n";
    let refused = "b := i = l; b := c = lc; b := i = c; b := (n + i) = l;\n\
                   b := (n + c) = lc; V(c); VS(i)\nEND S.\n";
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        let src = format!("{decls}{accepted}");
        if let Err(errs) = compile_modules(&[], &[], &src, opts.clone()) {
            panic!("{dialect:?}: {errs:?}");
        }
        let src = format!("{decls}{refused}");
        let errs = compile_modules(&[], &[], &src, opts).unwrap_err();
        let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
        let binary = "incompatible binary operand types";
        let var = "VAR argument type does not match parameter type";
        assert_eq!(
            messages,
            [binary, binary, binary, binary, binary, var, var],
            "{errs:?}"
        );
    }
}

/// An operation with CSIZE_T or CSSIZE_T runs in the other operand's type.
#[test]
fn exec_c_size_operations_take_the_other_operand_type() {
    let src = "MODULE S;\nFROM SYSTEM IMPORT CSIZE_T, CSSIZE_T;\n\
               VAR n: CSIZE_T; s: CSSIZE_T; i: INTEGER; c: CARDINAL; l: LONGINT;\nBEGIN\n\
               n := 5; i := -7; l := VAL(LONGINT, n + i);\n\
               s := -7; i := 2; i := s DIV i;\n\
               s := 9; c := 2; c := s DIV c;\n\
               HALT((VAL(INTEGER, l) + 3) * 100 + (i + 5) * 10 + VAL(INTEGER, c))\nEND S.\n";
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Pim);
    let prog = compile_modules(&[], &[], src, opts).unwrap_or_else(|e| panic!("{e:?}"));
    run_program(prog, 114);
}

/// SYSTEM.THROW raises an exception that an EXCEPT part handles and RETRY
/// resumes from; it is not a language exception.
#[test]
fn exec_throw_raises_an_exception() {
    let src = "
MODULE Throw;
IMPORT M2EXCEPTION, EXCEPTIONS;
FROM SYSTEM IMPORT THROW;
VAR tries, score: CARDINAL;
PROCEDURE Fly;
BEGIN
  IF tries < 2 THEN INC(tries); THROW(7) END;
  INC(score, 10)
EXCEPT
  IF EXCEPTIONS.IsExceptionalExecution() & ~M2EXCEPTION.IsM2Exception() THEN INC(score) END;
  RETRY
END Fly;
BEGIN
  tries := 0; score := 0;
  Fly;
  HALT(score)
END Throw.
";
    run_all_backends(src, 12);
}

/// gm2's optional last parameter: a call that omits it passes the default,
/// a constant of the parameter's type; a call through a procedure value
/// passes every argument.
#[test]
fn exec_an_omitted_optional_parameter_takes_its_default() {
    let src = "
MODULE Opt;
CONST Two = 2;
TYPE P2 = PROCEDURE (CARDINAL, CARDINAL): CARDINAL;
VAR pv: P2; last: CHAR; score: CARDINAL;
PROCEDURE Add(a: CARDINAL; [b: CARDINAL = Two * 3]): CARDINAL;
BEGIN
  RETURN a + b
END Add;
PROCEDURE Note([c: CHAR = 'x']);
BEGIN
  last := c
END Note;
BEGIN
  score := Add(1) + Add(1, 2);
  Note;
  IF last = 'x' THEN INC(score) END;
  Note('y');
  IF last = 'y' THEN INC(score) END;
  pv := Add;
  HALT(score + pv(10, 10))
END Opt.
";
    run_all_backends_in(Dialect::Gm2Pim, src, 32);
}

/// The default of a definition module's optional parameter serves its
/// importers; the implementation repeats it or writes only the mark.
#[test]
fn exec_an_optional_parameter_default_comes_from_the_definition() {
    let def = "DEFINITION MODULE Opt;\nPROCEDURE Scale(a: INTEGER; [k: INTEGER = -1]): INTEGER;\n\
               PROCEDURE Shift(a: INTEGER; [k: INTEGER = 3]): INTEGER;\nEND Opt.\n";
    let imp = "IMPLEMENTATION MODULE Opt;\n\
               PROCEDURE Scale(a: INTEGER; [k: INTEGER]): INTEGER;\nBEGIN RETURN a * k END Scale;\n\
               PROCEDURE Shift(a: INTEGER; [k: INTEGER = 3]): INTEGER;\nBEGIN RETURN a + k END Shift;\n\
               END Opt.\n";
    let main = "MODULE Main;\nFROM Opt IMPORT Scale, Shift;\n\
                BEGIN\n  HALT(Scale(5) + Scale(5, 3) + Shift(10) + Shift(10, 7))\nEND Main.\n";
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Pim);
    let prog = compile_modules(&[def], &[imp], main, opts.clone())
        .unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    run_program(prog, 40);
    compile_modules(&[def], &[], main, opts.clone()).expect("a separately compiled module");
    let other = imp.replace("[k: INTEGER = 3]", "[k: INTEGER = 4]");
    let plain = imp.replace("[k: INTEGER])", "k: INTEGER)");
    for bad in [other, plain] {
        let errs = compile_modules(&[def], &[&bad], main, opts.clone()).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.message.contains("parameter default does not match")),
            "{errs:?}"
        );
    }
}

/// An optional parameter is a value parameter, not an open array, with a
/// constant default in range; GNU Modula-2's dialects alone accept it.
#[test]
fn an_optional_parameter_has_a_constant_default() {
    let bad = "MODULE E;\nTYPE Digit = [0..9];\nVAR v: INTEGER; p: PROCEDURE (INTEGER, INTEGER);\n\
               PROCEDURE A(a: INTEGER; [b: INTEGER = 1]); BEGIN END A;\n\
               PROCEDURE B([s: ARRAY OF CHAR = \"x\"]); BEGIN END B;\n\
               PROCEDURE C([c: Digit = 10]); BEGIN END C;\n\
               PROCEDURE D([c: INTEGER = v]); BEGIN END D;\n\
               PROCEDURE F([c: INTEGER]); BEGIN END F;\n\
               BEGIN\n  A(); A(1, 2, 3); p := A; p(1)\nEND E.\n";
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Pim);
    let errs = compile_modules(&[], &[], bad, opts).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "an optional parameter cannot be an open array",
            "the constant 10 is outside the type's range 0..9",
            "expression is not a compile-time constant",
            "the optional parameter of procedure 'F' has no default",
            "expected 1 or 2 argument(s), found 0",
            "expected 1 or 2 argument(s), found 3",
            "expected 2 argument(s), found 1",
        ],
        "{errs:?}"
    );
    let strict = "MODULE S;\nPROCEDURE A([b: INTEGER = 1]); BEGIN END A;\nEND S.\n";
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        assert!(compile_modules(&[], &[], strict, opts).is_err());
    }
}

/// ISO's COROUTINES.NEWCOROUTINE takes its protection as an optional last
/// parameter.
#[test]
fn exec_newcoroutine_takes_an_optional_protection() {
    let src = "
MODULE Coro;
FROM COROUTINES IMPORT COROUTINE, NEWCOROUTINE, TRANSFER;
FROM SYSTEM IMPORT ADR;
VAR main, co: COROUTINE; ws: ARRAY [0..16383] OF CARDINAL; n: CARDINAL;
PROCEDURE Body;
BEGIN
  INC(n); TRANSFER(co, main)
END Body;
BEGIN
  n := 0;
  NEWCOROUTINE(Body, ADR(ws), SIZE(ws), co);
  TRANSFER(main, co);
  NEWCOROUTINE(Body, ADR(ws), SIZE(ws), co, 0);
  TRANSFER(main, co);
  HALT(n)
END Coro.
";
    run_all_backends_in(Dialect::Iso, src, 2);
}

/// An implementation module sees every declaration of its definition
/// module; the definition's EXPORT list governs only its importers.
#[test]
fn exec_an_implementation_sees_unexported_definitions() {
    let def = "DEFINITION MODULE D;\nEXPORT QUALIFIED Run;\n\
               TYPE Handler = PROCEDURE (): INTEGER; Colour = (red, green);\n\
               CONST Base = 30;\nPROCEDURE Run(h: Handler): INTEGER;\nEND D.\n";
    let imp = "IMPLEMENTATION MODULE D;\n\
               PROCEDURE Run(h: Handler): INTEGER;\nVAR c: Colour;\n\
               BEGIN\n  c := green;\n  RETURN h() + Base + VAL(INTEGER, ORD(c))\nEND Run;\nEND D.\n";
    let main = "MODULE Main;\nIMPORT D;\nPROCEDURE Ten(): INTEGER;\nBEGIN RETURN 10 END Ten;\n\
                BEGIN\n  HALT(D.Run(Ten))\nEND Main.\n";
    let opts = CompileOptions::default().with_dialect(Dialect::Gm2Pim);
    let prog = compile_modules(&[def], &[imp], main, opts.clone())
        .unwrap_or_else(|e| panic!("compile failed: {e:?}"));
    run_program(prog, 41);
    let outside = "MODULE Main;\nIMPORT D;\nVAR h: D.Handler;\nEND Main.\n";
    let errs = compile_modules(&[def], &[imp], outside, opts).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        messages,
        ["module 'D' does not export 'Handler'"],
        "{errs:?}"
    );
}

#[test]
fn gm2_char_arithmetic_and_concatenated_character_constants() {
    let src = r#"MODULE Characters;
CONST CRLF = 015C + 012C; Wrapped = 1C - 2C;
VAR c, d: CHAR;
PROCEDURE Check(s: ARRAY OF CHAR);
BEGIN
  IF (s[0] # 015C) OR (s[1] # 012C) THEN HALT(1) END
END Check;
BEGIN
  Check(CRLF);
  Check(CHR(13) + CHR(10));
  c := 'd'; d := 'a';
  IF (c - 'a' # 3C) OR (c - d # 3C) THEN HALT(2) END;
  c := 377C; d := 2C;
  IF (c + d # 1C) OR (c * d # 376C) THEN HALT(3) END;
  IF (c DIV d # 177C) OR (c MOD d # 1C) OR (c / d # 177C) THEN HALT(4) END;
  IF Wrapped # c THEN HALT(5) END;
  HALT(42)
END Characters."#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
        let opts = CompileOptions::default().with_dialect(dialect);
        for expr in ["c + 1", "1 - c", "015C + 012C", "c + 'ab'"] {
            let src = format!("MODULE M; VAR c: CHAR; BEGIN c := {expr} END M.");
            compile_with_options(&src, opts.clone()).expect_err(expr);
        }
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        for expr in ["c - 'a'", "c + c", "015C + 012C"] {
            let src = format!("MODULE M; VAR c: CHAR; BEGIN c := {expr} END M.");
            compile_with_options(&src, opts.clone()).expect_err(expr);
        }
    }
}

#[test]
fn gm2_unsigned_constants_wrap_at_the_operand_width() {
    let src = r#"MODULE Constants;
CONST Wide = MAX(LONGCARD) * MAX(LONGCARD);
VAR result: LONGINT;
BEGIN
  result := MAX(CARDINAL) + MAX(CARDINAL);
  IF result # 4294967294 THEN HALT(1) END;
  IF (Wide # 1) OR (MAX(SHORTCARD) + 1 # 0) THEN HALT(2) END;
  IF (0 - MAX(CARDINAL) # 1) OR (0101A # 5) OR (01AH # 26) THEN HALT(3) END;
  HALT(42)
END Constants."#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
        let opts = CompileOptions::default().with_dialect(dialect);
        for expr in ["MAX(INTEGER) + 1", "MAX(CARDINAL) DIV 0"] {
            let src = format!("MODULE M; CONST n = {expr}; END M.");
            compile_with_options(&src, opts.clone()).expect_err(expr);
        }
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        let src = "MODULE M; CONST n = MAX(CARDINAL) + 1; END M.";
        compile_with_options(src, opts).expect_err("strict unsigned overflow");
    }
}

#[test]
fn gm2_unsigned_comparisons_use_the_typed_operand_width() {
    let src = r#"MODULE Compare;
FROM SYSTEM IMPORT CARDINAL8, CARDINAL64;
VAR wide: CARDINAL64; small: CARDINAL8;
BEGIN
  wide := MAX(CARDINAL64);
  IF (wide # -1) OR (-1 # wide) OR (wide <= -2) THEN HALT(1) END;
  small := 0;
  IF (small # 256) OR (small < 256) OR (-1 <= small) THEN HALT(2) END;
  IF MAX(CARDINAL) # -1 THEN HALT(3) END;
  HALT(42)
END Compare."#;
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, src, 42);
        let opts = CompileOptions::default().with_dialect(dialect);
        let bad = "MODULE M; VAR c: CARDINAL; BEGIN c := -1 END M.";
        compile_with_options(bad, opts).expect_err("negative assignment");
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let src = "MODULE M; VAR c: CARDINAL; BEGIN c := MAX(CARDINAL);
                   IF c > -1 THEN HALT(42) END END M.";
        run_all_backends_in(dialect, src, 42);
    }
}

#[test]
fn gm2_fixed_arrays_with_matching_bounds_and_elements() {
    let source = |other: &str, statement: &str| {
        format!(
            "MODULE Arrays;
             TYPE Alias = REAL; A = ARRAY [0..1] OF REAL; B = {other};
             VAR x: A; y: B;
             PROCEDURE Update(copy: A; VAR out: A);
             BEGIN
               copy[0] := 5.0;
               out[1] := copy[0] + copy[1]
             END Update;
             BEGIN {statement} END Arrays."
        )
    };
    let matching = "ARRAY [0..1] OF Alias";
    let program = source(
        matching,
        "y[0] := 1.0; y[1] := 2.0; x := y; Update(y, y);
         IF (x[0] = 1.0) AND (x[1] = 2.0) AND (y[0] = 1.0) AND (y[1] = 7.0)
         THEN HALT(42) END",
    );
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, &program, 42);
        let opts = CompileOptions::default().with_dialect(dialect);
        for other in [
            "ARRAY [1..2] OF REAL",
            "ARRAY [0..2] OF REAL",
            "ARRAY [0..1] OF SHORTREAL",
            "ARRAY [0..1] OF LONGCARD",
            "ARRAY BOOLEAN OF REAL",
        ] {
            for stmt in ["x := y", "Update(y, x)", "Update(x, y)"] {
                compile_with_options(&source(other, stmt), opts.clone()).expect_err(other);
            }
        }
    }
    for dialect in [Dialect::Pim, Dialect::Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        for stmt in ["x := y", "Update(y, x)", "Update(x, y)"] {
            compile_with_options(&source(matching, stmt), opts.clone()).expect_err(stmt);
        }
    }
}

/// Isolate the procedure signature in gm2's badproctype.mod. An unrelated
/// assignment of an array of SHORTREAL to one of REAL also fails there.
#[test]
fn open_array_formals_distinguish_shortreal_from_real() {
    let src = "MODULE P;\nTYPE Op = PROCEDURE (VAR ARRAY OF REAL);\nVAR f: Op;\n\
               PROCEDURE G(VAR x: ARRAY OF SHORTREAL); BEGIN END G;\n\
               BEGIN f := G END P.\n";
    for dialect in [Dialect::Pim, Dialect::Iso, Dialect::Gm2Pim, Dialect::Gm2Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        let errs = compile_with_options(src, opts.clone()).unwrap_err();
        assert_eq!(errs.len(), 1, "{dialect:?}: {errs:?}");
        assert!(
            errs[0].message.contains("not assignment-compatible"),
            "{errs:?}"
        );
        compile_with_options(&src.replace("SHORTREAL", "REAL"), opts).unwrap();
    }
}

#[test]
fn fixed_width_real_and_complex_types_have_distinct_identities() {
    let decls = r#"MODULE P;
FROM SYSTEM IMPORT REAL32, REAL64, COMPLEX32, COMPLEX64;
VAR y4: REAL32; y8: REAL64; c4: COMPLEX32; c8: COMPLEX64;
    s: SHORTREAL; r: REAL; l: LONGREAL; b: BOOLEAN;
    sc: SHORTCOMPLEX; co: COMPLEX; lc: LONGCOMPLEX;
PROCEDURE VL(VAR x: LONGREAL); BEGIN END VL;
PROCEDURE VR(VAR x: REAL); BEGIN END VR;
BEGIN
"#;
    let accepted = format!(
        "{decls}
  s := 1.25; y4 := s; r := y4; y8 := r; l := y8; y8 := l;
  c4 := CMPLX(y4, 2.0); c8 := CMPLX(y8, 3.0);
  c8 := CMPLX(COMPLEX64, RE(c4), IM(c8));
  IF (RE(c4) = y4) AND (RE(c8) = y8) THEN HALT(TRUNC(IM(c4) + 0.5) + TRUNC(IM(c8))) END;
  HALT(0)
END P."
    );
    let refused = [
        "b := y4 = s",
        "b := y8 = r",
        "b := y8 = l",
        "b := y4 = y8",
        "b := c4 = sc",
        "b := c8 = co",
        "b := c8 = lc",
        "b := c4 = c8",
        "VL(y8)",
        "VR(y8)",
        "c4 := sc",
        "c8 := co",
        "c8 := lc",
        "c4 := CMPLX(y4, s)",
        "c8 := CMPLX(r, y8)",
    ];
    for dialect in [Dialect::Pim, Dialect::Iso, Dialect::Gm2Pim, Dialect::Gm2Iso] {
        run_all_backends_in(dialect, &accepted, 5);
        let opts = CompileOptions::default().with_dialect(dialect);
        for stmt in refused {
            let src = format!("{decls}  {stmt}\nEND P.");
            let errs = compile_with_options(&src, opts.clone()).expect_err(stmt);
            assert_eq!(errs.len(), 1, "{dialect:?}: {stmt}: {errs:?}");
            assert_eq!(errs[0].kind, ErrorKind::Type, "{stmt}: {errs:?}");
        }
    }
}

/// gm2's SHORTCOMPLEX is the complex type of SHORTREAL components.
#[test]
fn exec_shortcomplex_is_a_pair_of_shortreal() {
    let src = "MODULE C;\nFROM SYSTEM IMPORT TSIZE;\n\
               VAR z, w: SHORTCOMPLEX; x: SHORTREAL;\nBEGIN\n\
               x := 1.5; z := CMPLX(x, 2.0); w := z * z; x := RE(w);\n\
               HALT(VAL(INTEGER, TSIZE(SHORTCOMPLEX)) * 10 + TRUNC(IM(w)) + TRUNC(x + 1.75))\n\
               END C.\n";
    for dialect in [Dialect::Gm2Pim, Dialect::Gm2Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        let prog = compile_modules(&[], &[], src, opts).unwrap_or_else(|e| panic!("{e:?}"));
        run_program(prog, 86);
    }
}

/// Each complex type has its own real component type: RE, IM, and ABS
/// yield it, and CMPLX without an expected complex type takes the
/// lower-ranked of its operands' real types.
#[test]
fn complex_types_pair_with_their_component_types() {
    let decls = "MODULE P;\nTYPE C = COMPLEX; R = REAL;\n\
                 VAR z: C; lz: LONGCOMPLEX; r: R; l: LONGREAL; b: BOOLEAN;\nBEGIN\n";
    let accepted = "b := RE(z) = r; b := IM(z) = r; b := ABS(z) = r; b := RE(lz) = l;\n\
                    b := ABS(lz) = l; b := ABS(CMPLX(r, r)) = r; b := ABS(CMPLX(r, 1.0)) = r;\n\
                    b := ABS(CMPLX(l, 1.0)) = l; lz := lz + CMPLX(l, l); z := CMPLX(1.0, 2.0)\n\
                    END P.\n";
    let refused = "b := RE(lz) = r; b := ABS(z) = l; b := ABS(CMPLX(r, r)) = l;\n\
                   b := ABS(CMPLX(l, 1.0)) = r\nEND P.\n";
    let opts = CompileOptions::default().with_dialect(Dialect::Iso);
    let src = format!("{decls}{accepted}");
    if let Err(errs) = compile_modules(&[], &[], &src, opts.clone()) {
        panic!("{errs:?}");
    }
    let src = format!("{decls}{refused}");
    let errs = compile_modules(&[], &[], &src, opts).unwrap_err();
    let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let real = "incompatible real operand types";
    assert_eq!(messages, [real, real, real, real], "{errs:?}");
}

/// The operands of CMPLX(re, im) that have a real type share it; a real
/// literal or an untyped real constant takes it, and only a pair of them
/// takes the expected type's components. CMPLX(T, re, im) converts.
#[test]
fn cmplx_operands_share_one_real_type() {
    let decls = "MODULE P;\n\
                 CONST k = 1.0; k2 = k * 2.0; kr = VAL(REAL, 1.0); kl = VAL(LONGREAL, 1.0);\n\
                 ks = VAL(SHORTREAL, 1.0);\n\
                 VAR s: SHORTREAL; r: REAL; l: LONGREAL;\n\
                 sc: SHORTCOMPLEX; c: COMPLEX; lc: LONGCOMPLEX;\nBEGIN\n";
    let accepted = "c := CMPLX(r, r); lc := CMPLX(l, l); sc := CMPLX(s, s);\n\
                    c := CMPLX(r, 1.0); lc := CMPLX(1.0, l); c := CMPLX(r, k);\n\
                    lc := CMPLX(l, k2); sc := CMPLX(k, s); c := CMPLX(r, kr);\n\
                    lc := CMPLX(kl, kl); c := CMPLX(kr, 1.0); c := CMPLX(1.0, 2.0);\n\
                    lc := CMPLX(k, k); sc := CMPLX(1.0, 2.0);\n\
                    lc := CMPLX(LONGCOMPLEX, r, s); sc := CMPLX(SHORTCOMPLEX, l, l)\n\
                    END P.\n";
    let refused = "c := CMPLX(s, r); c := CMPLX(r, l); c := CMPLX(r, kl); c := CMPLX(r, ks);\n\
                   lc := CMPLX(r, r); c := CMPLX(l, l); sc := CMPLX(l, 1.0);\n\
                   lc := CMPLX(kr, 1.0)\nEND P.\n";
    let mixed = |a: &str, b: &str| {
        format!("CMPLX operands of types {a} and {b}; convert one with VAL or use CMPLX(T, re, im)")
    };
    let assign = "expression type is not assignment-compatible with target type".to_string();
    let expected = [
        mixed("SHORTREAL", "REAL"),
        mixed("REAL", "LONGREAL"),
        mixed("REAL", "LONGREAL"),
        mixed("REAL", "SHORTREAL"),
        assign.clone(),
        assign.clone(),
        assign.clone(),
        assign,
    ];
    for dialect in [Dialect::Pim, Dialect::Iso, Dialect::Gm2Pim, Dialect::Gm2Iso] {
        let opts = CompileOptions::default().with_dialect(dialect);
        let src = format!("{decls}{accepted}");
        if let Err(errs) = compile_modules(&[], &[], &src, opts.clone()) {
            panic!("{dialect:?}: {errs:?}");
        }
        let src = format!("{decls}{refused}");
        let errs = compile_modules(&[], &[], &src, opts).unwrap_err();
        let messages: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(messages, expected, "{dialect:?}: {errs:?}");
    }
}

#[test]
fn exec_nested_procedure_returns_records_and_reads_its_parent() {
    // A record result returned through the result pointer, the indirect-result
    // register, or registers, with the static link passed after the pointer.
    let src = "
MODULE NestedRecords;
TYPE
  Big = RECORD a: ARRAY [0..9] OF LONGINT END;
  Pair = RECORD x, y: REAL END;
VAR
  status: INTEGER;

PROCEDURE Outer(k: LONGINT): INTEGER;
VAR
  base: LONGINT;
  b: Big;
  p: Pair;
  i: INTEGER;
  bad: INTEGER;

  PROCEDURE Fill(m: LONGINT): Big;
  VAR r: Big; j: INTEGER;
  BEGIN
    FOR j := 0 TO 9 DO r.a[j] := base + k * VAL(LONGINT, j) + m END;
    RETURN r
  END Fill;

  PROCEDURE Scale(q: Pair; f: REAL): Pair;
  VAR r: Pair;
  BEGIN
    r.x := q.x * f + FLOAT(base);
    r.y := q.y * f;
    RETURN r
  END Scale;

BEGIN
  base := 100;
  bad := 0;
  b := Fill(5);
  FOR i := 0 TO 9 DO
    IF b.a[i] # 105 + k * VAL(LONGINT, i) THEN INC(bad) END
  END;
  p.x := 1.5; p.y := 2.5;
  p := Scale(p, 2.0);
  IF (p.x # 103.0) OR (p.y # 5.0) THEN INC(bad, 100) END;
  RETURN bad
END Outer;

BEGIN
  status := Outer(3);
  HALT(status)
END NestedRecords.
";
    run_all_backends(src, 0);
}

#[test]
fn len_uses_the_string_value_in_constants_and_statements() {
    let src = r#"
MODULE Length;
CONST s = "ab" + "c"; n = LEN(("abc")); k = LEN("ab" + "c");
TYPE Row = ARRAY [0..4] OF CHAR;
VAR row: Row;
PROCEDURE Check(a: ARRAY OF CHAR);
BEGIN
  IF LEN(a) # 5 THEN HALT(2) END
END Check;
BEGIN
  IF (n # 4) OR (k # n) OR (LEN(("abc")) # n) OR (LEN("ab" + "c") # k)
     OR (LEN((s)) # n) OR (LEN("") # 1) OR (LEN(Row) # 5) THEN HALT(1) END;
  Check(row)
END Length.
"#;
    run_all_backends(src, 0);
}
