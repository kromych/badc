IMPLEMENTATION MODULE MathUtils;

PROCEDURE Gcd(a, b: INTEGER): INTEGER;
VAR
  t: INTEGER;
BEGIN
  INC(calls);
  a := ABS(a);
  b := ABS(b);
  WHILE b # 0 DO
    t := a MOD b;
    a := b;
    b := t
  END;
  RETURN a
END Gcd;

PROCEDURE IPow(base: INTEGER; exp: CARDINAL): INTEGER;
VAR
  res: INTEGER;
BEGIN
  INC(calls);
  res := 1;
  WHILE exp > 0 DO
    IF ODD(exp) THEN
      res := res * base
    END;
    exp := exp DIV 2;
    IF exp > 0 THEN
      base := base * base
    END
  END;
  RETURN res
END IPow;

BEGIN
  calls := 0
END MathUtils.
