//! Modules with the interfaces of GNU Modula-2's base library: character
//! streams that can be redirected (`StdIO`), strings (`M2RTS`, `StrLib`, `StrIO`),
//! whole and real number conversions (`NumberIO`, `FpuIO`), files (`FIO`),
//! and the C library (`libc`).

pub(super) const STDIO_DEF: &str = "
DEFINITION MODULE StdIO;

TYPE
  ProcWrite = PROCEDURE (CHAR);
  ProcRead = PROCEDURE (VAR CHAR);

PROCEDURE Read(VAR ch: CHAR);
PROCEDURE Write(ch: CHAR);
PROCEDURE PushOutput(p: ProcWrite);
PROCEDURE PopOutput;
PROCEDURE GetCurrentOutput(): ProcWrite;
PROCEDURE PushInput(p: ProcRead);
PROCEDURE PopInput;
PROCEDURE GetCurrentInput(): ProcRead;

END StdIO.
";

pub(super) const STDIO_IMP: &str = "
IMPLEMENTATION MODULE StdIO;
IMPORT __M2RT, __M2StdIO;

CONST
  MaxDepth = 64;

VAR
  outs: ARRAY [0..MaxDepth] OF ProcWrite;
  ins: ARRAY [0..MaxDepth] OF ProcRead;
  outTop, inTop: CARDINAL;

PROCEDURE ConsoleWrite(ch: CHAR);
BEGIN
  __M2RT.PutChar(VAL(INTEGER, ORD(ch)))
END ConsoleWrite;

(* The end of the input reads as 0C. *)
PROCEDURE ConsoleRead(VAR ch: CHAR);
  VAR c: INTEGER;
BEGIN
  c := __M2StdIO.Get();
  IF c < 0 THEN
    ch := 0C
  ELSE
    ch := CHR(c)
  END
END ConsoleRead;

PROCEDURE Read(VAR ch: CHAR);
BEGIN
  ins[inTop](ch)
END Read;

PROCEDURE Write(ch: CHAR);
BEGIN
  outs[outTop](ch)
END Write;

PROCEDURE PushOutput(p: ProcWrite);
BEGIN
  IF outTop = MaxDepth THEN
    HALT
  END;
  INC(outTop);
  outs[outTop] := p
END PushOutput;

PROCEDURE PopOutput;
BEGIN
  IF outTop > 0 THEN
    DEC(outTop)
  END
END PopOutput;

PROCEDURE GetCurrentOutput(): ProcWrite;
BEGIN
  RETURN outs[outTop]
END GetCurrentOutput;

PROCEDURE PushInput(p: ProcRead);
BEGIN
  IF inTop = MaxDepth THEN
    HALT
  END;
  INC(inTop);
  ins[inTop] := p
END PushInput;

PROCEDURE PopInput;
BEGIN
  IF inTop > 0 THEN
    DEC(inTop)
  END
END PopInput;

PROCEDURE GetCurrentInput(): ProcRead;
BEGIN
  RETURN ins[inTop]
END GetCurrentInput;

BEGIN
  outTop := 0;
  outs[0] := ConsoleWrite;
  inTop := 0;
  ins[0] := ConsoleRead
END StdIO.
";

pub(super) const M2RTS_DEF: &str = "
DEFINITION MODULE M2RTS;

PROCEDURE Length(a: ARRAY OF CHAR): CARDINAL;
PROCEDURE Halt(description, filename, function: ARRAY OF CHAR; line: CARDINAL) <* noreturn *>;

END M2RTS.
";

pub(super) const M2RTS_IMP: &str = "
IMPLEMENTATION MODULE M2RTS;
IMPORT SYSTEM, __M2RT;

PROCEDURE Length(a: ARRAY OF CHAR): CARDINAL;
BEGIN
  RETURN LENGTH(a)
END Length;

PROCEDURE ErrorString(text: ARRAY OF CHAR);
  VAR n, offset: CARDINAL; written: INTEGER;
BEGIN
  n := LENGTH(text);
  offset := 0;
  WHILE offset < n DO
    written := __M2RT.WriteFd(2, SYSTEM.ADR(text[offset]), VAL(LONGCARD, n - offset));
    IF written <= 0 THEN RETURN END;
    INC(offset, VAL(CARDINAL, written))
  END
END ErrorString;

PROCEDURE LineNumber(line: CARDINAL);
  VAR digit: CHAR;
BEGIN
  IF line >= 10 THEN LineNumber(line DIV 10) END;
  digit := CHR(ORD('0') + (line MOD 10));
  IF __M2RT.WriteFd(2, SYSTEM.ADR(digit), 1) # 1 THEN RETURN END
END LineNumber;

PROCEDURE Halt(description, filename, function: ARRAY OF CHAR; line: CARDINAL) <* noreturn *>;
BEGIN
  ErrorString(filename);
  ErrorString(':');
  LineNumber(line);
  ErrorString(':');
  IF LENGTH(function) # 0 THEN
    ErrorString('in ');
    ErrorString(function);
    ErrorString(' has caused ')
  END;
  ErrorString(description);
  ErrorString(12C);
  __M2RT.Exit(1)
END Halt;

END M2RTS.
";

pub(super) const STRLIB_DEF: &str = "
DEFINITION MODULE StrLib;

PROCEDURE StrConCat(a, b: ARRAY OF CHAR; VAR c: ARRAY OF CHAR);
PROCEDURE StrLess(a, b: ARRAY OF CHAR): BOOLEAN;
PROCEDURE StrEqual(a, b: ARRAY OF CHAR): BOOLEAN;
PROCEDURE StrLen(a: ARRAY OF CHAR): CARDINAL;
PROCEDURE StrCopy(src: ARRAY OF CHAR; VAR dest: ARRAY OF CHAR);
PROCEDURE IsSubString(a, b: ARRAY OF CHAR): BOOLEAN;
PROCEDURE StrRemoveWhitePrefix(a: ARRAY OF CHAR; VAR b: ARRAY OF CHAR);

END StrLib.
";

pub(super) const STRLIB_IMP: &str = "
IMPLEMENTATION MODULE StrLib;

PROCEDURE StrLen(a: ARRAY OF CHAR): CARDINAL;
  VAR n: CARDINAL;
