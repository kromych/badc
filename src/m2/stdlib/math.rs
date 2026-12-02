pub(super) const LONGMATH_DEF: &str = "
DEFINITION MODULE LongMath;

CONST
  pi = 3.14159265358979323846;
  exp1 = 2.71828182845904523536;

PROCEDURE sqrt(x: LONGREAL): LONGREAL;
PROCEDURE exp(x: LONGREAL): LONGREAL;
PROCEDURE ln(x: LONGREAL): LONGREAL;
PROCEDURE sin(x: LONGREAL): LONGREAL;
PROCEDURE cos(x: LONGREAL): LONGREAL;
PROCEDURE tan(x: LONGREAL): LONGREAL;
PROCEDURE arcsin(x: LONGREAL): LONGREAL;
PROCEDURE arccos(x: LONGREAL): LONGREAL;
PROCEDURE arctan(x: LONGREAL): LONGREAL;
PROCEDURE power(base, exponent: LONGREAL): LONGREAL;
PROCEDURE round(x: LONGREAL): INTEGER;

END LongMath.
";

pub(super) const LONGMATH_IMP: &str = "
IMPLEMENTATION MODULE LongMath;
IMPORT __M2RT;

CONST
  LN2_HI = 0.693147180369123816490;
  LN2_LO = 1.90821492927058770002E-10;
  INV_LN2 = 1.44269504088896340736;
  PIO2_HI = 1.57079632673412561417;
  PIO2_LO = 6.07710050650619224932E-11;
  PIO2_LO2 = 2.02226624879595063154E-21;
  INV_PIO2 = 0.636619772367581343076;
  SQRT2 = 1.41421356237309504880;
  SQRT_HALF = 0.707106781186547524401;
  SQRT3 = 1.73205080756887729353;
  TAN_PI12 = 0.267949192431122706473;
  PI_OVER_6 = 0.523598775598298873077;
  PI_OVER_2 = 1.57079632679489661923;

PROCEDURE RoundInt64(x: LONGREAL): LONGINT;
BEGIN
  IF x >= 0.0 THEN
    RETURN VAL(LONGINT, x + 0.5)
  ELSE
    RETURN -VAL(LONGINT, (-x) + 0.5)
  END
END RoundInt64;

PROCEDURE ScalePow2Pos(x: LONGREAL; k: INTEGER): LONGREAL;
  VAR base: LONGREAL; n: INTEGER;
BEGIN
  base := 2.0;
  n := k;
  WHILE n > 0 DO
    IF (n MOD 2) # 0 THEN
      x := x * base
    END;
    n := n DIV 2;
    IF n > 0 THEN
      base := base * base
    END
  END;
  RETURN x
END ScalePow2Pos;

PROCEDURE ScalePow2Neg(x: LONGREAL; k: INTEGER): LONGREAL;
  VAR base: LONGREAL; n: INTEGER;
BEGIN
  base := 0.5;
  n := k;
  WHILE n > 0 DO
    IF (n MOD 2) # 0 THEN
      x := x * base
    END;
    n := n DIV 2;
    IF n > 0 THEN
      base := base * base
    END
  END;
  RETURN x
END ScalePow2Neg;

PROCEDURE ScalePow2(x: LONGREAL; k: INTEGER): LONGREAL;
BEGIN
  IF k = 0 THEN
    RETURN x
  ELSIF k > 0 THEN
    IF k > 512 THEN
      x := ScalePow2Pos(x, 512);
      RETURN ScalePow2Pos(x, k - 512)
    END;
    RETURN ScalePow2Pos(x, k)
  ELSE
    IF k < -512 THEN
      x := ScalePow2Neg(x, 512);
      RETURN ScalePow2Neg(x, -k - 512)
    END;
    RETURN ScalePow2Neg(x, -k)
  END
END ScalePow2;

PROCEDURE sqrt(x: LONGREAL): LONGREAL;
BEGIN
  RETURN __M2RT.Sqrt(x)
END sqrt;

PROCEDURE exp(x: LONGREAL): LONGREAL;
  VAR
    k: INTEGER;
    r, poly, term: LONGREAL;
    i: INTEGER;
BEGIN
  IF x > 709.782712893384 THEN
    RETURN 1.0E308 * 1.0E308
  END;
  IF x < -745.133219101941 THEN
    RETURN 0.0
  END;
  k := VAL(INTEGER, RoundInt64(x * INV_LN2));
  r := (x - VAL(LONGREAL, k) * LN2_HI) - VAL(LONGREAL, k) * LN2_LO;
  poly := 1.0;
  term := 1.0;
  FOR i := 1 TO 14 DO
    term := term * r / VAL(LONGREAL, i);
    poly := poly + term
  END;
  RETURN ScalePow2(poly, k)
END exp;

PROCEDURE ln(x: LONGREAL): LONGREAL;
  VAR
    k: INTEGER;
    m, t, t2, p, sum: LONGREAL;
    i: INTEGER;
