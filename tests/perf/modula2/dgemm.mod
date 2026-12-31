IMPLEMENTATION MODULE Kernel;

CONST Size = 360;
VAR a, b, c: ARRAY [0..Size-1], [0..Size-1] OF REAL;

PROCEDURE bench(n: INTEGER): REAL;
VAR i, j, k, r: INTEGER; scale, sum, total: REAL;
BEGIN
  FOR j := 0 TO Size-1 DO
    FOR i := 0 TO Size-1 DO
      a[j,i] := FLOAT((17*i + 37*j + 3*i*j) MOD 251 - 125) / 128.0;
      b[j,i] := FLOAT((47*i + 13*j + 5*i*j) MOD 257 - 128) / 128.0
    END
  END;
  total := 0.0;
  FOR r := 1 TO n DO
    FOR i := 0 TO Size-1 DO b[i,i] := b[i,i] + 1.0/128.0 END;
    FOR j := 0 TO Size-1 DO
      FOR i := 0 TO Size-1 DO c[j,i] := 0.0 END;
      FOR k := 0 TO Size-1 DO
        scale := b[j,k];
        FOR i := 0 TO Size-1 DO
          c[j,i] := c[j,i] + scale*a[k,i]
        END
      END
    END;
    sum := 0.0;
    FOR j := 0 TO Size-1 DO
      FOR i := 0 TO Size-1 DO
        sum := sum + c[j,i]*FLOAT((i MOD 7 + 1)*(j MOD 11 + 1))
      END
    END;
    IF sum*16384.0 # -233852579.0 - 281295.0*FLOAT(r) THEN RETURN -1.0 END;
    total := total + sum
  END;
  RETURN total
END bench;

END Kernel.
