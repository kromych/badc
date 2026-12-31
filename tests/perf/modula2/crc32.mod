IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT CAST, CARDINAL8, SHIFT;

CONST Size = 65536;
VAR buf: ARRAY [0..Size-1] OF CARDINAL8;
    table: ARRAY [0..255] OF BITSET;

PROCEDURE Crc32(crc: BITSET): BITSET;
VAR i: INTEGER; b: CARDINAL; c: BITSET;
BEGIN
  c := {0..31} - crc;
  FOR i := 0 TO Size-1 DO
    b := buf[i];
    c := SHIFT(c, -8) / table[CAST(CARDINAL, c / CAST(BITSET, b)) MOD 256]
  END;
  RETURN {0..31} - c
END Crc32;

PROCEDURE bench(n: INTEGER): REAL;
VAR i, k: INTEGER; old, ix: CARDINAL; c, poly: BITSET;
BEGIN
  poly := CAST(BITSET, VAL(CARDINAL, 0EDB88320H));
  FOR i := 0 TO 255 DO
    ix := i;
    c := CAST(BITSET, ix);
    FOR k := 1 TO 8 DO
      IF 0 IN c THEN c := SHIFT(c, -1) / poly ELSE c := SHIFT(c, -1) END
    END;
    table[i] := c
  END;
  FOR i := 0 TO Size-1 DO buf[i] := VAL(CARDINAL8, (i*131 + i DIV 512) MOD 256) END;
  c := {};
  FOR i := 0 TO n-1 DO
    c := Crc32(c);
    old := buf[i];
    buf[i] := VAL(CARDINAL8, CAST(CARDINAL, CAST(BITSET, old) / c) MOD 256)
  END;
  RETURN FLOAT(CAST(CARDINAL, c))
END bench;

END Kernel.
