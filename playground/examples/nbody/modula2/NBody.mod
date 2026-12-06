(* N-body: the Sun and the four outer planets in heliocentric units (AU,
   years, solar masses scaled by 4*pi^2), advanced by a symplectic Euler
   step of dt = 0.01 once the Sun's velocity cancels the system's momentum.
   The total energy is printed before and after; the integrator keeps it
   to the decimals shown. *)
MODULE NBody;

FROM LongMath IMPORT sqrt;
FROM SLongIO IMPORT WriteFixed;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;

CONST
  Steps = 20000;
  NBodies = 5;
  Pi = 3.141592653589793;
  SolarMass = 4.0 * Pi * Pi;
  DaysPerYear = 365.24;

TYPE
  Body = RECORD
    x, y, z, vx, vy, vz, mass: LONGREAL
  END;

VAR
  bodies: ARRAY [0 .. NBodies - 1] OF Body;
  s: INTEGER;

PROCEDURE Set(i: INTEGER; x, y, z, vx, vy, vz, mass: LONGREAL);
BEGIN
  bodies[i].x := x;
  bodies[i].y := y;
  bodies[i].z := z;
  bodies[i].vx := vx * DaysPerYear;
  bodies[i].vy := vy * DaysPerYear;
  bodies[i].vz := vz * DaysPerYear;
  bodies[i].mass := mass * SolarMass
END Set;

PROCEDURE OffsetMomentum;
VAR
  px, py, pz: LONGREAL;
  i: INTEGER;
BEGIN
  px := 0.0;
  py := 0.0;
  pz := 0.0;
  FOR i := 0 TO NBodies - 1 DO
    px := px + bodies[i].vx * bodies[i].mass;
    py := py + bodies[i].vy * bodies[i].mass;
    pz := pz + bodies[i].vz * bodies[i].mass
  END;
  bodies[0].vx := -px / SolarMass;
  bodies[0].vy := -py / SolarMass;
  bodies[0].vz := -pz / SolarMass
END OffsetMomentum;

PROCEDURE Energy(): LONGREAL;
VAR
  e, dx, dy, dz: LONGREAL;
  i, j: INTEGER;
BEGIN
  e := 0.0;
  FOR i := 0 TO NBodies - 1 DO
    WITH bodies[i] DO
      e := e + 0.5 * mass * (vx * vx + vy * vy + vz * vz);
      FOR j := i + 1 TO NBodies - 1 DO
        dx := x - bodies[j].x;
        dy := y - bodies[j].y;
        dz := z - bodies[j].z;
        e := e - mass * bodies[j].mass / sqrt(dx * dx + dy * dy + dz * dz)
      END
    END
  END;
  RETURN e
END Energy;

PROCEDURE Advance(dt: LONGREAL);
VAR
  dx, dy, dz, d2, mag, mi, mj: LONGREAL;
  i, j: INTEGER;
BEGIN
  FOR i := 0 TO NBodies - 1 DO
    FOR j := i + 1 TO NBodies - 1 DO
      dx := bodies[i].x - bodies[j].x;
      dy := bodies[i].y - bodies[j].y;
      dz := bodies[i].z - bodies[j].z;
      d2 := dx * dx + dy * dy + dz * dz;
      mag := dt / (d2 * sqrt(d2));
      mi := bodies[i].mass * mag;
      mj := bodies[j].mass * mag;
      bodies[i].vx := bodies[i].vx - dx * mj;
      bodies[i].vy := bodies[i].vy - dy * mj;
      bodies[i].vz := bodies[i].vz - dz * mj;
      bodies[j].vx := bodies[j].vx + dx * mi;
      bodies[j].vy := bodies[j].vy + dy * mi;
      bodies[j].vz := bodies[j].vz + dz * mi
    END
  END;
  FOR i := 0 TO NBodies - 1 DO
    WITH bodies[i] DO
      x := x + dt * vx;
      y := y + dt * vy;
      z := z + dt * vz
    END
  END
END Advance;

BEGIN
  Set(0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
  Set(1, 4.84143144246472090E+00, -1.16032004402742839E+00, -1.03622044471123109E-01,
      1.66007664274403694E-03, 7.69901118419740425E-03, -6.90460016972063023E-05,
      9.54791938424326609E-04);
  Set(2, 8.34336671824457987E+00, 4.12479856412430479E+00, -4.03523417114321381E-01,
      -2.76742510726862411E-03, 4.99852801234917238E-03, 2.30417297573763929E-05,
      2.85885980666130812E-04);
  Set(3, 1.28943695621391310E+01, -1.51111514016986312E+01, -2.23307578892655734E-01,
      2.96460137564761618E-03, 2.37847173959480950E-03, -2.96589568540237556E-05,
      4.36624404335156298E-05);
  Set(4, 1.53796971148509165E+01, -2.59193146099879641E+01, 1.79258772950371181E-01,
      2.68067772490389322E-03, 1.62824170038242295E-03, -9.51592254519715870E-05,
      5.15138902046611451E-05);
  OffsetMomentum;
  WriteString("energy before: ");
  WriteFixed(Energy(), 9, 0);
  WriteLn;
  FOR s := 1 TO Steps DO
    Advance(0.01)
  END;
  WriteString("energy after ");
  WriteInt(Steps, 1);
  WriteString(" steps: ");
  WriteFixed(Energy(), 9, 0);
  WriteLn
END NBody.
