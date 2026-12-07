(* GNU Modula-2's ASM statement adds the operands with the target's own
   instruction, its operands bound as in C's asm statement; ASM is reserved
   under --m2-dialect=gm2-iso. The instruction is chosen by a conditional
   pragma: badc predefines no target symbol for one, so x86-64 is the
   default and -D AARCH64 selects AArch64. *)
MODULE InlineAsm;

FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteCard;

PROCEDURE AddViaAsm(a, b: LONGCARD): LONGCARD;
VAR
  out: LONGCARD;
BEGIN
<* IF AARCH64 THEN *>
  ASM("add %0, %1, %2" : "=r" (out) : "r" (a), "r" (b));
<* ELSE *>
  ASM("addq %2, %0" : "=r" (out) : "0" (a), "r" (b));
<* END *>
  RETURN out
END AddViaAsm;

BEGIN
  WriteString("20 + 22 = ");
  WriteCard(VAL(CARDINAL, AddViaAsm(20, 22)), 1);
  WriteLn
END InlineAsm.
