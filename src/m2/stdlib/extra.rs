pub(super) const IORESULT_DEF: &str = "
DEFINITION MODULE IOResult;
IMPORT IOChan, IOConsts;

TYPE
  ReadResults = IOConsts.ReadResults;

PROCEDURE ReadResult(cid: IOChan.ChanId): ReadResults;

END IOResult.
";

pub(super) const IORESULT_IMP: &str = "
IMPLEMENTATION MODULE IOResult;
IMPORT IOChan;

PROCEDURE ReadResult(cid: IOChan.ChanId): ReadResults;
BEGIN
  RETURN IOChan.ReadResult(cid)
END ReadResult;

END IOResult.
";

pub(super) const CONVTYPES_DEF: &str = "
DEFINITION MODULE ConvTypes;

TYPE
  ConvResults = (
    strAllRight,
    strOutOfRange,
    strWrongFormat,
    strEmpty
  );
  ScanClass = (
    padding,
    valid,
    invalid,
    terminator
  );
  ScanState = PROCEDURE(CHAR, VAR ScanClass, VAR ScanState);

END ConvTypes.
";

pub(super) const CONVTYPES_IMP: &str = "
IMPLEMENTATION MODULE ConvTypes;
END ConvTypes.
";

pub(super) const WHOLESTR_DEF: &str = "
DEFINITION MODULE WholeStr;
IMPORT ConvTypes;

TYPE
  ConvResults = ConvTypes.ConvResults;

PROCEDURE StrToInt(str: ARRAY OF CHAR; VAR int: INTEGER; VAR res: ConvResults);
PROCEDURE IntToStr(int: INTEGER; VAR str: ARRAY OF CHAR);
PROCEDURE StrToCard(str: ARRAY OF CHAR; VAR card: CARDINAL; VAR res: ConvResults);
PROCEDURE CardToStr(card: CARDINAL; VAR str: ARRAY OF CHAR);

END WholeStr.
";

pub(super) const WHOLESTR_IMP: &str = "
IMPLEMENTATION MODULE WholeStr;
IMPORT ConvTypes;

PROCEDURE StrToInt(str: ARRAY OF CHAR; VAR int: INTEGER; VAR res: ConvResults);
  VAR
    i, len, digits: CARDINAL;
    neg, overflow: BOOLEAN;
    acc, limit, d: LONGINT;
BEGIN
  len := LENGTH(str);
  i := 0;
  WHILE (i < len) & ((str[i] = ' ') OR (str[i] = 11C)) DO
    INC(i)
  END;
  IF i >= len THEN
    res := ConvTypes.strEmpty;
    RETURN
  END;
  neg := FALSE;
  IF str[i] = '-' THEN
    neg := TRUE;
    INC(i)
  ELSIF str[i] = '+' THEN
    INC(i)
  END;
  acc := 0;
  digits := 0;
  overflow := FALSE;
  IF neg THEN
    limit := 2147483648
  ELSE
    limit := 2147483647
  END;
  WHILE (i < len) & (str[i] >= '0') & (str[i] <= '9') DO
    INC(digits);
    d := VAL(LONGINT, ORD(str[i]) - 48);
    IF acc > (limit - d) DIV 10 THEN
      overflow := TRUE
    ELSE
      acc := acc * 10 + d
    END;
    INC(i)
  END;
  IF (digits = 0) OR (i < len) THEN
    res := ConvTypes.strWrongFormat
  ELSIF overflow THEN
    res := ConvTypes.strOutOfRange
  ELSE
    IF neg THEN
      int := VAL(INTEGER, -acc)
    ELSE
      int := VAL(INTEGER, acc)
    END;
    res := ConvTypes.strAllRight
  END
END StrToInt;

PROCEDURE StrToCard(str: ARRAY OF CHAR; VAR card: CARDINAL; VAR res: ConvResults);
  VAR
    i, len, digits: CARDINAL;
    overflow: BOOLEAN;
    acc, limit, d: LONGCARD;
