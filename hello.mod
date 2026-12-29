MODULE hello;

FROM InOut IMPORT WriteString, WriteInt, WriteLn;

VAR
  i: INTEGER;

BEGIN
  i := 123;
  WriteString("Hello, ");
  WriteInt(i, 1);
  WriteLn;
END hello.
