MODULE VArr;
(* An array in the variadic part of a C call, open or not, of the procedure
   or of an enclosing one, passes the address of its first element, first
   and after eight INTEGER and eight REAL arguments; a store through it by
   the callee reaches the array. The expected lines are gm2 16.2.1's. *)
IMPORT CV;
TYPE Ints = ARRAY [0..2] OF INTEGER;
VAR a: ARRAY [0..9] OF CHAR; ia: Ints; i1: INTEGER; r1: REAL;

PROCEDURE Show(c: ARRAY OF CHAR; VAR vc: ARRAY OF CHAR;
               i: ARRAY OF INTEGER; VAR vi: ARRAY OF INTEGER);
  PROCEDURE Inner;
  BEGIN
    CV.vstr(0, c);
    CV.vstr(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, vc);
    CV.vints(0, i);
    CV.vints(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, vi)
  END Inner;
BEGIN
  CV.vstr(0, c);
  CV.vstr(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, c);
  CV.vstr(0, vc);
  CV.vstr(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, vc);
  CV.vints(0, i);
  CV.vints(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, i);
  CV.vints(0, vi);
  CV.vints(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, vi);
  Inner;
  CV.vpoke(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, c);
  CV.vstr(0, c);
  CV.vstr(0, vc);
  CV.vpoke(0, vc);
  CV.vstr(0, vc)
END Show;

PROCEDURE PassOn(c: ARRAY OF CHAR; VAR vc: ARRAY OF CHAR;
                 i: ARRAY OF INTEGER; VAR vi: ARRAY OF INTEGER);
BEGIN
  Show(c, vc, i, vi)
END PassOn;

BEGIN
  i1 := 1; r1 := 1.0;
  a := "open"; ia[0] := 11; ia[1] := 22; ia[2] := 33;
  Show(a, a, ia, ia);
  a := "passed"; ia[0] := 44;
  PassOn(a, a, ia, ia);
  a := "fixed";
  CV.vstr(0, a);
  CV.vstr(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, a);
  CV.vints(0, ia);
  CV.vints(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, ia);
  CV.vpoke(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, a);
  CV.vstr(0, a);
  CV.vstr(0, "str");
  CV.vstr(8, i1, i1, i1, i1, i1, i1, i1, i1, r1, r1, r1, r1, r1, r1, r1, r1, "x")
END VArr.
