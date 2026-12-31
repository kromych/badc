IMPLEMENTATION MODULE Kernel;

FROM MathC IMPORT sqrt;

CONST Pi = 3.141592653589793;
      Sun = 4.0 * Pi * Pi;
      Year = 365.24;
TYPE Body = RECORD x, y, z, vx, vy, vz, mass: REAL END;
VAR b: ARRAY [0..4] OF Body;

PROCEDURE Set(i: INTEGER; x, y, z, vx, vy, vz, mass: REAL);
BEGIN
  b[i].x := x; b[i].y := y; b[i].z := z;
  b[i].vx := vx*Year; b[i].vy := vy*Year; b[i].vz := vz*Year;
  b[i].mass := mass*Sun
END Set;

PROCEDURE Init;
VAR i: INTEGER; px, py, pz: REAL;
BEGIN
  Set(0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
  Set(1, 4.84143144246472090, -1.16032004402742839, -1.03622044471123109E-1,
      1.66007664274403694E-3, 7.69901118419740425E-3, -6.90460016972063023E-5, 9.54791938424326609E-4);
  Set(2, 8.34336671824457987, 4.12479856412430479, -4.03523417114321381E-1,
      -2.76742510726862411E-3, 4.99852801234917238E-3, 2.30417297573763929E-5, 2.85885980666130812E-4);
  Set(3, 1.28943695621391310E1, -1.51111514016986312E1, -2.23307578892655734E-1,
      2.96460137564761618E-3, 2.37847173959480950E-3, -2.96589568540237556E-5, 4.36624404335156298E-5);
  Set(4, 1.53796971148509165E1, -2.59193146099879641E1, 1.79258772950371181E-1,
      2.68067772490389322E-3, 1.62824170038242295E-3, -9.51592254519715870E-5, 5.15138902046611451E-5);
  px := 0.0; py := 0.0; pz := 0.0;
  FOR i := 0 TO 4 DO
    px := px + b[i].vx*b[i].mass;
    py := py + b[i].vy*b[i].mass;
    pz := pz + b[i].vz*b[i].mass
  END;
  b[0].vx := -px/Sun;
  b[0].vy := -py/Sun;
  b[0].vz := -pz/Sun
END Init;

PROCEDURE Advance(dt: REAL);
VAR i, j: INTEGER; dx, dy, dz, d2, mag, mi, mj: REAL;
BEGIN
  FOR i := 0 TO 4 DO
    FOR j := i+1 TO 4 DO
      dx := b[i].x-b[j].x; dy := b[i].y-b[j].y; dz := b[i].z-b[j].z;
      d2 := dx*dx + dy*dy + dz*dz;
      mag := dt / (d2 * sqrt(d2));
      mi := b[i].mass*mag;
      mj := b[j].mass*mag;
      b[i].vx := b[i].vx - dx*mj;
      b[i].vy := b[i].vy - dy*mj;
      b[i].vz := b[i].vz - dz*mj;
      b[j].vx := b[j].vx + dx*mi;
      b[j].vy := b[j].vy + dy*mi;
      b[j].vz := b[j].vz + dz*mi
    END
  END;
  FOR i := 0 TO 4 DO
    b[i].x := b[i].x + dt*b[i].vx;
    b[i].y := b[i].y + dt*b[i].vy;
    b[i].z := b[i].z + dt*b[i].vz
  END
END Advance;

PROCEDURE Energy(): REAL;
VAR i, j: INTEGER; e, dx, dy, dz: REAL;
BEGIN
  e := 0.0;
  FOR i := 0 TO 4 DO
    e := e + 0.5*b[i].mass*(b[i].vx*b[i].vx + b[i].vy*b[i].vy + b[i].vz*b[i].vz);
    FOR j := i+1 TO 4 DO
      dx := b[i].x-b[j].x; dy := b[i].y-b[j].y; dz := b[i].z-b[j].z;
      e := e - b[i].mass*b[j].mass / sqrt(dx*dx + dy*dy + dz*dz)
    END
  END;
  RETURN e
END Energy;

PROCEDURE bench(n: INTEGER): REAL;
VAR i: INTEGER;
BEGIN
  Init;
  IF ABS(Energy() + 0.169075164) > 1.0E-9 THEN RETURN -1.0 END;
  FOR i := 1 TO n DO Advance(0.01) END;
  RETURN Energy()
END bench;

END Kernel.
