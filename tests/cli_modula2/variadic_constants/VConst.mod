MODULE VConst;
(* Each constant kind in the variadic part of a C call, followed by a
   variable: a constant passed at the wrong width moves the variable. A
   one-character string goes as a string, as in gm2. *)
FROM CP IMPORT printf;
FROM SYSTEM IMPORT ADDRESS;
TYPE
  Color = (red, green, blue);
  Small = SET OF [0..7];
CONST
  Seven = 7;
  B = CHR(66);
  Big = 2147483648;
VAR
  rc, i: INTEGER;
  p: ADDRESS;
BEGIN
  i := 7;
  p := NIL;
  rc := printf("literal %d %d\n", 7, i);
  rc := printf("negative %d %d\n", -7, i);
  rc := printf("expression %d %d\n", 3 + 4, i);
  rc := printf("named %d %d\n", Seven, i);
  rc := printf("min %d %d\n", MIN(INTEGER), i);
  rc := printf("longint %lld %d\n", Big, i);
  rc := printf("negative longint %lld %d\n", -5000000000, i);
  rc := printf("longcard %llu %d\n", 18446744073709551615, i);
  rc := printf("long %ld %ld %d\n", -1, 1, i);
  rc := printf("char %c %c %d\n", CHR(65), B, i);
  rc := printf("enumeration %d %d\n", blue, i);
  rc := printf("boolean %d %d\n", TRUE, i);
  rc := printf("bitset %llu %d\n", BITSET{0, 2}, i);
  rc := printf("small set %llu %d\n", Small{1}, i);
  rc := printf("real %g %d\n", 2.5, i);
  rc := printf("nil %zu %zu %d\n", NIL, p, i);
  rc := printf("past 64 %d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d%d %d %d\n", i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, i, 5, i)
END VConst.