BEGIN
  len := LENGTH(str);
  i := 0;
  WHILE (i < len) & ((str[i] = ' ') OR (str[i] = 11C)) DO
    INC(i)
  END;
  IF i >= len THEN
    res := ConvTypes.strEmpty;
    RETURN
  END;
  acc := 0;
  digits := 0;
  overflow := FALSE;
  limit := 4294967295;
  WHILE (i < len) & (str[i] >= '0') & (str[i] <= '9') DO
    INC(digits);
    d := VAL(LONGCARD, ORD(str[i]) - 48);
    IF acc > (limit - d) DIV 10 THEN
      overflow := TRUE
    ELSE
      acc := acc * 10 + d
    END;
    INC(i)
  END;
  IF (digits = 0) OR (i < len) THEN
    res := ConvTypes.strWrongFormat
  ELSIF overflow THEN
    res := ConvTypes.strOutOfRange
  ELSE
    card := VAL(CARDINAL, acc);
    res := ConvTypes.strAllRight
  END
END StrToCard;

PROCEDURE PutUnsigned(val: LONGCARD; neg: BOOLEAN; VAR str: ARRAY OF CHAR);
  VAR
    buf: ARRAY [0..31] OF CHAR;
    len, pos, cap: CARDINAL;
    d: LONGCARD;
BEGIN
  len := 0;
  IF val = 0 THEN
    buf[0] := '0';
    len := 1
  ELSE
    WHILE val > 0 DO
      d := val MOD 10;
      buf[len] := CHR(48 + VAL(CARDINAL, d));
      INC(len);
      val := val DIV 10
    END
  END;
  pos := 0;
  cap := HIGH(str) + 1;
  IF neg & (pos < cap) THEN
    str[pos] := '-';
    INC(pos)
  END;
  WHILE (len > 0) & (pos < cap) DO
    DEC(len);
    str[pos] := buf[len];
    INC(pos)
  END;
  IF pos < cap THEN
    str[pos] := 0C
  END
END PutUnsigned;

PROCEDURE IntToStr(int: INTEGER; VAR str: ARRAY OF CHAR);
  VAR v: LONGINT;
BEGIN
  v := VAL(LONGINT, int);
  IF v < 0 THEN
    PutUnsigned(VAL(LONGCARD, -v), TRUE, str)
  ELSE
    PutUnsigned(VAL(LONGCARD, v), FALSE, str)
  END
END IntToStr;

PROCEDURE CardToStr(card: CARDINAL; VAR str: ARRAY OF CHAR);
BEGIN
  PutUnsigned(VAL(LONGCARD, card), FALSE, str)
END CardToStr;

END WholeStr.
";

pub(super) const LONGSTR_DEF: &str = "
DEFINITION MODULE LongStr;
IMPORT ConvTypes;

TYPE
  ConvResults = ConvTypes.ConvResults;

