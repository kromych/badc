IMPLEMENTATION MODULE Kernel;

VAR a: ARRAY [0..1999999] OF INTEGER;

PROCEDURE Sort(lo, hi: INTEGER);
VAR i, j, t, pivot: INTEGER;
BEGIN
  IF lo >= hi THEN RETURN END;
  i := lo;
  j := hi;
  pivot := a[(lo+hi) DIV 2];
  WHILE i <= j DO
    WHILE a[i] < pivot DO INC(i) END;
    WHILE a[j] > pivot DO DEC(j) END;
    IF i <= j THEN
      t := a[i]; a[i] := a[j]; a[j] := t;
      INC(i); DEC(j)
    END
  END;
  Sort(lo, j);
  Sort(i, hi)
END Sort;

PROCEDURE bench(n: INTEGER): REAL;
VAR i: INTEGER; seed: CARDINAL;
BEGIN
  seed := 12345;
  FOR i := 0 TO n-1 DO
    seed := seed*1103515245 + 12345;
    a[i] := VAL(INTEGER, seed MOD 2147483648)
  END;
  Sort(0, n-1);
  FOR i := 1 TO n-1 DO
    IF a[i] < a[i-1] THEN RETURN -1.0 END
  END;
  RETURN FLOAT(a[0]) + FLOAT(a[n-1])
END bench;

END Kernel.
