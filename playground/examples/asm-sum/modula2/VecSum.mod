(* The two loops of the C version, which badc vectorizes at -O from
   Modula-2 too: compare the Asm output with C's, or with -fno-vectorize. *)
MODULE VecSum;

FROM SYSTEM IMPORT INTEGER32;

PROCEDURE SumI32(VAR a: ARRAY OF INTEGER32; n: CARDINAL): INTEGER32;
VAR
  s: INTEGER32;
  i: CARDINAL;
BEGIN
  s := 0;
  FOR i := 0 TO n - 1 DO
    s := s + a[i]
  END;
  RETURN s
END SumI32;

PROCEDURE AddF32(VAR out: ARRAY OF REAL; VAR a, b: ARRAY OF REAL; n: CARDINAL);
VAR
  i: CARDINAL;
BEGIN
  FOR i := 0 TO n - 1 DO
    out[i] := a[i] + b[i]
  END
END AddF32;

VAR
  xs: ARRAY [0 .. 7] OF INTEGER32;
  fs: ARRAY [0 .. 7] OF REAL;
BEGIN
  IF SumI32(xs, 8) = 0 THEN
    AddF32(fs, fs, fs, 8)
  END
END VecSum.
