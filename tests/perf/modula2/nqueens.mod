IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT SHIFT, CAST;

PROCEDURE Place(cols, left, right, full: BITSET): INTEGER;
VAR free, bit: BITSET; total: INTEGER;
BEGIN
  IF cols = full THEN RETURN 1 END;
  total := 0;
  free := full - (cols + left + right);
  WHILE free # {} DO
    bit := free * CAST(BITSET, 0 - CAST(CARDINAL, free));
    free := free - bit;
    INC(total, Place(cols + bit, SHIFT(left + bit, 1), SHIFT(right + bit, -1), full))
  END;
  RETURN total
END Place;

PROCEDURE bench(n: INTEGER): REAL;
VAR i, total: INTEGER; board: BITSET;
BEGIN
  total := 0;
  board := {};
  FOR i := 1 TO n DO
    board := SHIFT(board, 1) + {0};
    INC(total, Place({}, {}, {}, board))
  END;
  RETURN FLOAT(total)
END bench;

END Kernel.
