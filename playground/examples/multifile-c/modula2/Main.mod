(* A program module importing a library module: MathUtils.def declares
   the procedures and the call counter, MathUtils.mod implements them. *)
MODULE Main;

FROM MathUtils IMPORT Gcd, IPow, calls;
FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteInt;

BEGIN
  WriteString("gcd(84, 30)   = ");
  WriteInt(Gcd(84, 30), 1);
  WriteLn;
  WriteString("pow(2, 16)    = ");
  WriteInt(IPow(2, 16), 1);
  WriteLn;
  WriteString("calls so far  = ");
  WriteInt(calls, 1);
  WriteLn
END Main.
