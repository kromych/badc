IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT CAST, SHIFT;

TYPE
  Word = SET OF [0..31];
  Wide = SET OF [0..63];
  Config = RECORD
    poly: CARDINAL;
    rounds: INTEGER;
    tagMask: CARDINAL;
    laneShift: INTEGER;
    threshold: CARDINAL
  END;

CONST
  Size = 32768;
  Default = Config{0EDB88320H, 16, 00FF00FFH, 5, 10000000H};
  Fast = 0; StrictAlign = 1; Trace = 2; SlowCrc = 3; TagA = 4; TagB = 5;

VAR stream: ARRAY [0..Size-1] OF CARDINAL;

PROCEDURE MixKey(cfg: Config): Word;
VAR acc, poly, mask: Word; r, b: INTEGER; k: CARDINAL;
BEGIN
  acc := CAST(Word, VAL(CARDINAL, 0811C9DC5H)) / CAST(Word, cfg.tagMask);
  poly := CAST(Word, cfg.poly);
  FOR r := 1 TO cfg.rounds DO
    k := VAL(CARDINAL, r)*09E3779B1H;
    acc := acc / CAST(Word, k);
    FOR b := 1 TO 8 DO
      mask := CAST(Word, 0 - CAST(CARDINAL, acc * Word{0}));
      acc := SHIFT(acc, -1) / (poly * mask)
    END
  END;
  RETURN acc
END MixKey;

PROCEDURE ClassMask(cfg: Config): Word;
VAR m: Word; i, s: INTEGER;
BEGIN
  m := CAST(Word, cfg.tagMask);
  s := cfg.laneShift;
  FOR i := 1 TO 4 DO
    m := m / (SHIFT(m, s) + SHIFT(m, s-32));
    m := CAST(Word, CAST(CARDINAL, m) + 10203040H)
  END;
  RETURN m
END ClassMask;

PROCEDURE SlowWord(x, poly: Word): Word;
VAR b: INTEGER; mask: Word;
BEGIN
  FOR b := 1 TO 32 DO
    mask := CAST(Word, 0 - CAST(CARDINAL, x * Word{0}));
    x := SHIFT(x, -1) / (poly * mask)
  END;
  RETURN x
END SlowWord;

PROCEDURE Process(cfg: Config; flags: Word; stride: INTEGER;
                  hash: LONGCARD; VAR hits: LONGCARD): LONGCARD;
VAR key, mask, lane, w0, w1, w2, w3, b: Word;
    i, s: INTEGER; a: CARDINAL; wide, count: LONGCARD;
BEGIN
  IF (stride = 0) OR (stride MOD 4 # 0) THEN RETURN 0 END;
  key := MixKey(cfg);
  mask := ClassMask(cfg);
  s := cfg.laneShift;
  count := 0;
  i := 0;
  WHILE i + 4 <= Size DO
    w0 := CAST(Word, stream[i]); w1 := CAST(Word, stream[i+1]);
    w2 := CAST(Word, stream[i+2]); w3 := CAST(Word, stream[i+3]);
    IF Trace IN flags THEN
      wide := VAL(LONGCARD, i)*09E3779B97F4A7C15H;
      hash := CAST(LONGCARD, CAST(Wide, hash) / CAST(Wide, wide))
    END;
    IF stride MOD 4 # 0 THEN w0 := w0 / w3 END;
    IF (SlowCrc IN flags) OR NOT (Fast IN flags) THEN
      lane := SlowWord(w0 / w1, CAST(Word, cfg.poly)) /
              SlowWord(w2 / w3, CAST(Word, cfg.poly))
    ELSE
      a := CAST(CARDINAL, w0 / key) + CAST(CARDINAL, SHIFT(w1, -s));
      b := CAST(Word, CAST(CARDINAL, w2) + CAST(CARDINAL, key)) / SHIFT(w3, s);
      lane := CAST(Word, CAST(CARDINAL, CAST(Word, a) / b) * 27D4EB2DH)
    END;
    IF TagA IN flags THEN
      lane := lane / mask
    ELSE
      lane := CAST(Word, CAST(CARDINAL, lane) + CAST(CARDINAL, mask))
    END;
    IF CAST(CARDINAL, lane * mask) > cfg.threshold THEN INC(count) END;
    wide := CAST(CARDINAL, lane);
    hash := CAST(LONGCARD, CAST(Wide, hash) / CAST(Wide, wide))*100000001B3H;
    INC(i, stride)
  END;
  hits := count;
  RETURN hash
END Process;

PROCEDURE bench(n: INTEGER): REAL;
VAR i: INTEGER; state: Word; hash, hits, ha, hb: LONGCARD;
BEGIN
  state := CAST(Word, VAL(CARDINAL, 13579BDFH));
  FOR i := 0 TO Size-1 DO
    state := state / SHIFT(state, 13);
    state := state / SHIFT(state, -17);
    state := state / SHIFT(state, 5);
    stream[i] := CAST(CARDINAL, state)
  END;
  hash := 0CBF29CE484222325H;
  hits := 0;
  FOR i := 1 TO n DO
    hash := Process(Default, Word{Fast, StrictAlign, TagA}, 4, hash, ha);
    hash := Process(Default, Word{Fast, StrictAlign, TagB}, 8, hash, hb);
    INC(hits, ha + hb)
  END;
  IF (hash # 0EB87C314C51D8025H) OR (hits # 24252000) THEN RETURN -1.0 END;
  RETURN FLOAT(hash MOD 4294967296) + FLOAT(hits)
END bench;

END Kernel.
