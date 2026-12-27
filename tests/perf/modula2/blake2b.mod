IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT ADR, CAST, CARDINAL8, ROTATE;

CONST Size = 65536;

TYPE
  Wide = SET OF [0..63];
  Bytes = ARRAY [0..Size-1] OF CARDINAL8;
  Block = ARRAY [0..15] OF LONGCARD;
  Digest = ARRAY [0..7] OF LONGCARD;
  Row = ARRAY [0..15] OF CARDINAL8;
  Schedule = ARRAY [0..11] OF Row;

CONST
  IV = Digest{06A09E667F3BCC908H, 0BB67AE8584CAA73BH, 03C6EF372FE94F82BH, 0A54FF53A5F1D36F1H,
              0510E527FADE682D1H, 09B05688C2B3E6C1FH, 01F83D9ABFB41BD6BH, 05BE0CD19137E2179H};
  Sigma = Schedule{
    Row{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
    Row{14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3},
    Row{11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4},
    Row{7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8},
    Row{9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13},
    Row{2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9},
    Row{12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11},
    Row{13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10},
    Row{6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5},
    Row{10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0},
    Row{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
    Row{14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3}
  };

VAR message: ARRAY [0..Size DIV 8-1] OF LONGCARD;

PROCEDURE Mix(VAR a, b, c, d: LONGCARD; x, y: LONGCARD);
BEGIN
  INC(a, b + x);
  d := CAST(LONGCARD, ROTATE(CAST(Wide, d) / CAST(Wide, a), -32));
  INC(c, d);
  b := CAST(LONGCARD, ROTATE(CAST(Wide, b) / CAST(Wide, c), -24));
  INC(a, b + y);
  d := CAST(LONGCARD, ROTATE(CAST(Wide, d) / CAST(Wide, a), -16));
  INC(c, d);
  b := CAST(LONGCARD, ROTATE(CAST(Wide, b) / CAST(Wide, c), -63))
END Mix;

PROCEDURE Compress(VAR h: Digest; offset: INTEGER; last: BOOLEAN);
VAR m, v: Block; i, r: INTEGER; s: Row; t: LONGCARD;
BEGIN
  FOR i := 0 TO 15 DO m[i] := message[offset + i] END;
  FOR i := 0 TO 7 DO v[i] := h[i]; v[i+8] := IV[i] END;
  t := (offset + 16)*8;
  v[12] := CAST(LONGCARD, CAST(Wide, v[12]) / CAST(Wide, t));
  IF last THEN v[14] := CAST(LONGCARD, Wide{0..63} - CAST(Wide, v[14])) END;
  FOR r := 0 TO 11 DO
    s := Sigma[r];
    Mix(v[0], v[4], v[8],  v[12], m[s[0]],  m[s[1]]);
    Mix(v[1], v[5], v[9],  v[13], m[s[2]],  m[s[3]]);
    Mix(v[2], v[6], v[10], v[14], m[s[4]],  m[s[5]]);
    Mix(v[3], v[7], v[11], v[15], m[s[6]],  m[s[7]]);
    Mix(v[0], v[5], v[10], v[15], m[s[8]],  m[s[9]]);
    Mix(v[1], v[6], v[11], v[12], m[s[10]], m[s[11]]);
    Mix(v[2], v[7], v[8],  v[13], m[s[12]], m[s[13]]);
    Mix(v[3], v[4], v[9],  v[14], m[s[14]], m[s[15]])
  END;
  FOR i := 0 TO 7 DO
    h[i] := CAST(LONGCARD, CAST(Wide, h[i]) / CAST(Wide, v[i]) / CAST(Wide, v[i+8]))
  END
END Compress;

PROCEDURE Blake2b(VAR h: Digest);
VAR i: INTEGER; param: LONGCARD;
BEGIN
  h := IV;
  param := 01010040H;
  h[0] := CAST(LONGCARD, CAST(Wide, h[0]) / CAST(Wide, param));
  FOR i := 0 TO Size DIV 8-16 BY 16 DO
    Compress(h, i, i = Size DIV 8-16)
  END
END Blake2b;

PROCEDURE bench(n: INTEGER): REAL;
VAR buf: POINTER TO Bytes; h: Digest;
    i: INTEGER; first, byte: CARDINAL;
BEGIN
  buf := ADR(message);
  FOR i := 0 TO Size-1 DO buf^[i] := VAL(CARDINAL8, (i*131 + i DIV 512) MOD 256) END;
  first := 0;
  FOR i := 0 TO n-1 DO
    Blake2b(h);
    first := VAL(CARDINAL, h[0] MOD 256);
    byte := buf^[i];
    buf^[i] := VAL(CARDINAL8, (byte + first + 1 - first MOD 2) MOD 256)
  END;
  RETURN FLOAT(first)
END bench;

END Kernel.
