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
IMPORT __M2RT;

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
    mant, tail, m18: LONGCARD;
    sigCount: CARDINAL;
    exp10, expPart, sciExp: INTEGER;
    d, sc: CARDINAL;
    ch: CHAR;
BEGIN
  len := LENGTH(s);
  i := 0;
  WHILE (i < len) & ((s[i] = ' ') OR (s[i] = 11C)) DO
    INC(i)
  END;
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
  tail := 0;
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
    ELSIF (SIZE(LONGREAL) = 16) & (sigCount < 36) THEN
      tail := tail * 10 + VAL(LONGCARD, d);
      INC(sigCount)
    ELSE
      IF exp10 < 10000 THEN INC(exp10) END
    END;
    INC(i)
  END;
  IF (i < len) & (s[i] = '.') THEN
    INC(i);
    WHILE (i < len) & (s[i] >= '0') & (s[i] <= '9') DO
      d := ORD(s[i]) - 48;
      INC(digits);
      IF (sigCount = 0) & (d = 0) THEN
        IF exp10 > -10000 THEN DEC(exp10) END
      ELSIF sigCount < 18 THEN
        mant := mant * 10 + VAL(LONGCARD, d);
        INC(sigCount);
        DEC(exp10)
      ELSIF (SIZE(LONGREAL) = 16) & (sigCount < 36) THEN
        tail := tail * 10 + VAL(LONGCARD, d);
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
  sciExp := exp10 + VAL(INTEGER, sigCount) - 1;
  IF SIZE(LONGREAL) = 16 THEN
    val := VAL(LONGREAL, mant);
    IF sigCount > 18 THEN
      val := val * Pow10Pos(VAL(INTEGER, sigCount) - 18) + VAL(LONGREAL, tail)
    END;
    IF sciExp > 4932 THEN
      status := 2;
      RETURN
    ELSIF sciExp < -4966 THEN
      val := 0.0
    ELSIF sciExp = 4932 THEN
      val := val / Pow10Pos(VAL(INTEGER, sigCount) - 1);
      IF val > MAX(LONGREAL) / Pow10Pos(4932) THEN
        status := 2;
        RETURN
      END;
      val := val * Pow10Pos(4932)
    ELSE
      val := ScalePow10(val, exp10)
    END;
    IF neg THEN val := -val END;
    status := 0;
    RETURN
  END;
  IF sciExp > 308 THEN
    status := 2;
    RETURN
  END;
  IF sciExp < -324 THEN
    val := 0.0;
    IF neg THEN val := -0.0 END;
    status := 0;
    RETURN
  END;
  IF sciExp = 308 THEN
    m18 := mant;
    sc := sigCount;
    WHILE sc < 18 DO
      m18 := m18 * 10;
      INC(sc)
    END;
    IF m18 > 179769313486231580 THEN
      status := 2;
      RETURN
    END;
    IF m18 >= 179769313486231570 THEN
      val := 1.7976931348623157E308
    ELSE
      val := (VAL(LONGREAL, mant) / Pow10Pos(VAL(INTEGER, sigCount) - 1)) * 1.0E308
    END
  ELSE
    val := ScalePow10(VAL(LONGREAL, mant), exp10)
  END;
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
  IF (x > MAX(LONGREAL)) OR (x < MIN(LONGREAL)) THEN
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
    m := m / 1.0E100;
    INC(e, 100)
  END;
  WHILE m >= 1.0E10 DO
    m := m / 1.0E10;
    INC(e, 10)
  END;
  WHILE m >= 10.0 DO
    m := m / 10.0;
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

