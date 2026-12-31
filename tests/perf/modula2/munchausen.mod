IMPLEMENTATION MODULE Kernel;

VAR powers: ARRAY [0..9] OF INTEGER;

PROCEDURE Matches(number: INTEGER): BOOLEAN;
VAR x, total: INTEGER;
BEGIN
  x := number;
  total := 0;
  WHILE x > 0 DO
    INC(total, powers[x MOD 10]);
    IF total > number THEN RETURN FALSE END;
    x := x DIV 10
  END;
  RETURN total = number
END Matches;

PROCEDURE bench(n: INTEGER): REAL;
VAR i, j, sum, count: INTEGER;
BEGIN
  powers[0] := 0;
  FOR i := 1 TO 9 DO
    powers[i] := 1;
    FOR j := 1 TO i DO powers[i] := powers[i]*i END
  END;
  sum := 0;
  count := 0;
  FOR i := 0 TO n-1 DO
    IF Matches(i) THEN INC(sum, i); INC(count) END
  END;
  IF count # 3 THEN RETURN -1.0 END;
  RETURN FLOAT(sum)
END bench;

END Kernel.
