IMPLEMENTATION MODULE SharedLib;

FROM SYSTEM IMPORT ADDRESS, CAST;

TYPE
  Bytes = POINTER TO ARRAY [0 .. MAX(INTEGER)] OF CHAR;
  Bits = SET OF [0 .. 31];

PROCEDURE ["C"] add_i64(a, b: LONGINT): LONGINT;
BEGIN
  RETURN a + b
END add_i64;

PROCEDURE ["C"] fnv1a_32(data: ADDRESS; len: LONGCARD): CARDINAL;
VAR
  bytes: Bytes;
  h: CARDINAL;
  i: LONGCARD;
BEGIN
  bytes := data;
  h := 2166136261;
  i := 0;
  WHILE i < len DO
    h := CAST(CARDINAL, CAST(Bits, h) / CAST(Bits, ORD(bytes^[i])));
    h := VAL(CARDINAL, VAL(LONGCARD, h) * 16777619 MOD 100000000H);
    INC(i)
  END;
  RETURN h
END fnv1a_32;

END SharedLib.
