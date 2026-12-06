(* Sixteen pseudo-random numbers below 100 in an array NEW allocates with
   the bundled Storage, sorted by quicksort: Hoare's partition around the
   middle element. *)
MODULE QSort;

FROM Storage IMPORT ALLOCATE, DEALLOCATE;
FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteInt;

CONST
  N = 16;

TYPE
  Numbers = ARRAY [0 .. N - 1] OF INTEGER;

PROCEDURE Sort(VAR a: ARRAY OF INTEGER; lo, hi: INTEGER);
VAR
  pivot, i, j, t: INTEGER;
BEGIN
  IF lo >= hi THEN
    RETURN
  END;
  pivot := a[(lo + hi) DIV 2];
  i := lo;
  j := hi;
  LOOP
    WHILE a[i] < pivot DO
      INC(i)
    END;
    WHILE a[j] > pivot DO
      DEC(j)
    END;
    IF i >= j THEN
      EXIT
    END;
    t := a[i];
    a[i] := a[j];
    a[j] := t;
    INC(i);
    DEC(j)
  END;
  Sort(a, lo, j);
  Sort(a, j + 1, hi)
END Sort;

VAR
  a: POINTER TO Numbers;
  seed: LONGCARD;
  i: INTEGER;
BEGIN
  NEW(a);
  seed := 2026;
  FOR i := 0 TO N - 1 DO
    seed := (seed * 1103515245 + 12345) MOD 100000000H;
    a^[i] := VAL(INTEGER, seed DIV 65536 MOD 100)
  END;
  Sort(a^, 0, N - 1);
  FOR i := 0 TO N - 1 DO
    IF i > 0 THEN
      WriteString(" ")
    END;
    WriteInt(a^[i], 1)
  END;
  WriteLn;
  DISPOSE(a)
END QSort.
