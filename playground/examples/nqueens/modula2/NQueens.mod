(* N-queens: the placements of n queens on an n x n board with no two in a
   column or on a diagonal, counted by backtracking one row at a time. The
   taken columns and both diagonal directions are bit sets; the diagonals
   move one element per row, and a row's free squares are what their union
   leaves of the board. *)
MODULE NQueens;

FROM SYSTEM IMPORT SHIFT;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;

CONST
  MaxN = 10;

PROCEDURE Place(cols, left, right, full: BITSET; n: INTEGER): INTEGER;
VAR
  free: BITSET;
  i, count: INTEGER;
BEGIN
  IF cols = full THEN
    RETURN 1
  END;
  count := 0;
  free := full - (cols + left + right);
  FOR i := 0 TO n - 1 DO
    IF i IN free THEN
      INC(count, Place(cols + {i}, SHIFT(left + {i}, 1), SHIFT(right + {i}, -1), full, n))
    END
  END;
  RETURN count
END Place;

VAR
  n, count, total: INTEGER;
BEGIN
  total := 0;
  FOR n := 1 TO MaxN DO
    count := Place({}, {}, {}, {0 .. n - 1}, n);
    WriteInt(n, 2);
    WriteString(" queens: ");
    WriteInt(count, 1);
    WriteLn;
    INC(total, count)
  END;
  WriteString("total: ");
  WriteInt(total, 1);
  WriteLn
END NQueens.
