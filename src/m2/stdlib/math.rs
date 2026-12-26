use alloc::string::String;
use core::fmt::Write;

/// The real-valued GNU math functions with the same names and signatures
/// as the target C library. Only GNU dialects give LONGREAL the target's
/// long double ABI. Strict dialects always use binary64 for LONGREAL.
pub(super) fn c_math_definition(name: &str, gm2: bool) -> Option<String> {
    let (unary, binary) = match name {
        "Builtins" | "cbuiltin" => ("sin cos sqrt fabs log exp log10", "atan2"),
        "libm" => (
            "sin cos tan sqrt asin acos atan exp log floor ceil",
            "atan2 pow",
        ),
        _ => return None,
    };
    let mut src = alloc::format!("DEFINITION MODULE FOR \"C\" {name};\n");
    for (suffix, ty) in [("f", "SHORTREAL"), ("", "REAL"), ("l", "LONGREAL")] {
        if suffix == "l" && !gm2 {
            continue;
        }
        for (functions, args) in [(unary, "x"), (binary, "x, y")] {
            for function in functions.split_whitespace() {
                writeln!(src, "PROCEDURE {function}{suffix}({args}: {ty}): {ty};").unwrap();
            }
        }
    }
    writeln!(src, "END {name}.").unwrap();
    Some(src)
}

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
FROM SYSTEM IMPORT ADR;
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

CONST
  realValueException = 7;
  realDivException = 8;

