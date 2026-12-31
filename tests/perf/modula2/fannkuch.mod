IMPLEMENTATION MODULE Kernel;

PROCEDURE bench(n: INTEGER): REAL;
VAR perm, base, count: ARRAY [0..15] OF INTEGER;
    i, r, lo, hi, t, flips, most, sum, sign: INTEGER;
BEGIN
  FOR i := 0 TO n-1 DO base[i] := i END;
  r := n; sum := 0; sign := 1; most := 0;
  LOOP
    WHILE r # 1 DO count[r-1] := r; DEC(r) END;
    FOR i := 0 TO n-1 DO perm[i] := base[i] END;
    flips := 0;
    WHILE perm[0] # 0 DO
      lo := 0; hi := perm[0];
      WHILE lo < hi DO
        t := perm[lo]; perm[lo] := perm[hi]; perm[hi] := t;
        INC(lo); DEC(hi)
      END;
      INC(flips)
    END;
    IF flips > most THEN most := flips END;
    sum := sum + sign*flips;
    sign := -sign;
    LOOP
      IF r = n THEN
        IF most # 38 THEN RETURN -1.0 END;
        RETURN FLOAT(sum)
      END;
      t := base[0];
      FOR i := 0 TO r-1 DO base[i] := base[i+1] END;
      base[r] := t;
      DEC(count[r]);
      IF count[r] > 0 THEN EXIT END;
      INC(r)
    END
  END
END bench;

END Kernel.
