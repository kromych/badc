IMPLEMENTATION MODULE Kernel;

VAR composite: ARRAY [0..29999999] OF BOOLEAN;

PROCEDURE bench(n: INTEGER): REAL;
VAR i, j, count: INTEGER;
BEGIN
  i := 2;
  WHILE i*i < n DO
    IF NOT composite[i] THEN
      j := i*i;
      WHILE j < n DO
        composite[j] := TRUE;
        INC(j, i)
      END
    END;
    INC(i)
  END;
  count := 0;
  FOR i := 2 TO n-1 DO
    IF NOT composite[i] THEN INC(count) END
  END;
  RETURN FLOAT(count)
END bench;

END Kernel.
