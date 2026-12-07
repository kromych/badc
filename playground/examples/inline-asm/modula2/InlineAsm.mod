(* GNU Modula-2's ASM statement adds the operands with the target's own
   instruction, its operands bound as in C's asm statement; ASM is reserved
   under --m2-dialect=gm2-iso. The conditional pragmas choose the
   instruction from TARGET_CPU, the equation XDS sets for the target. *)
MODULE InlineAsm;

FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteCard;

PROCEDURE AddViaAsm(a, b: LONGCARD): LONGCARD;
VAR
  out: LONGCARD;
BEGIN
<* IF TARGET_CPU = "X86_64" THEN *>
  ASM("addq %2, %0" : "=r" (out) : "0" (a), "r" (b));
<* ELSIF TARGET_CPU = "AARCH64" THEN *>
  ASM("add %0, %1, %2" : "=r" (out) : "r" (a), "r" (b));
<* ELSE *>
  out := a + b;
<* END *>
  RETURN out
END AddViaAsm;

BEGIN
  WriteString("20 + 22 = ");
  WriteCard(VAL(CARDINAL, AddViaAsm(20, 22)), 1);
  WriteLn
END InlineAsm.
