pub(super) const M2REALCONV_DEF: &str = "
DEFINITION MODULE __M2RealConv;

PROCEDURE ParseReal(s: ARRAY OF CHAR; VAR val: LONGREAL; VAR status: CARDINAL);
PROCEDURE FormatFloat(x: LONGREAL; sigFigs: CARDINAL; VAR out: ARRAY OF CHAR);
PROCEDURE FormatEng(x: LONGREAL; sigFigs: CARDINAL; VAR out: ARRAY OF CHAR);
PROCEDURE FormatFixed(x: LONGREAL; place: INTEGER; VAR out: ARRAY OF CHAR);
PROCEDURE FormatReal(x: LONGREAL; width: CARDINAL; VAR out: ARRAY OF CHAR);

END __M2RealConv.
";

pub(super) const M2REALCONV_IMP: &str = "
IMPLEMENTATION MODULE __M2RealConv;

PROCEDURE Pow10Pos(e: INTEGER): LONGREAL;
  VAR res, base: LONGREAL; n: INTEGER;
BEGIN
  res := 1.0;
  base := 10.0;
  n := e;
  WHILE n > 0 DO
    IF (n MOD 2) # 0 THEN
      res := res * base
    END;
    n := n DIV 2;
    IF n > 0 THEN
      base := base * base
    END
  END;
  RETURN res
END Pow10Pos;

PROCEDURE ScalePow10(x: LONGREAL; e: INTEGER): LONGREAL;
BEGIN
  IF e = 0 THEN
    RETURN x
  ELSIF e > 0 THEN
    IF e > 300 THEN
      x := x * Pow10Pos(300);
      RETURN x * Pow10Pos(e - 300)
    END;
    RETURN x * Pow10Pos(e)
  ELSE
    IF e < -300 THEN
      x := x / Pow10Pos(300);
      RETURN x / Pow10Pos(-e - 300)
    END;
    RETURN x / Pow10Pos(-e)
  END
END ScalePow10;

(* status: 0 = allRight, 1 = wrongFormat, 2 = outOfRange *)
PROCEDURE ParseReal(s: ARRAY OF CHAR; VAR val: LONGREAL; VAR status: CARDINAL);
  VAR
    i, len: CARDINAL;
    neg, expNeg, hasExp: BOOLEAN;
    digits, expDigits: CARDINAL;
    mant: LONGCARD;
    sigCount: CARDINAL;
    exp10, expPart: INTEGER;
    d: CARDINAL;
    ch: CHAR;
