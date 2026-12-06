(* Sums sin(x) cos(x) + exp(-x) + sqrt(x) over x = 0.01 .. 2.00 with the
   bundled LongMath and times the loop. LongMath has no erf and SysClock no
   fraction of a second, so CLib names the C library's. *)
MODULE MathClock;

FROM LongMath IMPORT sin, cos, exp, sqrt;
FROM SLongIO IMPORT WriteFixed;
FROM STextIO IMPORT WriteString, WriteLn;
FROM CLib IMPORT Timespec, CLOCK_MONOTONIC, clock_gettime, erf;

PROCEDURE NowMs(): LONGREAL;
VAR
  ts: Timespec;
BEGIN
  ts.sec := 0;
  ts.nsec := 0;
  IF clock_gettime(CLOCK_MONOTONIC, ts) # 0 THEN
    RETURN 0.0
  END;
  RETURN VAL(LONGREAL, ts.sec) * 1000.0 + VAL(LONGREAL, ts.nsec) / 1.0E6
END NowMs;

VAR
  t0, t1, sum, x: LONGREAL;
  i: INTEGER;
BEGIN
  t0 := NowMs();
  sum := 0.0;
  FOR i := 1 TO 200 DO
    x := VAL(LONGREAL, i) * 0.01;
    sum := sum + (sin(x) * cos(x) + exp(-x) + sqrt(x))
  END;
  t1 := NowMs();
  WriteString("sum = ");
  WriteFixed(sum, 9, 0);
  WriteString(" (erf(1.0) = ");
  WriteFixed(erf(1.0), 9, 0);
  WriteString(")");
  WriteLn;
  WriteString("elapsed: ");
  WriteFixed(t1 - t0, 2, 0);
  WriteString(" ms");
  WriteLn
END MathClock.
