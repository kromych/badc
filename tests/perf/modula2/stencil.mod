IMPLEMENTATION MODULE Kernel;

CONST Size = 640;
VAR u, v: ARRAY [0..Size-1], [0..Size-1] OF REAL;

PROCEDURE bench(n: INTEGER): REAL;
VAR x, y, step: INTEGER; sum: REAL;
BEGIN
  FOR y := 0 TO Size-1 DO
    FOR x := 0 TO Size-1 DO
      u[y,x] := FLOAT((17*x + 23*y + x*y) MOD 251) / 256.0
    END
  END;
  FOR step := 1 TO n DO
    FOR y := 1 TO Size-2 DO
      FOR x := 1 TO Size-2 DO
        v[y,x] := 0.5*u[y,x] + 0.125*(u[y,x-1] + u[y,x+1] + u[y-1,x] + u[y+1,x])
      END
    END;
    FOR y := 1 TO Size-2 DO
      FOR x := 1 TO Size-2 DO
        u[y,x] := v[y,x]
      END
    END
  END;
  sum := 0.0;
  FOR y := 0 TO Size-1 DO
    FOR x := 0 TO Size-1 DO
      sum := sum + u[y,x]*FLOAT(1 + (x + 3*y) MOD 13)
    END
  END;
  RETURN sum
END bench;

END Kernel.
