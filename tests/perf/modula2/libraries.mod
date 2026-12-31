IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT ADR, CAST, CARDINAL8;
FROM Vendor IMPORT perf_sha, perf_deflate, perf_noise, perf_open, perf_insert,
                   perf_total, perf_batch, perf_count, perf_close, perf_eval;

PROCEDURE XorByte(x, y: CARDINAL): CARDINAL8;
BEGIN
  RETURN VAL(CARDINAL8, CAST(CARDINAL, CAST(BITSET, x) / CAST(BITSET, y)) MOD 256)
END XorByte;

PROCEDURE Crypto(): REAL;
VAR buf: ARRAY [0..127] OF CARDINAL8;
    i, j, first: INTEGER; sum: LONGCARD;
BEGIN
  FOR i := 0 TO 127 DO buf[i] := VAL(CARDINAL8, (i*31+7) MOD 256) END;
  sum := 0;
  FOR i := 0 TO 199999 DO
    first := perf_sha(ADR(buf));
    IF first < 0 THEN RETURN -1.0 END;
    j := i MOD 128;
    buf[j] := XorByte(buf[j], VAL(CARDINAL, first));
    INC(sum, VAL(LONGCARD, first))
  END;
  RETURN FLOAT(sum)
END Crypto;

PROCEDURE Compress(): REAL;
VAR src, dec: ARRAY [0..16383] OF CARDINAL8;
    i, clen: INTEGER; sum: LONGCARD;
BEGIN
  FOR i := 0 TO 16383 DO
    src[i] := XorByte(VAL(CARDINAL, i*73), VAL(CARDINAL, i DIV 8))
  END;
  sum := 0;
  FOR i := 0 TO 2999 DO
    clen := perf_deflate(ADR(src), ADR(dec));
    IF clen < 0 THEN RETURN -1.0 END;
    INC(sum, VAL(LONGCARD, clen) + VAL(LONGCARD, dec[i]));
    src[i] := XorByte(src[i], VAL(CARDINAL, clen))
  END;
  RETURN FLOAT(sum)
END Compress;

PROCEDURE Stb(): REAL;
VAR frame, x, y: INTEGER;
    v, z, step, timeStep: SHORTREAL; sum: LONGINT;
BEGIN
  sum := 0;
  step := 0.1;
  timeStep := 0.05;
  FOR frame := 0 TO 299 DO
    z := VAL(SHORTREAL, FLOAT(frame)) * timeStep;
    FOR y := 0 TO 95 DO
      FOR x := 0 TO 95 DO
        v := perf_noise(VAL(SHORTREAL, FLOAT(x)) * step, VAL(SHORTREAL, FLOAT(y)) * step, z);
        v := v * 256.0;
        IF v < 0.0 THEN
          sum := sum - VAL(LONGINT, TRUNC(-v))
        ELSE
          sum := sum + VAL(LONGINT, TRUNC(v))
        END
      END
    END
  END;
  RETURN FLOAT(sum)
END Stb;

PROCEDURE SQLite(): REAL;
VAR i: INTEGER; v: CARDINAL;
BEGIN
  IF perf_open() # 0 THEN RETURN -1.0 END;
  FOR i := 0 TO 29999 DO
    v := VAL(CARDINAL, i)*2654435761;
    IF perf_insert(i, VAL(INTEGER, v DIV 65536)) # 0 THEN
      perf_close;
      RETURN -1.0
    END
  END;
  RETURN FLOAT(perf_total())
END SQLite;

PROCEDURE SQLiteBench(): REAL;
VAR a, b, c: INTEGER;
BEGIN
  IF perf_batch() # 0 THEN RETURN -1.0 END;
  a := perf_count(1); b := perf_count(2); c := perf_count(3);
  perf_close;
  IF (a # 85715) OR (b # 10000) OR (c # 50000) THEN RETURN -1.0 END;
  RETURN FLOAT(a+b+c)
END SQLiteBench;

PROCEDURE QuickJSBench(): REAL;
BEGIN
  RETURN FLOAT(perf_eval())
END QuickJSBench;

PROCEDURE bench(n: INTEGER): REAL;
BEGIN
  CASE n OF
    1: RETURN Crypto()
  | 2: RETURN Compress()
  | 3: RETURN Stb()
  | 4: RETURN SQLite()
  | 5: RETURN SQLiteBench()
  | 6: RETURN QuickJSBench()
  ELSE RETURN -1.0
  END
END bench;

END Kernel.