BEGIN
  n := 0;
  WHILE (n <= HIGH(a)) AND (a[n] # 0C) DO
    INC(n)
  END;
  RETURN n
END StrLen;

PROCEDURE Put(VAR d: ARRAY OF CHAR; VAR at: CARDINAL; ch: CHAR);
BEGIN
  IF at <= HIGH(d) THEN
    d[at] := ch;
    INC(at)
  END
END Put;

PROCEDURE Terminate(VAR d: ARRAY OF CHAR; at: CARDINAL);
BEGIN
  IF at <= HIGH(d) THEN
    d[at] := 0C
  END
END Terminate;

PROCEDURE StrConCat(a, b: ARRAY OF CHAR; VAR c: ARRAY OF CHAR);
  VAR i, at: CARDINAL;
BEGIN
  at := 0;
  FOR i := 1 TO StrLen(a) DO
    Put(c, at, a[i - 1])
  END;
  FOR i := 1 TO StrLen(b) DO
    Put(c, at, b[i - 1])
  END;
  Terminate(c, at)
END StrConCat;

PROCEDURE StrLess(a, b: ARRAY OF CHAR): BOOLEAN;
  VAR i, na, nb: CARDINAL;
BEGIN
  na := StrLen(a);
  nb := StrLen(b);
  i := 0;
  WHILE (i < na) AND (i < nb) DO
    IF a[i] # b[i] THEN
      RETURN a[i] < b[i]
    END;
    INC(i)
  END;
  RETURN na < nb
END StrLess;

PROCEDURE StrEqual(a, b: ARRAY OF CHAR): BOOLEAN;
  VAR i, n: CARDINAL;
BEGIN
  n := StrLen(a);
  IF n # StrLen(b) THEN
    RETURN FALSE
  END;
  FOR i := 1 TO n DO
    IF a[i - 1] # b[i - 1] THEN
      RETURN FALSE
    END
  END;
  RETURN TRUE
END StrEqual;

PROCEDURE StrCopy(src: ARRAY OF CHAR; VAR dest: ARRAY OF CHAR);
  VAR i, at: CARDINAL;
BEGIN
  at := 0;
  FOR i := 1 TO StrLen(src) DO
    Put(dest, at, src[i - 1])
  END;
  Terminate(dest, at)
END StrCopy;

(* Whether b occurs in a. *)
PROCEDURE IsSubString(a, b: ARRAY OF CHAR): BOOLEAN;
  VAR i, j, na, nb: CARDINAL;
BEGIN
  na := StrLen(a);
  nb := StrLen(b);
  i := 0;
  WHILE i + nb <= na DO
    j := 0;
    WHILE (j < nb) AND (a[i + j] = b[j]) DO
      INC(j)
    END;
    IF j = nb THEN
      RETURN TRUE
    END;
    INC(i)
  END;
  RETURN FALSE
END IsSubString;

PROCEDURE StrRemoveWhitePrefix(a: ARRAY OF CHAR; VAR b: ARRAY OF CHAR);
  VAR i, n, at: CARDINAL;
BEGIN
  n := StrLen(a);
  i := 0;
  WHILE (i < n) AND ((a[i] = ' ') OR (a[i] = 11C)) DO
    INC(i)
  END;
  at := 0;
  WHILE i < n DO
    Put(b, at, a[i]);
    INC(i)
  END;
  Terminate(b, at)
END StrRemoveWhitePrefix;

END StrLib.
";

pub(super) const STRIO_DEF: &str = "
DEFINITION MODULE StrIO;

PROCEDURE WriteLn;
PROCEDURE ReadString(VAR a: ARRAY OF CHAR);
PROCEDURE WriteString(a: ARRAY OF CHAR);

END StrIO.
";

pub(super) const STRIO_IMP: &str = "
IMPLEMENTATION MODULE StrIO;
FROM StdIO IMPORT Read, Write;

PROCEDURE WriteLn;
BEGIN
  Write(12C)
END WriteLn;

(* Reads up to the end of the line or of the input, stores what fits in a
   and drops a carriage return. *)
PROCEDURE ReadString(VAR a: ARRAY OF CHAR);
  VAR
    n: CARDINAL;
    ch: CHAR;
BEGIN
  n := 0;
  LOOP
    Read(ch);
    IF (ch = 0C) OR (ch = 12C) THEN
      EXIT
    END;
    IF (ch # 15C) AND (n <= HIGH(a)) THEN
      a[n] := ch;
      INC(n)
    END
  END;
  IF n <= HIGH(a) THEN
    a[n] := 0C
  END
END ReadString;

PROCEDURE WriteString(a: ARRAY OF CHAR);
  VAR n: CARDINAL;
BEGIN
  n := 0;
  WHILE (n <= HIGH(a)) AND (a[n] # 0C) DO
    Write(a[n]);
    INC(n)
  END
END WriteString;

END StrIO.
";

pub(super) const NUMBERIO_DEF: &str = "
DEFINITION MODULE NumberIO;

PROCEDURE ReadCard(VAR x: CARDINAL);
PROCEDURE WriteCard(x, n: CARDINAL);
PROCEDURE ReadHex(VAR x: CARDINAL);
PROCEDURE WriteHex(x, n: CARDINAL);
PROCEDURE ReadInt(VAR x: INTEGER);
PROCEDURE WriteInt(x: INTEGER; n: CARDINAL);
PROCEDURE CardToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
PROCEDURE StrToCard(a: ARRAY OF CHAR; VAR x: CARDINAL);
PROCEDURE HexToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
PROCEDURE StrToHex(a: ARRAY OF CHAR; VAR x: CARDINAL);
PROCEDURE IntToStr(x: INTEGER; n: CARDINAL; VAR a: ARRAY OF CHAR);
PROCEDURE StrToInt(a: ARRAY OF CHAR; VAR x: INTEGER);
PROCEDURE ReadOct(VAR x: CARDINAL);
PROCEDURE WriteOct(x, n: CARDINAL);
PROCEDURE OctToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
PROCEDURE StrToOct(a: ARRAY OF CHAR; VAR x: CARDINAL);
PROCEDURE ReadBin(VAR x: CARDINAL);
PROCEDURE WriteBin(x, n: CARDINAL);
PROCEDURE BinToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
PROCEDURE StrToBin(a: ARRAY OF CHAR; VAR x: CARDINAL);
PROCEDURE StrToBinInt(a: ARRAY OF CHAR; VAR x: INTEGER);
PROCEDURE StrToHexInt(a: ARRAY OF CHAR; VAR x: INTEGER);
PROCEDURE StrToOctInt(a: ARRAY OF CHAR; VAR x: INTEGER);

END NumberIO.
";

pub(super) const NUMBERIO_IMP: &str = "
IMPLEMENTATION MODULE NumberIO;
FROM StdIO IMPORT Write;
FROM StrIO IMPORT ReadString;
FROM StrLib IMPORT StrLen;

CONST
  MaxDigits = 64;
  MaxLine = 255;

TYPE
  Digits = ARRAY [0..MaxDigits] OF CHAR;

(* The digits of x in base, most significant last; returns their count. *)
PROCEDURE ToDigits(x, base: CARDINAL; VAR d: Digits): CARDINAL;
  VAR n, v: CARDINAL;
BEGIN
  n := 0;
  REPEAT
    v := x MOD base;
    IF v < 10 THEN
      d[n] := CHR(ORD('0') + v)
    ELSE
      d[n] := CHR(ORD('A') + v - 10)
    END;
    INC(n);
    x := x DIV base
  UNTIL x = 0;
  RETURN n
END ToDigits;

(* x in base, preceded by a minus sign when neg, right-aligned in n
   characters filled with pad. *)
PROCEDURE Format(x, base, n: CARDINAL; pad: CHAR; neg: BOOLEAN;
                 VAR a: ARRAY OF CHAR);
  VAR
    d: Digits;
    nd, len, at: CARDINAL;
BEGIN
  nd := ToDigits(x, base, d);
  len := nd;
  IF neg THEN
    INC(len)
  END;
  at := 0;
  WHILE (n > len) AND (at <= HIGH(a)) DO
    a[at] := pad;
    INC(at);
    DEC(n)
  END;
  IF neg AND (at <= HIGH(a)) THEN
    a[at] := '-';
    INC(at)
  END;
  WHILE (nd > 0) AND (at <= HIGH(a)) DO
    DEC(nd);
    a[at] := d[nd];
    INC(at)
  END;
  IF at <= HIGH(a) THEN
    a[at] := 0C
  END
END Format;

PROCEDURE Emit(x, base, n: CARDINAL; pad: CHAR; neg: BOOLEAN);
  VAR
    d: Digits;
    nd, len: CARDINAL;
BEGIN
  nd := ToDigits(x, base, d);
  len := nd;
  IF neg THEN
    INC(len)
  END;
  WHILE n > len DO
    Write(pad);
    DEC(n)
  END;
  IF neg THEN
    Write('-')
  END;
  WHILE nd > 0 DO
    DEC(nd);
    Write(d[nd])
  END
END Emit;

(* The magnitude of x as a CARDINAL, MIN(INTEGER) included. *)
PROCEDURE Magnitude(x: INTEGER): CARDINAL;
BEGIN
  IF x < 0 THEN
    RETURN VAL(CARDINAL, -(x + 1)) + 1
  END;
  RETURN VAL(CARDINAL, x)
END Magnitude;

PROCEDURE Digit(ch: CHAR; base: CARDINAL; VAR v: CARDINAL): BOOLEAN;
BEGIN
  IF (ch >= '0') AND (ch <= '9') THEN
    v := ORD(ch) - ORD('0')
  ELSIF (ch >= 'A') AND (ch <= 'F') THEN
    v := ORD(ch) - ORD('A') + 10
  ELSIF (ch >= 'a') AND (ch <= 'f') THEN
    v := ORD(ch) - ORD('a') + 10
  ELSE
    RETURN FALSE
  END;
  RETURN v < base
END Digit;

(* The number of the first digits of base in a, the characters before them
   skipped; when signed, each minus sign among those negates it. *)
PROCEDURE Scan(VAR a: ARRAY OF CHAR; base: CARDINAL; signed: BOOLEAN;
               VAR neg: BOOLEAN): CARDINAL;
  VAR i, n, v, x: CARDINAL;
BEGIN
  n := StrLen(a);
  i := 0;
  neg := FALSE;
  WHILE (i < n) AND NOT Digit(a[i], base, v) DO
    IF signed AND (a[i] = '-') THEN
      neg := NOT neg
    END;
    INC(i)
  END;
  x := 0;
  WHILE (i < n) AND Digit(a[i], base, v) DO
    x := x * base + v;
    INC(i)
  END;
  RETURN x
END Scan;

PROCEDURE ScanInt(VAR a: ARRAY OF CHAR; base: CARDINAL): INTEGER;
  VAR
    c: CARDINAL;
    neg: BOOLEAN;
BEGIN
  c := Scan(a, base, TRUE, neg);
  IF neg AND (c > 0) THEN
    RETURN -VAL(INTEGER, c - 1) - 1
  END;
  RETURN VAL(INTEGER, c)
END ScanInt;

PROCEDURE CardToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
BEGIN
  Format(x, 10, n, ' ', FALSE, a)
END CardToStr;

PROCEDURE HexToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
BEGIN
  Format(x, 16, n, '0', FALSE, a)
END HexToStr;

PROCEDURE OctToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
BEGIN
  Format(x, 8, n, ' ', FALSE, a)
END OctToStr;

PROCEDURE BinToStr(x, n: CARDINAL; VAR a: ARRAY OF CHAR);
BEGIN
  Format(x, 2, n, ' ', FALSE, a)
END BinToStr;

PROCEDURE IntToStr(x: INTEGER; n: CARDINAL; VAR a: ARRAY OF CHAR);
BEGIN
  Format(Magnitude(x), 10, n, ' ', x < 0, a)
END IntToStr;

PROCEDURE StrToCard(a: ARRAY OF CHAR; VAR x: CARDINAL);
  VAR neg: BOOLEAN;
BEGIN
  x := Scan(a, 10, FALSE, neg)
END StrToCard;

PROCEDURE StrToHex(a: ARRAY OF CHAR; VAR x: CARDINAL);
  VAR neg: BOOLEAN;
BEGIN
  x := Scan(a, 16, FALSE, neg)
END StrToHex;

PROCEDURE StrToOct(a: ARRAY OF CHAR; VAR x: CARDINAL);
  VAR neg: BOOLEAN;
BEGIN
  x := Scan(a, 8, FALSE, neg)
END StrToOct;

PROCEDURE StrToBin(a: ARRAY OF CHAR; VAR x: CARDINAL);
  VAR neg: BOOLEAN;
BEGIN
  x := Scan(a, 2, FALSE, neg)
END StrToBin;

PROCEDURE StrToInt(a: ARRAY OF CHAR; VAR x: INTEGER);
BEGIN
  x := ScanInt(a, 10)
END StrToInt;

PROCEDURE StrToHexInt(a: ARRAY OF CHAR; VAR x: INTEGER);
BEGIN
  x := ScanInt(a, 16)
END StrToHexInt;

PROCEDURE StrToOctInt(a: ARRAY OF CHAR; VAR x: INTEGER);
BEGIN
  x := ScanInt(a, 8)
END StrToOctInt;

PROCEDURE StrToBinInt(a: ARRAY OF CHAR; VAR x: INTEGER);
BEGIN
  x := ScanInt(a, 2)
END StrToBinInt;

PROCEDURE WriteCard(x, n: CARDINAL);
BEGIN
  Emit(x, 10, n, ' ', FALSE)
END WriteCard;

PROCEDURE WriteHex(x, n: CARDINAL);
BEGIN
  Emit(x, 16, n, '0', FALSE)
END WriteHex;

PROCEDURE WriteOct(x, n: CARDINAL);
BEGIN
  Emit(x, 8, n, ' ', FALSE)
END WriteOct;

PROCEDURE WriteBin(x, n: CARDINAL);
BEGIN
  Emit(x, 2, n, ' ', FALSE)
END WriteBin;

PROCEDURE WriteInt(x: INTEGER; n: CARDINAL);
BEGIN
  Emit(Magnitude(x), 10, n, ' ', x < 0)
END WriteInt;

PROCEDURE ReadCard(VAR x: CARDINAL);
  VAR a: ARRAY [0..MaxLine] OF CHAR;
BEGIN
  ReadString(a);
  StrToCard(a, x)
END ReadCard;

PROCEDURE ReadHex(VAR x: CARDINAL);
  VAR a: ARRAY [0..MaxLine] OF CHAR;
BEGIN
  ReadString(a);
  StrToHex(a, x)
END ReadHex;

PROCEDURE ReadOct(VAR x: CARDINAL);
  VAR a: ARRAY [0..MaxLine] OF CHAR;
BEGIN
  ReadString(a);
  StrToOct(a, x)
END ReadOct;

PROCEDURE ReadBin(VAR x: CARDINAL);
  VAR a: ARRAY [0..MaxLine] OF CHAR;
BEGIN
  ReadString(a);
  StrToBin(a, x)
END ReadBin;

PROCEDURE ReadInt(VAR x: INTEGER);
  VAR a: ARRAY [0..MaxLine] OF CHAR;
BEGIN
  ReadString(a);
  StrToInt(a, x)
END ReadInt;

END NumberIO.
";

pub(super) const FPUIO_DEF: &str = "
DEFINITION MODULE FpuIO;

PROCEDURE ReadReal(VAR x: REAL);
PROCEDURE WriteReal(x: REAL; TotalWidth, FractionWidth: CARDINAL);
PROCEDURE StrToReal(a: ARRAY OF CHAR; VAR x: REAL);
PROCEDURE RealToStr(x: REAL; TotalWidth, FractionWidth: CARDINAL;
                    VAR a: ARRAY OF CHAR);
PROCEDURE ReadLongReal(VAR x: LONGREAL);
PROCEDURE WriteLongReal(x: LONGREAL; TotalWidth, FractionWidth: CARDINAL);
PROCEDURE StrToLongReal(a: ARRAY OF CHAR; VAR x: LONGREAL);
PROCEDURE LongRealToStr(x: LONGREAL; TotalWidth, FractionWidth: CARDINAL;
                        VAR a: ARRAY OF CHAR);
PROCEDURE ReadLongInt(VAR x: LONGINT);
PROCEDURE WriteLongInt(x: LONGINT; n: CARDINAL);
PROCEDURE StrToLongInt(a: ARRAY OF CHAR; VAR x: LONGINT);
PROCEDURE LongIntToStr(x: LONGINT; n: CARDINAL; VAR a: ARRAY OF CHAR);

END FpuIO.
";

pub(super) const FPUIO_IMP: &str = "
IMPLEMENTATION MODULE FpuIO;
IMPORT __M2RealConv;
FROM StrIO IMPORT ReadString, WriteString;
FROM StrLib IMPORT StrLen;

CONST
  MaxLine = 511;

TYPE
  Line = ARRAY [0..MaxLine] OF CHAR;

(* s right-aligned in width characters, filled with spaces. *)
PROCEDURE Align(VAR s: Line; width: CARDINAL; VAR a: ARRAY OF CHAR);
  VAR i, n, at: CARDINAL;
BEGIN
  n := StrLen(s);
  at := 0;
  WHILE (width > n) AND (at <= HIGH(a)) DO
    a[at] := ' ';
    INC(at);
    DEC(width)
  END;
  i := 0;
  WHILE (i < n) AND (at <= HIGH(a)) DO
    a[at] := s[i];
    INC(at);
    INC(i)
  END;
  IF at <= HIGH(a) THEN
    a[at] := 0C
  END
END Align;

PROCEDURE LongRealToStr(x: LONGREAL; TotalWidth, FractionWidth: CARDINAL;
                        VAR a: ARRAY OF CHAR);
  VAR s: Line;
BEGIN
  __M2RealConv.FormatFixed(x, VAL(INTEGER, FractionWidth), s);
  Align(s, TotalWidth, a)
END LongRealToStr;

PROCEDURE RealToStr(x: REAL; TotalWidth, FractionWidth: CARDINAL;
                    VAR a: ARRAY OF CHAR);
BEGIN
  LongRealToStr(VAL(LONGREAL, x), TotalWidth, FractionWidth, a)
END RealToStr;

(* The numeral in a without the blanks around it; 0.0 for a string that is
   not one. *)
PROCEDURE StrToLongReal(a: ARRAY OF CHAR; VAR x: LONGREAL);
  VAR
    n, st: CARDINAL;
    v: LONGREAL;
BEGIN
  n := StrLen(a);
  WHILE (n > 0) AND ((a[n - 1] = ' ') OR (a[n - 1] = 11C)) DO
    DEC(n)
  END;
  IF n <= HIGH(a) THEN
    a[n] := 0C
  END;
  __M2RealConv.ParseReal(a, v, st);
  IF (st = 0) OR (st = 2) THEN
    x := v
  ELSE
    x := 0.0
  END
END StrToLongReal;

PROCEDURE StrToReal(a: ARRAY OF CHAR; VAR x: REAL);
  VAR l: LONGREAL;
BEGIN
  StrToLongReal(a, l);
  x := VAL(REAL, l)
END StrToReal;

PROCEDURE LongIntToStr(x: LONGINT; n: CARDINAL; VAR a: ARRAY OF CHAR);
  VAR
    d: Line;
    c: LONGCARD;
    nd, len, at: CARDINAL;
BEGIN
  IF x < 0 THEN
    c := VAL(LONGCARD, -(x + 1)) + 1
  ELSE
    c := VAL(LONGCARD, x)
  END;
  nd := 0;
  REPEAT
    d[nd] := CHR(ORD('0') + VAL(CARDINAL, c MOD 10));
    INC(nd);
    c := c DIV 10
  UNTIL c = 0;
  len := nd;
  IF x < 0 THEN
    INC(len)
  END;
  at := 0;
  WHILE (n > len) AND (at <= HIGH(a)) DO
    a[at] := ' ';
    INC(at);
    DEC(n)
  END;
  IF (x < 0) AND (at <= HIGH(a)) THEN
    a[at] := '-';
    INC(at)
  END;
  WHILE (nd > 0) AND (at <= HIGH(a)) DO
    DEC(nd);
    a[at] := d[nd];
    INC(at)
  END;
  IF at <= HIGH(a) THEN
    a[at] := 0C
  END
END LongIntToStr;

(* The first decimal digits in a, the characters before them skipped and
   each minus sign among those negating it. *)
PROCEDURE StrToLongInt(a: ARRAY OF CHAR; VAR x: LONGINT);
  VAR
    i, n: CARDINAL;
    c: LONGCARD;
    neg: BOOLEAN;
BEGIN
  n := StrLen(a);
  i := 0;
  neg := FALSE;
  WHILE (i < n) AND ((a[i] < '0') OR (a[i] > '9')) DO
    IF a[i] = '-' THEN
      neg := NOT neg
    END;
    INC(i)
  END;
  c := 0;
  WHILE (i < n) AND (a[i] >= '0') AND (a[i] <= '9') DO
    c := c * 10 + VAL(LONGCARD, ORD(a[i]) - ORD('0'));
    INC(i)
  END;
  IF neg AND (c > 0) THEN
    x := -VAL(LONGINT, c - 1) - 1
  ELSE
    x := VAL(LONGINT, c)
  END
END StrToLongInt;

PROCEDURE WriteLongReal(x: LONGREAL; TotalWidth, FractionWidth: CARDINAL);
  VAR a: Line;
BEGIN
  LongRealToStr(x, TotalWidth, FractionWidth, a);
  WriteString(a)
END WriteLongReal;

PROCEDURE WriteReal(x: REAL; TotalWidth, FractionWidth: CARDINAL);
BEGIN
  WriteLongReal(VAL(LONGREAL, x), TotalWidth, FractionWidth)
END WriteReal;

PROCEDURE WriteLongInt(x: LONGINT; n: CARDINAL);
  VAR a: Line;
BEGIN
  LongIntToStr(x, n, a);
  WriteString(a)
END WriteLongInt;

PROCEDURE ReadLongReal(VAR x: LONGREAL);
  VAR a: Line;
BEGIN
  ReadString(a);
  StrToLongReal(a, x)
END ReadLongReal;

PROCEDURE ReadReal(VAR x: REAL);
  VAR a: Line;
BEGIN
  ReadString(a);
  StrToReal(a, x)
END ReadReal;

PROCEDURE ReadLongInt(VAR x: LONGINT);
  VAR a: Line;
BEGIN
  ReadString(a);
  StrToLongInt(a, x)
END ReadLongInt;

END FpuIO.
";

pub(super) const FIO_DEF: &str = "
DEFINITION MODULE FIO;
FROM SYSTEM IMPORT ADDRESS, BYTE;

TYPE
  File = CARDINAL;

VAR
  StdIn, StdOut, StdErr: File;

PROCEDURE IsNoError(f: File): BOOLEAN;
PROCEDURE IsActive(f: File): BOOLEAN;
PROCEDURE Exists(fname: ARRAY OF CHAR): BOOLEAN;
PROCEDURE OpenToRead(fname: ARRAY OF CHAR): File;
PROCEDURE OpenToWrite(fname: ARRAY OF CHAR): File;
PROCEDURE OpenForRandom(fname: ARRAY OF CHAR; towrite, newfile: BOOLEAN): File;
PROCEDURE Close(f: File);
PROCEDURE exists(fname: ADDRESS; flength: CARDINAL): BOOLEAN;
PROCEDURE openToRead(fname: ADDRESS; flength: CARDINAL): File;
PROCEDURE openToWrite(fname: ADDRESS; flength: CARDINAL): File;
PROCEDURE openForRandom(fname: ADDRESS; flength: CARDINAL;
                        towrite, newfile: BOOLEAN): File;
PROCEDURE FlushBuffer(f: File);
PROCEDURE ReadNBytes(f: File; nBytes: CARDINAL; dest: ADDRESS): CARDINAL;
PROCEDURE ReadAny(f: File; VAR a: ARRAY OF BYTE);
PROCEDURE WriteNBytes(f: File; nBytes: CARDINAL; src: ADDRESS): CARDINAL;
PROCEDURE WriteAny(f: File; VAR a: ARRAY OF BYTE);
PROCEDURE WriteChar(f: File; ch: CHAR);
PROCEDURE EOF(f: File): BOOLEAN;
PROCEDURE EOLN(f: File): BOOLEAN;
PROCEDURE WasEOLN(f: File): BOOLEAN;
PROCEDURE ReadChar(f: File): CHAR;
PROCEDURE UnReadChar(f: File; ch: CHAR);
PROCEDURE WriteLine(f: File);
PROCEDURE WriteString(f: File; a: ARRAY OF CHAR);
PROCEDURE ReadString(f: File; VAR a: ARRAY OF CHAR);
PROCEDURE WriteCardinal(f: File; c: CARDINAL);
PROCEDURE ReadCardinal(f: File): CARDINAL;
PROCEDURE GetUnixFileDescriptor(f: File): INTEGER;
PROCEDURE SetPositionFromBeginning(f: File; pos: LONGINT);
PROCEDURE SetPositionFromEnd(f: File; pos: LONGINT);
PROCEDURE FindPosition(f: File): LONGINT;
PROCEDURE GetFileName(f: File; VAR a: ARRAY OF CHAR);
PROCEDURE getFileName(f: File): ADDRESS;
PROCEDURE getFileNameLength(f: File): CARDINAL;
PROCEDURE FlushOutErr;

END FIO.
";

pub(super) const FIO_IMP: &str = "
IMPLEMENTATION MODULE FIO;
FROM SYSTEM IMPORT ADDRESS, BYTE, ADR, CAST;
IMPORT __M2RT, __M2StdIO;

CONST
  MaxFiles = 256;
  NoChar = -1;
  (* The last transfer on a stream: C requires a flush between a write and
     a read, and a seek between a read and a write. *)
  Idle = 0;
  Reading = 1;
  Writing = 2;

TYPE
  CharPtr = POINTER TO CHAR;
  Slot = RECORD
    used, failed, atEof, wasEoln: BOOLEAN;
    console: INTEGER;  (* 0, 1 or 2 for a standard stream, else -1 *)
    fp: ADDRESS;
    last: CARDINAL;
    pending: INTEGER;  (* the character UnReadChar returned, or NoChar *)
    name: ADDRESS;
    nameLen: CARDINAL
  END;

VAR
  slots: ARRAY [0..MaxFiles - 1] OF Slot;

PROCEDURE GetAt(p: ADDRESS; i: CARDINAL): CHAR;
  VAR c: CharPtr;
BEGIN
  c := CAST(CharPtr, CAST(LONGCARD, p) + VAL(LONGCARD, i));
  RETURN c^
END GetAt;

PROCEDURE SetAt(p: ADDRESS; i: CARDINAL; ch: CHAR);
  VAR c: CharPtr;
BEGIN
  c := CAST(CharPtr, CAST(LONGCARD, p) + VAL(LONGCARD, i));
  c^ := ch
END SetAt;

PROCEDURE Length(VAR a: ARRAY OF CHAR): CARDINAL;
  VAR n: CARDINAL;
BEGIN
  n := 0;
  WHILE (n <= HIGH(a)) AND (a[n] # 0C) DO
    INC(n)
  END;
  RETURN n
END Length;

PROCEDURE Valid(f: File): BOOLEAN;
BEGIN
  RETURN (f > 0) AND (f < MaxFiles) AND slots[f].used
END Valid;

PROCEDURE IsNoError(f: File): BOOLEAN;
BEGIN
  RETURN Valid(f) AND NOT slots[f].failed
END IsNoError;

PROCEDURE IsActive(f: File): BOOLEAN;
BEGIN
  RETURN Valid(f)
END IsActive;

(* A slot named by the first flength characters at fname, up to a 0C, or 0
   when every slot is in use. *)
PROCEDURE NewSlot(fname: ADDRESS; flength: CARDINAL): File;
  VAR
    f: File;
    n: CARDINAL;
BEGIN
  f := 1;
  WHILE (f < MaxFiles) AND slots[f].used DO
    INC(f)
  END;
  IF f = MaxFiles THEN
    RETURN 0
  END;
  n := 0;
  WHILE (n < flength) AND (GetAt(fname, n) # 0C) DO
    INC(n)
  END;
  WITH slots[f] DO
    used := TRUE;
    failed := FALSE;
    atEof := FALSE;
    wasEoln := FALSE;
    console := -1;
    fp := NIL;
    last := Idle;
    pending := NoChar;
    name := __M2RT.Malloc(VAL(LONGCARD, n) + 1);
    nameLen := n;
    WHILE n > 0 DO
      DEC(n);
      SetAt(name, n, GetAt(fname, n))
    END;
    SetAt(name, nameLen, 0C)
  END;
  RETURN f
END NewSlot;

PROCEDURE Open(fname: ADDRESS; flength: CARDINAL; m0, m1, m2: CHAR): File;
  VAR
    f: File;
    mode: ARRAY [0..3] OF CHAR;
BEGIN
  f := NewSlot(fname, flength);
  IF f # 0 THEN
    mode[0] := m0;
    mode[1] := m1;
    mode[2] := m2;
    mode[3] := 0C;
    slots[f].fp := __M2RT.FOpen(slots[f].name, ADR(mode));
    slots[f].failed := slots[f].fp = NIL
  END;
  RETURN f
END Open;

PROCEDURE openToRead(fname: ADDRESS; flength: CARDINAL): File;
BEGIN
  RETURN Open(fname, flength, 'r', 'b', 0C)
END openToRead;

PROCEDURE openToWrite(fname: ADDRESS; flength: CARDINAL): File;
BEGIN
  RETURN Open(fname, flength, 'w', 'b', 0C)
END openToWrite;

(* A new file is created empty; an existing one is opened for reading, and
   for writing as well when towrite. *)
PROCEDURE openForRandom(fname: ADDRESS; flength: CARDINAL;
                        towrite, newfile: BOOLEAN): File;
BEGIN
  IF newfile THEN
    RETURN Open(fname, flength, 'w', '+', 'b')
  ELSIF towrite THEN
    RETURN Open(fname, flength, 'r', '+', 'b')
  END;
  RETURN Open(fname, flength, 'r', 'b', 0C)
END openForRandom;

PROCEDURE exists(fname: ADDRESS; flength: CARDINAL): BOOLEAN;
  VAR
    f: File;
    ok: BOOLEAN;
BEGIN
  f := openToRead(fname, flength);
  ok := IsNoError(f);
  Close(f);
  RETURN ok
END exists;

PROCEDURE Exists(fname: ARRAY OF CHAR): BOOLEAN;
BEGIN
  RETURN exists(ADR(fname), Length(fname))
END Exists;

PROCEDURE OpenToRead(fname: ARRAY OF CHAR): File;
BEGIN
  RETURN openToRead(ADR(fname), Length(fname))
END OpenToRead;

PROCEDURE OpenToWrite(fname: ARRAY OF CHAR): File;
BEGIN
  RETURN openToWrite(ADR(fname), Length(fname))
END OpenToWrite;

PROCEDURE OpenForRandom(fname: ARRAY OF CHAR; towrite, newfile: BOOLEAN): File;
BEGIN
  RETURN openForRandom(ADR(fname), Length(fname), towrite, newfile)
END OpenForRandom;

PROCEDURE FlushBuffer(f: File);
BEGIN
  IF Valid(f) THEN
    WITH slots[f] DO
      IF console = 1 THEN
        __M2RT.Flush()
      ELSIF fp # NIL THEN
        __M2RT.FlushStream(fp)
      END
    END
  END
END FlushBuffer;

(* A standard stream is flushed and stays open. *)
PROCEDURE Close(f: File);
  VAR rc: INTEGER;
BEGIN
  IF NOT Valid(f) THEN
    RETURN
  END;
  FlushBuffer(f);
  WITH slots[f] DO
    IF console < 0 THEN
      IF fp # NIL THEN
        rc := __M2RT.FClose(fp)
      END;
      __M2RT.Free(name);
      used := FALSE
    END
  END
END Close;

(* The next byte of f, or -1 at its end. *)
PROCEDURE GetByte(f: File): INTEGER;
  VAR c: INTEGER;
BEGIN
  WITH slots[f] DO
    IF pending # NoChar THEN
      c := pending;
      pending := NoChar;
      RETURN c
    ELSIF console = 0 THEN
      RETURN __M2StdIO.Get()
    ELSIF fp = NIL THEN
      RETURN -1
    END;
    IF last = Writing THEN
      __M2RT.FlushStream(fp)
    END;
    last := Reading;
    RETURN __M2RT.FGetC(fp)
  END
END GetByte;

PROCEDURE PutByte(f: File; c: INTEGER);
  VAR
    rc: INTEGER;
    b: CHAR;
BEGIN
  WITH slots[f] DO
    IF console = 1 THEN
      __M2RT.PutChar(c)
    ELSIF console = 2 THEN
      b := CHR(c);
      IF __M2RT.WriteFd(2, ADR(b), 1) # 1 THEN
        failed := TRUE
      END
    ELSIF fp = NIL THEN
      failed := TRUE
    ELSE
      IF pending # NoChar THEN
        pending := NoChar;
        rc := __M2RT.FSeek(fp, -1, 1)
      ELSIF last = Reading THEN
        rc := __M2RT.FSeek(fp, 0, 1)
      END;
      last := Writing;
      __M2RT.FPutC(c, fp)
    END
  END
END PutByte;

(* 0C, with EOF(f) TRUE, at the end of f. *)
PROCEDURE ReadChar(f: File): CHAR;
  VAR c: INTEGER;
BEGIN
  IF NOT Valid(f) THEN
    RETURN 0C
  END;
  c := GetByte(f);
  WITH slots[f] DO
    IF c < 0 THEN
      atEof := TRUE;
      wasEoln := FALSE;
      RETURN 0C
    END;
    wasEoln := c = 10;
    RETURN CHR(c)
  END
END ReadChar;

(* ch is read again by the next read; the end of f is not unread. *)
PROCEDURE UnReadChar(f: File; ch: CHAR);
BEGIN
  IF Valid(f) AND NOT slots[f].atEof THEN
    slots[f].pending := VAL(INTEGER, ORD(ch))
  END
END UnReadChar;

PROCEDURE EOF(f: File): BOOLEAN;
BEGIN
  RETURN NOT Valid(f) OR slots[f].atEof
END EOF;

(* Whether the next character is a newline; it is not consumed. *)
PROCEDURE EOLN(f: File): BOOLEAN;
  VAR ch: CHAR;
BEGIN
  IF NOT Valid(f) THEN
    RETURN FALSE
  END;
  ch := ReadChar(f);
  IF slots[f].atEof THEN
    RETURN FALSE
  END;
  UnReadChar(f, ch);
  RETURN ch = 12C
END EOLN;

PROCEDURE WasEOLN(f: File): BOOLEAN;
BEGIN
  RETURN Valid(f) AND slots[f].wasEoln
END WasEOLN;

PROCEDURE ReadNBytes(f: File; nBytes: CARDINAL; dest: ADDRESS): CARDINAL;
  VAR
    n: CARDINAL;
    c: INTEGER;
BEGIN
  IF NOT Valid(f) THEN
    RETURN 0
  END;
  n := 0;
  WHILE n < nBytes DO
    c := GetByte(f);
    IF c < 0 THEN
      slots[f].atEof := TRUE;
      RETURN n
    END;
    SetAt(dest, n, CHR(c));
    INC(n)
  END;
  RETURN n
END ReadNBytes;

PROCEDURE WriteNBytes(f: File; nBytes: CARDINAL; src: ADDRESS): CARDINAL;
  VAR n: CARDINAL;
BEGIN
  IF NOT Valid(f) THEN
    RETURN 0
  END;
  FOR n := 1 TO nBytes DO
    PutByte(f, VAL(INTEGER, ORD(GetAt(src, n - 1))))
  END;
  RETURN nBytes
END WriteNBytes;

PROCEDURE ReadAny(f: File; VAR a: ARRAY OF BYTE);
BEGIN
  IF Valid(f) AND (ReadNBytes(f, HIGH(a) + 1, ADR(a)) # HIGH(a) + 1) THEN
    slots[f].failed := TRUE
  END
END ReadAny;

PROCEDURE WriteAny(f: File; VAR a: ARRAY OF BYTE);
  VAR n: CARDINAL;
BEGIN
  n := WriteNBytes(f, HIGH(a) + 1, ADR(a))
END WriteAny;

PROCEDURE WriteChar(f: File; ch: CHAR);
BEGIN
  IF Valid(f) THEN
    PutByte(f, VAL(INTEGER, ORD(ch)))
  END
END WriteChar;

PROCEDURE WriteLine(f: File);
BEGIN
  WriteChar(f, 12C)
END WriteLine;

PROCEDURE WriteString(f: File; a: ARRAY OF CHAR);
  VAR i: CARDINAL;
BEGIN
  i := 0;
  WHILE (i <= HIGH(a)) AND (a[i] # 0C) DO
    WriteChar(f, a[i]);
    INC(i)
  END
END WriteString;

(* Reads up to a newline, the end of f or an error, or until a is full. *)
PROCEDURE ReadString(f: File; VAR a: ARRAY OF CHAR);
  VAR
    i: CARDINAL;
    ch: CHAR;
BEGIN
  i := 0;
  LOOP
    ch := ReadChar(f);
    IF (ch = 12C) OR NOT IsNoError(f) OR EOF(f) THEN
      IF i <= HIGH(a) THEN
        a[i] := 0C
      END;
      EXIT
    END;
    a[i] := ch;
    INC(i);
    IF i > HIGH(a) THEN
      EXIT
    END
  END
END ReadString;

PROCEDURE WriteCardinal(f: File; c: CARDINAL);
  VAR n: CARDINAL;
BEGIN
  n := WriteNBytes(f, SIZE(c), ADR(c))
END WriteCardinal;

PROCEDURE ReadCardinal(f: File): CARDINAL;
  VAR c: CARDINAL;
BEGIN
  c := 0;
  IF Valid(f) AND (ReadNBytes(f, SIZE(c), ADR(c)) # SIZE(c)) THEN
    slots[f].failed := TRUE
  END;
  RETURN c
END ReadCardinal;

PROCEDURE GetUnixFileDescriptor(f: File): INTEGER;
BEGIN
  IF NOT Valid(f) THEN
    RETURN -1
  END;
  WITH slots[f] DO
    IF console >= 0 THEN
      RETURN console
    ELSIF fp = NIL THEN
      RETURN -1
    END;
    RETURN __M2RT.FileNo(fp)
  END
END GetUnixFileDescriptor;

PROCEDURE Seek(f: File; pos: LONGINT; whence: INTEGER);
BEGIN
  IF Valid(f) THEN
    WITH slots[f] DO
      IF (fp = NIL) OR (__M2RT.FSeek(fp, pos, whence) # 0) THEN
        failed := TRUE
      ELSE
        pending := NoChar;
        atEof := FALSE;
        wasEoln := FALSE;
        last := Idle
      END
    END
  END
END Seek;

PROCEDURE SetPositionFromBeginning(f: File; pos: LONGINT);
BEGIN
  Seek(f, pos, 0)
END SetPositionFromBeginning;

PROCEDURE SetPositionFromEnd(f: File; pos: LONGINT);
BEGIN
  Seek(f, pos, 2)
END SetPositionFromEnd;

PROCEDURE FindPosition(f: File): LONGINT;
  VAR p: LONGINT;
BEGIN
  IF NOT Valid(f) OR (slots[f].fp = NIL) THEN
    RETURN 0
  END;
  p := __M2RT.FTell(slots[f].fp);
  IF slots[f].pending # NoChar THEN
    DEC(p)
  END;
  RETURN p
END FindPosition;

PROCEDURE GetFileName(f: File; VAR a: ARRAY OF CHAR);
  VAR i, n: CARDINAL;
BEGIN
  n := getFileNameLength(f);
  i := 0;
  WHILE (i < n) AND (i <= HIGH(a)) DO
    a[i] := GetAt(slots[f].name, i);
    INC(i)
  END;
  IF i <= HIGH(a) THEN
    a[i] := 0C
  END
END GetFileName;

PROCEDURE getFileName(f: File): ADDRESS;
BEGIN
  IF Valid(f) THEN
    RETURN slots[f].name
  END;
  RETURN NIL
END getFileName;

PROCEDURE getFileNameLength(f: File): CARDINAL;
BEGIN
  IF Valid(f) THEN
    RETURN slots[f].nameLen
  END;
  RETURN 0
END getFileNameLength;

PROCEDURE FlushOutErr;
BEGIN
  __M2RT.Flush()
END FlushOutErr;

PROCEDURE Standard(fd: INTEGER; label: ARRAY OF CHAR): File;
  VAR f: File;
BEGIN
  f := NewSlot(ADR(label), Length(label));
  slots[f].console := fd;
  RETURN f
END Standard;

BEGIN
  StdIn := Standard(0, '<stdin>');
  StdOut := Standard(1, '<stdout>');
  StdErr := Standard(2, '<stderr>')
END FIO.
";

pub(super) const LIBC_DEF: &str = "
DEFINITION MODULE FOR \"C\" libc;
FROM SYSTEM IMPORT ADDRESS, CSIZE_T, CSSIZE_T;

TYPE
<* IF TARGET_CPU = \"WASM32\" THEN *>
  CLONG = INTEGER;
<* ELSE *>
  CLONG = LONGINT;
<* END *>
  COFF_T = LONGINT;
  time_t = LONGINT;
  ptrToTM = POINTER TO tm;
  tm = RECORD
    tm_sec, tm_min, tm_hour, tm_mday, tm_mon, tm_year: INTEGER;
    tm_wday, tm_yday, tm_isdst: INTEGER;
    tm_gmtoff: CLONG;
    tm_zone: ADDRESS
  END;
  timeb = RECORD
    time: time_t;
    millitm, timezone, dstflag: SHORTCARD
  END;
  exitP = PROCEDURE (): INTEGER;

PROCEDURE write(d: INTEGER; buf: ADDRESS; nbytes: CSIZE_T): CSSIZE_T;
PROCEDURE read(d: INTEGER; buf: ADDRESS; nbytes: CSIZE_T): CSSIZE_T;
PROCEDURE system(a: ADDRESS): INTEGER;
PROCEDURE abort;
PROCEDURE malloc(size: CSIZE_T): ADDRESS;
PROCEDURE free(ptr: ADDRESS);
PROCEDURE realloc(ptr: ADDRESS; size: CSIZE_T): ADDRESS;
PROCEDURE isatty(fd: INTEGER): INTEGER;
PROCEDURE exit(r: INTEGER);
PROCEDURE getenv(s: ADDRESS): ADDRESS;
PROCEDURE putenv(s: ADDRESS): INTEGER;
PROCEDURE getpid(): INTEGER;
PROCEDURE dup(d: INTEGER): INTEGER;
PROCEDURE close(d: INTEGER): INTEGER;
PROCEDURE open(filename: ADDRESS; oflag: INTEGER; ...): INTEGER;
PROCEDURE creat(filename: ADDRESS; mode: CARDINAL): INTEGER;
PROCEDURE lseek(fd: INTEGER; offset: COFF_T; whence: INTEGER): COFF_T;
PROCEDURE perror(string: ARRAY OF CHAR);
PROCEDURE readv(fd: INTEGER; v: ADDRESS; n: INTEGER): INTEGER;
PROCEDURE writev(fd: INTEGER; v: ADDRESS; n: INTEGER): INTEGER;
PROCEDURE getcwd(buf: ADDRESS; size: CSIZE_T): ADDRESS;
PROCEDURE chown(filename: ADDRESS; uid, gid: INTEGER): INTEGER;
PROCEDURE strlen(a: ADDRESS): CSIZE_T;
PROCEDURE strcpy(dest, src: ADDRESS): ADDRESS;
PROCEDURE strncpy(dest, src: ADDRESS; n: CARDINAL): ADDRESS;
PROCEDURE unlink(file: ADDRESS): INTEGER;
PROCEDURE memcpy(dest, src: ADDRESS; size: CSIZE_T): ADDRESS;
PROCEDURE memset(s: ADDRESS; c: INTEGER; size: CSIZE_T): ADDRESS;
PROCEDURE memmove(dest, src: ADDRESS; size: CSIZE_T): ADDRESS;
PROCEDURE printf(format: ARRAY OF CHAR; ...): INTEGER;
PROCEDURE snprintf(dest: ADDRESS; size: CSIZE_T; format: ARRAY OF CHAR; ...): INTEGER;
PROCEDURE setenv(name: ADDRESS; value: ADDRESS; overwrite: INTEGER): INTEGER;
PROCEDURE srand(seed: INTEGER);
PROCEDURE rand(): INTEGER;
PROCEDURE time(a: ADDRESS): time_t;
PROCEDURE localtime(VAR t: time_t): ADDRESS;
PROCEDURE ftime(VAR t: timeb): INTEGER;
PROCEDURE shutdown(s: INTEGER; how: INTEGER): INTEGER;
PROCEDURE rename(oldpath, newpath: ADDRESS): INTEGER;
PROCEDURE setjmp(env: ADDRESS): INTEGER;
PROCEDURE longjmp(env: ADDRESS; val: INTEGER);
PROCEDURE atexit(proc: exitP): INTEGER;
PROCEDURE ttyname(filedes: INTEGER): ADDRESS;
PROCEDURE sleep(seconds: CARDINAL): CARDINAL;
PROCEDURE execv(pathname: ADDRESS; argv: ADDRESS): INTEGER;

END libc.
";