BEGIN
  IF x <= 0.0 THEN
    RETURN -1.0E308 * 1.0E308
  END;
  k := 0;
  m := x;
  WHILE m >= 4294967296.0 DO
    m := m * 2.3283064365386962890625E-10;
    INC(k, 32)
  END;
  WHILE m >= 256.0 DO
    m := m * 0.00390625;
    INC(k, 8)
  END;
  WHILE m > SQRT2 DO
    m := m * 0.5;
    INC(k)
  END;
  WHILE m < 2.3283064365386962890625E-10 DO
    m := m * 4294967296.0;
    DEC(k, 32)
  END;
  WHILE m < 0.00390625 DO
    m := m * 256.0;
    DEC(k, 8)
  END;
  WHILE m < SQRT_HALF DO
    m := m * 2.0;
    DEC(k)
  END;
  t := (m - 1.0) / (m + 1.0);
  t2 := t * t;
  p := t;
  sum := t;
  FOR i := 1 TO 11 DO
    p := p * t2;
    sum := sum + p / VAL(LONGREAL, 2 * i + 1)
  END;
  RETURN VAL(LONGREAL, k) * LN2_HI + (2.0 * sum + VAL(LONGREAL, k) * LN2_LO)
END ln;

PROCEDURE SinPoly(r: LONGREAL): LONGREAL;
  VAR r2, term, sum: LONGREAL; i: INTEGER;
BEGIN
  r2 := r * r;
  term := r;
  sum := r;
  FOR i := 1 TO 9 DO
    term := -term * r2 / VAL(LONGREAL, (2 * i) * (2 * i + 1));
    sum := sum + term
  END;
  RETURN sum
END SinPoly;

PROCEDURE CosPoly(r: LONGREAL): LONGREAL;
  VAR r2, term, sum: LONGREAL; i: INTEGER;
BEGIN
  r2 := r * r;
  term := 1.0;
  sum := 1.0;
  FOR i := 1 TO 9 DO
    term := -term * r2 / VAL(LONGREAL, (2 * i - 1) * (2 * i));
    sum := sum + term
  END;
  RETURN sum
END CosPoly;

PROCEDURE sin(x: LONGREAL): LONGREAL;
  VAR
    q: LONGINT;
    qf, r: LONGREAL;
    quad: INTEGER;
BEGIN
  q := RoundInt64(x * INV_PIO2);
  qf := VAL(LONGREAL, q);
  r := ((x - qf * PIO2_HI) - qf * PIO2_LO) - qf * PIO2_LO2;
  quad := VAL(INTEGER, q MOD 4);
  CASE quad OF
    0: RETURN SinPoly(r)
  | 1: RETURN CosPoly(r)
  | 2: RETURN -SinPoly(r)
  ELSE
    RETURN -CosPoly(r)
  END
END sin;

PROCEDURE cos(x: LONGREAL): LONGREAL;
  VAR
    q: LONGINT;
    qf, r: LONGREAL;
    quad: INTEGER;
BEGIN
  q := RoundInt64(x * INV_PIO2);
  qf := VAL(LONGREAL, q);
  r := ((x - qf * PIO2_HI) - qf * PIO2_LO) - qf * PIO2_LO2;
  quad := VAL(INTEGER, q MOD 4);
  CASE quad OF
    0: RETURN CosPoly(r)
  | 1: RETURN -SinPoly(r)
  | 2: RETURN -CosPoly(r)
  ELSE
    RETURN SinPoly(r)
  END
END cos;

PROCEDURE tan(x: LONGREAL): LONGREAL;
BEGIN
  RETURN sin(x) / cos(x)
END tan;

PROCEDURE arctan(x: LONGREAL): LONGREAL;
  VAR
    neg, inv, shifted: BOOLEAN;
    u, u2, p, sum, res: LONGREAL;
    i: INTEGER;
BEGIN
  neg := x < 0.0;
  IF neg THEN x := -x END;
  inv := FALSE;
  IF x > 1.0 THEN
    x := 1.0 / x;
    inv := TRUE
  END;
  shifted := FALSE;
  IF x > TAN_PI12 THEN
    u := (x * SQRT3 - 1.0) / (x + SQRT3);
    shifted := TRUE
  ELSE
    u := x
  END;
  u2 := u * u;
  p := u;
  sum := u;
  FOR i := 1 TO 15 DO
    p := -p * u2;
    sum := sum + p / VAL(LONGREAL, 2 * i + 1)
  END;
  res := sum;
  IF shifted THEN
    res := res + PI_OVER_6
  END;
  IF inv THEN
    res := PI_OVER_2 - res
  END;
  IF neg THEN
    res := -res
  END;
  RETURN res
END arctan;

PROCEDURE arcsin(x: LONGREAL): LONGREAL;
BEGIN
  IF x >= 1.0 THEN
    RETURN PI_OVER_2
  ELSIF x <= -1.0 THEN
    RETURN -PI_OVER_2
  END;
  RETURN arctan(x / sqrt(1.0 - x * x))
END arcsin;

PROCEDURE arccos(x: LONGREAL): LONGREAL;
BEGIN
  IF x >= 1.0 THEN
    RETURN 0.0
  ELSIF x <= -1.0 THEN
    RETURN pi
  ELSIF x > 0.5 THEN
    RETURN 2.0 * arctan(sqrt((1.0 - x) / (1.0 + x)))
  END;
  RETURN PI_OVER_2 - arcsin(x)