(* Decimal digits for a round trip through the component's format. *)
PROCEDURE Precision(): CARDINAL;
BEGIN
  IF SIZE(LONGREAL) = 8 THEN RETURN 17 END;
  IF VAL(LONGREAL, 1.0) + 1.0E-25 = 1.0 THEN RETURN 21 END;
  RETURN 36
END Precision;

(* Extract count rounded decimal digits from 1.0 <= m < 10.0; may increment e on carry. *)
PROCEDURE ExtractDigits(m: LONGREAL; count: CARDINAL; VAR digs: ARRAY OF CARDINAL; VAR e: INTEGER);
  VAR
    i, d: CARDINAL;
    carry: BOOLEAN;
BEGIN
  IF count = 0 THEN count := 1 END;
  IF count > HIGH(digs) THEN count := HIGH(digs) END;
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
  IF __M2RT.GnuDialect & (e = 0) THEN RETURN END;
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
  IF (len = 1) & NOT __M2RT.GnuDialect THEN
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
    digs: ARRAY [0..36] OF CARDINAL;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  IF sigFigs = 0 THEN sigFigs := 6 END;
  IF sigFigs > Precision() THEN sigFigs := Precision() END;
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
    digs: ARRAY [0..36] OF CARDINAL;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  IF sigFigs = 0 THEN sigFigs := 6 END;
  IF sigFigs > Precision() THEN sigFigs := Precision() END;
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
    e, k: INTEGER;
    totalL, maxPlace: LONGINT;
    m: LONGREAL;
    digs: ARRAY [0..36] OF CARDINAL;
    neg: BOOLEAN;
BEGIN
  IF IsSpecial(x, out) THEN RETURN END;
  maxPlace := VAL(LONGINT, HIGH(out)) + 2;
  IF VAL(LONGINT, place) > maxPlace THEN
    place := VAL(INTEGER, maxPlace)
  END;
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
  totalL := VAL(LONGINT, e) + 1 + VAL(LONGINT, place);
  IF totalL <= 0 THEN
    IF (totalL = 0) & (m >= 5.0) THEN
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
  IF totalL > VAL(LONGINT, Precision()) THEN
    totalDigs := Precision()
  ELSE
    totalDigs := VAL(CARDINAL, totalL)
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
IMPORT LongIO, StdChans;

PROCEDURE ReadReal(VAR real: LONGREAL);
BEGIN
  LongIO.ReadReal(StdChans.InChan(), real)
END ReadReal;

PROCEDURE WriteFloat(real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongIO.WriteFloat(StdChans.OutChan(), real, sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(real: LONGREAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongIO.WriteEng(StdChans.OutChan(), real, sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(real: LONGREAL; place: INTEGER; width: CARDINAL);
BEGIN
  LongIO.WriteFixed(StdChans.OutChan(), real, place, width)
END WriteFixed;

PROCEDURE WriteReal(real: LONGREAL; width: CARDINAL);
BEGIN
  LongIO.WriteReal(StdChans.OutChan(), real, width)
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
IMPORT RealIO, StdChans;

PROCEDURE ReadReal(VAR real: REAL);
BEGIN
  RealIO.ReadReal(StdChans.InChan(), real)
END ReadReal;

PROCEDURE WriteFloat(real: REAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  RealIO.WriteFloat(StdChans.OutChan(), real, sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(real: REAL; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  RealIO.WriteEng(StdChans.OutChan(), real, sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(real: REAL; place: INTEGER; width: CARDINAL);
BEGIN
  RealIO.WriteFixed(StdChans.OutChan(), real, place, width)
END WriteFixed;

PROCEDURE WriteReal(real: REAL; width: CARDINAL);
BEGIN
  RealIO.WriteReal(StdChans.OutChan(), real, width)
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
IMPORT __M2StdIO, __M2RealConv, SLongIO;

PROCEDURE ReadReal(VAR x: REAL);
  VAR
    c: INTEGER;
    buf: ARRAY [0..127] OF CHAR;
    n, st: CARDINAL;
    v: LONGREAL;
BEGIN
  LOOP
    c := __M2StdIO.Get();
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
    c := __M2StdIO.Get()
  END;
  buf[n] := 0C;
  __M2RealConv.ParseReal(buf, v, st);
  IF (st = 0) & (v <= VAL(LONGREAL, MAX(REAL))) & (v >= -VAL(LONGREAL, MAX(REAL))) THEN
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
FROM SYSTEM IMPORT ADR;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, __M2RealConv;

PROCEDURE WriteSpaces(cid: IOChan.ChanId; n: CARDINAL);
  VAR sp: ARRAY [0..15] OF CHAR; chunk: CARDINAL;
BEGIN
  sp := '                ';
  WHILE n > 0 DO
    IF n > 16 THEN chunk := 16 ELSE chunk := n END;
    IOChan.TextWrite(cid, ADR(sp[0]), chunk);
    DEC(n, chunk)
  END
END WriteSpaces;

PROCEDURE WritePadded(cid: IOChan.ChanId; s: ARRAY OF CHAR; width: CARDINAL);
  VAR len: CARDINAL;
BEGIN
  len := LENGTH(s);
  IF len < width THEN
    WriteSpaces(cid, width - len)
  END;
  IF len > 0 THEN
    IOChan.TextWrite(cid, ADR(s[0]), len)
  END
END WritePadded;

PROCEDURE ReadReal(cid: IOChan.ChanId; VAR real: LONGREAL);
  VAR
    ch: CHAR;
    res: ReadResults;
    buf: ARRAY [0..127] OF CHAR;
    n, st: CARDINAL;
    v: LONGREAL;
BEGIN
  IOChan.Look(cid, ch, res);
  WHILE (res = allRight) & ((ch = ' ') OR (ch = 11C)) DO
    IOChan.SkipLook(cid, ch, res)
  END;
  IF res # allRight THEN
    IOChan.SetReadResult(cid, res);
    RETURN
  END;
  n := 0;
  IF (ch = '+') OR (ch = '-') THEN
    buf[n] := ch;
    INC(n);
    IOChan.SkipLook(cid, ch, res)
  END;
  WHILE (res = allRight) & (ch >= '0') & (ch <= '9') DO
    IF n < 126 THEN
      buf[n] := ch;
      INC(n)
    END;
    IOChan.SkipLook(cid, ch, res)
  END;
  IF (res = allRight) & (ch = '.') THEN
    IF n < 126 THEN
      buf[n] := '.';
      INC(n)
    END;
    IOChan.SkipLook(cid, ch, res);
    WHILE (res = allRight) & (ch >= '0') & (ch <= '9') DO
      IF n < 126 THEN
        buf[n] := ch;
        INC(n)
      END;
      IOChan.SkipLook(cid, ch, res)
    END
  END;
  IF (res = allRight) & ((ch = 'E') OR (ch = 'e')) THEN
    IF n < 126 THEN
      buf[n] := 'E';
      INC(n)
    END;
    IOChan.SkipLook(cid, ch, res);
    IF (res = allRight) & ((ch = '+') OR (ch = '-')) THEN
      IF n < 126 THEN
        buf[n] := ch;
        INC(n)
      END;
      IOChan.SkipLook(cid, ch, res)
    END;
    WHILE (res = allRight) & (ch >= '0') & (ch <= '9') DO
      IF n < 126 THEN
        buf[n] := ch;
        INC(n)
      END;
      IOChan.SkipLook(cid, ch, res)
    END
  END;
  buf[n] := 0C;
  __M2RealConv.ParseReal(buf, v, st);
  IF st = 0 THEN
    real := v;
    IOChan.SetReadResult(cid, allRight)
  ELSIF st = 2 THEN
    IOChan.SetReadResult(cid, outOfRange)
  ELSE
    IOChan.SetReadResult(cid, wrongFormat)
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
  VAR buf: ARRAY [0..511] OF CHAR;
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
    IF (v > VAL(LONGREAL, MAX(REAL))) OR (v < -VAL(LONGREAL, MAX(REAL))) THEN
      IOChan.SetReadResult(cid, outOfRange)
    ELSE
      real := VAL(REAL, v)
    END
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

pub(super) const LONGCOMPLEXIO_DEF: &str = "
DEFINITION MODULE LongComplexIO;
IMPORT IOChan;

PROCEDURE ReadComplex(cid: IOChan.ChanId; VAR z: LONGCOMPLEX);
PROCEDURE WriteComplex(cid: IOChan.ChanId; z: LONGCOMPLEX; width: CARDINAL);
PROCEDURE WriteFloat(cid: IOChan.ChanId; z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(cid: IOChan.ChanId; z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(cid: IOChan.ChanId; z: LONGCOMPLEX; place: INTEGER; width: CARDINAL);

END LongComplexIO.
";

pub(super) const LONGCOMPLEXIO_IMP: &str = "
IMPLEMENTATION MODULE LongComplexIO;
FROM SYSTEM IMPORT ADR;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, LongIO, __M2RealConv;

PROCEDURE SkipSpaces(cid: IOChan.ChanId; VAR ch: CHAR; VAR res: ReadResults);
BEGIN
  IOChan.Look(cid, ch, res);
  WHILE (res = allRight) & ((ch = ' ') OR (ch = 11C)) DO
    IOChan.SkipLook(cid, ch, res)
  END
END SkipSpaces;

PROCEDURE WriteSpaces(cid: IOChan.ChanId; n: CARDINAL);
  VAR sp: ARRAY [0..15] OF CHAR; chunk: CARDINAL;
BEGIN
  sp := '                ';
  WHILE n > 0 DO
    IF n > 16 THEN chunk := 16 ELSE chunk := n END;
    IOChan.TextWrite(cid, ADR(sp[0]), chunk);
    DEC(n, chunk)
  END
END WriteSpaces;

PROCEDURE WritePair(cid: IOChan.ChanId; reStr, imStr: ARRAY OF CHAR; width: CARDINAL);
  VAR
    reLen, imLen, total: CARDINAL;
    openP, closeP: CHAR;
    sep: ARRAY [0..1] OF CHAR;
BEGIN
  reLen := LENGTH(reStr);
  imLen := LENGTH(imStr);
  total := reLen + imLen + 4;
  IF total < width THEN
    WriteSpaces(cid, width - total)
  END;
  openP := '(';
  closeP := ')';
  sep[0] := ',';
  sep[1] := ' ';
  IOChan.TextWrite(cid, ADR(openP), 1);
  IF reLen > 0 THEN
    IOChan.TextWrite(cid, ADR(reStr[0]), reLen)
  END;
  IOChan.TextWrite(cid, ADR(sep[0]), 2);
  IF imLen > 0 THEN
    IOChan.TextWrite(cid, ADR(imStr[0]), imLen)
  END;
  IOChan.TextWrite(cid, ADR(closeP), 1)
END WritePair;

PROCEDURE ReadComplex(cid: IOChan.ChanId; VAR z: LONGCOMPLEX);
  VAR
    ch: CHAR;
    res, r1, r2: ReadResults;
    re, im: LONGREAL;
BEGIN
  SkipSpaces(cid, ch, res);
  IF res # allRight THEN
    IOChan.SetReadResult(cid, res);
    RETURN
  END;
  IF ch = '(' THEN
    IOChan.Skip(cid);
    LongIO.ReadReal(cid, re);
    r1 := IOChan.ReadResult(cid);
    IF (r1 # allRight) & (r1 # outOfRange) THEN
      IOChan.SetReadResult(cid, wrongFormat);
      RETURN
    END;
    SkipSpaces(cid, ch, res);
    IF (res # allRight) OR (ch # ',') THEN
      IOChan.SetReadResult(cid, wrongFormat);
      RETURN
    END;
    IOChan.Skip(cid);
    LongIO.ReadReal(cid, im);
    r2 := IOChan.ReadResult(cid);
    IF (r2 # allRight) & (r2 # outOfRange) THEN
      IOChan.SetReadResult(cid, wrongFormat);
      RETURN
    END;
    SkipSpaces(cid, ch, res);
    IF (res # allRight) OR (ch # ')') THEN
      IOChan.SetReadResult(cid, wrongFormat);
      RETURN
    END;
    IOChan.Skip(cid);
    IF (r1 = outOfRange) OR (r2 = outOfRange) THEN
      IOChan.SetReadResult(cid, outOfRange);
      RETURN
    END;
    z := CMPLX(LONGCOMPLEX, re, im);
    IOChan.SetReadResult(cid, allRight)
  ELSE
    LongIO.ReadReal(cid, re);
    IF IOChan.ReadResult(cid) = allRight THEN
      z := CMPLX(LONGCOMPLEX, re, 0.0)
    END
  END
END ReadComplex;

PROCEDURE WriteComplex(cid: IOChan.ChanId; z: LONGCOMPLEX; width: CARDINAL);
  VAR reBuf, imBuf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatReal(RE(z), 0, reBuf);
  __M2RealConv.FormatReal(IM(z), 0, imBuf);
  WritePair(cid, reBuf, imBuf, width)
END WriteComplex;

PROCEDURE WriteFloat(cid: IOChan.ChanId; z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
  VAR reBuf, imBuf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatFloat(RE(z), sigFigs, reBuf);
  __M2RealConv.FormatFloat(IM(z), sigFigs, imBuf);
  WritePair(cid, reBuf, imBuf, width)
END WriteFloat;

PROCEDURE WriteEng(cid: IOChan.ChanId; z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
  VAR reBuf, imBuf: ARRAY [0..127] OF CHAR;
BEGIN
  __M2RealConv.FormatEng(RE(z), sigFigs, reBuf);
  __M2RealConv.FormatEng(IM(z), sigFigs, imBuf);
  WritePair(cid, reBuf, imBuf, width)
END WriteEng;

PROCEDURE WriteFixed(cid: IOChan.ChanId; z: LONGCOMPLEX; place: INTEGER; width: CARDINAL);
  VAR reBuf, imBuf: ARRAY [0..511] OF CHAR;
BEGIN
  __M2RealConv.FormatFixed(RE(z), place, reBuf);
  __M2RealConv.FormatFixed(IM(z), place, imBuf);
  WritePair(cid, reBuf, imBuf, width)
END WriteFixed;

END LongComplexIO.
";

pub(super) const COMPLEXIO_DEF: &str = "
DEFINITION MODULE ComplexIO;
IMPORT IOChan;

PROCEDURE ReadComplex(cid: IOChan.ChanId; VAR z: COMPLEX);
PROCEDURE WriteComplex(cid: IOChan.ChanId; z: COMPLEX; width: CARDINAL);
PROCEDURE WriteFloat(cid: IOChan.ChanId; z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(cid: IOChan.ChanId; z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(cid: IOChan.ChanId; z: COMPLEX; place: INTEGER; width: CARDINAL);

END ComplexIO.
";

pub(super) const COMPLEXIO_IMP: &str = "
IMPLEMENTATION MODULE ComplexIO;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, LongComplexIO;

PROCEDURE ToL(z: COMPLEX): LONGCOMPLEX;
BEGIN
  RETURN CMPLX(LONGCOMPLEX, VAL(LONGREAL, RE(z)), VAL(LONGREAL, IM(z)))
END ToL;

PROCEDURE ReadComplex(cid: IOChan.ChanId; VAR z: COMPLEX);
  VAR lz: LONGCOMPLEX; re, im: LONGREAL;
BEGIN
  LongComplexIO.ReadComplex(cid, lz);
  IF IOChan.ReadResult(cid) = allRight THEN
    re := RE(lz);
    im := IM(lz);
    IF (re > VAL(LONGREAL, MAX(REAL))) OR (re < -VAL(LONGREAL, MAX(REAL)))
       OR (im > VAL(LONGREAL, MAX(REAL))) OR (im < -VAL(LONGREAL, MAX(REAL))) THEN
      IOChan.SetReadResult(cid, outOfRange)
    ELSE
      z := CMPLX(COMPLEX, VAL(REAL, re), VAL(REAL, im))
    END
  END
END ReadComplex;

PROCEDURE WriteComplex(cid: IOChan.ChanId; z: COMPLEX; width: CARDINAL);
BEGIN
  LongComplexIO.WriteComplex(cid, ToL(z), width)
END WriteComplex;

PROCEDURE WriteFloat(cid: IOChan.ChanId; z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongComplexIO.WriteFloat(cid, ToL(z), sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(cid: IOChan.ChanId; z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongComplexIO.WriteEng(cid, ToL(z), sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(cid: IOChan.ChanId; z: COMPLEX; place: INTEGER; width: CARDINAL);
BEGIN
  LongComplexIO.WriteFixed(cid, ToL(z), place, width)
END WriteFixed;

END ComplexIO.
";

pub(super) const SLONGCOMPLEXIO_DEF: &str = "
DEFINITION MODULE SLongComplexIO;

PROCEDURE ReadComplex(VAR z: LONGCOMPLEX);
PROCEDURE WriteComplex(z: LONGCOMPLEX; width: CARDINAL);
PROCEDURE WriteFloat(z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(z: LONGCOMPLEX; place: INTEGER; width: CARDINAL);

END SLongComplexIO.
";

pub(super) const SLONGCOMPLEXIO_IMP: &str = "
IMPLEMENTATION MODULE SLongComplexIO;
IMPORT LongComplexIO, StdChans;

PROCEDURE ReadComplex(VAR z: LONGCOMPLEX);
BEGIN
  LongComplexIO.ReadComplex(StdChans.InChan(), z)
END ReadComplex;

PROCEDURE WriteComplex(z: LONGCOMPLEX; width: CARDINAL);
BEGIN
  LongComplexIO.WriteComplex(StdChans.OutChan(), z, width)
END WriteComplex;

PROCEDURE WriteFloat(z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongComplexIO.WriteFloat(StdChans.OutChan(), z, sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(z: LONGCOMPLEX; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  LongComplexIO.WriteEng(StdChans.OutChan(), z, sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(z: LONGCOMPLEX; place: INTEGER; width: CARDINAL);
BEGIN
  LongComplexIO.WriteFixed(StdChans.OutChan(), z, place, width)
END WriteFixed;

END SLongComplexIO.
";

pub(super) const SCOMPLEXIO_DEF: &str = "
DEFINITION MODULE SComplexIO;

PROCEDURE ReadComplex(VAR z: COMPLEX);
PROCEDURE WriteComplex(z: COMPLEX; width: CARDINAL);
PROCEDURE WriteFloat(z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteEng(z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
PROCEDURE WriteFixed(z: COMPLEX; place: INTEGER; width: CARDINAL);

END SComplexIO.
";

pub(super) const SCOMPLEXIO_IMP: &str = "
IMPLEMENTATION MODULE SComplexIO;
IMPORT ComplexIO, StdChans;

PROCEDURE ReadComplex(VAR z: COMPLEX);
BEGIN
  ComplexIO.ReadComplex(StdChans.InChan(), z)
END ReadComplex;

PROCEDURE WriteComplex(z: COMPLEX; width: CARDINAL);
BEGIN
  ComplexIO.WriteComplex(StdChans.OutChan(), z, width)
END WriteComplex;

PROCEDURE WriteFloat(z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  ComplexIO.WriteFloat(StdChans.OutChan(), z, sigFigs, width)
END WriteFloat;

PROCEDURE WriteEng(z: COMPLEX; sigFigs: CARDINAL; width: CARDINAL);
BEGIN
  ComplexIO.WriteEng(StdChans.OutChan(), z, sigFigs, width)
END WriteEng;

PROCEDURE WriteFixed(z: COMPLEX; place: INTEGER; width: CARDINAL);
BEGIN
  ComplexIO.WriteFixed(StdChans.OutChan(), z, place, width)
END WriteFixed;

END SComplexIO.
";