PROCEDURE StrToReal(str: ARRAY OF CHAR; VAR real: LONGREAL; VAR res: ConvResults);
PROCEDURE RealToFloat(real: LONGREAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
PROCEDURE RealToEng(real: LONGREAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
PROCEDURE RealToFixed(real: LONGREAL; place: INTEGER; VAR str: ARRAY OF CHAR);
PROCEDURE RealToStr(real: LONGREAL; VAR str: ARRAY OF CHAR);

END LongStr.
";

pub(super) const LONGSTR_IMP: &str = "
IMPLEMENTATION MODULE LongStr;
IMPORT ConvTypes, __M2RealConv;

PROCEDURE StrToReal(str: ARRAY OF CHAR; VAR real: LONGREAL; VAR res: ConvResults);
  VAR
    i, len, st: CARDINAL;
    v: LONGREAL;
BEGIN
  len := LENGTH(str);
  i := 0;
  WHILE (i < len) & ((str[i] = ' ') OR (str[i] = 11C)) DO
    INC(i)
  END;
  IF i >= len THEN
    res := ConvTypes.strEmpty;
    RETURN
  END;
  __M2RealConv.ParseReal(str, v, st);
  IF st = 0 THEN
    real := v;
    res := ConvTypes.strAllRight
  ELSIF st = 2 THEN
    res := ConvTypes.strOutOfRange
  ELSE
    res := ConvTypes.strWrongFormat
  END
END StrToReal;

PROCEDURE RealToFloat(real: LONGREAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
BEGIN
  __M2RealConv.FormatFloat(real, sigFigs, str)
END RealToFloat;

PROCEDURE RealToEng(real: LONGREAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
BEGIN
  __M2RealConv.FormatEng(real, sigFigs, str)
END RealToEng;

PROCEDURE RealToFixed(real: LONGREAL; place: INTEGER; VAR str: ARRAY OF CHAR);
BEGIN
  __M2RealConv.FormatFixed(real, place, str)
END RealToFixed;

PROCEDURE RealToStr(real: LONGREAL; VAR str: ARRAY OF CHAR);
BEGIN
  __M2RealConv.FormatReal(real, HIGH(str) + 1, str)
END RealToStr;

END LongStr.
";

pub(super) const REALSTR_DEF: &str = "
DEFINITION MODULE RealStr;
IMPORT ConvTypes;

TYPE
  ConvResults = ConvTypes.ConvResults;

PROCEDURE StrToReal(str: ARRAY OF CHAR; VAR real: REAL; VAR res: ConvResults);
PROCEDURE RealToFloat(real: REAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
PROCEDURE RealToEng(real: REAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
PROCEDURE RealToFixed(real: REAL; place: INTEGER; VAR str: ARRAY OF CHAR);
PROCEDURE RealToStr(real: REAL; VAR str: ARRAY OF CHAR);

END RealStr.
";

pub(super) const REALSTR_IMP: &str = "
IMPLEMENTATION MODULE RealStr;
IMPORT ConvTypes, LongStr;

PROCEDURE StrToReal(str: ARRAY OF CHAR; VAR real: REAL; VAR res: ConvResults);
  VAR v: LONGREAL;
BEGIN
  LongStr.StrToReal(str, v, res);
  IF res = ConvTypes.strAllRight THEN
    IF (v > VAL(LONGREAL, MAX(REAL))) OR (v < -VAL(LONGREAL, MAX(REAL))) THEN
      res := ConvTypes.strOutOfRange
    ELSE
      real := VAL(REAL, v)
    END
  END
END StrToReal;

PROCEDURE RealToFloat(real: REAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
BEGIN
  LongStr.RealToFloat(VAL(LONGREAL, real), sigFigs, str)
END RealToFloat;

PROCEDURE RealToEng(real: REAL; sigFigs: CARDINAL; VAR str: ARRAY OF CHAR);
BEGIN
  LongStr.RealToEng(VAL(LONGREAL, real), sigFigs, str)
END RealToEng;

PROCEDURE RealToFixed(real: REAL; place: INTEGER; VAR str: ARRAY OF CHAR);
BEGIN
  LongStr.RealToFixed(VAL(LONGREAL, real), place, str)
END RealToFixed;

PROCEDURE RealToStr(real: REAL; VAR str: ARRAY OF CHAR);
BEGIN
  LongStr.RealToStr(VAL(LONGREAL, real), str)
END RealToStr;

END RealStr.
";

pub(super) const LONGCOMPLEXMATH_DEF: &str = "
DEFINITION MODULE LongComplexMath;

CONST
  i = CMPLX(LONGCOMPLEX, 0.0, 1.0);
  one = CMPLX(LONGCOMPLEX, 1.0, 0.0);
  zero = CMPLX(LONGCOMPLEX, 0.0, 0.0);

PROCEDURE abs(z: LONGCOMPLEX): LONGREAL;
PROCEDURE arg(z: LONGCOMPLEX): LONGREAL;
PROCEDURE conj(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE power(base: LONGCOMPLEX; exponent: LONGREAL): LONGCOMPLEX;
PROCEDURE sqrt(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE exp(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE ln(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE sin(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE cos(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE tan(z: LONGCOMPLEX): LONGCOMPLEX;
PROCEDURE polarToComplex(abs, arg: LONGREAL): LONGCOMPLEX;
PROCEDURE scalarMult(scalar: LONGREAL; z: LONGCOMPLEX): LONGCOMPLEX;

END LongComplexMath.
";

pub(super) const LONGCOMPLEXMATH_IMP: &str = "
IMPLEMENTATION MODULE LongComplexMath;
FROM SYSTEM IMPORT ADR;
IMPORT LongMath, __M2RT;

PROCEDURE abs(z: LONGCOMPLEX): LONGREAL;
BEGIN
  RETURN ABS(z)
END abs;

PROCEDURE arg(z: LONGCOMPLEX): LONGREAL;
  VAR x, y: LONGREAL;
BEGIN
  x := RE(z);
  y := IM(z);
  IF (x = 0.0) & (y = 0.0) THEN
    RETURN 0.0
  END;
  IF ABS(x) >= ABS(y) THEN
    IF x > 0.0 THEN
      RETURN LongMath.arctan(y / x)
    ELSIF y >= 0.0 THEN
      RETURN LongMath.arctan(y / x) + LongMath.pi
    ELSE
      RETURN LongMath.arctan(y / x) - LongMath.pi
    END
  ELSE
    IF y > 0.0 THEN
      RETURN LongMath.pi * 0.5 - LongMath.arctan(x / y)
    ELSE
      RETURN -LongMath.pi * 0.5 - LongMath.arctan(x / y)
    END
  END
END arg;

PROCEDURE conj(z: LONGCOMPLEX): LONGCOMPLEX;
BEGIN
  RETURN CMPLX(LONGCOMPLEX, RE(z), -IM(z))
END conj;

PROCEDURE polarToComplex(abs, arg: LONGREAL): LONGCOMPLEX;
BEGIN
  RETURN CMPLX(LONGCOMPLEX, abs * LongMath.cos(arg), abs * LongMath.sin(arg))
END polarToComplex;

PROCEDURE scalarMult(scalar: LONGREAL; z: LONGCOMPLEX): LONGCOMPLEX;
BEGIN
  RETURN CMPLX(LONGCOMPLEX, scalar * RE(z), scalar * IM(z))
END scalarMult;

PROCEDURE sqrt(z: LONGCOMPLEX): LONGCOMPLEX;
  VAR r, a: LONGREAL;
BEGIN
  r := ABS(z);
  IF r = 0.0 THEN RETURN zero END;
  a := arg(z) * 0.5;
  RETURN polarToComplex(LongMath.sqrt(r), a)
END sqrt;

PROCEDURE exp(z: LONGCOMPLEX): LONGCOMPLEX;
  VAR ex, y: LONGREAL;
BEGIN
  ex := LongMath.exp(RE(z));
  y := IM(z);
  RETURN CMPLX(LONGCOMPLEX, ex * LongMath.cos(y), ex * LongMath.sin(y))
END exp;

PROCEDURE ln(z: LONGCOMPLEX): LONGCOMPLEX;
BEGIN
  RETURN CMPLX(LONGCOMPLEX, LongMath.ln(ABS(z)), arg(z))
END ln;

PROCEDURE power(base: LONGCOMPLEX; exponent: LONGREAL): LONGCOMPLEX;
  VAR r: LONGREAL; msg: ARRAY [0..63] OF CHAR;
BEGIN
  IF exponent = 0.0 THEN RETURN one END;
  r := ABS(base);
  IF r = 0.0 THEN
    IF exponent < 0.0 THEN
      msg := 'LongComplexMath.power: zero to a negative power';
      __M2RT.ExcRaise(1, 8, ADR(msg[0]), HIGH(msg) + 1);
      RETURN zero
    END;
    RETURN zero
  END;
  RETURN polarToComplex(LongMath.power(r, exponent), arg(base) * exponent)
END power;

PROCEDURE SinhCosh(y: LONGREAL; VAR sh, ch: LONGREAL);
  VAR absY, ep, em, half: LONGREAL;
BEGIN
  absY := ABS(y);
  IF absY > 20.0 THEN
    half := LongMath.exp(absY - 0.69314718055994530942);
    ch := half;
    IF y < 0.0 THEN
      sh := -half
    ELSE
      sh := half
    END
  ELSE
    ep := LongMath.exp(absY);
    em := 1.0 / ep;
    ch := (ep + em) * 0.5;
    sh := (ep - em) * 0.5;
    IF y < 0.0 THEN
      sh := -sh
    END
  END
END SinhCosh;

PROCEDURE sin(z: LONGCOMPLEX): LONGCOMPLEX;
  VAR x, sh, ch: LONGREAL;
BEGIN
  x := RE(z);
  SinhCosh(IM(z), sh, ch);
  RETURN CMPLX(LONGCOMPLEX, LongMath.sin(x) * ch, LongMath.cos(x) * sh)
END sin;

PROCEDURE cos(z: LONGCOMPLEX): LONGCOMPLEX;
  VAR x, sh, ch: LONGREAL;
BEGIN
  x := RE(z);
  SinhCosh(IM(z), sh, ch);
  RETURN CMPLX(LONGCOMPLEX, LongMath.cos(x) * ch, -LongMath.sin(x) * sh)
END cos;

PROCEDURE tan(z: LONGCOMPLEX): LONGCOMPLEX;
  VAR y: LONGREAL;
BEGIN
  y := IM(z);
  IF y > 20.0 THEN
    RETURN CMPLX(LONGCOMPLEX, 0.0, 1.0)
  ELSIF y < -20.0 THEN
    RETURN CMPLX(LONGCOMPLEX, 0.0, -1.0)
  END;
  RETURN sin(z) / cos(z)
END tan;

END LongComplexMath.
";

pub(super) const COMPLEXMATH_DEF: &str = "
DEFINITION MODULE ComplexMath;

CONST
  i = CMPLX(COMPLEX, 0.0, 1.0);
  one = CMPLX(COMPLEX, 1.0, 0.0);
  zero = CMPLX(COMPLEX, 0.0, 0.0);

PROCEDURE abs(z: COMPLEX): REAL;
PROCEDURE arg(z: COMPLEX): REAL;
PROCEDURE conj(z: COMPLEX): COMPLEX;
PROCEDURE power(base: COMPLEX; exponent: REAL): COMPLEX;
PROCEDURE sqrt(z: COMPLEX): COMPLEX;
PROCEDURE exp(z: COMPLEX): COMPLEX;
PROCEDURE ln(z: COMPLEX): COMPLEX;
PROCEDURE sin(z: COMPLEX): COMPLEX;
PROCEDURE cos(z: COMPLEX): COMPLEX;
PROCEDURE tan(z: COMPLEX): COMPLEX;
PROCEDURE polarToComplex(abs, arg: REAL): COMPLEX;
PROCEDURE scalarMult(scalar: REAL; z: COMPLEX): COMPLEX;

END ComplexMath.
";

pub(super) const COMPLEXMATH_IMP: &str = "
IMPLEMENTATION MODULE ComplexMath;
IMPORT LongComplexMath;

PROCEDURE ToL(z: COMPLEX): LONGCOMPLEX;
BEGIN
  RETURN CMPLX(LONGCOMPLEX, VAL(LONGREAL, RE(z)), VAL(LONGREAL, IM(z)))
END ToL;

PROCEDURE FromL(z: LONGCOMPLEX): COMPLEX;
BEGIN
  RETURN CMPLX(COMPLEX, VAL(REAL, RE(z)), VAL(REAL, IM(z)))
END FromL;

PROCEDURE abs(z: COMPLEX): REAL;
BEGIN
  RETURN ABS(z)
END abs;

PROCEDURE arg(z: COMPLEX): REAL;
BEGIN
  RETURN VAL(REAL, LongComplexMath.arg(ToL(z)))
END arg;

PROCEDURE conj(z: COMPLEX): COMPLEX;
BEGIN
  RETURN CMPLX(COMPLEX, RE(z), -IM(z))
END conj;

PROCEDURE power(base: COMPLEX; exponent: REAL): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.power(ToL(base), VAL(LONGREAL, exponent)))
END power;

PROCEDURE sqrt(z: COMPLEX): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.sqrt(ToL(z)))
END sqrt;

PROCEDURE exp(z: COMPLEX): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.exp(ToL(z)))
END exp;

PROCEDURE ln(z: COMPLEX): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.ln(ToL(z)))
END ln;

PROCEDURE sin(z: COMPLEX): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.sin(ToL(z)))
END sin;

PROCEDURE cos(z: COMPLEX): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.cos(ToL(z)))
END cos;

PROCEDURE tan(z: COMPLEX): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.tan(ToL(z)))
END tan;

PROCEDURE polarToComplex(abs, arg: REAL): COMPLEX;
BEGIN
  RETURN FromL(LongComplexMath.polarToComplex(VAL(LONGREAL, abs), VAL(LONGREAL, arg)))
END polarToComplex;

PROCEDURE scalarMult(scalar: REAL; z: COMPLEX): COMPLEX;
BEGIN
  RETURN CMPLX(COMPLEX, scalar * RE(z), scalar * IM(z))
END scalarMult;

END ComplexMath.
";

pub(super) const ASCII_DEF: &str = "
DEFINITION MODULE ASCII;

CONST
  nul = 000C;
  soh = 001C;
  stx = 002C;
  etx = 003C;
  eot = 004C;
  enq = 005C;
  ack = 006C;
  bel = 007C;
  bs = 010C;
  ht = 011C;
  lf = 012C;
  vt = 013C;
  ff = 014C;
  cr = 015C;
  so = 016C;
  si = 017C;
  dle = 020C;
  dc1 = 021C;
  dc2 = 022C;
  dc3 = 023C;
  dc4 = 024C;
  nak = 025C;
  syn = 026C;
  etb = 027C;
  can = 030C;
  em = 031C;
  sub = 032C;
  esc = 033C;
  fs = 034C;
  gs = 035C;
  rs = 036C;
  us = 037C;
  del = 177C;
  eof = eot;
  tab = 011C;
  nl = 012C;
  EOL = 012C;

END ASCII.
";

pub(super) const ASCII_IMP: &str = "
IMPLEMENTATION MODULE ASCII;
END ASCII.
";

pub(super) const WHOLECONV_DEF: &str = "
DEFINITION MODULE WholeConv;
IMPORT ConvTypes;

TYPE
  ConvResults = ConvTypes.ConvResults;

PROCEDURE ScanInt(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                  VAR nextState: ConvTypes.ScanState);
PROCEDURE FormatInt(str: ARRAY OF CHAR): ConvResults;
PROCEDURE ValueInt(str: ARRAY OF CHAR): INTEGER;
PROCEDURE LengthInt(int: INTEGER): CARDINAL;
PROCEDURE ScanCard(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
PROCEDURE FormatCard(str: ARRAY OF CHAR): ConvResults;
PROCEDURE ValueCard(str: ARRAY OF CHAR): CARDINAL;
PROCEDURE LengthCard(card: CARDINAL): CARDINAL;
PROCEDURE IsWholeConvException(): BOOLEAN;

END WholeConv.
";

pub(super) const WHOLECONV_IMP: &str = "
IMPLEMENTATION MODULE WholeConv;
IMPORT ConvTypes, WholeStr, EXCEPTIONS;

VAR
  excSource: EXCEPTIONS.ExceptionSource;

PROCEDURE ScanIntDigits(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                        VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid
  ELSE
    chClass := ConvTypes.terminator
  END;
  nextState := ScanIntDigits
END ScanIntDigits;

PROCEDURE ScanIntSign(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                      VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanIntDigits
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanIntSign
  END
END ScanIntSign;

PROCEDURE ScanInt(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                  VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh = ' ') OR (inputCh = 11C) THEN
    chClass := ConvTypes.padding;
    nextState := ScanInt
  ELSIF (inputCh = '+') OR (inputCh = '-') THEN
    chClass := ConvTypes.valid;
    nextState := ScanIntSign
  ELSIF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanIntDigits
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanInt
  END
END ScanInt;

PROCEDURE ScanCardDigits(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                         VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid
  ELSE
    chClass := ConvTypes.terminator
  END;
  nextState := ScanCardDigits
END ScanCardDigits;

PROCEDURE ScanCard(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh = ' ') OR (inputCh = 11C) THEN
    chClass := ConvTypes.padding;
    nextState := ScanCard
  ELSIF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanCardDigits
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanCard
  END
END ScanCard;

PROCEDURE FormatInt(str: ARRAY OF CHAR): ConvResults;
  VAR v: INTEGER; res: ConvResults;
BEGIN
  WholeStr.StrToInt(str, v, res);
  RETURN res
END FormatInt;

PROCEDURE ValueInt(str: ARRAY OF CHAR): INTEGER;
  VAR v: INTEGER; res: ConvResults;
BEGIN
  WholeStr.StrToInt(str, v, res);
  IF res # ConvTypes.strAllRight THEN
    EXCEPTIONS.RAISE(excSource, ORD(res), 'WholeConv: invalid INTEGER string');
    RETURN 0
  END;
  RETURN v
END ValueInt;

PROCEDURE LengthInt(int: INTEGER): CARDINAL;
  VAR buf: ARRAY [0..31] OF CHAR;
BEGIN
  WholeStr.IntToStr(int, buf);
  RETURN LENGTH(buf)
END LengthInt;

PROCEDURE FormatCard(str: ARRAY OF CHAR): ConvResults;
  VAR v: CARDINAL; res: ConvResults;
BEGIN
  WholeStr.StrToCard(str, v, res);
  RETURN res
END FormatCard;

PROCEDURE ValueCard(str: ARRAY OF CHAR): CARDINAL;
  VAR v: CARDINAL; res: ConvResults;
BEGIN
  WholeStr.StrToCard(str, v, res);
  IF res # ConvTypes.strAllRight THEN
    EXCEPTIONS.RAISE(excSource, ORD(res), 'WholeConv: invalid CARDINAL string');
    RETURN 0
  END;
  RETURN v
END ValueCard;

PROCEDURE LengthCard(card: CARDINAL): CARDINAL;
  VAR buf: ARRAY [0..31] OF CHAR;
BEGIN
  WholeStr.CardToStr(card, buf);
  RETURN LENGTH(buf)
END LengthCard;

PROCEDURE IsWholeConvException(): BOOLEAN;
BEGIN
  RETURN EXCEPTIONS.IsCurrentSource(excSource)
END IsWholeConvException;

BEGIN
  EXCEPTIONS.AllocateSource(excSource)
END WholeConv.
";

pub(super) const LONGCONV_DEF: &str = "
DEFINITION MODULE LongConv;
IMPORT ConvTypes;

TYPE
  ConvResults = ConvTypes.ConvResults;

PROCEDURE ScanReal(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
PROCEDURE FormatReal(str: ARRAY OF CHAR): ConvResults;
PROCEDURE ValueReal(str: ARRAY OF CHAR): LONGREAL;
PROCEDURE LengthFloatReal(real: LONGREAL; sigFigs: CARDINAL): CARDINAL;
PROCEDURE LengthEngReal(real: LONGREAL; sigFigs: CARDINAL): CARDINAL;
PROCEDURE LengthFixedReal(real: LONGREAL; place: INTEGER): CARDINAL;
PROCEDURE IsRConvException(): BOOLEAN;

END LongConv.
";

pub(super) const LONGCONV_IMP: &str = "
IMPLEMENTATION MODULE LongConv;
IMPORT ConvTypes, LongStr, EXCEPTIONS;

VAR
  excSource: EXCEPTIONS.ExceptionSource;

PROCEDURE ScanExpDigits(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                        VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid
  ELSE
    chClass := ConvTypes.terminator
  END;
  nextState := ScanExpDigits
END ScanExpDigits;

PROCEDURE ScanExpSign(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                      VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanExpDigits
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanExpSign
  END
END ScanExpSign;

PROCEDURE ScanExpMark(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                      VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh = '+') OR (inputCh = '-') THEN
    chClass := ConvTypes.valid;
    nextState := ScanExpSign
  ELSIF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanExpDigits
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanExpMark
  END
END ScanExpMark;

PROCEDURE ScanFracPart(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                       VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanFracPart
  ELSIF (inputCh = 'E') OR (inputCh = 'e') THEN
    chClass := ConvTypes.valid;
    nextState := ScanExpMark
  ELSE
    chClass := ConvTypes.terminator;
    nextState := ScanFracPart
  END
END ScanFracPart;

PROCEDURE ScanIntPart(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                      VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanIntPart
  ELSIF inputCh = '.' THEN
    chClass := ConvTypes.valid;
    nextState := ScanFracPart
  ELSIF (inputCh = 'E') OR (inputCh = 'e') THEN
    chClass := ConvTypes.valid;
    nextState := ScanExpMark
  ELSE
    chClass := ConvTypes.terminator;
    nextState := ScanIntPart
  END
END ScanIntPart;

PROCEDURE ScanSign(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanIntPart
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanSign
  END
END ScanSign;

PROCEDURE ScanReal(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
BEGIN
  IF (inputCh = ' ') OR (inputCh = 11C) THEN
    chClass := ConvTypes.padding;
    nextState := ScanReal
  ELSIF (inputCh = '+') OR (inputCh = '-') THEN
    chClass := ConvTypes.valid;
    nextState := ScanSign
  ELSIF (inputCh >= '0') & (inputCh <= '9') THEN
    chClass := ConvTypes.valid;
    nextState := ScanIntPart
  ELSE
    chClass := ConvTypes.invalid;
    nextState := ScanReal
  END
END ScanReal;

PROCEDURE FormatReal(str: ARRAY OF CHAR): ConvResults;
  VAR v: LONGREAL; res: ConvResults;
BEGIN
  LongStr.StrToReal(str, v, res);
  RETURN res
END FormatReal;

PROCEDURE ValueReal(str: ARRAY OF CHAR): LONGREAL;
  VAR v: LONGREAL; res: ConvResults;
BEGIN
  LongStr.StrToReal(str, v, res);
  IF res # ConvTypes.strAllRight THEN
    EXCEPTIONS.RAISE(excSource, ORD(res), 'LongConv: invalid LONGREAL string');
    RETURN 0.0
  END;
  RETURN v
END ValueReal;

PROCEDURE LengthFloatReal(real: LONGREAL; sigFigs: CARDINAL): CARDINAL;
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  LongStr.RealToFloat(real, sigFigs, buf);
  RETURN LENGTH(buf)
END LengthFloatReal;

PROCEDURE LengthEngReal(real: LONGREAL; sigFigs: CARDINAL): CARDINAL;
  VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  LongStr.RealToEng(real, sigFigs, buf);
  RETURN LENGTH(buf)
END LengthEngReal;

PROCEDURE LengthFixedReal(real: LONGREAL; place: INTEGER): CARDINAL;
  VAR buf: ARRAY [0..511] OF CHAR;
BEGIN
  LongStr.RealToFixed(real, place, buf);
  RETURN LENGTH(buf)
END LengthFixedReal;

PROCEDURE IsRConvException(): BOOLEAN;
BEGIN
  RETURN EXCEPTIONS.IsCurrentSource(excSource)
END IsRConvException;

BEGIN
  EXCEPTIONS.AllocateSource(excSource)
END LongConv.
";

pub(super) const REALCONV_DEF: &str = "
DEFINITION MODULE RealConv;
IMPORT ConvTypes;

TYPE
  ConvResults = ConvTypes.ConvResults;

PROCEDURE ScanReal(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
PROCEDURE FormatReal(str: ARRAY OF CHAR): ConvResults;
PROCEDURE ValueReal(str: ARRAY OF CHAR): REAL;
PROCEDURE LengthFloatReal(real: REAL; sigFigs: CARDINAL): CARDINAL;
PROCEDURE LengthEngReal(real: REAL; sigFigs: CARDINAL): CARDINAL;
PROCEDURE LengthFixedReal(real: REAL; place: INTEGER): CARDINAL;
PROCEDURE IsRConvException(): BOOLEAN;

END RealConv.
";

pub(super) const REALCONV_IMP: &str = "
IMPLEMENTATION MODULE RealConv;
IMPORT ConvTypes, RealStr, LongConv, EXCEPTIONS;

VAR
  excSource: EXCEPTIONS.ExceptionSource;

PROCEDURE ScanReal(inputCh: CHAR; VAR chClass: ConvTypes.ScanClass;
                   VAR nextState: ConvTypes.ScanState);
BEGIN
  LongConv.ScanReal(inputCh, chClass, nextState)
END ScanReal;

PROCEDURE FormatReal(str: ARRAY OF CHAR): ConvResults;
  VAR v: REAL; res: ConvResults;
BEGIN
  RealStr.StrToReal(str, v, res);
  RETURN res
END FormatReal;

PROCEDURE ValueReal(str: ARRAY OF CHAR): REAL;
  VAR v: REAL; res: ConvResults;
BEGIN
  RealStr.StrToReal(str, v, res);
  IF res # ConvTypes.strAllRight THEN
    EXCEPTIONS.RAISE(excSource, ORD(res), 'RealConv: invalid REAL string');
    RETURN 0.0
  END;
  RETURN v
END ValueReal;

PROCEDURE LengthFloatReal(real: REAL; sigFigs: CARDINAL): CARDINAL;
BEGIN
  RETURN LongConv.LengthFloatReal(VAL(LONGREAL, real), sigFigs)
END LengthFloatReal;

PROCEDURE LengthEngReal(real: REAL; sigFigs: CARDINAL): CARDINAL;
BEGIN
  RETURN LongConv.LengthEngReal(VAL(LONGREAL, real), sigFigs)
END LengthEngReal;

PROCEDURE LengthFixedReal(real: REAL; place: INTEGER): CARDINAL;
BEGIN
  RETURN LongConv.LengthFixedReal(VAL(LONGREAL, real), place)
END LengthFixedReal;

PROCEDURE IsRConvException(): BOOLEAN;
BEGIN
  RETURN EXCEPTIONS.IsCurrentSource(excSource)
END IsRConvException;

BEGIN
  EXCEPTIONS.AllocateSource(excSource)
END RealConv.
";
