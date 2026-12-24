(* gm2's comma list of field pragmas: the first bytealignment applies and
   unused changes no layout. A field declared unused is not used. *)
MODULE Lists ;

FROM SYSTEM IMPORT ADR, TSIZE ;
FROM lay IMPORT show ;

TYPE
   R1 = RECORD a: CHAR ; b: CHAR <* bytealignment (8), unused *> ; c: CHAR END ;
   R2 = RECORD a: CHAR ; b: CHAR <* unused, bytealignment (8) *> ; c: CHAR END ;
   R3 = RECORD a: CHAR ; b: CHAR <* bytealignment (8), bytealignment (16) *> ; c: CHAR END ;
   R4 = RECORD a: CHAR ; b: CHAR <* bytealignment (16), bytealignment (8) *> ; c: CHAR END ;
   R5 = RECORD a: CHAR ; b: CHAR <* unused, unused *> ; c: CHAR END ;
   R6 = RECORD a: CHAR ; b, d: CHAR <* unused, bytealignment (4), unused *> ; c: CHAR END ;
VAR
   pad1: CHAR ; r1: R1 ;
   pad2: CHAR ; r2: R2 ;
   pad3: CHAR ; r3: R3 ;
   pad4: CHAR ; r4: R4 ;
   pad5: CHAR ; r5: R5 ;
   pad6: CHAR ; r6: R6 ;
BEGIN
   show ("r1.c", ADR (r1), ADR (r1.c), 1, TSIZE (R1)) ;
   show ("r2.c", ADR (r2), ADR (r2.c), 1, TSIZE (R2)) ;
   show ("r3.b", ADR (r3), ADR (r3.b), 8, TSIZE (R3)) ;
   show ("r3.c", ADR (r3), ADR (r3.c), 1, TSIZE (R3)) ;
   show ("r4.b", ADR (r4), ADR (r4.b), 16, TSIZE (R4)) ;
   show ("r4.c", ADR (r4), ADR (r4.c), 1, TSIZE (R4)) ;
   show ("r5.c", ADR (r5), ADR (r5.c), 1, TSIZE (R5)) ;
   show ("r6.c", ADR (r6), ADR (r6.c), 1, TSIZE (R6))
END Lists.
