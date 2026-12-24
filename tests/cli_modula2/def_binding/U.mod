MODULE U;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;
IMPORT fc;
BEGIN
  WriteString("twice="); WriteInt(fc.fctwice(21), 0);
  WriteString(" count="); WriteInt(fc.fccount, 0); WriteLn
END U.