BEGIN
  len := LENGTH(s);
  i := 0;
  IF i >= len THEN
    status := 1;
    RETURN
  END;
  neg := FALSE;
  IF s[i] = '-' THEN
    neg := TRUE;
    INC(i)
  ELSIF s[i] = '+' THEN
    INC(i)
  END;
  mant := 0;
  sigCount := 0;
  digits := 0;
  exp10 := 0;
  WHILE (i < len) & (s[i] >= '0') & (s[i] <= '9') DO
    d := ORD(s[i]) - 48;
    INC(digits);
    IF (sigCount = 0) & (d = 0) THEN
      (* skip leading zeros *)
    ELSIF sigCount < 18 THEN
      mant := mant * 10 + VAL(LONGCARD, d);
      INC(sigCount)
    ELSE
      INC(exp10)
    END;
    INC(i)
  END;
  IF (i < len) & (s[i] = '.') THEN
    INC(i);
    WHILE (i < len) & (s[i] >= '0') & (s[i] <= '9') DO
      d := ORD(s[i]) - 48;
      INC(digits);
      IF (sigCount = 0) & (d = 0) THEN
        DEC(exp10)
      ELSIF sigCount < 18 THEN
        mant := mant * 10 + VAL(LONGCARD, d);
        INC(sigCount);
        DEC(exp10)
      END;
      INC(i)
    END
  END;
  IF digits = 0 THEN
    status := 1;
    RETURN
  END;
  hasExp := FALSE;
  expPart := 0;
  IF (i < len) & ((s[i] = 'E') OR (s[i] = 'e')) THEN
    hasExp := TRUE;
    INC(i);
    expNeg := FALSE;
    IF (i < len) & (s[i] = '-') THEN
      expNeg := TRUE;
      INC(i)
    ELSIF (i < len) & (s[i] = '+') THEN
      INC(i)
    END;
    expDigits := 0;
    WHILE (i < len) & (s[i] >= '0') & (s[i] <= '9') DO
      INC(expDigits);
      IF expPart < 10000 THEN
        expPart := expPart * 10 + VAL(INTEGER, ORD(s[i]) - 48)
      END;
      INC(i)
    END;
    IF expDigits = 0 THEN
      status := 1;
      RETURN
    END;
    IF expNeg THEN
      expPart := -expPart
    END
  END;
  IF i < len THEN
    ch := s[i];
    IF ch # 0C THEN
      status := 1;
      RETURN
    END
  END;
  IF mant = 0 THEN
    val := 0.0;
    IF neg THEN val := -0.0 END;
    status := 0;
    RETURN
  END;
  exp10 := exp10 + expPart;
  IF exp10 + VAL(INTEGER, sigCount) > 309 THEN
    status := 2;
    RETURN
  END;
  IF exp10 + VAL(INTEGER, sigCount) < -324 THEN
    val := 0.0;
    status := 0;
    RETURN
  END;
  val := ScalePow10(VAL(LONGREAL, mant), exp10);
  IF neg THEN
    val := -val
  END;
  IF hasExp & (val # val) THEN
    status := 2;
    RETURN
  END;
  status := 0
END ParseReal;

PROCEDURE PutCh(VAR out: ARRAY OF CHAR; VAR pos: CARDINAL; ch: CHAR);
BEGIN
  IF pos <= HIGH(out) THEN
    out[pos] := ch;
    INC(pos)
  END
END PutCh;

PROCEDURE FinishStr(VAR out: ARRAY OF CHAR; pos: CARDINAL);
BEGIN
  IF pos <= HIGH(out) THEN
    out[pos] := 0C
  END
END FinishStr;

PROCEDURE PutStr(VAR out: ARRAY OF CHAR; VAR pos: CARDINAL; s: ARRAY OF CHAR);
  VAR i: CARDINAL;
BEGIN
  FOR i := 0 TO HIGH(s) DO
    IF s[i] = 0C THEN RETURN END;
    PutCh(out, pos, s[i])
  END
END PutStr;

PROCEDURE IsSpecial(x: LONGREAL; VAR out: ARRAY OF CHAR): BOOLEAN;
  VAR pos: CARDINAL;
BEGIN
  pos := 0;
  IF x # x THEN
    PutStr(out, pos, 'NaN');
    FinishStr(out, pos);
    RETURN TRUE
  END;
  IF (x > 1.7976931348623157E308) OR (x < -1.7976931348623157E308) THEN
    IF x < 0.0 THEN
      PutStr(out, pos, '-Inf')
    ELSE
      PutStr(out, pos, 'Inf')
    END;
    FinishStr(out, pos);
    RETURN TRUE
  END;
  RETURN FALSE
END IsSpecial;

(* Normalize |x| > 0 into 1.0 <= m < 10.0 and return base-10 exponent. *)
PROCEDURE Normalize10(x: LONGREAL; VAR m: LONGREAL): INTEGER;
  VAR e: INTEGER;
BEGIN
  e := 0;
  m := x;
  WHILE m >= 1.0E100 DO
    m := m * 1.0E-100;
    INC(e, 100)
  END;
  WHILE m >= 1.0E10 DO
    m := m * 1.0E-10;
    INC(e, 10)
  END;
  WHILE m >= 10.0 DO
    m := m * 0.1;
    INC(e)
  END;
  WHILE m < 1.0E-100 DO
    m := m * 1.0E100;
    DEC(e, 100)
  END;
  WHILE m < 1.0E-10 DO
    m := m * 1.0E10;
    DEC(e, 10)
  END;
  WHILE m < 1.0 DO
    m := m * 10.0;
    DEC(e)
  END;
  RETURN e
END Normalize10;

(* Extract count rounded decimal digits from 1.0 <= m < 10.0; may increment e on carry. *)
PROCEDURE ExtractDigits(m: LONGREAL; count: CARDINAL; VAR digs: ARRAY OF CARDINAL; VAR e: INTEGER);
  VAR
    i, d: CARDINAL;
    carry: BOOLEAN;
BEGIN
  IF count = 0 THEN count := 1 END;
  IF count > 18 THEN count := 18 END;
  FOR i := 0 TO count DO
    d := VAL(CARDINAL, VAL(INTEGER, m));
    IF d > 9 THEN d := 9 END;
    digs[i] := d;
    m := (m - VAL(LONGREAL, d)) * 10.0
  END;
  IF digs[count] >= 5 THEN
    carry := TRUE;
    i := count;
    WHILE carry & (i > 0) DO
      DEC(i);
      IF digs[i] < 9 THEN
        INC(digs[i]);
        carry := FALSE
      ELSE
        digs[i] := 0
      END
    END;
    IF carry THEN
      i := count - 1;
      WHILE i > 0 DO
        digs[i] := digs[i - 1];
        DEC(i)
      END;
      digs[0] := 1;
      INC(e)
    END
  END
END ExtractDigits;

PROCEDURE PutExp(VAR out: ARRAY OF CHAR; VAR pos: CARDINAL; e: INTEGER);
  VAR
    absE: CARDINAL;
    buf: ARRAY [0..15] OF CHAR;
    len, i: CARDINAL;
BEGIN
  PutCh(out, pos, 'E');
  IF e < 0 THEN
    PutCh(out, pos, '-');
    absE := VAL(CARDINAL, -e)
  ELSE
    PutCh(out, pos, '+');
    absE := VAL(CARDINAL, e)
  END;
  len := 0;
  IF absE = 0 THEN
    buf[0] := '0';
    len := 1
  ELSE
    WHILE absE > 0 DO
      buf[len] := CHR(48 + (absE MOD 10));
      INC(len);
      absE := absE DIV 10
    END
  END;
  IF len = 1 THEN
    PutCh(out, pos, '0')
  END;
  i := len;
  WHILE i > 0 DO
    DEC(i);
    PutCh(out, pos, buf[i])
  END
END PutExp;

PROCEDURE FormatFloat(x: LONGREAL; sigFigs: CARDINAL; VAR out: ARRAY OF CHAR);
  VAR
    pos, i, n: CARDINAL;
    e: INTEGER;
    m: LONGREAL;
    digs: ARRAY [0..23] OF CARDINAL;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  IF sigFigs = 0 THEN sigFigs := 6 END;
  IF sigFigs > 17 THEN sigFigs := 17 END;
  pos := 0;
  IF x < 0.0 THEN
    PutCh(out, pos, '-');
    x := -x
  END;
  IF x = 0.0 THEN
    PutCh(out, pos, '0');
    IF sigFigs > 1 THEN
      PutCh(out, pos, '.');
      FOR i := 1 TO sigFigs - 1 DO
        PutCh(out, pos, '0')
      END
    END;
    PutExp(out, pos, 0);
    FinishStr(out, pos);
    RETURN
  END;
  e := Normalize10(x, m);
  ExtractDigits(m, sigFigs, digs, e);
  PutCh(out, pos, CHR(48 + digs[0]));
  IF sigFigs > 1 THEN
    PutCh(out, pos, '.');
    n := sigFigs - 1;
    FOR i := 1 TO n DO
      PutCh(out, pos, CHR(48 + digs[i]))
    END
  END;
  PutExp(out, pos, e);
  FinishStr(out, pos)
END FormatFloat;

PROCEDURE FormatEng(x: LONGREAL; sigFigs: CARDINAL; VAR out: ARRAY OF CHAR);
  VAR
    pos, i, intDigs: CARDINAL;
    e, rem, engExp: INTEGER;
    m: LONGREAL;
    digs: ARRAY [0..23] OF CARDINAL;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  IF sigFigs = 0 THEN sigFigs := 6 END;
  IF sigFigs > 17 THEN sigFigs := 17 END;
  pos := 0;
  IF x < 0.0 THEN
    PutCh(out, pos, '-');
    x := -x
  END;
  IF x = 0.0 THEN
    PutCh(out, pos, '0');
    IF sigFigs > 1 THEN
      PutCh(out, pos, '.');
      FOR i := 1 TO sigFigs - 1 DO
        PutCh(out, pos, '0')
      END
    END;
    PutExp(out, pos, 0);
    FinishStr(out, pos);
    RETURN
  END;
  e := Normalize10(x, m);
  ExtractDigits(m, sigFigs, digs, e);
  rem := e MOD 3;
  engExp := e - rem;
  intDigs := VAL(CARDINAL, rem) + 1;
  FOR i := 0 TO intDigs - 1 DO
    IF i < sigFigs THEN
      PutCh(out, pos, CHR(48 + digs[i]))
    ELSE
      PutCh(out, pos, '0')
    END
  END;
  IF intDigs < sigFigs THEN
    PutCh(out, pos, '.');
    FOR i := intDigs TO sigFigs - 1 DO
      PutCh(out, pos, CHR(48 + digs[i]))
    END
  END;
  PutExp(out, pos, engExp);
  FinishStr(out, pos)
END FormatEng;

PROCEDURE FormatFixed(x: LONGREAL; place: INTEGER; VAR out: ARRAY OF CHAR);
  VAR
    pos, i, totalDigs: CARDINAL;
    e, totalI, k: INTEGER;
    m: LONGREAL;
    digs: ARRAY [0..23] OF CARDINAL;
    neg: BOOLEAN;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  pos := 0;
  neg := x < 0.0;
  IF neg THEN x := -x END;
  IF x = 0.0 THEN
    PutCh(out, pos, '0');
    IF place > 0 THEN
      PutCh(out, pos, '.');
      FOR k := 1 TO place DO
        PutCh(out, pos, '0')
      END
    END;
    FinishStr(out, pos);
    RETURN
  END;
  e := Normalize10(x, m);
  totalI := e + 1 + place;
  IF totalI <= 0 THEN
    IF (totalI = 0) & (m >= 5.0) THEN
      IF neg THEN PutCh(out, pos, '-') END;
      IF place > 0 THEN
        PutCh(out, pos, '0');
        PutCh(out, pos, '.');
        FOR k := 1 TO place - 1 DO
          PutCh(out, pos, '0')
        END;
        PutCh(out, pos, '1')
      ELSE
        PutCh(out, pos, '1');
        FOR k := 1 TO -place DO
          PutCh(out, pos, '0')
        END
      END;
      FinishStr(out, pos);
      RETURN
    END;
    PutCh(out, pos, '0');
    IF place > 0 THEN
      PutCh(out, pos, '.');
      FOR k := 1 TO place DO
        PutCh(out, pos, '0')
      END
    END;
    FinishStr(out, pos);
    RETURN
  END;
  IF totalI > 17 THEN
    totalDigs := 17
  ELSE
    totalDigs := VAL(CARDINAL, totalI)
  END;
  ExtractDigits(m, totalDigs, digs, e);
  IF neg THEN PutCh(out, pos, '-') END;
  IF e >= 0 THEN
    FOR k := 0 TO e DO
      i := VAL(CARDINAL, k);
      IF i < totalDigs THEN
        PutCh(out, pos, CHR(48 + digs[i]))
      ELSE
        PutCh(out, pos, '0')
      END
    END;
    IF place > 0 THEN
      PutCh(out, pos, '.');
      FOR k := 0 TO place - 1 DO
        i := VAL(CARDINAL, e + 1 + k);
        IF i < totalDigs THEN
          PutCh(out, pos, CHR(48 + digs[i]))
        ELSE
          PutCh(out, pos, '0')
        END
      END
    END
  ELSE
    PutCh(out, pos, '0');
    IF place > 0 THEN
      PutCh(out, pos, '.');
      FOR k := 1 TO (-e) - 1 DO
        PutCh(out, pos, '0')
      END;
      FOR k := 0 TO place + e DO
        i := VAL(CARDINAL, k);
        IF i < totalDigs THEN
          PutCh(out, pos, CHR(48 + digs[i]))
        ELSE
          PutCh(out, pos, '0')
        END
      END
    END
  END;
  FinishStr(out, pos)
END FormatFixed;

PROCEDURE FormatReal(x: LONGREAL; width: CARDINAL; VAR out: ARRAY OF CHAR);
  VAR
    absX: LONGREAL;
    e, place: INTEGER;
    m: LONGREAL;
    sig: CARDINAL;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  absX := x;
  IF absX < 0.0 THEN absX := -absX END;
  IF absX = 0.0 THEN
    FormatFixed(0.0, 1, out);
    RETURN
  END;
  e := Normalize10(absX, m);
  IF (e >= -3) & (e <= 6) THEN
    place := 6 - e;
    IF place < 0 THEN place := 0 END;
    FormatFixed(x, place, out);
    RETURN
  END;
  IF width > 8 THEN
    sig := width - 7;
    IF sig > 15 THEN sig := 15 END
  ELSE
    sig := 6
  END;
  FormatFloat(x, sig, out)
END FormatReal;

END __M2RealConv.
";

pub(super) const SLONGIO_DEF: &str = "
DEFINITION MODULE SLongIO;

PROCEDURE ReadReal(VAR real: LONGREAL);
PROCEDURE WriteFloat(real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(real: LONGREAL; place: INTEGER; width: CARDINAL);
PROCEDURE WriteReal(real: LONGREAL; width: CARDINAL);

END SLongIO.
";

pub(super) const SLONGIO_IMP: &str = "
IMPLEMENTATION MODULE SLongIO;
FROM IOConsts IMPORT ReadResults;
IMPORT __M2RT, __M2StdIO, __M2RealConv;

PROCEDURE SkipSpaces(): INTEGER;
  VAR c: INTEGER;
BEGIN
  LOOP
    c := __M2StdIO.Peek();
    IF (c = 32) OR (c = 9) THEN
      __M2StdIO.Drop()
    ELSE
      RETURN c
    END
  END
END SkipSpaces;

PROCEDURE WritePadded(s: ARRAY OF CHAR; width: CARDINAL);
  VAR len, i: CARDINAL;
BEGIN
  len := LENGTH(s);
  i := len;
  WHILE i < width DO
    __M2RT.PutChar(32);
    INC(i)
  END;
  i := 0;
  WHILE i < len DO
    __M2RT.PutChar(VAL(INTEGER, ORD(s[i])));
    INC(i)
  END
END WritePadded;

PROCEDURE ReadReal(VAR real: LONGREAL);
  VAR
    c: INTEGER;
    buf: ARRAY [0..127] OF CHAR;
    n, st: CARDINAL;
    v: LONGREAL;
BEGIN
  c := SkipSpaces();
  IF c < 0 THEN
    __M2StdIO.SetResult(endOfInput);
    RETURN
  ELSIF __M2StdIO.IsEOL(c) THEN
    __M2StdIO.SetResult(endOfLine);
    RETURN
  END;
  n := 0;
  IF (c = 43) OR (c = 45) THEN
    buf[n] := CHR(c);
    INC(n);
    __M2StdIO.Drop();
    c := __M2StdIO.Peek()
  END;
  WHILE (c >= 48) & (c <= 57) DO
    IF n < 126 THEN
      buf[n] := CHR(c);
      INC(n)
    END;
    __M2StdIO.Drop();
    c := __M2StdIO.Peek()
  END;
  IF c = 46 THEN
    IF n < 126 THEN
      buf[n] := '.';
      INC(n)
    END;
    __M2StdIO.Drop();
    c := __M2StdIO.Peek();
    WHILE (c >= 48) & (c <= 57) DO
      IF n < 126 THEN
        buf[n] := CHR(c);
        INC(n)
      END;
      __M2StdIO.Drop();
      c := __M2StdIO.Peek()
    END
  END;
  IF (c = 69) OR (c = 101) THEN
    IF n < 126 THEN
      buf[n] := 'E';
      INC(n)
    END;
    __M2StdIO.Drop();
    c := __M2StdIO.Peek();
    IF (c = 43) OR (c = 45) THEN
      IF n < 126 THEN
        buf[n] := CHR(c);
        INC(n)
      END;
      __M2StdIO.Drop();
      c := __M2StdIO.Peek()
    END;
    WHILE (c >= 48) & (c <= 57) DO
      IF n < 126 THEN
        buf[n] := CHR(c);
        INC(n)
      END;
      __M2StdIO.Drop();
      c := __M2StdIO.Peek()
    END
  END;
  buf[n] := 0C;
  __M2RealConv.ParseReal(buf, v, st);
  IF st = 0 THEN
    real := v;
    __M2StdIO.SetResult(allRight)
  ELSIF st = 2 THEN
    __M2StdIO.SetResult(outOfRange)
  ELSE
    __M2StdIO.SetResult(wrongFormat)
  END
END ReadReal;

PROCEDURE WriteFloat(real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatFloat(real, sigFigs, buf);
  WritePadded(buf, width)
END WriteFloat;

PROCEDURE WriteEng(real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatEng(real, sigFigs, buf);
  WritePadded(buf, width)
END WriteEng;

PROCEDURE WriteFixed(real: LONGREAL; place: INTEGER; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatFixed(real, place, buf);
  WritePadded(buf, width)
END WriteFixed;

PROCEDURE WriteReal(real: LONGREAL; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatReal(real, width, buf);
  WritePadded(buf, width)
END WriteReal;

END SLongIO.
";

pub(super) const SREALIO_DEF: &str = "
DEFINITION MODULE SRealIO;

PROCEDURE ReadReal(VAR real: REAL);
PROCEDURE WriteFloat(real: REAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(real: REAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(real: REAL; place: INTEGER; width: CARDINAL);
PROCEDURE WriteReal(real: REAL; width: CARDINAL);

END SRealIO.
";

pub(super) const SREALIO_IMP: &str = "
IMPLEMENTATION MODULE SRealIO;
FROM IOConsts IMPORT ReadResults;
IMPORT SLongIO, SIOResult;

PROCEDURE ReadReal(VAR real: REAL);
  VAR v: LONGREAL;
BEGIN
  SLongIO.ReadReal(v);
  IF SIOResult.ReadResult() = allRight THEN
    real := VAL(REAL, v)
  END
END ReadReal;

PROCEDURE WriteFloat(real: REAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  SLongIO.WriteFloat(VAL(LONGREAL, real), sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(real: REAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  SLongIO.WriteEng(VAL(LONGREAL, real), sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(real: REAL; place: INTEGER; width: CARDINAL);
BEGIN
  SLongIO.WriteFixed(VAL(LONGREAL, real), place, width)
END WriteFixed;

PROCEDURE WriteReal(real: REAL; width: CARDINAL);
BEGIN
  SLongIO.WriteReal(VAL(LONGREAL, real), width)
END WriteReal;

END SRealIO.
";

pub(super) const REALINOUT_DEF: &str = "
DEFINITION MODULE RealInOut;

VAR
  Done: BOOLEAN;

PROCEDURE ReadReal(VAR x: REAL);
PROCEDURE WriteReal(x: REAL; n: CARDINAL);
PROCEDURE WriteFixPt(x: REAL; n, k: CARDINAL);

END RealInOut.
";

pub(super) const REALINOUT_IMP: &str = "
IMPLEMENTATION MODULE RealInOut;
IMPORT __M2RT, __M2RealConv, SLongIO;

PROCEDURE ReadReal(VAR x: REAL);
  VAR
    c: INTEGER;
    buf: ARRAY [0..127] OF CHAR;
    n, st: CARDINAL;
    v: LONGREAL;
BEGIN
  LOOP
    c := __M2RT.GetChar();
    IF (c < 0) OR (c > 32) THEN EXIT END
  END;
  IF c < 0 THEN
    Done := FALSE;
    RETURN
  END;
  n := 0;
  WHILE c > 32 DO
    IF n < 126 THEN
      buf[n] := CHR(c);
      INC(n)
    END;
    c := __M2RT.GetChar()
  END;
  buf[n] := 0C;
  __M2RealConv.ParseReal(buf, v, st);
  IF st = 0 THEN
    x := VAL(REAL, v);
    Done := TRUE
  ELSE
    Done := FALSE
  END
END ReadReal;

PROCEDURE WriteReal(x: REAL; n: CARDINAL);
BEGIN
  SLongIO.WriteReal(VAL(LONGREAL, x), n)
END WriteReal;

PROCEDURE WriteFixPt(x: REAL; n, k: CARDINAL);
BEGIN
  SLongIO.WriteFixed(VAL(LONGREAL, x), VAL(INTEGER, k), n)
END WriteFixPt;

BEGIN
  Done := FALSE
END RealInOut.
";

pub(super) const LONGIO_DEF: &str = "
DEFINITION MODULE LongIO;
IMPORT IOChan;

PROCEDURE ReadReal(cid: IOChan.ChanId; VAR real: LONGREAL);
PROCEDURE WriteFloat(cid: IOChan.ChanId; real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(cid: IOChan.ChanId; real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(cid: IOChan.ChanId; real: LONGREAL; place: INTEGER; width: CARDINAL);
PROCEDURE WriteReal(cid: IOChan.ChanId; real: LONGREAL; width: CARDINAL);

END LongIO.
";

pub(super) const LONGIO_IMP: &str = "
IMPLEMENTATION MODULE LongIO;
FROM SYSTEM IMPORT CAST;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, __M2Chan, __M2RealConv;

PROCEDURE WritePadded(cid: IOChan.ChanId; s: ARRAY OF CHAR; width: CARDINAL);
  VAR slot: LONGCARD; len, i: CARDINAL;
BEGIN
  slot := CAST(LONGCARD, cid);
  len := 0;
  WHILE (len <= HIGH(s)) & (s[len] # 0C) DO
    INC(len)
  END;
  WHILE len < width DO
    __M2Chan.PutByte(slot, 32);
    DEC(width)
  END;
  i := 0;
  WHILE i < len DO
    __M2Chan.PutByte(slot, VAL(INTEGER, ORD(s[i])));
    INC(i)
  END
END WritePadded;

PROCEDURE ReadReal(cid: IOChan.ChanId; VAR real: LONGREAL);
  VAR
    slot: LONGCARD;
    c: INTEGER;
    buf: ARRAY [0..127] OF CHAR;
    n, st: CARDINAL;
    v: LONGREAL;
BEGIN
  slot := CAST(LONGCARD, cid);
  LOOP
    c := __M2Chan.Peek(slot);
    IF (c = 32) OR (c = 9) THEN
      __M2Chan.Drop(slot)
    ELSE
      EXIT
    END
  END;
  IF c < 0 THEN
    __M2Chan.SetResult(slot, endOfInput);
    RETURN
  END;
  IF (c = 10) OR (c = 13) THEN
    __M2Chan.SetResult(slot, endOfLine);
    RETURN
  END;
  n := 0;
  IF (c = 43) OR (c = 45) THEN
    buf[n] := CHR(c);
    INC(n);
    __M2Chan.Drop(slot);
    c := __M2Chan.Peek(slot)
  END;
  WHILE (c >= 48) & (c <= 57) DO
    IF n < 126 THEN
      buf[n] := CHR(c);
      INC(n)
    END;
    __M2Chan.Drop(slot);
    c := __M2Chan.Peek(slot)
  END;
  IF c = 46 THEN
    IF n < 126 THEN
      buf[n] := '.';
      INC(n)
    END;
    __M2Chan.Drop(slot);
    c := __M2Chan.Peek(slot);
    WHILE (c >= 48) & (c <= 57) DO
      IF n < 126 THEN
        buf[n] := CHR(c);
        INC(n)
      END;
      __M2Chan.Drop(slot);
      c := __M2Chan.Peek(slot)
    END
  END;
  IF (c = 69) OR (c = 101) THEN
    IF n < 126 THEN
      buf[n] := 'E';
      INC(n)
    END;
    __M2Chan.Drop(slot);
    c := __M2Chan.Peek(slot);
    IF (c = 43) OR (c = 45) THEN
      IF n < 126 THEN
        buf[n] := CHR(c);
        INC(n)
      END;
      __M2Chan.Drop(slot);
      c := __M2Chan.Peek(slot)
    END;
    WHILE (c >= 48) & (c <= 57) DO
      IF n < 126 THEN
        buf[n] := CHR(c);
        INC(n)
      END;
      __M2Chan.Drop(slot);
      c := __M2Chan.Peek(slot)
    END
  END;
  buf[n] := 0C;
  __M2RealConv.ParseReal(buf, v, st);
  IF st = 0 THEN
    real := v;
    __M2Chan.SetResult(slot, allRight)
  ELSIF st = 2 THEN
    __M2Chan.SetResult(slot, outOfRange)
  ELSE
    __M2Chan.SetResult(slot, wrongFormat)
  END
END ReadReal;

PROCEDURE WriteFloat(cid: IOChan.ChanId; real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatFloat(real, sigFigs, buf);
  WritePadded(cid, buf, width)
END WriteFloat;

PROCEDURE WriteEng(cid: IOChan.ChanId; real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatEng(real, sigFigs, buf);
  WritePadded(cid, buf, width)
END WriteEng;

PROCEDURE WriteFixed(cid: IOChan.ChanId; real: LONGREAL; place: INTEGER; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatFixed(real, place, buf);
  WritePadded(cid, buf, width)
END WriteFixed;

PROCEDURE WriteReal(cid: IOChan.ChanId; real: LONGREAL; width: CARDINAL);
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatReal(real, width, buf);
  WritePadded(cid, buf, width)
END WriteReal;

END LongIO.
";

pub(super) const REALIO_DEF: &str = "
DEFINITION MODULE RealIO;
IMPORT IOChan;

PROCEDURE ReadReal(cid: IOChan.ChanId; VAR real: REAL);
PROCEDURE WriteFloat(cid: IOChan.ChanId; real: REAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(cid: IOChan.ChanId; real: REAL; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(cid: IOChan.ChanId; real: REAL; place: INTEGER; width: CARDINAL);
PROCEDURE WriteReal(cid: IOChan.ChanId; real: REAL; width: CARDINAL);

END RealIO.
";

pub(super) const REALIO_IMP: &str = "
IMPLEMENTATION MODULE RealIO;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, LongIO;

PROCEDURE ReadReal(cid: IOChan.ChanId; VAR real: REAL);
  VAR v: LONGREAL;
BEGIN
  LongIO.ReadReal(cid, v);
  IF IOChan.ReadResult(cid) = allRight THEN
    real := VAL(REAL, v)
  END
END ReadReal;

PROCEDURE WriteFloat(cid: IOChan.ChanId; real: REAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongIO.WriteFloat(cid, VAL(LONGREAL, real), sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(cid: IOChan.ChanId; real: REAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongIO.WriteEng(cid, VAL(LONGREAL, real), sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(cid: IOChan.ChanId; real: REAL; place: INTEGER; width: CARDINAL);
BEGIN
  LongIO.WriteFixed(cid, VAL(LONGREAL, real), place, width)
END WriteFixed;

PROCEDURE WriteReal(cid: IOChan.ChanId; real: REAL; width: CARDINAL);
BEGIN
  LongIO.WriteReal(cid, VAL(LONGREAL, real), width)
END WriteReal;

END RealIO.
";