(* Raise M2EXCEPTION's exception number n, as a failed run-time check does. *)
PROCEDURE Raise(n: CARDINAL; msg: ARRAY OF CHAR): LONGREAL;
BEGIN
  __M2RT.ExcRaise(1, n, ADR(msg[0]), HIGH(msg) + 1);
  RETURN 0.0
END Raise;

PROCEDURE RoundInt64(x: LONGREAL): LONGINT;
  VAR t: LONGINT; r: LONGREAL;
BEGIN
  IF (x >= 4503599627370496.0) OR (x <= -4503599627370496.0) THEN
    RETURN VAL(LONGINT, x)
  END;
  t := VAL(LONGINT, x);
  r := x - VAL(LONGREAL, t);
  IF r >= 0.5 THEN
    INC(t)
  ELSIF r <= -0.5 THEN
    DEC(t)
  END;
  RETURN t
END RoundInt64;

PROCEDURE ScalePow2Loop(x, base: LONGREAL; k: INTEGER): LONGREAL;
  VAR n: INTEGER;
BEGIN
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
END ScalePow2Loop;

PROCEDURE ScalePow2(x: LONGREAL; k: INTEGER): LONGREAL;
BEGIN
  IF k = 0 THEN
    RETURN x
  ELSIF k > 0 THEN
    IF k > 512 THEN
      x := ScalePow2Loop(x, 2.0, 512);
      RETURN ScalePow2Loop(x, 2.0, k - 512)
    END;
    RETURN ScalePow2Loop(x, 2.0, k)
  ELSE
    IF k < -512 THEN
      x := ScalePow2Loop(x, 0.5, 512);
      RETURN ScalePow2Loop(x, 0.5, -k - 512)
    END;
    RETURN ScalePow2Loop(x, 0.5, -k)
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
  IF x # x THEN
    RETURN x
  END;
  IF ((SIZE(LONGREAL) = 8) & (x > 709.782712893384)) OR
     (x > 11356.52340629414394949) THEN
    RETURN Raise(realValueException, 'LongMath.exp: result overflows')
  END;
  IF ((SIZE(LONGREAL) = 8) & (x < -745.133219101941)) OR
     (x < -11433.46274333629787884) THEN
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
  IF x # x THEN
    RETURN x
  END;
  IF x <= 0.0 THEN
    RETURN Raise(realValueException, 'LongMath.ln: argument is not positive')
  END;
  IF x > MAX(LONGREAL) THEN
    RETURN x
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
  IF (x # x) OR (x > 1.0E18) OR (x < -1.0E18) THEN
    RETURN 0.0
  END;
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
  IF (x # x) OR (x > 1.0E18) OR (x < -1.0E18) THEN
    RETURN 0.0
  END;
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
  IF (x # x) OR (x > 1.0) OR (x < -1.0) THEN
    RETURN Raise(realValueException, 'LongMath.arcsin: argument outside -1..1')
  ELSIF x = 1.0 THEN
    RETURN PI_OVER_2
  ELSIF x = -1.0 THEN
    RETURN -PI_OVER_2
  END;
  RETURN arctan(x / sqrt((1.0 - x) * (1.0 + x)))
END arcsin;

PROCEDURE arccos(x: LONGREAL): LONGREAL;
BEGIN
  IF (x # x) OR (x > 1.0) OR (x < -1.0) THEN
    RETURN Raise(realValueException, 'LongMath.arccos: argument outside -1..1')
  ELSIF x = 1.0 THEN
    RETURN 0.0
  ELSIF x = -1.0 THEN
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
    IF exponent < 0.0 THEN
      RETURN Raise(realDivException, 'LongMath.power: zero to a negative power')
    END;
    RETURN 0.0
  END;
  IF base < 0.0 THEN
    IF (exponent >= 4503599627370496.0) OR (exponent <= -4503599627370496.0) THEN
      RETURN exp(exponent * ln(-base))
    END;
    k := RoundInt64(exponent);
    IF VAL(LONGREAL, k) # exponent THEN
      RETURN Raise(realValueException, 'LongMath.power: negative base, fractional exponent')
    END;
    res := exp(exponent * ln(-base));
    IF (k MOD 2) # 0 THEN
      res := -res
    END;
    RETURN res
  END;
  RETURN exp(exponent * ln(base))
END power;

PROCEDURE round(x: LONGREAL): INTEGER;
  VAR t: LONGINT; r: LONGREAL;
BEGIN
  t := VAL(LONGINT, x);
  r := x - VAL(LONGREAL, t);
  IF r >= 0.5 THEN
    INC(t)
  ELSIF r <= -0.5 THEN
    DEC(t)
  END;
  RETURN VAL(INTEGER, t)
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
  RETURN VAL(REAL, __M2RT.Sqrt(VAL(LONGREAL, x)))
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

CONST
  pi = 3.14159265358979323846;
  exp1 = 2.71828182845904523536;

PROCEDURE sqrt(x: REAL): REAL;
PROCEDURE exp(x: REAL): REAL;
PROCEDURE ln(x: REAL): REAL;
PROCEDURE sin(x: REAL): REAL;
PROCEDURE cos(x: REAL): REAL;
PROCEDURE tan(x: REAL): REAL;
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

PROCEDURE tan(x: REAL): REAL;
BEGIN
  RETURN RealMath.tan(x)
END tan;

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

pub(super) const SMATHLIB0_DEF: &str = "
DEFINITION MODULE SMathLib0;

CONST
  pi = 3.14159265358979323846;
  exp1 = 2.71828182845904523536;

PROCEDURE sqrt(x: SHORTREAL): SHORTREAL;
PROCEDURE exp(x: SHORTREAL): SHORTREAL;
PROCEDURE ln(x: SHORTREAL): SHORTREAL;
PROCEDURE sin(x: SHORTREAL): SHORTREAL;
PROCEDURE cos(x: SHORTREAL): SHORTREAL;
PROCEDURE tan(x: SHORTREAL): SHORTREAL;
PROCEDURE arctan(x: SHORTREAL): SHORTREAL;
PROCEDURE entier(x: SHORTREAL): INTEGER;

END SMathLib0.
";

pub(super) const SMATHLIB0_IMP: &str = "
IMPLEMENTATION MODULE SMathLib0;
IMPORT libm;

PROCEDURE sqrt(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.sqrtf(x) END sqrt;

PROCEDURE exp(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.expf(x) END exp;

PROCEDURE ln(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.logf(x) END ln;

PROCEDURE sin(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.sinf(x) END sin;

PROCEDURE cos(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.cosf(x) END cos;

PROCEDURE tan(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.tanf(x) END tan;

PROCEDURE arctan(x: SHORTREAL): SHORTREAL;
BEGIN RETURN libm.atanf(x) END arctan;

PROCEDURE entier(x: SHORTREAL): INTEGER;
BEGIN RETURN VAL(INTEGER, libm.floorf(x)) END entier;

END SMathLib0.
";
