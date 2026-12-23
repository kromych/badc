MODULE T;
FROM SYSTEM IMPORT ADR;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;
IMPORT conv;
TYPE R = RECORD e: BOOLEAN; c: ARRAY [0..6] OF CHAR END;
VAR r: R; s: ARRAY [0..3] OF CHAR; x: LONGREAL; i, n: INTEGER;
BEGIN
  s := "2.5"; r.e := TRUE;
  FOR i := 0 TO 6 DO r.c[i] := 'x' END;
  x := conv.strtold(ADR(s), r.e);
  INC(conv.calls, 10);
  n := 0;
  FOR i := 0 TO 6 DO IF r.c[i] # 'x' THEN INC(n) END END;
  WriteString("ORD(e)="); WriteInt(ORD(r.e), 0);
  WriteString(" overwritten bytes="); WriteInt(n, 0);
  WriteString(" result="); WriteInt(TRUNC(x), 0);
  WriteString(" calls="); WriteInt(conv.calls, 0); WriteLn
END T.