END arccos;

PROCEDURE power(base, exponent: LONGREAL): LONGREAL;
  VAR
    k: LONGINT;
    res: LONGREAL;
BEGIN
  IF exponent = 0.0 THEN
    RETURN 1.0
  END;
  IF base = 0.0 THEN
    RETURN 0.0
  END;
  IF base < 0.0 THEN
    k := RoundInt64(exponent);
    res := exp(exponent * ln(-base));
    IF (k MOD 2) # 0 THEN
      res := -res
    END;
    RETURN res
  END;
  RETURN exp(exponent * ln(base))
END power;

PROCEDURE round(x: LONGREAL): INTEGER;
BEGIN
  IF x >= 0.0 THEN
    RETURN VAL(INTEGER, x + 0.5)
  ELSE
    RETURN -VAL(INTEGER, (-x) + 0.5)
  END
END round;

END LongMath.
";

pub(super) const REALMATH_DEF: &str = "
DEFINITION MODULE RealMath;

CONST
  pi = 3.14159265358979323846;
  exp1 = 2.71828182845904523536;

PROCEDURE sqrt(x: REAL): REAL;
PROCEDURE exp(x: REAL): REAL;
PROCEDURE ln(x: REAL): REAL;
PROCEDURE sin(x: REAL): REAL;
PROCEDURE cos(x: REAL): REAL;
PROCEDURE tan(x: REAL): REAL;
PROCEDURE arcsin(x: REAL): REAL;
PROCEDURE arccos(x: REAL): REAL;
PROCEDURE arctan(x: REAL): REAL;
PROCEDURE power(base, exponent: REAL): REAL;
PROCEDURE round(x: REAL): INTEGER;

END RealMath.
";

pub(super) const REALMATH_IMP: &str = "
IMPLEMENTATION MODULE RealMath;
IMPORT LongMath, __M2RT;

PROCEDURE sqrt(x: REAL): REAL;
BEGIN
  RETURN __M2RT.SqrtF32(x)
END sqrt;

PROCEDURE exp(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.exp(VAL(LONGREAL, x)))
END exp;

PROCEDURE ln(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.ln(VAL(LONGREAL, x)))
END ln;

PROCEDURE sin(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.sin(VAL(LONGREAL, x)))
END sin;

PROCEDURE cos(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.cos(VAL(LONGREAL, x)))
END cos;

PROCEDURE tan(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.tan(VAL(LONGREAL, x)))
END tan;

PROCEDURE arcsin(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.arcsin(VAL(LONGREAL, x)))
END arcsin;

PROCEDURE arccos(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.arccos(VAL(LONGREAL, x)))
END arccos;

PROCEDURE arctan(x: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.arctan(VAL(LONGREAL, x)))
END arctan;

PROCEDURE power(base, exponent: REAL): REAL;
BEGIN
  RETURN VAL(REAL, LongMath.power(VAL(LONGREAL, base), VAL(LONGREAL, exponent)))
END power;

PROCEDURE round(x: REAL): INTEGER;
BEGIN
  RETURN LongMath.round(VAL(LONGREAL, x))
END round;

END RealMath.
";

pub(super) const MATHLIB0_DEF: &str = "
DEFINITION MODULE MathLib0;

PROCEDURE sqrt(x: REAL): REAL;
PROCEDURE exp(x: REAL): REAL;
PROCEDURE ln(x: REAL): REAL;
PROCEDURE sin(x: REAL): REAL;
PROCEDURE cos(x: REAL): REAL;
PROCEDURE arctan(x: REAL): REAL;
PROCEDURE real(x: INTEGER): REAL;
PROCEDURE entier(x: REAL): INTEGER;

END MathLib0.
";

pub(super) const MATHLIB0_IMP: &str = "
IMPLEMENTATION MODULE MathLib0;
IMPORT RealMath;

PROCEDURE sqrt(x: REAL): REAL;
BEGIN
  RETURN RealMath.sqrt(x)
END sqrt;

PROCEDURE exp(x: REAL): REAL;
BEGIN
  RETURN RealMath.exp(x)
END exp;

PROCEDURE ln(x: REAL): REAL;
BEGIN
  RETURN RealMath.ln(x)
END ln;

PROCEDURE sin(x: REAL): REAL;
BEGIN
  RETURN RealMath.sin(x)
END sin;

PROCEDURE cos(x: REAL): REAL;
BEGIN
  RETURN RealMath.cos(x)
END cos;

PROCEDURE arctan(x: REAL): REAL;
BEGIN
  RETURN RealMath.arctan(x)
END arctan;

PROCEDURE real(x: INTEGER): REAL;
BEGIN
  RETURN VAL(REAL, x)
END real;

PROCEDURE entier(x: REAL): INTEGER;
  VAR t: INTEGER;
BEGIN
  t := VAL(INTEGER, x);
  IF (x < 0.0) & (VAL(REAL, t) > x) THEN
    DEC(t)
  END;
  RETURN t
END entier;

END MathLib0.
";
