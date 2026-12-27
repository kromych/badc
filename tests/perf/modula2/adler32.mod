IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT CAST, CARDINAL8;

CONST Size = 65536;
VAR buf: ARRAY [0..Size-1] OF CARDINAL8;

PROCEDURE Adler32(sum: CARDINAL): CARDINAL;
VAR a, b: CARDINAL; i, last: INTEGER;
BEGIN
  a := sum MOD 65536; b := sum DIV 65536;
  i := 0;
  WHILE i < Size DO
    last := i + 5536;
    IF last > Size THEN last := Size END;
    WHILE i < last DO
      INC(a, buf[i]); INC(b, a); INC(i)
    END;
    a := a MOD 65521; b := b MOD 65521
  END;
  RETURN a + 65536*b
END Adler32;

PROCEDURE bench(n: INTEGER): REAL;
VAR i: INTEGER; sum, old: CARDINAL;
BEGIN
  FOR i := 0 TO Size-1 DO buf[i] := VAL(CARDINAL8, (i*131 + i DIV 512) MOD 256) END;
  sum := 1;
  FOR i := 0 TO n-1 DO
    sum := Adler32(sum);
    old := buf[i];
    buf[i] := VAL(CARDINAL8, CAST(CARDINAL, CAST(BITSET, old) / CAST(BITSET, sum)) MOD 256)
  END;
  RETURN FLOAT(sum)
END bench;

END Kernel.
