IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT CAST, CARDINAL8;

VAR bitmap: ARRAY [0..499999] OF CARDINAL8;

PROCEDURE Bounded(cr, ci: REAL): CARDINAL;
VAR zr, zi, zr2, zi2, zri: REAL; k: INTEGER;
BEGIN
  zr := 0.0; zi := 0.0; zr2 := 0.0; zi2 := 0.0;
  FOR k := 1 TO 50 DO
    zri := zr*zi;
    zi := zri + zri + ci;
    zr := zr2 - zi2 + cr;
    zr2 := zr*zr;
    zi2 := zi*zi;
    IF zr2 + zi2 > 4.0 THEN RETURN 0 END
  END;
  RETURN 1
END Bounded;

PROCEDURE bench(n: INTEGER): REAL;
VAR x, y, p, pixels: INTEGER; bits, hash: CARDINAL; ci: REAL;
BEGIN
  p := 0;
  FOR y := 0 TO n-1 DO
    ci := 2.0*FLOAT(y)/FLOAT(n) - 1.0;
    bits := 0;
    FOR x := 0 TO n-1 DO
      bits := bits*2 + Bounded(2.0*FLOAT(x)/FLOAT(n) - 1.5, ci);
      IF x MOD 8 = 7 THEN
        bitmap[p] := VAL(CARDINAL8, bits);
        INC(p);
        bits := 0
      END
    END
  END;
  hash := 2166136261; pixels := 0;
  FOR x := 0 TO p-1 DO
    bits := bitmap[x];
    hash := CAST(CARDINAL, CAST(BITSET, hash) / CAST(BITSET, bits))*16777619;
    WHILE bits # 0 DO
      bits := CAST(CARDINAL, CAST(BITSET, bits) * CAST(BITSET, bits-1));
      INC(pixels)
    END
  END;
  IF pixels # 1588053 THEN RETURN -1.0 END;
  RETURN FLOAT(hash)
END bench;

END Kernel.
