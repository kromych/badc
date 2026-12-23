MODULE Count;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;
IMPORT conv, Bump;
BEGIN
  conv.calls := 5;
  Bump.Twice;
  WriteString("calls="); WriteInt(conv.calls, 0); WriteLn
END Count.
